//! MEET PHOTO PRIVACY over HTTP (founder rule, 2026-11-30;
//! run 9 lane B): a member's Meet photo is served SHARP only
//! to themselves, or to another member once the pair's Talk
//! thread holds 33 exchanged messages. Before that, every
//! road that can serve the photo serves the server's
//! mosaicked derivative — the sharp bytes are never in the
//! response. Lab accounts only; tempdirs; production state
//! is never touched.

use base64::Engine as _;
use macksie_core::accounts;
use macksie_core::meet_photo::{MEET_PHOTO_THRESHOLD, mosaic_photo};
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

// ----- wire helpers -----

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

/// A binary road's whole answer: status, the x-meet-photo
/// mode header when present, and the raw bytes.
async fn call_bytes(
    client: &reqwest::Client,
    base: &str,
    path: &str,
    token: Option<&str>,
) -> (u16, Option<String>, Vec<u8>) {
    let mut request = client.get(format!("{base}{path}"));
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    let mode = response
        .headers()
        .get("x-meet-photo")
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    let bytes = response.bytes().await.expect("body").to_vec();
    (status, mode, bytes)
}

async fn send_dm(client: &reqwest::Client, base: &str, token: &str, to: &str, body: &str) {
    let (status, sent) = call(
        client,
        base,
        "POST",
        "/api/v1/talk",
        Some(token),
        Some(json!({"to": to, "body": body})),
    )
    .await;
    assert_eq!(status, 200, "talk send: {sent}");
}

// ----- the synthetic photograph -----

/// A PNG with real detail across the whole frame (gradient +
/// fine checker), 128x96 — under the mosaic's working long
/// side, so the derivative's blocks are the raw 16px blocks.
fn synthetic_photo() -> Vec<u8> {
    let mut img = image::RgbImage::new(128, 96);
    for y in 0..96 {
        for x in 0..128 {
            let checker = if (x / 2 + y / 2) % 2 == 0 { 70 } else { 0 };
            img.put_pixel(
                x,
                y,
                image::Rgb([
                    ((x * 2) as u8).wrapping_add(checker),
                    ((y * 2 + 40) as u8).wrapping_add(checker),
                    ((x + y) as u8).wrapping_add(checker / 2),
                ]),
            );
        }
    }
    let mut out = Vec::new();
    image::DynamicImage::ImageRgb8(img)
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("encode fixture");
    out
}

/// Assert a served derivative really is the server's mosaic
/// of the sharp bytes: a valid image, not the original bytes,
/// pixel-different from the original, and flat inside every
/// mosaic block.
fn assert_mosaic(served: &[u8], sharp: &[u8]) {
    assert_ne!(
        served, sharp,
        "the derivative must not be the original bytes"
    );
    assert_eq!(
        served,
        &mosaic_photo(sharp).expect("server mosaic"),
        "the served bytes must be the server-side mosaic of the original"
    );
    let sharp_img = image::load_from_memory(sharp)
        .expect("sharp decodes")
        .to_rgb8();
    let flat_img = image::load_from_memory(served)
        .expect("mosaic decodes")
        .to_rgb8();
    assert_eq!(flat_img.dimensions(), sharp_img.dimensions());
    let mut differing = 0usize;
    for (a, b) in sharp_img.pixels().zip(flat_img.pixels()) {
        if a != b {
            differing += 1;
        }
    }
    assert!(
        differing > 0,
        "the mosaic must differ from the sharp frame at pixel level"
    );
    let (w, h) = flat_img.dimensions();
    for block_y in (0..h).step_by(16) {
        for block_x in (0..w).step_by(16) {
            let first = flat_img.get_pixel(block_x, block_y);
            for y in block_y..(block_y + 16).min(h) {
                for x in block_x..(block_x + 16).min(w) {
                    assert_eq!(
                        flat_img.get_pixel(x, y),
                        first,
                        "mosaic block not flat at {x},{y}"
                    );
                }
            }
        }
    }
}

