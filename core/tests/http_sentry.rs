//! Sentry over HTTP (Phase 7, lanes 1-2): the camera bench is
//! owner-only — a second member sees nothing, not even a name,
//! and the invite circle is never consulted.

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

struct RunningCore {
    url: String,
    lan_url: Option<String>,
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
    spawn_core_lan(dir, false).await
}

async fn spawn_core_lan(dir: &Path, lan_enabled: bool) -> RunningCore {
    let port = free_port().await;
    let lan_port = free_port().await;
    let config = json!({
        "listen_address": "127.0.0.1",
        "listen_port": port,
        "lan_enabled": lan_enabled,
        "lan_address": "127.0.0.1",
        "lan_port": lan_port,
        "mesh_enabled": false,
    });
    std::fs::write(dir.join("core.json"), config.to_string()).expect("write core.json");
    let handle = macksie_core::start(Some(dir.to_path_buf()), "linux-desktop")
        .await
        .expect("start Core");
    let core = RunningCore {
        url: format!("http://127.0.0.1:{port}"),
        lan_url: lan_enabled.then(|| format!("http://127.0.0.1:{lan_port}")),
        _handle: handle,
    };
    let client = reqwest::Client::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    loop {
        if let Ok(response) = client.get(format!("{}/health", core.url)).send().await
            && response.status() == 200
        {
            break;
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
    let pubkey = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, [7u8; 32]);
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
        "DELETE" => client.delete(format!("{base}{path}")),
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
    let value: Value = response.json().await.unwrap_or(Value::Null);
    (status, value)
}

#[tokio::test]
async fn the_camera_bench_is_owner_only() {
    let now = now_unix();
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let core = spawn_core(dir.path()).await;
    let base = core.url.as_str();
    let client = reqwest::Client::new();

    // No session: the vague 401.
    let (status, _) = call(&client, base, "GET", "/api/v1/sentry/cameras", None, None).await;
    assert_eq!(status, 401);

    // The owner adds a camera; it starts unwatched, and its
    // password never rides the answer.
    let (status, added) = call(
        &client,
        base,
        "POST",
        "/api/v1/sentry/cameras",
        Some(&knight),
        Some(json!({
            "name": "Porch",
            "rtsp_url": "rtsp://192.168.1.60:554/ch0",
            "username": "admin",
            "password": "s3cret",
        })),
    )
    .await;
    assert_eq!(status, 200, "add: {added}");
    let camera = &added["camera"];
    assert_eq!(camera["watching"], false);
    assert_eq!(camera["has_password"], true);
    assert!(
        !added.to_string().contains("s3cret"),
        "no password in the answer: {added}"
    );
    let id = camera["id"].as_str().expect("camera id").to_string();

    // The second member — the owner's own invitee — sees an
    // empty bench, and the camera itself is a 404 to her.
    let (status, list) = call(
        &client,
        base,
        "GET",
        "/api/v1/sentry/cameras",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(list["cameras"].as_array().expect("cameras").len(), 0);
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/sentry/cameras/{id}/watch"),
        Some(&dame),
        Some(json!({ "on": true })),
    )
    .await;
    assert_eq!(status, 404, "another member's camera is not there to her");

    // The owner turns watching on; the status road answers.
    let (status, watched) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/sentry/cameras/{id}/watch"),
        Some(&knight),
        Some(json!({ "on": true })),
    )
    .await;
    assert_eq!(status, 200, "watch on: {watched}");
    assert_eq!(watched["camera"]["watching"], true);
    let (status, status_answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/sentry/status",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert!(status_answer["live"].is_array());
    drop(core);
}

#[tokio::test]
async fn every_sentry_road_wants_a_session_and_the_circle_gets_nothing() {
    let now = now_unix();
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let core = spawn_core(dir.path()).await;
    let base = core.url.as_str();
    let client = reqwest::Client::new();

    // No anonymous road anywhere: the vague 401 on every one.
    for (method, path) in [
        ("GET", "/api/v1/sentry/cameras"),
        ("POST", "/api/v1/sentry/cameras"),
        ("GET", "/api/v1/sentry/status"),
        ("POST", "/api/v1/sentry/cameras/cam-x/watch"),
        ("DELETE", "/api/v1/sentry/cameras/cam-x"),
    ] {
        let (status, _) = call(&client, base, method, path, None, Some(json!({}))).await;
        assert_eq!(status, 401, "{method} {path} must want a session");
        let (status, _) = call(
            &client,
            base,
            method,
            path,
            Some("not-a-token"),
            Some(json!({})),
        )
        .await;
        assert_eq!(status, 401, "{method} {path} must refuse a bad token");
    }

    // The owner adds a camera with the password typed into the
    // address; no road ever shows it back.
    let (status, added) = call(
        &client,
        base,
        "POST",
        "/api/v1/sentry/cameras",
        Some(&knight),
        Some(json!({"name": "Hall", "rtsp_url": "rtsp://admin:s3cret@10.0.0.9/ch0"})),
    )
    .await;
    assert_eq!(status, 200, "{added}");
    assert_eq!(added["camera"]["rtsp_url"], "rtsp://10.0.0.9/ch0");
    assert_eq!(added["camera"]["has_password"], true);
    let id = added["camera"]["id"].as_str().expect("id").to_string();
    for path in ["/api/v1/sentry/cameras", "/api/v1/sentry/status"] {
        let (_, answer) = call(&client, base, "GET", path, Some(&knight), None).await;
        assert!(!answer.to_string().contains("s3cret"), "{path}: {answer}");
    }

    // The invite circle is not an audience: the member's invitee
    // sees an empty bench, an empty status, and 404 on every
    // camera road — read, switch and remove alike.
    let (_, list) = call(
        &client,
        base,
        "GET",
        "/api/v1/sentry/cameras",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(list["cameras"].as_array().expect("cameras").len(), 0);
    let (_, status_answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/sentry/status",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status_answer["live"].as_array().expect("live").len(), 0);
    let (status, _) = call(
        &client,
        base,
        "DELETE",
        &format!("/api/v1/sentry/cameras/{id}"),
        Some(&dame),
        Some(json!({"keep_clips": false})),
    )
    .await;
    assert_eq!(status, 404);
    let (_, list) = call(
        &client,
        base,
        "GET",
        "/api/v1/sentry/cameras",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(
        list["cameras"].as_array().expect("cameras").len(),
        1,
        "her delete did nothing"
    );

    // The password sits in the 0600 file and nowhere else.
    let file = dir.path().join("cameras.json");
    let text = macksie_core::state_seal::read_to_string(&file).expect("cameras.json");
    assert!(text.contains("s3cret"));
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(&file).expect("meta").permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    drop(core);
}

#[tokio::test]
async fn the_sentry_roads_are_not_on_the_lan_router() {
    let now = now_unix();
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let core = spawn_core_lan(dir.path(), true).await;
    let lan = core.lan_url.clone().expect("lan url");
    let client = reqwest::Client::new();
    // Sanity: the LAN listener is up and answers its own roads.
    let health = client
        .get(format!("{lan}/health"))
        .send()
        .await
        .expect("lan health");
    assert!(health.status().as_u16() < 500);
    for (method, path) in [
        ("GET", "/api/v1/sentry/cameras"),
        ("GET", "/api/v1/sentry/status"),
        ("POST", "/api/v1/sentry/cameras/cam-x/watch"),
        ("GET", "/api/v1/sentry/cameras/cam-x/snapshot.jpg"),
        ("GET", "/api/v1/sentry/cameras/cam-x/live.m3u8"),
        ("GET", "/api/v1/sentry/cameras/cam-x/clips"),
        ("POST", "/api/v1/sentry/discover"),
    ] {
        // Even holding the owner's own valid token, the LAN
        // listener does not carry these roads: door traffic only.
        let (status, _) = call(&client, &lan, method, path, Some(&knight), Some(json!({}))).await;
        assert!(
            status == 404 || status == 401,
            "{method} {path} answered {status} on the LAN"
        );
        assert_ne!(status, 200);
    }
    // And the owner's token DOES work on the local router.
    let (status, _) = call(
        &client,
        &core.url,
        "GET",
        "/api/v1/sentry/cameras",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    drop(core);
}

/// The review gate from the plan's §7, kept as a test: Sentry code
/// never reaches for the invite circle, and no public/circle surface
/// ever names a camera.
#[test]
fn grep_gate_no_circle_and_no_public_surface_names_a_camera() {
    let sentry_sources = [
        include_str!("../src/camera.rs"),
        include_str!("../src/routes/sentry.rs"),
        include_str!("../src/camera_ingest.rs"),
        include_str!("../src/camera_onvif.rs"),
        include_str!("../src/camera_motion.rs"),
        include_str!("../src/camera_clips.rs"),
    ];
    for source in sentry_sources {
        assert!(
            !source.contains("invite_circle"),
            "Sentry must never call invite_circle"
        );
    }
    for (name, source) in [
        ("plaza", include_str!("../src/routes/plaza.rs")),
        ("herald", include_str!("../src/routes/herald.rs")),
        ("pic", include_str!("../src/routes/pic.rs")),
        ("library", include_str!("../src/routes/library.rs")),
    ] {
        for needle in ["CameraStore", "crate::camera", "sentry"] {
            assert!(!source.contains(needle), "{name}.rs names {needle}");
        }
    }
    assert!(
        !include_str!("../src/routes/wall.rs").contains("crate::camera"),
        "the Wall shows no camera data"
    );
}
