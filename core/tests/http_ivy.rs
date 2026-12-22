//! IVY AS A COMMONS SHORT-VIDEO PLATFORM over HTTP (Run #3,
//! 2026-12-03): a real Core, lab accounts only, and synthetic dummy
//! clips — proving the Latest and Following feeds (newest first,
//! cursor-paginated, no ranking), comments, a like as a Ten-Marks
//! Rise, follows, the publish road, cover frames, and byte-range
//! streaming including the next-clip preload pattern (a range read of
//! the following clip's head). The production state is never touched:
//! everything runs in a tempdir, seeded before boot.

use base64::Engine as _;
use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs()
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

fn node_token(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("auth-token"))
        .expect("read the Core's auth token")
        .trim()
        .to_string()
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
    let value = serde_json::from_str(&text).unwrap_or(Value::Null);
    (status, value)
}

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// A minimal whole MP4 — ftyp, a timeless moov, and an mdat
/// carrying `tag` — because the Ivy door strips real containers
/// now (library §1b), and lab clips must be real containers.
/// A diary-free fixture rests byte-identical, so the stream
/// assertions below still read the very bytes that went up.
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

/// Upload one public clip through the owner's local road. The Core's
/// own identity is the author — the node's clips, as Ivy has always
/// worked — with distinct bytes and a distinct title per clip.
async fn upload_public(client: &reqwest::Client, base: &str, node: &str, title: &str, payload: &[u8]) -> Value {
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
            "file_base64": b64(payload),
            "width": 720,
            "height": 1280,
        })),
    )
    .await;
    assert_eq!(status, 200, "upload {title}: {value}");
    value
}

