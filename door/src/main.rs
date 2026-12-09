//! macksie-door — the door relay.
//!
//! A deliberately dumb pipe. A home Macksie Core opens one persistent
//! outbound tunnel to this service; phones speak ordinary HTTPS to the
//! door's public address (TLS is terminated in front of, or by, the
//! deployment — see the design note in
//! `hidden_files/app-scaffold-2026-11-28.md`); the door forwards each
//! request down the tunnel and pairs the Core's response back to the
//! waiting phone.
//!
//! One person may hold several machines. A person's config entry
//! lists one credential hash per machine they run a Core on; the
//! relay keeps one tunnel per *machine* (keyed by the credential
//! hash that machine presented), never just one per person. A phone
//! request with no machine address goes to the home Core exactly as
//! it always has; a request addressed `/m/<credential-hash>/…` goes
//! to that one machine's tunnel, with the address prefix stripped
//! before the request is forwarded.
//!
//! The door owns no authentication and no data:
//!
//! - Every credential (activation codes, session tokens, device keys)
//!   is verified by the Core. The door cannot mint, read, or forge a
//!   session — it never even sees one in a form it could reuse beyond
//!   passing the request through, and it logs none of it.
//! - It keeps no state on disk and no request history in memory beyond
//!   the in-flight pairings. Restarting it drops nothing but the tunnel
//!   itself, which the Core re-opens on its own.
//! - The one secret it holds is each Core's tunnel credential *hash*
//!   (SHA-256) in its config file, which authenticates the tunnel —
//!   the machine door, not any person's account.
//!
//! Wire protocol (shared contract with `core/src/door.rs`): frames are
//! a 4-byte big-endian length followed by one JSON object, tagged by
//! `t`. See the design note for the full description.
//!
//! Protocol version 2 adds chunked streaming for bodies too big for
//! one frame, in both directions. A body at or under
//! `SMALL_BODY_MAX` rides the original single `req`/`res` frame,
//! byte for byte as it always has. A larger body opens with
//! `reqbegin`/`resbegin`, follows with `chunk` frames of
//! `CHUNK_BYTES` raw bytes each, and closes with `chunkend` (or
//! `chunkabort`). The relay forwards each chunk as it arrives and
//! never holds a whole streamed body: its memory stays bounded by
//! the frame queues, not by the body. Version 2 is negotiated in
//! the handshake — the Core's hello carries its version, the
//! welcome carries the relay's (a version-1 welcome has no such
//! field) — and chunk frames are only ever sent to a Core that
//! declared version 2. A version-1 Core gets exactly the version-1
//! conversation: bodies over the old cap are refused 413, as they
//! always were, and the tunnel is never torn down over a body.

use axum::{
    Router,
    body::Body,
    extract::{Request, State},
    http::{StatusCode, header},
    response::Response,
    routing::get,
};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use futures_util::StreamExt;
use rustls::{
    ServerConfig,
    pki_types::{CertificateDer, PrivateKeyDer},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
#[cfg(test)]
use tokio::net::TcpStream;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::TcpListener,
    sync::mpsc,
};
use tokio_rustls::TlsAcceptor;

/// Largest single frame on the tunnel. A frame carries one request or
/// response with its body base64-encoded, so this sits comfortably
/// above `SMALL_BODY_MAX` plus JSON overhead.
const MAX_FRAME: usize = 8 * 1024 * 1024;
/// The door protocol version this relay speaks. Version 2 is the
/// chunked-streaming protocol described in the module headnote;
/// version 1 (the original) moved every body whole inside one frame.
const PROTOCOL_VERSION: u32 = 2;
/// Bodies at or under this size ride the original single frame,
/// exactly as they always have — this is the relay's original
/// whole-body cap (`MAX_BODY` before version 2), so anything that
/// ever passed the door still passes in the old shape, and a
/// version-1 Core sees nothing new at all.
const SMALL_BODY_MAX: usize = 4 * 1024 * 1024;
/// Raw bytes per `chunk` frame when a body streams. Base64 grows a
/// chunk to ~341 KiB on the wire — far under `MAX_FRAME`, small
/// enough that this relay's memory stays bounded no matter how
/// large the whole body is.
const CHUNK_BYTES: usize = 256 * 1024;
/// The safety bound on one streamed body: 2 GiB, the Core's Library
/// files shelf upload cap. Full phone photos and whole songs pass
/// far under it; it exists so a runaway or hostile stream cannot
/// run forever or fill a Core's spool disk, not to size ordinary
/// traffic. It replaces the old 4 MiB `MAX_BODY` ceiling, which is
/// why photos larger than 4 MiB now pass the door whole.
const MAX_STREAM_BODY: u64 = 2 * 1024 * 1024 * 1024;
/// Depth of the frame queues inside one tunnel. At `CHUNK_BYTES`
/// per queued chunk this bounds in-flight tunnel memory to a few
/// MiB per direction, and a slow reader backs the whole chain up
/// instead of buffering the body.
const FRAME_QUEUE: usize = 16;
/// How long the door waits for the Core to answer one request.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// How long a streamed response may go silent between chunks
/// before the door ends it. The whole transfer may take as long as
/// the bytes keep coming; silence is what times out.
const STREAM_CHUNK_TIMEOUT: Duration = Duration::from_secs(120);
/// The Core's first frame must be its hello, promptly.
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
/// Liveness cadence: the door pings the tunnel this often and drops
/// it when nothing at all has arrived for `STALE_AFTER`.
const PING_EVERY: Duration = Duration::from_secs(20);
const STALE_AFTER: Duration = Duration::from_secs(75);

#[derive(Debug, Deserialize)]
struct DoorConfig {
    /// Tunnel listener address (host:port) Cores connect to.
    tunnel_listen: String,
    /// Public HTTP listener address (host:port) phones connect to.
    http_listen: String,
    /// The one Core this door serves. When set, requests forward only
    /// to that Core's tunnel. When unset, the door forwards to the
    /// single connected tunnel — and refuses to guess if there are two.
    #[serde(default)]
    home_core: Option<String>,
    /// core_id (a person's name) -> the SHA-256 hashes of that
    /// person's Core tunnel credentials, hex — one per machine.
    /// Two shapes load, so configs written before multi-machine
    /// support keep working unchanged: a single hash as a bare
    /// string (one machine), or a list of hashes (several machines,
    /// in order — the first is the person's default machine, the
    /// one unaddressed traffic reaches when this person is the
    /// `home_core`).
    cores: HashMap<String, CredentialSet>,
    /// PEM file paths for wrapping the tunnel listener in TLS. Both
    /// set: the tunnel accepts only TLS connections (the production
    /// posture — the credential hello still runs inside the TLS).
    /// Both unset: plain TCP, acceptable only on a trusted LAN.
    /// Exactly one set is a configuration error; the door refuses
    /// to start rather than guess.
    #[serde(default)]
    tunnel_tls_cert: Option<String>,
    #[serde(default)]
    tunnel_tls_key: Option<String>,
}

/// The credential hashes one person holds — one per machine. The
/// untagged shape is the backward-compatibility contract: a bare
/// string (the original single-machine form) and a list of strings
/// (the multi-machine form) both parse, and mean the same list.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum CredentialSet {
    One(String),
    Many(Vec<String>),
}

impl CredentialSet {
    /// The person's credential hashes, in config order, normalized
    /// to lowercase hex with no stray whitespace.
    fn fingerprints(&self) -> Vec<String> {
        let raw: Vec<&str> = match self {
            CredentialSet::One(hash) => vec![hash.as_str()],
            CredentialSet::Many(hashes) => hashes.iter().map(String::as_str).collect(),
        };
        raw.iter()
            .map(|hash| hash.trim().to_ascii_lowercase())
            .collect()
    }
}

impl DoorConfig {
    /// Every credential hash provisioned for `core_id`, in config
    /// order — the first is the person's default machine.
    fn fingerprints_for(&self, core_id: &str) -> Option<Vec<String>> {
        self.cores.get(core_id).map(|set| set.fingerprints())
    }

    /// The fingerprint of the machine a presented credential belongs
    /// to, when it matches one of the person's provisioned hashes.
    /// The matched hash *is* the machine's identity at the relay:
    /// it keys the tunnel and addresses routed requests.
    fn machine_for_credential(&self, core_id: &str, presented: &str) -> Option<String> {
        self.fingerprints_for(core_id)?
            .into_iter()
            .find(|hash| credential_matches(presented, hash))
    }
}

