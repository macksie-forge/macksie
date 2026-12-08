//! Run7 LaneD: the founder's actual habit set, end to end.
//!
//! The founder's habit set (from his Google Tasks / Habits setup,
//! MEMORY 2026-11-29) modelled as ONE habits list for one lab
//! member, over the real planner / notification roads:
//!
//!   - "Push-ups"                          daily, morning reminder
//!   - "Brush teeth — morning"             daily, morning reminder
//!   - "Brush teeth and floss — night"     daily, evening reminder
//!   - "Wash face — night"                 daily, evening reminder
//!   - "Walk 10–20 minutes"                daily, daytime reminder
//!   - "Workout — 15-minute circuit"       Mon/Wed/Fri, late-afternoon
//!
//! Proofs:
//!  1. The whole set is created with its patterns/reminders over
//!     HTTP; a second lab member sees none of it at any road
//!     (list, detail, add, done, undone, remove, edit, rename,
//!     remove-list) — the same 404 body as an id that does not
//!     stand (no oracle).
//!  2. Completing "Push-ups" today stamps today and ONLY today:
//!     tomorrow it stands un-done again, and its reminder still
//!     fires the next day (sweep proof in the store-level test).
//!  3. The workout knocks on a Monday and a Wednesday but NOT on
//!     a Tuesday (sweep driven with explicit clocks, lane A's
//!     idiom: `knock_due_reminders_with_notifications` against a
//!     stub ntfy — never a real sleep for the weekday logic).
//!  4. A fired reminder produces exactly ONE notification in the
//!     owner's member inbox (kind "reminder", the item's words in
//!     the summary), zero in the second member's inbox, and a
//!     second sweep the same day produces no duplicate — proven
//!     at store level AND over HTTP against a spawned Core whose
//!     wake publisher points at a local stub (its own 60 s sweep
//!     is polled, bounded).
//!  5. Editing the workout's weekdays via the edit road changes
//!     the pattern the roads report, and the sweep follows the
//!     edited pattern (Tue/Thu knock after the edit).
//!
//! Lab accounts only; temp state only. No founder data, no real
//! Google Tasks/Calendar, no pre-existing account is touched.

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
    spawn_core_with_wake(dir, None).await
}

