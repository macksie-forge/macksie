//! Aerial — watching live TV with your own TV login (Phase 8).
//!
//! Aerial is the standalone live-TV app, split out of Ivy: Ivy is
//! members uploading videos and watching them; Aerial is the
//! member's own IPTV account (an Xtream-style login or an M3U
//! address) played inside Macksie.
//!
//! The law, absolute: bring-your-own-account only. Macksie ships
//! no shared credentials, ever. A member's TV credentials live
//! only in that member's own account keeping on their own node
//! (the `iptv` keeping the accounts store already holds) — never
//! synced to other members, never sent to the door, never logged,
//! never in any answer this module returns. The face never sees
//! the stream address (for Xtream it carries the credentials in
//! its path): playback rides opaque one-house tokens, exactly
//! the porch player's shape — a token names one upstream address
//! on this node, and the address itself appears in no answer.

use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;

/// How long a fetched channel list stands (seconds).
pub const CHANNELS_TTL: u64 = 300;
/// How long a playback token lives (seconds).
pub const TOKEN_TTL: u64 = 60 * 60;
/// The most playback tokens one house may hold at once.
pub const TOKEN_MAX: usize = 512;
/// The largest playlist the proxy will rewrite (bytes).
pub const PLAYLIST_MAX: usize = 2 * 1024 * 1024;

/// One channel on the grid.
#[derive(Clone, Debug, Serialize)]
pub struct Channel {
    /// The house's own reference for the channel: an index into
    /// the member's fetched list. Never the upstream id in a form
    /// that leaks the source — the play road resolves it here.
    pub ref_id: String,
    pub name: String,
    pub group: String,
    pub logo: String,
}

/// The member's TV source, read out of their account keeping.
/// The password rides only inside this struct, in this process,
/// on the member's own node.
#[derive(Clone, Debug)]
pub enum TvSource {
    Xtream {
        server: String,
        username: String,
        password: String,
    },
    M3u {
        url: String,
    },
}

/// Read the source out of a keeping value (the shape
/// `validate_iptv_source` already enforces at write time).
pub fn source_from_keeping(keeping: &serde_json::Value) -> Option<TvSource> {
    let source = keeping.get("source")?;
    let kind = source.get("kind")?.as_str()?;
    match kind {
        "xtream" => Some(TvSource::Xtream {
            server: source
                .get("server")?
                .as_str()?
                .trim_end_matches('/')
                .to_string(),
            username: source.get("username")?.as_str()?.to_string(),
            password: source.get("password")?.as_str()?.to_string(),
        }),
        "m3u" => Some(TvSource::M3u {
            url: source.get("url")?.as_str()?.to_string(),
        }),
        _ => None,
    }
}

/// Whether an upstream address is refused always: link-local and
/// cloud-metadata addresses are never a TV server (the porch's
/// standing rule). Loopback and the house LAN are allowed — a
/// member's own server may well live there.
pub fn refused_upstream(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return true;
    };
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return true;
    }
    let Some(host) = parsed.host_str() else {
        return true;
    };
    let host = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_lowercase();
    if host == "metadata.google.internal" || host.ends_with(".metadata.google.internal") {
        return true;
    }
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        return match ip {
            std::net::IpAddr::V4(v4) => {
                let o = v4.octets();
                o[0] == 169 && o[1] == 254 // link-local + 169.254.169.254 metadata
            }
            std::net::IpAddr::V6(v6) => {
                let seg = v6.segments();
                (seg[0] & 0xffc0) == 0xfe80 // fe80::/10 link-local
            }
        };
    }
    false
}

#[derive(Default)]
struct ChannelCache {
    fetched_at: u64,
    /// The cache is per member: a channel list belongs to the
    /// account whose login fetched it.
    by_member: HashMap<String, (Vec<Channel>, Vec<String>)>,
}

/// Aerial's house state: the channel cache and the playback
/// tokens. In memory only — a restart forgets both, and the
/// member's login is simply read again from their keeping.
#[derive(Default)]
pub struct AerialHouse {
    channels: Mutex<ChannelCache>,
    tokens: Mutex<HashMap<String, (String, u64)>>,
    http: reqwest::Client,
}

impl AerialHouse {
    pub fn new() -> Self {
        Self::default()
    }

