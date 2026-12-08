//! Run #8 lane B: social notifications over HTTP — Ivy comments,
//! Ten Marks, likes, and follows; family friend requests and
//! completions; and marks on room lines. Lab accounts only
//! (invented names, temp homes); the live state is never touched.
//! Per producer: the owner hears exactly once, the actor hears
//! nothing, an uninvolved third member hears nothing, and a
//! repeat or no-change invocation does not duplicate.
//!
//! NOT wired, deliberately: board replies — boards are flat
//! (a board post carries no parent reference and there is no
//! reply road under /api/v1/boards), so there is no parent
//! author to notify. See the lane report.

use base64::Engine as _;
use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tempfile::TempDir;

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

/// The lab device key the wire kids activate with (throwaway).
const KEY1_SPKI: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEpCmClZQCisNDkdcKQbJYAEqJ/iYrxaLqaS6o39CFQCY6hWo7nnxsNLqy5D8yUF6cQojm5jLhM+5yiPxehaXWiw==";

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

async fn spawn_core(dir: &Path) -> RunningCore {
    let port = free_port().await;
    let config = json!({
        "listen_address": "127.0.0.1",
        "listen_port": port,
        "lan_enabled": false,
        "mesh_enabled": false,
    });
    std::fs::write(dir.join("core.json"), config.to_string()).expect("write core.json");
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

fn node_token(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("auth-token"))
        .expect("read the Core's auth token")
        .trim()
        .to_string()
}

