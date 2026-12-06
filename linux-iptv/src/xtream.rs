//! Xtream Codes helpers ported from `macksie-engine-024/src/tv.rs`:
//! `portal_from_fields` L1129-1158, `server_base` L1208-1229,
//! `strip_portal_path`, `path_as_port`, `api_url` L1256-1270,
//! `stream_url` L1086-1095, `container_ext`, `path_seg`, `safe_id`,
//! `clean_secret` L1116-1120.
//!
//! Network calls are intentionally NOT ported yet: Phase 1 covers pure URL
//! building + catalog JSON shaping. Live `player_api.php` login stays in a
//! later step with real provider credentials (never faked, never sampled).

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Portal {
    pub bases: Vec<String>,
    pub username: String,
    pub password: String,
}

pub fn clean_secret(raw: &str) -> Option<String> {
    let value = raw.trim();
    if value.is_empty()
        || value.len() > 80
        || value.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }
    Some(value.to_owned())
}

pub fn first_http_url(text: &str) -> Option<&str> {
    let lower = text.to_ascii_lowercase();
    let start = ["https://", "http://"]
        .iter()
        .filter_map(|prefix| lower.find(prefix))
        .min()?;
    let rest = text.get(start..)?;
    let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    let slice = rest[..end].trim_end_matches(['.', ',', ')', ';', '"', '\'']);
    if slice.len() < 8 {
        None
    } else {
        Some(slice)
    }
}

fn query_login(raw: &str) -> Option<(String, String)> {
    let with_scheme = if raw.contains("://") {
        raw.to_owned()
    } else {
        format!("http://{raw}")
    };
    let url = url::Url::parse(with_scheme.trim()).ok()?;
    let mut user = None;
    let mut pass = None;
    for (key, value) in url.query_pairs() {
        if key.eq_ignore_ascii_case("username") || key.eq_ignore_ascii_case("user") {
            user = Some(value.into_owned());
        } else if key.eq_ignore_ascii_case("password") || key.eq_ignore_ascii_case("pass") {
            pass = Some(value.into_owned());
        }
    }
    Some((user?, pass?))
}

fn labeled_login(text: &str) -> (Option<String>, Option<String>) {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let mut user = None;
    let mut pass = None;
    let mut index = 0;
    while index < tokens.len() {
        let key = tokens[index]
            .trim_matches(|c: char| !c.is_ascii_alphanumeric())
            .to_ascii_lowercase();
        let value = tokens
            .get(index + 1)
            .copied()
            .filter(|value| !value.contains("://"));
        match key.as_str() {
            "user" | "username" | "login" => {
                if let Some(value) = value {
                    user = Some(
                        value
                            .trim_matches(|c: char| c == ':' || c == '=')
                            .to_owned(),
                    );
                    index += 1;
                }
            }
            "pass" | "password" | "pwd" => {
                if let Some(value) = value {
                    pass = Some(
                        value
                            .trim_matches(|c: char| c == ':' || c == '=')
                            .to_owned(),
                    );
                    index += 1;
                }
            }
            _ => {}
        }
        index += 1;
    }
    (user, pass)
}

fn desktop_host_ok(url: &url::Url) -> bool {
    matches!(url.scheme(), "http" | "https") && url.host_str().is_some()
}

/// Desktop `server_base`: same portal-path stripping as the engine, but the
/// user's own host (LAN included) is accepted.
pub fn server_base(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 500 {
        return None;
    }
    let with_scheme = if trimmed.contains("://") {
        trimmed.to_owned()
    } else {
        format!("http://{trimmed}")
    };
    let mut url = url::Url::parse(&with_scheme).ok()?;
    if !desktop_host_ok(&url) {
        return None;
    }
    let explicit = url.port();
    let path = strip_portal_path(url.path());
    if let Some(port) = path_as_port(&path) {
        if explicit.is_none() || explicit == Some(port) {
            if url.set_port(Some(port)).is_err() {
                return None;
            }
            url.set_path("/");
        } else {
            url.set_path(&path);
        }
    } else {
        url.set_path(if path.is_empty() { "/" } else { &path });
    }
    url.set_query(None);
    url.set_fragment(None);
    Some(url.to_string().trim_end_matches('/').to_owned())
}

