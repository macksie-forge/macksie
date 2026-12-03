//! Podcast Index client — credentials, request signing, and the request
//! shapes Harp uses (search, episodes, feed submission).
//!
//! CREDENTIAL DISCIPLINE (hard rule, founder order 2026-12-03): the API
//! key and secret live in a file on the machine where the Core runs. The
//! path is named in Core config (`podcast_index_credentials_path`) or the
//! `PODCAST_INDEX_CREDENTIALS_FILE` environment variable; the legacy
//! `PODCAST_INDEX_API_KEY` / `PODCAST_INDEX_API_SECRET` environment pair
//! still works for existing deployments. This module parses the file
//! BLIND: it never logs, prints, or error-reports any part of the file's
//! contents — not the values, not their lengths, not their prefixes.
//! Parse errors name only the structural problem ("no secret entry").
//!
//! Auth follows the Podcast Index public API docs: the `Authorization`
//! header is the lowercase hex SHA-1 of `key + secret + unix_timestamp`,
//! sent alongside `X-Auth-Key` and `X-Auth-Date` headers.

use crate::error::AppResult;
use serde::Deserialize;
use sha1::{Digest, Sha1};
use std::path::Path;

pub const PODCAST_INDEX_API: &str = "https://api.podcastindex.org/api/1.0";
pub const MAX_INDEX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

/// Key + secret pair. The `Debug` impl is hand-written so a credential can
/// never leak through a stray `{:?}` in a log line.
#[derive(Clone, PartialEq, Eq)]
pub struct PodcastIndexCredentials {
    key: String,
    secret: String,
}

impl std::fmt::Debug for PodcastIndexCredentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PodcastIndexCredentials(<redacted>)")
    }
}

impl PodcastIndexCredentials {
    pub fn new(key: String, secret: String) -> AppResult<Self> {
        if key.trim().is_empty() || secret.trim().is_empty() {
            return Err("Podcast Index credentials must not be empty".to_string());
        }
        Ok(Self {
            key: key.trim().to_string(),
            secret: secret.trim().to_string(),
        })
    }

    /// The three auth headers for one request at `timestamp` (unix seconds):
    /// `(X-Auth-Key, X-Auth-Date, Authorization)`. The secret itself never
    /// appears — only its SHA-1 contribution.
    pub fn auth_headers(&self, timestamp: u64) -> (String, String, String) {
        let mut hasher = Sha1::new();
        hasher.update(self.key.as_bytes());
        hasher.update(self.secret.as_bytes());
        hasher.update(timestamp.to_string().as_bytes());
        let authorization = format!("{:x}", hasher.finalize());
        (self.key.clone(), timestamp.to_string(), authorization)
    }
}

