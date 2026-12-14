//! Sentry's ONVIF side (Phase 7, lane 5): finding a camera and
//! learning its stream addresses, so adding one is two taps.
//!
//! - WS-Discovery: a `Probe` to the multicast group, `ProbeMatches`
//!   parsed for the camera's address. (Multicast on a real LAN is
//!   only provable on real hardware; here the parser is proven on
//!   canned XML and the sender against a loopback responder.)
//! - A small SOAP client: GetCapabilities → GetProfiles →
//!   GetStreamUri, with WS-Security PasswordDigest. Main stream =
//!   the largest profile, sub-stream = the smallest.
//! - When ONVIF does not answer, the Cinnado-class guess:
//!   `rtsp://<ip>:554/ch0` (main) and `/ch1` (sub).
//! - Test-and-snapshot: one frame grabbed so the member sees the
//!   camera before saving it. Nothing is stored; the frame is handed
//!   back and forgotten.
//!
//! Only local-network cameras are reachable from here: an address
//! that is not loopback / private / link-local is refused in plain
//! words (no cloud, ever — and the Core must not be a proxy to the
//! open internet).

use sha1::{Digest, Sha1};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

pub const WS_DISCOVERY_GROUP: (Ipv4Addr, u16) = (Ipv4Addr::new(239, 255, 255, 250), 3702);

// ------------------------------------------------------------ local only

pub const NOT_LOCAL_WORDS: &str = "A camera must be on your own network. That address is out on the internet, so Sentry will not use it.";

fn ip_is_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.octets()[0] == 100 && (64..128).contains(&v4.octets()[1])
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || (v6.segments()[0] & 0xfe00) == 0xfc00
                || (v6.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

/// Split `host` out of an address: a bare host, host:port, or a URL.
pub fn host_of(address: &str) -> String {
    let rest = address.split_once("://").map(|(_, r)| r).unwrap_or(address);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let authority = authority
        .rsplit_once('@')
        .map(|(_, h)| h)
        .unwrap_or(authority);
    if let Some(stripped) = authority.strip_prefix('[') {
        return stripped.split(']').next().unwrap_or("").to_string();
    }
    authority.split(':').next().unwrap_or("").to_string()
}

/// Is this host (an IP or a name that resolves) wholly on the local
/// network? Names must resolve, and EVERY answer must be local.
pub async fn require_local_host(host: &str) -> Result<(), String> {
    if host.is_empty() {
        return Err("Give the camera's address (for example 192.168.1.60).".to_string());
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        return if ip_is_local(ip) {
            Ok(())
        } else {
            Err(NOT_LOCAL_WORDS.to_string())
        };
    }
    let resolved: Vec<SocketAddr> = tokio::net::lookup_host((host, 554))
        .await
        .map_err(|_| "Sentry could not find a camera by that name on your network.".to_string())?
        .collect();
    if resolved.is_empty() || !resolved.iter().all(|a| ip_is_local(a.ip())) {
        return Err(NOT_LOCAL_WORDS.to_string());
    }
    Ok(())
}

// ------------------------------------------------------------------ XML

fn local_name(tag: &str) -> &str {
    tag.rsplit(':').next().unwrap_or(tag)
}

/// Every element whose local name is `name`: (attributes text, inner xml).
/// Namespace prefixes are ignored (cameras disagree about them).
pub fn blocks(xml: &str, name: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut pos = 0;
    while let Some(rel) = xml[pos..].find('<') {
        let start = pos + rel;
        let Some(end_rel) = xml[start..].find('>') else {
            break;
        };
        let tag_end = start + end_rel;
        let inside = &xml[start + 1..tag_end];
        pos = tag_end + 1;
        if inside.starts_with('/') || inside.starts_with('?') || inside.starts_with('!') {
            continue;
        }
        let self_closing = inside.ends_with('/');
        let head = inside.trim_end_matches('/');
        let (tag, attrs) = head.split_once(char::is_whitespace).unwrap_or((head, ""));
        if local_name(tag) != name {
            continue;
        }
        if self_closing {
            found.push((attrs.to_string(), String::new()));
            continue;
        }
        // Find the matching close, counting nested same-named elements.
        let mut depth = 1;
        let mut scan = pos;
        let mut inner_end = None;
        while let Some(r) = xml[scan..].find('<') {
            let s = scan + r;
            let Some(e) = xml[s..].find('>') else { break };
            let body = &xml[s + 1..s + e];
            scan = s + e + 1;
            if let Some(close) = body.strip_prefix('/') {
                if local_name(close.trim()) == name {
                    depth -= 1;
                    if depth == 0 {
                        inner_end = Some(s);
                        break;
                    }
                }
            } else if !body.ends_with('/') && !body.starts_with('?') && !body.starts_with('!') {
                let t = body.split(char::is_whitespace).next().unwrap_or("");
                if local_name(t) == name {
                    depth += 1;
                }
            }
        }
        if let Some(inner_end) = inner_end {
            found.push((attrs.to_string(), xml[pos..inner_end].to_string()));
        }
    }
    found
}

/// The text of the first `<…:name>text</…:name>`, trimmed.
pub fn text_of(xml: &str, name: &str) -> Option<String> {
    blocks(xml, name)
        .into_iter()
        .map(|(_, inner)| inner.trim().to_string())
        .find(|t| !t.is_empty() && !t.contains('<'))
}

pub fn attr(attrs: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=");
    let at = attrs.find(&needle)?;
    let rest = &attrs[at + needle.len()..];
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let body = &rest[1..];
    Some(body[..body.find(quote)?].to_string())
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

// ------------------------------------------------------------ discovery

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Discovered {
    /// Bare IP (or host) of the camera.
    pub address: String,
    /// The device-service URL the camera announced.
    pub xaddr: String,
    pub name: Option<String>,
    pub hardware: Option<String>,
}

pub fn probe_message(message_id: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8"?>"#,
            r#"<e:Envelope xmlns:e="http://www.w3.org/2003/05/soap-envelope" "#,
            r#"xmlns:w="http://schemas.xmlsoap.org/ws/2004/08/addressing" "#,
            r#"xmlns:d="http://schemas.xmlsoap.org/ws/2005/04/discovery" "#,
            r#"xmlns:dn="http://www.onvif.org/ver10/network/wsdl">"#,
            r#"<e:Header><w:MessageID>uuid:{id}</w:MessageID>"#,
            r#"<w:To e:mustUnderstand="true">urn:schemas-xmlsoap-org:ws:2005:04:discovery</w:To>"#,
            r#"<w:Action e:mustUnderstand="true">http://schemas.xmlsoap.org/ws/2005/04/discovery/Probe</w:Action>"#,
            r#"</e:Header><e:Body><d:Probe><d:Types>dn:NetworkVideoTransmitter</d:Types></d:Probe></e:Body></e:Envelope>"#
        ),
        id = message_id
    )
}

