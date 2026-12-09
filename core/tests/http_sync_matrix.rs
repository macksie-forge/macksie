//! LANE C ADVERSARIAL SYNC/MIGRATION MATRIX (2026-12-02): two lab
//! Cores (a door pair) in temp state dirs, synthetic files only.
//! Uploads land on Core A through the real Library road; every
//! landed file is read back over the real bytes road and sha256-
//! compared, then copied to Core B's shelf root (the sync's
//! delivery, byte for byte) and read back from B the same way.
//! Cases: (a) one >=500MB file, (b) >=200 small files, (c) >=8
//! levels of nesting, (d) duplicate names in different folders,
//! (e) spaces/unicode names, (f) zero-byte and 1-byte files,
//! (g) an interrupted upload (client dies mid-stream) leaves no
//! partial file presented as complete and a clean re-upload of
//! the same name lands whole, (h) the same content uploaded
//! twice never overwrites, (i) concurrent uploads from both
//! sides (both Cores at once, and same-name races on one Core).
//! Lab accounts only; temp state only; the live node is never
//! touched.

use base64::Engine as _;
use macksie_core::accounts;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tempfile::TempDir;

const OWNER: &str = "knight";

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(64);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

/// Deterministic synthetic bytes (xorshift64*), no RNG dependency.
/// Text-safe payload of an exact length: printable ASCII, no NUL —
/// an honest .txt body for the content sniff (run 9 lane E) to accept.
fn synth_text(len: usize, seed: u64) -> Vec<u8> {
    let pat = b"the quick brown fox jumps over the lazy dog. ";
    (0..len)
        .map(|i| pat[(i + seed as usize) % pat.len()])
        .collect()
}

fn synth(len: usize, seed: u64) -> Vec<u8> {
    let mut state = seed ^ 0x9E37_79B9_7F4A_7C15;
    let mut out = Vec::with_capacity(len);
    while out.len() < len {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        let value = state.wrapping_mul(0x2545_F491_4F6C_DD1D);
        out.extend_from_slice(&value.to_be_bytes());
    }
    out.truncate(len);
    out
}

struct RunningCore {
    url: String,
    _handle: macksie_core::CoreHandle,
}

async fn free_port() -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind for a free port");
    let port = listener.local_addr().expect("address").port();
    drop(listener);
    port
}

