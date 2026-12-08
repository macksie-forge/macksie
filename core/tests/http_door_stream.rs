//! THE DOOR, STREAMING (protocol version 2): a lab Core behind a
//! scripted fake relay — the test plays the relay's part frame by
//! frame, so the Core's half of the chunked protocol is pinned on
//! the wire without the real relay. A 64 MiB body crosses in BOTH
//! directions byte-identical (a chunked upload onto the Library
//! files shelf, then a chunked download of the same file), a small
//! request still rides the original single frame, and against a
//! version-1 relay (a welcome with no version in it) a too-large
//! response is refused for that request alone while the tunnel
//! stands and answers the next request.
//! Lab accounts only; everything runs in tempdirs.

use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tempfile::TempDir;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    sync::{mpsc, oneshot},
};

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

// ----- boot (the http_library.rs pattern) -----

struct RunningCore {
    url: String,
    _handle: macksie_core::CoreHandle,
}

async fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind for a free port");
    let port = listener.local_addr().expect("address").port();
    drop(listener);
    port
}

async fn spawn_core(dir: &Path, extra: Value) -> RunningCore {
    let port = free_port().await;
    let mut config = json!({
        "listen_address": "127.0.0.1",
        "listen_port": port,
        "lan_enabled": false,
        "mesh_enabled": false,
    });
    if let (Some(config), Some(extra)) = (config.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            config.insert(key.clone(), value.clone());
        }
    }
    std::fs::write(dir.join("core.json"), config.to_string()).expect("write core.json");
    let handle = macksie_core::start(Some(dir.to_path_buf()), "linux-desktop")
        .await
        .expect("start Core");
    let core = RunningCore {
        url: format!("http://127.0.0.1:{port}"),
        _handle: handle,
    };
    let client = reqwest::Client::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    loop {
        if let Ok(response) = client.get(format!("{}/health", core.url)).send().await {
            if response.status() == 200 {
                break;
            }
        }
        assert!(std::time::Instant::now() < deadline, "the Core never woke");
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    core
}

fn seed_founder(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    store.mark_founding(name, now).expect("mark founding");
    let code = store.issue_code(name, now).expect("issue code");
    let ticket = store
        .begin_activation(name, &code, now)
        .expect("begin activation");
    let pubkey = base64::engine::general_purpose::STANDARD.encode([7u8; 32]);
    let session = store
        .complete_activation(
            &ticket,
            "correct horse battery",
            &format!("{name}@example.com"),
            &pubkey,
            None,
            now,
        )
        .expect("complete activation");
    session.access_token
}

// ----- the fake relay -----

async fn write_frame<W: AsyncWriteExt + Unpin>(writer: &mut W, frame: &Value) {
    let bytes = serde_json::to_vec(frame).expect("serialize frame");
    writer
        .write_u32(bytes.len() as u32)
        .await
        .expect("frame len");
    writer.write_all(&bytes).await.expect("frame bytes");
    writer.flush().await.expect("frame flush");
}

async fn read_frame<R: AsyncReadExt + Unpin>(reader: &mut R) -> Option<Value> {
    let length = reader.read_u32().await.ok()?;
    let mut buffer = vec![0u8; length as usize];
    reader.read_exact(&mut buffer).await.ok()?;
    serde_json::from_slice(&buffer).ok()
}

struct FakeRelay {
    port: u16,
    ready: Option<oneshot::Receiver<()>>,
    send: mpsc::Sender<Value>,
    recv: mpsc::Receiver<Value>,
}

