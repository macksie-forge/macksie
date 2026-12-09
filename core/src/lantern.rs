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
//!   * A public NAME that resolves to an own-node or private
//!     address is refused too (Run #5, Lane A): every address the
//!     name resolves to is checked with the same classification as
//!     a written literal — private, loopback, link-local,
//!     multicast, broadcast, unspecified, documentation and other
//!     reserved ranges, for IPv4 and IPv6 alike, including IPv4
//!     embedded in IPv6 (mapped, NAT64, 6to4, Teredo). If ANY
//!     resolved address is refused, the whole fetch is refused:
//!     a mixed answer never gets to pick its safe-looking half.
//!   * The check cannot be raced by DNS rebinding: the addresses
//!     that were checked are the addresses the fetch connects to.
//!     The HTTP client is built per hop with reqwest's
//!     `resolve_to_addrs` pin (the same shape `crate::iptv` uses),
//!     so the client never makes a second, unchecked lookup, and
//!     the host name still drives the Host header and TLS name.
//!     Every redirect target goes through the whole road again —
//!     written check, fresh resolution, resolved check, fresh pin.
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

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

/// The largest page the proxy will carry, in bytes (2 MiB). A
/// bigger answer is refused in plain words, never truncated into
/// a half-page the member cannot tell from a whole one.
pub const MAX_PROXY_BYTES: usize = 2 * 1024 * 1024;

/// How long the proxy waits for a page, start to finish.
pub const PROXY_TIMEOUT: Duration = Duration::from_secs(10);

/// Redirects followed before the road gives up, in plain words.
const MAX_REDIRECTS: usize = 5;

/// The plain-words refusal for an address — written or resolved —
/// that points at this node's own world.
const OWN_ADDRESSES_REFUSAL: &str =
    "That address points at this node's own addresses, so the public-pages proxy will not open it.";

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

/// Is this IPv4 address one the proxy must never connect to?
/// `allow_loopback` is the lab allowance: it opens loopback and
/// nothing else. Beyond the std helpers (private, loopback,
/// link-local, multicast, broadcast, unspecified, documentation),
/// the reserved ranges std does not classify are named by hand:
/// 0.0.0.0/8, the shared/CGNAT 100.64.0.0/10, 192.0.0.0/24,
/// the benchmarking 198.18.0.0/15, and 240.0.0.0/4. (For IPv6,
/// documentation 2001:db8::/32 is likewise checked by hand —
/// std's IPv6 helper for it is not stable in this toolchain.)
fn is_unsafe_ipv4(ip: Ipv4Addr, allow_loopback: bool) -> bool {
    if ip.is_loopback() {
        return !allow_loopback;
    }
    let o = ip.octets();
    ip.is_private()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast()
        || ip.is_unspecified()
        || ip.is_documentation()
        || o[0] == 0 // 0.0.0.0/8 — "this host on this network"
        || (o[0] == 100 && (o[1] & 0xc0) == 64) // 100.64.0.0/10 — shared address space
        || (o[0] == 192 && o[1] == 0 && o[2] == 0) // 192.0.0.0/24 — protocol assignments
        || (o[0] == 198 && (o[1] & 0xfe) == 18) // 198.18.0.0/15 — benchmarking
        || o[0] >= 240 // 240.0.0.0/4 — reserved (broadcast included above)
}

