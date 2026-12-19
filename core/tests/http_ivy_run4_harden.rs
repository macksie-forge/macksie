//! IVY RUN #4 HARDENING (lane/harden-run4): unknown-id and
//! wrong-member discipline on the member roads the run #4 sweep
//! names — comments, marks/likes, follows, publish — over HTTP.
//!
//! Pins: an unknown clip answers 404 on every member road (the
//! same words as a missing one), an oversized or empty comment
//! refuses at 400, follow/unfollow is per-member (one member's
//! list never shows another's follows), following yourself
//! refuses, and a second member CAN comment on and Rise a public
//! clip (the commons working as designed). The clip roads
//! themselves ride the node token, as the module documents.

mod common;

use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
use tempfile::TempDir;

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

fn seed_member(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    let code = store.issue_code(name, now).expect("issue code");
    let ticket = store
        .begin_activation(name, &code, now)
        .expect("begin activation");
    let pubkey = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [7u8; 32]);
    store
        .complete_activation(
            &ticket,
            "correct horse battery",
            &format!("{name}@example.com"),
            &pubkey,
            None,
            now,
        )
        .expect("complete activation")
        .access_token
}

async fn call(
    client: &reqwest::Client,
    base: &str,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (u16, Value) {
    let url = format!("{base}{path}");
    let mut request = match method {
        "GET" => client.get(url),
        "POST" => client.post(url),
        "DELETE" => client.delete(url),
        other => panic!("method {other}"),
    };
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.expect("request reaches the Core");
    let status = response.status().as_u16();
    let text = response.text().await.expect("response text");
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

fn b64(bytes: &[u8]) -> String {
    base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes)
}

/// A minimal whole MP4 — ftyp, a timeless moov, and an mdat
/// carrying `tag` — because the Ivy door strips real containers
/// now (library §1b), and lab clips must be real containers.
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
async fn ivy_member_roads_unknown_ids_and_cross_member_rules() {
    let dir = TempDir::new().expect("temp state dir");
    let now = now_unix();
    let knight = seed_member(dir.path(), "knight", now);
    let dame = seed_member(dir.path(), "dame-lab", now);
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let base = &core.url;
    let _node = core.token();
    let client = reqwest::Client::new();
    let ghost = "00000000-0000-0000-0000-000000000000";

    // Unknown clip: every member road answers 404, never 500.
    for (path, body) in [
        (
            format!("/api/v1/ivy/videos/{ghost}/comments"),
            json!({ "body": "hello" }),
        ),
        (
            format!("/api/v1/ivy/videos/{ghost}/mark"),
            json!({ "mark": "rise" }),
        ),
        (format!("/api/v1/ivy/videos/{ghost}/like"), json!({})),
        (
            format!("/api/v1/ivy/videos/{ghost}/publish"),
            json!({ "rights_attested": true }),
        ),
    ] {
        let (status, response) =
            call(&client, base, "POST", &path, Some(&knight), Some(body)).await;
        assert_eq!(status, 404, "POST {path}: {response}");
    }
    let (status, _) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/ivy/videos/{ghost}/comments"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 404, "comments of an unknown clip");

    // A real public clip, uploaded by knight on their own road and
    // published by knight (only a clip's maker publishes it).
    let (status, draft) = call(
        &client,
        base,
        "POST",
        "/api/v1/ivy/mine",
        Some(&knight),
        Some(json!({
            "title": "commons clip", "description": "", "format": "short",
            "duration_seconds": 5, "audience": "private", "rights_attested": true,
            "adult_content": false, "file_name": "c.mp4", "file_base64": b64(&mp4("clip bytes")),
        })),
    )
    .await;
    assert_eq!(status, 200, "upload: {draft}");
    let video_id = draft["video_id"].as_str().expect("video id").to_string();
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/ivy/videos/{video_id}/publish"),
        Some(&knight),
        Some(json!({ "rights_attested": true })),
    )
    .await;
    assert_eq!(status, 200, "publish");

    // Dame comments and Rises: the commons working as designed.
    let (status, comment) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/ivy/videos/{video_id}/comments"),
        Some(&dame),
        Some(json!({ "body": "from dame" })),
    )
    .await;
    assert_eq!(status, 200, "cross-member comment stands: {comment}");
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/ivy/videos/{video_id}/like"),
        Some(&dame),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200, "cross-member Rise stands");

    // Comment discipline: empty and over-4 KiB bodies refuse.
    for body in [json!({ "body": "" }), json!({ "body": "x".repeat(4097) })] {
        let (status, response) = call(
            &client,
            base,
            "POST",
            &format!("/api/v1/ivy/videos/{video_id}/comments"),
            Some(&knight),
            Some(body),
        )
        .await;
        assert_eq!(status, 400, "comment refusal: {response}");
    }
    // At the cap, a comment stands.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/ivy/videos/{video_id}/comments"),
        Some(&knight),
        Some(json!({ "body": "x".repeat(4096) })),
    )
    .await;
    assert_eq!(status, 200, "a 4096-byte comment stands");

    // Follows are per-member: knight follows a creator; dame's
    // list stays empty; knight cannot follow himself; an
    // unfollow by dame does not touch knight's list.
    let (status, follows) = call(
        &client,
        base,
        "POST",
        "/api/v1/ivy/follows",
        Some(&knight),
        Some(json!({ "creator": "some-creator" })),
    )
    .await;
    assert_eq!(status, 200, "follow: {follows}");
    let (status, dame_follows) = call(
        &client,
        base,
        "GET",
        "/api/v1/ivy/follows",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        dame_follows["follows"].as_array().map(Vec::len),
        Some(0),
        "dame sees none of knight's follows: {dame_follows}"
    );
    let (status, _) = call(
        &client,
        base,
        "DELETE",
        "/api/v1/ivy/follows/some-creator",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "dame's unfollow is a no-op on her own list");
    let (status, knight_follows) = call(
        &client,
        base,
        "GET",
        "/api/v1/ivy/follows",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        knight_follows["follows"].as_array().map(Vec::len),
        Some(1),
        "knight still follows: {knight_follows}"
    );
    let (status, body) = call(
        &client,
        base,
        "POST",
        "/api/v1/ivy/follows",
        Some(&knight),
        Some(json!({ "creator": "knight" })),
    )
    .await;
    assert_eq!(status, 400, "following yourself refuses: {body}");

    // Member roads without a session refuse at 401.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/ivy/videos/{video_id}/comments"),
        None,
        Some(json!({ "body": "anon" })),
    )
    .await;
    assert_eq!(status, 401, "anonymous comment refuses");
}