    /// The member's channels, fetched from their own source and
    /// cached for [`CHANNELS_TTL`]. The second return is the
    /// upstream stream addresses in the same order — kept inside
    /// the house, never serialized.
    pub async fn channels(
        &self,
        member: &str,
        source: &TvSource,
        now: u64,
    ) -> Result<Vec<Channel>, String> {
        {
            let cache = self.channels.lock().expect("aerial channels lock");
            if cache.fetched_at != 0
                && now.saturating_sub(cache.fetched_at) <= CHANNELS_TTL
                && let Some((channels, _)) = cache.by_member.get(member)
            {
                return Ok(channels.clone());
            }
        }
        let (channels, upstreams) = self.fetch_channels(source).await?;
        let mut cache = self.channels.lock().expect("aerial channels lock");
        cache.fetched_at = now;
        cache
            .by_member
            .insert(member.to_string(), (channels.clone(), upstreams));
        Ok(channels)
    }

    async fn fetch_channels(
        &self,
        source: &TvSource,
    ) -> Result<(Vec<Channel>, Vec<String>), String> {
        match source {
            TvSource::Xtream {
                server,
                username,
                password,
            } => {
                let categories = self
                    .xtream_json(server, username, password, "get_live_categories")
                    .await
                    .unwrap_or(serde_json::Value::Null);
                let mut groups: HashMap<String, String> = HashMap::new();
                if let Some(list) = categories.as_array() {
                    for category in list {
                        if let (Some(id), Some(name)) = (
                            category.get("category_id").and_then(|v| {
                                v.as_str()
                                    .map(|s| s.to_string())
                                    .or_else(|| v.as_u64().map(|n| n.to_string()))
                            }),
                            category.get("category_name").and_then(|v| v.as_str()),
                        ) {
                            groups.insert(id, name.to_string());
                        }
                    }
                }
                let streams = self
                    .xtream_json(server, username, password, "get_live_streams")
                    .await?;
                let list = streams
                    .as_array()
                    .ok_or_else(|| "The TV server's channel list could not be read.".to_string())?;
                let mut channels = Vec::new();
                let mut upstreams = Vec::new();
                for (index, stream) in list.iter().enumerate() {
                    let Some(stream_id) = stream.get("stream_id").and_then(|v| {
                        v.as_str()
                            .map(|s| s.to_string())
                            .or_else(|| v.as_u64().map(|n| n.to_string()))
                    }) else {
                        continue;
                    };
                    let group = stream
                        .get("category_id")
                        .and_then(|v| {
                            v.as_str()
                                .map(|s| s.to_string())
                                .or_else(|| v.as_u64().map(|n| n.to_string()))
                        })
                        .and_then(|id| groups.get(&id).cloned())
                        .unwrap_or_default();
                    channels.push(Channel {
                        ref_id: format!("c{index}"),
                        name: stream
                            .get("name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("Unnamed channel")
                            .to_string(),
                        group,
                        logo: stream
                            .get("stream_icon")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string(),
                    });
                    upstreams.push(format!(
                        "{server}/live/{username}/{password}/{stream_id}.m3u8"
                    ));
                }
                Ok((channels, upstreams))
            }
            TvSource::M3u { url } => {
                if refused_upstream(url) {
                    return Err("That playlist address is not one Aerial can fetch.".to_string());
                }
                let text = self
                    .http
                    .get(url)
                    .timeout(std::time::Duration::from_secs(15))
                    .send()
                    .await
                    .map_err(|_| "The playlist could not be fetched.".to_string())?
                    .error_for_status()
                    .map_err(|_| "The playlist could not be fetched.".to_string())?
                    .text()
                    .await
                    .map_err(|_| "The playlist could not be read.".to_string())?;
                Ok(parse_m3u(&text))
            }
        }
    }

    async fn xtream_json(
        &self,
        server: &str,
        username: &str,
        password: &str,
        action: &str,
    ) -> Result<serde_json::Value, String> {
        let url = format!(
            "{server}/player_api.php?username={}&password={}&action={action}",
            urlencoding(username),
            urlencoding(password)
        );
        if refused_upstream(&url) {
            return Err("That TV server address is not one Aerial can call.".to_string());
        }
        self.http
            .get(url)
            .timeout(std::time::Duration::from_secs(15))
            .send()
            .await
            .map_err(|_| "The TV server did not answer.".to_string())?
            .error_for_status()
            .map_err(|_| {
                "The TV server refused the login — check the words and try again.".to_string()
            })?
            .json::<serde_json::Value>()
            .await
            .map_err(|_| "The TV server's answer could not be read.".to_string())
    }

    /// The now/next guide for one Xtream channel (the short EPG:
    /// the listing standing now and the one after). Titles ride
    /// base64 in Xtream's answer and are decoded here. M3U
    /// sources carry no guide.
    pub async fn guide(
        &self,
        source: &TvSource,
        upstream: &str,
    ) -> Result<Vec<(String, String, String)>, String> {
        let TvSource::Xtream {
            server,
            username,
            password,
        } = source
        else {
            return Ok(Vec::new());
        };
        // The stream id is the last path segment of the upstream.
        let stream_id = upstream
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .trim_end_matches(".m3u8");
        let url = format!(
            "{server}/player_api.php?username={}&password={}&action=get_short_epg&stream_id={stream_id}&limit=2",
            urlencoding(username),
            urlencoding(password)
        );
        if refused_upstream(&url) {
            return Err("That TV server address is not one Aerial can call.".to_string());
        }
        let value = self
            .http
            .get(url)
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await
            .map_err(|_| "The TV server did not answer.".to_string())?
            .error_for_status()
            .map_err(|_| "The guide could not be read.".to_string())?
            .json::<serde_json::Value>()
            .await
            .map_err(|_| "The guide could not be read.".to_string())?;
        let mut out = Vec::new();
        if let Some(list) = value.get("epg_listings").and_then(|v| v.as_array()) {
            for listing in list.iter().take(2) {
                let decode = |key: &str| -> String {
                    let raw = listing
                        .get(key)
                        .and_then(|v| v.as_str())
                        .unwrap_or_default();
                    decode_b64_text(raw)
                };
                out.push((
                    decode("title"),
                    listing
                        .get("start")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    listing
                        .get("end")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                ));
            }
        }
        Ok(out)
    }

    /// Resolve a channel reference to its upstream address for
    /// this member, from the cached fetch.
    pub fn upstream_for(&self, member: &str, ref_id: &str) -> Option<String> {
        let cache = self.channels.lock().expect("aerial channels lock");
        let (_, upstreams) = cache.by_member.get(member)?;
        let index: usize = ref_id.strip_prefix('c')?.parse().ok()?;
        upstreams.get(index).cloned()
    }

    /// Mint a playback token for one upstream address.
    pub fn mint_token(&self, upstream: &str, now: u64) -> String {
        use base64::Engine as _;
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).expect("randomness for aerial tokens");
        let token = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);
        let mut tokens = self.tokens.lock().expect("aerial tokens lock");
        tokens.retain(|_, (_, at)| now.saturating_sub(*at) <= TOKEN_TTL);
        if tokens.len() >= TOKEN_MAX {
            // Drop the oldest fifth.
            let mut entries: Vec<(String, u64)> =
                tokens.iter().map(|(k, (_, at))| (k.clone(), *at)).collect();
            entries.sort_by_key(|(_, at)| *at);
            for (key, _) in entries.iter().take(TOKEN_MAX / 5) {
                tokens.remove(key);
            }
        }
        tokens.insert(token.clone(), (upstream.to_string(), now));
        token
    }

    /// The upstream a token names, while it lives.
    pub fn token_upstream(&self, token: &str, now: u64) -> Option<String> {
        let tokens = self.tokens.lock().expect("aerial tokens lock");
        let (upstream, at) = tokens.get(token)?;
        if now.saturating_sub(*at) > TOKEN_TTL {
            return None;
        }
        Some(upstream.clone())
    }
}

