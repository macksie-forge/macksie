//! The Herald's news desk: every feed in the directory, fetched on its
//! own, grouped into stories, read right here.
//!
//! Founder, 2026-12-16: "the herald should be the best most
//! customizable news app ever made that automatically has every single
//! rss feed automatically built in", "like google news that
//! automatically does shit", "users can post shit to the soapbox".
//!
//! What stands here:
//! * A built-in directory (`news_directory.json`, ~850 feeds by topic
//!   and country, from the CC0 awesome-rss-feeds lists plus the big
//!   public broadcasters). Members add any site or feed on top; the
//!   desk finds the feed on a plain web page by itself.
//! * Feeds are fetched when somebody reads them and kept for fifteen
//!   minutes, so a quiet Core does no work and a busy one fetches each
//!   feed once for everybody.
//! * Stories from different outlets about the same thing fold into one
//!   card with "N sources", newest first.
//! * A reader that pulls the article's paragraphs, so a story reads in
//!   the app without the page's clutter.
//!
//! Safety: every fetch (directory feeds, member feeds, articles, every
//! redirect hop) resolves through `PublicOnly`, which drops loopback,
//! private, link-local, shared and multicast addresses. A feed can never
//! be turned into a door onto the Core itself or the house's network.
//! Bodies are capped, timeouts are short, and nothing about the reader
//! leaves the Core except the fetch itself.

use crate::error::AppResult;
use quick_xml::events::Event;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    net::{IpAddr, SocketAddr},
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};

const FRESH_SECS: u64 = 15 * 60;
const FAILED_RETRY_SECS: u64 = 5 * 60;
const MAX_FEED_BYTES: usize = 3 * 1024 * 1024;
const MAX_PAGE_BYTES: usize = 4 * 1024 * 1024;
const MAX_FEEDS_PER_READ: usize = 80;
const MAX_ITEMS_PER_FEED: usize = 40;
const PAGE_SIZE: usize = 30;
const PARALLEL: usize = 12;

/// The feeds a brand-new reader sees before choosing anything.
pub const DEFAULT_FEEDS: &[&str] = &[
    "https://feeds.npr.org/1001/rss.xml",
    "https://feeds.bbci.co.uk/news/world/rss.xml",
    "https://www.aljazeera.com/xml/rss/all.xml",
    "https://www.pbs.org/newshour/feeds/rss/headlines",
    "https://www.cbsnews.com/latest/rss/main",
    "https://feeds.nbcnews.com/nbcnews/public/news",
    "https://moxie.foxnews.com/google-publisher/latest.xml",
    "https://www.theguardian.com/world/rss",
    "https://rss.dw.com/rdf/rss-en-all",
    "https://feeds.arstechnica.com/arstechnica/index",
    "https://www.theverge.com/rss/index.xml",
    "https://hnrss.org/frontpage",
    "https://www.espn.com/espn/rss/news",
    "https://www.nasa.gov/news-release/feed/",
    "https://www.polygon.com/rss/index.xml",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Feed {
    pub id: String,
    pub title: String,
    pub url: String,
    pub topic: String,
    #[serde(default)]
    pub country: String,
    #[serde(default)]
    pub about: String,
    /// Added by a member, not part of the built-in directory.
    #[serde(default)]
    pub custom: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub title: String,
    pub link: String,
    pub summary: String,
    pub image: String,
    pub published_unix: u64,
    pub feed_id: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Story {
    pub lead: Item,
    /// The other outlets carrying the same story.
    pub also: Vec<Item>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewsPage {
    pub stories: Vec<Story>,
    pub page: usize,
    pub pages: usize,
    pub feeds_read: usize,
    pub feeds_failed: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Article {
    pub title: String,
    pub site: String,
    pub image: String,
    pub paragraphs: Vec<String>,
    pub link: String,
}

fn directory() -> &'static Vec<Feed> {
    static DIR: OnceLock<Vec<Feed>> = OnceLock::new();
    DIR.get_or_init(|| {
        serde_json::from_str(include_str!("news_directory.json")).unwrap_or_default()
    })
}

pub fn feed_id(url: &str) -> String {
    let hash = blake3::hash(url.trim().as_bytes());
    hash.to_hex()[..10].to_string()
}

// ---------------------------------------------------------------------
// The public-only resolver: the one gate every fetch passes.
// ---------------------------------------------------------------------

pub fn ip_is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            !(v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_multicast()
                || v4.is_broadcast()
                || v4.is_documentation()
                || o[0] == 0
                || (o[0] == 100 && (64..128).contains(&o[1])) // shared / CGNAT, Tailscale
                || (o[0] == 192 && o[1] == 0 && o[2] == 0)
                || (o[0] == 198 && (18..20).contains(&o[1]))
                || o[0] >= 240)
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return ip_is_public(IpAddr::V4(v4));
            }
            let s = v6.segments();
            !(v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00 // unique local
                || (s[0] & 0xffc0) == 0xfe80 // link local
                || (s[0] == 0x2001 && s[1] == 0x0db8)
                || (s[0] == 0x64 && s[1] == 0xff9b))
        }
    }
}

struct PublicOnly;

impl reqwest::dns::Resolve for PublicOnly {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_string();
        Box::pin(async move {
            let addrs: Vec<SocketAddr> = tokio::net::lookup_host((host.as_str(), 0))
                .await?
                .filter(|a| ip_is_public(a.ip()))
                .collect();
            if addrs.is_empty() {
                return Err("that address is not on the public internet".into());
            }
            let addrs: reqwest::dns::Addrs = Box::new(addrs.into_iter());
            Ok(addrs)
        })
    }
}