/// Parse one `ProbeMatches` datagram into the cameras it names.
pub fn parse_probe_matches(xml: &str) -> Vec<Discovered> {
    let mut out = Vec::new();
    for (_, one) in blocks(xml, "ProbeMatch") {
        let xaddrs = text_of(&one, "XAddrs").unwrap_or_default();
        // Prefer an IPv4 http address from the list.
        let Some(xaddr) = xaddrs
            .split_whitespace()
            .find(|u| u.starts_with("http") && !u.contains('['))
            .or_else(|| xaddrs.split_whitespace().next())
        else {
            continue;
        };
        let scopes = text_of(&one, "Scopes").unwrap_or_default();
        let scope = |key: &str| {
            scopes
                .split_whitespace()
                .find_map(|s| {
                    s.split_once(&format!("onvif://www.onvif.org/{key}/"))
                        .map(|(_, v)| v)
                })
                .map(|v| v.replace("%20", " "))
        };
        out.push(Discovered {
            address: host_of(xaddr),
            xaddr: xaddr.to_string(),
            name: scope("name"),
            hardware: scope("hardware"),
        });
    }
    out
}

/// Send a Probe to `target` and collect answers for `listen`.
/// The real target is [`WS_DISCOVERY_GROUP`]; tests aim it at a
/// loopback responder.
pub async fn discover_at(target: SocketAddr, listen: Duration) -> Result<Vec<Discovered>, String> {
    let socket = tokio::net::UdpSocket::bind("0.0.0.0:0")
        .await
        .map_err(|e| format!("Could not open a network socket to look for cameras: {e}"))?;
    let _ = socket.set_multicast_ttl_v4(2);
    let mut id = [0u8; 8];
    getrandom::fill(&mut id).map_err(|e| e.to_string())?;
    let message_id = id.iter().map(|b| format!("{b:02x}")).collect::<String>();
    socket
        .send_to(probe_message(&message_id).as_bytes(), target)
        .await
        .map_err(|e| format!("Could not look for cameras on this network: {e}"))?;
    let mut found: Vec<Discovered> = Vec::new();
    let deadline = tokio::time::Instant::now() + listen;
    let mut buffer = vec![0u8; 16 * 1024];
    while let Ok(Ok((len, from))) =
        tokio::time::timeout_at(deadline, socket.recv_from(&mut buffer)).await
    {
        // A camera on this network only: ignore anything not local.
        if !ip_is_local(from.ip()) {
            continue;
        }
        let text = String::from_utf8_lossy(&buffer[..len]).into_owned();
        for item in parse_probe_matches(&text) {
            if !found.iter().any(|f| f.address == item.address) {
                found.push(item);
            }
        }
    }
    Ok(found)
}

