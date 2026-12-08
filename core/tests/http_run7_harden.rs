//! Run7 LaneE hardening: adversarial probes for notifications,
//! planner edit + habit weekdays, reminder sweep, search leakage.
//! Lab members + temp state only.
use macksie_core::accounts;
use macksie_core::notification::NotificationStore;
use macksie_core::planner::PlannerStore;
use serde_json::{Value, json};
use std::sync::Arc;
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
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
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
    let text = resp.text().await.unwrap_or_default();
    let parsed: Value = serde_json::from_str(&text).unwrap_or(Value::String(text));
    (status, parsed)
}
async fn raw_call(
    client: &reqwest::Client,
    base: &str,
    path: &str,
    token: &str,
    raw: String,
) -> u16 {
    let resp = client
        .post(format!("{base}{path}"))
        .bearer_auth(token)
        .header("content-type", "application/json")
        .body(raw)
        .send()
        .await
        .expect("request");
    resp.status().as_u16()
}

// ---------- 1. Cross-member matrix + local scope ----------
#[tokio::test]
async fn lanee_cross_member_everything_no_oracle() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let items = json!({"items":[
        {"id":"n-a","kind":"reminder","owner":"knight","source_identity":"knight","summary":"A secret","payload":{},"created_at_unix":100,"read":false},
        {"id":"n-node","kind":"note","owner":"knight.macksie.local","source_identity":"x","summary":"node own","payload":{},"created_at_unix":90,"read":false},
        {"id":"n-legacy","kind":"note","source_identity":"x","summary":"legacy","payload":{},"created_at_unix":50,"read":false}
    ]});
    std::fs::write(dir.path().join("notifications.json"), items.to_string()).expect("seed");
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let node = std::fs::read_to_string(dir.path().join("auth-token"))
        .expect("tok")
        .trim()
        .to_string();

    // member B vs nonexistent: read + dismiss identical status AND body
    for road in ["read", "dismiss"] {
        let (s1, b1) = call(
            &client,
            base,
            "POST",
            &format!("/api/v1/notifications/n-a/{road}"),
            Some(&dame),
            None,
        )
        .await;
        let (s2, b2) = call(
            &client,
            base,
            "POST",
            &format!("/api/v1/notifications/definitely-not-here/{road}"),
            Some(&dame),
            None,
        )
        .await;
        assert_eq!((s1, &b1), (s2, &b2), "{road} oracle: {b1} vs {b2}");
        assert_eq!(s1, 404);
    }
    // local scope: A's member-owned notification must NOT appear locally (node identity is knight.macksie.local-ish, not "knight")
    let (s, list) = call(
        &client,
        base,
        "GET",
        "/api/v1/notifications",
        Some(&node),
        None,
    )
    .await;
    assert_eq!(s, 200, "{list}");
    let arr = list.as_array().expect("array");
    assert!(
        !arr.iter().any(|n| n["id"] == "n-a"),
        "member A notification leaked into local list: {list}"
    );
    assert!(
        arr.iter().any(|n| n["id"] == "n-legacy"),
        "legacy missing locally: {list}"
    );
    // local attacking A's id == nonexistent
    for road in ["read", "dismiss"] {
        let (s1, b1) = call(
            &client,
            base,
            "POST",
            &format!("/api/v1/notifications/n-a/{road}"),
            Some(&node),
            None,
        )
        .await;
        let (s2, b2) = call(
            &client,
            base,
            "POST",
            &format!("/api/v1/notifications/definitely-not-here/{road}"),
            Some(&node),
            None,
        )
        .await;
        assert_eq!((s1, &b1), (s2, &b2), "local {road} oracle");
    }
    // A untouched
    let (_s, list) = call(
        &client,
        base,
        "GET",
        "/api/v1/notifications",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(list.as_array().expect("a").len(), 1);
    assert_eq!(list[0]["read"], false);

    // Planner: create A's list+item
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
        Some(json!({"words":"pay rent"})),
    )
    .await;
    assert_eq!(s, 200, "{item}");
    let item_id = item["id"].as_str().expect("id").to_string();

    // B attacking A's ids vs nonexistent ids on every planner road
    let cases: Vec<(String, Option<Value>)> = vec![
        (format!("/api/v1/planner/lists/{bills_id}"), None), // GET handled separately below
    ];
    drop(cases);
    // GET detail
    let (s1, b1) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/planner/lists/{bills_id}"),
        Some(&dame),
        None,
    )
    .await;
    let (s2, b2) = call(
        &client,
        base,
        "GET",
        "/api/v1/planner/lists/nope-id",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!((s1, &b1), (s2, &b2), "list detail oracle");
    // add item (incl weekday payload), edit, done, undone, remove item, rename, remove list
    let probes: Vec<(String, Option<Value>, String, Option<Value>)> = vec![
        (
            format!("/api/v1/planner/lists/{bills_id}/items"),
            Some(json!({"words":"evil","weekdays":[1]})),
            "/api/v1/planner/lists/nope-id/items".into(),
            Some(json!({"words":"evil","weekdays":[1]})),
        ),
        (
            format!("/api/v1/planner/items/{item_id}/edit"),
            Some(json!({"words":"evil"})),
            "/api/v1/planner/items/nope-id/edit".into(),
            Some(json!({"words":"evil"})),
        ),
        (
            format!("/api/v1/planner/items/{item_id}/edit"),
            Some(json!({"weekdays":[7]})),
            "/api/v1/planner/items/nope-id/edit".into(),
            Some(json!({"weekdays":[7]})),
        ),
        (
            format!("/api/v1/planner/items/{item_id}/done"),
            None,
            "/api/v1/planner/items/nope-id/done".into(),
            None,
        ),
        (
            format!("/api/v1/planner/items/{item_id}/undone"),
            None,
            "/api/v1/planner/items/nope-id/undone".into(),
            None,
        ),
        (
            format!("/api/v1/planner/items/{item_id}/remove"),
            None,
            "/api/v1/planner/items/nope-id/remove".into(),
            None,
        ),
        (
            format!("/api/v1/planner/lists/{bills_id}/rename"),
            Some(json!({"name":"Taken"})),
            "/api/v1/planner/lists/nope-id/rename".into(),
            Some(json!({"name":"Taken"})),
        ),
        (
            format!("/api/v1/planner/lists/{bills_id}/remove"),
            None,
            "/api/v1/planner/lists/nope-id/remove".into(),
            None,
        ),
    ];
    for (pa, ba, pb, bb) in probes {
        let (s1, b1) = call(&client, base, "POST", &pa, Some(&dame), ba).await;
        let (s2, b2) = call(&client, base, "POST", &pb, Some(&dame), bb).await;
        assert_eq!(
            (s1, &b1),
            (s2, &b2),
            "oracle on {pa}: {s1} {b1} vs {s2} {b2}"
        );
        assert!(
            s1 == 404 || s1 == 400,
            "expected 404 (valid payload) or identical 400 (payload refused before lookup) on {pa}, got {s1} {b1}"
        );
    }
    // A intact
    let (s, detail) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/planner/lists/{bills_id}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(s, 200);
    assert_eq!(detail["items"].as_array().expect("items").len(), 1);
    assert_eq!(detail["items"][0]["words"], "pay rent");
}

