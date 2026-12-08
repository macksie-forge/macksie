//! THE 500-SWEEP PINS (Lane A, 2026-12-03): every Core road that
//! once answered a server error — or the wrong client error — for
//! a thing that simply is not there, or for a plain refusal the
//! caller can act on.
//!
//! The defect class is the one the melee tournament fix
//! (2026-12-02) named: a store's plain words ("Unknown
//! tournament", "No such paper.", "Ballot not found") mapped
//! wholesale onto 500, or onto a blanket 400 where the same
//! sentence on the sibling read road already meant 404. The
//! sweep walked every route family with nonexistent ids,
//! wrong-state targets, missing and malformed fields, and
//! wrong-account tokens against a lab Core; these tests pin the
//! corrected answers so the class cannot creep back.
//!
//! Lab accounts only; all state lives in tempdirs.

use base64::Engine as _;
use ed25519_dalek::{Signer as _, SigningKey};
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

// ----- boot (the http_shops.rs pattern, plus a LAN variant) -----

struct RunningCore {
    url: String,
    lan_url: Option<String>,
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

async fn spawn_core(dir: &Path, lan_enabled: bool) -> RunningCore {
    let port = free_port().await;
    let lan_port = free_port().await;
    let config = json!({
        "listen_address": "127.0.0.1",
        "listen_port": port,
        "lan_enabled": lan_enabled,
        "lan_address": "127.0.0.1",
        "lan_port": lan_port,
        "mesh_enabled": false,
    });
    std::fs::write(dir.join("core.json"), config.to_string()).expect("write core.json");
    let handle = macksie_core::start(Some(dir.to_path_buf()), "linux-desktop")
        .await
        .expect("start Core");
    let core = RunningCore {
        url: format!("http://127.0.0.1:{port}"),
        lan_url: lan_enabled.then(|| format!("http://127.0.0.1:{lan_port}")),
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
    let pubkey = base64::engine::general_purpose::STANDARD.encode([7u8; 32]);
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

fn seed_standalone(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    let code = store.issue_code(name, now).expect("issue code");
    activate(&store, name, &code, now)
}

// ----- wire helper -----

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
        "POST" => client.post(format!("{base}{path}")),
        "PUT" => client.put(format!("{base}{path}")),
        "DELETE" => client.delete(format!("{base}{path}")),
        _ => unreachable!(),
    };
    request = request.bearer_auth(token);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    let text = response.text().await.unwrap_or_default();
    let parsed: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    (status, parsed)
}

/// One row of the sweep: a road, the token kind, an optional
/// body, and the answer the road owes — status and, where the
/// error sentence is the point, the exact words.
struct Row {
    method: &'static str,
    path: String,
    who: Who,
    body: Option<Value>,
    status: u16,
    error: &'static str,
}

#[derive(Clone, Copy)]
enum Who {
    Node,
    Knight,
    Dame,
}

fn row(
    method: &'static str,
    path: String,
    who: Who,
    body: Option<Value>,
    status: u16,
    error: &'static str,
) -> Row {
    Row {
        method,
        path,
        who,
        body,
        status,
        error,
    }
}

/// The whole no-such sweep in one table: every fixed road, plus
/// the spot checks on families the sweep found already clean, so
/// a regression in either direction trips this test.
#[tokio::test]
async fn unknown_ids_answer_the_status_they_mean() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let _mabel = seed_standalone(dir.path(), "mabel", now);
    let core = spawn_core(dir.path(), false).await;
    let node = std::fs::read_to_string(dir.path().join("auth-token"))
        .expect("auth token")
        .trim()
        .to_string();
    let client = reqwest::Client::new();
    let base = core.url.as_str();