pub async fn discover(listen: Duration) -> Result<Vec<Discovered>, String> {
    let (group, port) = WS_DISCOVERY_GROUP;
    discover_at(SocketAddr::from((group, port)), listen).await
}

// ----------------------------------------------------------------- SOAP

fn civil_from_unix(unix: u64) -> String {
    let days = (unix / 86_400) as i64;
    let secs = unix % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

/// WS-Security UsernameToken, PasswordDigest = base64(sha1(nonce + created + password)).
pub fn security_header(user: &str, password: &str, nonce: &[u8], unix: u64) -> String {
    use base64::Engine as _;
    let b64 = base64::engine::general_purpose::STANDARD;
    let created = civil_from_unix(unix);
    let mut hasher = Sha1::new();
    hasher.update(nonce);
    hasher.update(created.as_bytes());
    hasher.update(password.as_bytes());
    let digest = b64.encode(hasher.finalize());
    format!(
        concat!(
            r#"<s:Header><Security s:mustUnderstand="1" "#,
            r#"xmlns="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd">"#,
            r#"<UsernameToken><Username>{user}</Username>"#,
            r#"<Password Type="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-username-token-profile-1.0#PasswordDigest">{digest}</Password>"#,
            r#"<Nonce EncodingType="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-soap-message-security-1.0#Base64Binary">{nonce}</Nonce>"#,
            r#"<Created xmlns="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd">{created}</Created>"#,
            r#"</UsernameToken></Security></s:Header>"#
        ),
        user = xml_escape(user),
        digest = digest,
        nonce = b64.encode(nonce),
        created = created
    )
}

fn envelope(header: &str, body: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8"?>"#,
            r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope" "#,
            r#"xmlns:tds="http://www.onvif.org/ver10/device/wsdl" "#,
            r#"xmlns:trt="http://www.onvif.org/ver10/media/wsdl" "#,
            r#"xmlns:tt="http://www.onvif.org/ver10/schema">{header}<s:Body>{body}</s:Body></s:Envelope>"#
        ),
        header = header,
        body = body
    )
}

#[derive(Clone, Debug)]
pub struct Credentials {
    pub user: String,
    pub password: String,
}