/// Parse a credentials file's text blind. Supported forms:
/// - `KEY=value` / `SECRET=value` lines (also `API_KEY=`, `PODCAST_INDEX_API_KEY=`,
///   `api_key: value`, etc. — the key name is matched case-insensitively with
///   `_`, `-`, and spaces ignored, and must end in `key` or `secret`).
/// - A JSON object with `apiKey`/`api_key`/`key` and
///   `apiSecret`/`api_secret`/`secret` members.
/// Errors describe structure only, never content.
pub fn parse_credentials_text(text: &str) -> AppResult<PodcastIndexCredentials> {
    let trimmed = text.trim();
    if trimmed.starts_with('{') {
        #[derive(Deserialize)]
        struct JsonCreds {
            #[serde(default, alias = "api_key", alias = "key")]
            api_key: Option<String>,
            #[serde(default, alias = "api_secret", alias = "secret")]
            api_secret: Option<String>,
        }
        // serde field matching is case-sensitive apart from aliases; try a
        // case-insensitive pass over the raw object first.
        let value: serde_json::Value = serde_json::from_str(trimmed)
            .map_err(|_| "Podcast Index credentials file is not valid JSON".to_string())?;
        let pick = |names: &[&str]| -> Option<String> {
            let object = value.as_object()?;
            for (k, v) in object {
                let normalized = normalize_name(k);
                if names.iter().any(|n| normalize_name(n) == normalized) {
                    if let Some(s) = v.as_str() {
                        if !s.trim().is_empty() {
                            return Some(s.trim().to_string());
                        }
                    }
                }
            }
            None
        };
        let key = pick(&["apiKey", "api_key", "key", "podcastIndexApiKey"]);
        let secret = pick(&["apiSecret", "api_secret", "secret", "podcastIndexApiSecret"]);
        if let (Some(key), Some(secret)) = (key, secret) {
            return PodcastIndexCredentials::new(key, secret);
        }
        let parsed: JsonCreds = serde_json::from_value(value)
            .map_err(|_| "Podcast Index credentials JSON has an unexpected shape".to_string())?;
        return match (parsed.api_key, parsed.api_secret) {
            (Some(key), Some(secret)) => PodcastIndexCredentials::new(key, secret),
            _ => Err(
                "Podcast Index credentials JSON needs an apiKey and an apiSecret entry"
                    .to_string(),
            ),
        };
    }

    let mut key: Option<String> = None;
    let mut secret: Option<String> = None;
    for line in trimmed.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((name, value)) = line.split_once('=').or_else(|| line.split_once(':')) else {
            continue;
        };
        let normalized = normalize_name(name);
        let value = value.trim().trim_matches('"').trim_matches('\'');
        if value.is_empty() {
            continue;
        }
        if normalized.ends_with("key") {
            key = Some(value.to_string());
        } else if normalized.ends_with("secret") {
            secret = Some(value.to_string());
        }
    }
    match (key, secret) {
        (Some(key), Some(secret)) => PodcastIndexCredentials::new(key, secret),
        (None, _) => Err("Podcast Index credentials file has no key entry".to_string()),
        (_, None) => Err("Podcast Index credentials file has no secret entry".to_string()),
    }
}

fn normalize_name(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Load credentials from a file path, blind (see module docs). A missing
/// file is `Ok(None)` — Podcast Index is simply unconfigured on this Core.
pub fn load_credentials_file(path: &Path) -> AppResult<Option<PodcastIndexCredentials>> {
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(path).map_err(|error| {
        format!(
            "Could not read the Podcast Index credentials file: {error}"
        )
    })?;
    parse_credentials_text(&text).map(Some)
}

/// Resolve credentials in priority order: an explicit credentials file
/// (argument, then `PODCAST_INDEX_CREDENTIALS_FILE`), then the legacy
/// environment pair. `Ok(None)` means unconfigured — callers answer 503
/// with plain words, never a fabricated result.
pub fn resolve_credentials(
    configured_path: Option<&str>,
) -> AppResult<Option<PodcastIndexCredentials>> {
    let env_path = std::env::var("PODCAST_INDEX_CREDENTIALS_FILE")
        .ok()
        .filter(|value| !value.trim().is_empty());
    if let Some(path) = configured_path.filter(|p| !p.trim().is_empty()).or(env_path.as_deref()) {
        if let Some(credentials) = load_credentials_file(Path::new(path))? {
            return Ok(Some(credentials));
        }
    }
    let key = std::env::var("PODCAST_INDEX_API_KEY")
        .ok()
        .filter(|value| !value.trim().is_empty());
    let secret = std::env::var("PODCAST_INDEX_API_SECRET")
        .ok()
        .filter(|value| !value.trim().is_empty());
    match (key, secret) {
        (Some(key), Some(secret)) => PodcastIndexCredentials::new(key, secret).map(Some),
        _ => Ok(None),
    }
}

/// One fully-built Podcast Index request: method, URL, and headers. Kept as
/// data so tests can pin the exact wire shape without any network, and so
/// the feed-submission path can be verified dry (built, never sent with a
/// real feed by tests).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedRequest {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
}

