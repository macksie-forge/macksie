//! Optional Xtream-compatible IPTV catalog adapter.
//!
//! Core never stores provider credentials or media. It validates a
//! user-supplied public endpoint, fetches a bounded channel catalog for the
//! active request, and returns normalized metadata. Playback remains a direct
//! connection between the person's device and their chosen provider.

use reqwest::{Client, Url, redirect::Policy};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::net::{IpAddr, Ipv6Addr};
use tokio::net::lookup_host;

const MAX_CATALOG_BYTES: usize = 6 * 1024 * 1024;
const MAX_CHANNELS: usize = 5_000;

#[derive(Debug, Deserialize)]
pub struct CatalogRequest {
    pub server: String,
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Channel {
    pub name: String,
    pub stream_id: String,
    pub icon: Option<String>,
    pub category_id: Option<String>,
}

pub async fn fetch_catalog(request: &CatalogRequest) -> Result<Vec<Channel>, String> {
    let validated = validate_server(&request.server).await?;
    let mut url = validated.url;
    validate_credential("username", &request.username)?;
    validate_credential("password", &request.password)?;

    // Resolve once, reject every unsafe answer, and bind this request's
    // client to those exact addresses. Otherwise an attacker-controlled DNS
    // name could pass validation and rebind to loopback/private space during
    // reqwest's second lookup. Redirects are disabled so credentials in the
    // provider query cannot be forwarded to a different host.
    let mut client = Client::builder().redirect(Policy::none());
    if validated.host.parse::<IpAddr>().is_err() {
        client = client.resolve_to_addrs(&validated.host, &validated.addresses);
    }
    let client = client
        .build()
        .map_err(|error| format!("Could not create safe IPTV client: {error}"))?;

    url.set_path(&format!(
        "{}/player_api.php",
        url.path().trim_end_matches('/')
    ));
    url.set_query(None);
    url.query_pairs_mut()
        .append_pair("username", &request.username)
        .append_pair("password", &request.password)
        .append_pair("action", "get_live_streams");

    let response = client
        .get(url)
        .timeout(std::time::Duration::from_secs(12))
        .send()
        .await
        .map_err(|error| format!("Could not reach IPTV provider: {error}"))?;

    if !response.status().is_success() {
        return Err(format!(
            "IPTV provider rejected the request ({})",
            response.status()
        ));
    }
    if response.content_length().unwrap_or(0) > MAX_CATALOG_BYTES as u64 {
        return Err("IPTV channel catalog is too large".to_string());
    }

    let bytes = response
        .bytes()
        .await
        .map_err(|error| format!("Could not read IPTV catalog: {error}"))?;
    if bytes.len() > MAX_CATALOG_BYTES {
        return Err("IPTV channel catalog is too large".to_string());
    }

    let values: Vec<Value> = serde_json::from_slice(&bytes)
        .map_err(|_| "IPTV provider returned an invalid channel catalog".to_string())?;

    Ok(values
        .into_iter()
        .take(MAX_CHANNELS)
        .filter_map(normalize_channel)
        .collect())
}

fn normalize_channel(value: Value) -> Option<Channel> {
    let object = value.as_object()?;
    let name = object.get("name")?.as_str()?.trim();
    let stream_id = scalar_string(object.get("stream_id")?)?;
    if name.is_empty() || stream_id.is_empty() {
        return None;
    }
    Some(Channel {
        name: name.chars().take(180).collect(),
        stream_id,
        icon: object
            .get("stream_icon")
            .and_then(Value::as_str)
            .filter(|value| value.starts_with("http://") || value.starts_with("https://"))
            .map(|value| value.chars().take(2_048).collect()),
        category_id: object.get("category_id").and_then(scalar_string),
    })
}

fn scalar_string(value: &Value) -> Option<String> {
    match value {
        Value::String(value) => Some(value.chars().take(80).collect()),
        Value::Number(value) => Some(value.to_string()),
        _ => None,
    }
}

fn validate_credential(label: &str, value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() > 512 || value.chars().any(char::is_control) {
        return Err(format!("Invalid IPTV {label}"));
    }
    Ok(())
}

struct ValidatedServer {
    url: Url,
    host: String,
    addresses: Vec<std::net::SocketAddr>,
}

async fn validate_server(server: &str) -> Result<ValidatedServer, String> {
    let url =
        Url::parse(server.trim()).map_err(|_| "Enter a complete IPTV server URL".to_string())?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err("IPTV server must use http:// or https://".to_string());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("Put IPTV credentials in their separate fields".to_string());
    }

    let host = url.host_str().expect("checked host").to_string();
    let port = url
        .port_or_known_default()
        .ok_or_else(|| "IPTV server has no usable port".to_string())?;
    let addresses: Vec<_> = lookup_host((host.as_str(), port))
        .await
        .map_err(|_| "Could not resolve IPTV server".to_string())?
        .collect();
    if addresses.is_empty() {
        return Err("IPTV server did not resolve to an address".to_string());
    }
    for address in &addresses {
        if unsafe_destination(address.ip()) {
            return Err("IPTV server may not target this device or a private network".to_string());
        }
    }
    Ok(ValidatedServer {
        url,
        host,
        addresses,
    })
}

fn unsafe_destination(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => {
            address.is_private()
                || address.is_loopback()
                || address.is_link_local()
                || address.is_broadcast()
                || address.is_documentation()
                || address.is_unspecified()
                || address.is_multicast()
        }
        IpAddr::V6(address) => {
            address.is_loopback()
                || address.is_unspecified()
                || address.is_multicast()
                || is_unique_local(address)
                || is_link_local_v6(address)
        }
    }
}

fn is_unique_local(address: Ipv6Addr) -> bool {
    address.octets()[0] & 0xfe == 0xfc
}

fn is_link_local_v6(address: Ipv6Addr) -> bool {
    let octets = address.octets();
    octets[0] == 0xfe && octets[1] & 0xc0 == 0x80
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::net::Ipv4Addr;

    #[test]
    fn normalizes_string_and_numeric_stream_ids() {
        assert_eq!(
            normalize_channel(json!({"name":"News","stream_id":42})),
            Some(Channel {
                name: "News".to_string(),
                stream_id: "42".to_string(),
                icon: None,
                category_id: None,
            })
        );
    }

    #[test]
    fn rejects_private_and_loopback_destinations() {
        assert!(unsafe_destination(IpAddr::V4(Ipv4Addr::LOCALHOST)));
        assert!(unsafe_destination(IpAddr::V4(Ipv4Addr::new(
            192, 168, 1, 2
        ))));
        assert!(!unsafe_destination(IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))));
    }

    #[test]
    fn credential_validation_is_bounded() {
        assert!(validate_credential("username", "maxwell").is_ok());
        assert!(validate_credential("password", "").is_err());
        assert!(validate_credential("password", "bad\nvalue").is_err());
    }
}