/// Parse an M3U playlist into (channels, upstreams).
pub fn parse_m3u(text: &str) -> (Vec<Channel>, Vec<String>) {
    let mut channels = Vec::new();
    let mut upstreams = Vec::new();
    let mut pending: Option<(String, String, String)> = None; // (name, group, logo)
    for line in text.lines() {
        let line = line.trim();
        if let Some(info) = line.strip_prefix("#EXTINF:") {
            let name = info
                .rsplit(',')
                .next()
                .unwrap_or("Unnamed channel")
                .trim()
                .to_string();
            let attr = |key: &str| -> String {
                let needle = format!("{key}=\"");
                info.split(&needle)
                    .nth(1)
                    .and_then(|rest| rest.split('"').next())
                    .unwrap_or_default()
                    .to_string()
            };
            pending = Some((name, attr("group-title"), attr("tvg-logo")));
        } else if !line.is_empty() && !line.starts_with('#') {
            if let Some((name, group, logo)) = pending.take() {
                channels.push(Channel {
                    ref_id: format!("c{}", channels.len()),
                    name,
                    group,
                    logo,
                });
                upstreams.push(line.to_string());
            }
        }
    }
    (channels, upstreams)
}

/// Rewrite an HLS playlist so every segment/key URI rides the
/// house's own stream road under a fresh token (the porch's
/// rewritePlaylist, in Rust). `mint` turns an absolute upstream
/// URL into the local path the face's player should call.
pub fn rewrite_playlist(text: &str, base: &str, mint: &mut dyn FnMut(&str) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            out.push_str(line);
        } else if trimmed.starts_with('#') {
            if trimmed.contains("URI=\"") {
                let mut rewritten = String::new();
                let mut rest = line;
                while let Some(start) = rest.find("URI=\"") {
                    let (head, tail) = rest.split_at(start + 5);
                    rewritten.push_str(head);
                    if let Some(end) = tail.find('"') {
                        let (uri, after) = tail.split_at(end);
                        let absolute = absolute_url(uri, base);
                        rewritten.push_str(&mint(&absolute));
                        rest = after;
                    } else {
                        rest = "";
                    }
                }
                rewritten.push_str(rest);
                out.push_str(&rewritten);
            } else {
                out.push_str(line);
            }
        } else {
            let absolute = absolute_url(trimmed, base);
            out.push_str(&mint(&absolute));
        }
        out.push('\n');
    }
    out
}