/// A one-connection fake relay: accepts the Core's tunnel, checks
/// the hello carries protocol version 2, answers with the given
/// welcome frame, then pumps frames between the tunnel and the
/// test over channels.
async fn fake_relay(welcome: Value) -> FakeRelay {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("relay bind");
    let port = listener.local_addr().expect("relay address").port();
    let (send_tx, mut send_rx) = mpsc::channel::<Value>(512);
    let (recv_tx, recv_rx) = mpsc::channel::<Value>(512);
    let (ready_tx, ready_rx) = oneshot::channel::<()>();
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.expect("relay accept");
        let (mut reader, mut writer) = tokio::io::split(stream);
        let hello = read_frame(&mut reader).await.expect("hello frame");
        assert_eq!(hello["t"], "hello");
        assert_eq!(hello["version"], 2, "the Core must declare version 2");
        write_frame(&mut writer, &welcome).await;
        let _ = ready_tx.send(());
        let writer_task = tokio::spawn(async move {
            while let Some(frame) = send_rx.recv().await {
                write_frame(&mut writer, &frame).await;
            }
        });
        while let Some(frame) = read_frame(&mut reader).await {
            if recv_tx.send(frame).await.is_err() {
                break;
            }
        }
        writer_task.abort();
    });
    FakeRelay {
        port,
        ready: Some(ready_rx),
        send: send_tx,
        recv: recv_rx,
    }
}

async fn next_frame(relay: &mut FakeRelay) -> Value {
    // The Core pings on its own cadence; those frames (and pongs)
    // are tunnel housekeeping, not answers — skip them, answering
    // pings as any relay would.
    loop {
        let frame = tokio::time::timeout(Duration::from_secs(120), relay.recv.recv())
            .await
            .expect("a frame in time")
            .expect("a frame");
        match frame["t"].as_str() {
            Some("ping") => {
                let _ = relay.send.send(json!({ "t": "pong" })).await;
            }
            Some("pong") => {}
            _ => return frame,
        }
    }
}

fn pattern(len: usize, seed: u64) -> Vec<u8> {
    (0..len as u64)
        .map(|i| ((i * 31 + seed) % 251) as u8)
        .collect()
}

const CHUNK: usize = 256 * 1024;

#[tokio::test]
async fn a_64mib_body_crosses_the_core_both_ways_through_the_door() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let token = seed_founder(dir.path(), "labknight", now);
    let files: PathBuf = dir.path().join("docs");
    std::fs::create_dir_all(&files).expect("files root");

    let mut relay = fake_relay(json!({ "t": "welcome", "version": 2 })).await;
    let core = spawn_core(
        dir.path(),
        json!({
            "library_files_dir": files.to_string_lossy(),
            // F1 fixture: labknight owns this lab Core, so the
            // Library roads answer his token through the door.
            "backup_member_name": "labknight",
            "door_address": format!("127.0.0.1:{}", relay.port),
            "door_tls": false,
        }),
    )
    .await;
    let _ = core;
    tokio::time::timeout(
        Duration::from_secs(15),
        relay.ready.take().expect("ready once"),
    )
    .await
    .expect("tunnel up in time")
    .expect("tunnel up");

    let body = pattern(64 * 1024 * 1024 + 777, 7);
    let auth = json!(["authorization", format!("Bearer {token}")]);

    // UP: a chunked upload onto the files shelf.
    relay
        .send
        .send(json!({
            "t": "reqbegin", "id": 41, "method": "POST",
            "path": "/api/v1/library/upload?shelf=files&name=big.bin",
            "headers": [auth],
        }))
        .await
        .expect("reqbegin");
    for piece in body.chunks(CHUNK) {
        relay
            .send
            .send(json!({ "t": "chunk", "id": 41, "data_b64": B64.encode(piece) }))
            .await
            .expect("chunk");
    }
    relay
        .send
        .send(json!({ "t": "chunkend", "id": 41 }))
        .await
        .expect("chunkend");
    let answer = next_frame(&mut relay).await;
    assert_eq!(
        answer["t"], "res",
        "the small upload answer rides one frame: {answer}"
    );
    assert_eq!(answer["id"], 41);
    assert_eq!(answer["status"], 200, "upload answer: {answer}");
    let answer_body: Value =
        serde_json::from_slice(&B64.decode(answer["body_b64"].as_str().unwrap()).unwrap())
            .expect("upload answer json");
    assert_eq!(
        answer_body["size"].as_u64().expect("size"),
        body.len() as u64
    );
    let landed = answer_body["path"]
        .as_str()
        .expect("landed path")
        .to_string();
    assert_eq!(
        std::fs::read(files.join(&landed)).expect("landed file"),
        body,
        "the uploaded bytes on disk must be the bytes that were sent"
    );

    // DOWN: the same file back, chunked, byte-identical.
    relay
        .send
        .send(json!({
            "t": "req", "id": 42, "method": "GET",
            "path": format!("/api/v1/library/bytes?shelf=files&path={landed}"),
            "headers": [["authorization", format!("Bearer {token}")]],
            "body_b64": "",
        }))
        .await
        .expect("req");
    let begin = next_frame(&mut relay).await;
    assert_eq!(
        begin["t"], "resbegin",
        "a 64 MiB answer must stream: {begin}"
    );
    assert_eq!(begin["id"], 42);
    assert_eq!(begin["status"], 200);
    let mut got: Vec<u8> = Vec::new();
    loop {
        let frame = next_frame(&mut relay).await;
        match frame["t"].as_str() {
            Some("chunk") => {
                assert_eq!(frame["id"], 42);
                got.extend(
                    B64.decode(frame["data_b64"].as_str().unwrap())
                        .expect("chunk decodes"),
                );
            }
            Some("chunkend") => break,
            other => panic!("unexpected frame in the download: {other:?} {frame}"),
        }
    }
    assert_eq!(got, body, "the downloaded bytes must be byte-identical");

    // SMALL: an ordinary request still rides the original frame.
    relay
        .send
        .send(json!({
            "t": "req", "id": 43, "method": "GET", "path": "/health",
            "headers": [], "body_b64": "",
        }))
        .await
        .expect("small req");
    let small = next_frame(&mut relay).await;
    assert_eq!(small["t"], "res");
    assert_eq!(small["id"], 43);
    assert_eq!(small["status"], 200);
}

