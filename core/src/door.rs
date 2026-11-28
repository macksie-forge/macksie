//! The door tunnel client — this Core's half of the door relay.
//!
//! When `door_address` is set in `core.json`, the Core opens one
//! persistent outbound connection to the door relay and registers
//! with a machine credential (see [`load_or_create_credential`]).
//! Requests a phone sends to the door arrive here as frames; each is
//! dispatched against this Core's own loopback HTTP stack, so every
//! route, session check, and throttle behaves exactly as it does for
//! a local caller. The door never holds a credential of any person's:
//! activation codes, session tokens, and device keys are created and
//! verified here, and only here.
//!
//! The tunnel is a convenience, never a dependency: if the door is
//! unreachable the Core keeps serving locally and retries with
//! backoff. Nothing about the local API changes when it is off.
//!
//! Wire protocol (shared contract with the `macksie-door` crate):
//! frames are a 4-byte big-endian length followed by one JSON object
//! tagged by `t` — hello / welcome / error / req / res / ping / pong.
//! Full description in the design note in
//! `hidden_files/app-scaffold-2026-11-28.md`.

use crate::{error::AppResult, paths::write_private_file};
use base64::{Engine, engine::general_purpose::STANDARD as B64, engine::general_purpose::URL_SAFE_NO_PAD};
use getrandom::fill;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use rustls::{ClientConfig, RootCertStore, pki_types::ServerName};
use std::{
    io,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpStream,
    sync::mpsc,
};
use tokio_rustls::TlsConnector;

/// Largest single frame on the tunnel (mirrors the relay's limit).
const MAX_FRAME: usize = 8 * 1024 * 1024;
/// The relay's first frame must be its welcome, promptly.
const WELCOME_TIMEOUT: Duration = Duration::from_secs(10);
/// Cadence for tunnel pings from this side, and the silence after
/// which the connection is presumed dead and re-opened.
const PING_EVERY: Duration = Duration::from_secs(25);
const STALE_AFTER: Duration = Duration::from_secs(90);
/// Where the credential lives inside the state dir when the config
/// does not name a path.
const DEFAULT_CREDENTIAL_FILE: &str = "door-credential";

/// One message on the tunnel. The JSON shape is the contract; both
/// sides serialize these exact field names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
enum Frame {
    Hello {
        core_id: String,
        credential: String,
        #[serde(default)]
        version: u32,
    },
    Welcome,
    Error {
        error: String,
    },
    Req {
        id: u64,
        method: String,
        path: String,
        headers: Vec<(String, String)>,
        body_b64: String,
    },
    Res {
        id: u64,
        status: u16,
        headers: Vec<(String, String)>,
        body_b64: String,
    },
    Ping,
    Pong,
}

async fn write_frame<W: AsyncWriteExt + Unpin>(writer: &mut W, frame: &Frame) -> io::Result<()> {
    let bytes = serde_json::to_vec(frame)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if bytes.len() > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frame exceeds maximum size",
        ));
    }
    writer.write_u32(bytes.len() as u32).await?;
    writer.write_all(&bytes).await?;
    writer.flush().await
}

async fn read_frame<R: AsyncReadExt + Unpin>(reader: &mut R) -> io::Result<Option<Frame>> {
    let length = match reader.read_u32().await {
        Ok(length) => length,
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    };
    if length as usize > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frame exceeds maximum size",
        ));
    }
    let mut buffer = vec![0u8; length as usize];
    reader.read_exact(&mut buffer).await?;
    serde_json::from_slice(&buffer)
        .map(Some)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

/// Headers that describe the hop, not the message — never forwarded
/// onto the loopback stack (it sets its own).
fn is_hop_by_hop(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "connection"
            | "keep-alive"
            | "proxy-authenticate"
            | "proxy-authorization"
            | "te"
            | "trailer"
            | "transfer-encoding"
            | "upgrade"
            | "host"
            | "content-length"
    )
}

