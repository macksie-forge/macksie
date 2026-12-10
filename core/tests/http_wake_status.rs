//! Wake status over HTTP (app-gaps brief 4): GET /api/v1/wake/status
//! reports whether the house's wake server is set up and answering,
//! in words — and the probe never publishes a knock.

use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    path::Path,
    sync::{Arc, Mutex},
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
    if let Value::Object(map) = extra {
        for (key, value) in map {
            config[key] = value;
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
    path: &str,
    token: Option<&str>,
) -> (u16, Value) {
    let mut request = client.get(format!("{base}{path}"));
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    let value: Value = response.json().await.unwrap_or(Value::Null);
    (status, value)
}

// ----- the stub ntfy: answers the health path, records every knock -----

type StubLog = Arc<Mutex<Vec<(String, String)>>>;

async fn spawn_ntfy(status: u16) -> (String, StubLog) {
    let log: StubLog = Arc::new(Mutex::new(Vec::new()));
    let log_clone = log.clone();
    let app = axum::Router::new()
        .route(
            "/v1/health",
            axum::routing::get(move |headers: axum::http::HeaderMap| {
                let log = log_clone.clone();
                async move {
                    let auth = headers
                        .get("authorization")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("")
                        .to_string();
                    log.lock().unwrap().push(("GET".to_string(), auth));
                    (axum::http::StatusCode::from_u16(status).unwrap(), "ok")
                }
            }),
        )
        .route("/{topic}", axum::routing::post(|| async { "published" }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind stub");
    let address = listener.local_addr().expect("stub address");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve stub");
    });
    (format!("http://{address}"), log)
}

#[tokio::test]
async fn wake_status_reports_each_state_and_never_publishes() {
    let now = now_unix();
    let client = reqwest::Client::new();

    // No wake server configured.
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let core = spawn_core(dir.path(), json!({})).await;
    let (status, answer) = call(&client, &core.url, "/api/v1/wake/status", Some(&knight)).await;
    assert_eq!(status, 200);
    assert_eq!(answer["state"], "not_set_up");
    let (status, _) = call(&client, &core.url, "/api/v1/wake/status", None).await;
    assert_eq!(status, 401, "no session, no status");
    drop(core);

    // A healthy ntfy that accepts the Core's key.
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let (ntfy, log) = spawn_ntfy(200).await;
    let core = spawn_core(
        dir.path(),
        json!({ "wake_base_url": ntfy, "wake_auth_token": "house-key" }),
    )
    .await;
    let (status, answer) = call(&client, &core.url, "/api/v1/wake/status", Some(&knight)).await;
    assert_eq!(status, 200);
    assert_eq!(answer["state"], "answering");
    let text = answer.to_string();
    assert!(
        !text.contains("house-key"),
        "no token in the answer: {text}"
    );
    assert!(!text.contains("127.0.0.1"), "no URL in the answer: {text}");
    let knocks = log.lock().unwrap().clone();
    assert_eq!(knocks.len(), 1, "exactly one probe: {knocks:?}");
    assert_eq!(knocks[0].0, "GET", "the probe never publishes");
    assert!(
        knocks[0].1.contains("house-key"),
        "the probe presents the house key"
    );
    drop(core);

    // An ntfy that refuses the key.
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let (ntfy, _log) = spawn_ntfy(401).await;
    let core = spawn_core(
        dir.path(),
        json!({ "wake_base_url": ntfy, "wake_auth_token": "house-key" }),
    )
    .await;
    let (status, answer) = call(&client, &core.url, "/api/v1/wake/status", Some(&knight)).await;
    assert_eq!(status, 200);
    assert_eq!(answer["state"], "key_not_accepted");
    drop(core);

    // A closed port: not answering.
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let core = spawn_core(dir.path(), json!({ "wake_base_url": "http://127.0.0.1:9" })).await;
    let (status, answer) = call(&client, &core.url, "/api/v1/wake/status", Some(&knight)).await;
    assert_eq!(status, 200);
    assert_eq!(answer["state"], "not_answering");
    drop(core);
}