async fn soap(
    client: &reqwest::Client,
    url: &str,
    creds: Option<&Credentials>,
    body: &str,
) -> Result<String, String> {
    let header = match creds {
        Some(c) => {
            let mut nonce = [0u8; 16];
            getrandom::fill(&mut nonce).map_err(|e| e.to_string())?;
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            security_header(&c.user, &c.password, &nonce, now)
        }
        None => String::new(),
    };
    let response = client
        .post(url)
        .header("Content-Type", "application/soap+xml; charset=utf-8")
        .body(envelope(&header, body))
        .send()
        .await
        .map_err(|e| {
            if e.is_timeout() {
                "The camera did not answer in time.".to_string()
            } else {
                "The camera did not answer.".to_string()
            }
        })?;
    let status = response.status();
    let bytes = response
        .bytes()
        .await
        .map_err(|_| "The camera's answer was cut short.".to_string())?;
    if bytes.len() > 1_000_000 {
        return Err("The camera's answer was too large to trust.".to_string());
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    if status.as_u16() == 401
        || text.contains("NotAuthorized")
        || text.contains("Sender not Authorized")
    {
        return Err("The camera did not accept the name and password.".to_string());
    }
    if !status.is_success() {
        return Err(format!(
            "The camera answered with an error ({}).",
            status.as_u16()
        ));
    }
    Ok(text)
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Profile {
    pub token: String,
    pub name: String,
    pub encoding: Option<String>,
    pub width: u32,
    pub height: u32,
    pub ptz: bool,
}

pub fn parse_profiles(xml: &str) -> Vec<Profile> {
    blocks(xml, "Profiles")
        .into_iter()
        .filter_map(|(attrs, inner)| {
            let token = attr(&attrs, "token")?;
            let video = blocks(&inner, "VideoEncoderConfiguration")
                .into_iter()
                .next()
                .map(|(_, v)| v)
                .unwrap_or_default();
            let number = |name: &str| {
                text_of(&video, name)
                    .and_then(|t| t.parse::<u32>().ok())
                    .unwrap_or(0)
            };
            Some(Profile {
                name: text_of(&inner, "Name").unwrap_or_else(|| token.clone()),
                encoding: text_of(&video, "Encoding"),
                width: number("Width"),
                height: number("Height"),
                ptz: !blocks(&inner, "PTZConfiguration").is_empty(),
                token,
            })
        })
        .collect()
}

pub fn parse_stream_uri(xml: &str) -> Option<String> {
    text_of(xml, "Uri").map(|u| u.replace("&amp;", "&"))
}

pub fn parse_media_xaddr(xml: &str) -> Option<String> {
    blocks(xml, "Media")
        .into_iter()
        .find_map(|(_, inner)| text_of(&inner, "XAddr"))
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Found {
    /// `onvif` when the camera answered ONVIF, `guess` for the
    /// Cinnado-class fallback paths.
    pub via: &'static str,
    pub main_url: String,
    pub sub_url: Option<String>,
    pub profiles: Vec<Profile>,
    pub ptz: bool,
}

/// The fallback when ONVIF will not answer.
pub fn guess_for(host: &str) -> Found {
    let host_part = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host.to_string()
    };
    Found {
        via: "guess",
        main_url: format!("rtsp://{host_part}:554/ch0"),
        sub_url: Some(format!("rtsp://{host_part}:554/ch1")),
        profiles: Vec::new(),
        ptz: false,
    }
}

/// A device may announce an RTSP URI with a useless host.
fn fix_uri_host(uri: &str, device_host: &str) -> String {
    let host = host_of(uri);
    if host == "0.0.0.0" || host == "localhost" || host.is_empty() {
        uri.replacen(&host, device_host, 1)
    } else {
        uri.to_string()
    }
}

fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())
}

/// The device-service URLs to try for an address the member typed.
pub fn service_urls(address: &str) -> Vec<String> {
    if address.starts_with("http://") {
        return vec![address.to_string()];
    }
    let bare = address.split('/').next().unwrap_or(address);
    if bare
        .rsplit_once(':')
        .is_some_and(|(_, p)| p.parse::<u16>().is_ok())
        && !bare.contains('[')
    {
        return vec![format!("http://{bare}/onvif/device_service")];
    }
    [80u16, 8080, 8899, 2020]
        .iter()
        .map(|p| format!("http://{bare}:{p}/onvif/device_service"))
        .collect()
}

