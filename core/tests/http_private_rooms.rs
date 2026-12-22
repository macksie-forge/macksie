//! Private rooms over HTTP (2026-12-19): Notes, Passwords and Texts each
//! belong to one member. Another member's session reaches none of it; a
//! vault's unlock token is useless in anyone else's hands; the Telnyx
//! webhook believes nothing unsigned; the Score board is open to all.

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

async fn free_port() -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let port = listener.local_addr().expect("address").port();
    drop(listener);
    port
}

async fn spawn_core(dir: &Path) -> (String, macksie_core::CoreHandle) {
    let port = free_port().await;
    let config = json!({ "listen_address": "127.0.0.1", "listen_port": port, "lan_enabled": false, "mesh_enabled": false });
    std::fs::write(dir.join("core.json"), config.to_string()).expect("write core.json");
    let handle = macksie_core::start(Some(dir.to_path_buf()), "linux-desktop")
        .await
        .expect("start Core");
    let url = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    loop {
        if let Ok(r) = client.get(format!("{url}/health")).send().await
            && r.status() == 200
        {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the Core never woke");
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    (url, handle)
}

fn member(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed");
    store.mark_founding(name, now).expect("founding");
    let code = store.issue_code(name, now).expect("code");
    let ticket = store.begin_activation(name, &code, now).expect("begin");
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
        .expect("activate")
        .access_token
}

async fn call(
    c: &reqwest::Client,
    base: &str,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (u16, Value) {
    let mut r = match method {
        "GET" => c.get(format!("{base}{path}")),
        "PUT" => c.put(format!("{base}{path}")),
        "DELETE" => c.delete(format!("{base}{path}")),
        _ => c.post(format!("{base}{path}")),
    };
    if let Some(t) = token {
        r = r.bearer_auth(t);
    }
    if let Some(b) = body {
        r = r.json(&b);
    }
    let response = r.send().await.expect("request");
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

fn b64(bytes: &[u8]) -> String {
    base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes)
}

/// A minimal whole MP4 (ftyp, moov, mdat), as the Ivy door requires.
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

fn setup(proof: &str) -> Value {
    json!({
        "kdf": { "algorithm": "argon2id", "memory_kib": 65536, "iterations": 3, "parallelism": 1, "salt": "c2FsdHNhbHRzYWx0c2FsdA==" },
        "proof": proof.repeat(64),
        "wrapped_by_master": "d3JhcHBlZA==",
        "wrapped_by_recovery": "d3JhcHBlZDI=",
        "recovery_proof": "r".repeat(64),
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn notes_passwords_and_texts_belong_to_their_member_alone() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let ann = member(dir.path(), "ann", now);
    let bob = member(dir.path(), "bob", now);
    let (url, _handle) = spawn_core(dir.path()).await;
    let c = reqwest::Client::new();

    // Notes: Ann's note is Ann's.
    let (s, made) = call(
        &c,
        &url,
        "POST",
        "/api/v1/notes",
        Some(&ann),
        Some(json!({ "title": "Ann's secret plan" })),
    )
    .await;
    assert_eq!(s, 200, "{made}");
    let id = made["note"]["id"].as_str().expect("id").to_string();
    let (_, bobs) = call(&c, &url, "GET", "/api/v1/notes", Some(&bob), None).await;
    assert_eq!(
        bobs["notes"].as_array().map(Vec::len),
        Some(0),
        "Bob sees none of Ann's notes"
    );
    let (s, _) = call(
        &c,
        &url,
        "PUT",
        &format!("/api/v1/notes/{id}"),
        Some(&bob),
        Some(json!({ "title": "mine now" })),
    )
    .await;
    assert_eq!(s, 404, "Bob cannot change Ann's note");
    let (s, _) = call(
        &c,
        &url,
        "DELETE",
        &format!("/api/v1/notes/{id}"),
        Some(&bob),
        None,
    )
    .await;
    assert_eq!(s, 404);
    let (s, _) = call(&c, &url, "GET", "/api/v1/notes", None, None).await;
    assert_eq!(s, 401, "no session, no notes");

    // Office: Ann's doc is Ann's until she shares it.
    let (s, made) = call(
        &c,
        &url,
        "POST",
        "/api/v1/office",
        Some(&ann),
        Some(json!({ "kind": "doc", "title": "Budget", "body": "<p>hi</p>" })),
    )
    .await;
    assert_eq!(s, 200, "{made}");
    let doc = made["paper"]["id"].as_str().expect("id").to_string();
    let (s, _) = call(
        &c,
        &url,
        "GET",
        &format!("/api/v1/office/{doc}"),
        Some(&bob),
        None,
    )
    .await;
    assert_eq!(s, 404, "Bob cannot open Ann's doc");
    let (s, _) = call(
        &c,
        &url,
        "POST",
        &format!("/api/v1/office/{doc}/share"),
        Some(&ann),
        Some(json!({ "with": "bob", "level": "read" })),
    )
    .await;
    assert_eq!(s, 200);
    let (s, opened) = call(
        &c,
        &url,
        "GET",
        &format!("/api/v1/office/{doc}"),
        Some(&bob),
        None,
    )
    .await;
    assert_eq!((s, opened["body"].as_str()), (200, Some("<p>hi</p>")));
    let (s, _) = call(
        &c,
        &url,
        "PUT",
        &format!("/api/v1/office/{doc}"),
        Some(&bob),
        Some(json!({ "body": "mine", "version": 1 })),
    )
    .await;
    assert_eq!(s, 403, "a reader cannot change it");
    let (s, _) = call(
        &c,
        &url,
        "PUT",
        &format!("/api/v1/office/{doc}"),
        Some(&ann),
        Some(json!({ "body": "<p>v2</p>", "version": 1 })),
    )
    .await;
    assert_eq!(s, 200);
    let (s, _) = call(
        &c,
        &url,
        "PUT",
        &format!("/api/v1/office/{doc}"),
        Some(&ann),
        Some(json!({ "body": "<p>stale</p>", "version": 1 })),
    )
    .await;
    assert_eq!(s, 409, "a stale save is refused, not lost silently");

    // Passwords: Ann's vault, Ann's token.
    let (s, made) = call(
        &c,
        &url,
        "POST",
        "/api/v1/passwords",
        Some(&ann),
        Some(setup("a")),
    )
    .await;
    assert_eq!(s, 200, "{made}");
    let (_, status) = call(&c, &url, "GET", "/api/v1/passwords", Some(&bob), None).await;
    assert_eq!(
        status["exists"], false,
        "Bob has no vault, and learns nothing of Ann's"
    );
    let (s, _) = call(
        &c,
        &url,
        "POST",
        "/api/v1/passwords/unlock",
        Some(&bob),
        Some(json!({ "proof": "a".repeat(64) })),
    )
    .await;
    assert_ne!(s, 200, "Ann's proof opens nothing for Bob");
    let (s, opened) = call(
        &c,
        &url,
        "POST",
        "/api/v1/passwords/unlock",
        Some(&ann),
        Some(json!({ "proof": "a".repeat(64) })),
    )
    .await;
    assert_eq!(s, 200, "{opened}");
    let unlock = opened["unlock"].as_str().expect("unlock").to_string();
    let (s, _) = call(
        &c,
        &url,
        "POST",
        "/api/v1/passwords/items/item-1",
        Some(&ann),
        Some(json!({ "unlock": unlock, "blob": "sealed" })),
    )
    .await;
    assert_eq!(s, 200);
    let (s, _) = call(
        &c,
        &url,
        "POST",
        "/api/v1/passwords/items/list",
        Some(&bob),
        Some(json!({ "unlock": unlock })),
    )
    .await;
    assert_eq!(
        s, 403,
        "a stolen unlock token is useless in another session"
    );
    let (s, items) = call(
        &c,
        &url,
        "POST",
        "/api/v1/passwords/items/list",
        Some(&ann),
        Some(json!({ "unlock": unlock })),
    )
    .await;
    assert_eq!(s, 200);
    assert_eq!(items["items"][0]["blob"], "sealed");
    for _ in 0..5 {
        call(
            &c,
            &url,
            "POST",
            "/api/v1/passwords/unlock",
            Some(&ann),
            Some(json!({ "proof": "x".repeat(64) })),
        )
        .await;
    }
    let (s, locked) = call(
        &c,
        &url,
        "POST",
        "/api/v1/passwords/unlock",
        Some(&ann),
        Some(json!({ "proof": "a".repeat(64) })),
    )
    .await;
    assert_eq!(s, 403, "five wrong tries lock the vault: {locked}");

    // Texts: no number, no texts; the webhook believes nothing unsigned.
    let (_, texts) = call(&c, &url, "GET", "/api/v1/sms", Some(&bob), None).await;
    assert_eq!(texts["numbers"].as_array().map(Vec::len), Some(0));
    let (s, _) = call(
        &c,
        &url,
        "POST",
        "/api/v1/sms/send",
        Some(&bob),
        Some(json!({ "to": "+15551234567", "body": "hi" })),
    )
    .await;
    assert_eq!(s, 400);
    let (s, _) = call(
        &c,
        &url,
        "POST",
        "/api/v1/sms/telnyx",
        None,
        Some(json!({ "data": { "event_type": "message.received" } })),
    )
    .await;
    assert_eq!(s, 401, "an unsigned webhook is refused");

    // Ivy: a member uploads in their own name; only the maker publishes.
    let (s, clip) = call(&c, &url, "POST", "/api/v1/ivy/mine", Some(&ann), Some(json!({
        "title": "Ann's glimpse", "description": "", "format": "short", "duration_seconds": 9,
        "audience": "public", "rights_attested": true, "file_name": "clip.mp4", "file_base64": b64(&mp4("ann")),
    }))).await;
    assert_eq!(s, 200, "{clip}");
    let clip_id = clip["video_id"].as_str().expect("id").to_string();
    assert_eq!(clip["author_identity"], "ann");
    let (_, bobs) = call(&c, &url, "GET", "/api/v1/ivy/mine", Some(&bob), None).await;
    assert_eq!(
        bobs.as_array().map(Vec::len),
        Some(0),
        "Bob's shelf holds none of Ann's clips"
    );
    let (s, _) = call(
        &c,
        &url,
        "POST",
        &format!("/api/v1/ivy/videos/{clip_id}/publish"),
        Some(&bob),
        Some(json!({ "rights_attested": true })),
    )
    .await;
    assert_eq!(s, 404, "Bob cannot publish Ann's clip");
    let (s, _) = call(
        &c,
        &url,
        "DELETE",
        &format!("/api/v1/ivy/mine/{clip_id}"),
        Some(&bob),
        None,
    )
    .await;
    assert_eq!(s, 404, "Bob cannot remove Ann's clip");
    let (s, out) = call(
        &c,
        &url,
        "POST",
        &format!("/api/v1/ivy/videos/{clip_id}/publish"),
        Some(&ann),
        Some(json!({ "rights_attested": true })),
    )
    .await;
    assert_eq!(s, 200, "{out}");
    let (_, me) = call(&c, &url, "GET", "/api/v1/score/me", Some(&ann), None).await;
    assert!(
        me["total"].as_i64().unwrap_or(0) >= 2,
        "publishing feeds Ann's Score: {me}"
    );
    let (s, feed) = call(&c, &url, "GET", "/api/v1/ivy/feed/foryou", None, None).await;
    assert_eq!(s, 200, "{feed}");
    assert!(
        feed["items"]
            .as_array()
            .is_some_and(|items| items
                .iter()
                .any(|i| i["video_id"] == clip_id.as_str()
                    || i["video"]["video_id"] == clip_id.as_str())),
        "For You shows it: {feed}"
    );

    // A Saga comes up in chunks, resumable, and only its owner can touch it.
    let big = mp4("ann-saga");
    let (s, up) = call(
        &c,
        &url,
        "POST",
        "/api/v1/ivy/mine/uploads",
        Some(&ann),
        Some(json!({ "file_name": "saga.mp4", "format": "long", "size_bytes": big.len() })),
    )
    .await;
    assert_eq!(s, 200, "{up}");
    let uid = up["upload_id"].as_str().expect("upload id").to_string();
    let (s, _) = call(&c, &url, "POST", "/api/v1/ivy/mine/uploads", Some(&ann), Some(json!({ "file_name": "huge.mp4", "format": "short", "size_bytes": 200u64 * 1024 * 1024 }))).await;
    assert_eq!(s, 400, "a Glimpse is not 200 MB");
    let half = big.len() / 2;
    let put = |token: &str, offset: usize, bytes: Vec<u8>| {
        c.put(format!(
            "{url}/api/v1/ivy/mine/uploads/{uid}?offset={offset}"
        ))
        .bearer_auth(token.to_string())
        .body(bytes)
        .send()
    };
    assert_eq!(
        put(&bob, 0, big[..half].to_vec())
            .await
            .unwrap()
            .status()
            .as_u16(),
        404,
        "Bob cannot add to Ann's upload"
    );
    assert_eq!(
        put(&ann, 0, big[..half].to_vec())
            .await
            .unwrap()
            .status()
            .as_u16(),
        200
    );
    assert_eq!(
        put(&ann, 0, big[..half].to_vec())
            .await
            .unwrap()
            .status()
            .as_u16(),
        409,
        "a replayed chunk is refused"
    );
    let (_, st) = call(
        &c,
        &url,
        "GET",
        &format!("/api/v1/ivy/mine/uploads/{uid}"),
        Some(&ann),
        None,
    )
    .await;
    assert_eq!(
        st["received"], half as u64,
        "a resumed upload learns how far it got"
    );
    let (s, _) = call(
        &c,
        &url,
        "POST",
        &format!("/api/v1/ivy/mine/uploads/{uid}/finish"),
        Some(&ann),
        Some(json!({ "title": "Too soon", "duration_seconds": 600 })),
    )
    .await;
    assert_eq!(s, 400, "an unfinished upload cannot be shelved");
    assert_eq!(
        put(&ann, half, big[half..].to_vec())
            .await
            .unwrap()
            .status()
            .as_u16(),
        200
    );
    let (s, saga) = call(
        &c,
        &url,
        "POST",
        &format!("/api/v1/ivy/mine/uploads/{uid}/finish"),
        Some(&ann),
        Some(json!({ "title": "Ann's saga", "duration_seconds": 600 })),
    )
    .await;
    assert_eq!(s, 200, "{saga}");
    assert_eq!(
        (saga["format"].clone(), saga["author_identity"].clone()),
        (json!("long"), json!("ann"))
    );

    // The Score board is open to everyone.
    let (s, board) = call(&c, &url, "GET", "/api/v1/score/board", None, None).await;
    assert_eq!(s, 200, "{board}");

    // The Plaza: follow, pass along, edit, poll, people pages, tags.
    let (s, post) = call(
        &c,
        &url,
        "POST",
        "/api/v1/square/posts",
        Some(&ann),
        Some(json!({ "body": "Hello #butterflies", "audience": "everyone" })),
    )
    .await;
    assert_eq!(s, 200, "{post}");
    let pid = post["post"]["id"].as_str().expect("post id").to_string();
    assert_eq!(post["post"]["tags"], json!(["butterflies"]));
    let (s, _) = call(
        &c,
        &url,
        "POST",
        "/api/v1/square/follow",
        None,
        Some(json!({ "name": "ann" })),
    )
    .await;
    assert_eq!(s, 401, "a visitor cannot follow");
    let (s, f) = call(
        &c,
        &url,
        "POST",
        "/api/v1/square/follow",
        Some(&bob),
        Some(json!({ "name": "ann" })),
    )
    .await;
    assert_eq!((s, f["following"].clone()), (200, json!(true)), "{f}");
    let (s, _) = call(
        &c,
        &url,
        "POST",
        "/api/v1/square/follow",
        Some(&bob),
        Some(json!({ "name": "nobody-here" })),
    )
    .await;
    assert_eq!(s, 400, "nobody by that name");
    let (_, feed) = call(
        &c,
        &url,
        "GET",
        "/api/v1/square?view=following",
        Some(&bob),
        None,
    )
    .await;
    assert!(
        feed["posts"]
            .as_array()
            .is_some_and(|p| p.iter().any(|x| x["id"] == pid.as_str())),
        "Bob's Following feed has Ann: {feed}"
    );
    let (s, page) = call(&c, &url, "GET", "/api/v1/square/people/ann", None, None).await;
    assert_eq!((s, page["followers"].clone()), (200, json!(1)), "{page}");
    let (s, _) = call(
        &c,
        &url,
        "PUT",
        &format!("/api/v1/square/posts/{pid}"),
        Some(&bob),
        Some(json!({ "body": "mine now" })),
    )
    .await;
    assert_eq!(s, 403, "only the author changes the words");
    let (s, e) = call(
        &c,
        &url,
        "PUT",
        &format!("/api/v1/square/posts/{pid}"),
        Some(&ann),
        Some(json!({ "body": "Hello again #butterflies" })),
    )
    .await;
    assert_eq!(s, 200, "{e}");
    assert!(e["post"]["editedAtUnix"].is_u64());
    let (s, r) = call(
        &c,
        &url,
        "POST",
        &format!("/api/v1/square/posts/{pid}/repost"),
        Some(&bob),
        Some(json!({ "body": "look" })),
    )
    .await;
    assert_eq!(s, 200, "{r}");
    assert_eq!(r["post"]["repostOf"]["id"], pid.as_str());
    let (s, poll) = call(
        &c,
        &url,
        "POST",
        "/api/v1/square/posts",
        Some(&ann),
        Some(json!({ "body": "Tea or ale?", "poll": { "options": ["Tea", "Ale"], "days": 1 } })),
    )
    .await;
    assert_eq!(s, 200, "{poll}");
    let qid = poll["post"]["id"].as_str().expect("poll id").to_string();
    let (s, v) = call(
        &c,
        &url,
        "POST",
        &format!("/api/v1/square/posts/{qid}/vote"),
        Some(&bob),
        Some(json!({ "option": 1 })),
    )
    .await;
    assert_eq!(
        (s, v["post"]["poll"]["counts"].clone()),
        (200, json!([0, 1])),
        "{v}"
    );
    assert_eq!(v["post"]["poll"]["myVote"], 1);
    let (s, tags) = call(&c, &url, "GET", "/api/v1/square/tags", None, None).await;
    assert_eq!(s, 200);
    assert_eq!(tags["tags"][0]["tag"], "butterflies", "{tags}");

    // Tip jars: Ann opens hers; anyone reads it; Bob cannot set hers.
    let (s, _) = call(
        &c,
        &url,
        "PUT",
        "/api/v1/tips/me",
        None,
        Some(json!({ "lightning": "ann@getalby.com" })),
    )
    .await;
    assert_eq!(s, 401, "a visitor has no jar to set");
    let (s, jar) = call(&c, &url, "PUT", "/api/v1/tips/me", Some(&ann), Some(json!({ "lightning": "Ann@getalby.com", "links": [{ "label": "Ko-fi", "url": "https://ko-fi.com/ann" }] }))).await;
    assert_eq!(s, 200, "{jar}");
    let (s, seen) = call(&c, &url, "GET", "/api/v1/tips/ann", None, None).await;
    assert_eq!(
        (s, seen["lightning"].clone(), seen["open"].clone()),
        (200, json!("ann@getalby.com"), json!(true)),
        "{seen}"
    );
    let (_, bobs) = call(&c, &url, "GET", "/api/v1/tips/me", Some(&bob), None).await;
    assert_eq!(bobs["name"], "bob");
    assert_eq!(bobs["open"], false, "Bob's own jar is his, and empty");
    let (s, _) = call(
        &c,
        &url,
        "PUT",
        "/api/v1/tips/me",
        Some(&ann),
        Some(json!({ "links": [{ "label": "x", "url": "javascript:alert(1)" }] })),
    )
    .await;
    assert_eq!(s, 400, "only https pay links");
    let (s, _) = call(&c, &url, "GET", "/api/v1/tips/nobody-here", None, None).await;
    assert_eq!(s, 404);
}
