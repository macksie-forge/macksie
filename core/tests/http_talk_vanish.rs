//! VANISHING MESSAGES over HTTP (EXPANSION.md §1; KIDS-MODE.md
//! §2, space 1): a sender lights one of the three fuses and the
//! words stand with the fuse written on them, for both sides to
//! read; a fuse that is not one of the three is refused in the
//! shared sentence; a vanishing message offered in the family
//! version is refused whole and records nothing; and a plain
//! message carries no fuse fields at all, exactly as before
//! vanishing existed. Expiry itself — the sweep deleting the
//! record and its recording — is pinned at the store, where the
//! house tests drive the clock by hand (`core/src/messages.rs`);
//! this suite pins the roads. Lab accounts only; temp state
//! only; accounts.json untouched.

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
    let pubkey = base64::Engine::encode(
        &base64::engine::general_purpose::STANDARD,
        [7u8; 32],
    );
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

fn seed_invitee(dir: &Path, inviter: &str, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    let invite = store.issue_invite(inviter, name, now).expect("issue invite");
    activate(&store, name, &invite.code, now)
}

async fn call(
    client: &reqwest::Client,
    base: &str,
    method: &str,
    path: &str,
    token: &str,
    body: Option<Value>,
) -> (u16, Value) {
    let mut request = match method {
        "GET" => client.get(format!("{base}{path}")),
        _ => client.post(format!("{base}{path}")),
    };
    request = request.bearer_auth(token);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    let value: Value = response.json().await.unwrap_or(Value::Null);
    (status, value)
}

#[tokio::test]
async fn vanishing_over_http_round_trip_refusals_and_family() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_member(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    // The family child is born before the Core starts, as the
    // wire suites seed: the running Core reads the accounts
    // file it was born with.
    let pip = {
        let store = accounts::load_accounts_store(Some(dir.path())).expect("accounts store");
        let brought = store
            .bring_in_child("knight", "pip", 2_015, true, now)
            .expect("bring in child");
        activate(&store, "pip", &brought.code, now)
    };
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();

    // A plain message: no fuse fields anywhere in the answer.
    let (status, sent) = call(
        &client,
        &core.url,
        "POST",
        "/api/v1/talk",
        &knight,
        Some(json!({"to": "dame", "body": "I stay."})),
    )
    .await;
    assert_eq!(status, 200, "{sent}");
    assert!(sent.get("vanish_after_seconds").is_none(), "{sent}");
    assert!(sent.get("vanishes_at_unix").is_none(), "{sent}");

    // A lit fuse: the answer carries the fuse and its moment,
    // and both sides read the words with the fuse written on.
    let (status, sent) = call(
        &client,
        &core.url,
        "POST",
        "/api/v1/talk",
        &knight,
        Some(json!({"to": "dame", "body": "Gone in a day.", "vanish_after_seconds": 86_400})),
    )
    .await;
    assert_eq!(status, 200, "{sent}");
    assert_eq!(sent["vanish_after_seconds"], json!(86_400));
    let vanishes_at = sent["vanishes_at_unix"].as_u64().expect("vanishes_at");
    let sent_at = sent["sent_at_unix"].as_u64().expect("sent_at");
    assert_eq!(vanishes_at, sent_at + 86_400);

    let (status, listed) = call(&client, &core.url, "GET", "/api/v1/talk", &dame, None).await;
    assert_eq!(status, 200, "{listed}");
    let messages = listed["messages"].as_array().expect("messages");
    assert_eq!(messages.len(), 2);
    let lit = messages
        .iter()
        .find(|m| m["body"] == json!("Gone in a day."))
        .expect("the lit message stands for the reader too");
    assert_eq!(lit["vanish_after_seconds"], json!(86_400));
    assert_eq!(lit["vanishes_at_unix"], json!(vanishes_at));

    // A fuse that is not one of the three is refused whole.
    let (status, refused) = call(
        &client,
        &core.url,
        "POST",
        "/api/v1/talk",
        &knight,
        Some(json!({"to": "dame", "body": "Gone in five minutes.", "vanish_after_seconds": 300})),
    )
    .await;
    assert_eq!(status, 400, "{refused}");
    assert!(
        refused["error"]
            .as_str()
            .unwrap_or("")
            .contains("an hour, a day, or a week"),
        "{refused}"
    );

    // The family version: a parent brings a child in, and a
    // vanishing message offered to the child is refused whole —
    // while the child's ordinary words (and words to them)
    // stand exactly as before.
    let (status, refused) = call(
        &client,
        &core.url,
        "POST",
        "/api/v1/talk",
        &knight,
        Some(json!({"to": "pip", "body": "A secret.", "vanish_after_seconds": 3_600})),
    )
    .await;
    assert_eq!(status, 403, "{refused}");
    assert!(
        refused["error"]
            .as_str()
            .unwrap_or("")
            .contains("not part of the family version"),
        "{refused}"
    );
    // Nothing was recorded by the refusal.
    let (status, listed) = call(&client, &core.url, "GET", "/api/v1/talk", &pip, None).await;
    assert_eq!(status, 200, "{listed}");
    assert_eq!(listed["messages"].as_array().expect("messages").len(), 0);
    // And an unfused word to the child stands.
    let (status, sent) = call(
        &client,
        &core.url,
        "POST",
        "/api/v1/talk",
        &knight,
        Some(json!({"to": "pip", "body": "Supper at six."})),
    )
    .await;
    assert_eq!(status, 200, "{sent}");
    let _ = dame;
}