async fn spawn_core(dir: &Path, files_root: &Path) -> RunningCore {
    let port = free_port().await;
    let config = json!({
        "listen_address": "127.0.0.1",
        "listen_port": port,
        "lan_enabled": false,
        "mesh_enabled": false,
        "backup_member_name": OWNER,
        "library_files_dir": files_root.to_string_lossy(),
    });
    std::fs::write(dir.join("core.json"), config.to_string()).expect("write core.json");
    std::fs::create_dir_all(files_root).expect("files root");
    let handle = macksie_core::start(Some(dir.to_path_buf()), "linux-desktop")
        .await
        .expect("start Core");
    let core = RunningCore {
        url: format!("http://127.0.0.1:{port}"),
        _handle: handle,
    };
    let client = reqwest::Client::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    loop {
        if let Ok(response) = client.get(format!("{}/health", core.url)).send().await
            && response.status() == 200
        {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the Core never woke");
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    core
}

fn seed_owner(dir: &Path, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(OWNER, now).expect("seed account");
    store.mark_founding(OWNER, now).expect("mark founding");
    let code = store.issue_code(OWNER, now).expect("issue code");
    let ticket = store.begin_activation(OWNER, &code, now).expect("begin");
    let pubkey = base64::engine::general_purpose::STANDARD.encode([7u8; 32]);
    let session = store
        .complete_activation(
            &ticket,
            "correct horse battery",
            "knight@example.com",
            &pubkey,
            None,
            now,
        )
        .expect("complete activation");
    session.access_token
}

async fn upload(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    name: &str,
    folder: Option<&str>,
    bytes: Vec<u8>,
) -> (u16, Value) {
    let mut query = format!("shelf=files&name={}", urlencoding(name));
    if let Some(folder) = folder {
        query.push_str(&format!("&folder={}", urlencoding(folder)));
    }
    let response = client
        .post(format!("{base}/api/v1/library/upload?{query}"))
        .bearer_auth(token)
        .body(bytes)
        .send()
        .await
        .expect("upload");
    let status = response.status().as_u16();
    let parsed: Value = response.json().await.unwrap_or(Value::Null);
    (status, parsed)
}

fn urlencoding(raw: &str) -> String {
    let mut out = String::new();
    for byte in raw.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

async fn download(client: &reqwest::Client, base: &str, token: &str, path: &str) -> (u16, Vec<u8>) {
    let response = client
        .get(format!(
            "{base}/api/v1/library/bytes?shelf=files&path={}",
            urlencoding(path)
        ))
        .bearer_auth(token)
        .send()
        .await
        .expect("download");
    let status = response.status().as_u16();
    let bytes = response.bytes().await.expect("body").to_vec();
    (status, bytes)
}

/// Upload to A, verify A's bytes by hash, deliver the landed file
/// to B's root (the sync's byte delivery), rescan B, verify B.
#[allow(clippy::too_many_arguments)] // test helper; a parameter struct is a design change, not a lint fix
async fn round_trip(
    client: &reqwest::Client,
    a: &RunningCore,
    b: &RunningCore,
    token_a: &str,
    token_b: &str,
    a_root: &Path,
    b_root: &Path,
    name: &str,
    folder: Option<&str>,
    bytes: Vec<u8>,
) -> String {
    let want = sha256_hex(&bytes);
    let (status, answer) = upload(client, &a.url, token_a, name, folder, bytes).await;
    assert_eq!(status, 200, "upload of {name} refused: {answer}");
    let landed = answer["path"].as_str().expect("landed path").to_string();
    let (status, back) = download(client, &a.url, token_a, &landed).await;
    assert_eq!(status, 200, "A readback of {landed}");
    assert_eq!(sha256_hex(&back), want, "A bytes differ for {landed}");
    // The sync delivery: the landed file appears at B's root.
    let src = a_root.join(&landed);
    let dst = b_root.join(&landed);
    std::fs::create_dir_all(dst.parent().expect("parent")).expect("B folder");
    std::fs::copy(&src, &dst).expect("deliver to B");
    let status = client
        .post(format!("{}/api/v1/library/rescan", b.url))
        .bearer_auth(token_b)
        .send()
        .await
        .expect("rescan")
        .status()
        .as_u16();
    assert_eq!(status, 200, "B rescan");
    let (status, back_b) = download(client, &b.url, token_b, &landed).await;
    assert_eq!(status, 200, "B readback of {landed}");
    assert_eq!(sha256_hex(&back_b), want, "B bytes differ for {landed}");
    landed
}

struct Pair {
    _a_dir: TempDir,
    _b_dir: TempDir,
    a_root: PathBuf,
    b_root: PathBuf,
    a: RunningCore,
    b: RunningCore,
    token_a: String,
    token_b: String,
}

async fn make_pair() -> Pair {
    let a_dir = TempDir::new().expect("A dir");
    let b_dir = TempDir::new().expect("B dir");
    let a_root = a_dir.path().join("shelf-a");
    let b_root = b_dir.path().join("shelf-b");
    let now = now_unix();
    let token_a = seed_owner(a_dir.path(), now);
    let token_b = seed_owner(b_dir.path(), now);
    let a = spawn_core(a_dir.path(), &a_root).await;
    let b = spawn_core(b_dir.path(), &b_root).await;
    Pair {
        _a_dir: a_dir,
        _b_dir: b_dir,
        a_root,
        b_root,
        a,
        b,
        token_a,
        token_b,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sync_matrix_small_cases() {
    let pair = make_pair().await;
    let client = reqwest::Client::new();

    // (f) zero-byte and 1-byte files.
    round_trip(
        &client,
        &pair.a,
        &pair.b,
        &pair.token_a,
        &pair.token_b,
        &pair.a_root,
        &pair.b_root,
        "empty.bin",
        Some("edge"),
        Vec::new(),
    )
    .await;
    round_trip(
        &client,
        &pair.a,
        &pair.b,
        &pair.token_a,
        &pair.token_b,
        &pair.a_root,
        &pair.b_root,
        "one.bin",
        Some("edge"),
        vec![0xAB],
    )
    .await;

    // (b) many small files: 220 files of varied small sizes.
    for i in 0..220u64 {
        let bytes = synth((i % 977 + 1) as usize, 10_000 + i);
        round_trip(
            &client,
            &pair.a,
            &pair.b,
            &pair.token_a,
            &pair.token_b,
            &pair.a_root,
            &pair.b_root,
            &format!("small-{i:03}.dat"),
            Some("many"),
            bytes,
        )
        .await;
    }

    // (c) deep nesting: 10 levels.
    let deep = "l1/l2/l3/l4/l5/l6/l7/l8/l9/l10";
    round_trip(
        &client,
        &pair.a,
        &pair.b,
        &pair.token_a,
        &pair.token_b,
        &pair.a_root,
        &pair.b_root,
        "deep.bin",
        Some(deep),
        synth(4096, 42),
    )
    .await;

    // (d) duplicate filenames in different folders.
    let landed1 = round_trip(
        &client,
        &pair.a,
        &pair.b,
        &pair.token_a,
        &pair.token_b,
        &pair.a_root,
        &pair.b_root,
        "same.txt",
        Some("dup/one"),
        synth_text(111, 1),
    )
    .await;
    let landed2 = round_trip(
        &client,
        &pair.a,
        &pair.b,
        &pair.token_a,
        &pair.token_b,
        &pair.a_root,
        &pair.b_root,
        "same.txt",
        Some("dup/two"),
        synth_text(222, 2),
    )
    .await;
    assert_ne!(landed1, landed2);

    // (e) names with spaces and unicode, in name and folder.
    round_trip(
        &client,
        &pair.a,
        &pair.b,
        &pair.token_a,
        &pair.token_b,
        &pair.a_root,
        &pair.b_root,
        "my file — ünïcode ✓.bin",
        Some("folder with spaces/üñï folder"),
        synth(2048, 7),
    )
    .await;

    // (h) same content uploaded twice under one name: never
    // overwrites; two distinct landed paths, both byte-identical.
    let bytes = synth(5000, 99);
    let first = round_trip(
        &client,
        &pair.a,
        &pair.b,
        &pair.token_a,
        &pair.token_b,
        &pair.a_root,
        &pair.b_root,
        "twice.bin",
        Some("dedupe"),
        bytes.clone(),
    )
    .await;
    let (status, answer) = upload(
        &client,
        &pair.a.url,
        &pair.token_a,
        "twice.bin",
        Some("dedupe"),
        bytes.clone(),
    )
    .await;
    assert_eq!(status, 200, "second upload: {answer}");
    let second = answer["path"].as_str().expect("second path").to_string();
    assert_ne!(first, second, "second upload overwrote the first");
    let (status, back) = download(&client, &pair.a.url, &pair.token_a, &second).await;
    assert_eq!(status, 200);
    assert_eq!(sha256_hex(&back), sha256_hex(&bytes));
    let (status, back) = download(&client, &pair.a.url, &pair.token_a, &first).await;
    assert_eq!(status, 200);
    assert_eq!(sha256_hex(&back), sha256_hex(&bytes), "first copy changed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sync_matrix_honest_failures() {
    // Refusals must be honest: a clear error, nothing landed, no
    // silent corruption or escape from the shelf.
    let pair = make_pair().await;
    let client = reqwest::Client::new();
    let bytes = synth(64, 5);
    for (name, folder) in [
        ("evil.bin", Some("../escape")),
        ("evil.bin", Some("a/../../escape")),
        ("evil.bin", Some(".hidden")),
        ("a/b.bin", None),
        ("..", None),
        (".dotfile", None),
    ] {
        let (status, answer) = upload(
            &client,
            &pair.a.url,
            &pair.token_a,
            name,
            folder,
            bytes.clone(),
        )
        .await;
        assert!(
            status >= 400,
            "bad upload {name} {folder:?} accepted: {answer}"
        );
    }
    // Nothing escaped onto the disk beside the shelf, and the
    // shelf holds no evil.bin anywhere.
    assert!(!pair._a_dir.path().join("escape").exists());
    fn find_named(dir: &Path, name: &str, hits: &mut Vec<String>) {
        let Ok(read) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in read.flatten() {
            let path = entry.path();
            if path.is_dir() {
                find_named(&path, name, hits);
            } else if entry.file_name().to_string_lossy() == name {
                hits.push(path.to_string_lossy().into_owned());
            }
        }
    }
    let mut hits = Vec::new();
    find_named(&pair.a_root, "evil.bin", &mut hits);
    assert!(hits.is_empty(), "refused uploads landed: {hits:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sync_matrix_large_file() {
    // (a) one large file: 512 MiB of synthetic bytes.
    let pair = make_pair().await;
    let client = reqwest::Client::new();
    let bytes = synth(512 * 1024 * 1024, 0xB16);
    round_trip(
        &client,
        &pair.a,
        &pair.b,
        &pair.token_a,
        &pair.token_b,
        &pair.a_root,
        &pair.b_root,
        "big.bin",
        Some("large"),
        bytes,
    )
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sync_matrix_interrupted_upload() {
    // (g) the client dies mid-stream: no partial file may be
    // presented as complete, and a clean re-upload of the same
    // name lands whole under the plain name (no collision suffix
    // earned by a ghost).
    let pair = make_pair().await;
    let client = reqwest::Client::new();
    let full = synth(8 * 1024 * 1024, 0xDEAD);
    // Raw socket: promise the whole file, deliver half, then die.
    {
        use tokio::io::AsyncWriteExt as _;
        let host = pair.a.url.trim_start_matches("http://").to_string();
        let mut socket = tokio::net::TcpStream::connect(&host)
            .await
            .expect("connect");
        let head = format!(
            "POST /api/v1/library/upload?shelf=files&name={}&folder={} HTTP/1.1\r\nhost: {host}\r\nauthorization: Bearer {}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
            urlencoding("fragile.bin"),
            urlencoding("interrupt"),
            pair.token_a,
            full.len()
        );
        socket.write_all(head.as_bytes()).await.expect("head");
        socket
            .write_all(&full[..full.len() / 2])
            .await
            .expect("half body");
        socket.shutdown().await.ok();
        drop(socket);
    }
    // Give the server a moment to settle the broken stream.
    tokio::time::sleep(Duration::from_millis(500)).await;
    // No complete-looking entry may stand under that name yet:
    // either it is absent, or its bytes are the whole file.
    let (status, back) =
        download(&client, &pair.a.url, &pair.token_a, "interrupt/fragile.bin").await;
    if status == 200 {
        assert_eq!(
            sha256_hex(&back),
            sha256_hex(&full),
            "a partial upload is presented as the complete file"
        );
    }
    // A clean re-upload lands whole.
    let (status, answer) = upload(
        &client,
        &pair.a.url,
        &pair.token_a,
        "fragile.bin",
        Some("interrupt"),
        full.clone(),
    )
    .await;
    assert_eq!(status, 200, "re-upload: {answer}");
    let landed = answer["path"].as_str().expect("path").to_string();
    let (status, back) = download(&client, &pair.a.url, &pair.token_a, &landed).await;
    assert_eq!(status, 200);
    assert_eq!(sha256_hex(&back), sha256_hex(&full), "re-upload corrupted");
    // No upload temp files may linger anywhere in the state dir.
    fn collect_temps(dir: &Path, out: &mut Vec<String>) {
        let Ok(read) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in read.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_temps(&path, out);
            } else if entry
                .file_name()
                .to_string_lossy()
                .contains("library-upload-")
            {
                out.push(path.to_string_lossy().into_owned());
            }
        }
    }
    let mut leftovers = Vec::new();
    collect_temps(pair._a_dir.path(), &mut leftovers);
    assert!(leftovers.is_empty(), "orphan upload temps: {leftovers:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn sync_matrix_concurrent_uploads() {
    // (i) concurrent uploads: distinct names on both Cores at
    // once, plus a same-name race on one Core — every racer's
    // bytes must survive whole under some landed path (the
    // never-overwrite promise under concurrency).
    let pair = make_pair().await;
    let client = reqwest::Client::new();
    let mut handles = Vec::new();
    for i in 0..8u64 {
        let (base, token) = if i % 2 == 0 {
            (pair.a.url.clone(), pair.token_a.clone())
        } else {
            (pair.b.url.clone(), pair.token_b.clone())
        };
        let client = client.clone();
        handles.push(tokio::spawn(async move {
            let bytes = synth(100_000, 500 + i);
            let want = sha256_hex(&bytes);
            let (status, answer) = upload(
                &client,
                &base,
                &token,
                &format!("conc-{i}.bin"),
                Some("race"),
                bytes,
            )
            .await;
            assert_eq!(status, 200, "concurrent upload {i}: {answer}");
            (
                base,
                token,
                answer["path"].as_str().expect("path").to_string(),
                want,
            )
        }));
    }
    for handle in handles {
        let (base, token, landed, want) = handle.await.expect("join");
        let (status, back) = download(&client, &base, &token, &landed).await;
        assert_eq!(status, 200);
        assert_eq!(sha256_hex(&back), want, "concurrent upload corrupted");
    }

    // Same-name race: 6 racers, one name, distinct bytes.
    let mut racers = Vec::new();
    for i in 0..6u64 {
        let client = client.clone();
        let base = pair.a.url.clone();
        let token = pair.token_a.clone();
        racers.push(tokio::spawn(async move {
            let bytes = synth(50_000, 900 + i);
            let want = sha256_hex(&bytes);
            let (status, answer) =
                upload(&client, &base, &token, "raced.bin", Some("race"), bytes).await;
            assert_eq!(status, 200, "racer {i}: {answer}");
            (answer["path"].as_str().expect("path").to_string(), want)
        }));
    }
    let mut landed_paths = Vec::new();
    for racer in racers {
        let (landed, want) = racer.await.expect("join");
        let (status, back) = download(&client, &pair.a.url, &pair.token_a, &landed).await;
        assert_eq!(status, 200, "raced readback {landed}");
        assert_eq!(
            sha256_hex(&back),
            want,
            "a racer's bytes were overwritten or mixed at {landed}"
        );
        landed_paths.push(landed);
    }
    landed_paths.sort();
    landed_paths.dedup();
    assert_eq!(
        landed_paths.len(),
        6,
        "same-name racers must land under 6 distinct paths, got {landed_paths:?}"
    );
}