fn strip_portal_path(path: &str) -> String {
    let mut path = path.trim_end_matches('/').to_owned();
    loop {
        let lower = path.to_ascii_lowercase();
        let mut cut = None;
        for end in [
            "/player_api.php",
            "/get.php",
            "/xmltv.php",
            "/panel_api.php",
            "/portal.php",
        ] {
            if lower.ends_with(end) {
                cut = Some(path.len() - end.len());
                break;
            }
        }
        let Some(at) = cut else { break };
        path.truncate(at);
        while path.ends_with('/') {
            path.pop();
        }
    }
    path
}

fn path_as_port(path: &str) -> Option<u16> {
    let segment = path.trim_matches('/');
    if segment.is_empty()
        || segment.contains('/')
        || !segment.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let port: u16 = segment.parse().ok()?;
    if port == 0 {
        None
    } else {
        Some(port)
    }
}

/// The server line, the two fields, or one pasted note from the provider.
pub fn portal_from_fields(
    server: &str,
    username: &str,
    password: &str,
) -> Result<Portal, &'static str> {
    let server = server.trim();
    if server.is_empty() {
        return Err("address");
    }
    let url_text = first_http_url(server).unwrap_or(server);
    let mut user = clean_secret(username);
    let mut pass = clean_secret(password);
    if user.is_none() || pass.is_none() {
        if let Some((from_url_user, from_url_pass)) = query_login(url_text) {
            if user.is_none() {
                user = clean_secret(&from_url_user);
            }
            if pass.is_none() {
                pass = clean_secret(&from_url_pass);
            }
        }
    }
    if user.is_none() || pass.is_none() {
        let (labeled_user, labeled_pass) = labeled_login(server);
        if user.is_none() {
            if let Some(labeled_user) = labeled_user {
                user = clean_secret(&labeled_user);
            }
        }
        if pass.is_none() {
            if let Some(labeled_pass) = labeled_pass {
                pass = clean_secret(&labeled_pass);
            }
        }
    }
    let username = user.ok_or("login")?;
    let password = pass.ok_or("login")?;
    let base = server_base(url_text).ok_or("address")?;
    let mut bases = vec![base.clone()];
    if let Ok(mut url) = url::Url::parse(&base) {
        if url.path() != "/" && !url.path().is_empty() {
            url.set_path("/");
            let origin = url.to_string().trim_end_matches('/').to_owned();
            if origin != base {
                bases.push(origin);
            }
        }
    }
    Ok(Portal {
        bases,
        username,
        password,
    })
}

pub fn api_url(
    base: &str,
    username: &str,
    password: &str,
    action: Option<&str>,
    extra: &[(&str, &str)],
) -> Result<String, &'static str> {
    let mut url = url::Url::parse(base).map_err(|_| "address")?;
    let prefix = url.path().trim_end_matches('/').to_owned();
    let path = if prefix.is_empty() || prefix == "/" {
        "/player_api.php".into()
    } else {
        format!("{prefix}/player_api.php")
    };
    url.set_path(&path);
    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("username", username);
        pairs.append_pair("password", password);
        if let Some(action) = action {
            pairs.append_pair("action", action);
        }
        for (key, value) in extra {
            pairs.append_pair(key, value);
        }
    }
    if !desktop_host_ok(&url) {
        return Err("address");
    }
    Ok(url.to_string())
}