// ---------- 2. Search leakage ----------
#[tokio::test]
async fn lanee_search_never_surfaces_planner_or_notifications() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let items = json!({"items":[{"id":"n-s","kind":"reminder","owner":"knight","source_identity":"knight","summary":"Reminder: ZQXW-notif-secret","payload":{},"created_at_unix":100,"read":false}]});
    std::fs::write(dir.path().join("notifications.json"), items.to_string()).expect("seed");
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let (s, bills) = call(
        &client,
        base,
        "POST",
        "/api/v1/planner/lists",
        Some(&knight),
        Some(json!({"name":"ZQXW-list-secret","kind":"list"})),
    )
    .await;
    assert_eq!(s, 200, "{bills}");
    let bills_id = bills["id"].as_str().expect("id").to_string();
    let (s, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/lists/{bills_id}/items"),
        Some(&knight),
        Some(json!({"words":"ZQXW-planner-secret"})),
    )
    .await;
    assert_eq!(s, 200);
    let (s, habits) = call(
        &client,
        base,
        "POST",
        "/api/v1/planner/lists",
        Some(&knight),
        Some(json!({"name":"Habits","kind":"habits"})),
    )
    .await;
    assert_eq!(s, 200, "{habits}");
    let habits_id = habits["id"].as_str().expect("id").to_string();
    let (s, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/lists/{habits_id}/items"),
        Some(&knight),
        Some(json!({"words":"ZQXW-habit-secret","weekdays":[1,3]})),
    )
    .await;
    assert_eq!(s, 200);
    for token in [&knight, &dame] {
        for word in [
            "ZQXW-planner-secret",
            "ZQXW-habit-secret",
            "ZQXW-notif-secret",
            "ZQXW-list-secret",
            "ZQXW",
        ] {
            let (s, body) = call(
                &client,
                base,
                "GET",
                &format!("/api/v1/directory/search?q={word}"),
                Some(token),
                None,
            )
            .await;
            assert_ne!(s, 500, "search 500 for {word}");
            let text = body.to_string();
            assert!(!text.contains(word), "search leaked {word}: {text}");
            if let Some(b) = body.get("businesses") {
                assert!(
                    b.as_array().map(|a| a.is_empty()).unwrap_or(false),
                    "businesses for {word}: {body}"
                );
            }
        }
    }
}