/// Pin the node's identity before boot, so Ivy clips carry a
/// known author identity (clips are authored by the node).
fn seed_identity(dir: &Path, identity: &str) {
    let value = json!({
        "identity": identity,
        "node_name": "labnode",
        "display_name": "Lab Node",
    });
    std::fs::write(dir.join("identity.json"), value.to_string()).expect("write identity.json");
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

/// The caller's notifications of one kind, via the member road
/// (or, for the node token, the local road).
async fn notifications_of_kind(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    kind: &str,
) -> Vec<Value> {
    let (status, list) = call(
        client,
        base,
        "GET",
        "/api/v1/notifications",
        Some(token),
        None,
    )
    .await;
    assert_eq!(status, 200, "notifications list: {list}");
    list.as_array()
        .expect("notifications array")
        .iter()
        .filter(|entry| entry["kind"] == kind)
        .cloned()
        .collect()
}

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// A minimal whole MP4 (the http_ivy fixture shape).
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

async fn upload_public(client: &reqwest::Client, base: &str, node: &str, title: &str) -> Value {
    let (status, value) = call(
        client,
        base,
        "POST",
        "/api/v1/ivy/videos",
        Some(node),
        Some(json!({
            "title": title,
            "description": "a lab clip",
            "format": "short",
            "duration_seconds": 10,
            "audience": "public",
            "rights_attested": true,
            "adult_content": false,
            "file_name": "clip.mp4",
            "file_base64": b64(&mp4(title)),
            "width": 720,
            "height": 1280,
        })),
    )
    .await;
    assert_eq!(status, 200, "upload {title}: {value}");
    value
}

// ---------------------------------------------------------------------
// Ivy comments
// ---------------------------------------------------------------------

#[tokio::test]
async fn ivy_comment_notifies_the_video_owner_once() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    seed_identity(dir.path(), "vidowner.macksie.local");
    let fan = seed_founder(dir.path(), "fan1", now);
    let bystander = seed_invitee(dir.path(), "fan1", "bystander1", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let node = node_token(dir.path());

    let clip = upload_public(&client, base, &node, "commented clip").await;
    let video_id = clip["video_id"].as_str().expect("video id").to_string();
    assert_eq!(clip["author_identity"], "vidowner.macksie.local");
    let comments_path = format!("/api/v1/ivy/videos/{video_id}/comments");

    let (status, comment) = call(
        &client,
        base,
        "POST",
        &comments_path,
        Some(&fan),
        Some(json!({ "body": "nice clip, secret words" })),
    )
    .await;
    assert_eq!(status, 200, "comment: {comment}");
    let comment_id = comment["comment_id"]
        .as_str()
        .expect("comment id")
        .to_string();

    // The owner (the node's identity, read on the local road)
    // hears exactly once; the summary names the actor and never
    // carries the comment's words.
    let mine = notifications_of_kind(&client, base, &node, "comment").await;
    assert_eq!(mine.len(), 1, "{mine:?}");
    assert_eq!(mine[0]["owner"], "vidowner.macksie.local");
    assert_eq!(mine[0]["source_identity"], "fan1");
    assert_eq!(mine[0]["summary"], "fan1 commented on your video");
    assert!(
        !mine[0]["summary"]
            .as_str()
            .expect("summary")
            .contains("secret words")
    );
    assert_eq!(mine[0]["payload"]["video_id"], video_id);
    assert_eq!(mine[0]["payload"]["comment_id"], comment_id);

    // The actor and an uninvolved third member hear nothing.
    assert!(
        notifications_of_kind(&client, base, &fan, "comment")
            .await
            .is_empty()
    );
    assert!(
        notifications_of_kind(&client, base, &bystander, "comment")
            .await
            .is_empty()
    );

    // A second, distinct comment is a second event.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &comments_path,
        Some(&fan),
        Some(json!({ "body": "another one" })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        notifications_of_kind(&client, base, &node, "comment")
            .await
            .len(),
        2
    );
}

// ---------------------------------------------------------------------
// Ivy marks + likes (toggle semantics)
// ---------------------------------------------------------------------

#[tokio::test]
async fn ivy_mark_and_like_notify_the_owner_only_on_placement() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    seed_identity(dir.path(), "vidowner.macksie.local");
    let fan = seed_founder(dir.path(), "fan1", now);
    let other = seed_invitee(dir.path(), "fan1", "other1", now);
    let bystander = seed_invitee(dir.path(), "fan1", "bystander1", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let node = node_token(dir.path());

    let clip = upload_public(&client, base, &node, "marked clip").await;
    let video_id = clip["video_id"].as_str().expect("video id").to_string();
    let mark_path = format!("/api/v1/ivy/videos/{video_id}/mark");
    let like_path = format!("/api/v1/ivy/videos/{video_id}/like");

    // Placement notifies once, with the mark named in the payload.
    let (status, marked) = call(
        &client,
        base,
        "POST",
        &mark_path,
        Some(&fan),
        Some(json!({ "mark": "witness" })),
    )
    .await;
    assert_eq!(status, 200, "mark: {marked}");
    assert_eq!(marked["placed"], true);
    let marks = notifications_of_kind(&client, base, &node, "mark").await;
    assert_eq!(marks.len(), 1, "{marks:?}");
    assert_eq!(marks[0]["summary"], "fan1 gave your video a mark");
    assert_eq!(marks[0]["payload"]["video_id"], video_id);
    assert_eq!(marks[0]["payload"]["mark"], "witness");

    // Re-posting the same mark withdraws it (the toggle rule):
    // no second notification. Placing it a third time is the
    // same dedupe key: still no second notification.
    let (status, marked) = call(
        &client,
        base,
        "POST",
        &mark_path,
        Some(&fan),
        Some(json!({ "mark": "witness" })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(marked["placed"], false);
    let (status, marked) = call(
        &client,
        base,
        "POST",
        &mark_path,
        Some(&fan),
        Some(json!({ "mark": "witness" })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(marked["placed"], true);
    assert_eq!(
        notifications_of_kind(&client, base, &node, "mark")
            .await
            .len(),
        1
    );

    // A different member's placement is a different event.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &mark_path,
        Some(&other),
        Some(json!({ "mark": "witness" })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        notifications_of_kind(&client, base, &node, "mark")
            .await
            .len(),
        2
    );

    // A like is a Rise through the same toggle, under its own
    // kind: placement notifies once; the withdrawing second
    // like does not.
    let (status, liked) = call(&client, base, "POST", &like_path, Some(&fan), None).await;
    assert_eq!(status, 200, "like: {liked}");
    assert_eq!(liked["placed"], true);
    let likes = notifications_of_kind(&client, base, &node, "like").await;
    assert_eq!(likes.len(), 1, "{likes:?}");
    assert_eq!(likes[0]["summary"], "fan1 liked your video");
    assert_eq!(likes[0]["payload"]["video_id"], video_id);
    let (status, liked) = call(&client, base, "POST", &like_path, Some(&fan), None).await;
    assert_eq!(status, 200);
    assert_eq!(liked["placed"], false);
    assert_eq!(
        notifications_of_kind(&client, base, &node, "like")
            .await
            .len(),
        1
    );

    // Neither actor nor bystander holds any of these.
    for token in [&fan, &other, &bystander] {
        assert!(
            notifications_of_kind(&client, base, token, "mark")
                .await
                .is_empty()
        );
        assert!(
            notifications_of_kind(&client, base, token, "like")
                .await
                .is_empty()
        );
    }
}

// ---------------------------------------------------------------------
// Ivy follows
// ---------------------------------------------------------------------

#[tokio::test]
async fn ivy_follow_notifies_the_creator_and_refollow_notifies_again() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let maker = seed_founder(dir.path(), "maker1", now);
    let fan = seed_invitee(dir.path(), "maker1", "fan1", now);
    let bystander = seed_invitee(dir.path(), "maker1", "bystander1", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    let (status, follows) = call(
        &client,
        base,
        "POST",
        "/api/v1/ivy/follows",
        Some(&fan),
        Some(json!({ "creator": "maker1" })),
    )
    .await;
    assert_eq!(status, 200, "follow: {follows}");
    let mine = notifications_of_kind(&client, base, &maker, "follow").await;
    assert_eq!(mine.len(), 1, "{mine:?}");
    assert_eq!(mine[0]["summary"], "fan1 follows you now");
    assert_eq!(mine[0]["source_identity"], "fan1");
    assert_eq!(mine[0]["payload"]["creator"], "maker1");
    assert_eq!(mine[0]["payload"]["follower"], "fan1");

    // A repeat follow changes nothing in the store: no duplicate.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/ivy/follows",
        Some(&fan),
        Some(json!({ "creator": "maker1" })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        notifications_of_kind(&client, base, &maker, "follow")
            .await
            .len(),
        1
    );

    // The actor and a bystander hear nothing.
    assert!(
        notifications_of_kind(&client, base, &fan, "follow")
            .await
            .is_empty()
    );
    assert!(
        notifications_of_kind(&client, base, &bystander, "follow")
            .await
            .is_empty()
    );

    // Unfollow notifies no one; a re-follow after it is a new
    // follow record and notifies again.
    let (status, _) = call(
        &client,
        base,
        "DELETE",
        "/api/v1/ivy/follows/maker1",
        Some(&fan),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        notifications_of_kind(&client, base, &maker, "follow")
            .await
            .len(),
        1
    );
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/ivy/follows",
        Some(&fan),
        Some(json!({ "creator": "maker1" })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        notifications_of_kind(&client, base, &maker, "follow")
            .await
            .len(),
        2
    );
}

// ---------------------------------------------------------------------
// Family friends
// ---------------------------------------------------------------------

async fn bring_in(
    client: &reqwest::Client,
    base: &str,
    parent_token: &str,
    child: &str,
    birth_year: u32,
) -> String {
    let (status, brought) = call(
        client,
        base,
        "POST",
        "/api/v1/accounts/family/bring-in",
        Some(parent_token),
        Some(json!({ "child_name": child, "birth_year": birth_year, "attestation": true })),
    )
    .await;
    assert_eq!(status, 200, "bring-in {child}: {brought}");
    let code = brought["code"].as_str().expect("kid code").to_string();
    let (status, begun) = call(
        client,
        base,
        "POST",
        "/api/v1/accounts/activate",
        None,
        Some(json!({ "username": child, "code": code })),
    )
    .await;
    assert_eq!(status, 200, "kid activate {child}: {begun}");
    let ticket = begun["ticket"].as_str().expect("ticket").to_string();
    let (status, completed) = call(
        client,
        base,
        "POST",
        "/api/v1/accounts/activate/complete",
        None,
        Some(json!({
            "ticket": ticket,
            "password": "correct horse battery",
            "backup_email": format!("{child}@example.com"),
            "device_pubkey": KEY1_SPKI,
        })),
    )
    .await;
    assert_eq!(status, 200, "kid complete {child}: {completed}");
    completed["access_token"]
        .as_str()
        .expect("kid access token")
        .to_string()
}

#[tokio::test]
async fn friend_request_and_completed_acceptance_notify_the_kids() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let parenta = seed_founder(dir.path(), "parenta", now);
    let parentb = seed_invitee(dir.path(), "parenta", "parentb", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let kida = bring_in(&client, base, &parenta, "kida", 2019).await;
    let kidb = bring_in(&client, base, &parentb, "kidb", 2020).await;

    // The ask: the asked kid hears once, in the road's words.
    let (status, connection) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/friends/request",
        Some(&kida),
        Some(json!({ "other": "kidb" })),
    )
    .await;
    assert_eq!(status, 200, "request: {connection}");
    let connection_id = connection["id"]
        .as_str()
        .expect("connection id")
        .to_string();
    let asked = notifications_of_kind(&client, base, &kidb, "friend_request").await;
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0]["summary"], "kida asked to be friends");
    assert_eq!(asked[0]["payload"]["from"], "kida");
    // The asker and an uninvolved member hear nothing.
    assert!(
        notifications_of_kind(&client, base, &kida, "friend_request")
            .await
            .is_empty()
    );
    assert!(
        notifications_of_kind(&client, base, &parentb, "friend_request")
            .await
            .is_empty()
    );

    // A repeat ask is refused by the store: no duplicate.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/friends/request",
        Some(&kida),
        Some(json!({ "other": "kidb" })),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(
        notifications_of_kind(&client, base, &kidb, "friend_request")
            .await
            .len(),
        1
    );

    // One side's parental yes is not yet a friendship: the
    // requester hears nothing yet.
    let (status, connection) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/friends/approve",
        Some(&parenta),
        Some(json!({ "id": connection_id })),
    )
    .await;
    assert_eq!(status, 200, "approve a: {connection}");
    assert_eq!(connection["state"], "pending");
    assert!(
        notifications_of_kind(&client, base, &kida, "friend_accepted")
            .await
            .is_empty()
    );

    // The other side's yes completes it: the original requester
    // hears exactly once, naming the completing parent.
    let (status, connection) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/friends/approve",
        Some(&parentb),
        Some(json!({ "id": connection_id })),
    )
    .await;
    assert_eq!(status, 200, "approve b: {connection}");
    assert_eq!(connection["state"], "friends");
    let accepted = notifications_of_kind(&client, base, &kida, "friend_accepted").await;
    assert_eq!(accepted.len(), 1, "{accepted:?}");
    assert_eq!(
        accepted[0]["summary"],
        "parentb accepted your friend request"
    );
    assert_eq!(accepted[0]["payload"]["from"], "parentb");
    // The asked kid and the approving parent hold no such entry.
    assert!(
        notifications_of_kind(&client, base, &kidb, "friend_accepted")
            .await
            .is_empty()
    );
    assert!(
        notifications_of_kind(&client, base, &parentb, "friend_accepted")
            .await
            .is_empty()
    );

    // Approving a standing friendship is refused: no duplicate.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/family/friends/approve",
        Some(&parentb),
        Some(json!({ "id": connection_id })),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(
        notifications_of_kind(&client, base, &kida, "friend_accepted")
            .await
            .len(),
        1
    );
}