/// Splits a machine address off the front of a request path.
/// `/m/<credential-hash>/rest…` yields the hash and `/rest…`
/// (a bare `/m/<hash>` yields `/`); any other path yields `None`.
/// Pure string work so the addressing rule is testable without a
/// running door.
fn split_machine_address(path: &str) -> Option<(String, String)> {
    let rest = path.strip_prefix("/m/")?;
    let (machine, remainder) = match rest.find('/') {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, "/"),
    };
    if machine.is_empty() {
        return None;
    }
    Some((machine.to_ascii_lowercase(), remainder.to_string()))
}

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
        /// The relay's protocol version. A version-1 Core reads
        /// this variant as a bare welcome and ignores the field
        /// entirely (pinned by a test below with a version-1-shaped
        /// enum), so sending it is always safe.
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
    /// Opens a streamed request body: sent instead of `Req` when
    /// the phone's body exceeds `SMALL_BODY_MAX`, followed by
    /// `Chunk` frames and one `ChunkEnd`. Version-2 Cores only.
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

/// The request a frame belongs to, when it belongs to one.
fn frame_request_id(frame: &Frame) -> Option<u64> {
    match frame {
        Frame::Req { id, .. }
        | Frame::Res { id, .. }
        | Frame::ReqBegin { id, .. }
        | Frame::ResBegin { id, .. }
        | Frame::Chunk { id, .. }
        | Frame::ChunkEnd { id }
        | Frame::ChunkAbort { id } => Some(*id),
        _ => None,
    }
}

/// Whether a frame ends its request's conversation: after one of
/// these, no more frames for that id will come.
fn frame_is_terminal(frame: &Frame) -> bool {
    matches!(
        frame,
        Frame::Res { .. } | Frame::ChunkEnd { .. } | Frame::ChunkAbort { .. }
    )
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

/// Headers that describe the hop, not the message. Never forwarded in
/// either direction; each side sets its own.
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

struct Tunnel {
    core_id: String,
    /// The credential hash this machine presented — its identity at
    /// the relay. One person may hold several tunnels at once, one
    /// per machine, told apart by this hash alone.
    machine: String,
    /// The protocol version this Core declared in its hello.
    /// Chunk frames are sent only when this is 2 or more; a
    /// version-1 Core gets exactly the version-1 conversation.
    version: u32,
    outbound: mpsc::Sender<Frame>,
    pending: Mutex<HashMap<u64, mpsc::Sender<Frame>>>,
}

impl Tunnel {
    /// The registry key for this tunnel: person + machine, so two
    /// machines of one person never collide.
    fn key(&self) -> String {
        format!("{}\n{}", self.core_id, self.machine)
    }
}

struct DoorState {
    config: DoorConfig,
    tunnels: Mutex<HashMap<String, Arc<Tunnel>>>,
    next_id: AtomicU64,
}

impl DoorState {
    /// The tunnel unaddressed requests should flow down right now,
    /// if any: the home Core person's *default* machine — the first
    /// credential hash in their config entry. When no home is
    /// named, the door forwards to the single connected tunnel and
    /// refuses to guess if there are several.
    fn target_tunnel(&self) -> Option<Arc<Tunnel>> {
        let tunnels = self.tunnels.lock().expect("tunnel registry poisoned");
        if let Some(home) = &self.config.home_core {
            let default_machine = self.config.fingerprints_for(home)?.into_iter().next()?;
            return tunnels
                .values()
                .find(|tunnel| tunnel.core_id == *home && tunnel.machine == default_machine)
                .cloned();
        }
        if tunnels.len() == 1 {
            return tunnels.values().next().cloned();
        }
        None
    }

    /// The tunnel of the one machine a request is addressed to, by
    /// its credential hash, whichever person it belongs to.
    fn tunnel_for_machine(&self, machine: &str) -> Option<Arc<Tunnel>> {
        let tunnels = self.tunnels.lock().expect("tunnel registry poisoned");
        tunnels
            .values()
            .find(|tunnel| tunnel.machine == machine)
            .cloned()
    }
}

/// Extracts the DER bodies of every `-----BEGIN <label>-----` block
/// in a PEM text. Deliberately tiny: certificate and key files for
/// the tunnel are ordinary PEM, and this keeps the door free of a
/// PEM-parsing dependency. A block whose body does not decode voids
/// the whole extraction — a half-read key is worse than none.
fn pem_blocks(text: &str, label: &str) -> Vec<Vec<u8>> {
    let mut blocks = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("-----BEGIN ") {
        let after_header = &rest[start + "-----BEGIN ".len()..];
        let Some(header_end) = after_header.find("-----") else {
            break;
        };
        if &after_header[..header_end] != label {
            rest = &after_header[header_end + 5..];
            continue;
        }
        let body_start = &after_header[header_end + 5..];
        let Some(body_end) = body_start.find("-----END ") else {
            break;
        };
        let encoded: String = body_start[..body_end]
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        match B64.decode(encoded.as_bytes()) {
            Ok(der) => blocks.push(der),
            Err(_) => return Vec::new(),
        }
        rest = &body_start[body_end..];
    }
    blocks
}

/// Builds the tunnel's TLS server configuration from PEM bytes.
fn server_config_from_pem(cert_pem: &[u8], key_pem: &[u8]) -> Result<ServerConfig, String> {
    let cert_text = std::str::from_utf8(cert_pem)
        .map_err(|_| "tunnel TLS certificate is not valid PEM text".to_string())?;
    let certs: Vec<CertificateDer<'static>> = pem_blocks(cert_text, "CERTIFICATE")
        .into_iter()
        .map(CertificateDer::from)
        .collect();
    if certs.is_empty() {
        return Err("tunnel TLS certificate holds no CERTIFICATE block".to_string());
    }
    let key_text = std::str::from_utf8(key_pem)
        .map_err(|_| "tunnel TLS key is not valid PEM text".to_string())?;
    let key_der = ["PRIVATE KEY", "EC PRIVATE KEY", "RSA PRIVATE KEY"]
        .iter()
        .find_map(|label| pem_blocks(key_text, label).into_iter().next())
        .ok_or_else(|| "tunnel TLS key holds no PRIVATE KEY block".to_string())?;
    let key = PrivateKeyDer::try_from(key_der)
        .map_err(|_| "tunnel TLS key is not a recognizable private key".to_string())?;
    // The workspace lock carries two crypto providers (aws-lc-rs and
    // ring, pulled in by other crates); pin this process to one
    // explicitly so the config builder never faces an ambiguous
    // default. If another part of the process already installed one,
    // that one stands — both are sound.
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map_err(|error| format!("tunnel TLS configuration is unusable: {error}"))
}

/// The tunnel's TLS acceptor when the config names cert + key PEM
/// paths; `None` for the plain-TCP posture. A half-configured pair
/// is an error, never a silent fallback to plaintext.
fn tunnel_acceptor(config: &DoorConfig) -> Result<Option<TlsAcceptor>, String> {
    match (&config.tunnel_tls_cert, &config.tunnel_tls_key) {
        (None, None) => Ok(None),
        (Some(cert_path), Some(key_path)) => {
            let cert_pem = std::fs::read(cert_path).map_err(|error| {
                format!("cannot read tunnel TLS certificate {cert_path}: {error}")
            })?;
            let key_pem = std::fs::read(key_path)
                .map_err(|error| format!("cannot read tunnel TLS key {key_path}: {error}"))?;
            let server_config = server_config_from_pem(&cert_pem, &key_pem)?;
            Ok(Some(TlsAcceptor::from(Arc::new(server_config))))
        }
        _ => Err(
            "tunnel_tls_cert and tunnel_tls_key must be set together (or both omitted)".to_string(),
        ),
    }
}

fn credential_matches(presented: &str, expected_hex: &str) -> bool {
    let digest = Sha256::digest(presented.as_bytes());
    let Some(expected) = hex_decode(expected_hex) else {
        return false;
    };
    if expected.len() != digest.len() {
        return false;
    }
    let mut difference = 0u8;
    for (a, b) in digest.iter().zip(expected.iter()) {
        difference |= a ^ b;
    }
    difference == 0
}

fn hex_decode(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        out.push((hi * 16 + lo) as u8);
    }
    Some(out)
}

fn plain(status: StatusCode, body: &'static str) -> Response {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain")
        .body(Body::from(body))
        .expect("static response builds")
}

