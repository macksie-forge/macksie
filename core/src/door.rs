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
//!
//! Protocol version 2 adds chunked streaming for bodies too big for
//! one frame, in both directions: a body at or under
//! `SMALL_BODY_MAX` rides the original single `req`/`res` frame,
//! byte for byte as it always has; a larger body opens with
//! `reqbegin`/`resbegin`, follows with `chunk` frames of
//! `CHUNK_BYTES` raw bytes each (base64 inside the frame, as bodies
//! always were), and closes with `chunkend` — or `chunkabort` when
//! the sender gives up. Version 2 is negotiated in the handshake:
//! the hello carries this Core's version, and the relay's welcome
//! carries its own (a version-1 welcome has no such field and reads
//! as 0). Chunk frames are only ever sent to a peer that declared
//! version 2, so a mixed pair behaves exactly as version 1 always
//! did — with one deliberate improvement: where version 1 let an
//! oversize response kill the tunnel's writer, a version-2 Core
//! talking to a version-1 relay answers a small 502 for that one
//! request and logs why, and the tunnel stands.

use crate::{error::AppResult, paths::write_private_file};
use base64::{
    Engine, engine::general_purpose::STANDARD as B64, engine::general_purpose::URL_SAFE_NO_PAD,
};
use getrandom::fill;
use rustls::{ClientConfig, RootCertStore, pki_types::ServerName};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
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
/// The door protocol version this Core speaks. Version 2 is the
/// chunked-streaming protocol described in the module headnote;
/// version 1 (the original) moved every body whole inside one frame.
const PROTOCOL_VERSION: u32 = 2;
/// Bodies at or under this size ride the original single frame,
/// exactly as they always have. It is the relay's original whole-
/// body cap, so anything that ever passed the door still passes in
/// the old shape.
const SMALL_BODY_MAX: usize = 4 * 1024 * 1024;
/// Raw bytes per `chunk` frame when a body streams. Base64 grows a
/// chunk to ~341 KiB on the wire — far under `MAX_FRAME`, small
/// enough that the relay's memory stays bounded no matter how large
/// the whole body is.
const CHUNK_BYTES: usize = 256 * 1024;
/// The safety bound on one streamed body: 2 GiB, the Library files
/// shelf's own upload cap. Full phone photos and whole songs pass
/// far under it; it exists so a runaway or hostile stream cannot
/// fill this Core's spool disk (requests) or run forever
/// (responses), not to size ordinary traffic.
const MAX_STREAM_BODY: u64 = 2 * 1024 * 1024 * 1024;
/// Depth of the frame queues inside one tunnel session. At
/// `CHUNK_BYTES` per queued chunk this bounds in-flight tunnel
/// memory to a few MiB per direction, and a slow reader backs the
/// whole chain up instead of buffering the body.
const FRAME_QUEUE: usize = 16;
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
    Welcome {
        /// The relay's protocol version. Absent (0) from a
        /// version-1 relay; a version-1 Core reads this variant as
        /// a bare welcome and ignores the field entirely (pinned by
        /// the relay crate's tests), so sending it is always safe.
        #[serde(default)]
        version: u32,
    },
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
    /// Opens a streamed request body: the relay sends this instead
    /// of `Req` when the phone's body exceeds `SMALL_BODY_MAX`,
    /// followed by `Chunk` frames and one `ChunkEnd`.
    ReqBegin {
        id: u64,
        method: String,
        path: String,
        headers: Vec<(String, String)>,
    },
    /// Opens a streamed response body, the mirror of `ReqBegin`.
    ResBegin {
        id: u64,
        status: u16,
        headers: Vec<(String, String)>,
    },
    /// One slice of a streamed body, in order for its `id`.
    Chunk {
        id: u64,
        data_b64: String,
    },
    /// The streamed body for `id` is complete.
    ChunkEnd {
        id: u64,
    },
    /// The streamed body for `id` is abandoned; discard it whole.
    ChunkAbort {
        id: u64,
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

/// Whether a frame serializes within `MAX_FRAME` — checked before
/// a frame is handed to the writer, so an oversize frame is refused
/// here, by the code that built it, instead of killing the tunnel's
/// writer task the way version 1 let it.
fn frame_fits(frame: &Frame) -> bool {
    serde_json::to_vec(frame).is_ok_and(|bytes| bytes.len() <= MAX_FRAME)
}

/// Set on every request this Core answers for the relay, so a road
/// that is only for this machine can tell the difference.
pub const RELAYED_HEADER: &str = "x-macksie-relayed";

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
            | RELAYED_HEADER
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
        let text = crate::state_seal::read_to_string(&path)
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
    eprintln!("Door: generated a tunnel credential at {}", path.display());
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
                    "no native root certificates could be loaded for the door TLS".to_string(),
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
    spool_dir: PathBuf,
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
                &spool_dir,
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
    spool_dir: &Path,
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
        serve(
            tls,
            door_address,
            core_id,
            credential,
            local_base,
            client,
            spool_dir,
        )
        .await
    } else {
        serve(
            tcp,
            door_address,
            core_id,
            credential,
            local_base,
            client,
            spool_dir,
        )
        .await
    }
}

