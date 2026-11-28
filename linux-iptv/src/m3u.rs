//! M3U/M3U8 parsing ported from `macksie-engine-024/src/tv.rs`
//! (`parse_m3u` L191-226, `attr` L228-234, `extinf_name` L236-244,
//! `absolute` L178-187, `is_playlist` L678-683).
//!
//! Server divergence is isolated here: [`absolute`] keeps the engine rule
//! (public http(s) only) so engine unit expectations still hold; desktop
//! callers that must allow LAN playlists use [`desktop_absolute`].

pub const MAX_CHANNELS: usize = 20_000;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChannelDraft {
    pub name: String,
    pub group: String,
    pub logo: String,
    pub stream_url: String,
    pub tvg_id: String,
    pub section: String,
    pub number: i64,
    /// Xtream catalog fields (empty for M3U rows).
    pub stream_id: String,
    pub container: String,
    pub plot: String,
    pub rating: String,
}

pub fn clip(value: &str, max: usize) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .take(max)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn acceptable(url: &url::Url) -> bool {
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return false;
    }
    // Engine rule: public hosts only (SSRF guard). Kept verbatim for parity.
    match url.host() {
        Some(url::Host::Ipv4(_)) | Some(url::Host::Ipv6(_)) => {
            // Without the engine's network crate here, resolve conservatively:
            // accept literal IPs only when they are not loopback/link-local.
            let host = url.host_str().unwrap_or("");
            !(host.starts_with("127.")
                || host == "::1"
                || host.starts_with("10.")
                || host.starts_with("192.168.")
                || host.starts_with("169.254."))
        }
        Some(url::Host::Domain(host)) => {
            let host = host.trim_matches(|c| c == '[' || c == ']');
            !host.is_empty()
                && !host.eq_ignore_ascii_case("localhost")
                && !host.to_ascii_lowercase().ends_with(".local")
        }
        None => false,
    }
}

/// Desktop rule: the user typed this provider address themselves, so LAN and
/// loopback http(s) are allowed. Still rejects non-http(s) and userinfo.
pub fn desktop_acceptable(url: &url::Url) -> bool {
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return false;
    }
    match url.host_str() {
        Some(h) => !h.trim_matches(|c| c == '[' || c == ']').is_empty(),
        None => false,
    }
}

fn absolute_with(raw: &str, base: Option<&url::Url>, public_only: bool) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let url = if raw.starts_with("http://") || raw.starts_with("https://") {
        url::Url::parse(raw).ok()?
    } else {
        base?.join(raw).ok()?
    };
    let ok = if public_only {
        acceptable(&url)
    } else {
        desktop_acceptable(&url)
    };
    ok.then(|| url.to_string())
}

#[allow(dead_code)]
fn absolute(raw: &str, base: Option<&url::Url>) -> Option<String> {
    absolute_with(raw, base, true)
}

/// Desktop-tolerant resolver: allows the user's own LAN/local playlists.
pub fn desktop_absolute(raw: &str, base: Option<&url::Url>) -> Option<String> {
    absolute_with(raw, base, false)
}

pub fn attr(line: &str, key: &str) -> String {
    let marker = format!("{key}=\"");
    line.find(&marker)
        .and_then(|start| {
            let rest = &line[start + marker.len()..];
            rest.find('"').map(|end| rest[..end].to_owned())
        })
        .unwrap_or_default()
}

pub fn extinf_name(line: &str) -> String {
    let mut quoted = false;
    let mut comma = None;
    for (i, c) in line.char_indices() {
        if c == '"' {
            quoted = !quoted;
        }
        if c == ',' && !quoted {
            comma = Some(i);
        }
    }
    comma
        .map(|i| line[i + 1..].trim().to_owned())
        .unwrap_or_default()
}

/// Channels in an M3U playlist. Relative addresses resolve against `base`.
/// Private and non-http addresses are left out (engine parity).
pub fn parse_m3u(body: &str, base: &str) -> Vec<ChannelDraft> {
    parse_m3u_with(body, base, true)
}