/// The door is away from the phone's point of view when the home is:
/// no tunnel, a tunnel that just died, or a Core that never answered.
fn away() -> Response {
    plain(StatusCode::BAD_GATEWAY, "away")
}

async fn health(State(state): State<Arc<DoorState>>) -> Response {
    let tunnel = state.target_tunnel().is_some();
    let body = serde_json::json!({ "ok": true, "tunnel": tunnel });
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .expect("health response builds")
}

async fn forward(State(state): State<Arc<DoorState>>, request: Request) -> Response {
    let started = Instant::now();
    let method = request.method().clone();
    let response = forward_inner(&state, request).await;
    // Counts and status only — never paths, headers, or bodies. The
    // door must not become a log of its people's traffic.
    eprintln!(
        "door: {} -> {} ({} ms)",
        method,
        response.status().as_u16(),
        started.elapsed().as_millis()
    );
    response
}

async fn forward_inner(state: &Arc<DoorState>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let raw_path = parts
        .uri
        .path_and_query()
        .map(|value| value.as_str().to_string())
        .unwrap_or_else(|| parts.uri.path().to_string());
    // A request may address one machine: /m/<credential-hash>/…
    // The prefix is the relay's alone — it is stripped here and the
    // Core sees the plain path, exactly as an unaddressed request.
    // An addressed request whose machine has no tunnel is away,
    // never silently delivered to a different machine.
    let (path_only, query) = match raw_path.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (raw_path.as_str(), None),
    };
    let (tunnel, path) = match split_machine_address(path_only) {
        Some((machine, remainder)) => {
            let Some(tunnel) = state.tunnel_for_machine(&machine) else {
                return away();
            };
            let path = match query {
                Some(query) => format!("{remainder}?{query}"),
                None => remainder,
            };
            (tunnel, path)
        }
        None => {
            let Some(tunnel) = state.target_tunnel() else {
                return away();
            };
            (tunnel, raw_path)
        }
    };
    let headers: Vec<(String, String)> = parts
        .headers
        .iter()
        .filter(|(name, _)| !is_hop_by_hop(name.as_str()))
        .filter_map(|(name, value)| {
            value
                .to_str()
                .ok()
                .map(|value| (name.as_str().to_string(), value.to_string()))
        })
        .collect();

    let id = state.next_id.fetch_add(1, Ordering::Relaxed);
    let (sender, mut receiver) = mpsc::channel::<Frame>(FRAME_QUEUE);
    tunnel
        .pending
        .lock()
        .expect("pending map poisoned")
        .insert(id, sender);

    // Carry the request down the tunnel. A version-1 Core gets the
    // original conversation exactly: the whole body, capped as it
    // always was. A version-2 Core may be streamed to, chunk by
    // chunk as the phone's bytes arrive.
    let carried = if tunnel.version >= PROTOCOL_VERSION {
        stream_request_body(&tunnel, id, parts.method.as_str(), &path, &headers, body).await
    } else {
        match axum::body::to_bytes(body, SMALL_BODY_MAX).await {
            Ok(body_bytes) => {
                let frame = Frame::Req {
                    id,
                    method: parts.method.as_str().to_string(),
                    path,
                    headers,
                    body_b64: B64.encode(&body_bytes),
                };
                tunnel.outbound.send(frame).await.map_err(|_| away())
            }
            Err(_) => Err(plain(StatusCode::PAYLOAD_TOO_LARGE, "large")),
        }
    };
    if let Err(response) = carried {
        tunnel
            .pending
            .lock()
            .expect("pending map poisoned")
            .remove(&id);
        return response;
    }

    match tokio::time::timeout(REQUEST_TIMEOUT, receiver.recv()).await {
        Ok(Some(Frame::Res {
            status,
            headers,
            body_b64,
            ..
        })) => {
            let body = B64.decode(body_b64.as_bytes()).unwrap_or_default();
            let mut builder = Response::builder()
                .status(StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_GATEWAY));
            for (name, value) in &headers {
                if !is_hop_by_hop(name) {
                    builder = builder.header(name.as_str(), value.as_str());
                }
            }
            builder.body(Body::from(body)).unwrap_or_else(|_| away())
        }
        Ok(Some(Frame::ResBegin {
            status, headers, ..
        })) => {
            // A streamed response: each chunk frame becomes a piece
            // of the phone's response body as it arrives. This task
            // holds no whole body — only the chunk in hand — and the
            // pending entry is retired by the tunnel supervisor when
            // it forwards the closing frame.
            let mut builder = Response::builder()
                .status(StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_GATEWAY));
            for (name, value) in &headers {
                if !is_hop_by_hop(name) {
                    builder = builder.header(name.as_str(), value.as_str());
                }
            }
            let stream = futures_util::stream::unfold(
                (receiver, 0u64),
                |(mut receiver, mut total)| async move {
                    loop {
                        match tokio::time::timeout(STREAM_CHUNK_TIMEOUT, receiver.recv()).await {
                            Ok(Some(Frame::Chunk { data_b64, .. })) => {
                                let bytes = B64.decode(data_b64.as_bytes()).unwrap_or_default();
                                total += bytes.len() as u64;
                                if total > MAX_STREAM_BODY {
                                    return Some((
                                        Err(io::Error::new(
                                            io::ErrorKind::InvalidData,
                                            "streamed response passed the door's bound",
                                        )),
                                        (receiver, total),
                                    ));
                                }
                                return Some((
                                    Ok(axum::body::Bytes::from(bytes)),
                                    (receiver, total),
                                ));
                            }
                            Ok(Some(Frame::ChunkEnd { .. })) => return None,
                            Ok(Some(Frame::ChunkAbort { .. })) => {
                                return Some((
                                    Err(io::Error::new(
                                        io::ErrorKind::BrokenPipe,
                                        "the Core abandoned this response",
                                    )),
                                    (receiver, total),
                                ));
                            }
                            Ok(Some(_)) => continue,
                            Ok(None) => {
                                return Some((
                                    Err(io::Error::new(
                                        io::ErrorKind::BrokenPipe,
                                        "the tunnel closed mid-response",
                                    )),
                                    (receiver, total),
                                ));
                            }
                            Err(_) => {
                                return Some((
                                    Err(io::Error::new(
                                        io::ErrorKind::TimedOut,
                                        "the streamed response went silent",
                                    )),
                                    (receiver, total),
                                ));
                            }
                        }
                    }
                },
            );
            builder
                .body(Body::from_stream(stream))
                .unwrap_or_else(|_| away())
        }
        Ok(Some(_)) => away(),
        Ok(None) => away(),
        Err(_) => {
            tunnel
                .pending
                .lock()
                .expect("pending map poisoned")
                .remove(&id);
            plain(StatusCode::GATEWAY_TIMEOUT, "timeout")
        }
    }
}

/// Carries one phone request body down a version-2 tunnel. The
/// body is held only until it proves small — at or under
/// `SMALL_BODY_MAX` it rides the original single `Req` frame,
/// unchanged — or large, whereupon it streams: `ReqBegin`, then
/// `Chunk` frames cut to `CHUNK_BYTES` as the phone's bytes arrive,
/// then `ChunkEnd`. At no point does this relay hold a whole large
/// body. Past `MAX_STREAM_BODY` the stream is aborted and the phone
/// is refused 413, the door's standing word for too large.
// The Err is a ready-made refusal response on a cold path; boxing it
// would ripple through every caller for no runtime gain.
#[allow(clippy::result_large_err)]
async fn stream_request_body(
    tunnel: &Arc<Tunnel>,
    id: u64,
    method: &str,
    path: &str,
    headers: &[(String, String)],
    body: Body,
) -> Result<(), Response> {
    let mut stream = body.into_data_stream();
    let mut held: Vec<u8> = Vec::new();
    let mut began = false;
    let mut carry: Vec<u8> = Vec::new();
    let mut total: u64 = 0;
    while let Some(next) = stream.next().await {
        let bytes = match next {
            Ok(bytes) => bytes,
            Err(_) => {
                if began {
                    let _ = tunnel.outbound.send(Frame::ChunkAbort { id }).await;
                }
                return Err(plain(StatusCode::BAD_REQUEST, "body"));
            }
        };
        total += bytes.len() as u64;
        if total > MAX_STREAM_BODY {
            if began {
                let _ = tunnel.outbound.send(Frame::ChunkAbort { id }).await;
            }
            return Err(plain(StatusCode::PAYLOAD_TOO_LARGE, "large"));
        }
        if !began {
            held.extend_from_slice(&bytes);
            if held.len() <= SMALL_BODY_MAX {
                continue;
            }
            tunnel
                .outbound
                .send(Frame::ReqBegin {
                    id,
                    method: method.to_string(),
                    path: path.to_string(),
                    headers: headers.to_vec(),
                })
                .await
                .map_err(|_| away())?;
            began = true;
            carry = std::mem::take(&mut held);
        } else {
            carry.extend_from_slice(&bytes);
        }
        while carry.len() >= CHUNK_BYTES {
            let piece: Vec<u8> = carry.drain(..CHUNK_BYTES).collect();
            tunnel
                .outbound
                .send(Frame::Chunk {
                    id,
                    data_b64: B64.encode(&piece),
                })
                .await
                .map_err(|_| away())?;
        }
    }
    if !began {
        return tunnel
            .outbound
            .send(Frame::Req {
                id,
                method: method.to_string(),
                path: path.to_string(),
                headers: headers.to_vec(),
                body_b64: B64.encode(&held),
            })
            .await
            .map_err(|_| away());
    }
    if !carry.is_empty() {
        tunnel
            .outbound
            .send(Frame::Chunk {
                id,
                data_b64: B64.encode(&carry),
            })
            .await
            .map_err(|_| away())?;
    }
    tunnel
        .outbound
        .send(Frame::ChunkEnd { id })
        .await
        .map_err(|_| away())
}

