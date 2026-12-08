//! RUN #9 LANE C over HTTP: the Ivy held-comment owner's release
//! valve and the Harp my-shows episode list.
//!
//! Ivy: a demoted member's comments are born held. The clip's owner
//! — and only the owner — can list them and place (publish) or
//! refuse (remove) each one. Another member's held list answers
//! 404, exactly like a clip that does not exist.
//!
//! Harp: a member's own show answers its episodes on the GET road
//! the Android face reads, oldest first; an unknown show 404s.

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

/// A member standing under the demotion mask: their new comments
/// are born held.
fn seed_demoted_member(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    let code = store.issue_code(name, now).expect("issue code");
    let token = activate(&store, name, &code, now);
    store.set_demotion(name, 7, 3, now).expect("set demotion");
    token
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
async fn owner_places_or_refuses_held_comments_over_http() {
    let dir = tempfile::tempdir().expect("tempdir");
    let now = now_unix();
    // The Core's own identity, written before boot: clips uploaded
    // on this Core are authored by it, and the member account that
    // carries the same name is the clips' owner — the shape of a
    // member's own Core in the real world.
    std::fs::write(
        dir.path().join("identity.json"),
        json!({
            "identity": "heldowner.macksie.local",
            "node_name": "lab-core",
            "display_name": "Held Owner",
        })
        .to_string(),
    )
    .expect("write identity");
    let owner_token = seed_member(dir.path(), "heldowner.macksie.local", now);
    let masked = seed_demoted_member(dir.path(), "heldmasked", now);
    let bystander = seed_member(dir.path(), "heldbystander", now);
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let node = core.token();
    let node = node.as_str();
    let owner = owner_token.as_str();

    // The owner's public clip (uploaded on the owner's own Core).
    let (status, clip) = call(
        &client,
        base,
        "POST",
        "/api/v1/ivy/videos",
        Some(node),
        Some(json!({
            "title": "owner clip", "description": "a lab clip", "format": "short",
            "duration_seconds": 10, "audience": "public", "rights_attested": true,
            "adult_content": false, "file_name": "clip.mp4",
            "file_base64": b64(&mp4("owner-clip-bytes-0123456")),
            "width": 720, "height": 1280,
        })),
    )
    .await;
    assert_eq!(status, 200, "upload: {clip}");
    assert_eq!(clip["author_identity"], "heldowner.macksie.local");
    let video_id = clip["video_id"].as_str().expect("video id").to_string();
    let comments_path = format!("/api/v1/ivy/videos/{video_id}/comments");
    let held_path = format!("/api/v1/ivy/videos/{video_id}/comments/held");

    // Two comments from the demoted member: both born held.
    let mut held_ids = Vec::new();
    for words in ["held words one", "held words two"] {
        let (status, comment) = call(
            &client,
            base,
            "POST",
            &comments_path,
            Some(&masked),
            Some(json!({ "body": words })),
        )
        .await;
        assert_eq!(status, 200, "comment: {comment}");
        assert_eq!(comment["held"], true, "born held: {comment}");
        held_ids.push(
            comment["comment_id"]
                .as_str()
                .expect("comment id")
                .to_string(),
        );
    }

    // Nobody but the author reads them in the ordinary list.
    let (status, list) = call(&client, base, "GET", &comments_path, Some(&bystander), None).await;
    assert_eq!(status, 200);
    assert_eq!(
        list.as_array().expect("list").len(),
        0,
        "held words hidden: {list}"
    );

    // The held list is the owner's alone: the author and a bystander
    // both get the answer a missing clip would give.
    for token in [&masked, &bystander] {
        let (status, _) = call(&client, base, "GET", &held_path, Some(token), None).await;
        assert_eq!(status, 404, "non-owner held list refuses");
    }
    let (status, held) = call(&client, base, "GET", &held_path, Some(owner), None).await;
    assert_eq!(status, 200, "owner held list: {held}");
    let held = held.as_array().expect("held array");
    assert_eq!(held.len(), 2);
    assert!(held.iter().all(|c| c["held"] == true));

    // A non-owner cannot place one either.
    let place_one = format!(
        "/api/v1/ivy/videos/{video_id}/comments/{}/place",
        held_ids[0]
    );
    let (status, _) = call(
        &client,
        base,
        "POST",
        &place_one,
        Some(&bystander),
        Some(json!({ "place": true })),
    )
    .await;
    assert_eq!(status, 404, "non-owner place refuses");

    // The owner refuses the first: it is gone from every list.
    let (status, refused) = call(
        &client,
        base,
        "POST",
        &place_one,
        Some(owner),
        Some(json!({ "place": false })),
    )
    .await;
    assert_eq!(status, 200, "owner refuses: {refused}");
    let (status, held) = call(&client, base, "GET", &held_path, Some(owner), None).await;
    assert_eq!(status, 200);
    assert_eq!(held.as_array().expect("held array").len(), 1);

    // The owner places the second: it stands for every reader.
    let place_two = format!(
        "/api/v1/ivy/videos/{video_id}/comments/{}/place",
        held_ids[1]
    );
    let (status, placed) = call(
        &client,
        base,
        "POST",
        &place_two,
        Some(owner),
        Some(json!({ "place": true })),
    )
    .await;
    assert_eq!(status, 200, "owner places: {placed}");
    assert_eq!(placed["held"], false);
    let (status, list) = call(&client, base, "GET", &comments_path, Some(&bystander), None).await;
    assert_eq!(status, 200);
    let list = list.as_array().expect("list");
    assert_eq!(list.len(), 1, "only the placed comment stands: {list:?}");
    assert_eq!(list[0]["comment_id"], held_ids[1]);

    // Placing a comment that no longer stands held answers 404.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &place_two,
        Some(owner),
        Some(json!({ "place": true })),
    )
    .await;
    assert_eq!(status, 404, "re-placing a standing comment 404s");
}