#[tokio::test]
async fn ivy_feeds_comments_marks_follows_and_ranges_over_http() {
    let dir = tempfile::tempdir().expect("tempdir");
    let now = now_unix();
    let fan = seed_member(dir.path(), "ivyfan", now);
    let other = seed_member(dir.path(), "ivyother", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let node = node_token(dir.path());

    // Three public clips from the node's creator, plus one private.
    let first_bytes = mp4("clip-one-bytes-0123456789");
    let second_bytes = mp4("clip-two-bytes-0123456789");
    let first = upload_public(&client, base, &node, "first", &first_bytes).await;
    let second = upload_public(&client, base, &node, "second", &second_bytes).await;
    let third = upload_public(&client, base, &node, "third", &mp4("clip-three-bytes-0123456")).await;
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/ivy/videos",
        Some(&node),
        Some(json!({
            "title": "secret", "description": "private", "format": "short",
            "duration_seconds": 5, "audience": "private", "rights_attested": false,
            "adult_content": false, "file_name": "s.mp4", "file_base64": b64(&mp4("secret")),
        })),
    )
    .await;
    assert_eq!(status, 200);

    // The creator identity is the node's own; read it off a clip.
    let creator = first["author_identity"].as_str().expect("author").to_string();
    let first_id = first["video_id"].as_str().expect("first id").to_string();
    let second_id = second["video_id"].as_str().expect("second id").to_string();
    assert_eq!(second["width"], 720);
    assert_eq!(second["height"], 1280);

    // Latest: newest first, all three public clips, private absent.
    let (status, feed) = call(&client, base, "GET", "/api/v1/ivy/feed/latest?limit=2", None, None).await;
    assert_eq!(status, 200);
    let items = feed["items"].as_array().expect("items");
    assert_eq!(items.len(), 2);
    let cursor = feed["next_cursor"].as_str().expect("cursor").to_string();
    let (status, feed2) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/ivy/feed/latest?limit=2&cursor={cursor}"),
        None,
        None,
    )
    .await;
    assert_eq!(status, 200);
    let items2 = feed2["items"].as_array().expect("items page 2");
    assert_eq!(items2.len(), 1);
    assert!(feed2["next_cursor"].is_null());
    // Across both pages: exactly the three public clips, each once,
    // in the feed's total order (created-at, then video id, newest
    // first) — uploads inside one second tie-break by id by design.
    let walked: Vec<&Value> = items.iter().chain(items2.iter()).collect();
    let mut walked_ids: Vec<&str> = walked.iter().map(|item| item["video_id"].as_str().expect("id")).collect();
    let mut expected_ids: Vec<&str> = vec![
        first["video_id"].as_str().expect("id"),
        second["video_id"].as_str().expect("id"),
        third["video_id"].as_str().expect("id"),
    ];
    walked_ids.sort();
    expected_ids.sort();
    assert_eq!(walked_ids, expected_ids, "pages cover each clip exactly once");
    let mut ordered = walked.clone();
    ordered.sort_by(|a, b| {
        b["created_at_unix"].as_u64().cmp(&a["created_at_unix"].as_u64())
            .then_with(|| b["video_id"].as_str().cmp(&a["video_id"].as_str()))
    });
    assert_eq!(walked, ordered, "the walk stands in the feed's total order");

    // Following: empty until the fan follows the creator, then the
    // same newest-first river of exactly that creator's clips.
    let (status, feed) = call(&client, base, "GET", "/api/v1/ivy/feed/following", Some(&fan), None).await;
    assert_eq!(status, 200);
    assert_eq!(feed["items"].as_array().expect("items").len(), 0);
    let (status, follows) = call(
        &client,
        base,
        "POST",
        "/api/v1/ivy/follows",
        Some(&fan),
        Some(json!({ "creator": creator })),
    )
    .await;
    assert_eq!(status, 200, "follow: {follows}");
    assert_eq!(follows["follows"].as_array().expect("follows").len(), 1);
    let (status, feed) = call(&client, base, "GET", "/api/v1/ivy/feed/following", Some(&fan), None).await;
    assert_eq!(status, 200);
    assert_eq!(feed["items"].as_array().expect("items").len(), 3);
    // No token, no Following feed.
    let (status, _) = call(&client, base, "GET", "/api/v1/ivy/feed/following", None, None).await;
    assert_eq!(status, 401);

    // Creator page: the creator's clips plus the follower count.
    let (status, page) = call(&client, base, "GET", &format!("/api/v1/ivy/creators/{creator}"), None, None).await;
    assert_eq!(status, 200);
    assert_eq!(page["follower_count"], 1);
    assert_eq!(page["items"].as_array().expect("items").len(), 3);

    // A like is a Rise mark: two members' likes count two, and the
    // same member liking again withdraws theirs (the marks' rule).
    let like_path = format!("/api/v1/ivy/videos/{first_id}/like");
    let (status, liked) = call(&client, base, "POST", &like_path, Some(&fan), None).await;
    assert_eq!(status, 200, "like: {liked}");
    assert_eq!(liked["placed"], true);
    assert_eq!(liked["counts"]["rise"], 1);
    let (status, liked) = call(&client, base, "POST", &like_path, Some(&other), None).await;
    assert_eq!(status, 200);
    assert_eq!(liked["counts"]["rise"], 2);
    let (status, liked) = call(&client, base, "POST", &like_path, Some(&fan), None).await;
    assert_eq!(status, 200);
    assert_eq!(liked["placed"], false);
    assert_eq!(liked["counts"]["rise"], 1);
    // The generic mark road speaks the same counts.
    let (status, marked) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/ivy/videos/{first_id}/mark"),
        Some(&fan),
        Some(json!({ "mark": "witness" })),
    )
    .await;
    assert_eq!(status, 200, "mark: {marked}");
    assert_eq!(marked["counts"]["witness"], 1);
    // A word that is not one of the Ten Marks is refused plainly.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/ivy/videos/{first_id}/mark"),
        Some(&fan),
        Some(json!({ "mark": "heart" })),
    )
    .await;
    assert_eq!(status, 400);

    // Comments: speak, reply, read back in spoken order.
    let comments_path = format!("/api/v1/ivy/videos/{second_id}/comments");
    let (status, comment) = call(
        &client,
        base,
        "POST",
        &comments_path,
        Some(&fan),
        Some(json!({ "body": "nice clip" })),
    )
    .await;
    assert_eq!(status, 200, "comment: {comment}");
    assert_eq!(comment["author_identity"], "ivyfan");
    let (status, reply) = call(
        &client,
        base,
        "POST",
        &comments_path,
        Some(&other),
        Some(json!({ "body": "agreed", "parent_comment_id": comment["comment_id"] })),
    )
    .await;
    assert_eq!(status, 200, "reply: {reply}");
    let (status, comments) = call(&client, base, "GET", &comments_path, None, None).await;
    assert_eq!(status, 200);
    let comments = comments.as_array().expect("comments");
    assert_eq!(comments.len(), 2);
    assert_eq!(comments[0]["body"], "nice clip");
    assert_eq!(comments[1]["body"], "agreed");
    // Speaking without a session is refused.
    let (status, _) = call(&client, base, "POST", &comments_path, None, Some(json!({ "body": "anon" }))).await;
    assert_eq!(status, 401);

    // Streaming: the whole clip, a middle range, a suffix range (the
    // next-clip preload shape: ask the following clip for its head),
    // and an unsatisfiable range.
    let stream_path = format!("/api/v1/ivy/public/videos/{first_id}/stream");
    let response = client.get(format!("{base}{stream_path}")).bearer_auth(&node).send().await.expect("stream");
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["accept-ranges"], "bytes");
    assert_eq!(response.bytes().await.expect("bytes"), &first_bytes[..]);

    let response = client
        .get(format!("{base}{stream_path}"))
        .bearer_auth(&node)
        .header("Range", "bytes=5-9")
        .send()
        .await
        .expect("range");
    assert_eq!(response.status(), 206);
    assert_eq!(
        response.headers()["content-range"],
        format!("bytes 5-9/{}", first_bytes.len())
    );
    assert_eq!(response.bytes().await.expect("range bytes"), &first_bytes[5..10]);

    // Preload-shaped: the NEXT clip in the feed, head bytes only.
    let next_stream = format!("/api/v1/ivy/public/videos/{second_id}/stream");
    let response = client
        .get(format!("{base}{next_stream}"))
        .bearer_auth(&node)
        .header("Range", "bytes=0-3")
        .send()
        .await
        .expect("preload");
    assert_eq!(response.status(), 206);
    assert_eq!(response.bytes().await.expect("head bytes"), &second_bytes[0..4]);

    let response = client
        .get(format!("{base}{stream_path}"))
        .bearer_auth(&node)
        .header("Range", "bytes=999-1000")
        .send()
        .await
        .expect("bad range");
    assert_eq!(response.status(), 416);
}

