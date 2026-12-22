//! The Plaza feed over its real roads (2026-12-18): visitors read only
//! Everyone posts and cannot write; a member posts to Everyone, Kin, a
//! circle or only themselves, and each reaches exactly its people.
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
    if method == "DELETE" {
        request = client.delete(format!("{base}{path}"));
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    let parsed: Value = response.json().await.unwrap_or(Value::Null);
    (status, parsed)
}

#[tokio::test]
async fn the_plaza_feed_reaches_exactly_each_audience() {
    let dir = TempDir::new().expect("temp dir");
    let now = now_unix();
    let ann = seed_founder(dir.path(), "labann", now);
    let bob = seed_founder(dir.path(), "labbob", now);
    let cat = seed_founder(dir.path(), "labcat", now);
    let core = spawn_core(dir.path(), json!({})).await;
    let c = reqwest::Client::new();
    let u = &core.url;

    let (status, body) = call(&c, u, "GET", "/api/v1/square", None, None).await;
    assert_eq!(status, 200, "visitors may read: {body}");
    assert_eq!(body["me"], Value::Null);
    let (status, _) = call(
        &c,
        u,
        "POST",
        "/api/v1/square/posts",
        None,
        Some(json!({ "body": "hi" })),
    )
    .await;
    assert_eq!(status, 401, "visitors read, members post");
    let (status, _) = call(&c, u, "GET", "/api/v1/square", Some("not-a-key"), None).await;
    assert_eq!(
        status, 401,
        "a stale key is told to sign in again, not shown a visitor's feed"
    );

    let (status, body) = call(
        &c,
        u,
        "POST",
        "/api/v1/square/circles",
        Some(&ann),
        Some(json!({ "name": "Family", "members": ["labbob"] })),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    let circle = body["circle"]["id"]
        .as_str()
        .expect("circle id")
        .to_string();
    let (status, _) = call(
        &c,
        u,
        "POST",
        "/api/v1/square/circles",
        Some(&ann),
        Some(json!({ "name": "X", "members": ["nobody-here"] })),
    )
    .await;
    assert_eq!(status, 400, "circles hold real members only");

    for (words, audience) in [
        ("to all", json!({ "audience": "everyone" })),
        ("to kin", json!({ "audience": "kin" })),
        (
            "to family",
            json!({ "audience": "circle", "circle": circle }),
        ),
        ("to me", json!({ "audience": "only_me" })),
    ] {
        let mut post = audience;
        post["body"] = json!(words);
        post["attachments"] =
            json!([{ "kind": "link", "url": "https://example.com/x", "title": "X" }]);
        let (status, body) = call(
            &c,
            u,
            "POST",
            "/api/v1/square/posts",
            Some(&ann),
            Some(post),
        )
        .await;
        assert_eq!(status, 200, "{body}");
    }
    let (status, _) = call(&c, u, "POST", "/api/v1/square/posts", Some(&ann), Some(json!({ "body": "x", "attachments": [{ "kind": "link", "url": "javascript:alert(1)" }] }))).await;
    assert_eq!(status, 400, "only web links and Macksie pages");

    let seen = |body: &Value| {
        body["posts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["body"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    let (_, body) = call(&c, u, "GET", "/api/v1/square", None, None).await;
    assert_eq!(seen(&body), vec!["to all"]);
    let (_, body) = call(&c, u, "GET", "/api/v1/square", Some(&cat), None).await;
    assert_eq!(seen(&body), vec!["to all"]);
    let (_, body) = call(&c, u, "GET", "/api/v1/square", Some(&bob), None).await;
    assert_eq!(seen(&body), vec!["to family", "to kin", "to all"]);
    assert!(
        body["posts"][0]["audience"]["circle"].is_null(),
        "only the author learns which circle"
    );
    let (_, body) = call(&c, u, "GET", "/api/v1/square", Some(&ann), None).await;
    assert_eq!(seen(&body).len(), 4);
    assert_eq!(body["circles"][0]["name"], "Family");

    let first = body["posts"][3]["id"].as_str().unwrap().to_string();
    let (status, body) = call(
        &c,
        u,
        "POST",
        &format!("/api/v1/square/posts/{first}/cheer"),
        Some(&cat),
        Some(json!({})),
    )
    .await;
    assert_eq!((status, body["post"]["cheers"].as_u64()), (200, Some(1)));
    let (status, body) = call(
        &c,
        u,
        "POST",
        &format!("/api/v1/square/posts/{first}/comments"),
        Some(&cat),
        Some(json!({ "body": "nice" })),
    )
    .await;
    assert_eq!(
        (status, body["post"]["comments"][0]["body"].as_str()),
        (200, Some("nice"))
    );
    let (status, _) = call(
        &c,
        u,
        "DELETE",
        &format!("/api/v1/square/posts/{first}"),
        Some(&cat),
        None,
    )
    .await;
    assert_eq!(status, 403, "only its author takes a post down");
    let (status, _) = call(
        &c,
        u,
        "DELETE",
        &format!("/api/v1/square/posts/{first}"),
        Some(&ann),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert!(
        dir.path().join("square.json").exists(),
        "the Plaza is kept in the Core's own folder"
    );
}