async fn handle_tunnel<S>(state: Arc<DoorState>, stream: S)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (mut reader, mut writer) = tokio::io::split(stream);

    // The first frame must be the hello, and it must arrive promptly.
    let hello = match tokio::time::timeout(HELLO_TIMEOUT, read_frame(&mut reader)).await {
        Ok(Ok(Some(frame))) => frame,
        _ => return,
    };
    let Frame::Hello {
        core_id,
        credential,
        version: core_version,
    } = hello
    else {
        let _ = write_frame(
            &mut writer,
            &Frame::Error {
                error: "expected-hello".to_string(),
            },
        )
        .await;
        return;
    };
    if !state.config.cores.contains_key(&core_id) {
        let _ = write_frame(
            &mut writer,
            &Frame::Error {
                error: "unknown-core".to_string(),
            },
        )
        .await;
        eprintln!("door: tunnel refused for unknown core {core_id}");
        return;
    };
    // The presented credential names the machine: whichever of the
    // person's provisioned hashes it matches is this tunnel's
    // machine identity. Another machine of the same person, holding
    // a different credential, is a different tunnel — not a rival.
    let Some(machine) = state.config.machine_for_credential(&core_id, &credential) else {
        let _ = write_frame(
            &mut writer,
            &Frame::Error {
                error: "bad-credential".to_string(),
            },
        )
        .await;
        eprintln!("door: tunnel refused for core {core_id}: bad credential");
        return;
    };

    let (outbound_tx, mut outbound_rx) = mpsc::channel::<Frame>(FRAME_QUEUE);
    let tunnel = Arc::new(Tunnel {
        core_id: core_id.clone(),
        machine: machine.clone(),
        version: core_version,
        outbound: outbound_tx,
        pending: Mutex::new(HashMap::new()),
    });
    let duplicate = {
        let mut tunnels = state.tunnels.lock().expect("tunnel registry poisoned");
        if let std::collections::hash_map::Entry::Vacant(e) = tunnels.entry(tunnel.key()) {
            e.insert(tunnel.clone());
            false
        } else {
            true
        }
    };
    if duplicate {
        // One live tunnel per machine: a second connection from the
        // same machine is refused, never allowed to displace the
        // first. (A *different* machine of the same person is fine
        // and lands above, under its own key.)
        let _ = write_frame(
            &mut writer,
            &Frame::Error {
                error: "already-connected".to_string(),
            },
        )
        .await;
        eprintln!("door: second tunnel refused for core {core_id} machine {machine:.8}");
        return;
    }
    if write_frame(
        &mut writer,
        &Frame::Welcome {
            version: PROTOCOL_VERSION,
        },
    )
    .await
    .is_err()
    {
        unregister(&state, &tunnel);
        return;
    }
    eprintln!("door: tunnel up for core {core_id} machine {machine:.8}");

    // The writer task owns the write half from here.
    let writer_task = tokio::spawn(async move {
        while let Some(frame) = outbound_rx.recv().await {
            if write_frame(&mut writer, &frame).await.is_err() {
                break;
            }
        }
    });
    // The reader task owns the read half and forwards frames into a
    // channel, so the supervisor below can select on them — a bare
    // socket read is not cancel-safe and must never sit in a select!.
    let (events_tx, mut events_rx) = mpsc::channel::<Frame>(FRAME_QUEUE);
    let reader_task = tokio::spawn(async move {
        while let Ok(Some(frame)) = read_frame(&mut reader).await {
            if events_tx.send(frame).await.is_err() {
                break;
            }
        }
    });

    let mut last_seen = Instant::now();
    let mut pings = tokio::time::interval(PING_EVERY);
    pings.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            event = events_rx.recv() => {
                let Some(frame) = event else { break };
                last_seen = Instant::now();
                match frame {
                    Frame::Res { .. }
                    | Frame::ResBegin { .. }
                    | Frame::Chunk { .. }
                    | Frame::ChunkEnd { .. }
                    | Frame::ChunkAbort { .. } => {
                        // Response frames ride to the waiting phone
                        // task, which pairs or streams them. The
                        // entry is retired when its closing frame
                        // passes through here.
                        let id = frame_request_id(&frame).expect("response frames carry an id");
                        let terminal = frame_is_terminal(&frame);
                        let sender = {
                            let mut pending =
                                tunnel.pending.lock().expect("pending map poisoned");
                            if terminal {
                                pending.remove(&id)
                            } else {
                                pending.get(&id).cloned()
                            }
                        };
                        if let Some(sender) = sender {
                            let _ = sender.send(frame).await;
                        }
                    }
                    Frame::Ping => {
                        let _ = tunnel.outbound.send(Frame::Pong).await;
                    }
                    Frame::Pong => {}
                    _ => {}
                }
            }
            _ = pings.tick() => {
                if last_seen.elapsed() > STALE_AFTER {
                    break;
                }
                let _ = tunnel.outbound.send(Frame::Ping).await;
            }
        }
    }

    unregister(&state, &tunnel);
    writer_task.abort();
    reader_task.abort();
    eprintln!(
        "door: tunnel down for core {core_id} machine {:.8}",
        tunnel.machine
    );
}

fn unregister(state: &DoorState, tunnel: &Arc<Tunnel>) {
    {
        let mut tunnels = state.tunnels.lock().expect("tunnel registry poisoned");
        if tunnels
            .get(&tunnel.key())
            .is_some_and(|current| Arc::ptr_eq(current, tunnel))
        {
            tunnels.remove(&tunnel.key());
        }
    }
    // Fail every in-flight request: dropping the senders is what a
    // waiting phone sees as the home being away.
    tunnel.pending.lock().expect("pending map poisoned").clear();
}

