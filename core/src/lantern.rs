//! Lantern — the public-pages proxy road (Run #4, Lane 4).
//!
//! Step 4 of Lantern's link-opening ranking, built into the Core:
//! a public, logged-out page may be fetched through this Core when
//! the earlier roads (native window, opt-in remote stream, allowed
//! iframe) do not serve. The clients (desktop `lantern.js`,
//! Android `LanternLogic.kt`) already encode the refusal rules in
//! their plan code; this module is the server road, and it enforces
//! the same rules again server-side — the client is never trusted.
//!
//! The rules, in plain words:
//!   * http and https addresses only.
//!   * A signed-in-looking address is refused: auth-shaped path
//!     segments or credential-shaped query keys, mirroring
//!     `looksAuthenticated` in the client plan code, plus any
//!     userinfo (`https://user:pass@…`) in the address itself.
//!   * Macksie addresses are refused: this node's own world is the
//!     member's signed-in world and never travels through a proxy.
//!   * Own-node and private addresses are refused: `localhost`,
//!     `*.local` names, and loopback / private / link-local IP
//!     literals. (A lab Core may set `lantern_proxy_allow_loopback`
//!     in its config to allow loopback literals only, so tests can
//!     stand up a local fixture page; it is off by default and
//!     never widens to private LAN addresses.)
//!   * `.onion` addresses are refused: they open only in Tor mode,
//!     and no Tor transport exists yet — this road is not Tor and
//!     never pretends to be.
//!   * Nothing of the member's is forwarded: the fetch carries no
//!     Authorization, no Cookie, and no session header of any kind
//!     — the request is built from scratch here, so there is
//!     nothing to leak. The response's `Set-Cookie` is stripped:
//!     a proxied page sets no cookies through this road.
//!   * The page must answer within the timeout and under the size
//!     cap, in plain-words refusals when it does not.
//!   * Redirects are followed by hand (at most 5), and every
//!     redirect target is checked against these same rules — a
//!     public page may not bounce the proxy somewhere refused.

use std::time::Duration;

/// The largest page the proxy will carry, in bytes (2 MiB). A
/// bigger answer is refused in plain words, never truncated into
/// a half-page the member cannot tell from a whole one.
pub const MAX_PROXY_BYTES: usize = 2 * 1024 * 1024;

/// How long the proxy waits for a page, start to finish.
pub const PROXY_TIMEOUT: Duration = Duration::from_secs(10);

/// Redirects followed before the road gives up, in plain words.
const MAX_REDIRECTS: usize = 5;

/// A page carried back through the proxy road. Only the status,
/// the content type, and the body cross — response headers such
/// as `Set-Cookie` are deliberately not carried at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxiedPage {
    pub status: u16,
    pub content_type: Option<String>,
    pub body: String,
    /// The address the body actually came from, after redirects.
    pub final_url: String,
}

/// Hosts that are Macksie itself — the same rule the client plan
/// code encodes (`isMacksieHost` in lantern.js / LanternLogic.kt).
fn is_macksie_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    h == "macksie.com" || h.ends_with(".macksie.com")
}

fn is_onion_host(host: &str) -> bool {
    host.to_ascii_lowercase().ends_with(".onion")
}

/// Does this address look like a signed-in / authenticated page?
/// The same heuristic the client plan code encodes, mirrored
/// exactly: auth-shaped path segments or credential-shaped query
/// keys. When in doubt it answers true, which only ever REFUSES
/// the proxy road — the safe direction.
fn looks_authenticated(url: &reqwest::Url) -> bool {
    let path = url.path().to_ascii_lowercase();
    const AUTH_SEGMENTS: [&str; 11] = [
        "login", "log-in", "signin", "sign-in", "signup", "sign-up", "account", "oauth", "auth",
        "session", "sso",
    ];
    if path
        .split('/')
        .any(|segment| AUTH_SEGMENTS.contains(&segment))
    {
        return true;
    }
    const AUTH_KEYS: [&str; 9] = [
        "token",
        "access_token",
        "session",
        "sessionid",
        "auth",
        "code",
        "api_key",
        "apikey",
        "password",
    ];
    url.query_pairs()
        .any(|(key, _)| AUTH_KEYS.contains(&key.to_ascii_lowercase().as_str()))
}