/// One request body being spooled to disk as its chunks arrive.
/// The file — never RAM — holds the body, however large it grows
/// (up to `MAX_STREAM_BODY`); the entry itself is a handle and a
/// count.
struct Spool {
    id: u64,
    file: std::fs::File,
    path: PathBuf,
    method: String,
    request_path: String,
    headers: Vec<(String, String)>,
    written: u64,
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
    spool_dir: &Path,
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
            version: PROTOCOL_VERSION,
        },
    )
    .await
    .map_err(|_| TunnelExit::Retry)?;
    let first = tokio::time::timeout(WELCOME_TIMEOUT, read_frame(&mut reader))
        .await
        .map_err(|_| TunnelExit::Retry)?
        .map_err(|_| TunnelExit::Retry)?;
    // The welcome names the relay's protocol version (absent = 1's
    // shape, read as 0). Chunked frames flow only toward a relay
    // that declared version 2; anything older gets exactly the
    // version-1 conversation.
    let relay_version = match first {
        Some(Frame::Welcome { version }) => version,
        Some(Frame::Error { error }) => return Err(TunnelExit::AuthRefused(error)),
        _ => return Err(TunnelExit::Retry),
    };
    let streaming = relay_version >= PROTOCOL_VERSION;
    eprintln!("Door: tunnel up to {door_address}");

    // A previous session may have died mid-spool; its partial bodies
    // are worthless, so the spool starts empty every session.
    if let Ok(entries) = std::fs::read_dir(spool_dir) {
        for entry in entries.flatten() {
            let _ = std::fs::remove_file(entry.path());
        }
    }

    let (outbound_tx, mut outbound_rx) = mpsc::channel::<Frame>(FRAME_QUEUE);
    let writer_task = tokio::spawn(async move {
        while let Some(frame) = outbound_rx.recv().await {
            if write_frame(&mut writer, &frame).await.is_err() {
                break;
            }
        }
    });
    // Reader task + channel, mirroring the relay: a bare socket read
    // is not cancel-safe and must never sit inside a select!.
    let (events_tx, mut events_rx) = mpsc::channel::<Frame>(FRAME_QUEUE);
    let reader_task = tokio::spawn(async move {
        while let Ok(Some(frame)) = read_frame(&mut reader).await {
            if events_tx.send(frame).await.is_err() {
                break;
            }
        }
    });

    let mut spools: std::collections::HashMap<u64, Spool> = std::collections::HashMap::new();
    // Ids whose streamed request already failed here (bad chunk,
    // over the stream bound): their remaining chunks are swallowed
    // until the end frame, and the refusal already sent stands.
    let mut refused: std::collections::HashSet<u64> = std::collections::HashSet::new();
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
                            dispatch(&client, &local_base, frame, &outbound, streaming).await;
                        });
                    }
                    Frame::ReqBegin { id, method, path, headers } => {
                        let spool_path = spool_dir.join(format!("req-{id}.part"));
                        let opened = std::fs::create_dir_all(spool_dir)
                            .and_then(|()| std::fs::File::create(&spool_path));
                        match opened {
                            Ok(file) => {
                                spools.insert(id, Spool {
                                    id,
                                    file,
                                    path: spool_path,
                                    method,
                                    request_path: path,
                                    headers,
                                    written: 0,
                                });
                            }
                            Err(error) => {
                                eprintln!("Door: a streamed request could not be spooled: {error}");
                                refused.insert(id);
                                let _ = outbound_tx.send(refusal(id, 502, "spool")).await;
                            }
                        }
                    }
                    Frame::Chunk { id, data_b64 } => {
                        if refused.contains(&id) {
                            continue;
                        }
                        let Some(spool) = spools.get_mut(&id) else { continue };
                        use std::io::Write as _;
                        match B64.decode(data_b64.as_bytes()) {
                            Ok(bytes) => {
                                spool.written += bytes.len() as u64;
                                if spool.written > MAX_STREAM_BODY {
                                    eprintln!(
                                        "Door: a streamed request passed the {}-byte stream bound; \
                                         refusing it and keeping the tunnel",
                                        MAX_STREAM_BODY
                                    );
                                    let path = spool.path.clone();
                                    spools.remove(&id);
                                    let _ = std::fs::remove_file(&path);
                                    refused.insert(id);
                                    let _ = outbound_tx.send(refusal(id, 413, "large")).await;
                                } else if spool.file.write_all(&bytes).is_err() {
                                    let path = spool.path.clone();
                                    spools.remove(&id);
                                    let _ = std::fs::remove_file(&path);
                                    refused.insert(id);
                                    let _ = outbound_tx.send(refusal(id, 502, "spool")).await;
                                }
                            }
                            Err(_) => {
                                let path = spool.path.clone();
                                spools.remove(&id);
                                let _ = std::fs::remove_file(&path);
                                refused.insert(id);
                                let _ = outbound_tx.send(refusal(id, 502, "chunk")).await;
                            }
                        }
                    }
                    Frame::ChunkEnd { id } => {
                        if refused.remove(&id) {
                            continue;
                        }
                        let Some(spool) = spools.remove(&id) else { continue };
                        let outbound = outbound_tx.clone();
                        let client = client.clone();
                        let local_base = local_base.to_string();
                        tokio::spawn(async move {
                            dispatch_spooled(&client, &local_base, spool, &outbound, streaming).await;
                        });
                    }
                    Frame::ChunkAbort { id } => {
                        refused.remove(&id);
                        if let Some(spool) = spools.remove(&id) {
                            let _ = std::fs::remove_file(&spool.path);
                        }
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
    for (_, spool) in spools {
        let _ = std::fs::remove_file(&spool.path);
    }
    writer_task.abort();
    reader_task.abort();
    eprintln!("Door: tunnel to {door_address} closed; will reconnect");
    outcome
}