// ---------- 4. Edit fuzz ----------
#[tokio::test]
async fn lanee_edit_fuzz_no_500_no_partial_writes() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let _dame = seed_invitee(dir.path(), "knight", "dame", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let mk = |name: &str, kind: &str| (name.to_string(), kind.to_string());
    let mut ids: Vec<(String, String, bool)> = Vec::new(); // (list_id, item_id, habit)
    for (name, kind) in [mk("Plain", "list"), mk("Habits", "habits")] {
        let habit = kind == "habits";
        let (s, l) = call(
            &client,
            base,
            "POST",
            "/api/v1/planner/lists",
            Some(&knight),
            Some(json!({"name":name,"kind":kind})),
        )
        .await;
        assert_eq!(s, 200, "{l}");
        let lid = l["id"].as_str().expect("id").to_string();
        let body = if habit {
            json!({"words":"orig habit","weekdays":[2]})
        } else {
            json!({"words":"orig plain","due_at":5000,"remind_at":4000})
        };
        let (s, it) = call(
            &client,
            base,
            "POST",
            &format!("/api/v1/planner/lists/{lid}/items"),
            Some(&knight),
            Some(body),
        )
        .await;
        assert_eq!(s, 200, "{it}");
        ids.push((lid, it["id"].as_str().expect("id").to_string(), habit));
    }
    let get_item = |client: reqwest::Client,
                    base: String,
                    lid: String,
                    iid: String,
                    token: String| async move {
        let (_s, d) = call(
            &client,
            &base,
            "GET",
            &format!("/api/v1/planner/lists/{lid}"),
            Some(&token),
            None,
        )
        .await;
        d["items"]
            .as_array()
            .expect("items")
            .iter()
            .find(|i| i["id"] == iid)
            .expect("item")
            .clone()
    };
    // refused payloads: (body, label) — none may 500, none may change the item
    let refused: Vec<Value> = vec![
        json!({"weekdays":[7]}),
        json!({"weekdays":[255]}),
        json!({"weekdays":[-1]}),
        json!({"weekdays":[256]}),
        json!({"weekdays":"monday"}),
        json!({"weekdays":[1,"x"]}),
        json!({"words":""}),
        json!({"words":"   "}),
        json!({"words":"x".repeat(201)}),
        json!({"words":"é".repeat(201)}),
        json!({"repeat":"hourly"}),
        json!({"repeat":123}),
        json!({"due_at":"tomorrow"}),
        json!({"due_at":-5}),
        json!({"due_at":1.5}),
        json!({"remind_at":"soon"}),
        json!({"remind_at":-1}),
    ];
    for (lid, iid, _habit) in &ids {
        for body in &refused {
            let before = get_item(
                client.clone(),
                base.to_string(),
                lid.clone(),
                iid.clone(),
                knight.clone(),
            )
            .await;
            let (s, b) = call(
                &client,
                base,
                "POST",
                &format!("/api/v1/planner/items/{iid}/edit"),
                Some(&knight),
                Some(body.clone()),
            )
            .await;
            assert!(
                s == 400 || s == 422,
                "fuzz {body} on {iid}: status {s} body {b}"
            );
            let after = get_item(
                client.clone(),
                base.to_string(),
                lid.clone(),
                iid.clone(),
                knight.clone(),
            )
            .await;
            assert_eq!(before, after, "partial write after refused edit {body}");
        }
        // junk raw JSON / non-object / oversized weekdays array
        let before = get_item(
            client.clone(),
            base.to_string(),
            lid.clone(),
            iid.clone(),
            knight.clone(),
        )
        .await;
        for raw in [
            "{not json".to_string(),
            "[1,2]".to_string(),
            "\"str\"".to_string(),
        ] {
            let s = raw_call(
                &client,
                base,
                &format!("/api/v1/planner/items/{iid}/edit"),
                &knight,
                raw.clone(),
            )
            .await;
            assert!(
                s == 400 || s == 422,
                "raw fuzz status {s} for {}",
                &raw[..raw.len().min(40)]
            );
        }
        // 5001 duplicate weekdays: dedup makes it [1] - accepted on a habit, refused on a plain item; never a 500.
        let raw = format!("{{\"weekdays\":[{}]}}", "1,".repeat(5000) + "1");
        let s = raw_call(
            &client,
            base,
            &format!("/api/v1/planner/items/{iid}/edit"),
            &knight,
            raw,
        )
        .await;
        assert!(s == 200 || s == 400, "huge dup array status {s}");
        let after = get_item(
            client.clone(),
            base.to_string(),
            lid.clone(),
            iid.clone(),
            knight.clone(),
        )
        .await;
        // huge duplicate array: either refused, or accepted deduped to [1] — never a partial/corrupt state; restore check below handles habit case
        if after != before {
            assert_eq!(
                after["weekdays"],
                json!([1]),
                "huge dup array produced unexpected state: {after}"
            );
        }
    }
    // accepted boundaries, per kind
    let (plain_lid, plain_iid, _) = &ids[0];
    let (habit_lid, habit_iid, _) = &ids[1];
    // 200-char words incl multibyte boundary
    let w200 = "é".repeat(200);
    let (s, b) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{plain_iid}/edit"),
        Some(&knight),
        Some(json!({"words":w200})),
    )
    .await;
    assert_eq!(s, 200, "200 multibyte chars: {b}");
    // due_at far future + null clears + omitted preserves
    let (s, b) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{plain_iid}/edit"),
        Some(&knight),
        Some(json!({"due_at": u64::MAX})),
    )
    .await;
    assert_eq!(s, 200, "far future: {b}");
    assert_eq!(b["due_at"], json!(u64::MAX));
    let (s, b) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{plain_iid}/edit"),
        Some(&knight),
        Some(json!({"words":"renamed"})),
    )
    .await;
    assert_eq!(s, 200);
    assert_eq!(b["due_at"], json!(u64::MAX), "omitted due_at must preserve");
    let (s, b) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{plain_iid}/edit"),
        Some(&knight),
        Some(json!({"due_at":null,"remind_at":null})),
    )
    .await;
    assert_eq!(s, 200, "null clears: {b}");
    assert_eq!(b["due_at"], Value::Null);
    assert_eq!(b["remind_at"], Value::Null);
    // weekdays on plain item refused; on habit deduped+sorted; duplicates ok
    let (s, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{plain_iid}/edit"),
        Some(&knight),
        Some(json!({"weekdays":[1]})),
    )
    .await;
    assert_eq!(s, 400, "weekdays on plain item");
    let (s, b) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{habit_iid}/edit"),
        Some(&knight),
        Some(json!({"weekdays":[5,1,5,1,0]})),
    )
    .await;
    assert_eq!(s, 200, "habit weekdays dedup: {b}");
    assert_eq!(b["weekdays"], json!([0, 1, 5]));
    // repeat on habit refused; edit on done item does not 500 and does not un-done it
    let (s, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{habit_iid}/edit"),
        Some(&knight),
        Some(json!({"repeat":"daily"})),
    )
    .await;
    assert_eq!(s, 400);
    let (s, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{plain_iid}/done"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(s, 200);
    let (s, b) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/planner/items/{plain_iid}/edit"),
        Some(&knight),
        Some(json!({"words":"edited while done"})),
    )
    .await;
    assert!(s == 200 || s == 400, "edit done item status {s}");
    if s == 200 {
        let it = get_item(
            client.clone(),
            base.to_string(),
            plain_lid.clone(),
            plain_iid.clone(),
            knight.clone(),
        )
        .await;
        assert_eq!(it["done"], true, "edit must not un-done: {it}");
        assert_eq!(it["words"], "edited while done");
    }
    let _ = habit_lid;
}