/// The hex SHA-256 of a door credential — the only form of it the
/// relay ever needs, and the form printed for provisioning.
pub fn credential_sha256_hex(credential: &str) -> String {
    Sha256::digest(credential.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Loads this Core's door credential, generating and persisting one
/// on first use. The credential is a machine secret for the tunnel —
/// it authenticates *this Core* to the door, never a person — and it
/// lives in the state dir at mode 0600 like every other Core secret.
/// The relay stores only its SHA-256, printed here at generation time
/// so the founder can provision the door's config.
pub fn load_or_create_credential(
    state_dir: &Path,
    configured_path: Option<&str>,
) -> AppResult<String> {
    let path: PathBuf = match configured_path {
        Some(raw) => {
            let candidate = PathBuf::from(raw);
            if candidate.is_absolute() {
                candidate
            } else {
                state_dir.join(candidate)
            }
        }
        None => state_dir.join(DEFAULT_CREDENTIAL_FILE),
    };
    if path.exists() {
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
        let credential = text.trim().to_string();
        if credential.is_empty() {
            return Err(format!(
                "Door credential file {} is empty; remove it to generate a fresh one",
                path.display()
            ));
        }
        return Ok(credential);
    }

    let mut bytes = [0u8; 32];
    fill(&mut bytes).map_err(|error| format!("Could not draw randomness: {error}"))?;
    let credential = URL_SAFE_NO_PAD.encode(bytes);
    write_private_file(&path, credential.as_bytes())?;
    eprintln!(
        "Door: generated a tunnel credential at {}",
        path.display()
    );
    eprintln!(
        "Door: provision the relay with this credential SHA-256: {}",
        credential_sha256_hex(&credential)
    );
    Ok(credential)
}

/// The TLS client configuration for the door tunnel, built once
/// per process: system roots, no client certificate. The split of
/// trust is deliberate — TLS proves the *door's* identity to the
/// Core (a phone-home can never be silently redirected to an
/// impostor relay), while the machine credential inside the tunnel
/// proves the Core to the door.
fn tls_client_config() -> Result<Arc<ClientConfig>, String> {
    static CONFIG: OnceLock<Result<Arc<ClientConfig>, String>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            // Pin the process crypto provider explicitly: the
            // workspace lock carries two (aws-lc-rs and ring) via
            // other crates, and an ambiguous default is a panic. If
            // another part of the process already installed one,
            // that one stands — both are sound.
            let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
            let loaded = rustls_native_certs::load_native_certs();
            if loaded.certs.is_empty() {
                return Err(
                    "no native root certificates could be loaded for the door TLS"
                        .to_string(),
                );
            }
            let mut roots = RootCertStore::empty();
            for cert in loaded.certs {
                let _ = roots.add(cert);
            }
            let config = ClientConfig::builder()
                .with_root_certificates(roots)
                .with_no_client_auth();
            Ok(Arc::new(config))
        })
        .clone()
}

/// The TLS server name for a door address: its host part, which
/// the relay's certificate must name.
fn server_name_for(door_address: &str) -> Result<ServerName<'static>, String> {
    let host = door_address
        .rsplit_once(':')
        .map(|(host, _)| host)
        .unwrap_or(door_address)
        .trim_matches(|c| c == '[' || c == ']');
    ServerName::try_from(host.to_string())
        .map_err(|_| format!("door address host {host} is not a valid TLS server name"))
}

/// How a tunnel attempt ended — auth refusals retry slowly (a human
/// has to fix the provisioning), everything else retries quickly.
enum TunnelExit {
    Retry,
    AuthRefused(String),
}

/// Spawns the tunnel loop as a detached task for the life of the
/// process, following the Core's other background spawns. Never
/// blocks startup; never takes the Core down with it.
pub fn spawn_door_tunnel(
    door_address: String,
    door_tls: bool,
    core_id: String,
    credential: String,
    local_base: String,
) {
    tokio::spawn(async move {
        let client = reqwest::Client::new();
        let mut backoff = Duration::from_secs(1);
        loop {
            match connect_and_serve(
                &door_address,
                door_tls,
                &core_id,
                &credential,
                &local_base,
                &client,
            )
            .await
            {
                Ok(()) => {
                    backoff = Duration::from_secs(1);
                }
                Err(TunnelExit::Retry) => {}
                Err(TunnelExit::AuthRefused(reason)) => {
                    eprintln!(
                        "Door: the relay refused this Core's credential ({reason}); \
                         retrying in 60 s — check the door's provisioning"
                    );
                    tokio::time::sleep(Duration::from_secs(60)).await;
                    continue;
                }
            }
            tokio::time::sleep(backoff).await;
            backoff = (backoff * 2).min(Duration::from_secs(30));
        }
    });
}

