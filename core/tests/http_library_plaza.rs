//! THE PLAZA WALL over HTTP (space 12; founder order
//! 2026-12-01, security audit F4's binding condition): a real
//! Core, three lab members — the node's owner, a second
//! member, a family child — and a pictures root filled the
//! Syncthing way, by writing files straight onto disk. The
//! gate this suite proves: an EXIF-carrying JPEG that never
//! passed the upload door goes up on the wall with its GPS
//! gone, the original on disk byte-identical; a HEIC is
//! refused in plain words; the family child and the non-owner
//! are refused publish while the non-owner still reads the
//! wall; unpublishing empties the wall and deletes the
//! stripped copy; and every new road answers 401 to no token.
//! Lab accounts only; the whole road runs in tempdirs and the
//! production state is never touched.

use base64::Engine as _;
use macksie_core::accounts;
use macksie_core::library::{
    LIBRARY_OWNER_WORDS, PLAZA_FAMILY_WORDS, PLAZA_NOT_PUBLISHED_WORDS, PLAZA_OWNER_WORDS,
    PLAZA_UNSTRIPPABLE_WORDS,
};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tempfile::TempDir;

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
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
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

fn activate(store: &accounts::AccountsStore, name: &str, code: &str, now: u64) -> String {
    let ticket = store
        .begin_activation(name, code, now)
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

fn seed_founder(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    store.mark_founding(name, now).expect("mark founding");
    let code = store.issue_code(name, now).expect("issue code");
    activate(&store, name, &code, now)
}

fn seed_invitee(dir: &Path, inviter: &str, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    let invite = store
        .issue_invite(inviter, name, now)
        .expect("issue invite");
    activate(&store, name, &invite.code, now)
}

fn seed_child(dir: &Path, parent: &str, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    let brought = store
        .bring_in_child(parent, name, 2_015, true, now)
        .expect("bring in child");
    activate(&store, name, &brought.code, now)
}

// ----- small wire helpers -----

async fn call(
    client: &reqwest::Client,
    base: &str,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (u16, Value) {
    let mut request = match method {
        "GET" => client.get(format!("{base}{path}")),
        _ => client.post(format!("{base}{path}")),
    };
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    let parsed: Value = response.json().await.unwrap_or(Value::Null);
    (status, parsed)
}

async fn call_bytes(
    client: &reqwest::Client,
    base: &str,
    path: &str,
    token: Option<&str>,
) -> (u16, Vec<u8>) {
    let mut request = client.get(format!("{base}{path}"));
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    let bytes = response.bytes().await.expect("body").to_vec();
    (status, bytes)
}

// ----- the synthetic picture (mirrors http_library.rs) -----

fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
    let mut seg = vec![0xFF, marker];
    seg.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
    seg.extend_from_slice(payload);
    seg
}

/// A JPEG carrying an EXIF APP1 with GPS words and a COM
/// segment, and the same JPEG as the strip leaves it.
fn jpeg_with_exif() -> (Vec<u8>, Vec<u8>) {
    let mut full = vec![0xFF, 0xD8];
    let mut clean = vec![0xFF, 0xD8];
    let app0 = segment(0xE0, b"JFIF\0");
    full.extend_from_slice(&app0);
    clean.extend_from_slice(&app0);
    full.extend_from_slice(&segment(0xE1, b"Exif\0\0GPSDATA"));
    full.extend_from_slice(&segment(0xFE, b"a comment"));
    let dqt = segment(0xDB, &[7u8; 16]);
    full.extend_from_slice(&dqt);
    clean.extend_from_slice(&dqt);
    let tail = [0xFF, 0xDA, 0x00, 0x08, 1, 2, 3, 0xFF, 0x00, 9, 0xFF, 0xD9];
    full.extend_from_slice(&tail);
    clean.extend_from_slice(&tail);
    (full, clean)
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

#[tokio::test]
async fn plaza_wall_over_http_strips_at_publish_and_guards_the_picks() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let pip = seed_child(dir.path(), "knight", "pip", now);

    // The pictures root, filled the Syncthing way: files land
    // directly on disk and never pass the upload door, so the
    // EXIF in this JPEG is fully intact when the Core boots.
    let pictures: PathBuf = dir.path().join("pics");
    std::fs::create_dir_all(&pictures).expect("pictures root");
    let (jpeg_full, jpeg_clean) = jpeg_with_exif();
    std::fs::write(pictures.join("harbor.jpg"), &jpeg_full).expect("write jpeg");
    std::fs::write(pictures.join("phone.heic"), b"heic-bytes-with-exif").expect("write heic");

    let core = spawn_core(
        dir.path(),
        json!({
            "library_pictures_dir": pictures.to_string_lossy(),
            "backup_member_name": "knight",
        }),
    )
    .await;
    let client = reqwest::Client::new();
    let base = core.url.as_str();
    let knight = knight.as_str();
    let dame = dame.as_str();
    let pip = pip.as_str();

    // Anonymous: every new road refuses 401.
    for (method, path, body) in [
        (
            "POST",
            "/api/v1/library/publish",
            Some(json!({ "path": "harbor.jpg" })),
        ),
        (
            "POST",
            "/api/v1/library/unpublish",
            Some(json!({ "path": "harbor.jpg" })),
        ),
        ("GET", "/api/v1/library/plaza", None),
        ("GET", "/api/v1/library/plaza/bytes?id=whatever", None),
    ] {
        let (status, _) = call(&client, base, method, path, None, body).await;
        assert_eq!(status, 401, "tokenless {method} {path}");
    }

    // The wall starts empty, and a member can read that.
    let (status, wall) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/plaza",
        Some(dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "wall: {wall}");
    assert_eq!(wall["total"], 0);

    // The family child is refused in the family's own words.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/publish",
        Some(pip),
        Some(json!({ "path": "harbor.jpg" })),
    )
    .await;
    assert_eq!(status, 403, "family publish: {answer}");
    assert_eq!(answer["error"], PLAZA_FAMILY_WORDS);

    // The second member is refused: the picks are the owner's.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/publish",
        Some(dame),
        Some(json!({ "path": "harbor.jpg" })),
    )
    .await;
    assert_eq!(status, 403, "member publish: {answer}");
    assert_eq!(answer["error"], PLAZA_OWNER_WORDS);

    // A HEIC cannot be made safe, and is refused in plain words.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/publish",
        Some(knight),
        Some(json!({ "path": "phone.heic" })),
    )
    .await;
    assert_eq!(status, 400, "heic publish: {answer}");
    assert_eq!(answer["error"], PLAZA_UNSTRIPPABLE_WORDS);

    // The owner publishes the Syncthing-shaped JPEG.
    let (status, entry) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/publish",
        Some(knight),
        Some(json!({ "path": "harbor.jpg" })),
    )
    .await;
    assert_eq!(status, 200, "publish: {entry}");
    assert_eq!(entry["by"], "knight");
    assert_eq!(entry["path"], "harbor.jpg");
    let id = entry["id"].as_str().expect("wall id").to_string();

    // The stripped copy rests in the state dir, GPS-free.
    let copy_path = dir.path().join("plaza-pictures").join(format!("{id}.jpg"));
    let copy_bytes = std::fs::read(&copy_path).expect("the stripped copy stands");
    assert_eq!(copy_bytes, jpeg_clean);
    assert!(!contains(&copy_bytes, b"GPSDATA"));
    assert!(!contains(&copy_bytes, b"Exif"));

    // The wall list, read by the second member: one picture.
    let (status, wall) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/plaza",
        Some(dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(wall["total"], 1);
    assert_eq!(wall["items"][0]["id"], id);
    assert_eq!(wall["items"][0]["path"], "harbor.jpg");

    // The wall bytes, read by the second member: exactly the
    // stripped copy — no EXIF, no GPS, no comment segment.
    let (status, served) = call_bytes(
        &client,
        base,
        &format!("/api/v1/library/plaza/bytes?id={id}"),
        Some(dame),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(served, jpeg_clean);
    assert!(!contains(&served, b"GPSDATA"));
    assert!(!contains(&served, b"Exif"));
    assert!(!contains(&served, b"a comment"));

    // The original in the root is byte-identical to before.
    assert_eq!(
        std::fs::read(pictures.join("harbor.jpg")).expect("original stands"),
        jpeg_full
    );

    // The second member cannot take it down either.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/unpublish",
        Some(dame),
        Some(json!({ "path": "harbor.jpg" })),
    )
    .await;
    assert_eq!(status, 403, "member unpublish: {answer}");
    assert_eq!(answer["error"], PLAZA_OWNER_WORDS);

    // The owner takes it down: wall empty, copy deleted, the
    // bytes road answers in plain words, the original stands.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/unpublish",
        Some(knight),
        Some(json!({ "path": "harbor.jpg" })),
    )
    .await;
    assert_eq!(status, 200, "unpublish: {answer}");
    let (status, wall) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/plaza",
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(wall["total"], 0);
    assert!(!copy_path.exists(), "the stripped copy is deleted");
    let (status, answer) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/library/plaza/bytes?id={id}"),
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 404, "bytes after unpublish: {answer}");
    assert_eq!(answer["error"], PLAZA_NOT_PUBLISHED_WORDS);
    assert_eq!(
        std::fs::read(pictures.join("harbor.jpg")).expect("original stands"),
        jpeg_full
    );
}