#[tokio::test]
async fn my_show_episodes_list_over_http() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let node = core.token();
    let node = node.as_str();

    // A Vault audio file to hang episodes on.
    let (status, file) = call(
        &client,
        base,
        "POST",
        "/api/v1/files",
        Some(node),
        Some(json!({
            "file_name": "ep.mp3",
            "content_type": "audio/mpeg",
            "visibility": "private",
            "content_base64": b64(b"ID3\x04\x00\x00\x00\x00\x00\x00\x00fake mp3 bytes"),
        })),
    )
    .await;
    assert_eq!(status, 200, "vault upload: {file}");
    let audio_id = file["file_id"].as_str().expect("file id").to_string();

    let (status, show) = call(
        &client,
        base,
        "POST",
        "/api/v1/harp/my-shows",
        Some(node),
        Some(json!({
            "title": "Lane C Show",
            "description": "A show made in the lab.",
            "author": "Knight",
        })),
    )
    .await;
    assert_eq!(status, 200, "create show: {show}");
    let show_id = show["show_id"].as_str().expect("show id").to_string();
    let episodes_path = format!("/api/v1/harp/my-shows/{show_id}/episodes");

    // No episodes yet: the list answers, empty.
    let (status, list) = call(&client, base, "GET", &episodes_path, Some(node), None).await;
    assert_eq!(status, 200, "empty episode list: {list}");
    assert_eq!(list.as_array().expect("episodes").len(), 0);

    for title in ["Episode One", "Episode Two"] {
        let (status, episode) = call(
            &client,
            base,
            "POST",
            &episodes_path,
            Some(node),
            Some(json!({
                "title": title,
                "description": "",
                "audio_file_id": audio_id,
                "duration_seconds": 60,
            })),
        )
        .await;
        assert_eq!(status, 200, "add episode: {episode}");
    }

    // The list the show face reads: both episodes, oldest first.
    let (status, list) = call(&client, base, "GET", &episodes_path, Some(node), None).await;
    assert_eq!(status, 200, "episode list: {list}");
    let episodes = list.as_array().expect("episodes");
    assert_eq!(episodes.len(), 2);
    assert_eq!(episodes[0]["title"], "Episode One");
    assert_eq!(episodes[1]["title"], "Episode Two");
    assert_eq!(episodes[0]["show_id"], show_id);

    // A show that does not exist answers 404.
    let (status, _) = call(
        &client,
        base,
        "GET",
        "/api/v1/harp/my-shows/no-such-show/episodes",
        Some(node),
        None,
    )
    .await;
    assert_eq!(status, 404, "missing show's episodes 404");
}
