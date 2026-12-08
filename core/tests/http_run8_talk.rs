//! Run8 LaneA: Talk DM and room-post notifications over HTTP.
//! A stored DM produces exactly one "talk" notification for the
//! recipient (never the sender, never a third member, never the
//! message body); a stored room line produces exactly one "room"
//! notification for each member standing in the room except the
//! poster (presence is the roster). Lab accounts only; temp
//! state only.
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
    let config = json!({"listen_address":"127.0.0.1","listen_port":port,"lan_enabled":false,"mesh_enabled":false});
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
        if let Ok(r) = client.get(format!("{}/health", core.url)).send().await {
            if r.status() == 200 {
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
    store
        .complete_activation(
            &ticket,
            "correct horse battery",
            &format!("{name}@example.com"),
            &pubkey,
            None,
            now,
        )
        .expect("complete activation")
        .access_token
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

async fn notifications(client: &reqwest::Client, base: &str, token: &str) -> Vec<Value> {
    let (status, list) = call(
        client,
        base,
        "GET",
        "/api/v1/notifications",
        Some(token),
        None,
    )
    .await;
    assert_eq!(status, 200, "{list}");
    list.as_array().expect("notifications array").clone()
}

async fn send_dm(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    to: &str,
    body: &str,
) -> (u16, Value) {
    call(
        client,
        base,
        "POST",
        "/api/v1/talk",
        Some(token),
        Some(json!({"to": to, "body": body})),
    )
    .await
}

#[tokio::test]
async fn dm_send_notifies_recipient_exactly_once_and_no_one_else() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let sage = seed_invitee(dir.path(), "knight", "sage", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    let secret_body = "a secret sentence about otters";
    let (status, sent) = send_dm(&client, base, &knight, "dame", secret_body).await;
    assert_eq!(status, 200, "{sent}");
    let message_id = sent["id"].as_u64().expect("message id");

    // The recipient: exactly one talk entry, right shape, no body.
    let hers = notifications(&client, base, &dame).await;
    assert_eq!(hers.len(), 1, "{hers:?}");
    let entry = &hers[0];
    assert_eq!(entry["kind"], "talk");
    assert_eq!(entry["owner"], "dame");
    assert_eq!(entry["source_identity"], "knight");
    assert_eq!(entry["summary"], "New message from knight");
    assert_eq!(entry["payload"]["with"], "knight");
    assert_eq!(entry["payload"]["message_id"], message_id.to_string());
    assert_eq!(entry["dedupe_key"], format!("talk:{message_id}"));
    assert_eq!(entry["read"], false);
    let rendered = serde_json::to_string(&hers).expect("render");
    assert!(!rendered.contains(secret_body), "body leaked: {rendered}");
    assert!(!rendered.contains("otters"), "body leaked: {rendered}");

    // The sender and a third member: nothing.
    assert!(notifications(&client, base, &knight).await.is_empty());
    assert!(notifications(&client, base, &sage).await.is_empty());

    // A member writing to themselves is not notified: the
    // contact rule refuses a self-send before anything is
    // stored (403), and the producer's from != to guard covers
    // any road that ever stores one.
    let (status, _sent) = send_dm(&client, base, &knight, "knight", "note to self").await;
    assert_eq!(status, 403, "self-send refused before storage");
    assert!(notifications(&client, base, &knight).await.is_empty());

    // The other direction notifies the other member, once.
    let (status, sent) = send_dm(&client, base, &dame, "knight", "back at you").await;
    assert_eq!(status, 200, "{sent}");
    let reply_id = sent["id"].as_u64().expect("message id");
    let his = notifications(&client, base, &knight).await;
    assert_eq!(his.len(), 1, "{his:?}");
    assert_eq!(his[0]["summary"], "New message from dame");
    assert_eq!(his[0]["payload"]["message_id"], reply_id.to_string());
    assert_eq!(his[0]["dedupe_key"], format!("talk:{reply_id}"));
    // And dame's count is unchanged by her own send.
    assert_eq!(notifications(&client, base, &dame).await.len(), 1);
}

#[tokio::test]
async fn concurrent_distinct_dms_each_notify_once() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let core = spawn_core(dir.path()).await;
    let base = core.url.clone();

    // Six distinct messages sent concurrently.
    let mut handles = Vec::new();
    for i in 0..6 {
        let client = reqwest::Client::new();
        let base = base.clone();
        let token = knight.clone();
        handles.push(tokio::spawn(async move {
            let (status, sent) = send_dm(
                &client,
                &base,
                &token,
                "dame",
                &format!("concurrent hello {i}"),
            )
            .await;
            assert_eq!(status, 200, "{sent}");
            sent["id"].as_u64().expect("message id")
        }));
    }
    let mut ids: Vec<u64> = Vec::new();
    for handle in handles {
        ids.push(handle.await.expect("send task"));
    }
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 6, "distinct messages, distinct ids: {ids:?}");

    let client = reqwest::Client::new();
    let hers = notifications(&client, &base, &dame).await;
    assert_eq!(hers.len(), 6, "{hers:?}");
    let mut notified_ids: Vec<u64> = hers
        .iter()
        .map(|n| {
            assert_eq!(n["kind"], "talk");
            assert_eq!(n["summary"], "New message from knight");
            n["payload"]["message_id"]
                .as_str()
                .expect("message_id string")
                .parse()
                .expect("message_id number")
        })
        .collect();
    notified_ids.sort_unstable();
    assert_eq!(notified_ids, ids, "one notification per distinct message");
    let mut keys: Vec<String> = hers
        .iter()
        .map(|n| n["dedupe_key"].as_str().expect("dedupe key").to_string())
        .collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), 6, "distinct dedupe keys: {keys:?}");
    assert!(notifications(&client, &base, &knight).await.is_empty());
}

