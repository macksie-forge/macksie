//! Lane Reconcile1 (2026-12-22): feature films and sealing in ONE
//! lineage. On a Core whose state rests sealed (state_seal) and whose
//! Ivy rests sealed (ivy_crypto), a Saga with a feature film's length
//! comes up in chunks, its maker publishes it, and the Watch feed's
//! `<video>` element plays it on the public road with no token, whole
//! and by range. After a restart the sealed records, the sealed clip and
//! the sealed vault index all open again through this tree's readers.
//! The owner's one-piece road takes a Saga bigger than the old 64 MiB cap
//! and the old 70 MiB server-wide body limit; the member's one-piece road
//! stays Glimpse-sized.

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

/// A minimal whole MP4 (ftyp, a timeless moov, and an mdat
/// carrying `tag`), the same fixture shape as http_ivy.rs.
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

fn filler(len: usize, salt: u8) -> String {
    (0..len)
        .map(|i| char::from(b'a' + ((i + salt as usize) % 26) as u8))
        .collect()
}

async fn get(
    client: &reqwest::Client,
    url: &str,
    range: Option<&str>,
) -> (u16, Option<String>, Vec<u8>) {
    let mut request = client.get(url);
    if let Some(range) = range {
        request = request.header("Range", range);
    }
    let response = request.send().await.expect("get");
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
async fn a_feature_film_saga_plays_token_free_on_a_sealed_house_and_survives_a_restart() {
    let dir = tempfile::tempdir().expect("tempdir");
    let now = now_unix();
    std::fs::write(
        dir.path().join("identity.json"),
        json!({ "identity": "filmhouse.macksie.local", "node_name": "lab-core", "display_name": "Film House" }).to_string(),
    )
    .expect("write identity");
    let maker = seed_member(dir.path(), "filmmaker.macksie.local", now);
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let client = reqwest::Client::new();
    let node = core.token();
    let base = core.url.clone();

    // State sealing is on: the accounts rest sealed.
    let accounts = std::fs::read(dir.path().join("accounts.json")).expect("accounts");
    assert!(
        macksie_core::state_seal::is_sealed(&accounts),
        "accounts.json rests sealed"
    );

    // A vault file, so vault_index.json is written by this Core (sealed).
    let (status, file) = call(
        &client,
        &base,
        "POST",
        "/api/v1/files",
        Some(node.as_str()),
        Some(json!({
            "file_name": "film-notes.txt", "content_type": "text/plain",
            "content_base64": b64(b"notes for the film night"), "visibility": "private",
        })),
    )
    .await;
    assert_eq!(status, 200, "vault upload: {file}");
    let file_id = file["file_id"].as_str().expect("file id").to_string();
    let index = std::fs::read(dir.path().join("vault_index.json")).expect("vault index");
    assert!(
        macksie_core::state_seal::is_sealed(&index),
        "vault_index.json rests sealed"
    );
    assert!(
        String::from_utf8(index.clone()).is_err(),
        "the sealed index is not UTF-8 (what a reader without state_seal trips on)"
    );

    // A film-sized Saga declares itself: Charade, 1,687,779,538 bytes,
    // opens the chunked road (it was over the old 512 MiB Saga cap).
    let (status, big) = call(
        &client,
        &base,
        "POST",
        "/api/v1/ivy/mine/uploads",
        Some(&maker),
        Some(
            json!({ "file_name": "charade.mp4", "format": "long", "size_bytes": 1_687_779_538u64 }),
        ),
    )
    .await;
    assert_eq!(status, 200, "a 1.69 GB Saga may begin: {big}");
    let big_id = big["upload_id"].as_str().expect("upload id").to_string();
    let (status, _) = call(
        &client,
        &base,
        "DELETE",
        &format!("/api/v1/ivy/mine/uploads/{big_id}"),
        Some(&maker),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let (status, refused) = call(
        &client,
        &base,
        "POST",
        "/api/v1/ivy/mine/uploads",
        Some(&maker),
        Some(json!({ "file_name": "huge.mp4", "format": "long", "size_bytes": 2u64 * 1024 * 1024 * 1024 + 1 })),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(refused["error"], "A Saga clip can be up to 2 GB.");

    // The real Saga: 20 MiB in three 8 MB chunks, 97 minutes long.
    let film = mp4(&filler(20 * 1024 * 1024, 3));
    let (status, up) = call(
        &client,
        &base,
        "POST",
        "/api/v1/ivy/mine/uploads",
        Some(&maker),
        Some(json!({ "file_name": "night-of-the-living-dead.mp4", "format": "long", "size_bytes": film.len() })),
    )
    .await;
    assert_eq!(status, 200, "{up}");
    let upload_id = up["upload_id"].as_str().expect("upload id").to_string();
    let chunk = up["chunk_bytes"].as_u64().expect("chunk bytes") as usize;
    let mut offset = 0usize;
    for piece in film.chunks(chunk) {
        let response = client
            .put(format!(
                "{base}/api/v1/ivy/mine/uploads/{upload_id}?offset={offset}"
            ))
            .bearer_auth(&maker)
            .body(piece.to_vec())
            .send()
            .await
            .expect("chunk");
        assert!(
            response.status().is_success(),
            "chunk at {offset}: {}",
            response.status()
        );
        offset += piece.len();
    }
    let finish = |seconds: u64| {
        json!({
            "title": "Night of the Living Dead (1968)",
            "description": "Source: Internet Archive. Licence: Public domain.",
            "duration_seconds": seconds,
        })
    };
    // A film's length is taken. (Finishing takes the upload whatever
    // the answer, so the over-4-hours refusal is checked on the
    // owner's one-piece road below.)
    let (status, saga) = call(
        &client,
        &base,
        "POST",
        &format!("/api/v1/ivy/mine/uploads/{upload_id}/finish"),
        Some(&maker),
        Some(finish(5796)),
    )
    .await;
    assert_eq!(status, 200, "a 97-minute Saga is shelved: {saga}");
    assert_eq!(saga["format"], "long");
    assert_eq!(saga["duration_seconds"], 5796);
    assert_eq!(saga["file_size_bytes"].as_u64(), Some(film.len() as u64));
    let id = saga["video_id"].as_str().expect("video id").to_string();
    let public = format!("{base}/api/v1/ivy/public/videos/{id}/stream");

    // Private: the public road does not play it.
    let (status, _, _) = get(&client, &public, None).await;
    assert_eq!(status, 404, "a private Saga is not on the public road");

    let (status, published) = call(
        &client,
        &base,
        "POST",
        &format!("/api/v1/ivy/videos/{id}/publish"),
        Some(&maker),
        Some(json!({ "rights_attested": true })),
    )
    .await;
    assert_eq!(status, 200, "the maker publishes: {published}");
    let (status, feed) = call(&client, &base, "GET", "/api/v1/ivy/feed/latest", None, None).await;
    assert_eq!(status, 200, "{feed}");
    assert!(
        feed["items"]
            .as_array()
            .expect("items")
            .iter()
            .any(|c| c["video_id"] == id.as_str()),
        "the Saga is in Latest: {feed}"
    );

    // As a <video> element asks: no Authorization header at all.
    let check_plays = |base: String, id: String, film: Vec<u8>| async move {
        let client = reqwest::Client::new();
        let public = format!("{base}/api/v1/ivy/public/videos/{id}/stream");
        let (status, range, head) = get(&client, &public, Some("bytes=0-262143")).await;
        assert_eq!(status, 206);
        assert_eq!(
            range.as_deref(),
            Some(format!("bytes 0-262143/{}", film.len()).as_str())
        );
        assert_eq!(head, film[..262_144].to_vec());
        let seek = film.len() - 1_000_000;
        let (status, _, tail) = get(&client, &public, Some(&format!("bytes={seek}-"))).await;
        assert_eq!(status, 206);
        assert_eq!(tail, film[seek..].to_vec(), "a seek near the end");
        let (status, _, middle) = get(&client, &public, Some("bytes=8388000-8389999")).await;
        assert_eq!(status, 206);
        assert_eq!(
            middle,
            film[8_388_000..8_390_000].to_vec(),
            "a range across sealed pieces"
        );
        let response = client.get(&public).send().await.expect("whole");
        assert_eq!(response.status(), 200);
        assert_eq!(response.content_length(), Some(film.len() as u64));
        assert_eq!(
            response.bytes().await.expect("whole").to_vec(),
            film,
            "the whole Saga"
        );
        let (status, _, _) = get(&client, &public, Some(&format!("bytes={}-", film.len()))).await;
        assert_eq!(status, 416);
        // The owner's roads still want the token; a cover with no cover is
        // a 404, not a 401.
        let (status, _, _) = get(
            &client,
            &format!("{base}/api/v1/ivy/videos/{id}/stream"),
            None,
        )
        .await;
        assert_eq!(status, 401, "the owner's stream road keeps its token");
        let (status, _, _) = get(
            &client,
            &format!("{base}/api/v1/ivy/mine/{id}/stream"),
            None,
        )
        .await;
        assert_eq!(status, 401, "the maker's own stream road keeps its token");
        let response = client
            .delete(format!("{base}/api/v1/ivy/videos/{id}"))
            .send()
            .await
            .expect("delete");
        assert_eq!(response.status(), 401);
        let (status, _, _) = get(
            &client,
            &format!("{base}/api/v1/ivy/videos/{id}/cover"),
            None,
        )
        .await;
        assert_eq!(status, 404);
    };
    check_plays(base.clone(), id.clone(), film.clone()).await;

    // The clip rests sealed: no stretch of its bytes is on disk in the clear.
    let needle = &film[film.len() - 4096..];
    let mut seen = 0;
    let mut stack = vec![dir.path().to_path_buf()];
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            stack.extend(
                std::fs::read_dir(&path)
                    .unwrap()
                    .flatten()
                    .map(|e| e.path()),
            );
        } else {
            let bytes = std::fs::read(&path).unwrap_or_default();
            assert!(
                !bytes.windows(needle.len()).any(|w| w == needle),
                "{} holds the film in the clear",
                path.display()
            );
            seen += 1;
        }
    }
    assert!(seen > 3);

    // After a restart the sealed records, clip and vault index all open.
    core.stop().await;
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let node = core.token();
    let base = core.url.clone();
    check_plays(base.clone(), id.clone(), film.clone()).await;
    let response = client
        .get(format!("{base}/api/v1/files/{file_id}/content"))
        .bearer_auth(&node)
        .send()
        .await
        .expect("vault read");
    assert_eq!(
        response.status(),
        200,
        "the sealed vault index opens after a restart"
    );
    assert_eq!(
        response.bytes().await.expect("vault bytes").to_vec(),
        b"notes for the film night".to_vec()
    );
    let (status, listed) = call(
        &client,
        &base,
        "GET",
        &format!("/api/v1/ivy/videos/{id}"),
        Some(node.as_str()),
        None,
    )
    .await;
    assert_eq!(status, 200, "{listed}");
    assert_eq!(
        listed["title"], "Night of the Living Dead (1968)",
        "the sealed Ivy records open"
    );
    assert_eq!(listed["duration_seconds"], 5796);

    // The owner's one-piece road: 72 MiB (over the old 64 MiB cap and
    // the 70 MiB server-wide body limit) as a Saga; over 4 hours refused.
    let feature = mp4(&filler(72 * 1024 * 1024, 7));
    let body = |seconds: u64| {
        json!({
            "title": "Nosferatu (1922)", "description": "", "format": "long",
            "duration_seconds": seconds, "audience": "private", "rights_attested": false,
            "adult_content": false, "file_name": "nosferatu.mp4", "file_base64": b64(&feature),
        })
    };
    let (status, refused) = call(
        &client,
        &base,
        "POST",
        "/api/v1/ivy/videos",
        Some(node.as_str()),
        Some(body(4 * 60 * 60 + 1)),
    )
    .await;
    assert_eq!(status, 400, "over 4 hours: {refused}");
    let (status, one_piece) = call(
        &client,
        &base,
        "POST",
        "/api/v1/ivy/videos",
        Some(node.as_str()),
        Some(body(3825)),
    )
    .await;
    assert_eq!(
        status, 200,
        "the owner's road takes a 72 MiB Saga: {one_piece}"
    );
    assert_eq!(
        one_piece["file_size_bytes"].as_u64(),
        Some(feature.len() as u64)
    );
    // The member's one-piece road stays Glimpse-sized: Sagas come in chunks.
    let (status, _) = call(
        &client,
        &base,
        "POST",
        "/api/v1/ivy/mine",
        Some(&maker),
        Some(body(3825)),
    )
    .await;
    assert_eq!(status, 413, "a member sends a big clip in chunks");
    core.stop().await;
}