    // Seat knight at the Table: the boards/place and hearth-fall
    // roads check the seat before they look anything up.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/seat",
        &knight,
        Some(json!({"sit": true})),
    )
    .await;
    assert_eq!(status, 200, "knight takes a seat");

    let b = "no-such-thing";
    let rows: Vec<Row> = vec![
        // --- fixed by this sweep: the wrong 400s ---
        // governance: the read roads already said 404 for these
        // sentences; the acting roads said 400.
        row(
            "POST",
            "/api/v1/governance/votes".into(),
            Who::Node,
            Some(json!({"ballot_id": b, "choice": "yes"})),
            404,
            "Ballot not found",
        ),
        row(
            "POST",
            format!("/api/v1/governance/appeals/{b}/review"),
            Who::Node,
            Some(json!({"result": "upheld"})),
            404,
            "Appeal not found",
        ),
        // herald: reading a publication said 404; publishing,
        // unpublishing, or editing the same ghost said 400.
        row(
            "POST",
            format!("/api/v1/herald/publications/{b}/publish"),
            Who::Node,
            None,
            404,
            "Herald publication not found",
        ),
        row(
            "POST",
            format!("/api/v1/herald/publications/{b}/unpublish"),
            Who::Node,
            None,
            404,
            "Herald publication not found",
        ),
        row(
            "PUT",
            format!("/api/v1/herald/publications/{b}"),
            Who::Node,
            Some(json!({"kind": "article", "title": "t", "summary": "s", "body": "x"})),
            404,
            "Herald draft not found",
        ),
        // patronage: the campaign read said 404; the status,
        // update, and edit roads said 400.
        row(
            "POST",
            format!("/api/v1/patronage/campaigns/{b}/status"),
            Who::Node,
            Some(json!({"status": "closed"})),
            404,
            "Patronage campaign not found",
        ),
        row(
            "POST",
            format!("/api/v1/patronage/campaigns/{b}/updates"),
            Who::Node,
            Some(json!({"title": "t", "body": "x"})),
            404,
            "Patronage campaign not found",
        ),
        // plaza: a ghost topic or post under a new word said 400.
        row(
            "POST",
            format!("/api/v1/plaza/topics/{b}/posts"),
            Who::Node,
            Some(json!({"body": "x"})),
            404,
            "Topic not found",
        ),
        row(
            "POST",
            format!("/api/v1/plaza/posts/{b}/comments"),
            Who::Node,
            Some(json!({"body": "x", "parent_comment_id": null})),
            404,
            "Post not found",
        ),
        row(
            "POST",
            format!("/api/v1/plaza/posts/{b}/troll-flag"),
            Who::Node,
            None,
            404,
            "Post not found",
        ),
        // ivy: reading or streaming a ghost video said 404;
        // deleting it said 400.
        row(
            "DELETE",
            format!("/api/v1/ivy/videos/{b}"),
            Who::Node,
            None,
            404,
            "Unknown video",
        ),
        // guilds: a ghost guild under a new task, or a ghost
        // task under a new state, said 400.
        row(
            "POST",
            format!("/api/v1/guilds/{b}/tasks"),
            Who::Node,
            Some(json!({"title": "t", "detail": "d"})),
            404,
            "Unknown Guild",
        ),
        row(
            "POST",
            format!("/api/v1/guilds/tasks/{b}/state"),
            Who::Node,
            Some(json!({"state": "complete"})),
            404,
            "Unknown Guild task",
        ),
        // shops: answering an order that was never placed
        // said 400; the shop read already said 404 for its ghost.
        row(
            "POST",
            "/api/v1/shops/order/answer".into(),
            Who::Dame,
            Some(json!({"order_id": 999999, "answer": "agreed"})),
            404,
            "No order by that number",
        ),
        // the Table: one road already said 404 for "No case by
        // that number"; the vote, flag, mark, appeal, and carry
        // roads said 400 for the same sentence.
        row(
            "POST",
            "/api/v1/table/vote".into(),
            Who::Knight,
            Some(json!({"case_id": 999999, "verdict": "remove", "reason": "r"})),
            404,
            "No case by that number",
        ),
        row(
            "POST",
            "/api/v1/table/appeal".into(),
            Who::Knight,
            Some(json!({"case_id": 999999})),
            404,
            "No case by that number",
        ),
        row(
            "POST",
            "/api/v1/table/appeal/vote".into(),
            Who::Knight,
            Some(json!({"case_id": 999999, "verdict": "restore", "reason": "r"})),
            404,
            "No case by that number",
        ),
        row(
            "POST",
            "/api/v1/table/carry".into(),
            Who::Knight,
            Some(json!({"case_id": 999999})),
            404,
            "No case by that number",
        ),
        row(
            "POST",
            "/api/v1/table/flag".into(),
            Who::Knight,
            Some(json!({"message_id": 999999})),
            404,
            "No message by that number — the Table judges words that were spoken",
        ),
        row(
            "POST",
            "/api/v1/table/mark".into(),
            Who::Knight,
            Some(json!({"message_id": 999999, "mark": "rise"})),
            404,
            "No message by that number — the Table judges words that were spoken",
        ),
        // sentinel: deciding a report that was never filed
        // said 400.
        row(
            "POST",
            format!("/api/v1/sentinel/reports/{b}/decision"),
            Who::Node,
            Some(json!({"disposition": "dismissed", "note": "x"})),
            404,
            "Sentinel report not found",
        ),
        // harp: queueing a track that was never signed said 400.
        row(
            "POST",
            "/api/v1/harp/queue".into(),
            Who::Node,
            Some(json!({"track_id": b})),
            404,
            "Track not found",
        ),
        // boards: placing a held post that does not stand
        // said 400 (knight is seated above, so the seat gate
        // is not what answers here).
        row(
            "POST",
            "/api/v1/boards/place".into(),
            Who::Knight,
            Some(json!({"post_id": b, "place": true})),
            404,
            "Post not found",
        ),
        // groupings: removing a grouping that was never made
        // said 400.
        row(
            "POST",
            "/api/v1/groupings/remove".into(),
            Who::Knight,
            Some(json!({"id": b})),
            404,
            "No grouping by that name stands here.",
        ),
        // --- spot checks: families the sweep found clean ---
        row(
            "DELETE",
            format!("/api/v1/chronicle/events/{b}"),
            Who::Node,
            None,
            404,
            "Chronicle event not found",
        ),
        row(
            "GET",
            format!("/api/v1/treasury/blocks/{b}"),
            Who::Node,
            None,
            404,
            "Value block not found",
        ),
        row(
            "GET",
            format!("/api/v1/work/{b}"),
            Who::Knight,
            None,
            404,
            "No such work post.",
        ),
        row(
            "POST",
            format!("/api/v1/work/{b}/take"),
            Who::Knight,
            Some(json!({})),
            404,
            "No such work post.",
        ),
        row(
            "GET",
            format!("/api/v1/papers/{b}"),
            Who::Knight,
            None,
            404,
            "No such paper.",
        ),
        row(
            "GET",
            format!("/api/v1/houses/{b}"),
            Who::Knight,
            None,
            404,
            "No such house.",
        ),
        row(
            "POST",
            format!("/api/v1/ledger/invoices/{b}/paid"),
            Who::Knight,
            Some(json!({})),
            404,
            "No such invoice.",
        ),
        row(
            "POST",
            "/api/v1/planner/items/999999/done".into(),
            Who::Knight,
            Some(json!({})),
            404,
            "No such item.",
        ),
        row(
            "POST",
            format!("/api/v1/benevolence/cards/{b}/answer"),
            Who::Knight,
            Some(json!({"words": "x"})),
            404,
            "No such card.",
        ),
        row(
            "POST",
            format!("/api/v1/benevolence/hearths/{b}/fall"),
            Who::Knight,
            Some(json!({"reason": "It went dark."})),
            404,
            "No such hearth.",
        ),
        row(
            "POST",
            "/api/v1/wall/install".into(),
            Who::Knight,
            Some(json!({"kit": b})),
            404,
            "No kit by that name stands on the Wall.",
        ),
        row(
            "POST",
            "/api/v1/family/friends/approve".into(),
            Who::Knight,
            Some(json!({"id": b})),
            404,
            "No such friend request.",
        ),
        row(
            "POST",
            format!("/api/v1/family/reports/{b}/state"),
            Who::Knight,
            Some(json!({"state": "looking"})),
            404,
            "No such report.",
        ),
        row(
            "POST",
            "/api/v1/market/compute/jobs/999999/fail".into(),
            Who::Knight,
            Some(json!({"reason": "x"})),
            404,
            "No such job.",
        ),
        row(
            "GET",
            format!("/api/v1/nav/packs/{b}"),
            Who::Knight,
            None,
            404,
            "No such pack stands on this node's shelf.",
        ),
        row(
            "GET",
            format!("/api/v1/rooms/{b}"),
            Who::Knight,
            None,
            404,
            "No open room stands beside that board.",
        ),
        row(
            "POST",
            "/api/v1/teddy/drop".into(),
            Who::Knight,
            Some(json!({"id": b})),
            404,
            "No such thing stands in your collection.",
        ),
        row(
            "GET",
            format!("/api/v1/pic/albums/{b}"),
            Who::Node,
            None,
            404,
            "Private album not found",
        ),
        row(
            "GET",
            format!("/api/v1/files/{b}/content"),
            Who::Node,
            None,
            404,
            "Unknown file",
        ),
        row(
            "GET",
            format!("/api/v1/governance/appeals/{b}"),
            Who::Node,
            None,
            404,
            "Appeal not found",
        ),
        row(
            "GET",
            format!("/api/v1/patronage/campaigns/{b}"),
            Who::Node,
            None,
            404,
            "Patronage campaign not found",
        ),
    ];

    for case in &rows {
        let token = match case.who {
            Who::Node => &node,
            Who::Knight => &knight,
            Who::Dame => &dame,
        };
        let (status, body) = call(
            &client,
            base,
            case.method,
            &case.path,
            token,
            case.body.clone(),
        )
        .await;
        assert_eq!(
            status, case.status,
            "{} {} answered {status} ({body})",
            case.method, case.path
        );
        assert_eq!(
            body["error"], case.error,
            "{} {} words",
            case.method, case.path
        );
    }
}