/// Is this IPv6 address one the proxy must never connect to?
/// IPv4 embedded in IPv6 is judged by the IPv4 rules: mapped
/// addresses (`::ffff:a.b.c.d`, via std), the well-known NAT64
/// prefix `64:ff9b::/96` and local-use NAT64 `64:ff9b:1::/48`,
/// 6to4 (`2002::/16`, the IPv4 sits in segments 1–2), and Teredo
/// (`2001:0000::/32`, the client IPv4 sits XOR-obfuscated in the
/// last 32 bits). Also refused by hand where std has no helper:
/// the discard-only `100::/64`, benchmarking `2001:2::/48`, and
/// the deprecated site-local `fec0::/10`.
fn is_unsafe_ipv6(ip: Ipv6Addr, allow_loopback: bool) -> bool {
    if ip.is_loopback() {
        return !allow_loopback;
    }
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_unsafe_ipv4(v4, allow_loopback);
    }
    let s = ip.segments();
    let embedded_v4: Option<Ipv4Addr> =
        if s[0] == 0x0064 && s[1] == 0xff9b && s[2] == 0 && s[3] == 0 && s[4] == 0 && s[5] == 0 {
            // NAT64 well-known prefix 64:ff9b::/96.
            Some(Ipv4Addr::from(u32::from(s[6]) << 16 | u32::from(s[7])))
        } else if s[0] == 0x0064 && s[1] == 0xff9b && s[2] == 0x0001 {
            // NAT64 local-use prefix 64:ff9b:1::/48: the IPv4 sits
            // right after the 48-bit prefix, in segments 3 and 4.
            Some(Ipv4Addr::from(u32::from(s[3]) << 16 | u32::from(s[4])))
        } else if s[0] == 0x2002 {
            // 6to4: the relay IPv4 is segments 1 and 2.
            Some(Ipv4Addr::from(u32::from(s[1]) << 16 | u32::from(s[2])))
        } else if s[0] == 0x2001 && s[1] == 0 {
            // Teredo: the client IPv4 is the last 32 bits, XORed
            // with all-ones.
            Some(Ipv4Addr::from(
                (u32::from(s[6]) << 16 | u32::from(s[7])) ^ 0xffff_ffff,
            ))
        } else {
            None
        };
    if let Some(v4) = embedded_v4 {
        if is_unsafe_ipv4(v4, allow_loopback) {
            return true;
        }
    }
    let o = ip.octets();
    ip.is_unspecified()
        || ip.is_multicast()
        || ip.is_unique_local()
        || ip.is_unicast_link_local()
        || (s[0] == 0x2001 && s[1] == 0x0db8) // 2001:db8::/32 — documentation (std's v6 helper is unstable)
        || (s[0] == 0x0100 && s[1] == 0 && s[2] == 0 && s[3] == 0) // 100::/64 — discard-only
        || (s[0] == 0x2001 && s[1] == 0x0002 && s[2] == 0) // 2001:2::/48 — benchmarking
        || (o[0] == 0xfe && (o[1] & 0xc0) == 0xc0) // fec0::/10 — site-local (deprecated)
}

/// Is this address — written in a URL or returned by DNS — one
/// the proxy must never connect to? One classification for both,
/// so a name can never reach what a literal could not.
pub fn is_unsafe_proxy_address(ip: IpAddr, allow_loopback: bool) -> bool {
    match ip {
        IpAddr::V4(v4) => is_unsafe_ipv4(v4, allow_loopback),
        IpAddr::V6(v6) => is_unsafe_ipv6(v6, allow_loopback),
    }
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
        return Err(OWN_ADDRESSES_REFUSAL.to_string());
    }
    let ip_text = lowered.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = ip_text.parse::<IpAddr>() {
        if is_unsafe_proxy_address(ip, allow_loopback) {
            return Err(OWN_ADDRESSES_REFUSAL.to_string());
        }
    }
    Ok(())
}

/// How the proxy road turns a host name into addresses. The
/// production road uses the system resolver; tests hand in a
/// stub, so every resolved-address refusal is proven against
/// local fixtures with no live internet. Implementations must
/// return the addresses for `(host, port)` exactly as the
/// resolver answered — the caller checks every one and pins the
/// client to them.
pub trait ProxyResolver: Send + Sync {
    fn resolve<'a>(
        &'a self,
        host: &'a str,
        port: u16,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Vec<SocketAddr>, String>> + Send + 'a>,
    >;
}

/// The production resolver: the operating system's, through
/// tokio's `lookup_host`.
pub struct SystemResolver;

impl ProxyResolver for SystemResolver {
    fn resolve<'a>(
        &'a self,
        host: &'a str,
        port: u16,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Vec<SocketAddr>, String>> + Send + 'a>,
    > {
        Box::pin(async move {
            let addresses: Vec<SocketAddr> = tokio::net::lookup_host((host, port))
                .await
                .map_err(|_| {
                    "That address did not lead anywhere the proxy could reach.".to_string()
                })?
                .collect();
            Ok(addresses)
        })
    }
}

/// One hop of the road, fully checked: the written rules pass,
/// the name has been resolved, every resolved address passed the
/// same classification a literal faces, and these are the exact
/// addresses the hop's client is pinned to.
struct CheckedTarget {
    /// The host as written, for the client's DNS pin (unused for
    /// IP literals, which need no resolution and cannot rebind).
    host: String,
    addresses: Vec<SocketAddr>,
    is_literal: bool,
}