/// Check one address against the proxy road's rules. `Ok(())`
/// means the road may fetch it; `Err` is the plain-words refusal
/// the member sees. Every redirect target is checked through
/// this same door.
pub fn check_proxy_target(url: &reqwest::Url, allow_loopback: bool) -> Result<(), String> {
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err(
            "Lantern's proxy only opens http and https addresses — that address uses a different kind, so it was not opened."
                .to_string(),
        );
    }
    let host = url
        .host_str()
        .ok_or_else(|| "That address could not be read. Check it and try again.".to_string())?
        .to_string();
    if is_onion_host(&host) {
        return Err(
            "That is a .onion address. It opens only in Tor mode, and no Tor transport is installed yet — the public-pages proxy is not Tor and will not open it directly."
                .to_string(),
        );
    }
    if is_macksie_host(&host) {
        return Err(
            "Macksie addresses are never opened through the public-pages proxy — they are your own signed-in world, and a signed-in session is never proxied."
                .to_string(),
        );
    }
    if !url.username().is_empty() || url.password().is_some() || looks_authenticated(url) {
        return Err(
            "This looks like a signed-in page, so the public-pages proxy will not open it — a signed-in session is never proxied."
                .to_string(),
        );
    }
    // Own-node and private addresses: the proxy must never become
    // a road into this machine or the home network.
    let lowered = host.to_ascii_lowercase();
    if lowered == "localhost" || lowered.ends_with(".local") {
        return Err(
            "That address points at this node's own addresses, so the public-pages proxy will not open it."
                .to_string(),
        );
    }
    let ip_text = lowered.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = ip_text.parse::<std::net::IpAddr>() {
        let loopback_ok = allow_loopback && ip.is_loopback();
        let private = match ip {
            std::net::IpAddr::V4(v4) => {
                v4.is_private() || v4.is_link_local() || v4.is_unspecified()
            }
            std::net::IpAddr::V6(v6) => {
                v6.is_unique_local() || v6.is_unicast_link_local() || v6.is_unspecified()
            }
        };
        if (ip.is_loopback() && !loopback_ok) || private {
            return Err(
                "That address points at this node's own addresses, so the public-pages proxy will not open it."
                    .to_string(),
            );
        }
    }
    Ok(())
}