#[tokio::test]
async fn ivy_publish_and_cover_over_http() {
    let dir = tempfile::tempdir().expect("tempdir");
    let now = now_unix();
    let member = seed_member(dir.path(), "ivycreator", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let node = node_token(dir.path());

    // A private draft with a cover frame (a plain PNG header passes
    // the strip untouched in shape; the strip's own pins live in the
    // library and ivy store tests).
    let png: Vec<u8> = {
        let mut v = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
        // IHDR chunk: length 13, type, 13 bytes data, CRC.
        v.extend_from_slice(&[0, 0, 0, 13]);
        v.extend_from_slice(b"IHDR");
        v.extend_from_slice(&[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]);
        v.extend_from_slice(&[0, 0, 0, 0]);
        // A tEXt chunk the strip must remove.
        v.extend_from_slice(&[0, 0, 0, 6]);
        v.extend_from_slice(b"tEXt");
        v.extend_from_slice(b"k\0GPS!");
        v.extend_from_slice(&[0, 0, 0, 0]);
        v.extend_from_slice(&[0, 0, 0, 0]);
        v.extend_from_slice(b"IEND");
        v.extend_from_slice(&[0, 0, 0, 0]);
        v
    };
    let (status, draft) = call(
        &client,
        base,
        "POST",
        "/api/v1/ivy/videos",
        Some(&node),
        Some(json!({
            "title": "draft", "description": "not yet public", "format": "short",
            "duration_seconds": 8, "audience": "private", "rights_attested": false,
            "adult_content": false, "file_name": "d.mp4", "file_base64": b64(&mp4("draft bytes")),
            "width": 720, "height": 1280,
            "cover_base64": b64(&png), "cover_file_name": "frame.png",
        })),
    )
    .await;
    assert_eq!(status, 200, "draft upload: {draft}");
    let video_id = draft["video_id"].as_str().expect("id").to_string();
    assert!(draft["cover_file_name"].as_str().is_some());

    // Not in the feed, cover not public, until the creator publishes.
    let (status, feed) = call(&client, base, "GET", "/api/v1/ivy/feed/latest", None, None).await;
    assert_eq!(status, 200);
    assert_eq!(feed["items"].as_array().expect("items").len(), 0);
    let response = client
        .get(format!("{base}/api/v1/ivy/videos/{video_id}/cover"))
        .bearer_auth(&node)
        .send()
        .await
        .expect("cover before publish");
    assert_eq!(response.status(), 404);

    // Publishing without the rights word is refused; with it, it stands.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/ivy/videos/{video_id}/publish"),
        Some(&member),
        Some(json!({ "rights_attested": false })),
    )
    .await;
    assert_eq!(status, 400);
    let (status, published) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/ivy/videos/{video_id}/publish"),
        Some(&member),
        Some(json!({ "rights_attested": true })),
    )
    .await;
    assert_eq!(status, 200, "publish: {published}");
    assert_eq!(published["audience"], "public");
    assert_eq!(published["held"], false);

    let (status, feed) = call(&client, base, "GET", "/api/v1/ivy/feed/latest", None, None).await;
    assert_eq!(status, 200);
    assert_eq!(feed["items"].as_array().expect("items").len(), 1);

    // The cover now serves — with the tEXt (metadata) chunk stripped.
    let response = client
        .get(format!("{base}/api/v1/ivy/videos/{video_id}/cover"))
        .bearer_auth(&node)
        .send()
        .await
        .expect("cover after publish");
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["content-type"], "image/png");
    let cover = response.bytes().await.expect("cover bytes");
    assert!(!cover.windows(4).any(|w| w == b"tEXt"), "cover metadata stripped");
    assert!(cover.len() < png.len());
}