/// Found the lab boards the way http_rooms does: knight plants
/// three seeds for dame, dame answers, the completion founds the
/// boards with knight as founder/host. Returns topic id + name.
async fn found_board(
    client: &reqwest::Client,
    base: &str,
    knight: &str,
    dame: &str,
) -> (String, String) {
    let (status, planted) = call(
        client,
        base,
        "POST",
        "/api/v1/seeds/plant",
        Some(knight),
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
    let (status, pending) = call(
        client,
        base,
        "GET",
        "/api/v1/seeds/pending",
        Some(dame),
        None,
    )
    .await;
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
            Some(dame),
            Some(json!({"kind": "text", "body": "Gladly."})),
        )
        .await;
        assert_eq!(status, 200, "{answered}");
    }
    let (status, boards) = call(client, base, "GET", "/api/v1/boards", Some(knight), None).await;
    assert_eq!(status, 200, "{boards}");
    let boards = boards["boards"].as_array().expect("boards").clone();
    assert_eq!(boards.len(), 3, "{boards:?}");
    (
        boards[0]["topic_id"]
            .as_str()
            .expect("topic id")
            .to_string(),
        boards[0]["name"].as_str().expect("board name").to_string(),
    )
}

#[tokio::test]
async fn room_post_notifies_standing_members_except_poster() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let sage = seed_invitee(dir.path(), "knight", "sage", now);
    let bard = seed_invitee(dir.path(), "knight", "bard", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let (topic, board_name) = found_board(&client, base, &knight, &dame).await;
    let room = format!("/api/v1/rooms/{topic}");

    let (status, opened) = call(
        &client,
        base,
        "POST",
        &format!("{room}/open"),
        Some(&knight),
        Some(json!({"door": "public"})),
    )
    .await;
    assert_eq!(status, 200, "{opened}");
    let room_name = opened["name"].as_str().expect("room name").to_string();
    assert_eq!(room_name, board_name, "the room carries the board's name");

    // knight, dame and sage stand in the room; bard never joins.
    for (token, worn) in [(&knight, "knight"), (&dame, "dame"), (&sage, "sage")] {
        let (status, joined) = call(
            &client,
            base,
            "POST",
            &format!("{room}/join"),
            Some(token),
            Some(json!({"worn_name": worn})),
        )
        .await;
        assert_eq!(status, 200, "{joined}");
    }

    let secret_body = "room secret words about zebras";
    let (status, posted) = call(
        &client,
        base,
        "POST",
        &format!("{room}/posts"),
        Some(&knight),
        Some(json!({"body": secret_body})),
    )
    .await;
    assert_eq!(status, 200, "{posted}");
    let line_id = posted["id"].as_u64().expect("line id");

    // Each standing member except the poster: exactly one room entry.
    for token in [&dame, &sage] {
        let list = notifications(&client, base, token).await;
        assert_eq!(list.len(), 1, "{list:?}");
        let entry = &list[0];
        assert_eq!(entry["kind"], "room");
        assert_eq!(entry["source_identity"], "knight");
        assert_eq!(
            entry["summary"],
            format!("New post in {room_name} from knight")
        );
        assert_eq!(entry["payload"]["topic_id"], topic);
        assert_eq!(entry["payload"]["line_id"], line_id.to_string());
        assert_eq!(entry["dedupe_key"], format!("room:{topic}:{line_id}"));
        let rendered = serde_json::to_string(&list).expect("render");
        assert!(!rendered.contains(secret_body), "body leaked: {rendered}");
        assert!(!rendered.contains("zebras"), "body leaked: {rendered}");
    }
    // The poster and the member who never stood in the room: none.
    assert!(notifications(&client, base, &knight).await.is_empty());
    assert!(notifications(&client, base, &bard).await.is_empty());

    // Sage leaves; dame posts. Standing knight is notified,
    // the poster is not, and sage (no longer standing) is not.
    let (status, _left) = call(
        &client,
        base,
        "POST",
        &format!("{room}/leave"),
        Some(&sage),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let (status, posted) = call(
        &client,
        base,
        "POST",
        &format!("{room}/posts"),
        Some(&dame),
        Some(json!({"body": "second line"})),
    )
    .await;
    assert_eq!(status, 200, "{posted}");
    let his = notifications(&client, base, &knight).await;
    assert_eq!(his.len(), 1, "{his:?}");
    assert_eq!(his[0]["kind"], "room");
    assert_eq!(
        his[0]["summary"],
        format!("New post in {room_name} from dame")
    );
    assert_eq!(notifications(&client, base, &dame).await.len(), 1);
    assert_eq!(notifications(&client, base, &sage).await.len(), 1);
    assert!(notifications(&client, base, &bard).await.is_empty());
}
