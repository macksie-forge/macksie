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

use axum::{
    Router,
    body::Body,
    extract::{Request, State},
    http::{StatusCode, header},
    response::Response,
    routing::get,
};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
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
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::{mpsc, oneshot},
};

/// Largest single frame on the tunnel. A frame carries one request or
/// response with its body base64-encoded, so this sits comfortably
/// above `MAX_BODY` plus JSON overhead.
const MAX_FRAME: usize = 8 * 1024 * 1024;
/// Largest phone request body the door will forward.
const MAX_BODY: usize = 4 * 1024 * 1024;
/// How long the door waits for the Core to answer one request.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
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
    /// core_id -> SHA-256 of the Core's tunnel credential, hex.
    cores: HashMap<String, String>,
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
    outbound: mpsc::Sender<Frame>,
    pending: Mutex<HashMap<u64, oneshot::Sender<Frame>>>,
}

struct DoorState {
    config: DoorConfig,
    tunnels: Mutex<HashMap<String, Arc<Tunnel>>>,
    next_id: AtomicU64,
}

impl DoorState {
    /// The tunnel requests should flow down right now, if any.
    fn target_tunnel(&self) -> Option<Arc<Tunnel>> {
        let tunnels = self.tunnels.lock().expect("tunnel registry poisoned");
        if let Some(home) = &self.config.home_core {
            return tunnels.get(home).cloned();
        }
        if tunnels.len() == 1 {
            return tunnels.values().next().cloned();
        }
        None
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
    for pair in bytes.chunks_exact(2) {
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
    let Some(tunnel) = state.target_tunnel() else {
        return away();
    };

    let (parts, body) = request.into_parts();
    let path = parts
        .uri
        .path_and_query()
        .map(|value| value.as_str().to_string())
        .unwrap_or_else(|| parts.uri.path().to_string());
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
    let body_bytes = match axum::body::to_bytes(body, MAX_BODY).await {
        Ok(bytes) => bytes,
        Err(_) => return plain(StatusCode::PAYLOAD_TOO_LARGE, "large"),
    };

    let id = state.next_id.fetch_add(1, Ordering::Relaxed);
    let (sender, receiver) = oneshot::channel();
    tunnel
        .pending
        .lock()
        .expect("pending map poisoned")
        .insert(id, sender);
    let frame = Frame::Req {
        id,
        method: parts.method.as_str().to_string(),
        path,
        headers,
        body_b64: B64.encode(&body_bytes),
    };
    if tunnel.outbound.send(frame).await.is_err() {
        tunnel
            .pending
            .lock()
            .expect("pending map poisoned")
            .remove(&id);
        return away();
    }

    match tokio::time::timeout(REQUEST_TIMEOUT, receiver).await {
        Ok(Ok(Frame::Res {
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
            builder
                .body(Body::from(body))
                .unwrap_or_else(|_| away())
        }
        Ok(Ok(_)) => away(),
        Ok(Err(_)) => away(),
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

async fn handle_tunnel(state: Arc<DoorState>, stream: TcpStream) {
    let (mut reader, mut writer) = stream.into_split();

    // The first frame must be the hello, and it must arrive promptly.
    let hello = match tokio::time::timeout(HELLO_TIMEOUT, read_frame(&mut reader)).await {
        Ok(Ok(Some(frame))) => frame,
        _ => return,
    };
    let Frame::Hello {
        core_id,
        credential,
        ..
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
    let Some(expected) = state.config.cores.get(&core_id) else {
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
    if !credential_matches(&credential, expected) {
        let _ = write_frame(
            &mut writer,
            &Frame::Error {
                error: "bad-credential".to_string(),
            },
        )
        .await;
        eprintln!("door: tunnel refused for core {core_id}: bad credential");
        return;
    }

    let (outbound_tx, mut outbound_rx) = mpsc::channel::<Frame>(256);
    let tunnel = Arc::new(Tunnel {
        core_id: core_id.clone(),
        outbound: outbound_tx,
        pending: Mutex::new(HashMap::new()),
    });
    let duplicate = {
        let mut tunnels = state.tunnels.lock().expect("tunnel registry poisoned");
        if tunnels.contains_key(&core_id) {
            true
        } else {
            tunnels.insert(core_id.clone(), tunnel.clone());
            false
        }
    };
    if duplicate {
        // One live tunnel per Core: a second is refused, never
        // allowed to displace the first.
        let _ = write_frame(
            &mut writer,
            &Frame::Error {
                error: "already-connected".to_string(),
            },
        )
        .await;
        eprintln!("door: second tunnel refused for core {core_id}");
        return;
    }
    if write_frame(&mut writer, &Frame::Welcome).await.is_err() {
        unregister(&state, &tunnel);
        return;
    }
    eprintln!("door: tunnel up for core {core_id}");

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

    let mut last_seen = Instant::now();
    let mut pings = tokio::time::interval(PING_EVERY);
    pings.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            event = events_rx.recv() => {
                let Some(frame) = event else { break };
                last_seen = Instant::now();
                match frame {
                    Frame::Res { id, .. } => {
                        let sender = tunnel
                            .pending
                            .lock()
                            .expect("pending map poisoned")
                            .remove(&id);
                        if let Some(sender) = sender {
                            let _ = sender.send(frame);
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
    eprintln!("door: tunnel down for core {core_id}");
}

fn unregister(state: &DoorState, tunnel: &Arc<Tunnel>) {
    {
        let mut tunnels = state.tunnels.lock().expect("tunnel registry poisoned");
        if tunnels
            .get(&tunnel.core_id)
            .is_some_and(|current| Arc::ptr_eq(current, tunnel))
        {
            tunnels.remove(&tunnel.core_id);
        }
    }
    // Fail every in-flight request: dropping the senders is what a
    // waiting phone sees as the home being away.
    tunnel
        .pending
        .lock()
        .expect("pending map poisoned")
        .clear();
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
                    tokio::spawn(handle_tunnel(state, stream));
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
            Frame::Welcome,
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

    #[test]
    fn hop_by_hop_headers_are_recognized() {
        assert!(is_hop_by_hop("Host"));
        assert!(is_hop_by_hop("content-length"));
        assert!(is_hop_by_hop("Connection"));
        assert!(!is_hop_by_hop("authorization"));
        assert!(!is_hop_by_hop("content-type"));
    }
}