async fn connect_and_serve(
    door_address: &str,
    door_tls: bool,
    core_id: &str,
    credential: &str,
    local_base: &str,
    client: &reqwest::Client,
) -> Result<(), TunnelExit> {
    let tcp = TcpStream::connect(door_address)
        .await
        .map_err(|_| TunnelExit::Retry)?;
    if door_tls {
        let config = tls_client_config().map_err(|error| {
            eprintln!("Door: TLS is configured but unusable: {error}");
            TunnelExit::AuthRefused("tls-config".to_string())
        })?;
        let name = server_name_for(door_address).map_err(|error| {
            eprintln!("Door: {error}");
            TunnelExit::AuthRefused("tls-name".to_string())
        })?;
        let tls = TlsConnector::from(config)
            .connect(name, tcp)
            .await
            .map_err(|_| TunnelExit::Retry)?;
        serve(tls, door_address, core_id, credential, local_base, client).await
    } else {
        serve(tcp, door_address, core_id, credential, local_base, client).await
    }
}

/// One tunnel session over an established stream — plain TCP on a
/// trusted LAN, or the TLS stream when `door_tls` is set.
/// Everything past the handshake is identical either way: the
/// frame protocol does not know which transport carries it.
async fn serve<S>(
    stream: S,
    door_address: &str,
    core_id: &str,
    credential: &str,
    local_base: &str,
    client: &reqwest::Client,
) -> Result<(), TunnelExit>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (mut reader, mut writer) = tokio::io::split(stream);

    write_frame(
        &mut writer,
        &Frame::Hello {
            core_id: core_id.to_string(),
            credential: credential.to_string(),
            version: 1,
        },
    )
    .await
    .map_err(|_| TunnelExit::Retry)?;
    let first = tokio::time::timeout(WELCOME_TIMEOUT, read_frame(&mut reader))
        .await
        .map_err(|_| TunnelExit::Retry)?
        .map_err(|_| TunnelExit::Retry)?;
    match first {
        Some(Frame::Welcome) => {}
        Some(Frame::Error { error }) => return Err(TunnelExit::AuthRefused(error)),
        _ => return Err(TunnelExit::Retry),
    }
    eprintln!("Door: tunnel up to {door_address}");

    let (outbound_tx, mut outbound_rx) = mpsc::channel::<Frame>(256);
    let writer_task = tokio::spawn(async move {
        while let Some(frame) = outbound_rx.recv().await {
            if write_frame(&mut writer, &frame).await.is_err() {
                break;
            }
        }
    });
    // Reader task + channel, mirroring the relay: a bare socket read
    // is not cancel-safe and must never sit inside a select!.
    let (events_tx, mut events_rx) = mpsc::channel::<Frame>(256);
    let reader_task = tokio::spawn(async move {
        loop {
            match read_frame(&mut reader).await {
                Ok(Some(frame)) => {
                    if events_tx.send(frame).await.is_err() {
                        break;
                    }
                }
                _ => break,
            }
        }
    });

    let mut last_seen = tokio::time::Instant::now();
    let mut pings = tokio::time::interval(PING_EVERY);
    pings.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let outcome = loop {
        tokio::select! {
            event = events_rx.recv() => {
                let Some(frame) = event else { break Err(TunnelExit::Retry) };
                last_seen = tokio::time::Instant::now();
                match frame {
                    Frame::Req { .. } => {
                        let outbound = outbound_tx.clone();
                        let client = client.clone();
                        let local_base = local_base.to_string();
                        tokio::spawn(async move {
                            let response = dispatch(&client, &local_base, frame).await;
                            let _ = outbound.send(response).await;
                        });
                    }
                    Frame::Ping => {
                        let _ = outbound_tx.send(Frame::Pong).await;
                    }
                    Frame::Pong => {}
                    _ => {}
                }
            }
            _ = pings.tick() => {
                if last_seen.elapsed() > STALE_AFTER {
                    break Err(TunnelExit::Retry);
                }
                let _ = outbound_tx.send(Frame::Ping).await;
            }
        }
    };
    writer_task.abort();
    reader_task.abort();
    eprintln!("Door: tunnel to {door_address} closed; will reconnect");
    outcome
}