/// A small whole-frame refusal for one request — the answer a
/// streamed request gets when it cannot be carried, in the old
/// protocol's own shape so the relay pairs it like any response.
fn refusal(id: u64, status: u16, body: &'static str) -> Frame {
    Frame::Res {
        id,
        status,
        headers: vec![("content-type".to_string(), "text/plain".to_string())],
        body_b64: B64.encode(body.as_bytes()),
    }
}

/// The door's replay gate — the ONLY judgment the tunnel adds.
///
/// Two shapes are refused before any URL is built:
///
/// 1. **Unsanitary paths.** The path must begin with exactly one
///    `/` and may not contain `@`, `\\`, `..`, or any whitespace
///    or control character. The `@` rule kills a real attack
///    shape, not a theoretical one: the loopback URL is built as
///    `{local_base}{path}`, so a path beginning with `@` would
///    turn the loopback authority into userinfo and point the
///    request at an attacker's host.
/// 2. **Roads that are not the door's business.** The door exists
///    for the public porch (pages, Plaza, assets, uploads, the
///    joining knock, signups) and for the member's own app away
///    from home (the API roads, session-gated as always — the
///    library upload/download streams in `http_door_stream` ride
///    exactly this way). Anything outside those prefixes is
///    refused by default, and the house-internal waiting list is
///    refused by name even though it sits under an allowed
///    prefix: it was built local-only on purpose, and the door
///    does not widen it.
fn replay_allowed(method: &str, path: &str) -> bool {
    if !path.starts_with('/') || path.starts_with("//") {
        return false;
    }
    if path
        .chars()
        .any(|c| c == '@' || c == '\\' || c.is_whitespace() || c.is_control())
    {
        return false;
    }
    if path.contains("..") {
        return false;
    }
    let path_only = path.split(['?', '#']).next().unwrap_or(path);
    // Local-only roads, refused by name whatever the method.
    if path_only == "/api/v1/joining/waiting" {
        return false;
    }
    match path_only {
        "/"
        | "/index.html"
        | "/favicon.ico"
        | "/styles.css"
        | "/macksie-app.js"
        | "/wards-data.js"
        | "/robots.txt"
        | "/apple-touch-icon.png"
        | "/apple-touch-icon-precomposed.png"
        | "/health" => true,
        "/api/v1/joining" | "/api/v1/signup" => method == "POST",
        _ => {
            path_only.starts_with("/api/v1/")
                || (path_only.starts_with("/assets/") && method == "GET")
                || (path_only.starts_with("/uploads/") && method == "GET")
        }
    }
}