// ---------- 3 + 5 + 6. Store-level: sweep concurrency, habit day boundary, burst/prune, legacy ----------
#[test]
fn lanee_store_sweep_concurrent_and_habit_day_boundary() {
    const DAY_ONE: u64 = 1_767_225_600; // 2026-01-01 Thu
    let dir = TempDir::new().expect("tempdir");
    let planner =
        Arc::new(PlannerStore::load_from_path(dir.path().join("planner.json")).expect("planner"));
    let habits = planner
        .create_list("knight", "Habits", "habits", 100)
        .expect("habits");
    planner
        .add_item_with_weekdays(
            "knight",
            &habits.id,
            "stretch",
            None,
            Some(DAY_ONE - 10),
            None,
            Some(&[4]),
            DAY_ONE,
        )
        .expect("habit"); // Thu=4
    let plain = planner
        .create_list("knight", "Bills", "list", 100)
        .expect("list");
    planner
        .add_item(
            "knight",
            &plain.id,
            "pay rent",
            None,
            Some(DAY_ONE - 10),
            None,
            100,
        )
        .expect("plain");
    // concurrent sweep reads: exactly one fire per item total
    let mut handles = Vec::new();
    for _ in 0..8 {
        let p = planner.clone();
        handles.push(std::thread::spawn(move || {
            p.due_reminder_details(DAY_ONE).expect("sweep").len()
        }));
    }
    let total: usize = handles.into_iter().map(|h| h.join().expect("join")).sum();
    assert_eq!(
        total, 2,
        "concurrent sweeps must fire each item exactly once, got {total}"
    );
    // back-to-back same day: nothing more
    assert_eq!(
        planner
            .due_reminder_details(DAY_ONE + 3600)
            .expect("sweep")
            .len(),
        0
    );
    // next day (Fri, weekday 5): plain item does NOT refire; habit does NOT fire (weekdays=[Thu] only)
    assert_eq!(
        planner
            .due_reminder_details(DAY_ONE + 86_400)
            .expect("sweep")
            .len(),
        0
    );
    // next Thursday: habit fires exactly once more
    assert_eq!(
        planner
            .due_reminder_details(DAY_ONE + 7 * 86_400)
            .expect("sweep")
            .len(),
        1
    );
    assert_eq!(
        planner
            .due_reminder_details(DAY_ONE + 7 * 86_400 + 60)
            .expect("sweep")
            .len(),
        0
    );
}