fn build_request(
    credentials: &PodcastIndexCredentials,
    method: &'static str,
    path: &str,
    query: &[(&str, String)],
    timestamp: u64,
) -> PreparedRequest {
    let (auth_key, auth_date, authorization) = credentials.auth_headers(timestamp);
    let query_string = query
        .iter()
        .map(|(name, value)| format!("{}={}", encode_query(name), encode_query(value)))
        .collect::<Vec<_>>()
        .join("&");
    let url = if query_string.is_empty() {
        format!("{PODCAST_INDEX_API}/{path}")
    } else {
        format!("{PODCAST_INDEX_API}/{path}?{query_string}")
    };
    PreparedRequest {
        method,
        url,
        headers: vec![
            (
                "User-Agent".to_string(),
                "Macksie-Harp/0.1 (podcast discovery)".to_string(),
            ),
            ("X-Auth-Date".to_string(), auth_date),
            ("X-Auth-Key".to_string(), auth_key),
            ("Authorization".to_string(), authorization),
        ],
    }
}

pub fn search_request(
    credentials: &PodcastIndexCredentials,
    term: &str,
    timestamp: u64,
) -> PreparedRequest {
    build_request(
        credentials,
        "GET",
        "search/byterm",
        &[("q", term.to_string())],
        timestamp,
    )
}

pub fn episodes_request(
    credentials: &PodcastIndexCredentials,
    feed_id: u64,
    timestamp: u64,
) -> PreparedRequest {
    build_request(
        credentials,
        "GET",
        "episodes/byfeedid",
        &[
            ("id", feed_id.to_string()),
            ("max", "30".to_string()),
        ],
        timestamp,
    )
}

/// The Podcast Index feed-submission request (`add/byfeedurl`, per the
/// public API docs). Building it is harmless; SENDING it registers a real
/// feed with Podcast Index, so callers must only send it for a real show
/// whose owner asked for submission.
pub fn submit_feed_request(
    credentials: &PodcastIndexCredentials,
    feed_url: &str,
    timestamp: u64,
) -> PreparedRequest {
    build_request(
        credentials,
        "GET",
        "add/byfeedurl",
        &[("url", feed_url.to_string())],
        timestamp,
    )
}

/// Send a prepared GET request and decode the JSON body, with the same
/// response-size discipline the original Harp discovery code used.
pub async fn get_json<T: for<'de> Deserialize<'de>>(
    request: &PreparedRequest,
) -> Result<T, String> {
    let mut builder = reqwest::Client::new().get(&request.url);
    for (name, value) in &request.headers {
        builder = builder.header(name.as_str(), value.as_str());
    }
    let mut response = builder
        .send()
        .await
        .map_err(|error| format!("Podcast Index request failed: {error}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Podcast Index returned {}",
            response.status()
        ));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_INDEX_RESPONSE_BYTES as u64)
    {
        return Err("Podcast Index response exceeded the size limit".to_string());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("Could not read Podcast Index response: {error}"))?
    {
        if bytes.len().saturating_add(chunk.len()) > MAX_INDEX_RESPONSE_BYTES {
            return Err("Podcast Index response exceeded the size limit".to_string());
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes)
        .map_err(|error| format!("Podcast Index response was not valid JSON: {error}"))
}