// ---------------------------------------------------------------------
// Room line marks
// ---------------------------------------------------------------------

/// Found the lab boards the way the door does (the http_rooms
/// pattern, renamed for this suite): the host plants three
/// seeds for the guest, the guest answers, and the completion
/// founds the gift boards with the host as founder.
async fn found_board(
    client: &reqwest::Client,
    base: &str,
    host: &str,
    guest: &str,
    guest_name: &str,
) -> String {
    let (status, planted) = call(
        client,
        base,
        "POST",
        "/api/v1/seeds/plant",
        Some(host),
        Some(json!({
            "invitee": guest_name,
            "seeds": [
                {"gift": "time", "declaration": "My hours.", "question": "And yours?"},
                {"gift": "talent", "declaration": "My hands.", "question": "And yours?"},
                {"gift": "treasure", "declaration": "My shelf.", "question": "And yours?"}
            ]
        })),
    )
    .await;
    assert_eq!(status, 200, "plant: {planted}");
    let (status, pending) = call(
        client,
        base,
        "GET",
        "/api/v1/seeds/pending",
        Some(guest),
        None,
    )
    .await;
    assert_eq!(status, 200, "pending: {pending}");
    let seeds = pending["seeds"].as_array().expect("seeds").clone();
    assert_eq!(seeds.len(), 3);
    for seed in &seeds {
        let seed_id = seed["seed_id"].as_str().expect("seed id");
        let (status, answered) = call(
            client,
            base,
            "POST",
            &format!("/api/v1/seeds/{seed_id}/answer"),
            Some(guest),
            Some(json!({"kind": "text", "body": "Gladly."})),
        )
        .await;
        assert_eq!(status, 200, "answer: {answered}");
    }
    let (status, boards) = call(client, base, "GET", "/api/v1/boards", Some(host), None).await;
    assert_eq!(status, 200, "boards: {boards}");
    let boards = boards["boards"].as_array().expect("boards").clone();
    assert_eq!(boards.len(), 3);
    boards[0]["topic_id"]
        .as_str()
        .expect("topic id")
        .to_string()
}

