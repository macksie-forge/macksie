//! Run7 LaneA: member notifications, planner edit road, and habit
//! weekdays over HTTP. Two lab members; temp state only.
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
    let l = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let p = l.local_addr().expect("addr").port();
    drop(l);
    p
}
async fn spawn_core(dir: &Path) -> RunningCore {
    let port = free_port().await;
    let config = json!({"listen_address":"127.0.0.1","listen_port":port,"lan_enabled":false,"mesh_enabled":false});
    std::fs::write(dir.join("core.json"), config.to_string()).expect("core.json");
    let handle = macksie_core::start(Some(dir.to_path_buf()), "linux-desktop")
        .await
        .expect("start");
    let core = RunningCore {
        url: format!("http://127.0.0.1:{port}"),
        _handle: handle,
    };
    let client = reqwest::Client::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    loop {
        if let Ok(r) = client.get(format!("{}/health", core.url)).send().await {
            if r.status() == 200 {
                break;
            }
        }
        assert!(std::time::Instant::now() < deadline, "core never woke");
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    core
}
fn activate(store: &accounts::AccountsStore, name: &str, code: &str, now: u64) -> String {
    let ticket = store.begin_activation(name, code, now).expect("begin");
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
        .expect("complete")
        .access_token
}
fn seed_founder(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("store");
    store.seed_account(name, now).expect("seed");
    store.mark_founding(name, now).expect("founding");
    let code = store.issue_code(name, now).expect("code");
    activate(&store, name, &code, now)
}
fn seed_invitee(dir: &Path, inviter: &str, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("store");
    let invite = store.issue_invite(inviter, name, now).expect("invite");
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
    let mut req = match method {
        "GET" => client.get(format!("{base}{path}")),
        _ => client.post(format!("{base}{path}")),
    };
    if let Some(t) = token {
        req = req.bearer_auth(t);
    }
    if let Some(b) = body {
        req = req.json(&b);
    }
    let resp = req.send().await.expect("request");
    let status = resp.status().as_u16();
    let parsed: Value = resp.json().await.unwrap_or(Value::Null);
    (status, parsed)
}

#[tokio::test]
async fn member_notifications_are_owner_scoped_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    // Seed the notification store file before the Core loads it.
    let items = json!({"items":[
        {"id":"n-knight-1","kind":"reminder","owner":"knight","source_identity":"knight","summary":"Reminder: pay rent","payload":{"list_id":"l1","item_id":"i1"},"created_at_unix":100,"read":false},
        {"id":"n-knight-2","kind":"note","owner":"knight","source_identity":"dame","summary":"second","payload":{},"created_at_unix":200,"read":false},
        {"id":"n-dame-1","kind":"reminder","owner":"dame","source_identity":"dame","summary":"Reminder: her thing","payload":{},"created_at_unix":300,"read":false},
        {"id":"n-legacy","kind":"note","source_identity":"x","summary":"legacy","payload":{},"created_at_unix":50,"read":false}
    ]});
    std::fs::write(dir.path().join("notifications.json"), items.to_string())
        .expect("seed notifications");
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // Anonymous refused.
    let (s, _) = call(&client, base, "GET", "/api/v1/notifications", None, None).await;
    assert_eq!(s, 401);
    // Knight sees only his own, newest first.
    let (s, list) = call(
        &client,
        base,
        "GET",
        "/api/v1/notifications",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(s, 200, "{list}");
    let arr = list.as_array().expect("array");
    assert_eq!(arr.len(), 2);
    assert_eq!(arr[0]["id"], "n-knight-2");
    assert_eq!(arr[1]["id"], "n-knight-1");
    assert_eq!(arr[1]["owner"], "knight");
    // Dame sees only hers.
    let (s, list) = call(
        &client,
        base,
        "GET",
        "/api/v1/notifications",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(s, 200);
    assert_eq!(list.as_array().expect("array").len(), 1);
    // Cross-member read/dismiss: same 404 + same sentence as a nonexistent id.
    let (s1, b1) = call(
        &client,
        base,
        "POST",
        "/api/v1/notifications/n-knight-1/read",
        Some(&dame),
        None,
    )
    .await;
    let (s2, b2) = call(
        &client,
        base,
        "POST",
        "/api/v1/notifications/no-such/read",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(s1, 404);
    assert_eq!(s2, 404);
    assert_eq!(b1, b2);
    assert!(
        b1["error"]
            .as_str()
            .expect("error")
            .contains("That notification is no longer there"),
        "{b1}"
    );
    let (s1, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/notifications/n-knight-1/dismiss",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(s1, 404);
    // Owner read + dismiss work.
    let (s, n) = call(
        &client,
        base,
        "POST",
        "/api/v1/notifications/n-knight-1/read",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(s, 200, "{n}");
    assert_eq!(n["read"], true);
    let (s, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/notifications/n-knight-1/dismiss",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(s, 200);
    let (_s, list) = call(
        &client,
        base,
        "GET",
        "/api/v1/notifications",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(list.as_array().expect("array").len(), 1);
    // Local (node token) road: legacy visible, dame's not in the local list.
    let node = std::fs::read_to_string(dir.path().join("auth-token")).expect("auth-token");
    let node = node.trim();
    let (s, list) = call(
        &client,
        base,
        "GET",
        "/api/v1/notifications",
        Some(node),
        None,
    )
    .await;
    assert_eq!(s, 200, "{list}");
    let arr = list.as_array().expect("array");
    assert!(arr.iter().any(|n| n["id"] == "n-legacy"), "{list}");
    assert!(!arr.iter().any(|n| n["id"] == "n-dame-1"), "{list}");
    // Local mark-read works for the legacy entry.
    let (s, n) = call(
        &client,
        base,
        "POST",
        "/api/v1/notifications/n-legacy/read",
        Some(node),
        None,
    )
    .await;
    assert_eq!(s, 200, "{n}");
    assert_eq!(n["read"], true);
}

#[tokio::test]
async fn planner_edit_road_and_weekdays_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    let (s, bills) = call(
        &client,
        base,
        "POST",
        "/api/v1/planner/lists",
        Some(&knight),
        Some(json!({"name":"Bills","kind":"list"})),
    )
    .await;
    assert_eq!(s, 200, "{bills}");
    let bills_id = bills["id"].as_str().expect("id").to_string();
    let (s, item) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/lists/{bills_id}/items"),
        Some(&knight),
        Some(json!({"words":"pay rent","remind_at": now+1000})),
    )
    .await;
    assert_eq!(s, 200, "{item}");
    let item_id = item["id"].as_str().expect("id").to_string();
    assert_eq!(item["weekdays"], json!([]));

    // Dame editing knight's item: no-oracle 404, same as nonexistent.
    let (s1, b1) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{item_id}/edit"),
        Some(&dame),
        Some(json!({"words":"sneak"})),
    )
    .await;
    let (s2, b2) = call(
        &client,
        base,
        "POST",
        "/api/v1/planner/items/no-such/edit",
        Some(&dame),
        Some(json!({"words":"sneak"})),
    )
    .await;
    assert_eq!(s1, 404);
    assert_eq!(s2, 404);
    assert_eq!(b1, b2);

    // Knight edits words + due; validation mirrors creation.
    let (s, edited) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{item_id}/edit"),
        Some(&knight),
        Some(json!({"words":"pay the rent","due_at": now+5000})),
    )
    .await;
    assert_eq!(s, 200, "{edited}");
    assert_eq!(edited["words"], "pay the rent");
    assert_eq!(edited["due_at"], now + 5000);
    assert_eq!(edited["done"], false);
    let (s, refusal) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{item_id}/edit"),
        Some(&knight),
        Some(json!({"repeat":"hourly"})),
    )
    .await;
    assert_eq!(s, 400);
    assert!(
        refusal["error"]
            .as_str()
            .expect("e")
            .contains("never, daily, or weekly"),
        "{refusal}"
    );
    let (s, refusal) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{item_id}/edit"),
        Some(&knight),
        Some(json!({"weekdays":[1,3]})),
    )
    .await;
    assert_eq!(s, 400);
    assert!(
        refusal["error"]
            .as_str()
            .expect("e")
            .contains("Weekdays belong to habits"),
        "{refusal}"
    );
    // Clearing due_at with an explicit null works.
    let (s, edited) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{item_id}/edit"),
        Some(&knight),
        Some(json!({"due_at": null})),
    )
    .await;
    assert_eq!(s, 200, "{edited}");
    assert_eq!(edited["due_at"], Value::Null);

    // Habits: create with weekdays, read back, edit pattern.
    let (s, habits) = call(
        &client,
        base,
        "POST",
        "/api/v1/planner/lists",
        Some(&knight),
        Some(json!({"name":"Habits","kind":"habits"})),
    )
    .await;
    assert_eq!(s, 200);
    let habits_id = habits["id"].as_str().expect("id").to_string();
    let (s, habit) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/lists/{habits_id}/items"),
        Some(&knight),
        Some(json!({"words":"gym","weekdays":[1,3,5]})),
    )
    .await;
    assert_eq!(s, 200, "{habit}");
    assert_eq!(habit["weekdays"], json!([1, 3, 5]));
    let habit_id = habit["id"].as_str().expect("id").to_string();
    let (s, _refusal) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/lists/{habits_id}/items"),
        Some(&knight),
        Some(json!({"words":"bad","weekdays":[7]})),
    )
    .await;
    assert_eq!(s, 400);
    let (s, edited) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{habit_id}/edit"),
        Some(&knight),
        Some(json!({"weekdays":[2,4]})),
    )
    .await;
    assert_eq!(s, 200, "{edited}");
    assert_eq!(edited["weekdays"], json!([2, 4]));
    let (s, refusal) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{habit_id}/edit"),
        Some(&knight),
        Some(json!({"repeat":"daily"})),
    )
    .await;
    assert_eq!(s, 400);
    assert!(
        refusal["error"]
            .as_str()
            .expect("e")
            .contains("does not repeat"),
        "{refusal}"
    );
    // Plain list creation with weekdays is rejected too.
    let (s, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/lists/{bills_id}/items"),
        Some(&knight),
        Some(json!({"words":"plain","weekdays":[1]})),
    )
    .await;
    assert_eq!(s, 400);
}
