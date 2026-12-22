//! Ivy, 2026-12-20: the maker turns comments off (and back on) for
//! one public clip. Off refuses new comments; anyone but the maker
//! asking to change it gets the answer a missing clip gives.

mod common;

use base64::Engine as _;
use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    path::Path,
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

#[tokio::test]
async fn maker_turns_comments_off_and_on_over_http() {
    let dir = tempfile::tempdir().expect("tempdir");
    let now = now_unix();
    std::fs::write(
        dir.path().join("identity.json"),
        json!({
            "identity": "quietmaker.macksie.local",
            "node_name": "lab-core",
            "display_name": "Quiet Maker",
        })
        .to_string(),
    )
    .expect("write identity");
    let maker = seed_member(dir.path(), "quietmaker.macksie.local", now);
    let viewer = seed_member(dir.path(), "quietviewer", now);
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let node = core.token();

    let (status, clip) = call(
        &client,
        base,
        "POST",
        "/api/v1/ivy/videos",
        Some(node.as_str()),
        Some(json!({
            "title": "quiet clip", "description": "a lab clip", "format": "short",
            "duration_seconds": 10, "audience": "public", "rights_attested": true,
            "adult_content": false, "file_name": "clip.mp4",
            "file_base64": b64(&mp4("quiet-clip-bytes-0123456")),
            "width": 720, "height": 1280,
        })),
    )
    .await;
    assert_eq!(status, 200, "upload: {clip}");
    assert_eq!(clip["comments_off"], false, "comments start on: {clip}");
    let video_id = clip["video_id"].as_str().expect("video id").to_string();
    let setting = format!("/api/v1/ivy/mine/{video_id}/comments");
    let comments = format!("/api/v1/ivy/videos/{video_id}/comments");

    // Only the maker may change it.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &setting,
        Some(&viewer),
        Some(json!({ "on": false })),
    )
    .await;
    assert_eq!(status, 404, "a viewer cannot turn comments off");

    let (status, off) = call(
        &client,
        base,
        "POST",
        &setting,
        Some(&maker),
        Some(json!({ "on": false })),
    )
    .await;
    assert_eq!(status, 200, "maker turns comments off: {off}");
    assert_eq!(off["comments_off"], true);

    let (status, refused) = call(
        &client,
        base,
        "POST",
        &comments,
        Some(&viewer),
        Some(json!({ "body": "hi" })),
    )
    .await;
    assert_eq!(status, 400, "comment refused while off: {refused}");

    let (status, on) = call(
        &client,
        base,
        "POST",
        &setting,
        Some(&maker),
        Some(json!({ "on": true })),
    )
    .await;
    assert_eq!(status, 200, "maker turns comments on: {on}");
    assert_eq!(on["comments_off"], false);

    let (status, comment) = call(
        &client,
        base,
        "POST",
        &comments,
        Some(&viewer),
        Some(json!({ "body": "hi" })),
    )
    .await;
    assert_eq!(status, 200, "comment stands once on: {comment}");
}