async fn spawn_core_with_wake(dir: &Path, wake_base_url: Option<String>) -> RunningCore {
    let port = free_port().await;
    let mut config = json!({
        "listen_address": "127.0.0.1",
        "listen_port": port,
        "lan_enabled": false,
        "mesh_enabled": false,
    });
    if let Some(url) = wake_base_url {
        config["wake_base_url"] = json!(url);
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

/// Civil-from-days (same math as the planner's own stamps), so
/// the tests can name member days around the real clock.
fn stamp_at(days_since_epoch: i64) -> String {
    let z = days_since_epoch + 719_468;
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

const DAY: u64 = 86_400;
/// Seconds into the day for each founder reminder time.
const T_MORNING: u64 = 7 * 3600 + 30 * 60; // 07:30 push-ups
const T_MORNING_BRUSH: u64 = 7 * 3600 + 35 * 60; // 07:35 brush (morning)
const T_WALK: u64 = 12 * 3600 + 30 * 60; // 12:30 walk
const T_WORKOUT: u64 = 17 * 3600; // 17:00 workout
const T_NIGHT_BRUSH: u64 = 21 * 3600 + 30 * 60; // 21:30 brush + floss
const T_NIGHT_WASH: u64 = 21 * 3600 + 35 * 60; // 21:35 wash face

/// The founder's set: (words, seconds-into-day of the reminder,
/// weekdays — empty means every day).
fn founder_set() -> Vec<(&'static str, u64, Vec<u8>)> {
    vec![
        ("Push-ups", T_MORNING, vec![]),
        ("Brush teeth — morning", T_MORNING_BRUSH, vec![]),
        ("Brush teeth and floss — night", T_NIGHT_BRUSH, vec![]),
        ("Wash face — night", T_NIGHT_WASH, vec![]),
        ("Walk 10–20 minutes", T_WALK, vec![]),
        ("Workout — 15-minute circuit", T_WORKOUT, vec![1, 3, 5]),
    ]
}

async fn create_habits_list(client: &reqwest::Client, base: &str, token: &str) -> String {
    let (status, list) = call(
        client,
        base,
        "POST",
        "/api/v1/planner/lists",
        Some(token),
        Some(json!({ "name": "Habits", "kind": "habits" })),
    )
    .await;
    assert_eq!(status, 200, "{list}");
    assert_eq!(list["kind"], "habits");
    list["id"].as_str().expect("list id").to_string()
}

async fn add_item(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    list_id: &str,
    words: &str,
    remind_at: u64,
    weekdays: &[u8],
) -> Value {
    let (status, item) = call(
        client,
        base,
        "POST",
        &format!("/api/v1/planner/lists/{list_id}/items"),
        Some(token),
        Some(json!({ "words": words, "remind_at": remind_at, "weekdays": weekdays })),
    )
    .await;
    assert_eq!(status, 200, "{item}");
    item
}

// ----------------------------------------------------------------
// Proof 1: the whole founder set over HTTP + total privacy.
// ----------------------------------------------------------------
#[tokio::test]
async fn founder_set_creates_over_http_and_is_invisible_to_a_second_member() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "habitknight", now);
    let dame = seed_invitee(dir.path(), "habitknight", "habitdame", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let midnight = now - (now % DAY);

    let habits_id = create_habits_list(&client, base, &knight).await;

    // The whole set, each with its pattern and reminder time.
    let mut ids: Vec<String> = Vec::new();
    for (words, offset, weekdays) in founder_set() {
        let item = add_item(
            &client,
            base,
            &knight,
            &habits_id,
            words,
            midnight + offset,
            &weekdays,
        )
        .await;
        assert_eq!(item["words"], words);
        assert_eq!(item["remind_at"], midnight + offset, "{words}");
        assert_eq!(item["weekdays"], json!(weekdays), "{words}");
        assert_eq!(item["done_today"], false);
        assert_eq!(item["days"], json!([]));
        ids.push(item["id"].as_str().expect("item id").to_string());
    }

    // Knight reads the set back whole: six items, six open.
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
    assert_eq!(detail["list"]["open"], 6);
    let items = detail["items"].as_array().expect("items");
    assert_eq!(items.len(), 6);
    let readback: Vec<&str> = items
        .iter()
        .map(|item| item["words"].as_str().expect("words"))
        .collect();
    for (words, _, _) in founder_set() {
        assert!(readback.contains(&words), "missing {words}: {readback:?}");
    }
    let workout = items
        .iter()
        .find(|item| item["words"] == "Workout — 15-minute circuit")
        .expect("workout stands");
    assert_eq!(workout["weekdays"], json!([1, 3, 5]));

    // Dame's own planner is empty…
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
    let (status, inbox) = call(
        &client,
        base,
        "GET",
        "/api/v1/notifications",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(inbox.as_array().expect("inbox").len(), 0);

    // …and every road with knight's ids answers her the
    // no-oracle 404 — byte-identical to an id that does not stand.
    let pushups_id = &ids[0];
    let (s_list, b_list) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/planner/lists/{habits_id}"),
        Some(&dame),
        None,
    )
    .await;
    let (s_ghost_list, b_ghost_list) = call(
        &client,
        base,
        "GET",
        "/api/v1/planner/lists/no-such-list",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(s_list, 404);
    assert_eq!(s_ghost_list, 404);
    assert_eq!(b_list, b_ghost_list, "list road must be oracle-free");

    let (s_item, b_item) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{pushups_id}/done"),
        Some(&dame),
        None,
    )
    .await;
    let (s_ghost_item, b_ghost_item) = call(
        &client,
        base,
        "POST",
        "/api/v1/planner/items/no-such-item/done",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(s_item, 404);
    assert_eq!(s_ghost_item, 404);
    assert_eq!(b_item, b_ghost_item, "item road must be oracle-free");

    let (s_edit, b_edit) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{pushups_id}/edit"),
        Some(&dame),
        Some(json!({ "words": "sneak" })),
    )
    .await;
    let (s_ghost_edit, b_ghost_edit) = call(
        &client,
        base,
        "POST",
        "/api/v1/planner/items/no-such-item/edit",
        Some(&dame),
        Some(json!({ "words": "sneak" })),
    )
    .await;
    assert_eq!(s_edit, 404);
    assert_eq!(s_ghost_edit, 404);
    assert_eq!(b_edit, b_ghost_edit, "edit road must be oracle-free");

    for (method, path, body) in [
        (
            "POST",
            format!("/api/v1/planner/lists/{habits_id}/items"),
            Some(json!({ "words": "sneak" })),
        ),
        (
            "POST",
            format!("/api/v1/planner/lists/{habits_id}/rename"),
            Some(json!({ "name": "Taken" })),
        ),
        (
            "POST",
            format!("/api/v1/planner/lists/{habits_id}/remove"),
            None,
        ),
        (
            "POST",
            format!("/api/v1/planner/items/{pushups_id}/undone"),
            None,
        ),
        (
            "POST",
            format!("/api/v1/planner/items/{pushups_id}/remove"),
            None,
        ),
    ] {
        let (status, _) = call(&client, base, method, &path, Some(&dame), body).await;
        assert_eq!(status, 404, "dame at {method} {path}");
    }

    // Knight's set stands untouched by all of it.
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
    assert_eq!(detail["items"].as_array().expect("items").len(), 6);
    assert_eq!(detail["list"]["open"], 6);
}

// ----------------------------------------------------------------
// Proof 2 (HTTP half): completing Push-ups stamps today ONLY.
// ----------------------------------------------------------------
#[tokio::test]
async fn pushups_done_stamps_today_only_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "habitknight", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    let habits_id = create_habits_list(&client, base, &knight).await;
    let item = add_item(
        &client,
        base,
        &knight,
        &habits_id,
        "Push-ups",
        now - 3600,
        &[],
    )
    .await;
    let pushups_id = item["id"].as_str().expect("item id").to_string();

    let today_days = (now / DAY) as i64;
    let today = stamp_at(today_days);
    let tomorrow = stamp_at(today_days + 1);

    // Done today: the stamp is today, done_today reads true.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{pushups_id}/done?today={today}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["item"]["days"], json!([today]));
    assert_eq!(answer["item"]["done_today"], true);
    assert_eq!(answer["next"], Value::Null);

    // Marking again the same day still counts once.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{pushups_id}/done?today={today}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(answer["item"]["days"], json!([today]));

    // Read by tomorrow: the habit stands un-done again — the
    // occurrence completed, the habit persists — and its stamp
    // set still holds ONLY today.
    let (status, detail) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/planner/lists/{habits_id}?today={tomorrow}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(detail["items"][0]["days"], json!([today]));
    assert_eq!(detail["items"][0]["done_today"], false);
    assert_eq!(detail["list"]["open"], 1);

    // Tomorrow's own completion stamps its own day beside today's.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{pushups_id}/done?today={tomorrow}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(answer["item"]["days"], json!([today, tomorrow]));
    assert_eq!(answer["item"]["done_today"], true);
}

// ----------------------------------------------------------------
// Proof 5 (road half): the edit road moves the workout's weekdays.
// ----------------------------------------------------------------
#[tokio::test]
async fn edit_road_moves_the_workouts_weekdays_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "habitknight", now);
    let dame = seed_invitee(dir.path(), "habitknight", "habitdame", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let midnight = now - (now % DAY);

    let habits_id = create_habits_list(&client, base, &knight).await;
    let item = add_item(
        &client,
        base,
        &knight,
        &habits_id,
        "Workout — 15-minute circuit",
        midnight + T_WORKOUT,
        &[1, 3, 5],
    )
    .await;
    assert_eq!(item["weekdays"], json!([1, 3, 5]));
    let workout_id = item["id"].as_str().expect("item id").to_string();

    // Dame cannot edit it (no-oracle 404, proven in proof 1);
    // knight moves Mon/Wed/Fri to Tue/Thu.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{workout_id}/edit"),
        Some(&dame),
        Some(json!({ "weekdays": [0, 6] })),
    )
    .await;
    assert_eq!(status, 404);
    let (status, edited) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{workout_id}/edit"),
        Some(&knight),
        Some(json!({ "weekdays": [2, 4] })),
    )
    .await;
    assert_eq!(status, 200, "{edited}");
    assert_eq!(edited["weekdays"], json!([2, 4]));
    assert_eq!(edited["words"], "Workout — 15-minute circuit");
    // The reminder time rides untouched through a weekdays edit.
    assert_eq!(edited["remind_at"], midnight + T_WORKOUT);

    // And the pattern reads back from the list detail.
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
    assert_eq!(detail["items"][0]["weekdays"], json!([2, 4]));
}