/// Run the written check, then resolve and check every resolved
/// address. A name that resolves to nothing, or to anything
/// refused, refuses the whole hop.
async fn resolve_and_check(
    url: &reqwest::Url,
    allow_loopback: bool,
    resolver: &dyn ProxyResolver,
) -> Result<CheckedTarget, String> {
    check_proxy_target(url, allow_loopback)?;
    let host = url
        .host_str()
        .ok_or_else(|| "That address could not be read. Check it and try again.".to_string())?
        .to_string();
    let port = url
        .port_or_known_default()
        .ok_or_else(|| "That address could not be read. Check it and try again.".to_string())?;
    let ip_text = host
        .to_ascii_lowercase()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_string();
    if let Ok(ip) = ip_text.parse::<IpAddr>() {
        // A literal was already classified by check_proxy_target;
        // classify again here so this door is safe on its own.
        if is_unsafe_proxy_address(ip, allow_loopback) {
            return Err(OWN_ADDRESSES_REFUSAL.to_string());
        }
        return Ok(CheckedTarget {
            host,
            addresses: vec![SocketAddr::new(ip, port)],
            is_literal: true,
        });
    }
    let addresses = resolver.resolve(&host, port).await?;
    if addresses.is_empty() {
        return Err("That address did not lead anywhere the proxy could reach.".to_string());
    }
    // ANY refused answer refuses the hop: a mixed answer must not
    // let the client pick whichever address it likes.
    if addresses
        .iter()
        .any(|address| is_unsafe_proxy_address(address.ip(), allow_loopback))
    {
        return Err(OWN_ADDRESSES_REFUSAL.to_string());
    }
    Ok(CheckedTarget {
        host,
        addresses,
        is_literal: false,
    })
}

/// Fetch a public logged-out page through the proxy road.
///
/// The request is built from scratch: a plain `Accept` and a
/// Lantern user-agent, and nothing else — no Authorization, no
/// Cookie, no session header exists in this function to forward.
/// Redirects are followed by hand so every target is re-checked.
pub async fn fetch_public_page(raw_url: &str, allow_loopback: bool) -> Result<ProxiedPage, String> {
    fetch_public_page_with_resolver(raw_url, allow_loopback, &SystemResolver).await
}