#[tokio::test]
async fn plaza_split_over_http_shelf_owner_cannot_publish_and_publisher_cannot_read_shelves() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let maxwell = seed_invitee(dir.path(), "knight", "maxwell", now);

    let pictures: PathBuf = dir.path().join("pics");
    std::fs::create_dir_all(&pictures).expect("pictures root");
    let (jpeg_full, _) = jpeg_with_exif();
    std::fs::write(pictures.join("harbor.jpg"), &jpeg_full).expect("write jpeg");

    // Run #18 split: maxwell owns the shelves (served member),
    // knight is the Plaza publisher.
    let core = spawn_core(
        dir.path(),
        json!({
            "library_pictures_dir": pictures.to_string_lossy(),
            "backup_member_name": "maxwell",
            "plaza_member_name": "knight",
        }),
    )
    .await;
    let client = reqwest::Client::new();
    let base = core.url.as_str();
    let knight = knight.as_str();
    let maxwell = maxwell.as_str();

    // (a) The shelf owner uses the private shelves...
    let (status, summary) =
        call(&client, base, "GET", "/api/v1/library", Some(maxwell), None).await;
    assert_eq!(status, 200, "shelf owner summary: {summary}");
    let (status, photos) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/photos",
        Some(maxwell),
        None,
    )
    .await;
    assert_eq!(status, 200, "shelf owner photos: {photos}");
    // ...but is refused Plaza publishing.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/publish",
        Some(maxwell),
        Some(json!({ "path": "harbor.jpg" })),
    )
    .await;
    assert_eq!(status, 403, "shelf owner publish: {answer}");
    assert_eq!(answer["error"], PLAZA_OWNER_WORDS);

    // (b) The Plaza publisher is refused the private shelves...
    let (status, answer) = call(&client, base, "GET", "/api/v1/library", Some(knight), None).await;
    assert_eq!(status, 403, "publisher summary: {answer}");
    assert_eq!(answer["error"], LIBRARY_OWNER_WORDS);
    let (status, answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/photos",
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 403, "publisher photos: {answer}");
    assert_eq!(answer["error"], LIBRARY_OWNER_WORDS);
    // ...but can publish and unpublish, with by = knight.
    let (status, entry) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/publish",
        Some(knight),
        Some(json!({ "path": "harbor.jpg" })),
    )
    .await;
    assert_eq!(status, 200, "publisher publish: {entry}");
    assert_eq!(entry["by"], "knight");
    // The shelf owner cannot take it down either.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/unpublish",
        Some(maxwell),
        Some(json!({ "path": "harbor.jpg" })),
    )
    .await;
    assert_eq!(status, 403, "shelf owner unpublish: {answer}");
    assert_eq!(answer["error"], PLAZA_OWNER_WORDS);
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/unpublish",
        Some(knight),
        Some(json!({ "path": "harbor.jpg" })),
    )
    .await;
    assert_eq!(status, 200, "publisher unpublish: {answer}");
    let (status, wall) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/plaza",
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(wall["total"], 0);
}