/// A URL the desk may fetch: http(s), a host, and no literal address
/// inside the house (names are checked by the resolver).
pub fn url_allowed(url: &reqwest::Url) -> bool {
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    if !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    match url.host() {
        Some(url::Host::Domain(d)) => {
            let d = d.trim_end_matches('.').to_ascii_lowercase();
            !(d == "localhost"
                || d.ends_with(".localhost")
                || d.ends_with(".local")
                || d.ends_with(".internal")
                || d.ends_with(".lan")
                || d.ends_with(".home.arpa")
                || !d.contains('.'))
        }
        Some(url::Host::Ipv4(ip)) => ip_is_public(IpAddr::V4(ip)),
        Some(url::Host::Ipv6(ip)) => ip_is_public(IpAddr::V6(ip)),
        None => false,
    }
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .dns_resolver(Arc::new(PublicOnly))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 {
                attempt.error("too many redirects")
            } else if !url_allowed(attempt.url()) {
                attempt.error("redirected off the public internet")
            } else {
                attempt.follow()
            }
        }))
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(12))
        .user_agent("Macksie-Herald/1.0 (+https://macksie.com)")
        .build()
        .unwrap_or_default()
}

async fn fetch_capped(
    client: &reqwest::Client,
    url: &str,
    cap: usize,
) -> Result<(String, String), String> {
    let parsed = reqwest::Url::parse(url).map_err(|_| "That is not a web address.".to_string())?;
    if !url_allowed(&parsed) {
        return Err("Only public web addresses can be read.".to_string());
    }
    let mut response = client
        .get(parsed)
        .header("Accept", "application/rss+xml, application/atom+xml, application/xml, text/xml, text/html;q=0.8, */*;q=0.5")
        .send()
        .await
        .map_err(|e| if e.is_timeout() { "The site took too long to answer.".to_string() } else { "The site could not be reached.".to_string() })?;
    if !response.status().is_success() {
        return Err(format!("The site answered {}.", response.status().as_u16()));
    }
    let final_url = response.url().to_string();
    if response.content_length().is_some_and(|n| n as usize > cap) {
        return Err("That page is too large to read here.".to_string());
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "The site stopped answering.".to_string())?
    {
        if body.len() + chunk.len() > cap {
            return Err("That page is too large to read here.".to_string());
        }
        body.extend_from_slice(&chunk);
    }
    Ok((String::from_utf8_lossy(&body).into_owned(), final_url))
}

// ---------------------------------------------------------------------
// Text helpers
// ---------------------------------------------------------------------