/// `fetch_public_page` with the resolver named — the seam the
/// resolved-address tests stand on. Production callers use
/// `fetch_public_page`; nothing else should need this.
pub async fn fetch_public_page_with_resolver(
    raw_url: &str,
    allow_loopback: bool,
    resolver: &dyn ProxyResolver,
) -> Result<ProxiedPage, String> {
    let mut url = reqwest::Url::parse(raw_url)
        .map_err(|_| "That address could not be read. Check it and try again.".to_string())?;
    let mut redirects = 0usize;
    loop {
        // Written check + resolution + resolved check, per hop:
        // the initial address and every redirect target alike.
        let target = resolve_and_check(&url, allow_loopback, resolver).await?;
        // Pin this hop's client to the checked addresses, so the
        // connect cannot re-resolve to something unchecked (DNS
        // rebinding). The URL keeps its host name, so the Host
        // header and the TLS server name stay the name the member
        // asked for; only the lookup is pinned. IP literals need
        // no pin — there is no lookup to race.
        let mut builder = reqwest::Client::builder()
            .timeout(PROXY_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none());
        if !target.is_literal {
            builder = builder.resolve_to_addrs(&target.host, &target.addresses);
        }
        let client = builder
            .build()
            .map_err(|error| format!("The proxy could not start: {error}"))?;
        let response = client
            .get(url.clone())
            .header(
                reqwest::header::ACCEPT,
                "text/html,application/xhtml+xml,text/plain;q=0.9,*/*;q=0.5",
            )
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
                return Err(
                    "That page tried to send the proxy elsewhere without saying where.".to_string(),
                );
            };
            if redirects >= MAX_REDIRECTS {
                return Err(
                    "That page kept sending the proxy elsewhere, so the proxy stopped following."
                        .to_string(),
                );
            }
            redirects += 1;
            url = url.join(&location).map_err(|_| {
                "That page sent the proxy to an address that could not be read.".to_string()
            })?;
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
    use std::collections::HashMap;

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
        for raw in [
            "ftp://example.org/file",
            "file:///etc/passwd",
            "gopher://example.org/",
        ] {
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
    fn numeric_ip_spellings_refuse_as_written() {
        // Run #5 lane E: the address parser normalises the
        // inet_aton spellings (hex, bare decimal, octal, short
        // forms) to the dotted address they mean, so the written
        // check refuses them exactly like the dotted form — and
        // a userinfo lookalike in front of a refused literal
        // refuses too.
        for raw in [
            "http://0x7f000001/",
            "http://2130706433/",
            "http://0177.0.0.1/",
            "http://127.1/",
            "http://0x7f.1/",
            "http://127.0.0.1./",
            "http://example.org@127.0.0.1/",
            "http://example.org@2130706433/",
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

    // ----- Run #5 Lane A: resolved-address refusal -----

    fn ip(text: &str) -> IpAddr {
        text.parse().expect("test ip parses")
    }

    #[test]
    fn unsafe_classification_covers_every_refused_range() {
        let refused = [
            // IPv4: loopback, private (all three RFC 1918 blocks),
            // link-local, multicast, broadcast, unspecified,
            // documentation, and the hand-named reserved ranges.
            "127.0.0.1",
            "127.44.0.9",
            "10.0.0.5",
            "10.255.255.1",
            "172.16.0.9",
            "172.31.255.254",
            "192.168.1.239",
            "169.254.1.1",
            "224.0.0.1",
            "239.1.2.3",
            "255.255.255.255",
            "0.0.0.0",
            "0.1.2.3",
            "192.0.2.1",
            "198.51.100.1",
            "203.0.113.1",
            "100.64.0.1",
            "100.127.255.1",
            "192.0.0.8",
            "198.18.0.1",
            "198.19.255.1",
            "240.0.0.1",
            "250.1.2.3",
            // IPv6: loopback, unspecified, link-local, unique
            // local, multicast, documentation, and the hand-named
            // reserved ranges.
            "::1",
            "::",
            "fe80::1",
            "fe90::abcd",
            "febf::1",
            "fc00::1",
            "fd12:3456::1",
            "ff02::1",
            "ff05::2",
            "2001:db8::1",
            "100::1",
            "2001:2::1",
            "fec0::1",
            // IPv4 embedded in IPv6 is judged as IPv4.
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.5",
            "::ffff:192.168.0.1",
            "64:ff9b::a00:1",                       // NAT64 → 10.0.0.1
            "64:ff9b::7f00:1",                      // NAT64 → 127.0.0.1
            "2002:7f00:1::",                        // 6to4 → 127.0.0.1
            "2002:c0a8:101::",                      // 6to4 → 192.168.1.1
            "2001:0:4136:e378:8000:63bf:3f57:fffd", // Teredo → 192.168.0.2 (XORed tail)
        ];
        for text in refused {
            assert!(
                is_unsafe_proxy_address(ip(text), false),
                "{text} must be refused"
            );
        }
        let allowed = [
            "8.8.8.8",
            "1.1.1.1",
            "93.184.216.34",
            "11.0.0.1",
            "172.15.0.1",
            "172.32.0.1",
            "192.167.0.1",
            "192.169.0.1",
            "169.253.0.1",
            "100.63.0.1",
            "100.128.0.1",
            "198.17.0.1",
            "198.20.0.1",
            "223.255.255.1",
            "2606:2800:220:1:248:1893:25c8:1946",
            "2001:4860:4860::8888",
            "::ffff:8.8.8.8",
            "64:ff9b::808:808",
            "2002:808:808::",
        ];
        for text in allowed {
            assert!(
                !is_unsafe_proxy_address(ip(text), false),
                "{text} is public and must pass"
            );
        }
        // The lab allowance opens loopback — written or embedded —
        // and nothing else.
        assert!(!is_unsafe_proxy_address(ip("127.0.0.1"), true));
        assert!(!is_unsafe_proxy_address(ip("::1"), true));
        assert!(!is_unsafe_proxy_address(ip("::ffff:127.0.0.1"), true));
        assert!(is_unsafe_proxy_address(ip("10.0.0.5"), true));
        assert!(is_unsafe_proxy_address(ip("fe80::1"), true));
    }

    #[test]
    fn multicast_and_reserved_literals_refuse_as_written() {
        // The written check shares the resolved classification, so
        // ranges the old literal check missed refuse as literals.
        for raw in [
            "http://224.0.0.1/",
            "http://0.0.0.0/",
            "http://255.255.255.255/",
            "http://[ff02::1]/",
            "http://[::ffff:10.0.0.5]/",
            "http://[64:ff9b::a00:1]/",
        ] {
            assert!(check_proxy_target(&url(raw), false).is_err(), "{raw}");
            assert!(check_proxy_target(&url(raw), true).is_err(), "{raw} (lab)");
        }
    }

    /// A stub resolver: names answer exactly what the test says,
    /// nothing touches a real nameserver.
    struct StubResolver {
        answers: HashMap<String, Vec<IpAddr>>,
    }

    impl StubResolver {
        fn new(pairs: &[(&str, &[&str])]) -> Self {
            StubResolver {
                answers: pairs
                    .iter()
                    .map(|(host, ips)| {
                        (host.to_string(), ips.iter().map(|text| ip(text)).collect())
                    })
                    .collect(),
            }
        }
    }

    impl ProxyResolver for StubResolver {
        fn resolve<'a>(
            &'a self,
            host: &'a str,
            port: u16,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<Vec<SocketAddr>, String>> + Send + 'a>,
        > {
            Box::pin(async move {
                match self.answers.get(host) {
                    Some(ips) => Ok(ips
                        .iter()
                        .map(|address| SocketAddr::new(*address, port))
                        .collect()),
                    None => Err("stub: no such name".to_string()),
                }
            })
        }
    }

    /// A tiny HTTP fixture on loopback, reached in these tests
    /// only through stub-resolved names pinned to 127.0.0.1.
    /// Routes: `/public` answers a page; `/to-private-name`
    /// redirects to a name the stub resolves privately;
    /// `/to-second-name` redirects to a second name the stub
    /// resolves privately; `/to-mid` redirects to an allowed name
    /// whose own `/to-private-name` then redirects privately —
    /// a chain whose private hop is the third request.
    async fn spawn_named_fixture() -> u16 {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("fixture bind");
        let port = listener.local_addr().expect("fixture address").port();
        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    return;
                };
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 8192];
                    let Ok(read) = socket.read(&mut buf).await else {
                        return;
                    };
                    let request = String::from_utf8_lossy(&buf[..read]).to_string();
                    let path = request
                        .lines()
                        .next()
                        .and_then(|line| line.split_whitespace().nth(1))
                        .unwrap_or("/")
                        .to_string();
                    let response = match path.as_str() {
                        "/to-private-name" => format!(
                            "HTTP/1.1 302 Found\r\nLocation: http://private.test:{port}/public\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        ),
                        "/to-second-name" => format!(
                            "HTTP/1.1 302 Found\r\nLocation: http://second.test:{port}/public\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        ),
                        "/to-mid" => format!(
                            "HTTP/1.1 302 Found\r\nLocation: http://mid.test:{port}/to-private-name\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        ),
                        _ => {
                            let body = "<html><body><h1>Named public page</h1></body></html>";
                            format!(
                                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                                body.len(),
                                body
                            )
                        }
                    };
                    let _ = socket.write_all(response.as_bytes()).await;
                });
            }
        });
        port
    }

    #[tokio::test]
    async fn names_resolving_to_refused_addresses_refuse() {
        // Every required range, reached by NAME, with the lab
        // allowance off — the resolution check, not the literal
        // check, is what refuses these.
        let cases: &[&str] = &[
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.9",
            "172.31.0.9",
            "192.168.1.1",
            "169.254.1.1",
            "::1",
            "fe80::1",
            "224.0.0.1",
            "ff02::1",
            "fd00::1",
            "::ffff:127.0.0.1",
            "0.0.0.0",
            "::",
        ];
        for address in cases {
            let resolver = StubResolver::new(&[("sneaky.test", &[address])]);
            let err =
                fetch_public_page_with_resolver("http://sneaky.test/public", false, &resolver)
                    .await
                    .expect_err(address);
            assert!(err.contains("own addresses"), "{address}: {err}");
        }
        // The lab allowance opens a name resolving to loopback
        // only as far as the check — it still refuses the LAN.
        let resolver = StubResolver::new(&[("sneaky.test", &["192.168.1.1"])]);
        let err = fetch_public_page_with_resolver("http://sneaky.test/public", true, &resolver)
            .await
            .expect_err("lab allowance must not widen to private");
        assert!(err.contains("own addresses"), "{err}");
    }

    #[tokio::test]
    async fn a_mixed_answer_refuses_even_with_a_public_address_first() {
        for answers in [
            vec!["93.184.216.34", "10.0.0.5"],
            vec!["10.0.0.5", "93.184.216.34"],
            vec![
                "8.8.8.8",
                "2606:2800:220:1:248:1893:25c8:1946",
                "169.254.9.9",
            ],
        ] {
            let refs: Vec<&str> = answers.iter().copied().collect();
            let resolver = StubResolver::new(&[("mixed.test", &refs)]);
            let err = fetch_public_page_with_resolver("http://mixed.test/public", false, &resolver)
                .await
                .expect_err("a mixed answer must refuse");
            assert!(err.contains("own addresses"), "{answers:?}: {err}");
        }
    }

    #[tokio::test]
    async fn a_name_resolving_to_loopback_refuses_without_the_lab_allowance() {
        let resolver = StubResolver::new(&[("sneaky.test", &["127.0.0.1"])]);
        let err = fetch_public_page_with_resolver("http://sneaky.test/public", false, &resolver)
            .await
            .expect_err("resolved loopback refuses by default");
        assert!(err.contains("own addresses"), "{err}");
    }

    #[tokio::test]
    async fn unresolvable_and_empty_answers_refuse() {
        let resolver = StubResolver::new(&[]);
        let err = fetch_public_page_with_resolver("http://missing.test/public", false, &resolver)
            .await
            .expect_err("an unresolvable name refuses");
        assert!(!err.is_empty());
        let resolver = StubResolver::new(&[("empty.test", &[])]);
        let err = fetch_public_page_with_resolver("http://empty.test/public", false, &resolver)
            .await
            .expect_err("an empty answer refuses");
        assert!(err.contains("did not lead anywhere"), "{err}");
    }

    #[tokio::test]
    async fn a_public_name_fetches_through_its_checked_addresses() {
        // public.test exists only in the stub and only as
        // 127.0.0.1: the fetch can only succeed if the client
        // connects to the checked, pinned addresses (the lab
        // allowance opens resolved loopback here, as it does
        // loopback literals) — a second, real lookup of the name
        // would fail outright. This is the rebinding pin, proven.
        let port = spawn_named_fixture().await;
        let resolver = StubResolver::new(&[("public.test", &["127.0.0.1"])]);
        let page = fetch_public_page_with_resolver(
            &format!("http://public.test:{port}/public"),
            true,
            &resolver,
        )
        .await
        .expect("the pinned fetch succeeds");
        assert_eq!(page.status, 200);
        assert!(page.body.contains("Named public page"), "{}", page.body);
        assert_eq!(page.final_url, format!("http://public.test:{port}/public"));
    }

    #[tokio::test]
    async fn a_redirect_to_a_privately_resolving_name_refuses() {
        let port = spawn_named_fixture().await;
        let resolver = StubResolver::new(&[
            ("public.test", &["127.0.0.1"]),
            ("private.test", &["192.168.1.50"]),
        ]);
        let err = fetch_public_page_with_resolver(
            &format!("http://public.test:{port}/to-private-name"),
            true,
            &resolver,
        )
        .await
        .expect_err("a redirect into a privately-resolving name must refuse");
        assert!(err.contains("own addresses"), "{err}");
    }

    #[tokio::test]
    async fn a_trailing_dot_localhost_refuses_at_resolution() {
        // "localhost." slips past the written name check (it is
        // not the literal word), so the resolved-address check
        // is the door that refuses it (run #5 lane E).
        let resolver = StubResolver::new(&[("localhost.", &["127.0.0.1"])]);
        let result =
            fetch_public_page_with_resolver("http://localhost.:9/public", false, &resolver).await;
        assert!(result.is_err(), "trailing-dot localhost must refuse");
    }

    #[tokio::test]
    async fn a_redirect_chain_whose_second_hop_resolves_private_refuses() {
        let port = spawn_named_fixture().await;
        // Direct chain: hop 1 is the fixture (allowed name), its
        // redirect target is a name resolving to 172.16/12.
        let resolver = StubResolver::new(&[
            ("public.test", &["127.0.0.1"]),
            ("second.test", &["172.16.5.5"]),
        ]);
        let err = fetch_public_page_with_resolver(
            &format!("http://public.test:{port}/to-second-name"),
            true,
            &resolver,
        )
        .await
        .expect_err("the second hop resolving private must refuse");
        assert!(err.contains("own addresses"), "{err}");

        // Longer chain: public → mid (both allowed, both really
        // fetched) → a name resolving privately. The refusal must
        // still land, two redirects in.
        let resolver = StubResolver::new(&[
            ("public.test", &["127.0.0.1"]),
            ("mid.test", &["127.0.0.1"]),
            ("private.test", &["10.9.8.7"]),
        ]);
        let err = fetch_public_page_with_resolver(
            &format!("http://public.test:{port}/to-mid"),
            true,
            &resolver,
        )
        .await
        .expect_err("a private resolution deep in a chain must refuse");
        assert!(err.contains("own addresses"), "{err}");
    }
}