pub fn safe_id(id: &str) -> bool {
    (1..=32).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub fn container_ext(section: &str, container: &str) -> String {
    if section == "live" {
        return "m3u8".into();
    }
    let cleaned = container
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase();
    if (1..=8).contains(&cleaned.len()) && cleaned.chars().all(|c| c.is_ascii_alphanumeric()) {
        cleaned
    } else {
        "mp4".into()
    }
}

fn path_seg(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct Creds {
    pub base: String,
    pub username: String,
    pub password: String,
}

pub fn stream_url(
    creds: &Creds,
    section: &str,
    stream_id: &str,
    container: &str,
) -> Option<String> {
    if !safe_id(stream_id) {
        return None;
    }
    let kind = match section {
        "movie" => "movie",
        "series" => "series",
        "live" => "live",
        _ => return None,
    };
    let ext = container_ext(section, container);
    let user = path_seg(&creds.username);
    let pass = path_seg(&creds.password);
    if user.is_empty() || pass.is_empty() {
        return None;
    }
    Some(format!(
        "{}/{kind}/{user}/{pass}/{stream_id}.{ext}",
        creds.base.trim_end_matches('/')
    ))
}

/// Category id -> name map from a `get_*_categories` JSON body.
/// Base64-tolerant titles mirror the engine (`category_map`).
pub fn category_map(body: &[u8]) -> std::collections::HashMap<String, String> {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(body) else {
        return Default::default();
    };
    let items = if let Some(list) = value.as_array() {
        list.clone()
    } else if let Some(list) = value.get("categories").and_then(|v| v.as_array()) {
        list.clone()
    } else {
        return Default::default();
    };
    let mut out = std::collections::HashMap::new();
    for item in items {
        let id = item
            .get("category_id")
            .and_then(|v| v.as_str())
            .or_else(|| item.get("category_id").and_then(|v| v.as_i64().map(|_| "")))
            .unwrap_or("");
        let id = if id.is_empty() {
            item.get("category_id")
                .map(|v| v.to_string().trim_matches('"').to_owned())
                .unwrap_or_default()
        } else {
            id.to_owned()
        };
        let name = item
            .get("category_name")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let name = decode_b64(name).unwrap_or_else(|| name.to_owned());
        if !id.is_empty() && !name.is_empty() {
            out.insert(id, name);
        }
    }
    out
}

fn decode_b64(raw: &str) -> Option<String> {
    use base64::Engine;
    let text = raw.trim();
    if text.len() < 8 || !text.len().is_multiple_of(4) {
        return None;
    }
    if !text
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'=')
    {
        return None;
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(text)
        .ok()?;
    let decoded = String::from_utf8(bytes).ok()?;
    if decoded
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return None;
    }
    Some(decoded)
}

pub fn xtream_text(raw: &str, max: usize) -> String {
    let mut text = raw.trim().to_owned();
    for _ in 0..2 {
        let Some(next) = decode_b64(&text) else {
            break;
        };
        if next.trim().is_empty() {
            break;
        }
        text = next;
    }
    crate::m3u::clip(&text, max)
}

fn field(value: &serde_json::Value, key: &str) -> String {
    match &value[key] {
        serde_json::Value::String(text) => text.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(on) => {
            if *on {
                "1".into()
            } else {
                "0".into()
            }
        }
        _ => String::new(),
    }
}

/// Login check for a `player_api.php` response body (engine `provider_ok`).
pub fn provider_ok(body: &[u8]) -> bool {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(body) else {
        return false;
    };
    let info = &value["user_info"];
    if info.is_null() {
        return false;
    }
    match &info["auth"] {
        serde_json::Value::Number(n) => n.as_i64() == Some(1),
        serde_json::Value::String(s) => s == "1" || s.eq_ignore_ascii_case("true"),
        serde_json::Value::Bool(on) => *on,
        serde_json::Value::Null => info["status"]
            .as_str()
            .is_some_and(|s| s.eq_ignore_ascii_case("active")),
        _ => false,
    }
}

/// Catalog rows from a `get_*_streams` body (engine `catalog_rows`).
/// `stream_url` is left empty; callers build it with [`stream_url`].
pub fn catalog_rows(
    body: &[u8],
    section: &str,
    cats: &std::collections::HashMap<String, String>,
) -> Vec<crate::m3u::ChannelDraft> {
    let Ok(list) = serde_json::from_slice::<Vec<serde_json::Value>>(body) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let fallback = match section {
        "movie" => "Movies",
        "series" => "Series",
        _ => "Channels",
    };
    for item in list {
        let id_key = if section == "series" {
            "series_id"
        } else {
            "stream_id"
        };
        let stream_id = field(&item, id_key);
        if !safe_id(&stream_id) {
            continue;
        }
        let group = cats
            .get(&field(&item, "category_id"))
            .cloned()
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| fallback.into());
        let name = xtream_text(&field(&item, "name"), 120);
        let logo_raw = if section == "series" {
            field(&item, "cover")
        } else {
            field(&item, "stream_icon")
        };
        let container = if section == "live" {
            "m3u8".into()
        } else {
            let raw = field(&item, "container_extension")
                .trim()
                .trim_start_matches('.')
                .to_ascii_lowercase();
            if (1..=8).contains(&raw.len()) && raw.chars().all(|c| c.is_ascii_alphanumeric()) {
                raw
            } else if section == "movie" {
                "mp4".into()
            } else {
                String::new()
            }
        };
        out.push(crate::m3u::ChannelDraft {
            name: if name.is_empty() {
                format!("Channel {}", out.len() + 1)
            } else {
                name
            },
            group: crate::m3u::clip(&group, 80),
            logo: crate::m3u::desktop_absolute(&logo_raw, None)
                .filter(|u| u.len() <= 500)
                .unwrap_or_default(),
            tvg_id: crate::m3u::clip(&field(&item, "epg_channel_id"), 80),
            section: section.into(),
            stream_id,
            container,
            plot: xtream_text(&field(&item, "plot"), 400),
            rating: crate::m3u::clip(&field(&item, "rating"), 16),
            number: field(&item, "num")
                .parse()
                .unwrap_or((out.len() + 1) as i64),
            ..Default::default()
        });
    }
    out
}