/// Answers one relayed request from this Core's own loopback stack.
/// Whatever the local stack says — including its 401s — is the
/// answer; the tunnel adds no judgment of its own.
async fn dispatch(client: &reqwest::Client, local_base: &str, frame: Frame) -> Frame {
    let Frame::Req {
        id,
        method,
        path,
        headers,
        body_b64,
    } = frame
    else {
        unreachable!("dispatch is only called for request frames");
    };
    let fallback = |body: &'static str| Frame::Res {
        id,
        status: 502,
        headers: vec![(
            "content-type".to_string(),
            "text/plain".to_string(),
        )],
        body_b64: B64.encode(body.as_bytes()),
    };

    let Ok(method) = reqwest::Method::from_bytes(method.as_bytes()) else {
        return fallback("method");
    };
    let body = B64.decode(body_b64.as_bytes()).unwrap_or_default();
    let mut request = client.request(method, format!("{local_base}{path}"));
    for (name, value) in &headers {
        if is_hop_by_hop(name) {
            continue;
        }
        let Ok(header_name) = reqwest::header::HeaderName::from_bytes(name.as_bytes()) else {
            continue;
        };
        let Ok(header_value) = reqwest::header::HeaderValue::from_str(value) else {
            continue;
        };
        request = request.header(header_name, header_value);
    }
    let response = match request.body(body).send().await {
        Ok(response) => response,
        Err(_) => return fallback("core-error"),
    };
    let status = response.status().as_u16();
    let headers: Vec<(String, String)> = response
        .headers()
        .iter()
        .filter(|(name, _)| !is_hop_by_hop(name.as_str()))
        .filter_map(|(name, value)| {
            value
                .to_str()
                .ok()
                .map(|value| (name.as_str().to_string(), value.to_string()))
        })
        .collect();
    match response.bytes().await {
        Ok(bytes) => Frame::Res {
            id,
            status,
            headers,
            body_b64: B64.encode(&bytes),
        },
        Err(_) => fallback("core-error"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn credential_is_generated_once_and_reloaded() {
        let directory = tempdir().expect("temporary directory");
        let first =
            load_or_create_credential(directory.path(), None).expect("generate credential");
        assert!(!first.is_empty());
        let path = directory.path().join(DEFAULT_CREDENTIAL_FILE);
        assert!(path.exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path)
                .expect("credential metadata")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let second =
            load_or_create_credential(directory.path(), None).expect("reload credential");
        assert_eq!(first, second);
    }

    #[test]
    fn credential_hash_is_stable_hex() {
        let hex = credential_sha256_hex("correct horse");
        assert_eq!(hex.len(), 64);
        assert!(hex.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(hex, credential_sha256_hex("correct horse"));
        assert_ne!(hex, credential_sha256_hex("wrong horse"));
    }

    #[test]
    fn frames_round_trip_through_json() {
        let frame = Frame::Req {
            id: 3,
            method: "GET".to_string(),
            path: "/api/v1/seeds/entry-state".to_string(),
            headers: vec![("authorization".to_string(), "Bearer x".to_string())],
            body_b64: String::new(),
        };
        let text = serde_json::to_string(&frame).expect("serialize");
        let back: Frame = serde_json::from_str(&text).expect("deserialize");
        assert_eq!(frame, back);
    }

    #[test]
    fn server_name_comes_from_the_address_host() {
        let name = server_name_for("door.macksie.com:7443").expect("dns name");
        assert!(format!("{name:?}").contains("door.macksie.com"));
        assert!(server_name_for("192.0.2.1:7443").is_ok());
        assert!(server_name_for("door.macksie.com").is_ok());
    }

    #[test]
    fn tls_client_config_builds_from_system_roots() {
        assert!(tls_client_config().is_ok());
    }

    #[tokio::test]
    async fn frames_round_trip_over_a_duplex_stream() {
        let (mut a, mut b) = tokio::io::duplex(4096);
        let frame = Frame::Res {
            id: 9,
            status: 200,
            headers: vec![("content-type".to_string(), "application/json".to_string())],
            body_b64: "e30=".to_string(),
        };
        write_frame(&mut a, &frame).await.expect("write frame");
        let back = read_frame(&mut b).await.expect("read frame").expect("a frame");
        assert_eq!(frame, back);
    }
}
