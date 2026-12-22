//! Tally over HTTP: one member one vote, quiet and named polls,
//! results hidden until voted, FINAL on close, the Daily Question
//! slot, room-only polls, and the poll's discussion on the shared
//! comment substrate. Lab accounts only (temp homes).

use base64::Engine as _;
use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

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

async fn spawn_core(dir: &Path) -> RunningCore {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let port = listener.local_addr().expect("addr").port();
    drop(listener);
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
        if let Ok(r) = client.get(format!("{}/health", core.url)).send().await
            && r.status() == 200
        {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "the Core never woke");
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    core
}

fn activate(store: &accounts::AccountsStore, name: &str, code: &str, now: u64) -> String {
    let ticket = store.begin_activation(name, code, now).expect("begin");
    let pubkey = base64::engine::general_purpose::STANDARD.encode([7u8; 32]);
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

fn founder(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts");
    store.seed_account(name, now).expect("seed");
    store.mark_founding(name, now).expect("founding");
    let code = store.issue_code(name, now).expect("code");
    activate(&store, name, &code, now)
}

fn invitee(dir: &Path, inviter: &str, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts");
    let invite = store.issue_invite(inviter, name, now).expect("invite");
    activate(&store, name, &invite.code, now)
}

async fn call(
    core: &RunningCore,
    method: &str,
    path: &str,
    token: &str,
    body: Option<Value>,
) -> (u16, Value) {
    let client = reqwest::Client::new();
    let url = format!("{}{path}", core.url);
    let mut request = if method == "POST" {
        client.post(url)
    } else {
        client.get(url)
    };
    request = request.bearer_auth(token);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

fn choice_ids(poll: &Value) -> Vec<String> {
    poll["choices"]
        .as_array()
        .expect("choices")
        .iter()
        .map(|c| c["choice_id"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn one_member_one_vote_and_the_count_stays_honest() {
    let dir = tempfile::tempdir().expect("tempdir");
    let now = now_unix();
    let knight = founder(dir.path(), "knight", now);
    let dame_token = invitee(dir.path(), "knight", "dame", now);
    let page = invitee(dir.path(), "knight", "page", now);
    let core = spawn_core(dir.path()).await;

    // No session, no poll.
    let (status, _) = call(&core, "GET", "/api/v1/tally/home", "nope", None).await;
    assert_eq!(status, 401);

    // Ask a quiet, results-hidden pick-one poll.
    let (status, poll) = call(
        &core,
        "POST",
        "/api/v1/tally/polls",
        &knight,
        Some(json!({
            "question": "Which colour?", "kind": "pick_one", "closes_in": "day",
            "hide_until_voted": true,
            "choices": [{"label": "Red"}, {"label": "Blue"}, {"label": "Green"}]
        })),
    )
    .await;
    assert_eq!(status, 200, "{poll}");
    let id = poll["poll_id"].as_str().unwrap().to_string();
    let ids = choice_ids(&poll);
    assert!(poll["closes_at_unix"].is_u64(), "the deadline is printed");

    // Results hidden from a member who has not voted — but not from the asker.
    let (_, seen) = call(
        &core,
        "GET",
        &format!("/api/v1/tally/polls/{id}"),
        &dame_token,
        None,
    )
    .await;
    assert_eq!(seen["results_visible"], false);
    assert!(seen["counts"].is_null());

    // A vote, then a second vote from the same member replaces it.
    let path = format!("/api/v1/tally/polls/{id}/vote");
    let (status, after) = call(
        &core,
        "POST",
        &path,
        &dame_token,
        Some(json!({"answer": {"type": "choices", "value": [ids[0]]}})),
    )
    .await;
    assert_eq!(status, 200, "{after}");
    assert_eq!(after["results_visible"], true);
    let (_, after) = call(
        &core,
        "POST",
        &path,
        &dame_token,
        Some(json!({"answer": {"type": "choices", "value": [ids[1]]}})),
    )
    .await;
    assert_eq!(after["counts"]["voters"], 1, "one member, one vote");
    assert_eq!(after["counts"]["choices"][0]["votes"], 0);
    assert_eq!(after["counts"]["choices"][1]["votes"], 1);
    // A body naming another member does nothing: the vote is the session's.
    let (_, forged) = call(
        &core,
        "POST",
        &path,
        &page,
        Some(json!({"member": "dame", "answer": {"type": "choices", "value": [ids[2]]}})),
    )
    .await;
    assert_eq!(forged["counts"]["voters"], 2);
    // Quiet poll: no names, ever.
    assert!(forged["voters"].is_null());
    assert!(!forged.to_string().contains("\"member\""));

    // The asker locks nothing here, but a wrong-shaped answer is refused.
    let (status, _) = call(
        &core,
        "POST",
        &path,
        &page,
        Some(json!({"answer": {"type": "rating", "value": 3}})),
    )
    .await;
    assert_eq!(status, 400);

    // Only the asker closes; the close is FINAL and refuses further votes.
    let (status, _) = call(
        &core,
        "POST",
        &format!("/api/v1/tally/polls/{id}/close"),
        &dame_token,
        None,
    )
    .await;
    assert_eq!(status, 404);
    let (status, closed) = call(
        &core,
        "POST",
        &format!("/api/v1/tally/polls/{id}/close"),
        &knight,
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(closed["final"], true);
    let (status, _) = call(
        &core,
        "POST",
        &path,
        &page,
        Some(json!({"answer": {"type": "choices", "value": [ids[0]]}})),
    )
    .await;
    assert_eq!(status, 400);
    // Pin the FINAL result to the Wall.
    let (status, pinned) = call(
        &core,
        "POST",
        &format!("/api/v1/tally/polls/{id}/pin"),
        &knight,
        Some(json!({"pinned": true})),
    )
    .await;
    assert_eq!(status, 200, "{pinned}");
    let (_, wall) = call(&core, "GET", "/api/v1/tally/wall/knight", &page, None).await;
    assert_eq!(wall["pinned"][0]["poll_id"], id.as_str());
    assert!(wall["named_votes"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn named_polls_show_on_the_wall_and_suggestions_wait_for_approval() {
    let dir = tempfile::tempdir().expect("tempdir");
    let now = now_unix();
    let knight = founder(dir.path(), "knight", now);
    let dame = invitee(dir.path(), "knight", "dame", now);
    let core = spawn_core(dir.path()).await;

    let (_, poll) = call(
        &core,
        "POST",
        "/api/v1/tally/polls",
        &knight,
        Some(json!({
            "question": "Pizza?", "kind": "pick_many", "named": true, "allow_change": false,
            "choices": [{"label": "Cheese"}, {"label": "Mushroom"}]
        })),
    )
    .await;
    let id = poll["poll_id"].as_str().unwrap().to_string();
    let ids = choice_ids(&poll);
    let (status, _) = call(
        &core,
        "POST",
        &format!("/api/v1/tally/polls/{id}/vote"),
        &dame,
        Some(json!({"answer": {"type":"choices","value": ids}})),
    )
    .await;
    assert_eq!(status, 200);
    // Locked: a second vote is refused and the count stays one.
    let (status, _) = call(
        &core,
        "POST",
        &format!("/api/v1/tally/polls/{id}/vote"),
        &dame,
        Some(json!({"answer": {"type":"choices","value": [ids[0]]}})),
    )
    .await;
    assert_eq!(status, 400);
    let (_, wall) = call(&core, "GET", "/api/v1/tally/wall/dame", &knight, None).await;
    assert_eq!(wall["named_votes"][0]["question"], "Pizza?");

    // A suggestion stays hidden from the choices until the asker approves it.
    let (status, mine) = call(
        &core,
        "POST",
        &format!("/api/v1/tally/polls/{id}/suggest"),
        &dame,
        Some(json!({"label": "Pineapple"})),
    )
    .await;
    assert_eq!(status, 200, "{mine}");
    assert_eq!(choice_ids(&mine).len(), 2);
    let waiting = mine["waiting_suggestions"][0]["choice_id"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, asker_view) = call(
        &core,
        "GET",
        &format!("/api/v1/tally/polls/{id}"),
        &knight,
        None,
    )
    .await;
    assert_eq!(
        asker_view["waiting_suggestions"].as_array().unwrap().len(),
        1
    );
    let (status, _) = call(
        &core,
        "POST",
        &format!("/api/v1/tally/polls/{id}/suggestions/{waiting}"),
        &dame,
        Some(json!({"approve": true})),
    )
    .await;
    assert_eq!(status, 400, "only the asker approves");
    let (status, approved) = call(
        &core,
        "POST",
        &format!("/api/v1/tally/polls/{id}/suggestions/{waiting}"),
        &knight,
        Some(json!({"approve": true})),
    )
    .await;
    assert_eq!(status, 200, "{approved}");
    assert_eq!(choice_ids(&approved).len(), 3);

    // Discussion rides the shared comment substrate.
    let (status, comment) = call(
        &core,
        "POST",
        &format!("/api/v1/tally/polls/{id}/comments"),
        &dame,
        Some(json!({"body": "Pineapple is fine."})),
    )
    .await;
    assert_eq!(status, 200, "{comment}");
    let (_, thread) = call(
        &core,
        "GET",
        &format!("/api/v1/tally/polls/{id}/comments"),
        &knight,
        None,
    )
    .await;
    assert_eq!(thread.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn the_daily_question_is_for_a_knight_or_dame_once_a_day() {
    let dir = tempfile::tempdir().expect("tempdir");
    let now = now_unix();
    let knight = founder(dir.path(), "knight", now);
    let page = invitee(dir.path(), "knight", "page", now);
    let core = spawn_core(dir.path()).await;
    let body = json!({"question": "Tea or coffee?", "kind": "pick_one", "choices": [{"label": "Tea"}, {"label": "Coffee"}]});

    // A member sitting at the Table by their own choice is still not a knight.
    let (_, _) = call(
        &core,
        "POST",
        "/api/v1/table/seat",
        &page,
        Some(json!({"sit": true})),
    )
    .await;
    let (status, refused) = call(
        &core,
        "POST",
        "/api/v1/tally/daily",
        &page,
        Some(body.clone()),
    )
    .await;
    assert_eq!(status, 403, "{refused}");

    let (status, posted) = call(
        &core,
        "POST",
        "/api/v1/tally/daily",
        &knight,
        Some(body.clone()),
    )
    .await;
    assert_eq!(status, 200, "{posted}");
    assert_eq!(posted["daily"], true);
    assert!(posted["closes_at_unix"].is_u64());
    let (status, _) = call(&core, "POST", "/api/v1/tally/daily", &knight, Some(body)).await;
    assert_eq!(status, 409);
    let (_, home) = call(&core, "GET", "/api/v1/tally/home", &page, None).await;
    assert_eq!(home["daily"]["question"], "Tea or coffee?");
    assert_eq!(
        home["sentence"],
        "Ask a question, let people vote, watch the count together."
    );
}