pub fn unescape_entities(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        // Byte search: ';' is ASCII, so its index is always a char boundary
        // (a curly quote right after '&' once split a character here).
        let end = tail.as_bytes()[..tail.len().min(12)]
            .iter()
            .position(|b| *b == b';');
        let decoded = end.and_then(|end| {
            let name = &tail[1..end];
            let ch = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" | "#39" => Some('\''),
                "nbsp" => Some(' '),
                "mdash" => Some('—'),
                "ndash" => Some('–'),
                "hellip" => Some('…'),
                "rsquo" => Some('’'),
                "lsquo" => Some('‘'),
                "rdquo" => Some('”'),
                "ldquo" => Some('“'),
                "copy" => Some('©'),
                "reg" => Some('®'),
                "trade" => Some('™'),
                _ if name.starts_with("#x") || name.starts_with("#X") => {
                    u32::from_str_radix(&name[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if name.starts_with('#') => {
                    name[1..].parse::<u32>().ok().and_then(char::from_u32)
                }
                _ => None,
            };
            ch.map(|c| (c, end + 1))
        });
        match decoded {
            Some((c, len)) => {
                out.push(c);
                rest = &tail[len..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// HTML to plain words: tags dropped, scripts and styles dropped whole,
/// entities decoded, space collapsed.
pub fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len() / 2);
    let lower = html.to_ascii_lowercase();
    let mut i = 0;
    let bytes = html.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'<' {
            for skip in ["script", "style", "noscript"] {
                if lower[i + 1..].starts_with(skip) {
                    if let Some(end) = lower[i..].find(&format!("</{skip}")) {
                        i += end;
                    }
                }
            }
            match html[i..].find('>') {
                Some(end) => {
                    i += end + 1;
                    out.push(' ');
                }
                None => break,
            }
        } else {
            let next = html[i..].find('<').map_or(html.len(), |n| i + n);
            out.push_str(&html[i..next]);
            i = next;
        }
    }
    unescape_entities(&out)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let cut: String = text.chars().take(max).collect();
    match cut.rfind(' ') {
        Some(at) if at > max / 2 => format!("{}…", &cut[..at]),
        _ => format!("{cut}…"),
    }
}

fn attr_in(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(at) = lower[from..].find(name) {
        let at = from + at;
        let before_ok = at == 0 || lower.as_bytes()[at - 1].is_ascii_whitespace();
        let after = lower[at + name.len()..].trim_start();
        if before_ok && after.starts_with('=') {
            let value = tag[tag.len() - after.len() + 1..].trim_start();
            let (quote, body) = match value.chars().next() {
                Some(q @ ('"' | '\'')) => (Some(q), &value[1..]),
                _ => (None, value),
            };
            let end = match quote {
                Some(q) => body.find(q),
                None => body.find(|c: char| c.is_whitespace() || c == '>'),
            }
            .unwrap_or(body.len());
            return Some(unescape_entities(&body[..end]));
        }
        from = at + name.len();
    }
    None
}

fn first_img(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    if let Some(at) = lower.find("<img") {
        let end = lower[at..].find('>').map_or(lower.len(), |e| at + e);
        if let Some(src) = attr_in(&html[at..end], "src") {
            if src.starts_with("https://") || src.starts_with("http://") {
                return src;
            }
        }
    }
    String::new()
}

// ---------------------------------------------------------------------
// Dates: RFC 2822 (RSS) and RFC 3339 (Atom), no extra crates.
// ---------------------------------------------------------------------

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn zone_offset(zone: &str) -> Option<i64> {
    let z = zone.trim();
    match z.to_ascii_uppercase().as_str() {
        "" | "Z" | "GMT" | "UT" | "UTC" => return Some(0),
        "EST" => return Some(-5 * 3600),
        "EDT" => return Some(-4 * 3600),
        "CST" => return Some(-6 * 3600),
        "CDT" => return Some(-5 * 3600),
        "MST" => return Some(-7 * 3600),
        "MDT" => return Some(-6 * 3600),
        "PST" => return Some(-8 * 3600),
        "PDT" => return Some(-7 * 3600),
        _ => {}
    }
    let sign = match z.chars().next()? {
        '+' => 1,
        '-' => -1,
        _ => return Some(0),
    };
    let digits: String = z[1..].chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 4 {
        return None;
    }
    let h: i64 = digits[..2].parse().ok()?;
    let m: i64 = digits[2..4].parse().ok()?;
    Some(sign * (h * 3600 + m * 60))
}

pub fn parse_date(text: &str) -> Option<u64> {
    let t = text.trim();
    if t.is_empty() || !t.is_ascii() {
        return None;
    }
    // RFC 3339: 2026-12-16T21:05:00Z / +02:00 / .123
    if t.len() >= 10 && t.as_bytes()[4] == b'-' && t.as_bytes()[7] == b'-' {
        let y: i64 = t[0..4].parse().ok()?;
        let mo: i64 = t[5..7].parse().ok()?;
        let d: i64 = t[8..10].parse().ok()?;
        let (mut hh, mut mm, mut ss, mut off) = (0, 0, 0, 0);
        if t.len() >= 19 {
            hh = t[11..13].parse().ok()?;
            mm = t[14..16].parse().ok()?;
            ss = t[17..19].parse().ok()?;
            let mut rest = &t[19..];
            if rest.starts_with('.') {
                rest = rest.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
            }
            off = zone_offset(rest).unwrap_or(0);
        }
        let secs = days_from_civil(y, mo, d) * 86400 + hh * 3600 + mm * 60 + ss - off;
        return u64::try_from(secs).ok();
    }
    // RFC 2822: [Tue, ]16 Dec 2026 21:05:00 GMT
    let t = t.split_once(',').map_or(t, |(_, rest)| rest).trim();
    let parts: Vec<&str> = t.split_whitespace().collect();
    if parts.len() < 4 {
        return None;
    }
    let d: i64 = parts[0].parse().ok()?;
    let mon = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let lower = parts[1].to_ascii_lowercase();
    let mo = mon.iter().position(|m| lower.starts_with(m))? as i64 + 1;
    let mut y: i64 = parts[2].parse().ok()?;
    if y < 100 {
        y += if y < 70 { 2000 } else { 1900 };
    }
    let hms: Vec<i64> = parts[3].split(':').filter_map(|p| p.parse().ok()).collect();
    let (hh, mm, ss) = (
        *hms.first().unwrap_or(&0),
        *hms.get(1).unwrap_or(&0),
        *hms.get(2).unwrap_or(&0),
    );
    let off = parts.get(4).and_then(|z| zone_offset(z)).unwrap_or(0);
    u64::try_from(days_from_civil(y, mo, d) * 86400 + hh * 3600 + mm * 60 + ss - off).ok()
}

// ---------------------------------------------------------------------
// Feed parsing: RSS 0.9x/1.0/2.0 and Atom, forgiving.
// ---------------------------------------------------------------------

#[derive(Default)]
struct Draft {
    title: String,
    link: String,
    summary: String,
    content: String,
    image: String,
    date: String,
}

pub fn parse_feed(xml: &str, feed: &Feed) -> Vec<Item> {
    let mut reader = quick_xml::Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    reader.config_mut().check_end_names = false;
    let mut items = Vec::new();
    let mut current: Option<Draft> = None;
    let mut field: Option<String> = None;
    let mut text = String::new();
    let take_attrs = |e: &quick_xml::events::BytesStart| -> HashMap<String, String> {
        e.attributes()
            .flatten()
            .map(|a| {
                (
                    String::from_utf8_lossy(a.key.as_ref()).to_ascii_lowercase(),
                    unescape_entities(&String::from_utf8_lossy(&a.value)),
                )
            })
            .collect()
    };
    loop {
        let event = match reader.read_event() {
            Ok(Event::Eof) => break,
            Ok(event) => event,
            Err(_) => break,
        };
        match event {
            Event::Start(e) | Event::Empty(e) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_ascii_lowercase();
                let local = name.rsplit(':').next().unwrap_or(&name).to_string();
                if local == "item" || local == "entry" {
                    current = Some(Draft::default());
                    field = None;
                    continue;
                }
                let Some(draft) = current.as_mut() else {
                    continue;
                };
                let attrs = take_attrs(&e);
                match name.as_str() {
                    "link" => {
                        if let Some(href) = attrs.get("href") {
                            let rel = attrs.get("rel").map(String::as_str).unwrap_or("alternate");
                            if rel == "alternate" && draft.link.is_empty() {
                                draft.link = href.clone();
                            }
                        } else {
                            field = Some("link".into());
                            text.clear();
                        }
                    }
                    "media:thumbnail" | "media:content" | "enclosure" | "itunes:image" => {
                        let url = attrs
                            .get("url")
                            .or_else(|| attrs.get("href"))
                            .cloned()
                            .unwrap_or_default();
                        let kind = attrs.get("type").cloned().unwrap_or_default();
                        let medium = attrs.get("medium").cloned().unwrap_or_default();
                        let looks_image = kind.starts_with("image/")
                            || medium == "image"
                            || name == "media:thumbnail"
                            || name == "itunes:image"
                            || [".jpg", ".jpeg", ".png", ".webp"].iter().any(|x| {
                                url.to_ascii_lowercase()
                                    .split('?')
                                    .next()
                                    .unwrap_or("")
                                    .ends_with(x)
                            });
                        if draft.image.is_empty() && looks_image && url.starts_with("http") {
                            draft.image = url;
                        }
                    }
                    "title" | "description" | "summary" | "content" | "content:encoded"
                    | "pubdate" | "published" | "updated" | "dc:date" | "guid" => {
                        field = Some(name.clone());
                        text.clear();
                    }
                    _ => {}
                }
            }
            Event::Text(t) => {
                if field.is_some() {
                    text.push_str(&String::from_utf8_lossy(t.as_ref()));
                }
            }
            Event::CData(c) => {
                if field.is_some() {
                    text.push_str(&String::from_utf8_lossy(c.as_ref()));
                }
            }
            Event::GeneralRef(r) => {
                if field.is_some() {
                    text.push('&');
                    text.push_str(&String::from_utf8_lossy(r.as_ref()));
                    text.push(';');
                }
            }
            Event::End(e) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_ascii_lowercase();
                let local = name.rsplit(':').next().unwrap_or(&name).to_string();
                if local == "item" || local == "entry" {
                    if let Some(d) = current.take() {
                        if let Some(item) = finish(d, feed) {
                            items.push(item);
                        }
                    }
                    field = None;
                    continue;
                }
                if field.as_deref() == Some(name.as_str()) {
                    if let Some(d) = current.as_mut() {
                        let value = std::mem::take(&mut text);
                        match name.as_str() {
                            "title" => d.title = value,
                            "link" if d.link.is_empty() => d.link = value.trim().to_string(),
                            "guid" if d.link.is_empty() && value.trim().starts_with("http") => {
                                d.link = value.trim().to_string()
                            }
                            "description" | "summary" => d.summary = value,
                            "content" | "content:encoded" => d.content = value,
                            "pubdate" | "published" | "dc:date" => d.date = value,
                            "updated" if d.date.is_empty() => d.date = value,
                            _ => {}
                        }
                    }
                    field = None;
                }
            }
            _ => {}
        }
        if items.len() >= MAX_ITEMS_PER_FEED {
            break;
        }
    }
    items
}

fn finish(d: Draft, feed: &Feed) -> Option<Item> {
    let title = html_to_text(&unescape_entities(&d.title));
    let link = d.link.trim().to_string();
    if title.is_empty() || !(link.starts_with("https://") || link.starts_with("http://")) {
        return None;
    }
    let rich = if d.summary.trim().is_empty() {
        &d.content
    } else {
        &d.summary
    };
    let rich = unescape_entities(rich);
    let image = if d.image.is_empty() {
        first_img(&rich).if_empty(|| first_img(&unescape_entities(&d.content)))
    } else {
        d.image
    };
    let mut summary = clip(&html_to_text(&rich), 280);
    if summary.eq_ignore_ascii_case(&title) {
        summary.clear();
    }
    Some(Item {
        title: clip(&title, 220),
        link,
        summary,
        image,
        published_unix: parse_date(&d.date).unwrap_or(0),
        feed_id: feed.id.clone(),
        source: feed.title.clone(),
    })
}

trait IfEmpty {
    fn if_empty(self, other: impl FnOnce() -> String) -> String;
}
impl IfEmpty for String {
    fn if_empty(self, other: impl FnOnce() -> String) -> String {
        if self.is_empty() { other() } else { self }
    }
}

/// A web page's own feed, when it names one.
pub fn discover_feed(html: &str, base: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let base = reqwest::Url::parse(base).ok()?;
    let mut from = 0;
    while let Some(at) = lower[from..].find("<link") {
        let at = from + at;
        let end = lower[at..].find('>').map_or(lower.len(), |e| at + e);
        let tag = &html[at..end];
        let kind = attr_in(tag, "type")
            .unwrap_or_default()
            .to_ascii_lowercase();
        let rel = attr_in(tag, "rel").unwrap_or_default().to_ascii_lowercase();
        if rel.contains("alternate") && (kind.contains("rss") || kind.contains("atom")) {
            if let Some(href) = attr_in(tag, "href") {
                if let Ok(url) = base.join(&href) {
                    return Some(url.to_string());
                }
            }
        }
        from = end;
    }
    None
}

fn looks_like_feed(body: &str) -> bool {
    let head: String = body
        .chars()
        .take(2000)
        .collect::<String>()
        .to_ascii_lowercase();
    head.contains("<rss") || head.contains("<feed") || head.contains("<rdf:rdf")
}

fn feed_title(xml: &str) -> String {
    let lower = xml.to_ascii_lowercase();
    let first_item = lower
        .find("<item")
        .or_else(|| lower.find("<entry"))
        .unwrap_or(lower.len());
    if let Some(at) = lower[..first_item].find("<title") {
        if let Some(open_end) = lower[at..].find('>') {
            let start = at + open_end + 1;
            if let Some(close) = lower[start..].find("</title") {
                let raw = xml[start..start + close].trim();
                let raw = raw.trim_start_matches("<![CDATA[").trim_end_matches("]]>");
                return clip(&html_to_text(&unescape_entities(raw)), 80);
            }
        }
    }
    String::new()
}

// ---------------------------------------------------------------------
// Story grouping
// ---------------------------------------------------------------------

const STOP: &[&str] = &[
    "the", "and", "for", "with", "from", "that", "this", "after", "about", "into", "over", "says",
    "said", "will", "what", "when", "where", "have", "has", "are", "was", "were", "been", "their",
    "they", "your", "you", "how", "why", "who", "new", "news", "more", "than", "amid", "live",
    "update", "updates", "video", "watch",
];

fn words(title: &str) -> BTreeSet<String> {
    title
        .split(|c: char| !c.is_alphanumeric())
        .map(|w| w.to_lowercase())
        .filter(|w| w.chars().count() >= 3 && !STOP.contains(&w.as_str()))
        .collect()
}

fn same_story(a: &BTreeSet<String>, b: &BTreeSet<String>) -> bool {
    let shared = a.intersection(b).count();
    if shared < 3 {
        return false;
    }
    let union = a.union(b).count().max(1);
    shared * 100 / union >= 40 || shared >= 5
}

pub fn group_stories(mut items: Vec<Item>) -> Vec<Story> {
    items.sort_by(|a, b| b.published_unix.cmp(&a.published_unix));
    let mut seen_links = HashSet::new();
    items.retain(|i| seen_links.insert(i.link.clone()));
    let mut stories: Vec<(BTreeSet<String>, Story)> = Vec::new();
    for item in items {
        let key = words(&item.title);
        if let Some((_, story)) = stories.iter_mut().find(|(k, s)| {
            s.lead.feed_id != item.feed_id
                && !s.also.iter().any(|o| o.feed_id == item.feed_id)
                && same_story(k, &key)
        }) {
            if story.also.len() < 12 {
                story.also.push(item);
            }
            continue;
        }
        stories.push((
            key,
            Story {
                lead: item,
                also: Vec::new(),
            },
        ));
    }
    stories.into_iter().map(|(_, s)| s).collect()
}

// ---------------------------------------------------------------------
// The desk
// ---------------------------------------------------------------------

struct Cached {
    fetched_at: u64,
    failed: bool,
    items: Arc<Vec<Item>>,
}

pub struct NewsDesk {
    client: reqwest::Client,
    custom_path: Option<PathBuf>,
    custom: Mutex<Vec<Feed>>,
    cache: Mutex<HashMap<String, Cached>>,
}

impl Default for NewsDesk {
    fn default() -> Self {
        let path = crate::paths::state_dir(None)
            .ok()
            .map(|d| d.join("news-feeds.json"));
        Self::new(path)
    }
}

#[derive(Serialize, Deserialize, Default)]
struct CustomFile {
    feeds: Vec<Feed>,
}

impl NewsDesk {
    pub fn new(custom_path: Option<PathBuf>) -> Self {
        let custom = custom_path
            .as_ref()
            .and_then(|p| crate::state_seal::read(p).ok())
            .and_then(|b| serde_json::from_slice::<CustomFile>(&b).ok())
            .map(|f| f.feeds)
            .unwrap_or_default();
        Self {
            client: client(),
            custom_path,
            custom: Mutex::new(custom),
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// The whole directory, built-in first, then the feeds members added.
    pub fn directory(&self) -> Vec<Feed> {
        let mut all = directory().clone();
        all.extend(self.custom.lock().map(|c| c.clone()).unwrap_or_default());
        all
    }

    pub fn find(&self, id: &str) -> Option<Feed> {
        directory()
            .iter()
            .find(|f| f.id == id)
            .cloned()
            .or_else(|| {
                self.custom
                    .lock()
                    .ok()?
                    .iter()
                    .find(|f| f.id == id)
                    .cloned()
            })
    }

    pub fn defaults(&self) -> Vec<Feed> {
        DEFAULT_FEEDS
            .iter()
            .filter_map(|u| directory().iter().find(|f| f.url == *u).cloned())
            .collect()
    }

    async fn items_of(&self, feed: &Feed, now: u64) -> (Arc<Vec<Item>>, bool) {
        if let Ok(cache) = self.cache.lock() {
            if let Some(c) = cache.get(&feed.id) {
                let age = now.saturating_sub(c.fetched_at);
                if (!c.failed && age < FRESH_SECS) || (c.failed && age < FAILED_RETRY_SECS) {
                    return (c.items.clone(), c.failed);
                }
            }
        }
        let fetched = fetch_capped(&self.client, &feed.url, MAX_FEED_BYTES).await;
        let (items, failed) = match fetched {
            Ok((body, _)) if looks_like_feed(&body) => (Arc::new(parse_feed(&body, feed)), false),
            _ => {
                // Keep yesterday's stories if today's fetch failed.
                let old = self
                    .cache
                    .lock()
                    .ok()
                    .and_then(|c| c.get(&feed.id).map(|c| c.items.clone()));
                (old.unwrap_or_default(), true)
            }
        };
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(
                feed.id.clone(),
                Cached {
                    fetched_at: now,
                    failed,
                    items: items.clone(),
                },
            );
            if cache.len() > 4000 {
                let cutoff = now.saturating_sub(6 * 3600);
                cache.retain(|_, c| c.fetched_at >= cutoff);
            }
        }
        (items, failed)
    }

    /// Stories from the named feeds (or the defaults), newest first,
    /// grouped, filtered by words, paged.
    pub async fn read(
        &self,
        feed_ids: &[String],
        q: &str,
        extra: Vec<Item>,
        page: usize,
        now: u64,
    ) -> NewsPage {
        let mut feeds: Vec<Feed> = feed_ids.iter().filter_map(|id| self.find(id)).collect();
        if feeds.is_empty() {
            feeds = self.defaults();
        }
        feeds.truncate(MAX_FEEDS_PER_READ);
        let mut all = extra;
        let mut failed = Vec::new();
        for chunk in feeds.chunks(PARALLEL) {
            let results =
                futures_util::future::join_all(chunk.iter().map(|f| self.items_of(f, now))).await;
            for (feed, (items, did_fail)) in chunk.iter().zip(results) {
                if did_fail && items.is_empty() {
                    failed.push(feed.title.clone());
                }
                all.extend(items.iter().cloned());
            }
        }
        let needle = q.trim().to_lowercase();
        if !needle.is_empty() {
            let terms: Vec<&str> = needle.split_whitespace().collect();
            all.retain(|i| {
                let hay = format!("{} {} {}", i.title, i.summary, i.source).to_lowercase();
                terms.iter().all(|t| hay.contains(t))
            });
        }
        // Items dated in the future are clock mistakes; pin them to now.
        for i in all.iter_mut() {
            if i.published_unix > now + 3600 {
                i.published_unix = now;
            }
        }
        let stories = group_stories(all);
        let pages = stories.len().div_ceil(PAGE_SIZE).max(1);
        let page = page.clamp(1, pages);
        NewsPage {
            stories: stories
                .into_iter()
                .skip((page - 1) * PAGE_SIZE)
                .take(PAGE_SIZE)
                .collect(),
            page,
            pages,
            feeds_read: feeds.len(),
            feeds_failed: failed,
        }
    }

    /// Add any site or feed: a feed address is taken as is; a web page
    /// is searched for the feed it names.
    pub async fn add(&self, address: &str, topic: &str) -> Result<Feed, String> {
        let mut address = address.trim().to_string();
        if address.is_empty() || address.len() > 600 {
            return Err("Type a web address.".to_string());
        }
        if !address.contains("://") {
            address = format!("https://{address}");
        }
        let (body, final_url) = fetch_capped(&self.client, &address, MAX_FEED_BYTES).await?;
        let (feed_url, xml) = if looks_like_feed(&body) {
            (final_url, body)
        } else {
            let found = discover_feed(&body, &final_url)
                .ok_or("That site does not offer a news feed.".to_string())?;
            let (xml, url) = fetch_capped(&self.client, &found, MAX_FEED_BYTES).await?;
            if !looks_like_feed(&xml) {
                return Err("That site's feed could not be read.".to_string());
            }
            (url, xml)
        };
        if let Some(existing) = directory().iter().find(|f| f.url == feed_url) {
            return Ok(existing.clone());
        }
        let id = feed_id(&feed_url);
        if let Some(existing) = self.find(&id) {
            return Ok(existing);
        }
        let host = reqwest::Url::parse(&feed_url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_default();
        let title = feed_title(&xml).if_empty(|| host.trim_start_matches("www.").to_string());
        let topic = if topic.trim().is_empty() {
            "Added by members".to_string()
        } else {
            clip(topic.trim(), 40)
        };
        let feed = Feed {
            id,
            title,
            url: feed_url,
            topic,
            country: String::new(),
            about: String::new(),
            custom: true,
        };
        if parse_feed(&xml, &feed).is_empty() {
            return Err("That feed has no stories in it yet.".to_string());
        }
        let snapshot = {
            let mut custom = self
                .custom
                .lock()
                .map_err(|_| "The feed list is busy.".to_string())?;
            if custom.len() >= 5000 {
                return Err("The feed list is full.".to_string());
            }
            custom.push(feed.clone());
            custom.clone()
        };
        self.save(&snapshot).map_err(|e| e.to_string())?;
        Ok(feed)
    }

    fn save(&self, feeds: &[Feed]) -> AppResult<()> {
        let Some(path) = &self.custom_path else {
            return Ok(());
        };
        let bytes = serde_json::to_vec_pretty(&CustomFile {
            feeds: feeds.to_vec(),
        })
        .map_err(|e| e.to_string())?;
        let bytes = crate::state_seal::seal_for(path, &bytes)?; // sealed at rest (state_seal)
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, bytes).map_err(|e| format!("Could not save the feed list: {e}"))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("Could not save the feed list: {e}"))?;
        Ok(())
    }

    /// A story's own words: its paragraphs, without the page around them.
    pub async fn article(&self, link: &str) -> Result<Article, String> {
        let (html, final_url) = fetch_capped(&self.client, link, MAX_PAGE_BYTES).await?;
        Ok(extract_article(&html, &final_url))
    }
}

/// The page without its scripts, styles and comments, which can hold
/// paragraph-shaped strings that are not the story.
fn strip_blocks(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len());
    let mut i = 0;
    while i < html.len() {
        let next = ["<script", "<style", "<noscript", "<!--"]
            .iter()
            .filter_map(|tag| lower[i..].find(tag).map(|at| (i + at, *tag)))
            .min_by_key(|(at, _)| *at);
        let Some((at, tag)) = next else {
            out.push_str(&html[i..]);
            break;
        };
        out.push_str(&html[i..at]);
        let close = if tag == "<!--" {
            "-->".to_string()
        } else {
            format!("</{}", &tag[1..])
        };
        i = match lower[at..].find(&close) {
            Some(end) => {
                let after = at + end + close.len();
                if tag == "<!--" {
                    after
                } else {
                    lower[after..]
                        .find('>')
                        .map_or(lower.len(), |e| after + e + 1)
                }
            }
            None => html.len(),
        };
    }
    out
}

