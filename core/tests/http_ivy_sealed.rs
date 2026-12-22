//! Ivy, 2026-12-20: everything Ivy keeps rests sealed on disk. A real
//! Core takes a private clip (whole and in chunks); nothing under its
//! data folder holds the clip's bytes, its title or its original file
//! name in the clear; the owner still streams it whole and in ranges,
//! and after a restart.

mod common;

use base64::Engine as _;
use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs()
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

fn seed_member(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    let code = store.issue_code(name, now).expect("issue code");
    activate(&store, name, &code, now)
}

async fn call(
    client: &reqwest::Client,
    base: &str,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (u16, Value) {
    let mut request = match method {
        "POST" => client.post(format!("{base}{path}")),
        "DELETE" => client.delete(format!("{base}{path}")),
        _ => client.get(format!("{base}{path}")),
    };
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    let text = response.text().await.expect("body");
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// A minimal whole MP4 — ftyp, a timeless moov, and an mdat
/// carrying `tag` (the same fixture shape as http_ivy.rs).
fn mp4(tag: &str) -> Vec<u8> {
    fn bx(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut b = Vec::with_capacity(payload.len() + 8);
        b.extend_from_slice(&((payload.len() + 8) as u32).to_be_bytes());
        b.extend_from_slice(kind);
        b.extend_from_slice(payload);
        b
    }
    let mut v = bx(b"ftyp", b"isom\x00\x00\x02\x00isomiso2");
    v.extend_from_slice(&bx(b"moov", &bx(b"mvhd", &[0u8; 100])));
    v.extend_from_slice(&bx(b"mdat", tag.as_bytes()));
    v
}

fn every_file(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).expect("read dir").flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(every_file(&path));
        } else {
            found.push(path);
        }
    }
    found
}

fn nothing_in_the_clear(dir: &Path, needles: &[&[u8]]) {
    for path in every_file(dir) {
        let name = path.to_string_lossy().to_string();
        assert!(
            !name.contains("diary-clip"),
            "a file is named after the clip: {name}"
        );
        let bytes = std::fs::read(&path).unwrap_or_default();
        for needle in needles {
            assert!(
                !bytes.windows(needle.len()).any(|w| w == *needle),
                "{} holds {:?} in the clear",
                name,
                String::from_utf8_lossy(needle)
            );
        }
    }
}

async fn stream(
    client: &reqwest::Client,
    url: &str,
    token: &str,
    range: Option<&str>,
) -> (u16, Option<String>, Vec<u8>) {
    let mut request = client.get(url).bearer_auth(token);
    if let Some(range) = range {
        request = request.header("Range", range);
    }
    let response = request.send().await.expect("stream");
    let status = response.status().as_u16();
    let content_range = response
        .headers()
        .get("content-range")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    (
        status,
        content_range,
        response.bytes().await.expect("bytes").to_vec(),
    )
}

#[tokio::test]
async fn a_private_clip_rests_sealed_and_still_plays_for_its_owner() {
    let dir = tempfile::tempdir().expect("tempdir");
    let now = now_unix();
    std::fs::write(
        dir.path().join("identity.json"),
        json!({
            "identity": "sealmaker.macksie.local",
            "node_name": "lab-core",
            "display_name": "Seal Maker",
        })
        .to_string(),
    )
    .expect("write identity");
    let maker = seed_member(dir.path(), "sealmaker.macksie.local", now);
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let client = reqwest::Client::new();
    let node = core.token();

    let whole = mp4("private-bytes-that-must-not-show-0123456789");
    let (status, clip) = call(
        &client,
        &core.url,
        "POST",
        "/api/v1/ivy/videos",
        Some(node.as_str()),
        Some(json!({
            "title": "my secret title", "description": "a private description",
            "format": "short", "duration_seconds": 10, "audience": "private",
            "rights_attested": true, "adult_content": false, "file_name": "diary-clip.mp4",
            "file_base64": b64(&whole), "width": 720, "height": 1280,
        })),
    )
    .await;
    assert_eq!(status, 200, "upload: {clip}");
    assert_eq!(clip["audience"], "private");
    let id = clip["video_id"].as_str().expect("video id").to_string();

    // A chunked upload, too: its pieces rest sealed while they come up.
    let chunked = mp4("chunked-bytes-that-must-not-show-9876543210");
    let (status, upload) = call(
        &client,
        &core.url,
        "POST",
        "/api/v1/ivy/mine/uploads",
        Some(&maker),
        Some(json!({ "file_name": "diary-clip-two.mp4", "format": "short", "size_bytes": chunked.len() })),
    )
    .await;
    assert_eq!(status, 200, "begin upload: {upload}");
    let upload_id = upload["id"]
        .as_str()
        .or(upload["upload_id"].as_str())
        .expect("upload id")
        .to_string();
    let first = client
        .put(format!(
            "{}/api/v1/ivy/mine/uploads/{upload_id}?offset=0",
            core.url
        ))
        .bearer_auth(&maker)
        .body(chunked[..30].to_vec())
        .send()
        .await
        .expect("chunk");
    assert!(
        first.status().is_success(),
        "first chunk: {}",
        first.status()
    );
    nothing_in_the_clear(
        dir.path(),
        &[
            b"chunked-bytes",
            b"my secret title",
            b"private-bytes",
            b"a private description",
        ],
    );

    let path = format!("{}/api/v1/ivy/videos/{id}/stream", core.url);
    let (status, _, bytes) = stream(&client, &path, &node, None).await;
    assert_eq!(status, 200);
    assert_eq!(
        bytes, whole,
        "the owner streams the very bytes that came in"
    );
    let (status, range, bytes) = stream(&client, &path, &node, Some("bytes=40-59")).await;
    assert_eq!(status, 206);
    assert_eq!(
        range.as_deref(),
        Some(format!("bytes 40-59/{}", whole.len()).as_str())
    );
    assert_eq!(bytes, whole[40..60].to_vec());
    let (status, _, bytes) = stream(&client, &path, &node, Some("bytes=-5")).await;
    assert_eq!(status, 206);
    assert_eq!(bytes, whole[whole.len() - 5..].to_vec());
    let (status, _, _) = stream(
        &client,
        &path,
        &node,
        Some(&format!("bytes={}-", whole.len())),
    )
    .await;
    assert_eq!(status, 416, "a range past the end is refused");

    // Not public: the open road still says no.
    let (status, _, _) = stream(
        &client,
        &format!("{}/api/v1/ivy/public/videos/{id}/stream", core.url),
        &node,
        None,
    )
    .await;
    assert_eq!(status, 404);

    // After a restart the same Core opens it again.
    core.stop().await;
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let node = core.token();
    let path = format!("{}/api/v1/ivy/videos/{id}/stream", core.url);
    let (status, _, bytes) = stream(&client, &path, &node, None).await;
    assert_eq!(status, 200);
    assert_eq!(bytes, whole, "the clip opens after a restart");
    let (status, listed) = call(
        &client,
        &core.url,
        "GET",
        &format!("/api/v1/ivy/videos/{id}"),
        Some(node.as_str()),
        None,
    )
    .await;
    assert_eq!(status, 200, "{listed}");
    assert_eq!(
        listed["title"], "my secret title",
        "the records open after a restart"
    );
    nothing_in_the_clear(
        dir.path(),
        &[
            b"private-bytes",
            b"my secret title",
            b"a private description",
        ],
    );
    core.stop().await;
}