// ----------------------------------------------------------------
// Proofs 2 (sweep half), 3, 4 (store half), 5 (sweep half):
// the sweep driven with explicit clocks against a stub ntfy,
// exactly lane A's idiom. 2026-01-05 is a Monday.
// ----------------------------------------------------------------
const MON: u64 = 1_767_225_600 + 4 * DAY; // 2026-01-05 00:00 UTC, Monday
const SWEEP_AT: u64 = 23 * 3600; // 23:00 — after every founder reminder

#[tokio::test]
async fn founder_set_sweep_knocks_by_weekday_and_notifies_once_per_day() {
    use macksie_core::notification::NotificationStore;
    use macksie_core::planner::{PlannerStore, knock_due_reminders_with_notifications};
    use macksie_core::wake::{WakePublisher, topic_for_secret};
    use std::sync::{Arc, Mutex as StdMutex};

    // Stub ntfy: captures (topic, body) of every knock.
    let knocks: Arc<StdMutex<Vec<(String, String)>>> = Arc::new(StdMutex::new(Vec::new()));
    let captured = knocks.clone();
    let app = axum::Router::new().route(
        "/{topic}",
        axum::routing::post(
            move |axum::extract::Path(topic): axum::extract::Path<String>, body: String| {
                let captured = captured.clone();
                async move {
                    captured.lock().expect("capture").push((topic, body));
                    "ok"
                }
            },
        ),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("ntfy stub");
    let address = listener.local_addr().expect("address");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve stub");
    });
    let wake = WakePublisher::new(Some(format!("http://{address}")));
    let http = reqwest::Client::new();

    // Lab stores: two members, only habitknight holds the set.
    let adir = TempDir::new().expect("accounts dir");
    let accounts = accounts::load_accounts_store(Some(adir.path())).expect("accounts");
    accounts
        .seed_account("habitknight", 100)
        .expect("seed knight");
    accounts.seed_account("habitdame", 100).expect("seed dame");
    let pdir = TempDir::new().expect("planner dir");
    let planner = PlannerStore::load_from_path(pdir.path().join("planner.json")).expect("planner");
    let ndir = TempDir::new().expect("notifications dir");
    let notifications = NotificationStore::load_from_path(ndir.path().join("notifications.json"))
        .expect("notifications");

    let list = planner
        .create_list("habitknight", "Habits", "habits", 100)
        .expect("habits list");
    let mut workout_id = String::new();
    let mut pushups_id = String::new();
    for (words, offset, weekdays) in founder_set() {
        let item = planner
            .add_item_with_weekdays(
                "habitknight",
                &list.id,
                words,
                None,
                Some(MON + offset),
                None,
                if weekdays.is_empty() {
                    None
                } else {
                    Some(&weekdays)
                },
                100,
            )
            .expect("founder item");
        if words.starts_with("Workout") {
            workout_id = item.id.clone();
        }
        if words == "Push-ups" {
            pushups_id = item.id.clone();
        }
    }

    let summaries = |store: &NotificationStore, owner: &str| -> Vec<String> {
        store
            .list_for_owner(owner)
            .expect("list notifications")
            .iter()
            .map(|n| n.summary.clone())
            .collect()
    };
    let sweep = |now: u64| {
        let planner = &planner;
        let accounts = &accounts;
        let wake = &wake;
        let http = &http;
        let notifications = &notifications;
        async move {
            knock_due_reminders_with_notifications(
                planner,
                accounts,
                wake,
                http,
                now,
                Some(notifications),
            )
            .await
        }
    };

    // MONDAY 23:00 — every habit is due: the five dailies and
    // the workout (Monday is a pattern day). Six knocks, six
    // notifications, all of them knight's, none of them dame's.
    let fired = sweep(MON + SWEEP_AT).await;
    assert_eq!(fired, 6, "monday sweep");
    let mine = notifications.list_for_owner("habitknight").expect("mine");
    assert_eq!(mine.len(), 6);
    for n in &mine {
        assert_eq!(n.kind, "reminder");
        assert_eq!(n.owner, "habitknight");
    }
    let said = summaries(&notifications, "habitknight");
    for (words, _, _) in founder_set() {
        assert!(
            said.contains(&format!("Reminder: {words}")),
            "no notification for {words}: {said:?}"
        );
    }
    assert!(
        notifications
            .list_for_owner("habitdame")
            .expect("hers")
            .is_empty()
    );
    {
        let got = knocks.lock().expect("capture").clone();
        assert_eq!(got.len(), 6, "one knock per fire");
        let secret = accounts.wake_secret("habitknight").expect("secret");
        for (topic, body) in &got {
            assert_eq!(topic, &topic_for_secret(&secret));
            assert_eq!(body, "reminder:due");
        }
    }

    // The same sweep again the same day: nothing fires, no
    // duplicate notification, no second knock. (Proof 4.)
    let fired = sweep(MON + SWEEP_AT + 60).await;
    assert_eq!(fired, 0);
    assert_eq!(
        notifications
            .list_for_owner("habitknight")
            .expect("mine")
            .len(),
        6
    );
    assert_eq!(knocks.lock().expect("capture").len(), 6);

    // Push-ups completed on Monday…
    let (done, _) = planner
        .mark_done("habitknight", &pushups_id, MON + SWEEP_AT, "2026-01-05")
        .expect("done monday");
    assert_eq!(done.days, vec!["2026-01-05".to_string()]);

    // TUESDAY 23:00 — the five dailies knock again (Push-ups
    // included: Monday's stamp does not suppress Tuesday —
    // proof 2's sweep half), the workout does NOT (Tuesday is
    // not a pattern day — proof 3).
    let before = summaries(&notifications, "habitknight").len();
    let fired = sweep(MON + DAY + SWEEP_AT).await;
    assert_eq!(fired, 5, "tuesday sweep: dailies only");
    let after = summaries(&notifications, "habitknight");
    assert_eq!(after.len(), before + 5);
    let workout_notes = after.iter().filter(|s| s.contains("Workout")).count();
    assert_eq!(workout_notes, 1, "workout must not knock on tuesday");
    let pushups_notes = after.iter().filter(|s| s.contains("Push-ups")).count();
    assert_eq!(pushups_notes, 2, "push-ups knocks again on tuesday");

    // WEDNESDAY 23:00 — the workout is back (pattern day), and
    // the dailies knock as ever: six fires. (Proof 3.)
    let fired = sweep(MON + 2 * DAY + SWEEP_AT).await;
    assert_eq!(fired, 6, "wednesday sweep");
    let said = summaries(&notifications, "habitknight");
    assert_eq!(said.iter().filter(|s| s.contains("Workout")).count(), 2);
    assert!(
        notifications
            .list_for_owner("habitdame")
            .expect("hers")
            .is_empty()
    );

    // Proof 5 (sweep half): edit the workout to Tue/Thu. The
    // knock days move with the pattern.
    let edited = planner
        .edit_item(
            "habitknight",
            &workout_id,
            None,
            None,
            None,
            None,
            Some(&[2, 4]),
            MON + 2 * DAY,
        )
        .expect("edit weekdays");
    assert_eq!(edited.weekdays, vec![2, 4]);

    // THURSDAY (4) now knocks; FRIDAY (5, formerly a pattern
    // day) no longer does; the NEXT TUESDAY (2) knocks.
    let fired = sweep(MON + 3 * DAY + SWEEP_AT).await; // Thu Jan 8
    assert_eq!(fired, 6, "thursday sweep after edit: workout included");
    let fired = sweep(MON + 4 * DAY + SWEEP_AT).await; // Fri Jan 9
    assert_eq!(fired, 5, "friday sweep after edit: workout excluded");
    let fired = sweep(MON + 8 * DAY + SWEEP_AT).await; // Tue Jan 13
    assert_eq!(fired, 6, "next tuesday sweep after edit: workout included");
    let said = summaries(&notifications, "habitknight");
    assert_eq!(said.iter().filter(|s| s.contains("Workout")).count(), 4);
    // Every fire knocked exactly once on the stub.
    assert_eq!(
        knocks.lock().expect("capture").len(),
        6 + 5 + 6 + 6 + 5 + 6,
        "knocks track fires one-for-one"
    );
    assert!(
        notifications
            .list_for_owner("habitdame")
            .expect("hers")
            .is_empty()
    );
}

