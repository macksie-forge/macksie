//! The Scroll's waiting list inside the Core, over HTTP: one Core
//! with a stub entrance that answers the waiting road only to the
//! bridge credential. A signed-in founding member reads the list
//! (`GET /api/v1/joining/waiting`); a signed-out caller and an
//! ordinary member are refused; and the road does not stand on
//! the LAN router. Lab accounts only; temp state only.

use base64::Engine as _;
use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const BRIDGE_KEY: &str = "test-bridge-key";

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

async fn free_port() -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind for a free port");
    let port = listener.local_addr().expect("address").port();
    drop(listener);
    port
}

/// A stub porch: the waiting road answers only to the bridge
/// credential, as the real one does.
async fn spawn_entrance() -> String {
    use axum::{Json, Router, http::HeaderMap, http::StatusCode, routing::get};
    let app = Router::new().route(
        "/api/v1/scroll/waiting",
        get(|headers: HeaderMap| async move {
            let presented = headers
                .get("authorization")
                .and_then(|value| value.to_str().ok());
            if presented == Some(&format!("Bearer {BRIDGE_KEY}")) {
                (
                    StatusCode::OK,
                    Json(json!({ "ok": true, "waiting": [
                        { "name": "Ada", "place": "Crestview", "createdAt": "2026-12-08T10:00:00Z" },
                        { "name": "Ben", "place": "", "createdAt": "2026-12-07T09:30:00Z" },
                    ] })),
                )
            } else {
                (StatusCode::FORBIDDEN, Json(json!({ "ok": false })))
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind entrance");
    let port = listener.local_addr().expect("address").port();
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve entrance");
    });
    format!("http://127.0.0.1:{port}")
}

fn seed_member(dir: &Path, name: &str, founding: bool, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    if founding {
        store.mark_founding(name, now).expect("mark founding");
    }
    let code = store.issue_code(name, now).expect("issue code");
    let ticket = store
        .begin_activation(name, &code, now)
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

async fn get(client: &reqwest::Client, url: &str, token: Option<&str>) -> (u16, Value) {
    let mut request = client.get(url);
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    let text = response.text().await.expect("body");
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

/// Boots a Core (local + LAN loopback listeners) pointed at the
/// stub entrance, with the bridge key set or not.
async fn spawn_core(
    dir: &Path,
    entrance: &str,
    bridge_key: Option<&str>,
) -> (macksie_core::CoreHandle, String, String) {
    let (port, lan_port) = (free_port().await, free_port().await);
    let mut config = json!({
        "listen_address": "127.0.0.1",
        "listen_port": port,
        "lan_enabled": true,
        "lan_address": "127.0.0.1",
        "lan_port": lan_port,
        "mesh_enabled": false,
        "entrance_base_url": entrance,
    });
    if let Some(key) = bridge_key {
        config["scroll_bridge_key"] = json!(key);
    }
    std::fs::write(dir.join("core.json"), config.to_string()).expect("write core.json");
    let handle = macksie_core::start(Some(dir.to_path_buf()), "linux-desktop")
        .await
        .expect("start Core");
    let local = format!("http://127.0.0.1:{port}");
    let client = reqwest::Client::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    loop {
        if let Ok(response) = client.get(format!("{local}/health")).send().await
            && response.status() == 200
        {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the Core never woke");
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    (handle, local, format!("http://127.0.0.1:{lan_port}"))
}

#[tokio::test]
async fn the_founder_reads_the_waiting_list_and_others_are_refused() {
    let dir = tempfile::tempdir().expect("tempdir");
    let now = now_unix();
    let founder = seed_member(dir.path(), "wfounder", true, now);
    let member = seed_member(dir.path(), "wmember", false, now);
    let entrance = spawn_entrance().await;
    let (_handle, local, lan) = spawn_core(dir.path(), &entrance, Some(BRIDGE_KEY)).await;
    let client = reqwest::Client::new();
    let url = format!("{local}/api/v1/joining/waiting");

    let (status, body) = get(&client, &url, Some(&founder)).await;
    assert_eq!(status, 200, "founder read: {body}");
    assert_eq!(
        body,
        json!({ "waiting": [
            { "name": "Ada", "place": "Crestview", "created_at": "2026-12-08T10:00:00Z" },
            { "name": "Ben", "place": "", "created_at": "2026-12-07T09:30:00Z" },
        ] })
    );
    // Signed out: refused. An ordinary member: refused.
    assert_eq!(get(&client, &url, None).await.0, 401);
    assert_eq!(get(&client, &url, Some(&member)).await.0, 403);
    // The LAN router does not carry this road at all.
    let (status, _) = get(
        &client,
        &format!("{lan}/api/v1/joining/waiting"),
        Some(&founder),
    )
    .await;
    assert_eq!(status, 404);
}

#[tokio::test]
async fn without_the_bridge_key_the_refused_entrance_answers_an_empty_list() {
    let dir = tempfile::tempdir().expect("tempdir");
    let founder = seed_member(dir.path(), "wfounder", true, now_unix());
    let entrance = spawn_entrance().await;
    let (_handle, local, _lan) = spawn_core(dir.path(), &entrance, None).await;
    let (status, body) = get(
        &reqwest::Client::new(),
        &format!("{local}/api/v1/joining/waiting"),
        Some(&founder),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body, json!({ "waiting": [] }));
}
