//! The public Library shelf over HTTP (app-gaps brief 5,
//! Branch A): the Core reads the entrance's public shelf through
//! a cached reader and serves it on /api/v1/library/shelf.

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

/// A stub entrance serving the porch's own shelf shape.
async fn spawn_entrance() -> (String, Arc<Mutex<u32>>) {
    let hits = Arc::new(Mutex::new(0_u32));
    let hits_clone = hits.clone();
    let app = axum::Router::new().route(
        "/api/v1/library",
        axum::routing::get(move || {
            let hits = hits_clone.clone();
            async move {
                *hits.lock().unwrap() += 1;
                axum::Json(json!({
                    "ok": true,
                    "shelf": [
                        { "id": "alice-in-wonderland", "kind": "book", "title": "Alice's Adventures in Wonderland", "author": "Lewis Carroll", "year": 1865, "license": "Public domain", "source": "https://www.gutenberg.org/ebooks/11", "sourceName": "Project Gutenberg", "checked": "2026-11-28" },
                        { "id": "a-fable", "kind": "sound", "title": "A Fable, Read Aloud", "author": "A. Reader", "year": 1911, "license": "Public domain", "source": "https://example.org/fable", "sourceName": "LibriVox", "checked": "2026-11-28" }
                    ],
                }))
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind stub");
    let address = listener.local_addr().expect("stub address");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve stub");
    });
    (format!("http://{address}"), hits)
}

#[tokio::test]
async fn the_public_shelf_rides_the_cached_reader() {
    let now = now_unix();
    let client = reqwest::Client::new();

    // Unconfigured house: an empty shelf, honestly counted.
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let core = spawn_core(dir.path(), json!({})).await;
    let (status, answer) = call(&client, &core.url, "/api/v1/library/shelf", Some(&knight)).await;
    assert_eq!(status, 200);
    assert_eq!(answer["count"], 0);
    let (status, _) = call(&client, &core.url, "/api/v1/library/shelf", None).await;
    assert_eq!(status, 401, "no session, no shelf");
    drop(core);

    // Configured: the porch's rows, and one fetch serves two asks.
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let (entrance, hits) = spawn_entrance().await;
    let core = spawn_core(dir.path(), json!({ "entrance_base_url": entrance })).await;
    for _ in 0..2 {
        let (status, answer) =
            call(&client, &core.url, "/api/v1/library/shelf", Some(&knight)).await;
        assert_eq!(status, 200);
        assert_eq!(answer["count"], 2);
        assert_eq!(
            answer["shelf"][0]["title"],
            "Alice's Adventures in Wonderland"
        );
        assert_eq!(answer["shelf"][0]["source_name"], "Project Gutenberg");
        assert_eq!(answer["shelf"][1]["kind"], "sound");
    }
    assert_eq!(*hits.lock().unwrap(), 1, "the second ask rode the cache");
    drop(core);
}