/// Answers one relayed request from this Core's own loopback stack.
/// Whatever the local stack says — including its 401s — is the
/// answer; the tunnel adds no judgment of its own.
async fn dispatch(
    client: &reqwest::Client,
    local_base: &str,
    frame: Frame,
    outbound: &mpsc::Sender<Frame>,
    streaming: bool,
) {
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
    if !replay_allowed(&method, &path) {
        let _ = outbound.send(refusal(id, 403, "not-allowed")).await;
        return;
    }
    let Ok(method) = reqwest::Method::from_bytes(method.as_bytes()) else {
        let _ = outbound.send(refusal(id, 502, "method")).await;
        return;
    };
    let body = B64.decode(body_b64.as_bytes()).unwrap_or_default();
    let mut request = client
        .request(method, format!("{local_base}{path}"))
        .header("x-macksie-via-door", "1")
        .header(RELAYED_HEADER, "1");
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
        Err(_) => {
            let _ = outbound.send(refusal(id, 502, "core-error")).await;
            return;
        }
    };
    send_response(outbound, id, response, streaming).await;
}

/// Answers one streamed request: the body is the spool file,
/// streamed into the loopback stack off disk — never loaded whole.
async fn dispatch_spooled(
    client: &reqwest::Client,
    local_base: &str,
    spool: Spool,
    outbound: &mpsc::Sender<Frame>,
    streaming: bool,
) {
    let id_path = spool.path.clone();
    let id = spool.id;
    if !replay_allowed(&spool.method, &spool.request_path) {
        let _ = std::fs::remove_file(&id_path);
        let _ = outbound.send(refusal(id, 403, "not-allowed")).await;
        return;
    }
    let Ok(method) = reqwest::Method::from_bytes(spool.method.as_bytes()) else {
        let _ = std::fs::remove_file(&id_path);
        let _ = outbound.send(refusal(id, 502, "method")).await;
        return;
    };
    let file = match tokio::fs::File::open(&spool.path).await {
        Ok(file) => file,
        Err(_) => {
            let _ = std::fs::remove_file(&id_path);
            let _ = outbound.send(refusal(id, 502, "spool")).await;
            return;
        }
    };
    let stream = tokio_util::io::ReaderStream::new(file);
    let mut request = client
        .request(method, format!("{local_base}{}", spool.request_path))
        .header("x-macksie-via-door", "1")
        .header(RELAYED_HEADER, "1")
        .body(reqwest::Body::wrap_stream(stream));
    for (name, value) in &spool.headers {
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
    let response = request.send().await;
    // The upload has been read by now (or refused); the spool's
    // work is done either way.
    let _ = std::fs::remove_file(&id_path);
    let response = match response {
        Ok(response) => response,
        Err(_) => {
            let _ = outbound.send(refusal(id, 502, "core-error")).await;
            return;
        }
    };
    send_response(outbound, id, response, streaming).await;
}

/// Sends one loopback response back down the tunnel, in the shape
/// the relay's protocol version allows:
///
/// - A body that fits the old single frame — and every body, when
///   the relay is version 1 — rides one `Res` frame, byte for byte
///   the version-1 answer.
/// - A larger body to a version-2 relay streams: buffered only
///   until it proves larger than `SMALL_BODY_MAX`, then chunked
///   straight off the loopback socket, so this Core never holds a
///   whole large body either.
/// - A larger body to a version-1 relay is the one place the old
///   behaviour is deliberately improved: version 1 let the
///   oversize frame kill the tunnel's writer; here the request
///   alone is refused (a small 502) and the refusal is logged.
async fn send_response(
    outbound: &mpsc::Sender<Frame>,
    id: u64,
    mut response: reqwest::Response,
    streaming: bool,
) {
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

    if !streaming {
        // Version-1 conversation, exactly as it was: the whole body
        // in one frame — unless the frame itself cannot carry it,
        // where version 1 broke the tunnel and this refuses the
        // request instead.
        let frame = match response.bytes().await {
            Ok(bytes) => Frame::Res {
                id,
                status,
                headers,
                body_b64: B64.encode(&bytes),
            },
            Err(_) => refusal(id, 502, "core-error"),
        };
        if frame_fits(&frame) {
            let _ = outbound.send(frame).await;
        } else {
            eprintln!(
                "Door: a response is too large for the old relay's single frame; \
                 refusing that request only — the tunnel stands (mixed-version limit)"
            );
            let _ = outbound.send(refusal(id, 502, "large")).await;
        }
        return;
    }

    // Version-2 conversation: hold the body only until it proves
    // small (one old frame, unchanged) or large (stream the rest).
    let mut held: Vec<u8> = Vec::new();
    let mut sent_begin = false;
    let mut carry: Vec<u8> = Vec::new();
    let mut total: u64 = 0;
    loop {
        match response.chunk().await {
            Ok(Some(bytes)) => {
                total += bytes.len() as u64;
                if total > MAX_STREAM_BODY {
                    eprintln!(
                        "Door: a response passed the {}-byte stream bound; \
                         aborting that response only — the tunnel stands",
                        MAX_STREAM_BODY
                    );
                    if sent_begin {
                        let _ = outbound.send(Frame::ChunkAbort { id }).await;
                    } else {
                        let _ = outbound.send(refusal(id, 502, "large")).await;
                    }
                    return;
                }
                if !sent_begin {
                    held.extend_from_slice(&bytes);
                    if held.len() <= SMALL_BODY_MAX {
                        continue;
                    }
                    // Proven large: open the stream and flush what
                    // was held as the first chunks.
                    if outbound
                        .send(Frame::ResBegin {
                            id,
                            status,
                            headers: headers.clone(),
                        })
                        .await
                        .is_err()
                    {
                        return;
                    }
                    sent_begin = true;
                    carry = std::mem::take(&mut held);
                } else {
                    carry.extend_from_slice(&bytes);
                }
                while carry.len() >= CHUNK_BYTES {
                    let piece: Vec<u8> = carry.drain(..CHUNK_BYTES).collect();
                    if outbound
                        .send(Frame::Chunk {
                            id,
                            data_b64: B64.encode(&piece),
                        })
                        .await
                        .is_err()
                    {
                        return;
                    }
                }
            }
            Ok(None) => break,
            Err(_) => {
                if sent_begin {
                    let _ = outbound.send(Frame::ChunkAbort { id }).await;
                } else {
                    let _ = outbound.send(refusal(id, 502, "core-error")).await;
                }
                return;
            }
        }
    }
    if !sent_begin {
        let _ = outbound
            .send(Frame::Res {
                id,
                status,
                headers,
                body_b64: B64.encode(&held),
            })
            .await;
        return;
    }
    if !carry.is_empty() {
        let _ = outbound
            .send(Frame::Chunk {
                id,
                data_b64: B64.encode(&carry),
            })
            .await;
    }
    let _ = outbound.send(Frame::ChunkEnd { id }).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn credential_is_generated_once_and_reloaded() {
        let directory = tempdir().expect("temporary directory");
        let first = load_or_create_credential(directory.path(), None).expect("generate credential");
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
        let second = load_or_create_credential(directory.path(), None).expect("reload credential");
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

    #[test]
    fn welcome_without_a_version_reads_as_the_old_relay() {
        // A version-1 relay sends a bare welcome; it must parse,
        // with the version reading as absent (0).
        let back: Frame = serde_json::from_str(r#"{"t":"welcome"}"#).expect("bare welcome parses");
        assert_eq!(back, Frame::Welcome { version: 0 });
        let v2: Frame =
            serde_json::from_str(r#"{"t":"welcome","version":2}"#).expect("v2 welcome parses");
        assert_eq!(v2, Frame::Welcome { version: 2 });
    }

    #[test]
    fn chunked_frames_round_trip_through_json() {
        let frames = [
            Frame::ReqBegin {
                id: 5,
                method: "POST".to_string(),
                path: "/api/v1/library/upload".to_string(),
                headers: vec![],
            },
            Frame::ResBegin {
                id: 5,
                status: 200,
                headers: vec![],
            },
            Frame::Chunk {
                id: 5,
                data_b64: "e30=".to_string(),
            },
            Frame::ChunkEnd { id: 5 },
            Frame::ChunkAbort { id: 5 },
        ];
        for frame in frames {
            let text = serde_json::to_string(&frame).expect("serialize");
            let back: Frame = serde_json::from_str(&text).expect("deserialize");
            assert_eq!(frame, back);
        }
    }

    #[test]
    fn frame_fits_rejects_a_frame_past_the_wire_limit() {
        let big = Frame::Res {
            id: 1,
            status: 200,
            headers: vec![],
            body_b64: "A".repeat(MAX_FRAME),
        };
        assert!(!frame_fits(&big));
        assert!(frame_fits(&Frame::Ping));
    }

    #[test]
    fn replay_allowlist_admits_the_public_face_only() {
        // The porch pages and public prefixes ride the door.
        assert!(replay_allowed("GET", "/"));
        assert!(replay_allowed("GET", "/index.html"));
        assert!(replay_allowed("GET", "/styles.css"));
        assert!(replay_allowed("GET", "/health"));
        assert!(replay_allowed("GET", "/api/v1/plaza/topics"));
        assert!(replay_allowed(
            "GET",
            "/api/v1/plaza/topics/1/posts?offset=2"
        ));
        assert!(replay_allowed("POST", "/api/v1/plaza/topics/1/posts"));
        assert!(replay_allowed("GET", "/assets/butterfly.svg"));
        assert!(replay_allowed("GET", "/uploads/knight/pic.png"));
        assert!(replay_allowed("POST", "/api/v1/joining"));
        assert!(replay_allowed("POST", "/api/v1/signup"));
        // The member's own roads ride it too, session-gated as
        // always (the door-stream suite proves the library pair).
        assert!(replay_allowed("POST", "/api/v1/accounts/login"));
        assert!(replay_allowed("GET", "/api/v1/accounts/me"));
        assert!(replay_allowed(
            "POST",
            "/api/v1/library/upload?shelf=files&name=big.bin"
        ));
        assert!(replay_allowed(
            "GET",
            "/api/v1/library/bytes?shelf=files&path=big.bin"
        ));
        // Refused: the local-only waiting list, by name, any method.
        assert!(!replay_allowed("GET", "/api/v1/joining/waiting"));
        assert!(!replay_allowed("POST", "/api/v1/joining/waiting"));
        // Refused: method mismatches on the named roads.
        assert!(!replay_allowed("GET", "/api/v1/joining"));
        assert!(!replay_allowed("GET", "/api/v1/signup"));
        assert!(!replay_allowed("DELETE", "/uploads/knight/pic.png"));
        assert!(!replay_allowed("POST", "/assets/butterfly.svg"));
        // Refused: anything outside the allowed prefixes.
        assert!(!replay_allowed("GET", "/metrics"));
        assert!(!replay_allowed("GET", "/debug/pprof"));
        assert!(!replay_allowed("GET", "api/v1/plaza/topics"));
        assert!(!replay_allowed("GET", ""));
    }

    #[test]
    fn replay_allowlist_kills_the_userinfo_ssrf_shape() {
        // The sweep's open question, settled: a path beginning with
        // `@` would make reqwest read the loopback authority as
        // userinfo and send the request to the named host instead.
        // The sanitizer refuses every such shape before the URL is
        // built, so the claim is dead in code.
        assert!(!replay_allowed("GET", "@evil.example/api/v1/plaza"));
        assert!(!replay_allowed("GET", "/@evil.example/"));
        assert!(!replay_allowed("GET", "//evil.example/api/v1/plaza"));
        assert!(!replay_allowed("GET", "/api/v1/plaza/../../accounts"));
        assert!(!replay_allowed("GET", "/api\\v1\\plaza"));
        assert!(!replay_allowed("GET", "/api/v1/plaza topics"));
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
        let back = read_frame(&mut b)
            .await
            .expect("read frame")
            .expect("a frame");
        assert_eq!(frame, back);
    }
}