/// The melee LAN roads the 2026-12-02 fix did not reach: the
/// signed tournament join rode `internal`, so a ghost tournament
/// answered 500 from a trusted peer — and the signed and local
/// match roads mapped the store's one plain refusal (a result
/// with no players) to 500 the same way. A lab device is paired
/// by seeding `trusted_devices.json` before boot; every request
/// below is really signed with its key.
#[tokio::test]
async fn melee_signed_roads_map_store_words_not_server_errors() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();

    // A lab device, paired before boot.
    let device_key = SigningKey::from_bytes(&[7u8; 32]);
    let device_id = "123e4567-e89b-12d3-a456-426614174000";
    let public_key =
        base64::engine::general_purpose::STANDARD.encode(device_key.verifying_key().to_bytes());
    let trusted = json!({
        "devices": [{
            "identity": "lab-node",
            "device_id": device_id,
            "device_name": "Lab Device",
            "device_type": "linux-desktop",
            "public_key": public_key,
            "paired_at_unix": now,
        }]
    });
    std::fs::write(dir.path().join("trusted_devices.json"), trusted.to_string())
        .expect("seed trusted devices");

    let core = spawn_core(dir.path(), true).await;
    let lan = core.lan_url.clone().expect("LAN url");
    let client = reqwest::Client::new();
    let sign = |proof: &[u8]| {
        base64::engine::general_purpose::STANDARD.encode(device_key.sign(proof).to_bytes())
    };

    // The device announces a session (the announce proof is the
    // store struct's own serialization, field order and all).
    let announced_at = now_unix();
    let announce_proof = format!(
        "{{\"protocol_version\":1,\"device_id\":\"{device_id}\",\"game_title\":\"luanti\",\"netplay_address\":\"127.0.0.1:30000\",\"announced_at_unix\":{announced_at}}}"
    );
    let announce = client
        .post(format!("{lan}/api/v1/melee/sessions/announce"))
        .json(&json!({
            "protocol_version": 1,
            "device_id": device_id,
            "game_title": "luanti",
            "netplay_address": "127.0.0.1:30000",
            "announced_at_unix": announced_at,
            "signature": sign(announce_proof.as_bytes()),
        }))
        .send()
        .await
        .expect("signed announce");
    assert_eq!(
        announce.status(),
        reqwest::StatusCode::OK,
        "the lab device announces"
    );
    let session: Value = announce.json().await.expect("session JSON");
    let session_id = session["session_id"]
        .as_str()
        .expect("session id")
        .to_string();

    // Signed join of a tournament that does not exist: 404 with
    // the store's words — before the fix this answered 500.
    let joined_at = now_unix();
    let join_proof = serde_json::to_vec(&json!({
        "protocol_version": 1u8,
        "device_id": device_id,
        "player_identity": "lab-player",
        "tournament_id": "no-such-tournament",
        "signed_at_unix": joined_at,
    }))
    .expect("join proof");
    let join = client
        .post(format!("{lan}/api/v1/melee/tournaments/join"))
        .json(&json!({
            "device_id": device_id,
            "player_identity": "lab-player",
            "tournament_id": "no-such-tournament",
            "signed_at_unix": joined_at,
            "signature": sign(&join_proof),
        }))
        .send()
        .await
        .expect("signed join");
    assert_eq!(join.status(), reqwest::StatusCode::NOT_FOUND);
    let body: Value = join.json().await.expect("join error JSON");
    assert_eq!(body["error"], "Unknown tournament");

    // A signed match result with no players is the caller's
    // error (400) — before the fix it answered 500.
    let recorded_at = now_unix();
    let record_proof = serde_json::to_vec(&json!({
        "protocol_version": 1u8,
        "device_id": device_id,
        "session_id": session_id,
        "game": "luanti",
        "players": [],
        "replay_hash": null,
        "signed_at_unix": recorded_at,
    }))
    .expect("record proof");
    let record = client
        .post(format!("{lan}/api/v1/melee/matches/record"))
        .json(&json!({
            "device_id": device_id,
            "session_id": session_id,
            "game": "luanti",
            "players": [],
            "replay_hash": null,
            "signed_at_unix": recorded_at,
            "signature": sign(&record_proof),
        }))
        .send()
        .await
        .expect("signed record");
    assert_eq!(record.status(), reqwest::StatusCode::BAD_REQUEST);
    let body: Value = record.json().await.expect("record error JSON");
    assert_eq!(body["error"], "Match result must have at least one player");

    // The same refusal on the local road: the session's host is
    // the trusted lab device, so the local record reaches the
    // store and owes the same 400.
    let node = std::fs::read_to_string(dir.path().join("auth-token"))
        .expect("auth token")
        .trim()
        .to_string();
    let (status, body) = call(
        &client,
        &core.url,
        "POST",
        "/api/v1/melee/matches",
        &node,
        Some(json!({
            "session_id": session_id,
            "game": "luanti",
            "players": [],
            "signature": "local",
        })),
    )
    .await;
    assert_eq!(status, 400, "local record of an empty result: {body}");
    assert_eq!(body["error"], "Match result must have at least one player");
}
