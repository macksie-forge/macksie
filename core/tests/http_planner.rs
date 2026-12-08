//! LISTS & HABITS over HTTP (founder directive 2026-11-29):
//! one Core on the wire walking a member's planner — lists
//! founded per domain, the full item life with a repeat
//! birthing its next instance, a habits list read by its days
//! — plus the privacy law: a second member's lists are
//! invisible and unreadable at every road, answered with the
//! same 404 as an id that does not stand. The reminder sweep's
//! once-only knock is proven in the store's own tests
//! (`planner::tests::the_sweep_knocks_once_for_a_due_item`,
//! against a stub ntfy); here the wire pins that a due item's
//! remind time rests on the item and its reminded state starts
//! unspent. Lab accounts only; temp state only.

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

/// The YYYY-MM-DD stamp of the UTC day AFTER the day holding
/// `now` — a tiny civil-from-days helper, so the offered-day
/// wire test can name a member day one ahead of the server's.
fn day_after_today(now: u64) -> String {
    let days = (now / 86_400) as i64 + 1;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    format!("{year:04}-{month:02}-{day:02}")
}

#[tokio::test]
async fn planner_walk_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // No session, no planner: the roads refuse the anonymous.
    let (status, _) = call(&client, base, "GET", "/api/v1/planner/lists", None, None).await;
    assert_eq!(status, 401);

    // Dame's planner starts empty, and stays hers alone.
    let (status, mine) = call(
        &client,
        base,
        "GET",
        "/api/v1/planner/lists",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(mine["lists"].as_array().expect("lists").len(), 0);

    // Knight founds the founder's shape: a Bills list and a
    // Habits list.
    let (status, bills) = call(
        &client,
        base,
        "POST",
        "/api/v1/planner/lists",
        Some(&knight),
        Some(json!({ "name": "Bills", "kind": "list" })),
    )
    .await;
    assert_eq!(status, 200, "{bills}");
    assert_eq!(bills["name"], "Bills");
    assert_eq!(bills["kind"], "list");
    assert_eq!(bills["open"], 0);
    let bills_id = bills["id"].as_str().expect("list id").to_string();
    let (status, habits) = call(
        &client,
        base,
        "POST",
        "/api/v1/planner/lists",
        Some(&knight),
        Some(json!({ "name": "Habits", "kind": "habits" })),
    )
    .await;
    assert_eq!(status, 200, "{habits}");
    let habits_id = habits["id"].as_str().expect("list id").to_string();
    // A kind that is neither word refuses in a plain sentence.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/planner/lists",
        Some(&knight),
        Some(json!({ "name": "Chores", "kind": "chores" })),
    )
    .await;
    assert_eq!(status, 400);
    assert!(
        refusal["error"]
            .as_str()
            .expect("error")
            .contains("list or habits"),
        "{refusal}"
    );

    // Knight's lists read back with their open counts; dame's
    // reading still stands empty.
    let (status, mine) = call(
        &client,
        base,
        "GET",
        "/api/v1/planner/lists",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(mine["lists"].as_array().expect("lists").len(), 2);
    let (status, hers) = call(
        &client,
        base,
        "GET",
        "/api/v1/planner/lists",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(hers["lists"].as_array().expect("lists").len(), 0);

    // An item with a due, a reminder, and a daily repeat. The
    // reminder rests on the item, unspent.
    let due = now + 10_000;
    let (status, item) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/lists/{bills_id}/items"),
        Some(&knight),
        Some(json!({
            "words": "take the tablet",
            "due_at": due,
            "remind_at": due - 3_600,
            "repeat": "daily",
        })),
    )
    .await;
    assert_eq!(status, 200, "{item}");
    assert_eq!(item["done"], false);
    assert_eq!(item["due_at"], due);
    assert_eq!(item["remind_at"], due - 3_600);
    assert_eq!(item["repeat"], "daily");
    let item_id = item["id"].as_str().expect("item id").to_string();

    // Dame at every planner road with knight's ids: the
    // no-oracle 404, the same as an id that does not stand.
    for (method, path, body) in [
        ("GET", format!("/api/v1/planner/lists/{bills_id}"), None),
        (
            "POST",
            format!("/api/v1/planner/lists/{bills_id}/items"),
            Some(json!({ "words": "sneak" })),
        ),
        (
            "POST",
            format!("/api/v1/planner/lists/{bills_id}/rename"),
            Some(json!({ "name": "Taken" })),
        ),
        (
            "POST",
            format!("/api/v1/planner/lists/{bills_id}/remove"),
            None,
        ),
        (
            "POST",
            format!("/api/v1/planner/items/{item_id}/done"),
            None,
        ),
        (
            "POST",
            format!("/api/v1/planner/items/{item_id}/undone"),
            None,
        ),
        (
            "POST",
            format!("/api/v1/planner/items/{item_id}/remove"),
            None,
        ),
        (
            "GET",
            "/api/v1/planner/lists/no-such-list".to_string(),
            None,
        ),
    ] {
        let (status, _) = call(&client, base, method, &path, Some(&dame), body).await;
        assert_eq!(status, 404, "dame at {method} {path}");
    }
    // And knight's list stands untouched by all of it.
    let (status, detail) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/planner/lists/{bills_id}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(detail["list"]["name"], "Bills");
    assert_eq!(detail["list"]["open"], 1);
    assert_eq!(detail["items"].as_array().expect("items").len(), 1);

    // Done: the instance stands done and the next is born a
    // day later, reminder riding the same step.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{item_id}/done"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["item"]["done"], true);
    let next = &answer["next"];
    assert_eq!(next["words"], "take the tablet");
    assert_eq!(next["done"], false);
    assert_eq!(next["due_at"], due + 86_400);
    assert_eq!(next["remind_at"], due - 3_600 + 86_400);
    let next_id = next["id"].as_str().expect("next id").to_string();

    // Undone clears the first instance; removing the born
    // instance leaves the list with one open item.
    let (status, item) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{item_id}/undone"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(item["done"], false);
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{next_id}/remove"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let (status, detail) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/planner/lists/{bills_id}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(detail["items"].as_array().expect("items").len(), 1);
    assert_eq!(detail["list"]["open"], 1);

    // The habits list: an item marked done stamps today, and
    // marking it again in the same day counts once.
    let (status, habit) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/lists/{habits_id}/items"),
        Some(&knight),
        Some(json!({ "words": "push-ups" })),
    )
    .await;
    assert_eq!(status, 200, "{habit}");
    assert_eq!(habit["done_today"], false);
    assert_eq!(habit["days"].as_array().expect("days").len(), 0);
    let habit_id = habit["id"].as_str().expect("habit id").to_string();
    // A habit refuses a repeat in plain words.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/lists/{habits_id}/items"),
        Some(&knight),
        Some(json!({ "words": "walk", "repeat": "daily" })),
    )
    .await;
    assert_eq!(status, 400);
    assert!(
        refusal["error"]
            .as_str()
            .expect("error")
            .contains("does not repeat"),
        "{refusal}"
    );
    for _ in 0..2 {
        let (status, answer) = call(
            &client,
            base,
            "POST",
            &format!("/api/v1/planner/items/{habit_id}/done"),
            Some(&knight),
            None,
        )
        .await;
        assert_eq!(status, 200, "{answer}");
        assert_eq!(answer["item"]["done_today"], true);
        assert_eq!(answer["item"]["days"].as_array().expect("days").len(), 1);
        assert_eq!(answer["next"], Value::Null);
    }
    let (status, detail) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/planner/lists/{habits_id}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(detail["list"]["open"], 0);
    assert_eq!(detail["items"][0]["done_today"], true);
    // The stamp is a YYYY-MM-DD day.
    let stamp = detail["items"][0]["days"][0].as_str().expect("stamp");
    assert_eq!(stamp.len(), 10);
    assert_eq!(&stamp[4..5], "-");
    assert_eq!(&stamp[7..8], "-");

    // Rename, then remove: the list and its items go together,
    // and the road answers 404 after.
    let (status, renamed) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/lists/{habits_id}/rename"),
        Some(&knight),
        Some(json!({ "name": "Habits and health" })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(renamed["name"], "Habits and health");
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/lists/{habits_id}/remove"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let (status, _) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/planner/lists/{habits_id}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 404);
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{habit_id}/done"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 404);

    // planner.json rests owner-only in the state dir.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.path().join("planner.json"))
            .expect("planner file")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

/// The member's day over the wire: a habit marked done with
/// `?today=` naming the UTC day after the server's today is
/// stamped with THAT day — the day where the member is — and
/// reads back done by the same offered day. The same detail
/// without the word still answers: the standing anchor (or
/// the UTC fallback) carries old clients.
#[tokio::test]
async fn planner_habit_done_by_the_members_offered_day_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    let (status, habits) = call(
        &client,
        base,
        "POST",
        "/api/v1/planner/lists",
        Some(&knight),
        Some(json!({ "name": "Habits", "kind": "habits" })),
    )
    .await;
    assert_eq!(status, 200, "{habits}");
    let habits_id = habits["id"].as_str().expect("list id").to_string();
    let (status, habit) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/lists/{habits_id}/items"),
        Some(&knight),
        Some(json!({ "words": "push-ups" })),
    )
    .await;
    assert_eq!(status, 200, "{habit}");
    let habit_id = habit["id"].as_str().expect("habit id").to_string();

    // The member's phone says tomorrow: the stamp is the
    // offered day, not the server's UTC day.
    let offered = day_after_today(now);
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{habit_id}/done?today={offered}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["item"]["days"], json!([offered]));
    assert_eq!(answer["item"]["done_today"], true);

    // Read back with the same offered day: the stamp stands
    // and the habit reads done today, the list closed.
    let (status, detail) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/planner/lists/{habits_id}?today={offered}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(detail["items"][0]["days"], json!([offered]));
    assert_eq!(detail["items"][0]["done_today"], true);
    assert_eq!(detail["list"]["open"], 0);

    // Without the word the road still answers 200 — the
    // fallback chain (anchor, else UTC) carries old clients.
    let (status, _detail) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/planner/lists/{habits_id}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
}