/// Ask a camera (at `address`) what it streams. ONVIF first; if it
/// does not answer at all, the RTSP guess. A camera that answers but
/// refuses the password is an error — a guess would only hide that.
pub async fn describe_camera(address: &str, creds: Option<&Credentials>) -> Result<Found, String> {
    let host = host_of(address);
    require_local_host(&host).await?;
    let client = http_client()?;
    let mut last_words = String::new();
    for service in service_urls(address) {
        let caps = soap(
            &client,
            &service,
            creds,
            r#"<tds:GetCapabilities><tds:Category>Media</tds:Category></tds:GetCapabilities>"#,
        )
        .await;
        let media = match caps {
            Ok(xml) => parse_media_xaddr(&xml).unwrap_or_else(|| service.clone()),
            Err(words) if words.contains("name and password") => return Err(words),
            Err(words) => {
                last_words = words;
                continue;
            }
        };
        let profiles_xml = match soap(&client, &media, creds, "<trt:GetProfiles/>").await {
            Ok(x) => x,
            Err(words) if words.contains("name and password") => return Err(words),
            Err(words) => {
                last_words = words;
                continue;
            }
        };
        let mut profiles = parse_profiles(&profiles_xml);
        if profiles.is_empty() {
            last_words = "The camera named no video profiles.".to_string();
            continue;
        }
        // Largest picture = main, smallest = sub.
        profiles.sort_by_key(|p| std::cmp::Reverse(p.width * p.height));
        let uri_for = |token: String| {
            let client = client.clone();
            let media = media.clone();
            let host = host.clone();
            async move {
                let body = format!(
                    concat!(
                        "<trt:GetStreamUri><trt:StreamSetup><tt:Stream>RTP-Unicast</tt:Stream>",
                        "<tt:Transport><tt:Protocol>RTSP</tt:Protocol></tt:Transport></trt:StreamSetup>",
                        "<trt:ProfileToken>{}</trt:ProfileToken></trt:GetStreamUri>"
                    ),
                    xml_escape(&token)
                );
                soap(&client, &media, creds, &body)
                    .await
                    .map(|xml| parse_stream_uri(&xml).map(|u| fix_uri_host(&u, &host)))
            }
        };
        let main = uri_for(profiles[0].token.clone())
            .await?
            .ok_or_else(|| "The camera did not say where its picture is.".to_string())?;
        let sub = if profiles.len() > 1 {
            uri_for(profiles[profiles.len() - 1].token.clone()).await?
        } else {
            None
        };
        let ptz = profiles.iter().any(|p| p.ptz);
        return Ok(Found {
            via: "onvif",
            main_url: main,
            sub_url: sub.filter(|s| !s.is_empty()),
            profiles,
            ptz,
        });
    }
    let _ = last_words;
    Ok(guess_for(&host))
}

// ------------------------------------------------------ test + snapshot