/// `(season, episode, title, stream_id, container, plot)` (engine `parse_episodes`).
pub fn parse_episodes(body: &[u8]) -> Vec<(i64, i64, String, String, String, String)> {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let Some(episodes) = value.get("episodes").and_then(|item| item.as_object()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (season_key, list) in episodes {
        let Some(list) = list.as_array() else {
            continue;
        };
        let season = season_key.parse().unwrap_or(1).max(1);
        for item in list {
            let stream_id = field(item, "id");
            if !safe_id(&stream_id) {
                continue;
            }
            let episode = field(item, "episode_num").parse().unwrap_or(1).max(1);
            let title = xtream_text(&field(item, "title"), 120);
            let raw = field(item, "container_extension")
                .trim()
                .trim_start_matches('.')
                .to_ascii_lowercase();
            let container =
                if (1..=8).contains(&raw.len()) && raw.chars().all(|c| c.is_ascii_alphanumeric()) {
                    raw
                } else {
                    "mp4".into()
                };
            let plot = item
                .get("info")
                .map(|info| xtream_text(&field(info, "plot"), 400))
                .unwrap_or_default();
            out.push((season, episode, title, stream_id, container, plot));
        }
    }
    out
}

/// `(now_title, next_title)` from a `get_short_epg` body (engine `parse_short_epg`).
pub fn parse_short_epg(body: &[u8], moment: i64) -> (String, String) {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(body) else {
        return (String::new(), String::new());
    };
    let Some(list) = value.get("epg_listings").and_then(|item| item.as_array()) else {
        return (String::new(), String::new());
    };
    let mut items: Vec<(i64, i64, String)> = Vec::new();
    for item in list {
        let start = field(item, "start_timestamp").parse().unwrap_or(0);
        let stop = field(item, "stop_timestamp").parse().unwrap_or(0);
        let title = xtream_text(&field(item, "title"), 120);
        if start > 0 && !title.is_empty() {
            items.push((start, stop, title));
        }
    }
    items.sort_by_key(|item| item.0);
    for (index, (start, stop, title)) in items.iter().enumerate() {
        if *start <= moment && moment < (*stop).max(*start + 1) {
            let next = items
                .get(index + 1)
                .map(|item| item.2.clone())
                .unwrap_or_default();
            return (title.clone(), next);
        }
    }
    if let Some(upcoming) = items.iter().find(|item| item.0 > moment) {
        return (String::new(), upcoming.2.clone());
    }
    items
        .last()
        .map(|item| (item.2.clone(), String::new()))
        .unwrap_or_default()
}

/// Single catalog bodies run large on big providers (22MB+ seen in the wild).
const MAX_CATALOG: usize = 64 * 1024 * 1024;

async fn get_bytes(url: &str, timeout_secs: u64) -> Result<Vec<u8>, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(timeout_secs))
        .user_agent("macksie-iptv/0.1")
        .build()
        .map_err(|e| format!("http client: {e}"))?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("request failed: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("server replied {}", response.status()));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("read failed: {e}"))?;
    if bytes.len() > MAX_CATALOG {
        return Err("catalog too large".into());
    }
    Ok(bytes.to_vec())
}