/// Run 21 (2026-12-22): feature films fit. One clip larger than the
/// old 64 MiB Ivy cap AND the server-wide 70 MiB body limit rides the
/// loader's road (create, then a member's publish), as a 97-minute
/// "long" film. The Watch feed's <video> element then plays it through
/// the public stream road with no token at all, whole and by range,
/// while the owner's roads still ask for the token.
#[tokio::test]
async fn ivy_feature_film_uploads_publishes_and_plays_without_a_token() {
    let dir = tempfile::tempdir().expect("tempdir");
    let now = now_unix();
    let member = seed_member(dir.path(), "ivyfilms", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let node = node_token(dir.path());

    // 72 MiB of mdat: over 64 MiB and over the 70 MiB outer limit.
    let filler: String = (0..72 * 1024 * 1024)
        .map(|i| char::from(b'a' + (i % 26) as u8))
        .collect();
    let film = mp4(&filler);
    drop(filler);
    assert!(film.len() > 70 * 1024 * 1024);

    let create = |duration: u64, audience: &str| {
        json!({
            "title": "Night of the Living Dead (1968)",
            "description": "Source: Internet Archive. Licence: Public domain.",
            "format": "long", "duration_seconds": duration,
            "audience": audience, "rights_attested": false, "adult_content": false,
            "file_name": "night-of-the-living-dead.mp4", "file_base64": b64(&film),
        })
    };

    // Longer than the 4-hour "long" bound is still refused, in words.
    let (status, refused) = call(
        &client,
        base,
        "POST",
        "/api/v1/ivy/videos",
        Some(&node),
        Some(create(4 * 60 * 60 + 1, "private")),
    )
    .await;
    assert_eq!(status, 400, "over 4 hours: {refused}");

    let (status, draft) = call(
        &client,
        base,
        "POST",
        "/api/v1/ivy/videos",
        Some(&node),
        Some(create(5796, "private")),
    )
    .await;
    assert_eq!(status, 200, "feature upload: {draft}");
    assert_eq!(draft["file_size_bytes"].as_u64(), Some(film.len() as u64));
    let video_id = draft["video_id"].as_str().expect("id").to_string();
    let public_stream = format!("{base}/api/v1/ivy/public/videos/{video_id}/stream");

    // A private draft does not play on the public road.
    let response = client
        .get(&public_stream)
        .send()
        .await
        .expect("draft stream");
    assert_eq!(response.status(), 404);

    let (status, published) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/ivy/videos/{video_id}/publish"),
        Some(&member),
        Some(json!({ "rights_attested": true })),
    )
    .await;
    assert_eq!(status, 200, "publish: {published}");

    let (status, feed) = call(&client, base, "GET", "/api/v1/ivy/feed/latest", None, None).await;
    assert_eq!(status, 200);
    assert_eq!(feed["items"][0]["video_id"], video_id.as_str());

    // The player's first ask (a head range) and a seek near the end,
    // with no Authorization header, as a <video> element sends them.
    let response = client
        .get(&public_stream)
        .header("Range", "bytes=0-262143")
        .send()
        .await
        .expect("head range");
    assert_eq!(response.status(), 206);
    assert_eq!(
        response.headers()["content-range"],
        format!("bytes 0-262143/{}", film.len()).as_str()
    );
    assert_eq!(&response.bytes().await.expect("head")[..], &film[..262_144]);
    let seek = film.len() - 1000;
    let response = client
        .get(&public_stream)
        .header("Range", format!("bytes={seek}-"))
        .send()
        .await
        .expect("seek range");
    assert_eq!(response.status(), 206);
    assert_eq!(&response.bytes().await.expect("tail")[..], &film[seek..]);
    let response = client.get(&public_stream).send().await.expect("whole");
    assert_eq!(response.status(), 200);
    assert_eq!(response.content_length(), Some(film.len() as u64));
    assert_eq!(&response.bytes().await.expect("whole bytes")[..], &film[..]);

    // The owner's roads still want the token.
    let response = client
        .get(format!("{base}/api/v1/ivy/videos/{video_id}/stream"))
        .send()
        .await
        .expect("owner stream");
    assert_eq!(response.status(), 401);
    let response = client
        .delete(format!("{base}/api/v1/ivy/videos/{video_id}"))
        .send()
        .await
        .expect("delete without token");
    assert_eq!(response.status(), 401);
    // A cover ask with no cover is a plain 404, not a 401.
    let response = client
        .get(format!("{base}/api/v1/ivy/videos/{video_id}/cover"))
        .send()
        .await
        .expect("cover");
    assert_eq!(response.status(), 404);
}