/// Resolve a possibly-relative playlist URI against its base.
pub fn absolute_url(uri: &str, base: &str) -> String {
    reqwest::Url::parse(base)
        .and_then(|base| base.join(uri))
        .map(|url| url.to_string())
        .unwrap_or_else(|_| uri.to_string())
}

fn urlencoding(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn decode_b64_text(raw: &str) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD
        .decode(raw.trim())
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_else(|| raw.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn m3u_parses_channels_groups_and_logos() {
        let text = "#EXTM3U\n#EXTINF:-1 tvg-logo=\"http://x/y.png\" group-title=\"News\",Channel One\nhttp://tv.example/one.m3u8\n#EXTINF:-1,Channel Two\nhttp://tv.example/two.ts\n";
        let (channels, upstreams) = parse_m3u(text);
        assert_eq!(channels.len(), 2);
        assert_eq!(channels[0].name, "Channel One");
        assert_eq!(channels[0].group, "News");
        assert_eq!(channels[0].logo, "http://x/y.png");
        assert_eq!(channels[1].ref_id, "c1");
        assert_eq!(upstreams[1], "http://tv.example/two.ts");
    }

    #[test]
    fn refused_upstream_catches_link_local_and_metadata() {
        assert!(refused_upstream("http://169.254.169.254/latest/meta-data"));
        assert!(refused_upstream("http://[fe80::1]/live.m3u8"));
        assert!(refused_upstream("ftp://tv.example/x"));
        assert!(!refused_upstream("http://192.168.1.50:8080/live.m3u8"));
        assert!(!refused_upstream("https://tv.example.com/live.m3u8"));
        assert!(!refused_upstream("http://127.0.0.1:7880/live.m3u8"));
    }

    #[test]
    fn playlist_rewrite_proxifies_segments_and_keys() {
        let text = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key.bin\"\n#EXTINF:6,\nseg1.ts\nhttps://cdn.example/seg2.ts\n";
        let mut seen: Vec<String> = Vec::new();
        let out = rewrite_playlist(text, "http://tv.example/live/", &mut |url| {
            seen.push(url.to_string());
            format!("/stream/T{}", seen.len())
        });
        assert!(out.contains("URI=\"/stream/T1\""), "{out}");
        assert!(out.contains("/stream/T2"));
        assert!(out.contains("/stream/T3"));
        assert_eq!(seen[0], "http://tv.example/live/key.bin");
        assert_eq!(seen[2], "https://cdn.example/seg2.ts");
    }
}