#[test]
fn lanee_store_burst_prune_350_and_legacy_load() {
    let dir = TempDir::new().expect("tempdir");
    let path = dir.path().join("notifications.json");
    // legacy pre-run7 shape: no owner field
    std::fs::write(&path, r#"{"items":[{"id":"old1","kind":"note","source_identity":"x","summary":"legacy","payload":{},"created_at_unix":1,"read":false}]}"#).expect("write");
    let s = NotificationStore::load_from_path(path.clone()).expect("load");
    assert_eq!(s.list_local("knight").expect("local").len(), 1);
    for i in 0..350 {
        s.push(
            "knight",
            "reminder".into(),
            "knight".into(),
            format!("n{i}"),
            json!({}),
            100 + i as u64,
        )
        .expect("push");
    }
    for i in 0..5 {
        s.push(
            "dame",
            "note".into(),
            "dame".into(),
            format!("d{i}"),
            json!({}),
            200 + i as u64,
        )
        .expect("push");
    }
    let mine = s.list_for_owner("knight").expect("mine");
    assert_eq!(mine.len(), 300);
    assert_eq!(mine[0].summary, "n349", "newest first / newest kept");
    assert_eq!(mine[299].summary, "n50");
    assert_eq!(
        s.list_for_owner("dame").expect("hers").len(),
        5,
        "other owner untouched"
    );
    assert_eq!(
        s.list_local("other.macksie.local").expect("local").len(),
        1,
        "legacy visible to any node-local scope; knight-owned are not"
    );
    assert_eq!(
        s.list_local("knight").expect("local").len(),
        301,
        "node whose identity IS knight sees knight-owned plus legacy"
    );
    // read + dismiss the newest, then push one more: no resurrection, count stays 300
    let newest = mine[0].id.clone();
    s.mark_read_for_owner(&newest, "knight").expect("read");
    s.dismiss_for_owner(&newest, "knight").expect("dismiss");
    s.push(
        "knight",
        "reminder".into(),
        "knight".into(),
        "fresh".into(),
        json!({}),
        9999,
    )
    .expect("push");
    let mine = s.list_for_owner("knight").expect("mine");
    assert_eq!(mine.len(), 300);
    assert!(
        mine.iter().all(|n| n.id != newest),
        "dismissed entry resurrected"
    );
    assert_eq!(mine[0].summary, "fresh");
    // reload from disk: legacy + counts survive
    let s2 = NotificationStore::load_from_path(path).expect("reload");
    assert_eq!(s2.list_for_owner("knight").expect("mine").len(), 300);
    assert_eq!(
        s2.list_local("other.macksie.local").expect("local").len(),
        1
    );
}

// ---------- 3 (async). Concurrent knock calls: exactly one notification; disabled publisher spends nothing ----------
#[tokio::test]
async fn lanee_knock_concurrent_exactly_one_notification_and_disabled_spends_nothing() {
    const DAY_ONE: u64 = 1_767_225_600;
    let dir = TempDir::new().expect("tempdir");
    let planner = PlannerStore::load_from_path(dir.path().join("planner.json")).expect("planner");
    let adir = TempDir::new().expect("adir");
    let accounts = accounts::load_accounts_store(Some(adir.path())).expect("accounts");
    accounts.seed_account("knight", 100).expect("seed");
    let ndir = TempDir::new().expect("ndir");
    let notifications =
        NotificationStore::load_from_path(ndir.path().join("notifications.json")).expect("notif");
    let list = planner
        .create_list("knight", "Bills", "list", 100)
        .expect("list");
    planner
        .add_item(
            "knight",
            &list.id,
            "pay rent",
            None,
            Some(DAY_ONE - 10),
            None,
            100,
        )
        .expect("item");
    let http = reqwest::Client::new();
    // Enabled publisher pointed at a dead port: publish fails silently, notification is still the pinned product.
    let wake = macksie_core::wake::WakePublisher::new(Some("http://127.0.0.1:9".to_string()));
    assert!(wake.enabled());
    let (k1, k2) = tokio::join!(
        macksie_core::planner::knock_due_reminders_with_notifications(
            &planner,
            &accounts,
            &wake,
            &http,
            DAY_ONE,
            Some(&notifications)
        ),
        macksie_core::planner::knock_due_reminders_with_notifications(
            &planner,
            &accounts,
            &wake,
            &http,
            DAY_ONE,
            Some(&notifications)
        ),
    );
    assert_eq!(
        k1 + k2,
        1,
        "concurrent sweeps must knock exactly once total"
    );
    assert_eq!(
        notifications.list_for_owner("knight").expect("mine").len(),
        1,
        "exactly one notification"
    );
    let k3 = macksie_core::planner::knock_due_reminders_with_notifications(
        &planner,
        &accounts,
        &wake,
        &http,
        DAY_ONE + 120,
        Some(&notifications),
    )
    .await;
    assert_eq!(k3, 0);
    assert_eq!(
        notifications.list_for_owner("knight").expect("mine").len(),
        1
    );
    // Disabled publisher on a fresh due item: no knock, no notification, reminded_at NOT consumed.
    let dir2 = TempDir::new().expect("dir2");
    let planner2 =
        PlannerStore::load_from_path(dir2.path().join("planner.json")).expect("planner2");
    let list2 = planner2
        .create_list("knight", "Bills", "list", 100)
        .expect("list2");
    planner2
        .add_item(
            "knight",
            &list2.id,
            "pay rent",
            None,
            Some(DAY_ONE - 10),
            None,
            100,
        )
        .expect("item2");
    let k = macksie_core::planner::knock_due_reminders_with_notifications(
        &planner2,
        &accounts,
        &macksie_core::wake::WakePublisher::disabled(),
        &http,
        DAY_ONE,
        Some(&notifications),
    )
    .await;
    assert_eq!(k, 0);
    assert_eq!(
        notifications.list_for_owner("knight").expect("mine").len(),
        1,
        "disabled publisher must not notify"
    );
    assert_eq!(
        planner2.due_reminders(DAY_ONE).expect("still due").len(),
        1,
        "disabled publisher must not consume reminded_at"
    );
}