#[tokio::main]
async fn main() {
    let config_path = std::env::args()
        .nth(1)
        .or_else(|| std::env::var("MACKSIE_DOOR_CONFIG").ok())
        .unwrap_or_else(|| "door.json".to_string());
    let config_text = std::fs::read_to_string(&config_path).unwrap_or_else(|error| {
        eprintln!("door: cannot read config {config_path}: {error}");
        std::process::exit(1);
    });
    let config: DoorConfig = serde_json::from_str(&config_text).unwrap_or_else(|error| {
        eprintln!("door: config {config_path} is not valid: {error}");
        std::process::exit(1);
    });
    let acceptor = match tunnel_acceptor(&config) {
        Ok(acceptor) => acceptor,
        Err(error) => {
            eprintln!("door: {error}");
            std::process::exit(1);
        }
    };
    let tunnel_listen = config.tunnel_listen.clone();
    let http_listen = config.http_listen.clone();
    let state = Arc::new(DoorState {
        config,
        tunnels: Mutex::new(HashMap::new()),
        next_id: AtomicU64::new(1),
    });

    let tunnel_listener = TcpListener::bind(&tunnel_listen)
        .await
        .unwrap_or_else(|error| {
            eprintln!("door: cannot listen for tunnels on {tunnel_listen}: {error}");
            std::process::exit(1);
        });
    let http_listener = TcpListener::bind(&http_listen)
        .await
        .unwrap_or_else(|error| {
            eprintln!("door: cannot listen for phones on {http_listen}: {error}");
            std::process::exit(1);
        });
    eprintln!("door: tunnel listening on {tunnel_listen}");
    if acceptor.is_some() {
        eprintln!("door: tunnel listener is TLS-wrapped");
    }
    eprintln!("door: phones listening on {http_listen}");

    let app = Router::new()
        .route("/health", get(health))
        .route("/", get(|| async { "door" }))
        .fallback(forward)
        .with_state(state.clone());

    let tunnel_state = state.clone();
    let tunnel_task = tokio::spawn(async move {
        loop {
            match tunnel_listener.accept().await {
                Ok((stream, _)) => {
                    let state = tunnel_state.clone();
                    match &acceptor {
                        Some(acceptor) => {
                            let acceptor = acceptor.clone();
                            tokio::spawn(async move {
                                match acceptor.accept(stream).await {
                                    Ok(tls_stream) => handle_tunnel(state, tls_stream).await,
                                    Err(_) => {
                                        eprintln!("door: tunnel TLS handshake failed")
                                    }
                                }
                            });
                        }
                        None => {
                            tokio::spawn(handle_tunnel(state, stream));
                        }
                    }
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
            }
        }
    });
    let http_task = tokio::spawn(async move {
        if let Err(error) = axum::serve(http_listener, app).await {
            eprintln!("door: phone listener failed: {error}");
        }
    });

    let _ = tokio::signal::ctrl_c().await;
    tunnel_task.abort();
    http_task.abort();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credential_matches_only_the_configured_hash() {
        // SHA-256 of "correct horse", a fixed public test vector shape:
        // computed once here from the same digest the relay checks.
        let presented = "correct horse";
        let digest = Sha256::digest(presented.as_bytes());
        let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        assert!(credential_matches(presented, &hex));
        assert!(!credential_matches("wrong horse", &hex));
        assert!(!credential_matches(presented, "not-hex"));
        assert!(!credential_matches(presented, "abcd"));
    }

    #[test]
    fn frames_round_trip_through_json() {
        let frames = [
            Frame::Hello {
                core_id: "core.example".to_string(),
                credential: "secret".to_string(),
                version: 1,
            },
            Frame::Welcome { version: 1 },
            Frame::Req {
                id: 7,
                method: "POST".to_string(),
                path: "/api/v1/seeds/plant".to_string(),
                headers: vec![("content-type".to_string(), "application/json".to_string())],
                body_b64: "e30=".to_string(),
            },
            Frame::Res {
                id: 7,
                status: 200,
                headers: vec![],
                body_b64: String::new(),
            },
            Frame::Ping,
            Frame::Pong,
        ];
        for frame in frames {
            let text = serde_json::to_string(&frame).expect("serialize");
            let back: Frame = serde_json::from_str(&text).expect("deserialize");
            assert_eq!(frame, back);
        }
    }

    // Throwaway self-signed fixture (CN=localhost, SAN localhost +
    // door.macksie.com), generated for these tests only. It is not a
    // real key and protects nothing.
    const TEST_CERT_PEM: &str = "-----BEGIN CERTIFICATE-----
MIIDVTCCAj2gAwIBAgIUOyJmh4vz1h3HzJ+bOxIr9CGDcSYwDQYJKoZIhvcNAQEL
BQAwFDESMBAGA1UEAwwJbG9jYWxob3N0MB4XDTI2MTEyODE5MTU0NVoXDTM2MTEy
NTE5MTU0NVowFDESMBAGA1UEAwwJbG9jYWxob3N0MIIBIjANBgkqhkiG9w0BAQEF
AAOCAQ8AMIIBCgKCAQEAoixm8EQM180WpvYLKdlr8bjeJ1IDHfwPAhoAoTMkdfmy
/7IdtvGKvqusQe7iY+imvC9PSCXX4NeXbFNieaMA1tNPeuhb+RQyaeARYJgohHmT
3uVw/XnM4ecDjdNKXmQcft0FyE7gkIh/NFcle7ONOPhXY09MlzNQ5PH05qVhRIji
uWLBQZolD0yXzP6UrrvqBcnR6g/GneZyaSFbUH8wVHhTPuFJVfeKmjw7pPUJWXgN
JSGFDZ/fuzk89gd4pFiaRk/dZ//hUi/2qTZJktYxNLgAKE8eNgngVNlMgLpoW366
hZM1nZZe4VgASAzLyDq2Rbu99c3xMS4zc8cQCEoKywIDAQABo4GeMIGbMB0GA1Ud
DgQWBBQmyP9KGO/EiRCLepASEZg9uL71/DAfBgNVHSMEGDAWgBQmyP9KGO/EiRCL
epASEZg9uL71/DAmBgNVHREEHzAdgglsb2NhbGhvc3SCEGRvb3IubWFja3NpZS5j
b20wDAYDVR0TAQH/BAIwADAOBgNVHQ8BAf8EBAMCBaAwEwYDVR0lBAwwCgYIKwYB
BQUHAwEwDQYJKoZIhvcNAQELBQADggEBAJ6zD0sIp7tG6q392icpEm9+ljywsWYk
dlDB2QOVMoIhohaTWn+Ys3MA+IF7yfLGlU6VKP+31Q0s+2LQJSGnJN06Bn1BwGfj
CBRMnCLVlSA2yIwfbE1bMKQRAiQ5hMTUuaB2hlFJo6MEF15B+Rt9GhqsbcwYxukZ
UFYeDwbilXEXsV+U49ykpo54cu8hsUBt8af+dCkjV9O3bC+KhcK7CgD01RQmlAik
RU9kUDd0mfdSdTXcFGPzOurTY6M4R1OIDLhdlSbuzL/aCbDi/7DVCUhLXV4g+KKX
/OvVteA6W43PFu8XYHwED9tTAVbxCUk0SplTB+U6HBx4Tb7J2rfeEgM=
-----END CERTIFICATE-----
";
    const TEST_KEY_PEM: &str = "-----BEGIN PRIVATE KEY-----
MIIEvgIBADANBgkqhkiG9w0BAQEFAASCBKgwggSkAgEAAoIBAQCiLGbwRAzXzRam
9gsp2WvxuN4nUgMd/A8CGgChMyR1+bL/sh228Yq+q6xB7uJj6Ka8L09IJdfg15ds
U2J5owDW00966Fv5FDJp4BFgmCiEeZPe5XD9eczh5wON00peZBx+3QXITuCQiH80
VyV7s404+FdjT0yXM1Dk8fTmpWFEiOK5YsFBmiUPTJfM/pSuu+oFydHqD8ad5nJp
IVtQfzBUeFM+4UlV94qaPDuk9QlZeA0lIYUNn9+7OTz2B3ikWJpGT91n/+FSL/ap
NkmS1jE0uAAoTx42CeBU2UyAumhbfrqFkzWdll7hWABIDMvIOrZFu731zfExLjNz
xxAISgrLAgMBAAECggEAQzsHHboIXPpf1q2PqTTChD4wkrp0Il0ZV7Sx6CIMjoAK
zefoW6w86Zi/28GNxv9vB/rQ8kcF/OdDlhvnaifCNEz72Sc04ciWsb+7VIEf4vOH
8tLJibuRzWD43zXl0cXM7mbwe77/Z8u+eFNcbbDc7e4+RCReyxvyAEeyUF/lOASi
fCLMuXdbZipo398nzfcFeqkrtvSjpSVb1VUL6Ld99iYIePr4EA+J6HwIi8Tbq0uc
1LBBCQF9qQo1vz+N0EzDK21KXxWNzV5hqKxJXDzs8KPpQf4PjCH1SQBcCHyPtSeu
enYbhhOB6sOZKjcVBl60NJfhK/DSY7xx/KuuvlsakQKBgQDSHymK5c2qmk8mSLOr
TGhKU7S0f/t28/xOcvsm274soCD6tTz/kJI/mjS5DpOCoJHTO3FPfvcmZvLHppAk
WWeMuWnRAfkV83E155hrxXnmL/+Wg2ydLJigxozr/wEFDmi8sbQ13Va/ddHpm/Rd
MF7VxGZ8o+0LBn7Fz4ND/xj9iQKBgQDFlSbIgi9s4jeskwnfBKjAf5TG4H0VcbDE
XRwtVbs2luCIGjKYiJPBcNYKq0ki/jfQgoeqsgRLg6vwzCRRAXM4a8YxXnEvWl8R
MhpgBCi7PpqtHDCEbVqVTQ9ukQogo7tI1r1LfME9HzTBEhA92Kj2Njwgp1mgY0mt
YkD+n/2kswKBgH8ts2RJsZEoMu32JSFybtFGFuMFb7vQ8468E32ylUnHZg648gGx
jIOIn46+3tO6wmi62tuF+qu4tgvXqfkGUCGh/AUwj4YUwhohYmUgsqZ7uNRuGaiM
XJk7dAJHZ2ObFBPZ7zyHCsF526Ls7RwWceArLukUAx6gQM0Ty9y1I3gZAoGBALvV
KlSNpsZNXH4cHtM8W6z83JQgT+l19oUGu0XB7cNctcHNnfHyTP0l5uWnplS09pyr
qou0xm5/k5LMj23PAhlOI9FFJjbNI/l19yr2aT5wqp0NYnZSez3aT2ReUBFtdhst
wjEkPZR8uSseoAAbm6zNLGYikgruuNkywfUOZhQPAoGBAJ5kHfvJmktpHWTxD8dt
nOpt8sMSPuMa2fowFTspGZiGKriG5gldxG7kzgbdZp29TXRK/7BR9+1DwOzJzTL4
I3RL8zWOIYjqUccyqqdNtr/IP1eXEbDIu+B3Chz1yF42SbRCVyuvCGP/qPD1DNbk
pvhEAhgbHmlf992qxeBrNmc7
-----END PRIVATE KEY-----
";

    #[test]
    fn pem_blocks_extract_only_the_named_label() {
        let certs = pem_blocks(TEST_CERT_PEM, "CERTIFICATE");
        assert_eq!(certs.len(), 1);
        assert!(pem_blocks(TEST_CERT_PEM, "PRIVATE KEY").is_empty());
        assert_eq!(pem_blocks(TEST_KEY_PEM, "PRIVATE KEY").len(), 1);
        assert!(pem_blocks("not pem at all", "CERTIFICATE").is_empty());
    }

    #[test]
    fn server_config_builds_from_the_fixture_pems() {
        assert!(server_config_from_pem(TEST_CERT_PEM.as_bytes(), TEST_KEY_PEM.as_bytes()).is_ok());
        assert!(server_config_from_pem(b"junk", TEST_KEY_PEM.as_bytes()).is_err());
        assert!(server_config_from_pem(TEST_CERT_PEM.as_bytes(), b"junk").is_err());
    }

    #[test]
    fn tls_pair_must_be_complete() {
        let base = DoorConfig {
            tunnel_listen: "127.0.0.1:0".to_string(),
            http_listen: "127.0.0.1:0".to_string(),
            home_core: None,
            cores: HashMap::new(),
            tunnel_tls_cert: None,
            tunnel_tls_key: None,
        };
        assert!(matches!(tunnel_acceptor(&base), Ok(None)));
        let half = DoorConfig {
            tunnel_tls_cert: Some("/nonexistent/cert.pem".to_string()),
            ..base
        };
        assert!(tunnel_acceptor(&half).is_err());
    }

    #[tokio::test]
    async fn tls_tunnel_carries_a_hello_frame() {
        use rustls::{ClientConfig, RootCertStore};
        use tokio_rustls::TlsConnector;

        let server_config =
            server_config_from_pem(TEST_CERT_PEM.as_bytes(), TEST_KEY_PEM.as_bytes())
                .expect("fixture server config");
        let acceptor = TlsAcceptor::from(Arc::new(server_config));
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind listener");
        let address = listener.local_addr().expect("listener address");
        let server = tokio::spawn(async move {
            let (socket, _) = listener.accept().await.expect("accept");
            let mut tls = acceptor.accept(socket).await.expect("server handshake");
            let frame = read_frame(&mut tls).await.expect("read hello");
            write_frame(&mut tls, &Frame::Welcome { version: 1 })
                .await
                .expect("write welcome");
            frame
        });

        let mut roots = RootCertStore::empty();
        let fixture = pem_blocks(TEST_CERT_PEM, "CERTIFICATE")
            .into_iter()
            .next()
            .expect("fixture cert der");
        roots
            .add(CertificateDer::from(fixture))
            .expect("fixture cert is a valid root");
        let client_config = ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let connector = TlsConnector::from(Arc::new(client_config));
        let tcp = TcpStream::connect(address).await.expect("tcp connect");
        let name = rustls::pki_types::ServerName::try_from("localhost")
            .expect("server name")
            .to_owned();
        let mut tls = connector
            .connect(name, tcp)
            .await
            .expect("client handshake");
        write_frame(
            &mut tls,
            &Frame::Hello {
                core_id: "test-core".to_string(),
                credential: "test-credential".to_string(),
                version: 1,
            },
        )
        .await
        .expect("write hello");
        let reply = read_frame(&mut tls).await.expect("read welcome");
        assert_eq!(reply, Some(Frame::Welcome { version: 1 }));
        let seen = server.await.expect("server task");
        assert_eq!(
            seen,
            Some(Frame::Hello {
                core_id: "test-core".to_string(),
                credential: "test-credential".to_string(),
                version: 1,
            })
        );
    }

    fn hash_of(presented: &str) -> String {
        Sha256::digest(presented.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    #[test]
    fn config_loads_the_single_and_list_shapes_alike() {
        // The pre-multi-machine shape: one bare hash per person.
        let legacy: DoorConfig = serde_json::from_str(
            r#"{"tunnel_listen":"127.0.0.1:0","http_listen":"127.0.0.1:0",
                "cores":{"person.example":"abcd"}}"#,
        )
        .expect("legacy config parses");
        assert_eq!(
            legacy.fingerprints_for("person.example"),
            Some(vec!["abcd".to_string()])
        );
        // The multi-machine shape: a list, order preserved — the
        // first entry is the person's default machine.
        let multi: DoorConfig = serde_json::from_str(
            r#"{"tunnel_listen":"127.0.0.1:0","http_listen":"127.0.0.1:0",
                "cores":{"person.example":["ABCD","ef01"]}}"#,
        )
        .expect("multi config parses");
        assert_eq!(
            multi.fingerprints_for("person.example"),
            Some(vec!["abcd".to_string(), "ef01".to_string()])
        );
        assert_eq!(multi.fingerprints_for("nobody.example"), None);
    }

    #[test]
    fn a_persons_machines_are_told_apart_by_their_credentials() {
        let config: DoorConfig = serde_json::from_str(&format!(
            r#"{{"tunnel_listen":"127.0.0.1:0","http_listen":"127.0.0.1:0",
                "cores":{{"person.example":["{}","{}"]}}}}"#,
            hash_of("machine one"),
            hash_of("machine two"),
        ))
        .expect("config parses");
        assert_eq!(
            config.machine_for_credential("person.example", "machine one"),
            Some(hash_of("machine one"))
        );
        assert_eq!(
            config.machine_for_credential("person.example", "machine two"),
            Some(hash_of("machine two"))
        );
        assert_eq!(
            config.machine_for_credential("person.example", "machine three"),
            None
        );
        assert_eq!(
            config.machine_for_credential("nobody.example", "machine one"),
            None
        );
    }

    #[test]
    fn machine_addresses_split_off_the_path() {
        assert_eq!(
            split_machine_address("/m/deadbeef/api/v1/health"),
            Some(("deadbeef".to_string(), "/api/v1/health".to_string()))
        );
        assert_eq!(
            split_machine_address("/m/DEADBEEF"),
            Some(("deadbeef".to_string(), "/".to_string()))
        );
        assert_eq!(split_machine_address("/api/v1/health"), None);
        assert_eq!(split_machine_address("/m/"), None);
        assert_eq!(split_machine_address("/m"), None);
    }

    #[test]
    fn default_route_is_the_home_persons_first_machine_only() {
        let first = hash_of("machine one");
        let second = hash_of("machine two");
        let config: DoorConfig = serde_json::from_str(&format!(
            r#"{{"tunnel_listen":"127.0.0.1:0","http_listen":"127.0.0.1:0",
                "home_core":"person.example",
                "cores":{{"person.example":["{first}","{second}"]}}}}"#,
        ))
        .expect("config parses");
        let state = DoorState {
            config,
            tunnels: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
        };
        let make_tunnel = |machine: &str| {
            let (outbound, _rx) = mpsc::channel::<Frame>(1);
            Arc::new(Tunnel {
                core_id: "person.example".to_string(),
                machine: machine.to_string(),
                version: 2,
                outbound,
                pending: Mutex::new(HashMap::new()),
            })
        };
        // Only the second machine is up: unaddressed traffic must
        // NOT spill onto it — the default is the first machine.
        let two = make_tunnel(&second);
        state
            .tunnels
            .lock()
            .expect("registry")
            .insert(two.key(), two.clone());
        assert!(state.target_tunnel().is_none());
        assert!(Arc::ptr_eq(
            &state.tunnel_for_machine(&second).expect("addressed"),
            &two
        ));
        // The first machine comes up: it becomes the default, and
        // both stay individually addressable.
        let one = make_tunnel(&first);
        state
            .tunnels
            .lock()
            .expect("registry")
            .insert(one.key(), one.clone());
        assert!(Arc::ptr_eq(&state.target_tunnel().expect("default"), &one));
        assert!(Arc::ptr_eq(
            &state.tunnel_for_machine(&first).expect("addressed first"),
            &one
        ));
    }

    /// The frame enum as a version-1 Core defines it: `Welcome` is
    /// a bare unit variant with no version field.
    #[derive(Debug, PartialEq, Deserialize)]
    #[serde(tag = "t", rename_all = "lowercase")]
    enum LegacyFrame {
        Welcome,
        Error { error: String },
    }

    #[test]
    fn a_version1_core_reads_the_new_welcome() {
        // The new welcome carries the relay's version; a version-1
        // Core must still read it as its welcome (serde ignores the
        // extra field for a unit variant — pinned here so the
        // negotiation can never silently start tearing old tunnels
        // down at the handshake).
        let parsed: LegacyFrame =
            serde_json::from_str(r#"{"t":"welcome","version":2}"#).expect("legacy parse");
        assert_eq!(parsed, LegacyFrame::Welcome);
        // And this relay reads a bare welcome-shaped frame (never
        // sent on the wire, but the shape a v1 peer would emit)
        // with the version absent, i.e. old.
        let parsed: Frame = serde_json::from_str(r#"{"t":"welcome"}"#).expect("new parse");
        assert_eq!(parsed, Frame::Welcome { version: 0 });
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

    fn pattern(len: usize, seed: u64) -> Vec<u8> {
        (0..len as u64)
            .map(|i| ((i * 31 + seed) % 251) as u8)
            .collect()
    }

    fn streaming_test_state(credential: &str) -> Arc<DoorState> {
        let config: DoorConfig = serde_json::from_str(&format!(
            r#"{{"tunnel_listen":"127.0.0.1:0","http_listen":"127.0.0.1:0",
                "home_core":"person.example",
                "cores":{{"person.example":"{}"}}}}"#,
            hash_of(credential),
        ))
        .expect("config parses");
        Arc::new(DoorState {
            config,
            tunnels: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
        })
    }

    async fn wait_for_tunnel(state: &Arc<DoorState>) {
        for _ in 0..100 {
            if state.target_tunnel().is_some() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the tunnel never registered");
    }

    #[tokio::test]
    async fn chunked_bodies_cross_the_relay_both_ways_byte_identical() {
        let state = streaming_test_state("machine one");
        let (relay_side, core_side) = tokio::io::duplex(128 * 1024);
        let tunnel_task = tokio::spawn(handle_tunnel(state.clone(), relay_side));
        // 64 MiB and change, both directions — past every old cap.
        let up = pattern(64 * 1024 * 1024 + 12_345, 7);
        let down = pattern(64 * 1024 * 1024 + 54_321, 13);
        let up_for_core = up.clone();
        let down_for_core = down.clone();
        let core_task = tokio::spawn(async move {
            let (mut reader, mut writer) = tokio::io::split(core_side);
            write_frame(
                &mut writer,
                &Frame::Hello {
                    core_id: "person.example".to_string(),
                    credential: "machine one".to_string(),
                    version: 2,
                },
            )
            .await
            .expect("hello");
            let welcome = read_frame(&mut reader)
                .await
                .expect("welcome read")
                .expect("welcome frame");
            assert_eq!(
                welcome,
                Frame::Welcome {
                    version: PROTOCOL_VERSION
                }
            );
            let mut got: Vec<u8> = Vec::new();
            let mut id = 0u64;
            loop {
                let frame = read_frame(&mut reader)
                    .await
                    .expect("request frame read")
                    .expect("request frame");
                match frame {
                    Frame::ReqBegin { id: begin_id, .. } => id = begin_id,
                    Frame::Chunk { data_b64, .. } => {
                        got.extend(B64.decode(data_b64.as_bytes()).expect("chunk decodes"))
                    }
                    Frame::ChunkEnd { .. } => break,
                    Frame::Req {
                        id: req_id,
                        body_b64,
                        ..
                    } => {
                        id = req_id;
                        got = B64.decode(body_b64.as_bytes()).expect("body decodes");
                        break;
                    }
                    Frame::Ping => {
                        write_frame(&mut writer, &Frame::Pong).await.expect("pong");
                    }
                    Frame::Pong => {}
                    other => panic!("unexpected frame {other:?}"),
                }
            }
            assert_eq!(got, up_for_core, "the request body must arrive whole");
            write_frame(
                &mut writer,
                &Frame::ResBegin {
                    id,
                    status: 200,
                    headers: vec![(
                        "content-type".to_string(),
                        "application/octet-stream".to_string(),
                    )],
                },
            )
            .await
            .expect("resbegin");
            for piece in down_for_core.chunks(CHUNK_BYTES) {
                write_frame(
                    &mut writer,
                    &Frame::Chunk {
                        id,
                        data_b64: B64.encode(piece),
                    },
                )
                .await
                .expect("chunk");
            }
            write_frame(&mut writer, &Frame::ChunkEnd { id })
                .await
                .expect("chunkend");
        });
        wait_for_tunnel(&state).await;
        // The phone sends its body as a stream of 1 MiB pieces with
        // no content length — the shape that forces the relay to
        // discover the size as it goes and switch to chunks.
        let pieces: Vec<Result<Vec<u8>, io::Error>> = up
            .chunks(1024 * 1024)
            .map(|piece| Ok(piece.to_vec()))
            .collect();
        let request = Request::builder()
            .method("POST")
            .uri("/api/v1/library/upload?shelf=files&name=big.bin")
            .body(Body::from_stream(futures_util::stream::iter(pieces)))
            .expect("request builds");
        let response =
            tokio::time::timeout(Duration::from_secs(120), forward_inner(&state, request))
                .await
                .expect("the relay answered in time");
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("response body reads");
        assert_eq!(
            body.as_ref(),
            down.as_slice(),
            "the response body must arrive whole"
        );
        core_task.await.expect("core actor");
        tunnel_task.abort();
    }

    #[tokio::test]
    async fn a_big_body_for_an_old_core_is_refused_and_the_tunnel_stands() {
        let state = streaming_test_state("machine one");
        let (relay_side, core_side) = tokio::io::duplex(128 * 1024);
        let tunnel_task = tokio::spawn(handle_tunnel(state.clone(), relay_side));
        let saw_chunked = Arc::new(Mutex::new(false));
        let saw_chunked_actor = saw_chunked.clone();
        let core_task = tokio::spawn(async move {
            let (mut reader, mut writer) = tokio::io::split(core_side);
            write_frame(
                &mut writer,
                &Frame::Hello {
                    core_id: "person.example".to_string(),
                    credential: "machine one".to_string(),
                    version: 1,
                },
            )
            .await
            .expect("hello");
            let _welcome = read_frame(&mut reader).await;
            loop {
                let frame = match read_frame(&mut reader).await {
                    Ok(Some(frame)) => frame,
                    _ => break,
                };
                match frame {
                    Frame::Req { id, .. } => {
                        let _ = write_frame(
                            &mut writer,
                            &Frame::Res {
                                id,
                                status: 200,
                                headers: vec![],
                                body_b64: B64.encode(b"ok"),
                            },
                        )
                        .await;
                    }
                    Frame::ReqBegin { .. } | Frame::Chunk { .. } => {
                        *saw_chunked_actor.lock().expect("flag") = true;
                    }
                    Frame::Ping => {
                        let _ = write_frame(&mut writer, &Frame::Pong).await;
                    }
                    _ => {}
                }
            }
        });
        wait_for_tunnel(&state).await;
        // Over the old cap, to a version-1 Core: refused 413, as it
        // always was — and not one chunk frame is sent at it.
        let big = Request::builder()
            .method("POST")
            .uri("/api/v1/library/upload")
            .body(Body::from(pattern(SMALL_BODY_MAX + 1, 3)))
            .expect("request builds");
        let response = tokio::time::timeout(Duration::from_secs(30), forward_inner(&state, big))
            .await
            .expect("the relay answered in time");
        assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
        assert!(
            !*saw_chunked.lock().expect("flag"),
            "a version-1 Core must never see a chunk frame"
        );
        // And the tunnel stands: a small request right after is
        // answered in the old shape.
        let small = Request::builder()
            .method("GET")
            .uri("/health")
            .body(Body::from("hello"))
            .expect("request builds");
        let response = tokio::time::timeout(Duration::from_secs(30), forward_inner(&state, small))
            .await
            .expect("the relay answered in time");
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("response body reads");
        assert_eq!(body.as_ref(), b"ok");
        core_task.abort();
        tunnel_task.abort();
    }

    #[test]
    fn hop_by_hop_headers_are_recognized() {
        assert!(is_hop_by_hop("Host"));
        assert!(is_hop_by_hop("content-length"));
        assert!(is_hop_by_hop("Connection"));
        assert!(!is_hop_by_hop("authorization"));
        assert!(!is_hop_by_hop("content-type"));
    }
    #[tokio::test]
    async fn wire_frames_round_trip_through_the_length_prefixed_stream() {
        // The JSON round-trips above pin the shape; this pins the
        // wire itself: every variant written with write_frame comes
        // back identical through read_frame, in order, and a clean
        // end of stream reads as None, not an error.
        let frames = vec![
            Frame::Hello {
                core_id: "person.example".to_string(),
                credential: "hunter2".to_string(),
                version: 2,
            },
            Frame::Welcome { version: 2 },
            Frame::Error {
                error: "no tunnel".to_string(),
            },
            Frame::Req {
                id: 7,
                method: "POST".to_string(),
                path: "/api/v1/library/upload".to_string(),
                headers: vec![("content-type".to_string(), "image/png".to_string())],
                body_b64: "AAEC".to_string(),
            },
            Frame::Res {
                id: 7,
                status: 201,
                headers: vec![],
                body_b64: String::new(),
            },
            Frame::ReqBegin {
                id: 8,
                method: "PUT".to_string(),
                path: "/api/v1/files/x".to_string(),
                headers: vec![],
            },
            Frame::ResBegin {
                id: 8,
                status: 200,
                headers: vec![],
            },
            Frame::Chunk {
                id: 8,
                data_b64: "e30=".to_string(),
            },
            Frame::ChunkEnd { id: 8 },
            Frame::ChunkAbort { id: 9 },
            Frame::Ping,
            Frame::Pong,
        ];
        let mut wire: Vec<u8> = Vec::new();
        for frame in &frames {
            write_frame(&mut wire, frame).await.expect("write frame");
        }
        let mut reader: &[u8] = &wire;
        for frame in &frames {
            let back = read_frame(&mut reader)
                .await
                .expect("read frame")
                .expect("a frame stands on the wire");
            assert_eq!(&back, frame);
        }
        assert!(reader.is_empty(), "the whole stream was consumed");
        let mut empty: &[u8] = &[];
        assert!(
            read_frame(&mut empty).await.expect("clean eof").is_none(),
            "a clean end of stream is None, not an error"
        );
    }

    #[tokio::test]
    async fn read_frame_rejects_malformed_wire_bytes() {
        // An oversized length prefix is refused before any body is
        // read — a hostile prefix must not size an allocation.
        let mut wire: Vec<u8> = Vec::new();
        wire.extend_from_slice(&((MAX_FRAME as u32 + 1).to_be_bytes()));
        let mut reader: &[u8] = &wire;
        let error = read_frame(&mut reader).await.expect_err("oversized frame");
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);

        // Payloads that are not a frame at all: bad JSON, an unknown
        // tag, a known tag with a missing field, and an empty frame.
        for payload in [
            &b"not json at all"[..],
            &br#"{"t":"teleport"}"#[..],
            &br#"{"t":"res","id":7}"#[..],
            &br#"{"t":"chunkend"}"#[..],
            &b""[..],
        ] {
            let mut wire: Vec<u8> = Vec::new();
            wire.extend_from_slice(&(payload.len() as u32).to_be_bytes());
            wire.extend_from_slice(payload);
            let mut reader: &[u8] = &wire;
            let error = read_frame(&mut reader)
                .await
                .expect_err("malformed payload must refuse");
            assert_eq!(
                error.kind(),
                io::ErrorKind::InvalidData,
                "payload: {payload:?}"
            );
        }

        // A truncated body: the prefix promises ten bytes, three
        // arrive, then the stream ends — an error, never a frame.
        let mut wire: Vec<u8> = Vec::new();
        wire.extend_from_slice(&10u32.to_be_bytes());
        wire.extend_from_slice(b"{\"t");
        let mut reader: &[u8] = &wire;
        assert!(read_frame(&mut reader).await.is_err());
    }

    #[test]
    fn frame_ids_and_terminal_faces_cover_every_variant() {
        let cases: [(Frame, Option<u64>, bool); 12] = [
            (
                Frame::Hello {
                    core_id: "c".into(),
                    credential: "k".into(),
                    version: 2,
                },
                None,
                false,
            ),
            (Frame::Welcome { version: 2 }, None, false),
            (Frame::Error { error: "e".into() }, None, false),
            (
                Frame::Req {
                    id: 3,
                    method: "GET".into(),
                    path: "/".into(),
                    headers: vec![],
                    body_b64: String::new(),
                },
                Some(3),
                false,
            ),
            (
                Frame::Res {
                    id: 3,
                    status: 200,
                    headers: vec![],
                    body_b64: String::new(),
                },
                Some(3),
                true,
            ),
            (
                Frame::ReqBegin {
                    id: 4,
                    method: "GET".into(),
                    path: "/".into(),
                    headers: vec![],
                },
                Some(4),
                false,
            ),
            (
                Frame::ResBegin {
                    id: 4,
                    status: 200,
                    headers: vec![],
                },
                Some(4),
                false,
            ),
            (
                Frame::Chunk {
                    id: 4,
                    data_b64: String::new(),
                },
                Some(4),
                false,
            ),
            (Frame::ChunkEnd { id: 4 }, Some(4), true),
            (Frame::ChunkAbort { id: 4 }, Some(4), true),
            (Frame::Ping, None, false),
            (Frame::Pong, None, false),
        ];
        for (frame, id, terminal) in cases {
            assert_eq!(frame_request_id(&frame), id, "id of {frame:?}");
            assert_eq!(
                frame_is_terminal(&frame),
                terminal,
                "terminal face of {frame:?}"
            );
        }
    }

    #[test]
    fn hex_decode_round_trips_and_refuses_bad_shapes() {
        assert_eq!(hex_decode("00ff10ab"), Some(vec![0x00, 0xff, 0x10, 0xab]));
        assert_eq!(hex_decode("DEADbeef"), Some(vec![0xde, 0xad, 0xbe, 0xef]));
        assert_eq!(hex_decode(""), Some(vec![]));
        assert_eq!(hex_decode("abc"), None, "odd length");
        assert_eq!(hex_decode("zz"), None, "not hex");
        assert_eq!(hex_decode("0g"), None, "half hex");
        // A malformed configured hash never matches a credential.
        assert!(!credential_matches("anything", "not-hex-at-all"));
        assert!(!credential_matches("anything", "abcd"));
    }

    #[test]
    fn machine_address_edges_hold_their_shape() {
        // An empty machine segment is no address at all.
        assert_eq!(split_machine_address("/m//api"), None);
        // The remainder keeps its case and its slashes whole; only
        // the machine segment folds to lowercase.
        assert_eq!(
            split_machine_address("/m/AbC/API/V1/Health"),
            Some(("abc".to_string(), "/API/V1/Health".to_string()))
        );
        // A trailing slash after the machine is the root remainder.
        assert_eq!(
            split_machine_address("/m/abc/"),
            Some(("abc".to_string(), "/".to_string()))
        );
    }
}