#[tokio::test]
async fn against_a_version1_relay_a_big_answer_is_refused_and_the_tunnel_stands() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let token = seed_founder(dir.path(), "labknight", now);
    let files: PathBuf = dir.path().join("docs");
    std::fs::create_dir_all(&files).expect("files root");
    // A 64 MiB file already on the shelf when the Core boots.
    let body = pattern(64 * 1024 * 1024 + 99, 21);
    std::fs::write(files.join("big.bin"), &body).expect("seed the big file");

    // The version-1 welcome: no version field at all.
    let mut relay = fake_relay(json!({ "t": "welcome" })).await;
    let core = spawn_core(
        dir.path(),
        json!({
            "library_files_dir": files.to_string_lossy(),
            // F1 fixture: labknight owns this lab Core, so the
            // Library roads answer his token through the door.
            "backup_member_name": "labknight",
            "door_address": format!("127.0.0.1:{}", relay.port),
            "door_tls": false,
        }),
    )
    .await;
    let _ = core;
    tokio::time::timeout(
        Duration::from_secs(15),
        relay.ready.take().expect("ready once"),
    )
    .await
    .expect("tunnel up in time")
    .expect("tunnel up");

    relay
        .send
        .send(json!({
            "t": "req", "id": 7, "method": "GET",
            "path": "/api/v1/library/bytes?shelf=files&path=big.bin",
            "headers": [["authorization", format!("Bearer {token}")]],
            "body_b64": "",
        }))
        .await
        .expect("req");
    let answer = next_frame(&mut relay).await;
    // No chunk frames may be sent to a version-1 relay: the answer
    // is one small frame refusing this request (502), never a
    // tunnel-killing oversize frame.
    assert_eq!(
        answer["t"], "res",
        "a version-1 relay gets only old frames: {answer}"
    );
    assert_eq!(answer["id"], 7);
    assert_eq!(answer["status"], 502, "the mixed-version refusal: {answer}");

    // And the tunnel stands: the next request is answered normally.
    relay
        .send
        .send(json!({
            "t": "req", "id": 8, "method": "GET", "path": "/health",
            "headers": [], "body_b64": "",
        }))
        .await
        .expect("small req");
    let small = next_frame(&mut relay).await;
    assert_eq!(small["t"], "res");
    assert_eq!(small["id"], 8);
    assert_eq!(small["status"], 200);
}