#[derive(Debug, Default)]
pub struct XtreamCatalog {
    pub live: Vec<crate::m3u::ChannelDraft>,
    pub movies: Vec<crate::m3u::ChannelDraft>,
    pub series: Vec<crate::m3u::ChannelDraft>,
}

/// Authenticate and pull live + VOD + series catalogs. Real network against
/// the user's own provider; errors are reported, never faked.
pub async fn fetch_catalog(
    base: &str,
    username: &str,
    password: &str,
) -> Result<XtreamCatalog, String> {
    let login_url = api_url(base, username, password, None, &[]).map_err(|e| e.to_string())?;
    let login_body = get_bytes(&login_url, 12).await?;
    if !provider_ok(&login_body) {
        return Err("provider rejected the login".into());
    }
    let mut catalog = XtreamCatalog::default();
    for (section, cats_action, streams_action) in [
        ("live", "get_live_categories", "get_live_streams"),
        ("movie", "get_vod_categories", "get_vod_streams"),
        ("series", "get_series_categories", "get_series"),
    ] {
        let cats_url =
            api_url(base, username, password, Some(cats_action), &[]).map_err(|e| e.to_string())?;
        let cats = match get_bytes(&cats_url, 20).await {
            Ok(body) => category_map(&body),
            Err(_) => std::collections::HashMap::new(),
        };
        let streams_url = api_url(base, username, password, Some(streams_action), &[])
            .map_err(|e| e.to_string())?;
        let rows = match get_bytes(&streams_url, 20).await {
            Ok(body) => catalog_rows(&body, section, &cats),
            Err(e) => {
                if section == "live" {
                    return Err(e);
                }
                Vec::new()
            }
        };
        match section {
            "live" => catalog.live = rows,
            "movie" => catalog.movies = rows,
            _ => catalog.series = rows,
        }
    }
    let creds = Creds {
        base: base.into(),
        username: username.into(),
        password: password.into(),
    };
    for row in catalog
        .live
        .iter_mut()
        .chain(catalog.movies.iter_mut())
        .chain(catalog.series.iter_mut())
    {
        row.stream_url =
            stream_url(&creds, &row.section, &row.stream_id, &row.container).unwrap_or_default();
    }
    Ok(catalog)
}

/// `xmltv.php` address for a panel, mirroring [`api_url`]'s prefix handling.
pub fn xmltv_url(base: &str, username: &str, password: &str) -> Result<String, &'static str> {
    let mut url = url::Url::parse(base).map_err(|_| "address")?;
    let prefix = url.path().trim_end_matches('/').to_owned();
    let path = if prefix.is_empty() || prefix == "/" {
        "/xmltv.php".into()
    } else {
        format!("{prefix}/xmltv.php")
    };
    url.set_path(&path);
    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("username", username);
        pairs.append_pair("password", password);
    }
    if !desktop_host_ok(&url) {
        return Err("address");
    }
    Ok(url.to_string())
}

const MAX_XMLTV: usize = 128 * 1024 * 1024;

