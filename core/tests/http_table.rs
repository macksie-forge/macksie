//! THE ROUND TABLE over HTTP (MODERATION.md §§3–4): the
//! court's whole road on the wire — an ordinary case judged
//! with reasons and a ground, its appeal restoring the words,
//! statements spoken by a case's sides, and the Hunt's fast
//! lane end to end: a duty-holder's quarantine freezing the
//! author's account at once, the sealed record read only by
//! its duty-holders and the drawn panel (and written in its
//! own access log as it is read), the evidence checklist kept
//! by a second hand, a panel's keep lifting the freeze with
//! the words, and a second Hunt case's remove verdict banning
//! the author at the door itself.
//! Lab accounts only; temp state only; seeded before boot,
//! exactly as the teddy harness seeds its world.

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

fn seed_invitee(dir: &Path, inviter: &str, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    let invite = store
        .issue_invite(inviter, name, now)
        .expect("issue invite");
    activate(&store, name, &invite.code, now)
}

/// Grant Hunt duty on the accounts store, before boot — the
/// same record the `accounts hunt-duty` CLI writes against a
/// state dir.
fn grant_hunt_duty(dir: &Path, name: &str, now: u64) {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.set_hunt_duty(name, true, now).expect("set hunt duty");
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

const FROZEN: &str = "Your account is frozen while a safety case about it is open. You can read, and you can appeal, but you cannot post or send messages until the Table — the members who review safety cases — has reviewed it.";

async fn seat(client: &reqwest::Client, base: &str, token: &str) {
    let (status, answer) = call(
        client,
        base,
        "POST",
        "/api/v1/table/seat",
        Some(token),
        Some(json!({ "sit": true })),
    )
    .await;
    assert_eq!(status, 200, "take a seat: {answer}");
}

async fn speak(client: &reqwest::Client, base: &str, author: &str, words: &str) -> u64 {
    let (status, message) = call(
        client,
        base,
        "POST",
        "/api/v1/talk",
        Some(author),
        Some(json!({ "to": "flagger", "body": words })),
    )
    .await;
    assert_eq!(status, 200, "the author speaks: {message}");
    message["id"].as_u64().expect("message id")
}

async fn table_state(client: &reqwest::Client, base: &str, token: &str) -> Value {
    let (status, state) = call(client, base, "GET", "/api/v1/table", Some(token), None).await;
    assert_eq!(status, 200, "the state answer: {state}");
    state
}

fn case_in(state: &Value, case_id: u64) -> &Value {
    state["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .find(|case| case["id"] == case_id)
        .expect("the case stands in the state answer")
}

#[tokio::test]
async fn the_table_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let author = seed_founder(dir.path(), "author", now);
    let flagger = seed_invitee(dir.path(), "author", "flagger", now);
    let judge = seed_invitee(dir.path(), "author", "judge", now);
    let hunter = seed_invitee(dir.path(), "author", "hunter", now);
    let huntertwo = seed_invitee(dir.path(), "author", "huntertwo", now);
    let bystander = seed_invitee(dir.path(), "author", "bystander", now);
    grant_hunt_duty(dir.path(), "hunter", now);
    grant_hunt_duty(dir.path(), "huntertwo", now);

    let core = spawn_core(dir.path(), json!({})).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // (f) The three new roads without a token: the vague
    // session answer, 401 — they ride the exempt set like the
    // other table roads, and their own credential is checked
    // in the handler.
    for (path, body) in [
        (
            "/api/v1/table/statement",
            json!({ "case_id": 1, "words": "x" }),
        ),
        ("/api/v1/table/hunt/record", json!({ "case_id": 1 })),
        (
            "/api/v1/table/hunt/checklist",
            json!({ "case_id": 1, "step": "verify" }),
        ),
    ] {
        let (status, _) = call(&client, base, "POST", path, None, Some(body)).await;
        assert_eq!(status, 401, "no token, no road: {path}");
    }

    // Two seated judges: at this scale the seated, the author
    // aside, are the panel, and both voices decide.
    seat(&client, base, &flagger).await;
    seat(&client, base, &judge).await;

    // ----- (a) the ordinary flow -----
    let message_id = speak(
        &client,
        base,
        &author,
        "Cheap watches, best prices, act now.",
    )
    .await;
    let (status, case) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/flag",
        Some(&flagger),
        Some(json!({ "message_id": message_id })),
    )
    .await;
    assert_eq!(status, 200, "the flag opens the case: {case}");
    let case_id = case["id"].as_u64().expect("case id");
    let opened_at = case["opened_at_unix"].as_u64().expect("opened_at_unix");

    // The state answer: the duty roster stands, and the open
    // case carries its verdict clock, seven days out.
    let state = table_state(&client, base, &flagger).await;
    let duty: Vec<&str> = state["duty"]
        .as_array()
        .expect("duty roster")
        .iter()
        .map(|name| name.as_str().expect("duty name"))
        .collect();
    assert_eq!(duty, vec!["hunter", "huntertwo"], "the roster: {state}");
    let clock = &case_in(&state, case_id)["clock"];
    assert_eq!(clock["stage"], "verdict", "the clock: {state}");
    assert_eq!(clock["due_at_unix"], opened_at + 7 * 86_400);
    assert_eq!(clock["overdue"], false);

    // ----- (c) statements on the open case -----
    let (status, case) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/statement",
        Some(&author),
        Some(json!({ "case_id": case_id, "words": "They were only words about watches." })),
    )
    .await;
    assert_eq!(status, 200, "the author speaks for their words: {case}");
    assert_eq!(case["statements"][0]["member"], "author");
    assert_eq!(
        case["statements"][0]["words"],
        "They were only words about watches."
    );
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/statement",
        Some(&bystander),
        Some(json!({ "case_id": case_id, "words": "I was not there." })),
    )
    .await;
    assert_eq!(status, 400, "no side, no statement: {refusal}");

    // A verdict without its written reason is refused; a
    // removal without its ground is refused; a ground outside
    // the five is refused.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/vote",
        Some(&flagger),
        Some(json!({ "case_id": case_id, "verdict": "remove", "ground": "spam_fraud" })),
    )
    .await;
    assert_eq!(status, 400, "no reason, no verdict: {refusal}");
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/vote",
        Some(&judge),
        Some(json!({ "case_id": case_id, "verdict": "remove", "reason": "It is spam." })),
    )
    .await;
    assert_eq!(status, 400, "no ground, no removal: {refusal}");
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/vote",
        Some(&judge),
        Some(json!({
            "case_id": case_id, "verdict": "remove",
            "reason": "It is spam.", "ground": "rudeness",
        })),
    )
    .await;
    assert_eq!(status, 400, "a ground outside the five: {refusal}");

    let (status, case) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/vote",
        Some(&flagger),
        Some(json!({
            "case_id": case_id, "verdict": "remove",
            "reason": "Unsolicited selling, plainly.", "ground": "spam_fraud",
        })),
    )
    .await;
    assert_eq!(status, 200, "the first voice: {case}");
    assert_eq!(case["status"], "open");
    let (status, case) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/vote",
        Some(&judge),
        Some(json!({
            "case_id": case_id, "verdict": "remove",
            "reason": "Spam, and nothing else.", "ground": "spam_fraud",
        })),
    )
    .await;
    assert_eq!(status, 200, "the deciding voice: {case}");
    assert_eq!(case["status"], "removed");
    assert_eq!(case["decided_ground"], "spam_fraud");

    // The ledger's verdict line carries the ground, the
    // deciding reason, the sanction, and the panel's names;
    // the accounting counts it.
    let state = table_state(&client, base, &flagger).await;
    let line = state["ledger"]
        .as_array()
        .expect("ledger")
        .iter()
        .find(|line| line["kind"] == "verdict" && line["case_id"] == case_id)
        .expect("the verdict line");
    assert_eq!(line["verdict"], "remove");
    assert_eq!(line["ground"], "spam_fraud");
    assert_eq!(line["reason"], "Spam, and nothing else.");
    assert_eq!(line["sanction"], "removal");
    let panel: Vec<&str> = line["panel"]
        .as_array()
        .expect("panel")
        .iter()
        .map(|name| name.as_str().expect("panel name"))
        .collect();
    assert!(
        panel.contains(&"flagger") && panel.contains(&"judge"),
        "{line}"
    );
    assert_eq!(state["accounting"]["cases_opened"], 1);
    assert_eq!(state["accounting"]["verdicts"], 1);
    assert_eq!(state["accounting"]["removals"], 1);
    assert_eq!(state["accounting"]["keeps"], 0);
    assert_eq!(state["accounting"]["by_ground"]["spam_fraud"], 1);

    // ----- (b) the appeal -----
    let (status, case) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/appeal",
        Some(&author),
        Some(json!({ "case_id": case_id })),
    )
    .await;
    assert_eq!(status, 200, "the author's appeal: {case}");
    assert_eq!(case["appeal"]["status"], "open");
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/appeal/vote",
        Some(&flagger),
        Some(json!({ "case_id": case_id, "verdict": "restore" })),
    )
    .await;
    assert_eq!(status, 400, "no reason, no appeal verdict: {refusal}");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/appeal/vote",
        Some(&flagger),
        Some(json!({
            "case_id": case_id, "verdict": "restore",
            "reason": "One watch advertisement is not a crime wave.",
        })),
    )
    .await;
    assert_eq!(status, 200, "the first appeal voice");
    let (status, case) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/appeal/vote",
        Some(&judge),
        Some(json!({
            "case_id": case_id, "verdict": "restore",
            "reason": "Restore them; the warning is in the record.",
        })),
    )
    .await;
    assert_eq!(status, 200, "the deciding appeal voice: {case}");
    assert_eq!(case["status"], "restored");
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/appeal",
        Some(&author),
        Some(json!({ "case_id": case_id })),
    )
    .await;
    assert_eq!(status, 400, "the appeal is a right, once: {refusal}");
    let state = table_state(&client, base, &flagger).await;
    assert_eq!(state["accounting"]["appeals_opened"], 1);
    assert_eq!(state["accounting"]["appeals_restored"], 1);
    assert_eq!(state["accounting"]["appeals_upheld"], 0);

    // ----- (d) the Hunt -----
    seat(&client, base, &hunter).await;
    seat(&client, base, &huntertwo).await;
    let hunted = speak(&client, base, &author, "Words the Hunt must judge.").await;
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/mark",
        Some(&hunter),
        Some(json!({ "message_id": hunted, "mark": "quarantine" })),
    )
    .await;
    assert_eq!(status, 200, "the Hunt is called: {answer}");
    let hunt_case = &answer["case"];
    assert_eq!(hunt_case["kind"], "hunt");
    assert_eq!(hunt_case["quarantined"], true);
    let hunt_id = hunt_case["id"].as_u64().expect("hunt case id");
    let quarantined_at = hunt_case["quarantined_at_unix"]
        .as_u64()
        .expect("quarantined_at_unix");

    // The quarantined case carries the Hunt's own clock: the
    // review falls due a day after the quarantine.
    let state = table_state(&client, base, &hunter).await;
    let clock = &case_in(&state, hunt_id)["clock"];
    assert_eq!(clock["stage"], "hunt_review", "the Hunt clock: {state}");
    assert_eq!(clock["due_at_unix"], quarantined_at + 86_400);
    assert_eq!(state["accounting"]["hunt_quarantines"], 1);

    // Frozen at once: the author may not speak in Talk — and
    // the appeal road still answers (with the case's own
    // refusal, not the freeze), and the statement road too.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/talk",
        Some(&author),
        Some(json!({ "to": "flagger", "body": "Can anyone hear me?" })),
    )
    .await;
    assert_eq!(status, 403, "frozen in Talk: {refusal}");
    assert_eq!(refusal["error"], FROZEN);
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/appeal",
        Some(&author),
        Some(json!({ "case_id": hunt_id })),
    )
    .await;
    assert_eq!(status, 400, "the appeal road answers the frozen: {refusal}");
    assert_ne!(refusal["error"], FROZEN);
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/statement",
        Some(&author),
        Some(json!({ "case_id": hunt_id, "words": "Judge the words, not the whisper." })),
    )
    .await;
    assert_eq!(status, 200, "the frozen author's statement stands");

    // The sealed record: a member who holds neither duty nor
    // a panel seat is refused; the duty-holder reads, and the
    // reading is written. (The record's access log is born
    // with its preservation line, so the first reading stands
    // second in it.)
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/hunt/record",
        Some(&bystander),
        Some(json!({ "case_id": hunt_id })),
    )
    .await;
    assert_eq!(status, 403, "no duty, no panel, no record: {refusal}");
    assert_eq!(
        refusal["error"],
        "The Hunt's record is read by its duty-holders and by the panel the lot drew."
    );
    let (status, record) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/hunt/record",
        Some(&hunter),
        Some(json!({ "case_id": hunt_id })),
    )
    .await;
    assert_eq!(status, 200, "the duty-holder reads: {record}");
    assert_eq!(record["report"]["procedure"], "counsel_pending");
    assert_eq!(record["evidence"]["preserved_by"], "hunter");
    let log = record["evidence"]["access_log"]
        .as_array()
        .expect("access log");
    assert_eq!(log.len(), 2, "preservation, then this reading: {record}");
    assert_eq!(log[1]["what"], "record_read");
    assert_eq!(log[1]["member"], "hunter");
    let (status, record) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/hunt/record",
        Some(&hunter),
        Some(json!({ "case_id": hunt_id })),
    )
    .await;
    assert_eq!(status, 200, "the second reading: {record}");
    assert_eq!(
        record["evidence"]["access_log"]
            .as_array()
            .expect("log")
            .len(),
        3
    );

    // The checklist: no duty, no checklist; the hand that
    // quarantined does not verify its own act; a second
    // duty-holder verifies.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/hunt/checklist",
        Some(&bystander),
        Some(json!({ "case_id": hunt_id, "step": "verify" })),
    )
    .await;
    assert_eq!(status, 403, "the checklist is the duty-holders': {refusal}");
    assert_eq!(
        refusal["error"],
        "The Hunt's checklist is kept by its duty-holders."
    );
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/hunt/checklist",
        Some(&hunter),
        Some(json!({ "case_id": hunt_id, "step": "verify" })),
    )
    .await;
    assert_eq!(status, 400, "no self-verification: {refusal}");
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/hunt/checklist",
        Some(&hunter),
        Some(json!({ "case_id": hunt_id, "step": "preservation" })),
    )
    .await;
    assert_eq!(status, 200, "preservation confirmed: {answer}");
    assert_eq!(
        answer["evidence"]["checklist"]["preservation_confirmed_by"],
        "hunter"
    );
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/hunt/checklist",
        Some(&huntertwo),
        Some(json!({ "case_id": hunt_id, "step": "verify" })),
    )
    .await;
    assert_eq!(status, 200, "the second hand verifies: {answer}");
    assert_eq!(answer["evidence"]["checklist"]["verified_by"], "huntertwo");

    // The panel keeps the words: with four seated, three
    // voices decide. The words stand again, and the freeze
    // lifts with them — the author speaks in Talk once more.
    for (token, reason) in [
        (&flagger, "The review finds nothing the Hunt rides for."),
        (&judge, "Keep them; the lane was misread."),
        (&hunter, "I called it; the review is the review. Keep."),
    ] {
        let (status, case) = call(
            &client,
            base,
            "POST",
            "/api/v1/table/vote",
            Some(token),
            Some(json!({
                "case_id": hunt_id, "verdict": "keep", "reason": reason,
            })),
        )
        .await;
        assert_eq!(status, 200, "a keep voice: {case}");
    }
    let state = table_state(&client, base, &flagger).await;
    assert_eq!(case_in(&state, hunt_id)["status"], "kept");
    let (status, message) = call(
        &client,
        base,
        "POST",
        "/api/v1/talk",
        Some(&author),
        Some(json!({ "to": "flagger", "body": "I speak again." })),
    )
    .await;
    assert_eq!(status, 200, "the freeze is lifted: {message}");

    // ----- (e) the Hunt upheld: the account judgment -----
    let hunted_again = speak(&client, base, &author, "Words the Hunt judges again.").await;
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/mark",
        Some(&hunter),
        Some(json!({ "message_id": hunted_again, "mark": "quarantine" })),
    )
    .await;
    assert_eq!(status, 200, "the Hunt is called again: {answer}");
    let second_hunt_id = answer["case"]["id"].as_u64().expect("second hunt case id");
    for (token, reason) in [
        (&flagger, "The classification stands."),
        (&judge, "Remove them; the lane is plain."),
        (&hunter, "Remove. The panel upholds it."),
    ] {
        let (status, case) = call(
            &client,
            base,
            "POST",
            "/api/v1/table/vote",
            Some(token),
            Some(json!({
                "case_id": second_hunt_id, "verdict": "remove",
                "reason": reason, "ground": "illegality",
            })),
        )
        .await;
        assert_eq!(status, 200, "a remove voice: {case}");
    }
    let state = table_state(&client, base, &flagger).await;
    let decided = case_in(&state, second_hunt_id);
    assert_eq!(decided["status"], "removed");
    assert_eq!(decided["decided_ground"], "illegality");

    // Banned at authentication itself: the author's token is
    // now worth nothing on any member road.
    let (status, _) = call(&client, base, "GET", "/api/v1/table", Some(&author), None).await;
    assert_eq!(status, 401, "a banned account authenticates as nothing");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/talk",
        Some(&author),
        Some(json!({ "to": "flagger", "body": "Hello?" })),
    )
    .await;
    assert_eq!(status, 401, "a banned account speaks nowhere");
}