pub fn encode_query(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push('%');
            encoded.push_str(&format!("{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn fake_credentials() -> PodcastIndexCredentials {
        PodcastIndexCredentials::new("a".to_string(), "b".to_string()).expect("fake creds")
    }

    #[test]
    fn auth_header_is_the_documented_sha1_of_key_secret_timestamp() {
        // key "a" + secret "b" + timestamp "c" is not numeric, so use the
        // numeric-timestamp form: key "a", secret "b", ts 0 gives input
        // "ab0". SHA-1("ab0") is pinned here from the independent known
        // digest of that exact string.
        let credentials = fake_credentials();
        let (key, date, authorization) = credentials.auth_headers(0);
        assert_eq!(key, "a");
        assert_eq!(date, "0");
        // SHA1("ab0") = 712d036ea7c8900592530636abc1a784f0bdf8ee — computed
        // independently of this crate (sha1sum) so the test pins the wire
        // format, not the implementation's own arithmetic.
        assert_eq!(authorization, "712d036ea7c8900592530636abc1a784f0bdf8ee");
        assert_eq!(authorization.len(), 40);
    }

    #[test]
    fn parses_env_style_credentials_file_blind() {
        let credentials = parse_credentials_text(
            "# podcast index\nPODCAST_INDEX_API_KEY=fake-key-123\nPODCAST_INDEX_API_SECRET=fake-secret-456\n",
        )
        .expect("parse env form");
        let (key, _, _) = credentials.auth_headers(1_700_000_000);
        assert_eq!(key, "fake-key-123");
    }

    #[test]
    fn parses_short_key_secret_lines_and_json_form() {
        let from_lines = parse_credentials_text("KEY=jk\nSECRET=js\n").expect("short form");
        assert_eq!(from_lines.auth_headers(0).0, "jk");
        let from_json =
            parse_credentials_text(r#"{"apiKey":"json-key","apiSecret":"json-secret"}"#)
                .expect("json form");
        assert_eq!(from_json.auth_headers(0).0, "json-key");
        let from_json_snake =
            parse_credentials_text(r#"{"api_key":"sk","api_secret":"ss"}"#).expect("snake json");
        assert_eq!(from_json_snake.auth_headers(0).0, "sk");
    }

    #[test]
    fn parse_errors_name_structure_only_never_content() {
        let error = parse_credentials_text("KEY=only-a-key\n").expect_err("missing secret");
        assert!(error.contains("no secret entry"), "got: {error}");
        assert!(!error.contains("only-a-key"), "error leaked a value: {error}");
        let error = parse_credentials_text("{not json").expect_err("bad json");
        assert!(!error.contains("not json"), "error leaked content: {error}");
    }

    #[test]
    fn loads_fake_fixture_file_and_missing_file_is_unconfigured() {
        let directory = tempdir().expect("tempdir");
        let path = directory.path().join("podcastindex api.txt");
        std::fs::write(&path, "KEY=fixture-key\nSECRET=fixture-secret\n").expect("write fixture");
        let loaded = load_credentials_file(&path)
            .expect("load")
            .expect("present");
        assert_eq!(loaded.auth_headers(0).0, "fixture-key");
        let missing = load_credentials_file(&directory.path().join("absent.txt")).expect("load");
        assert!(missing.is_none());
    }

    #[test]
    fn debug_output_never_contains_the_secret_or_key() {
        let credentials =
            PodcastIndexCredentials::new("visible-key".into(), "hidden-secret".into())
                .expect("creds");
        let rendered = format!("{credentials:?}");
        assert!(!rendered.contains("visible-key"));
        assert!(!rendered.contains("hidden-secret"));
    }

    #[test]
    fn search_request_shape_matches_the_public_api() {
        let request = search_request(&fake_credentials(), "hello world", 1_700_000_000);
        assert_eq!(request.method, "GET");
        assert_eq!(
            request.url,
            "https://api.podcastindex.org/api/1.0/search/byterm?q=hello%20world"
        );
        let names: Vec<&str> = request.headers.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            vec!["User-Agent", "X-Auth-Date", "X-Auth-Key", "Authorization"]
        );
    }

    #[test]
    fn submit_feed_request_shape_is_pinned_and_carries_no_secret() {
        let credentials =
            PodcastIndexCredentials::new("submit-key".into(), "submit-secret".into())
                .expect("creds");
        let request = submit_feed_request(
            &credentials,
            "https://example.com/show/feed.xml",
            1_700_000_000,
        );
        assert_eq!(request.method, "GET");
        assert!(request
            .url
            .starts_with("https://api.podcastindex.org/api/1.0/add/byfeedurl?url="));
        assert!(request.url.contains("https%3A%2F%2Fexample.com"));
        assert!(!request.url.contains("submit-secret"));
        for (_, value) in &request.headers {
            assert!(!value.contains("submit-secret"));
        }
    }
}
