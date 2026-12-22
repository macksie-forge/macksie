//! A member browsing the owner's rooms must never lock the house out
//! (found 2026-12-18): a valid member session on an owner-only road is
//! a 403 in plain words and is not counted as a failed key, so the
//! brute-force window never trips on it. Wrong keys still count.
//! Lab accounts only; temp state only.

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
    if let (Some(target), Some(source)) = (config.as_object_mut(), extra.as_object()) {
        for (key, value) in source {
            target.insert(key.clone(), value.clone());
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

#[tokio::test]
async fn a_member_on_owner_roads_never_trips_the_lockout() {
    let dir = TempDir::new().expect("temp dir");
    let now = now_unix();
    let member = seed_founder(dir.path(), "labmember", now);
    let core = spawn_core(dir.path(), json!({})).await;
    let owner = std::fs::read_to_string(dir.path().join("auth-token"))
        .expect("owner key")
        .trim()
        .to_string();
    let client = reqwest::Client::new();
    for _ in 0..40 {
        let (status, body) = call(
            &client,
            &core.url,
            "GET",
            "/api/v1/plaza/topics",
            Some(&member),
            None,
        )
        .await;
        assert_eq!(status, 403, "member on an owner road: {body}");
        assert_eq!(
            body["error"],
            "This room belongs to the owner of this house."
        );
    }
    let (status, _) = call(
        &client,
        &core.url,
        "GET",
        "/api/v1/identity",
        Some(&owner),
        None,
    )
    .await;
    assert_eq!(
        status, 200,
        "the owner is never locked out by a member's browsing"
    );
    let (status, _) = call(
        &client,
        &core.url,
        "GET",
        "/api/v1/accounts/me",
        Some(&member),
        None,
    )
    .await;
    assert_eq!(status, 200, "the member keeps their own door");

    // Wrong keys still count toward the window.
    let mut tripped = false;
    for _ in 0..60 {
        let (status, body) = call(
            &client,
            &core.url,
            "GET",
            "/api/v1/identity",
            Some("not-a-real-key"),
            None,
        )
        .await;
        if status == 429 {
            assert_eq!(
                body["error"],
                "Too many wrong keys in a row. Wait a minute and try again."
            );
            tripped = true;
            break;
        }
        assert_eq!(status, 401);
        assert_eq!(body["error"], "Sign in to open this.");
    }
    assert!(tripped, "guessing keys still trips the brute-force window");
}