/// Grab ONE frame from a stream so the member can see the camera
/// before saving it. The frame is returned and not kept anywhere.
pub async fn grab_one_frame(
    url: &str,
    username: Option<&str>,
    password: Option<&str>,
) -> Result<Vec<u8>, String> {
    require_local_host(&host_of(url)).await?;
    let secrets: Vec<String> = password.map(str::to_string).into_iter().collect();
    let address = crate::camera_ingest::address_with_credentials(url, username, password);
    let mut args: Vec<String> = ["-hide_banner", "-nostdin", "-loglevel", "error"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    if url.starts_with("rtsp") {
        args.extend(["-rtsp_transport", "tcp", "-timeout", "6000000"].map(String::from));
    } else {
        args.extend(["-rw_timeout", "6000000"].map(String::from));
    }
    args.extend(["-i".to_string(), address]);
    args.extend(
        [
            "-an",
            "-frames:v",
            "1",
            "-vf",
            "scale=640:-2",
            "-q:v",
            "5",
            "-f",
            "image2pipe",
            "-c:v",
            "mjpeg",
            "pipe:1",
        ]
        .map(String::from),
    );
    crate::camera_ingest::detect_ffmpeg()?;
    // ffmpeg's own socket timeouts (6 s) bound the wait.
    let output = tokio::task::spawn_blocking(move || {
        std::process::Command::new("ffmpeg")
            .args(&args)
            .stdin(std::process::Stdio::null())
            .output()
    })
    .await
    .map_err(|_| "Could not read a picture from the camera.".to_string())?
    .map_err(|_| crate::camera_ingest::FFMPEG_MISSING_WORDS.to_string())?;
    if output.stdout.len() < 100 {
        let tail: Vec<String> = String::from_utf8_lossy(&output.stderr)
            .lines()
            .map(|l| crate::camera_ingest::redact(l, &secrets))
            .collect();
        return Err(crate::camera_ingest::plain_words(&tail));
    }
    Ok(output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROBE_MATCHES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<SOAP-ENV:Envelope xmlns:SOAP-ENV="http://www.w3.org/2003/05/soap-envelope" xmlns:wsa="http://schemas.xmlsoap.org/ws/2004/08/addressing" xmlns:d="http://schemas.xmlsoap.org/ws/2005/04/discovery">
<SOAP-ENV:Header><wsa:MessageID>uuid:1</wsa:MessageID><wsa:RelatesTo>uuid:2</wsa:RelatesTo></SOAP-ENV:Header>
<SOAP-ENV:Body><d:ProbeMatches><d:ProbeMatch>
<wsa:EndpointReference><wsa:Address>urn:uuid:abc</wsa:Address></wsa:EndpointReference>
<d:Types>dn:NetworkVideoTransmitter</d:Types>
<d:Scopes>onvif://www.onvif.org/type/video_encoder onvif://www.onvif.org/name/Cinnado%20D1 onvif://www.onvif.org/hardware/D1-Pro onvif://www.onvif.org/location/country/china</d:Scopes>
<d:XAddrs>http://192.168.1.60:80/onvif/device_service http://[fe80::1]:80/onvif/device_service</d:XAddrs>
<d:MetadataVersion>1</d:MetadataVersion>
</d:ProbeMatch></d:ProbeMatches></SOAP-ENV:Body></SOAP-ENV:Envelope>"#;

    const PROFILES: &str = r#"<s:Envelope xmlns:s="x"><s:Body><trt:GetProfilesResponse xmlns:trt="t" xmlns:tt="u">
<trt:Profiles token="Profile_1" fixed="true"><tt:Name>mainStream</tt:Name>
 <tt:VideoEncoderConfiguration token="v1"><tt:Name>v</tt:Name><tt:Encoding>H264</tt:Encoding><tt:Resolution><tt:Width>2560</tt:Width><tt:Height>1440</tt:Height></tt:Resolution></tt:VideoEncoderConfiguration>
 <tt:PTZConfiguration token="p1"><tt:Name>ptz</tt:Name></tt:PTZConfiguration></trt:Profiles>
<trt:Profiles token="Profile_2" fixed="true"><tt:Name>subStream</tt:Name>
 <tt:VideoEncoderConfiguration token="v2"><tt:Name>v</tt:Name><tt:Encoding>H264</tt:Encoding><tt:Resolution><tt:Width>640</tt:Width><tt:Height>360</tt:Height></tt:Resolution></tt:VideoEncoderConfiguration></trt:Profiles>
</trt:GetProfilesResponse></s:Body></s:Envelope>"#;

    #[test]
    fn probe_matches_parse_into_cameras() {
        let found = parse_probe_matches(PROBE_MATCHES);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].address, "192.168.1.60");
        assert_eq!(
            found[0].xaddr,
            "http://192.168.1.60:80/onvif/device_service"
        );
        assert_eq!(found[0].name.as_deref(), Some("Cinnado D1"));
        assert_eq!(found[0].hardware.as_deref(), Some("D1-Pro"));
        // Garbage in, nothing out.
        assert!(parse_probe_matches("<html>not onvif</html>").is_empty());
        assert!(parse_probe_matches("").is_empty());
    }

    #[test]
    fn the_probe_names_the_right_type_and_action() {
        let probe = probe_message("abc");
        assert!(probe.contains("discovery/Probe") && probe.contains("NetworkVideoTransmitter"));
        assert!(probe.contains("uuid:abc"));
    }

    #[test]
    fn profiles_pick_main_largest_and_sub_smallest_and_see_ptz() {
        let mut profiles = parse_profiles(PROFILES);
        assert_eq!(profiles.len(), 2);
        assert_eq!(profiles[0].token, "Profile_1");
        assert_eq!((profiles[0].width, profiles[0].height), (2560, 1440));
        assert_eq!(profiles[0].encoding.as_deref(), Some("H264"));
        assert!(profiles[0].ptz && !profiles[1].ptz);
        profiles.reverse();
        profiles.sort_by_key(|p| std::cmp::Reverse(p.width * p.height));
        assert_eq!(profiles[0].token, "Profile_1");
    }

    #[test]
    fn stream_uri_and_media_xaddr_parse() {
        let xml = r#"<s:Body><trt:GetStreamUriResponse><trt:MediaUri><tt:Uri>rtsp://192.168.1.60:554/ch0?a=1&amp;b=2</tt:Uri><tt:InvalidAfterConnect>false</tt:InvalidAfterConnect></trt:MediaUri></trt:GetStreamUriResponse></s:Body>"#;
        assert_eq!(
            parse_stream_uri(xml).as_deref(),
            Some("rtsp://192.168.1.60:554/ch0?a=1&b=2")
        );
        let caps = r#"<tds:GetCapabilitiesResponse><tds:Capabilities><tt:Device><tt:XAddr>http://h/device</tt:XAddr></tt:Device><tt:Media><tt:XAddr>http://h:8080/onvif/media</tt:XAddr></tt:Media></tds:Capabilities></tds:GetCapabilitiesResponse>"#;
        assert_eq!(
            parse_media_xaddr(caps).as_deref(),
            Some("http://h:8080/onvif/media")
        );
        assert_eq!(parse_stream_uri("<x/>"), None);
    }

    #[test]
    fn the_guess_is_the_cinnado_paths() {
        let guess = guess_for("192.168.1.60");
        assert_eq!(guess.via, "guess");
        assert_eq!(guess.main_url, "rtsp://192.168.1.60:554/ch0");
        assert_eq!(
            guess.sub_url.as_deref(),
            Some("rtsp://192.168.1.60:554/ch1")
        );
    }

    #[test]
    fn ws_security_digest_matches_the_spec_vector() {
        // sha1(nonce + created + password), base64 — recomputed independently.
        use base64::Engine as _;
        let header = security_header("admin", "pw", b"0123456789abcdef", 0);
        let mut h = Sha1::new();
        h.update(b"0123456789abcdef");
        h.update(b"1970-01-01T00:00:00Z");
        h.update(b"pw");
        let want = base64::engine::general_purpose::STANDARD.encode(h.finalize());
        assert!(header.contains(&want), "{header}");
        assert!(header.contains("<Username>admin</Username>"));
        assert!(
            !header.contains(">pw<"),
            "the password itself is never sent"
        );
    }

    #[test]
    fn civil_time_is_right() {
        assert_eq!(civil_from_unix(0), "1970-01-01T00:00:00Z");
        assert_eq!(civil_from_unix(1_700_000_000), "2023-11-14T22:13:20Z");
    }

    #[test]
    fn service_urls_cover_typed_shapes() {
        assert_eq!(
            service_urls("192.168.1.60:8899"),
            vec!["http://192.168.1.60:8899/onvif/device_service"]
        );
        assert_eq!(service_urls("192.168.1.60").len(), 4);
        assert_eq!(service_urls("http://h/x"), vec!["http://h/x"]);
        assert_eq!(host_of("rtsp://u:p@10.0.0.2:554/ch0"), "10.0.0.2");
        assert_eq!(host_of("[fe80::1]:80"), "fe80::1");
    }

    #[tokio::test]
    async fn only_local_cameras_are_reachable() {
        assert!(require_local_host("192.168.1.60").await.is_ok());
        assert!(require_local_host("127.0.0.1").await.is_ok());
        assert!(require_local_host("10.1.2.3").await.is_ok());
        assert!(require_local_host("169.254.3.4").await.is_ok());
        assert_eq!(
            require_local_host("8.8.8.8").await.unwrap_err(),
            NOT_LOCAL_WORDS
        );
        assert_eq!(
            require_local_host("93.184.216.34").await.unwrap_err(),
            NOT_LOCAL_WORDS
        );
        assert!(require_local_host("").await.is_err());
    }

    #[tokio::test]
    async fn discovery_sends_a_probe_and_collects_matches_from_a_loopback_responder() {
        let responder = tokio::net::UdpSocket::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let target = responder.local_addr().expect("addr");
        let task = tokio::spawn(async move {
            let mut buf = vec![0u8; 4096];
            let (len, from) = responder.recv_from(&mut buf).await.expect("probe");
            let probe = String::from_utf8_lossy(&buf[..len]).into_owned();
            assert!(probe.contains("Probe") && probe.contains("NetworkVideoTransmitter"));
            responder
                .send_to(PROBE_MATCHES.as_bytes(), from)
                .await
                .expect("answer");
            // A duplicate answer must not list the camera twice.
            responder
                .send_to(PROBE_MATCHES.as_bytes(), from)
                .await
                .expect("again");
        });
        let found = discover_at(target, Duration::from_millis(600))
            .await
            .expect("discover");
        task.await.expect("responder");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].address, "192.168.1.60");
    }
}
