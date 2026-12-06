//! XMLTV EPG helpers ported from `macksie-engine-024/src/tv.rs`
//! (`guide` L317-341, `title_text`, `decode`, `xmltv_time` L355-378,
//! `days_from_civil`). Pure parsing; no network here.

use std::collections::HashMap;

use crate::m3u::{attr, clip};

pub fn xmltv_time(raw: &str) -> Option<i64> {
    let raw = raw.trim();
    let digits: String = raw.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.len() < 14 {
        return None;
    }
    let y: i64 = digits[0..4].parse().ok()?;
    let m: i64 = digits[4..6].parse().ok()?;
    let d: i64 = digits[6..8].parse().ok()?;
    let h: i64 = digits[8..10].parse().ok()?;
    let mi: i64 = digits[10..12].parse().ok()?;
    let s: i64 = digits[12..14].parse().ok()?;
    let days = days_from_civil(y, m, d)?;
    let mut unix = days * 86400 + h * 3600 + mi * 60 + s;
    let rest = raw[digits.len()..].trim();
    if rest.len() >= 5 && (rest.starts_with('+') || rest.starts_with('-')) {
        let sign = if rest.starts_with('+') { -1 } else { 1 };
        let off = rest[1..].trim();
        if off.len() >= 4 {
            let oh: i64 = off[0..2].parse().ok()?;
            let om: i64 = off[2..4].parse().ok()?;
            unix += sign * (oh * 3600 + om * 60);
        }
    }
    Some(unix)
}

fn days_from_civil(mut y: i64, m: i64, d: i64) -> Option<i64> {
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    y -= i64::from(m <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146097 + doe - 719468)
}

fn tag_text(body: &str, tag: &str) -> String {
    let open_tag = format!("<{tag}");
    let close_tag = format!("</{tag}>");
    let Some(start) = body.find(open_tag.as_str()) else {
        return String::new();
    };
    let Some(open) = body[start..].find('>') else {
        return String::new();
    };
    let text = &body[start + open + 1..];
    let end = text.find(close_tag.as_str()).unwrap_or(text.len());
    decode(&text[..end])
}

fn title_text(body: &str) -> String {
    tag_text(body, "title")
}

/// One XMLTV programme with description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub channel: String,
    pub start: i64,
    pub stop: i64,
    pub title: String,
    pub desc: String,
}

/// All programmes in an XMLTV document, sorted by channel then start.
pub fn parse_programs(xml: &str) -> Vec<Program> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<programme") {
        let after = &rest[start..];
        let Some(tag_end) = after.find('>') else {
            break;
        };
        let tag = &after[..tag_end];
        let Some(body_end) = after[tag_end..].find("</programme>") else {
            break;
        };
        let body = &after[tag_end + 1..tag_end + body_end];
        let channel = attr(tag, "channel");
        if let (Some(begin), Some(end)) = (
            xmltv_time(&attr(tag, "start")),
            xmltv_time(&attr(tag, "stop")),
        ) {
            let title = title_text(body);
            if !channel.is_empty() && !title.is_empty() {
                out.push(Program {
                    channel,
                    start: begin,
                    stop: end,
                    title,
                    desc: tag_text(body, "desc"),
                });
            }
        }
        rest = &after[tag_end + body_end..];
    }
    out.sort_by(|a, b| (&a.channel, a.start).cmp(&(&b.channel, b.start)));
    out
}

fn decode(value: &str) -> String {
    clip(
        &value
            .replace("&amp;", "&")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&apos;", "'"),
        120,
    )
}

/// Now and next titles from an XMLTV document, keyed by channel id.
pub fn epg_now_next(xml: &str, moment: i64) -> HashMap<String, (String, String)> {
    let mut windows: HashMap<String, Vec<(i64, i64, String)>> = HashMap::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<programme") {
        let after = &rest[start..];
        let Some(tag_end) = after.find('>') else {
            break;
        };
        let tag = &after[..tag_end];
        let Some(body_end) = after[tag_end..].find("</programme>") else {
            break;
        };
        let body = &after[tag_end + 1..tag_end + body_end];
        let channel = attr(tag, "channel");
        if let (Some(begin), Some(end)) = (
            xmltv_time(&attr(tag, "start")),
            xmltv_time(&attr(tag, "stop")),
        ) {
            let title = title_text(body);
            if !channel.is_empty() && !title.is_empty() {
                windows
                    .entry(channel)
                    .or_default()
                    .push((begin, end, title));
            }
        }
        rest = &after[tag_end + body_end..];
    }
    windows
        .into_iter()
        .map(|(channel, mut items)| {
            items.sort_by_key(|item| item.0);
            let now_title = items
                .iter()
                .find(|item| item.0 <= moment && moment < item.1)
                .map(|item| item.2.clone())
                .unwrap_or_default();
            let next_title = items
                .iter()
                .find(|item| item.0 > moment)
                .map(|item| item.2.clone())
                .unwrap_or_default();
            (channel, (now_title, next_title))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_xmltv_time_with_offset() {
        // 2026-01-01 12:00:00 UTC
        assert_eq!(xmltv_time("20260101120000 +0000"), Some(1767268800));
        assert!(xmltv_time("20260101").is_none());
    }

    #[test]
    fn parses_programs_with_descriptions() {
        let xml = r#"<tv>
<programme channel="cnn" start="20260101120000 +0000" stop="20260101130000 +0000"><title>Midday</title><desc>News hour</desc></programme>
</tv>"#;
        let programs = parse_programs(xml);
        assert_eq!(programs.len(), 1);
        assert_eq!(programs[0].title, "Midday");
        assert_eq!(programs[0].desc, "News hour");
        assert_eq!(programs[0].start, 1767268800);
    }

    #[test]
    fn joins_now_and_next_per_channel() {
        let xml = r#"<tv>
<programme channel="cnn" start="20260101120000 +0000" stop="20260101130000 +0000"><title>Midday</title></programme>
<programme channel="cnn" start="20260101130000 +0000" stop="20260101140000 +0000"><title>Afternoon</title></programme>
</tv>"#;
        let map = epg_now_next(xml, 1767268800 + 600);
        assert_eq!(
            map.get("cnn").cloned().unwrap_or_default(),
            ("Midday".into(), "Afternoon".into())
        );
    }
}