// ----------------------------------------------------------------
// Proof 4 (HTTP half): a fired reminder lands in the owner's
// member inbox over HTTP, exactly once — a spawned Core with its
// wake publisher pointed at a local stub, its own 60 s sweep
// polled (bounded), never dame's inbox.
// ----------------------------------------------------------------
#[tokio::test]
async fn fired_reminder_lands_once_in_the_http_inbox() {
    use std::sync::{Arc, Mutex as StdMutex};

    let knocks: Arc<StdMutex<Vec<(String, String)>>> = Arc::new(StdMutex::new(Vec::new()));
    let captured = knocks.clone();
    let app = axum::Router::new().route(
        "/{topic}",
        axum::routing::post(
            move |axum::extract::Path(topic): axum::extract::Path<String>, body: String| {
                let captured = captured.clone();
                async move {
                    captured.lock().expect("capture").push((topic, body));
                    "ok"
                }
            },
        ),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("ntfy stub");
    let address = listener.local_addr().expect("address");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve stub");
    });

    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "habitknight", now);
    let dame = seed_invitee(dir.path(), "habitknight", "habitdame", now);
    let spawned_at = std::time::Instant::now();
    let core = spawn_core_with_wake(dir.path(), Some(format!("http://{address}"))).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    let habits_id = create_habits_list(&client, base, &knight).await;
    let item = add_item(
        &client,
        base,
        &knight,
        &habits_id,
        "Push-ups",
        now - 120,
        &[],
    )
    .await;
    let pushups_id = item["id"].as_str().expect("item id").to_string();

    // Poll the member inbox until the Core's own sweep fires
    // (its period is 60 s; the first post-creation tick lands
    // within one period). Bounded at 120 s.
    let deadline = std::time::Instant::now() + Duration::from_secs(120);
    let inbox: Value = loop {
        let (status, body) = call(
            &client,
            base,
            "GET",
            "/api/v1/notifications",
            Some(&knight),
            None,
        )
        .await;
        assert_eq!(status, 200);
        if body.as_array().map(|a| a.len()).unwrap_or(0) == 1 {
            break body;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the sweep never landed a notification in the http inbox"
        );
        tokio::time::sleep(Duration::from_secs(2)).await;
    };
    let entries = inbox.as_array().expect("inbox array");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["kind"], "reminder");
    assert_eq!(entries[0]["summary"], "Reminder: Push-ups");
    assert_eq!(entries[0]["owner"], "habitknight");
    assert_eq!(entries[0]["payload"]["item_id"], pushups_id);
    assert_eq!(entries[0]["payload"]["list_id"], habits_id);

    // The knock itself arrived at the stub, content-free, on
    // the owner's own topic.
    {
        let got = knocks.lock().expect("capture").clone();
        assert!(!got.is_empty(), "no knock reached the stub");
        let store = accounts::load_accounts_store(Some(dir.path())).expect("accounts");
        let secret = store.wake_secret("habitknight").expect("secret");
        let topic = macksie_core::wake::topic_for_secret(&secret);
        assert!(
            got.iter().all(|(t, b)| t == &topic && b == "reminder:due"),
            "{got:?}"
        );
    }

    // Dame's inbox stays empty.
    let (status, hers) = call(
        &client,
        base,
        "GET",
        "/api/v1/notifications",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(hers.as_array().expect("inbox").len(), 0);

    // One more full sweep period after the fire: still exactly
    // one notification — the same-day duplicate never lands.
    let until = spawned_at + Duration::from_secs(135);
    let now_inst = std::time::Instant::now();
    if until > now_inst {
        tokio::time::sleep(until - now_inst).await;
    }
    let (status, body) = call(
        &client,
        base,
        "GET",
        "/api/v1/notifications",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        body.as_array().expect("inbox").len(),
        1,
        "a second sweep period must not duplicate the reminder: {body}"
    );
}
