//! ROOMS over HTTP (EXPANSION.md §9; THIRTY-THREE.md space 10;
//! KIDS-MODE.md §2, space 10): a board's host opens its room
//! with one of the three doors; presence shows the name worn in
//! the room; the doors each admit and refuse by their shape;
//! room talk flows and the kept stretch is bounded — the fallen
//! lines are GONE, proven by their absence from the read; slow
//! mode holds a too-fast second line in the room's own
//! sentence; a pin turns a line into a standing board post with
//! its author attached, read back through the boards roads; a
//! report captures the stretch into the Table's cases; and a
//! family-class account is refused whole, with nothing
//! recorded. Lab accounts only; temp state only; the live
//! accounts.json is never touched.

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

fn seed_member(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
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

/// Found the lab boards the way the door does: knight plants
/// three seeds for dame, dame answers them, and the completion
/// founds the gift boards with knight as their founder/host.
/// Returns the first board's topic id.
async fn found_board(client: &reqwest::Client, base: &str, knight: &str, dame: &str) -> String {
    let (status, planted) = call(
        client,
        base,
        "POST",
        "/api/v1/seeds/plant",
        knight,
        Some(json!({
            "invitee": "dame",
            "seeds": [
                {"gift": "time", "declaration": "My hours.", "question": "And yours?"},
                {"gift": "talent", "declaration": "My hands.", "question": "And yours?"},
                {"gift": "treasure", "declaration": "My shelf.", "question": "And yours?"}
            ]
        })),
    )
    .await;
    assert_eq!(status, 200, "{planted}");
    let (status, pending) = call(client, base, "GET", "/api/v1/seeds/pending", dame, None).await;
    assert_eq!(status, 200, "{pending}");
    let seeds = pending["seeds"].as_array().expect("seeds").clone();
    assert_eq!(seeds.len(), 3);
    for seed in &seeds {
        let seed_id = seed["seed_id"].as_str().expect("seed id");
        let (status, answered) = call(
            client,
            base,
            "POST",
            &format!("/api/v1/seeds/{seed_id}/answer"),
            dame,
            Some(json!({"kind": "text", "body": "Gladly."})),
        )
        .await;
        assert_eq!(status, 200, "{answered}");
    }
    let (status, boards) = call(client, base, "GET", "/api/v1/boards", knight, None).await;
    assert_eq!(status, 200, "{boards}");
    let boards = boards["boards"].as_array().expect("boards").clone();
    assert_eq!(boards.len(), 3, "{boards:?}");
    boards[0]["topic_id"]
        .as_str()
        .expect("topic id")
        .to_string()
}

#[tokio::test]
async fn rooms_over_http_doors_stretch_pin_report_and_family() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_member(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let linz = seed_invitee(dir.path(), "knight", "linz", now);
    // The family child, born linked before the Core starts.
    let pip = {
        let store = accounts::load_accounts_store(Some(dir.path())).expect("accounts store");
        let brought = store
            .bring_in_child("knight", "pip", 2_015, true, now)
            .expect("bring in child");
        activate(&store, "pip", &brought.code, now)
    };
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let topic = found_board(&client, &core.url, &knight, &dame).await;
    let room = format!("/api/v1/rooms/{topic}");

    // A non-host cannot open the board's room.
    let (status, refused) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/open"),
        &dame,
        Some(json!({"door": "public"})),
    )
    .await;
    assert_eq!(status, 403, "{refused}");

    // The family version has no chatrooms: pip is refused whole,
    // in the family sentence, before anything is recorded.
    let (status, refused) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/open"),
        &pip,
        Some(json!({"door": "public"})),
    )
    .await;
    assert_eq!(status, 403, "{refused}");
    assert!(
        refused["error"]
            .as_str()
            .unwrap_or("")
            .contains("family version has no chatrooms"),
        "{refused}"
    );
    let (status, listed) = call(&client, &core.url, "GET", "/api/v1/rooms", &pip, None).await;
    assert_eq!(status, 403, "{listed}");
    // And no room stands from either refusal.
    let (status, listed) = call(&client, &core.url, "GET", "/api/v1/rooms", &knight, None).await;
    assert_eq!(status, 200, "{listed}");
    assert_eq!(listed["rooms"].as_array().expect("rooms").len(), 0);

    // The host opens the room, public door, costumes barred.
    let (status, opened) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/open"),
        &knight,
        Some(json!({"door": "public"})),
    )
    .await;
    assert_eq!(status, 200, "{opened}");
    assert_eq!(opened["host"], json!("knight"));
    assert_eq!(opened["door"], json!("public"));

    // Presence shows the name worn in the room.
    let (status, joined) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/join"),
        &knight,
        Some(json!({"worn_name": "Sir Knight"})),
    )
    .await;
    assert_eq!(status, 200, "{joined}");
    assert_eq!(joined["presence"][0]["worn_name"], json!("Sir Knight"));
    // A public door admits a member.
    let (status, joined) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/join"),
        &dame,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200, "{joined}");
    assert_eq!(joined["presence"].as_array().expect("presence").len(), 2);
    // A troll costume is barred from a room that does not want it.
    let (status, refused) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/join"),
        &linz,
        Some(json!({"worn_name": "troll:bramble"})),
    )
    .await;
    assert_eq!(status, 403, "{refused}");
    assert!(
        refused["error"]
            .as_str()
            .unwrap_or("")
            .contains("Troll costumes"),
        "{refused}"
    );

    // Talk flows, and wears the worn name.
    let (status, line) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/posts"),
        &dame,
        Some(json!({"body": "The answer is forty-two."})),
    )
    .await;
    assert_eq!(status, 200, "{line}");
    assert_eq!(line["worn_name"], json!("dame"));
    let answer_id = line["id"].as_u64().expect("line id");

    // The kept stretch is bounded: past the stretch, the oldest
    // lines are GONE — proven by absence from the read.
    for index in 0..55 {
        let (status, line) = call(
            &client,
            &core.url,
            "POST",
            &format!("{room}/posts"),
            &knight,
            Some(json!({"body": format!("stretch line {index}")})),
        )
        .await;
        assert_eq!(status, 200, "{line}");
    }
    let (status, read) = call(&client, &core.url, "GET", &room, &dame, None).await;
    assert_eq!(status, 200, "{read}");
    let messages = read["messages"].as_array().expect("messages").clone();
    assert_eq!(messages.len(), 50, "the stretch keeps its bound");
    assert!(
        !messages
            .iter()
            .any(|m| m["body"] == json!("The answer is forty-two.")),
        "the fallen line must be absent, not hidden: {read}"
    );
    assert_eq!(messages[0]["body"], json!("stretch line 5"));

    // Slow mode: the host raises it, and a too-fast second line
    // is refused with the room's sentence.
    let (status, _) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/settings"),
        &knight,
        Some(json!({"slow_seconds": 3600})),
    )
    .await;
    assert_eq!(status, 200);
    // A fresh poster (linz has spoken no line yet, so slow mode
    // has nothing of hers to hold): her first line stands, her
    // second is held.
    let (status, joined) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/join"),
        &linz,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200, "{joined}");
    let (status, line) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/posts"),
        &linz,
        Some(json!({"body": "once"})),
    )
    .await;
    assert_eq!(status, 200, "{line}");
    let (status, refused) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/posts"),
        &linz,
        Some(json!({"body": "twice, too fast"})),
    )
    .await;
    assert_eq!(status, 400, "{refused}");
    assert!(
        refused["error"]
            .as_str()
            .unwrap_or("")
            .contains("Slow mode"),
        "{refused}"
    );
    let (status, _) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/settings"),
        &knight,
        Some(json!({"slow_seconds": 0})),
    )
    .await;
    assert_eq!(status, 200);

    // A report captures the stretch for the Table: the case
    // stands in the Table's own state, snapshot and all.
    let (status, report) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/report"),
        &dame,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200, "{report}");
    assert_eq!(report["flagged_by"], json!("dame"));
    assert!(
        report["body"]
            .as_str()
            .unwrap_or("")
            .contains("stretch line 54"),
        "{report}"
    );
    let (status, table) = call(&client, &core.url, "GET", "/api/v1/table", &knight, None).await;
    assert_eq!(status, 200, "{table}");
    let cases = table["cases"].as_array().expect("cases").clone();
    assert!(
        cases.iter().any(|case| case["body"]
            .as_str()
            .unwrap_or("")
            .contains("stretch line 54")),
        "the reported stretch stands before the Table: {table}"
    );
    let _ = answer_id;

    // The host closes the public room and opens the invited one.
    let (status, _) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/close"),
        &knight,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200);
    let (status, opened) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/open"),
        &knight,
        Some(json!({"door": "invited", "invited": ["dame"]})),
    )
    .await;
    assert_eq!(status, 200, "{opened}");
    // The uninvited are refused, and cannot even read the room.
    let (status, refused) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/join"),
        &linz,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 403, "{refused}");
    let (status, _) = call(&client, &core.url, "GET", &room, &linz, None).await;
    assert_eq!(status, 403);
    // The invited are admitted.
    let (status, joined) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/join"),
        &dame,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200, "{joined}");

    // Pin to the board: a line in the invited room becomes a
    // standing board post with its author attached, read back
    // through the boards roads.
    let (status, _) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/join"),
        &knight,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200);
    let (status, line) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/posts"),
        &dame,
        Some(json!({"body": "Keep this one: the gate code is on the board."})),
    )
    .await;
    assert_eq!(status, 200, "{line}");
    let line_id = line["id"].as_u64().expect("line id");
    // A non-host without the marks cannot pin it.
    let (status, refused) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/pin"),
        &dame,
        Some(json!({"message_id": line_id})),
    )
    .await;
    assert_eq!(status, 403, "{refused}");
    // The marks raise it: three distinct Rise marks, and the
    // pin road opens to the member who stands in the room.
    for token in [&knight, &dame] {
        let (status, marked) = call(
            &client,
            &core.url,
            "POST",
            &format!("{room}/marks"),
            token,
            Some(json!({"message_id": line_id, "mark": "rise"})),
        )
        .await;
        assert_eq!(status, 200, "{marked}");
    }
    // (The third Rise mark, and the marks-pin road itself, are
    // pinned at the store in `core/src/chatrooms.rs`; here the
    // host's own pin is the road under test.)
    let (status, pinned) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/pin"),
        &knight,
        Some(json!({"message_id": line_id})),
    )
    .await;
    assert_eq!(status, 200, "{pinned}");
    assert_eq!(pinned["author"], json!("dame"));
    let (status, board) = call(
        &client,
        &core.url,
        "GET",
        &format!("/api/v1/boards/{topic}"),
        &linz,
        None,
    )
    .await;
    assert_eq!(status, 200, "{board}");
    assert!(
        board["posts"]
            .as_array()
            .expect("posts")
            .iter()
            .any(
                |post| post["body"] == json!("Keep this one: the gate code is on the board.")
                    && post["author"] == json!("dame")
            ),
        "the pinned line stands on the board with its author: {board}"
    );

    // Members-only: costumes allowed in the room at large still
    // never stand as members behind this door.
    let (status, _) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/close"),
        &knight,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200);
    let (status, opened) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/open"),
        &knight,
        Some(json!({"door": "members", "allow_trolls": true})),
    )
    .await;
    assert_eq!(status, 200, "{opened}");
    let (status, joined) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/join"),
        &dame,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200, "{joined}");
    let (status, refused) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/join"),
        &linz,
        Some(json!({"worn_name": "troll:bramble"})),
    )
    .await;
    assert_eq!(status, 403, "{refused}");
    assert!(
        refused["error"]
            .as_str()
            .unwrap_or("")
            .contains("members only"),
        "{refused}"
    );
    // Heartbeat and leave round out presence.
    let (status, beat) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/heartbeat"),
        &dame,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200, "{beat}");
    let (status, left) = call(
        &client,
        &core.url,
        "POST",
        &format!("{room}/leave"),
        &dame,
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200, "{left}");
    assert_eq!(left["presence"].as_array().expect("presence").len(), 0);
}