#[tokio::test]
async fn table_state_carries_the_seated_counts() {
    // App-gaps brief 2 (Branch B): an open case carries
    // seated_count / panel_size / votes_needed, computed with the
    // vote's own arithmetic; a decided case carries none.
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let author = seed_founder(dir.path(), "author", now);
    let flagger = seed_invitee(dir.path(), "author", "flagger", now);
    let judge = seed_invitee(dir.path(), "author", "judge", now);
    let core = spawn_core(dir.path(), json!({})).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    seat(&client, base, &flagger).await;
    seat(&client, base, &judge).await;
    let message_id = speak(
        &client,
        base,
        &author,
        "Cheap watches, best prices, act now.",
    )
    .await;
    let (status, case) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/flag",
        Some(&flagger),
        Some(json!({ "message_id": message_id })),
    )
    .await;
    assert_eq!(status, 200, "the flag opens the case: {case}");
    let case_id = case["id"].as_u64().expect("case id");

    let state = table_state(&client, base, &author).await;
    let open = state["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .find(|c| c["id"] == case_id)
        .expect("the open case stands in the state")
        .clone();
    // Two seated, the author aside: the pool is the panel, and
    // both voices decide — the very numbers the vote enforces.
    assert_eq!(open["seated_count"], 2, "seated count: {open}");
    assert_eq!(open["panel_size"], 2, "panel size: {open}");
    assert_eq!(open["votes_needed"], 2, "votes needed: {open}");

    // Both judges vote to keep: the case decides, and the counts
    // leave with the open status.
    for token in [&flagger, &judge] {
        let (status, answer) = call(
            &client,
            base,
            "POST",
            "/api/v1/table/vote",
            Some(token),
            Some(json!({ "case_id": case_id, "verdict": "keep", "reason": "It stands." })),
        )
        .await;
        assert_eq!(status, 200, "the vote lands: {answer}");
    }
    let state = table_state(&client, base, &author).await;
    let decided = state["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .find(|c| c["id"] == case_id)
        .expect("the decided case stands in the state")
        .clone();
    assert!(
        decided.get("seated_count").is_none(),
        "no counts on a decided case: {decided}"
    );
    assert!(decided.get("panel_size").is_none());
    assert!(decided.get("votes_needed").is_none());
    drop(core);
}