#[tokio::test]
async fn meet_photo_is_mosaic_until_33_exchanges_then_sharp() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);

    let pictures: PathBuf = dir.path().join("pics");
    std::fs::create_dir_all(&pictures).expect("pictures dir");
    let original = synthetic_photo();
    std::fs::write(pictures.join("meet.png"), &original).expect("write photo");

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

    // Tokenless: the road refuses 401, like its bond sisters.
    let (status, _, _) = call_bytes(&client, base, "/api/v1/meet/photo?member=knight", None).await;
    assert_eq!(status, 401, "tokenless meet photo");

    // No photo chosen yet: 404 in plain words, for both the
    // owner asking for his own and another member asking.
    let (status, answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/meet/photo",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 404, "no photo yet: {answer}");
    let (status, _) = call(
        &client,
        base,
        "GET",
        "/api/v1/meet/photo?member=knight",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 404, "no photo yet, from dame");

    // A photo that does not stand on the shelf is refused.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/meet/photo",
        Some(&knight),
        Some(json!({"path": "nope.png"})),
    )
    .await;
    assert_eq!(status, 400, "bogus photo: {answer}");

    // Knight chooses the photo.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/meet/photo",
        Some(&knight),
        Some(json!({"path": "meet.png"})),
    )
    .await;
    assert_eq!(status, 200, "set photo: {answer}");
    assert_eq!(answer["meet_photo"], "meet.png");

    // (d) The owner always sees his OWN photo sharp,
    // byte-identical, from the first moment.
    let (status, mode, bytes) =
        call_bytes(&client, base, "/api/v1/meet/photo", Some(&knight)).await;
    assert_eq!(status, 200);
    assert_eq!(mode.as_deref(), Some("sharp"));
    assert_eq!(bytes, original, "own photo serves byte-identical");

    // (a) Before the threshold, another member is served
    // ONLY the mosaicked derivative.
    let (status, mode, bytes) = call_bytes(
        &client,
        base,
        "/api/v1/meet/photo?member=knight",
        Some(&dame),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(mode.as_deref(), Some("mosaic"));
    assert_mosaic(&bytes, &original);

    // (c) No alternate route serves the original early:
    // the Library bytes road is the owner's alone — dame is
    // refused outright there.
    let (status, _, _) = call_bytes(
        &client,
        base,
        "/api/v1/library/bytes?shelf=pictures&path=meet.png",
        Some(&dame),
    )
    .await;
    assert_eq!(status, 403, "library bytes road refuses non-owners");

    // (c) The Plaza wall: knight publishes the very same
    // picture. The owner reads the wall copy sharp; dame,
    // below the threshold, is served the mosaic of the copy —
    // the wall is not a side door around the ladder.
    let (status, entry) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/publish",
        Some(&knight),
        Some(json!({"path": "meet.png"})),
    )
    .await;
    assert_eq!(status, 200, "publish: {entry}");
    let wall_id = entry["id"].as_str().expect("wall id").to_string();
    let wall_path = format!("/api/v1/library/plaza/bytes?id={wall_id}");
    let (status, _, wall_sharp) = call_bytes(&client, base, &wall_path, Some(&knight)).await;
    assert_eq!(status, 200, "owner wall bytes");
    let (status, _, wall_for_dame) = call_bytes(&client, base, &wall_path, Some(&dame)).await;
    assert_eq!(status, 200, "dame wall bytes");
    assert_mosaic(&wall_for_dame, &wall_sharp);

    // One short of the threshold: still mosaic, on both roads.
    for i in 0..(MEET_PHOTO_THRESHOLD - 1) {
        if i % 2 == 0 {
            send_dm(&client, base, &knight, "dame", &format!("word {i}")).await;
        } else {
            send_dm(&client, base, &dame, "knight", &format!("word {i}")).await;
        }
    }
    let (status, mode, bytes) = call_bytes(
        &client,
        base,
        "/api/v1/meet/photo?member=knight",
        Some(&dame),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        mode.as_deref(),
        Some("mosaic"),
        "32 exchanges is not yet the ladder's top"
    );
    assert_mosaic(&bytes, &original);

    // (b) The 33rd exchange crosses it: the original serves
    // byte-identical, on the Meet road and on the Plaza.
    send_dm(&client, base, &dame, "knight", "the thirty-third").await;
    let (status, mode, bytes) = call_bytes(
        &client,
        base,
        "/api/v1/meet/photo?member=knight",
        Some(&dame),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(mode.as_deref(), Some("sharp"));
    assert_eq!(
        bytes, original,
        "after the threshold the original serves byte-identical"
    );
    let (status, _, wall_after) = call_bytes(&client, base, &wall_path, Some(&dame)).await;
    assert_eq!(status, 200);
    assert_eq!(
        wall_after, wall_sharp,
        "the wall serves dame the sharp copy after the threshold"
    );
}