/// Fetch a public logged-out page through the proxy road.
///
/// The request is built from scratch: a plain `Accept` and a
/// Lantern user-agent, and nothing else — no Authorization, no
/// Cookie, no session header exists in this function to forward.
/// Redirects are followed by hand so every target is re-checked.
pub async fn fetch_public_page(raw_url: &str, allow_loopback: bool) -> Result<ProxiedPage, String> {
    let mut url = reqwest::Url::parse(raw_url)
        .map_err(|_| "That address could not be read. Check it and try again.".to_string())?;
    let client = reqwest::Client::builder()
        .timeout(PROXY_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|error| format!("The proxy could not start: {error}"))?;
    let mut redirects = 0usize;
    loop {
        check_proxy_target(&url, allow_loopback)?;
        let response = client
            .get(url.clone())
            .header(reqwest::header::ACCEPT, "text/html,application/xhtml+xml,text/plain;q=0.9,*/*;q=0.5")
            .header(reqwest::header::USER_AGENT, "Macksie Lantern proxy")
            .send()
            .await
            .map_err(|error| {
                if error.is_timeout() {
                    "That page took too long to answer, so the proxy gave up waiting.".to_string()
                } else {
                    "That page could not be reached through the proxy.".to_string()
                }
            })?;
        let status = response.status();
        if status.is_redirection() {
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .map(|value| value.to_string());
            let Some(location) = location else {
                return Err("That page tried to send the proxy elsewhere without saying where.".to_string());
            };
            if redirects >= MAX_REDIRECTS {
                return Err("That page kept sending the proxy elsewhere, so the proxy stopped following.".to_string());
            }
            redirects += 1;
            url = url
                .join(&location)
                .map_err(|_| "That page sent the proxy to an address that could not be read.".to_string())?;
            continue;
        }
        if let Some(length) = response.content_length() {
            if length > MAX_PROXY_BYTES as u64 {
                return Err(
                    "That page is too large for the public-pages proxy, so it was not carried."
                        .to_string(),
                );
            }
        }
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(|value| value.to_string());
        // Set-Cookie and every other response header end here:
        // only the status, content type, and body are carried.
        let mut bytes: Vec<u8> = Vec::new();
        let mut response = response;
        loop {
            let chunk = response.chunk().await.map_err(|_| {
                "That page stopped answering partway through, so nothing was carried.".to_string()
            })?;
            let Some(chunk) = chunk else { break };
            if bytes.len() + chunk.len() > MAX_PROXY_BYTES {
                return Err(
                    "That page is too large for the public-pages proxy, so it was not carried."
                        .to_string(),
                );
            }
            bytes.extend_from_slice(&chunk);
        }
        return Ok(ProxiedPage {
            status: status.as_u16(),
            content_type,
            body: String::from_utf8_lossy(&bytes).into_owned(),
            final_url: url.to_string(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(raw: &str) -> reqwest::Url {
        reqwest::Url::parse(raw).expect("test url parses")
    }

    #[test]
    fn a_plain_public_page_passes() {
        assert!(check_proxy_target(&url("https://example.org/public"), false).is_ok());
        assert!(check_proxy_target(&url("http://example.org/a/b?x=1"), false).is_ok());
    }

    #[test]
    fn non_http_schemes_refuse() {
        for raw in ["ftp://example.org/file", "file:///etc/passwd", "gopher://example.org/"] {
            let err = check_proxy_target(&url(raw), false).expect_err(raw);
            assert!(err.contains("http and https"), "{raw}: {err}");
        }
    }

    #[test]
    fn signed_in_looking_addresses_refuse() {
        for raw in [
            "https://example.org/account",
            "https://example.org/login",
            "https://example.org/page?token=<redacted>",
            "https://example.org/oauth/callback?code=xyz",
            "https://user:secret@example.org/public",
        ] {
            let err = check_proxy_target(&url(raw), false).expect_err(raw);
            assert!(err.contains("signed-in"), "{raw}: {err}");
        }
    }

    #[test]
    fn macksie_addresses_refuse() {
        for raw in ["https://macksie.com/plaza", "https://www.macksie.com/"] {
            let err = check_proxy_target(&url(raw), false).expect_err(raw);
            assert!(err.contains("never opened through"), "{raw}: {err}");
        }
    }

    #[test]
    fn onion_addresses_refuse() {
        let err = check_proxy_target(&url("http://abcdef.onion/page"), false).expect_err("onion");
        assert!(err.contains(".onion"), "{err}");
        assert!(err.contains("Tor"), "{err}");
    }

    #[test]
    fn own_and_private_addresses_refuse() {
        for raw in [
            "http://127.0.0.1:7331/api/v1/health",
            "http://localhost:7331/",
            "http://knight.macksie.local/",
            "http://192.168.1.239/",
            "http://10.0.0.5/",
            "http://[::1]/",
        ] {
            assert!(check_proxy_target(&url(raw), false).is_err(), "{raw}");
        }
    }

    #[test]
    fn the_lab_loopback_allowance_opens_loopback_only() {
        assert!(check_proxy_target(&url("http://127.0.0.1:49152/public"), true).is_ok());
        // The allowance never widens to the private LAN.
        assert!(check_proxy_target(&url("http://192.168.1.239/"), true).is_err());
        assert!(check_proxy_target(&url("http://localhost:49152/"), true).is_err());
    }
}