/// Desktop variant: same grammar, but LAN/local stream hosts are kept.
pub fn parse_m3u_desktop(body: &str, base: &str) -> Vec<ChannelDraft> {
    parse_m3u_with(body, base, false)
}

fn parse_m3u_with(body: &str, base: &str, public_only: bool) -> Vec<ChannelDraft> {
    let base = url::Url::parse(base).ok();
    let mut out = Vec::new();
    let mut pending: Option<(String, String, String, String)> = None;
    for line in body.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(info) = line.strip_prefix("#EXTINF:") {
            let name = extinf_name(info);
            pending = Some((
                clip(&name, 120),
                clip(&attr(info, "group-title"), 80),
                clip(&attr(info, "tvg-logo"), 500),
                clip(&attr(info, "tvg-id"), 80),
            ));
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        let Some((name, group, logo, tvg_id)) = pending.take() else {
            continue;
        };
        let Some(stream_url) = absolute_with(line, base.as_ref(), public_only) else {
            continue;
        };
        if stream_url.len() > 2000 {
            continue;
        }
        let logo = absolute_with(&logo, base.as_ref(), public_only)
            .filter(|u| u.len() <= 500)
            .unwrap_or_default();
        let number = (out.len() + 1) as i64;
        out.push(ChannelDraft {
            name: if name.is_empty() {
                format!("Channel {number}")
            } else {
                name
            },
            group: if group.is_empty() {
                "Channels".into()
            } else {
                group
            },
            logo,
            stream_url,
            tvg_id,
            section: "live".into(),
            number,
            ..Default::default()
        });
        if out.len() >= MAX_CHANNELS {
            break;
        }
    }
    out
}

pub fn is_playlist(content_type: &str, body: &[u8]) -> bool {
    let raw = content_type.to_ascii_lowercase();
    if raw.contains("mpegurl") || raw.contains("m3u") {
        return true;
    }
    let start = body
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(0);
    body[start..].starts_with(b"#EXTM3U")
        || body[start..].starts_with(b"#EXTINF")
        || body[start..].starts_with(b"#EXT-X-")
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "http://example.com/list.m3u";

    #[test]
    fn parses_extinf_with_group_and_logo() {
        let body = "#EXTM3U\n#EXTINF:-1 group-title=\"News\" tvg-logo=\"http://example.com/a.png\" tvg-id=\"cnn\",CNN\nhttp://example.com/cnn.m3u8\n";
        let rows = parse_m3u(body, BASE);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, "CNN");
        assert_eq!(rows[0].group, "News");
        assert_eq!(rows[0].logo, "http://example.com/a.png");
        assert_eq!(rows[0].tvg_id, "cnn");
    }

    #[test]
    fn drops_private_and_non_http_like_engine() {
        let body = "#EXTM3U\n#EXTINF:-1,Local\nhttp://192.168.1.10/stream\n#EXTINF:-1,File\nfile:///tmp/x.ts\n#EXTINF:-1,Ok\nhttp://example.com/ok.ts\n";
        let rows = parse_m3u(body, BASE);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, "Ok");
    }

    #[test]
    fn desktop_variant_keeps_lan_hosts() {
        let body = "#EXTM3U\n#EXTINF:-1,Lan\nhttp://192.168.1.10/stream\n";
        let rows = parse_m3u_desktop(body, "http://192.168.1.10/list.m3u");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].stream_url, "http://192.168.1.10/stream");
    }

    #[test]
    fn resolves_relative_urls_and_skips_orphan_lines() {
        let body = "#EXTM3U\nhttp://example.com/orphan.ts\n#EXTINF:-1,Rel\nstream/ch1.m3u8\n";
        let rows = parse_m3u(body, BASE);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].stream_url, "http://example.com/stream/ch1.m3u8");
    }

    #[test]
    fn detects_playlists_by_header_or_prefix() {
        assert!(is_playlist("application/vnd.apple.mpegurl", b"whatever"));
        assert!(is_playlist("text/plain", b"#EXTM3U\n..."));
        assert!(!is_playlist("video/mp2t", b"\x00\x01\x02"));
    }
}