#[tokio::test]
async fn room_mark_notifies_the_line_author_only_on_placement() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let host = seed_founder(dir.path(), "roomhost", now);
    let guest = seed_invitee(dir.path(), "roomhost", "roomguest", now);
    let third = seed_invitee(dir.path(), "roomhost", "roomthird", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let topic = found_board(&client, base, &host, &guest, "roomguest").await;
    let room = format!("/api/v1/rooms/{topic}");

    let (status, opened) = call(
        &client,
        base,
        "POST",
        &format!("{room}/open"),
        Some(&host),
        Some(json!({"door": "public"})),
    )
    .await;
    assert_eq!(status, 200, "open: {opened}");
    for token in [&host, &guest, &third] {
        let (status, joined) = call(
            &client,
            base,
            "POST",
            &format!("{room}/join"),
            Some(token),
            Some(json!({})),
        )
        .await;
        assert_eq!(status, 200, "join: {joined}");
    }

    // The host speaks a line; the guest marks it.
    let (status, line) = call(
        &client,
        base,
        "POST",
        &format!("{room}/posts"),
        Some(&host),
        Some(json!({"body": "a line worth marking, secret words"})),
    )
    .await;
    assert_eq!(status, 200, "post: {line}");
    let message_id = line["id"].as_u64().expect("message id");
    let (status, marked) = call(
        &client,
        base,
        "POST",
        &format!("{room}/marks"),
        Some(&guest),
        Some(json!({"message_id": message_id, "mark": "rise"})),
    )
    .await;
    assert_eq!(status, 200, "mark: {marked}");
    assert_eq!(marked["placed"], true);
    let marks = notifications_of_kind(&client, base, &host, "mark").await;
    assert_eq!(marks.len(), 1, "{marks:?}");
    assert_eq!(marks[0]["summary"], "roomguest gave your message a mark");
    assert!(
        !marks[0]["summary"]
            .as_str()
            .expect("summary")
            .contains("secret words")
    );
    assert_eq!(marks[0]["payload"]["topic_id"], topic);
    assert_eq!(marks[0]["payload"]["message_id"], message_id);
    assert_eq!(marks[0]["payload"]["mark"], "rise");

    // Lift and re-place: no second notification (toggle +
    // dedupe). A third member's placement is a new event.
    for expected in [false, true] {
        let (status, marked) = call(
            &client,
            base,
            "POST",
            &format!("{room}/marks"),
            Some(&guest),
            Some(json!({"message_id": message_id, "mark": "rise"})),
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(marked["placed"], expected);
    }
    assert_eq!(
        notifications_of_kind(&client, base, &host, "mark")
            .await
            .len(),
        1
    );
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("{room}/marks"),
        Some(&third),
        Some(json!({"message_id": message_id, "mark": "rise"})),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        notifications_of_kind(&client, base, &host, "mark")
            .await
            .len(),
        2
    );

    // A mark on your own line notifies no one: the guest posts
    // and marks their own line, and holds no mark notification.
    let (status, own_line) = call(
        &client,
        base,
        "POST",
        &format!("{room}/posts"),
        Some(&guest),
        Some(json!({"body": "my own line"})),
    )
    .await;
    assert_eq!(status, 200, "own post: {own_line}");
    let own_id = own_line["id"].as_u64().expect("own message id");
    let (status, marked) = call(
        &client,
        base,
        "POST",
        &format!("{room}/marks"),
        Some(&guest),
        Some(json!({"message_id": own_id, "mark": "rise"})),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(marked["placed"], true);
    assert!(
        notifications_of_kind(&client, base, &guest, "mark")
            .await
            .is_empty()
    );
    assert!(
        notifications_of_kind(&client, base, &third, "mark")
            .await
            .is_empty()
    );
}