pub fn extract_article(html: &str, url: &str) -> Article {
    let cleaned = strip_blocks(html);
    let html = cleaned.as_str();
    let lower = html.to_ascii_lowercase();
    let meta = |prop: &str| -> String {
        let mut from = 0;
        while let Some(at) = lower[from..].find("<meta") {
            let at = from + at;
            let end = lower[at..].find('>').map_or(lower.len(), |e| at + e);
            let tag = &html[at..end];
            let key = attr_in(tag, "property")
                .or_else(|| attr_in(tag, "name"))
                .unwrap_or_default()
                .to_ascii_lowercase();
            if key == prop {
                return attr_in(tag, "content").unwrap_or_default();
            }
            from = end;
        }
        String::new()
    };
    let title = meta("og:title").if_empty(|| {
        lower
            .find("<title")
            .and_then(|at| {
                let start = at + lower[at..].find('>')? + 1;
                let end = start + lower[start..].find("</title")?;
                Some(html_to_text(&html[start..end]))
            })
            .unwrap_or_default()
    });
    let site = meta("og:site_name").if_empty(|| {
        reqwest::Url::parse(url)
            .ok()
            .and_then(|u| {
                u.host_str()
                    .map(|h| h.trim_start_matches("www.").to_string())
            })
            .unwrap_or_default()
    });
    let image = meta("og:image");
    // The article body: prefer <article>, else <main>, else the page.
    let scope = ["<article", "<main"]
        .iter()
        .find_map(|tag| {
            let at = lower.find(tag)?;
            let close = format!("</{}", &tag[1..]);
            let end = lower[at..].rfind(&close).map_or(lower.len(), |e| at + e);
            Some((at, end))
        })
        .unwrap_or((0, lower.len()));
    let (start, end) = scope;
    let mut paragraphs = Vec::new();
    let mut from = start;
    while let Some(at) = lower[from..end].find("<p") {
        let at = from + at;
        let next = lower.as_bytes().get(at + 2).copied().unwrap_or(b' ');
        if !(next == b'>' || next.is_ascii_whitespace()) {
            from = at + 2;
            continue;
        }
        let open_end = lower[at..end].find('>').map_or(end, |e| at + e + 1);
        let close = lower[open_end..end]
            .find("</p")
            .map_or(end, |e| open_end + e);
        let text = html_to_text(&html[open_end..close]);
        if text.chars().count() >= 40 && !paragraphs.contains(&text) {
            paragraphs.push(text);
        }
        if paragraphs.len() >= 200 {
            break;
        }
        from = close.max(at + 2);
    }
    Article {
        title: clip(&title, 220),
        site,
        image,
        paragraphs,
        link: url.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed() -> Feed {
        Feed {
            id: "f1".into(),
            title: "Test Daily".into(),
            url: "https://example.com/rss".into(),
            topic: "News".into(),
            country: String::new(),
            about: String::new(),
            custom: false,
        }
    }

    #[test]
    fn the_directory_loads_and_ids_are_unique() {
        let dir = directory();
        assert!(dir.len() > 800, "directory has {}", dir.len());
        let ids: HashSet<_> = dir.iter().map(|f| &f.id).collect();
        assert_eq!(ids.len(), dir.len());
        assert_eq!(NewsDesk::new(None).defaults().len(), DEFAULT_FEEDS.len());
    }

    #[test]
    fn rss_items_parse_with_cdata_entities_and_images() {
        let xml = r#"<?xml version="1.0"?><rss xmlns:media="http://search.yahoo.com/mrss/"><channel><title>Daily</title>
        <item><title>Storm &amp; flood hit coast</title><link>https://example.com/a</link>
        <description><![CDATA[<p>Rain <b>fell</b> all night.</p><img src="https://img.example.com/x.jpg">]]></description>
        <pubDate>Tue, 15 Dec 2026 10:00:00 GMT</pubDate></item>
        <item><title>Second</title><link>https://example.com/b</link><media:thumbnail url="https://img.example.com/t.jpg"/>
        <description>Plain &lt;i&gt;words&lt;/i&gt;</description><pubDate>Tue, 15 Dec 2026 11:00:00 +0100</pubDate></item>
        </channel></rss>"#;
        let items = parse_feed(xml, &feed());
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Storm & flood hit coast");
        assert_eq!(items[0].summary, "Rain fell all night.");
        assert_eq!(items[0].image, "https://img.example.com/x.jpg");
        assert_eq!(
            items[0].published_unix,
            parse_date("2026-12-15T10:00:00Z").unwrap()
        );
        assert_eq!(items[1].summary, "Plain words");
        assert_eq!(items[1].image, "https://img.example.com/t.jpg");
        assert_eq!(items[1].published_unix, items[0].published_unix);
    }

    #[test]
    fn atom_entries_parse() {
        let xml = r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>Blog</title>
        <entry><title type="html">Hello &lt;em&gt;world&lt;/em&gt;</title><link rel="alternate" href="https://blog.example.com/1"/>
        <updated>2026-12-16T08:30:00+02:00</updated><summary>First post.</summary></entry></feed>"#;
        let items = parse_feed(xml, &feed());
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Hello world");
        assert_eq!(items[0].link, "https://blog.example.com/1");
        assert_eq!(
            items[0].published_unix,
            parse_date("2026-12-16T06:30:00Z").unwrap()
        );
        assert_eq!(feed_title(xml), "Blog");
    }

    #[test]
    fn stray_ampersands_beside_wide_letters_never_split_a_character() {
        assert_eq!(
            unescape_entities("Tom &’s café & bar &amp; grill"),
            "Tom &’s café & bar & grill"
        );
        assert_eq!(unescape_entities("&ééééé;"), "&ééééé;");
        assert_eq!(html_to_text("<p>Q&’A — “ok”</p>"), "Q&’A — “ok”");
        assert_eq!(parse_date("16 déc 2026"), None);
    }

    #[test]
    fn dates_parse_both_ways() {
        assert_eq!(parse_date("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_date("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
        assert_eq!(parse_date("01 Jan 1970 01:00:00 +0100"), Some(0));
        assert_eq!(
            parse_date("2026-12-16"),
            Some(days_from_civil(2026, 12, 16) as u64 * 86400)
        );
        assert_eq!(parse_date("nonsense"), None);
    }

    #[test]
    fn same_story_from_two_outlets_folds_into_one() {
        let mk = |title: &str, feed: &str, t: u64| Item {
            title: title.into(),
            link: format!("https://{feed}.example/{t}"),
            summary: String::new(),
            image: String::new(),
            published_unix: t,
            feed_id: feed.into(),
            source: feed.into(),
        };
        let stories = group_stories(vec![
            mk("Senate passes sweeping farm bill vote Tuesday", "a", 10),
            mk("Farm bill passes Senate in Tuesday vote", "b", 9),
            mk("Local team wins championship", "c", 8),
        ]);
        assert_eq!(stories.len(), 2);
        assert_eq!(stories[0].also.len(), 1);
        assert_eq!(stories[0].lead.feed_id, "a");
    }

    #[test]
    fn nothing_inside_the_house_is_fetchable() {
        for bad in [
            "http://127.0.0.1:7331/api/v1/identity",
            "http://localhost/",
            "http://10.0.0.1/",
            "http://192.168.1.239/",
            "http://[::1]/",
            "file:///etc/passwd",
            "http://100.100.100.100/",
            "http://router.local/",
            "http://user:pw@example.com/",
            "http://169.254.169.254/latest/meta-data/",
        ] {
            let url = reqwest::Url::parse(bad).unwrap();
            assert!(!url_allowed(&url), "{bad} must be refused");
        }
        assert!(url_allowed(
            &reqwest::Url::parse("https://feeds.npr.org/1001/rss.xml").unwrap()
        ));
        assert!(!ip_is_public("::ffff:127.0.0.1".parse().unwrap()));
        assert!(!ip_is_public("fd00::1".parse().unwrap()));
        assert!(ip_is_public("1.1.1.1".parse().unwrap()));
    }

    #[test]
    fn a_page_names_its_feed() {
        let html = r#"<html><head><link rel="alternate" type="application/rss+xml" title="x" href="/feed.xml"></head></html>"#;
        assert_eq!(
            discover_feed(html, "https://site.example/blog/").as_deref(),
            Some("https://site.example/feed.xml")
        );
        assert_eq!(
            discover_feed("<html></html>", "https://site.example/"),
            None
        );
    }

    #[test]
    fn an_article_keeps_its_paragraphs_and_drops_the_rest() {
        let html = r#"<html><head><meta property="og:title" content="Big &amp; Bold"><meta property="og:site_name" content="Daily"></head>
        <body><nav><p>Menu menu menu menu menu menu menu menu menu menu</p></nav><article><p class="lead">This is the first real paragraph of the story, long enough.</p>
        <script>var x = "<p>not this one at all, it is inside a script tag</p>";</script><p>Short.</p><p>And a second paragraph that is also long enough to keep.</p></article></body></html>"#;
        let a = extract_article(html, "https://daily.example/x");
        assert_eq!(a.title, "Big & Bold");
        assert_eq!(a.site, "Daily");
        assert_eq!(a.paragraphs.len(), 2, "{:?}", a.paragraphs);
        assert!(a.paragraphs[0].starts_with("This is the first"));
    }
}