/// Full XMLTV document from an `xmltv.php` URL (real provider data).
pub async fn fetch_xmltv(url: &str) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .user_agent("macksie-iptv/0.1")
        .build()
        .map_err(|e| format!("http client: {e}"))?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("guide request failed: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("guide server replied {}", response.status()));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("guide read failed: {e}"))?;
    if bytes.len() > MAX_XMLTV {
        return Err("guide too large".into());
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Episode list for one series (`get_series_info` + [`parse_episodes`]).
pub async fn fetch_episodes(
    base: &str,
    username: &str,
    password: &str,
    series_id: &str,
) -> Result<Vec<(i64, i64, String, String, String, String)>, String> {
    if !safe_id(series_id) {
        return Err("bad series id".into());
    }
    let url = api_url(
        base,
        username,
        password,
        Some("get_series_info"),
        &[("series_id", series_id)],
    )
    .map_err(|e| e.to_string())?;
    let body = get_bytes(&url, 20).await?;
    Ok(parse_episodes(&body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_base_strips_player_api_and_keeps_port_path() {
        assert_eq!(
            server_base("http://example.com:8080/player_api.php").as_deref(),
            Some("http://example.com:8080")
        );
        assert_eq!(
            server_base("example.com/8080").as_deref(),
            Some("http://example.com:8080")
        );
    }

    #[test]
    fn portal_accepts_pasted_provider_note() {
        let portal = portal_from_fields(
            "http://example.com:8080 username alice password s3cret",
            "",
            "",
        )
        .expect("portal");
        assert_eq!(portal.username, "alice");
        assert_eq!(portal.password, "s3cret");
        assert!(portal.bases[0].starts_with("http://example.com"));
    }

    #[test]
    fn stream_url_shapes_match_engine() {
        let creds = Creds {
            base: "http://example.com:8080".into(),
            username: "alice".into(),
            password: "s3cret".into(),
        };
        assert_eq!(
            stream_url(&creds, "live", "123", "ts"),
            Some("http://example.com:8080/live/alice/s3cret/123.m3u8".into())
        );
        assert_eq!(stream_url(&creds, "live", "no spaces", "ts"), None);
    }

    #[test]
    fn api_url_appends_action() {
        let url = api_url(
            "http://example.com:8080",
            "alice",
            "s3cret",
            Some("get_live_streams"),
            &[],
        )
        .unwrap();
        assert!(url.contains("player_api.php"));
        assert!(url.contains("get_live_streams"));
    }

    #[test]
    fn catalog_rows_shape_matches_engine() {
        let cats: std::collections::HashMap<String, String> =
            [("1".to_owned(), "News".to_owned())].into();
        let body = br#"[{"stream_id":42,"name":"CNN","stream_icon":"http://example.com/a.png","epg_channel_id":"cnn","category_id":"1","num":7,"rating":"4.5"}]"#;
        let rows = catalog_rows(body, "live", &cats);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, "CNN");
        assert_eq!(rows[0].group, "News");
        assert_eq!(rows[0].stream_id, "42");
        assert_eq!(rows[0].container, "m3u8");
        assert_eq!(rows[0].tvg_id, "cnn");
    }

    #[test]
    fn provider_ok_checks_auth_flag() {
        assert!(provider_ok(
            br#"{"user_info":{"auth":1,"status":"Active"}}"#
        ));
        assert!(!provider_ok(br#"{"user_info":{"auth":0}}"#));
        assert!(!provider_ok(br#"{}"#));
    }

    #[test]
    fn parses_episodes_per_season() {
        let body = br#"{"episodes":{"1":[{"id":"900","episode_num":2,"title":"Pilot","container_extension":"mp4","info":{"plot":"Begins"}}]}}"#;
        let eps = parse_episodes(body);
        assert_eq!(eps.len(), 1);
        assert_eq!(eps[0].0, 1);
        assert_eq!(eps[0].1, 2);
        assert_eq!(eps[0].2, "Pilot");
        assert_eq!(eps[0].3, "900");
    }

    #[test]
    fn short_epg_picks_now_and_next() {
        let now = 1_700_000_000i64;
        let body = format!(
            r#"{{"epg_listings":[{{"start_timestamp":"{}","stop_timestamp":"{}","title":"Now Show"}},{{"start_timestamp":"{}","stop_timestamp":"{}","title":"Next Show"}}]}}"#,
            now - 100,
            now + 100,
            now + 100,
            now + 200
        );
        let (current, next) = parse_short_epg(body.as_bytes(), now);
        assert_eq!(current, "Now Show");
        assert_eq!(next, "Next Show");
    }
}
