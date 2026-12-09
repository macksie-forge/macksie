//! BENEVOLENCE B1 "TWO HANDS" over HTTP (BENEVOLENCE.md §7's
//! proof bar): one Core on the wire, two lab members — knight
//! offers brakes (WHEELS, Task), dame answers, knight accepts
//! and a Talk thread opens, both close, the Book shows the act,
//! and `standing.jsonl` gains the helper's 9 and the receiver's
//! 3 with both names as witnesses. A card carrying a home
//! address is refused in plain words and writes nothing, and a
//! family account is refused at the roads. Lab accounts only;
//! temp state only; accounts.json untouched by hand.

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

#[tokio::test]
async fn benevolence_two_hands_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let kid = seed_invitee(dir.path(), "knight", "kid", now);
    {
        let store = accounts::load_accounts_store(Some(dir.path())).expect("accounts store");
        store.set_family("kid", true, now).expect("mark family");
    }
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // No session, no board: the roads refuse the anonymous.
    let (status, _) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/boards",
        None,
        None,
    )
    .await;
    assert_eq!(status, 401);

    // The one board stands, empty.
    let (status, boards) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/boards",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{boards}");
    assert_eq!(boards["places"][0]["place"], "Crestview");
    assert_eq!(boards["places"][0]["open"], 0);
    assert_eq!(boards["places"][0]["cards"], 0);

    // The refused card: a home address in the words comes back
    // in plain words and writes NOTHING.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/cards",
        Some(&dame),
        Some(json!({
            "kind": "ask", "family": "WHEELS", "gift": "time",
            "title": "Car won't start",
            "words": "Come to 123 Main Street and jump it before my shift.",
            "band": "errand"
        })),
    )
    .await;
    assert_eq!(status, 400, "{refusal}");
    assert!(
        refusal["error"]
            .as_str()
            .expect("error")
            .contains("never carries a home address"),
        "{refusal}"
    );
    let (status, board) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/boards/Crestview",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        board["cards"].as_array().expect("cards").len(),
        0,
        "the refusal wrote nothing"
    );
    assert!(
        !dir.path().join("benevolence.json").exists()
            || !std::fs::read_to_string(dir.path().join("benevolence.json"))
                .expect("read")
                .contains("Car won't start"),
        "no refused card rests in the store"
    );

    // Knight offers brakes: WHEELS, a Task, talent.
    let (status, card) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/cards",
        Some(&knight),
        Some(json!({
            "kind": "offer", "family": "WHEELS", "gift": "talent",
            "title": "Brakes, batteries, alternators",
            "words": "My driveway, your parts, Saturday.",
            "band": "task"
        })),
    )
    .await;
    assert_eq!(status, 200, "{card}");
    assert_eq!(card["family"], "WHEELS");
    assert_eq!(card["band"], "task");
    assert_eq!(card["risky"], false);
    assert_eq!(card["state"], "open");
    assert_eq!(card["board"], "Crestview");
    let card_id = card["id"].as_str().expect("card id").to_string();

    // Knight cannot answer his own card.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/cards/{card_id}/answer"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 400);
    assert!(
        refusal["error"]
            .as_str()
            .expect("error")
            .contains("your own card")
    );

    // Dame answers: for an OFFER, she receives knight's help.
    let (status, act) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/cards/{card_id}/answer"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{act}");
    assert_eq!(act["helper"], "knight");
    assert_eq!(act["receiver"], "dame");
    assert_eq!(act["state"], "open");
    let act_id = act["id"].as_str().expect("act id").to_string();

    // Dame cannot accept — the card is knight's.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/cards/{card_id}/accept"),
        Some(&dame),
        Some(json!({ "act_id": act_id })),
    )
    .await;
    assert_eq!(status, 400);

    // Knight accepts: the pair's Talk thread opens.
    let (status, accepted) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/cards/{card_id}/accept"),
        Some(&knight),
        Some(json!({ "act_id": act_id })),
    )
    .await;
    assert_eq!(status, 200, "{accepted}");
    assert_eq!(accepted["talk_thread_id"], "dame:knight");
    assert_eq!(accepted["thread_opened"], true);
    // The opening line stands in the pair's Talk conversation.
    let (status, talk) = call(
        &client,
        base,
        "GET",
        "/api/v1/talk?since=0",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{talk}");
    let bodies: Vec<String> = talk["messages"]
        .as_array()
        .expect("messages")
        .iter()
        .filter_map(|message| message["body"].as_str().map(str::to_string))
        .collect();
    assert!(
        bodies
            .iter()
            .any(|body| body.contains("A Benevolence act is accepted")),
        "the Talk thread opened with its line: {bodies:?}"
    );

    // The first key (dame) mints NOTHING.
    let (status, first) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/acts/{act_id}/close"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{first}");
    assert_eq!(first["close_pending"], true);
    assert_eq!(first["act"]["close_pending_by"], "dame");
    assert_eq!(first["minted"].as_array().expect("minted").len(), 0);
    assert!(
        !dir.path().join("standing.jsonl").exists(),
        "no mint before the close completes"
    );

    // The same key again completes nothing.
    let (status, again) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/acts/{act_id}/close"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(again["close_pending"], true);
    assert_eq!(again["minted"].as_array().expect("minted").len(), 0);

    // The other key (knight) completes it: helper 9, receiver 3.
    let (status, closed) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/acts/{act_id}/close"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{closed}");
    assert_eq!(closed["close_pending"], false);
    assert_eq!(closed["act"]["state"], "closed");
    let minted = closed["minted"].as_array().expect("minted");
    assert_eq!(minted.len(), 2);
    assert_eq!(minted[0]["member"], "knight");
    assert_eq!(minted[0]["amount"], 9);
    assert_eq!(minted[0]["role"], "helper");
    assert_eq!(minted[1]["member"], "dame");
    assert_eq!(minted[1]["amount"], 3);
    assert_eq!(minted[1]["role"], "receiver");
    assert_eq!(minted[0]["witnesses"], json!(["knight", "dame"]));
    assert_eq!(minted[0]["source"], "benevolence");

    // The Book shows the act, to either member who asks.
    let (status, book) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/book?member=dame",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{book}");
    let acts = book["acts"].as_array().expect("acts");
    assert_eq!(acts.len(), 1);
    assert_eq!(acts[0]["id"], act_id);
    assert_eq!(acts[0]["title"], "Brakes, batteries, alternators");
    // Another member's view of dame carries no standing field;
    // dame's own Book does.
    assert!(book.get("standing").is_none(), "{book}");
    let (status, own_book) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/book?member=dame",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(own_book["standing"], 3);

    // The Standing roads read the totals from the ledger.
    let (status, standing) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/standing?member=knight",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{standing}");
    assert_eq!(standing["total"], 9);
    assert_eq!(standing["lines"].as_array().expect("lines").len(), 1);
    let (status, standing) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/standing?member=dame",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(standing["total"], 3);

    // On disk: standing.jsonl holds the two chained lines at
    // 0600, and benevolence.json rests at 0600.
    let text = std::fs::read_to_string(dir.path().join("standing.jsonl")).expect("standing file");
    let lines: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).expect("line json"))
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(
        lines[0]["prev_hash"],
        "0000000000000000000000000000000000000000000000000000000000000000"
    );
    assert_eq!(lines[1]["prev_hash"], lines[0]["hash"]);
    use std::os::unix::fs::PermissionsExt;
    for name in ["standing.jsonl", "benevolence.json"] {
        let mode = std::fs::metadata(dir.path().join(name))
            .expect("metadata")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "{name} must rest at 0600");
    }

    // A family account is refused at the roads, in the family
    // sentence (§5.5).
    let (status, refusal) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/boards",
        Some(&kid),
        None,
    )
    .await;
    assert_eq!(status, 403, "{refusal}");
    assert!(
        refusal["error"]
            .as_str()
            .expect("error")
            .contains("no Benevolence matching"),
        "{refusal}"
    );
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/cards",
        Some(&kid),
        Some(json!({
            "kind": "offer", "family": "TABLE", "gift": "time",
            "title": "Cookies", "words": "I baked too many.", "band": "errand"
        })),
    )
    .await;
    assert_eq!(status, 403, "{refusal}");
}

/// One whole Errand close over HTTP: knight offers, dame
/// answers, knight accepts, both keys turn. Returns the
/// completing close's answer.
async fn close_errand_over_http(
    client: &reqwest::Client,
    base: &str,
    knight: &str,
    dame: &str,
) -> Value {
    let (status, card) = call(
        client,
        base,
        "POST",
        "/api/v1/benevolence/cards",
        Some(knight),
        Some(json!({
            "kind": "offer", "family": "OTHER", "gift": "time",
            "title": "A hand with the work",
            "words": "A hand with the work, as the card says.",
            "band": "errand"
        })),
    )
    .await;
    assert_eq!(status, 200, "{card}");
    let card_id = card["id"].as_str().expect("card id").to_string();
    let (status, act) = call(
        client,
        base,
        "POST",
        &format!("/api/v1/benevolence/cards/{card_id}/answer"),
        Some(dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{act}");
    let act_id = act["id"].as_str().expect("act id").to_string();
    let (status, _) = call(
        client,
        base,
        "POST",
        &format!("/api/v1/benevolence/cards/{card_id}/accept"),
        Some(knight),
        Some(json!({ "act_id": act_id })),
    )
    .await;
    assert_eq!(status, 200);
    let (status, first) = call(
        client,
        base,
        "POST",
        &format!("/api/v1/benevolence/acts/{act_id}/close"),
        Some(dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{first}");
    assert_eq!(first["close_pending"], true);
    let (status, closed) = call(
        client,
        base,
        "POST",
        &format!("/api/v1/benevolence/acts/{act_id}/close"),
        Some(knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{closed}");
    assert_eq!(closed["close_pending"], false);
    closed
}

#[tokio::test]
async fn benevolence_suspensions_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let sage = seed_invitee(dir.path(), "knight", "sage", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // No session, no suspensions: the roads refuse the
    // anonymous, reading and writing alike.
    let (status, _) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/suspensions",
        None,
        None,
    )
    .await;
    assert_eq!(status, 401);
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/suspend",
        None,
        Some(json!({ "member": "dame", "reason": "A pattern." })),
    )
    .await;
    assert_eq!(status, 401);

    // A member who holds no seat cannot suspend a mint.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/suspend",
        Some(&sage),
        Some(json!({ "member": "dame", "reason": "A pattern." })),
    )
    .await;
    assert_eq!(status, 403, "{refusal}");
    assert_eq!(
        refusal["error"].as_str().expect("error"),
        "Only a seated member of the Round Table can suspend a mint."
    );

    // Knight takes his seat at the Table (the seat road is
    // voluntary), then the suspension stands.
    let (status, seat) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/seat",
        Some(&knight),
        Some(json!({ "sit": true })),
    )
    .await;
    assert_eq!(status, 200, "{seat}");
    let (status, suspension) = call(
        &client, base, "POST", "/api/v1/benevolence/suspend", Some(&knight),
        Some(json!({ "member": "dame", "reason": "Reciprocal closes, one afternoon, no witnesses." })),
    )
    .await;
    assert_eq!(status, 200, "{suspension}");
    assert_eq!(suspension["member"], "dame");
    assert_eq!(suspension["by"], "knight");
    assert_eq!(
        suspension["reason"],
        "Reciprocal closes, one afternoon, no witnesses."
    );
    assert_eq!(suspension["standing"], true);
    assert_eq!(suspension["lifted_by"], Value::Null);
    assert_eq!(suspension["lifted_at"], Value::Null);

    // The standing road names it for the target.
    let (status, standing) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/standing?member=dame",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{standing}");
    assert_eq!(standing["mint_suspended"], true);
    assert_eq!(standing["suspension"]["member"], "dame");
    assert_eq!(standing["suspension"]["standing"], true);

    // A close under the suspension: dame's line rests at 0
    // while knight's mints full, and the act carries the note.
    let closed = close_errand_over_http(&client, base, &knight, &dame).await;
    let minted = closed["minted"].as_array().expect("minted");
    assert_eq!(minted.len(), 2);
    assert_eq!(minted[0]["member"], "knight");
    assert_eq!(minted[0]["amount"], 3);
    assert_eq!(minted[1]["member"], "dame");
    assert_eq!(minted[1]["amount"], 0);
    let notes = closed["act"]["mint_notes"].as_array().expect("mint notes");
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[1]["member"], "dame");
    assert_eq!(notes[1]["rest"], "suspension");
    assert_eq!(notes[0]["rest"], Value::Null);

    // The suspensions road lists the record, standing.
    let (status, list) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/suspensions",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{list}");
    let records = list["suspensions"].as_array().expect("suspensions");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["member"], "dame");
    assert_eq!(records[0]["standing"], true);

    // The lift, by the seat: the record stands lifted, and the
    // standing road reads clear again.
    let (status, lifted) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/suspend/lift",
        Some(&knight),
        Some(json!({ "member": "dame" })),
    )
    .await;
    assert_eq!(status, 200, "{lifted}");
    assert_eq!(lifted["standing"], false);
    assert_eq!(lifted["lifted_by"], "knight");
    assert!(lifted["lifted_at"].as_u64().is_some(), "{lifted}");
    let (status, standing) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/standing?member=dame",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{standing}");
    assert_eq!(standing["mint_suspended"], false);
    assert_eq!(standing["suspension"], Value::Null);

    // A later close mints dame again.
    let closed = close_errand_over_http(&client, base, &knight, &dame).await;
    let minted = closed["minted"].as_array().expect("minted");
    assert_eq!(minted[0]["amount"], 3);
    assert_eq!(minted[1]["amount"], 3);
}

#[tokio::test]
async fn benevolence_pair_cap_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // Three knight<->dame Errand closes mint full, both ways.
    for _ in 0..3 {
        let closed = close_errand_over_http(&client, base, &knight, &dame).await;
        let minted = closed["minted"].as_array().expect("minted");
        assert_eq!(minted[0]["amount"], 3);
        assert_eq!(minted[1]["amount"], 3);
    }
    // The fourth rests under the pair rule: both lines stand
    // at 0, and the close answer's act carries the pair notes.
    let closed = close_errand_over_http(&client, base, &knight, &dame).await;
    let minted = closed["minted"].as_array().expect("minted");
    assert_eq!(minted.len(), 2);
    assert_eq!(minted[0]["amount"], 0);
    assert_eq!(minted[1]["amount"], 0);
    let notes = closed["act"]["mint_notes"].as_array().expect("mint notes");
    assert_eq!(notes.len(), 2);
    for note in notes {
        assert_eq!(note["amount"], 3);
        assert_eq!(note["minted"], 0);
        assert_eq!(note["rest"], "pair");
        assert!(
            note["words"]
                .as_str()
                .expect("words")
                .starts_with("Mint rested by the pair rule."),
            "{note}"
        );
    }
}

#[tokio::test]
async fn benevolence_mine_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let sage = seed_invitee(dir.path(), "knight", "sage", now);
    let kid = seed_invitee(dir.path(), "knight", "kid", now);
    {
        let store = accounts::load_accounts_store(Some(dir.path())).expect("accounts store");
        store.set_family("kid", true, now).expect("mark family");
    }
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // No session, no mine.
    let (status, _) = call(&client, base, "GET", "/api/v1/benevolence/mine", None, None).await;
    assert_eq!(status, 401);

    // Empty hands at the start.
    let (status, mine) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/mine",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{mine}");
    assert_eq!(mine["member"], "knight");
    assert_eq!(mine["acts"].as_array().expect("acts").len(), 0);

    // Knight offers brakes (Task); dame answers.
    let (status, card) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/cards",
        Some(&knight),
        Some(json!({
            "kind": "offer", "family": "WHEELS", "gift": "talent",
            "title": "Brakes, batteries, alternators",
            "words": "My driveway, your parts, Saturday.",
            "band": "task"
        })),
    )
    .await;
    assert_eq!(status, 200, "{card}");
    let card_id = card["id"].as_str().expect("card id").to_string();
    let (status, act) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/cards/{card_id}/answer"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{act}");
    let act_id = act["id"].as_str().expect("act id").to_string();

    // The answered act stands in BOTH parties' mine, each view
    // naming the other party and the caller's own role.
    let (status, mine) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/mine",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{mine}");
    let acts = mine["acts"].as_array().expect("acts");
    assert_eq!(acts.len(), 1, "{mine}");
    assert_eq!(acts[0]["id"], act_id);
    assert_eq!(acts[0]["card_id"], card_id);
    assert_eq!(acts[0]["title"], "Brakes, batteries, alternators");
    assert_eq!(acts[0]["family"], "WHEELS");
    assert_eq!(acts[0]["kind"], "offer");
    assert_eq!(acts[0]["band"], "task");
    assert_eq!(acts[0]["other"], "knight");
    assert_eq!(acts[0]["role"], "receiver");
    assert_eq!(acts[0]["state"], "open");
    assert_eq!(acts[0]["close_pending_by"], Value::Null);
    assert!(acts[0]["created_at"].as_u64().is_some(), "{mine}");
    let (status, mine) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/mine",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{mine}");
    let acts = mine["acts"].as_array().expect("acts");
    assert_eq!(acts.len(), 1);
    assert_eq!(acts[0]["other"], "dame");
    assert_eq!(acts[0]["role"], "helper");

    // A ?member= query names nobody: knight asking for dame's
    // hand still reads knight's own acts, and sage's hand is
    // empty even when he asks for knight's.
    let (status, mine) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/mine?member=dame",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{mine}");
    assert_eq!(mine["member"], "knight");
    assert_eq!(mine["acts"].as_array().expect("acts").len(), 1);
    assert_eq!(mine["acts"][0]["other"], "dame");
    let (status, mine) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/mine?member=knight",
        Some(&sage),
        None,
    )
    .await;
    assert_eq!(status, 200, "{mine}");
    assert_eq!(mine["member"], "sage");
    assert_eq!(mine["acts"].as_array().expect("acts").len(), 0);

    // Accept, then the first close key: the act stands in mine
    // as close_pending, naming who holds the key.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/cards/{card_id}/accept"),
        Some(&knight),
        Some(json!({ "act_id": act_id })),
    )
    .await;
    assert_eq!(status, 200);
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/acts/{act_id}/close"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let (status, mine) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/mine",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{mine}");
    let acts = mine["acts"].as_array().expect("acts");
    assert_eq!(acts.len(), 1);
    assert_eq!(acts[0]["state"], "close_pending");
    assert_eq!(acts[0]["close_pending_by"], "dame");

    // The second key closes it: the act leaves BOTH mines and
    // stands in the Book.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/acts/{act_id}/close"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    for token in [&knight, &dame] {
        let (status, mine) = call(
            &client,
            base,
            "GET",
            "/api/v1/benevolence/mine",
            Some(token),
            None,
        )
        .await;
        assert_eq!(status, 200, "{mine}");
        assert_eq!(mine["acts"].as_array().expect("acts").len(), 0, "{mine}");
    }
    let (status, book) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/book?member=dame",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{book}");
    assert_eq!(book["acts"].as_array().expect("acts").len(), 1);
    assert_eq!(book["acts"][0]["id"], act_id);

    // A withdrawn card's act never stands in mine: dame asks,
    // sage answers, dame withdraws, and both hands read empty.
    let (status, card2) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/cards",
        Some(&dame),
        Some(json!({
            "kind": "ask", "family": "TABLE", "gift": "time",
            "title": "Ride to the store",
            "words": "My car is in the shop this week.",
            "band": "errand"
        })),
    )
    .await;
    assert_eq!(status, 200, "{card2}");
    let card2_id = card2["id"].as_str().expect("card id").to_string();
    let (status, act2) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/cards/{card2_id}/answer"),
        Some(&sage),
        None,
    )
    .await;
    assert_eq!(status, 200, "{act2}");
    // While it stands, sage (the helper on an ask) holds it.
    let (status, mine) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/mine",
        Some(&sage),
        None,
    )
    .await;
    assert_eq!(status, 200, "{mine}");
    assert_eq!(mine["acts"].as_array().expect("acts").len(), 1);
    assert_eq!(mine["acts"][0]["role"], "helper");
    assert_eq!(mine["acts"][0]["other"], "dame");
    assert_eq!(mine["acts"][0]["kind"], "ask");
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/cards/{card2_id}/withdraw"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    for token in [&dame, &sage] {
        let (status, mine) = call(
            &client,
            base,
            "GET",
            "/api/v1/benevolence/mine",
            Some(token),
            None,
        )
        .await;
        assert_eq!(status, 200, "{mine}");
        assert_eq!(mine["acts"].as_array().expect("acts").len(), 0, "{mine}");
    }

    // A family account is refused on the mine road too, in the
    // family sentence.
    let (status, refusal) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/mine",
        Some(&kid),
        None,
    )
    .await;
    assert_eq!(status, 403, "{refusal}");
    assert!(
        refusal["error"]
            .as_str()
            .expect("error")
            .contains("no Benevolence matching"),
        "{refusal}"
    );
}

#[tokio::test]
async fn benevolence_places_expiry_patterns_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // No session on the new roads: the patterns list and the
    // pattern mark both refuse the anonymous.
    let (status, _) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/patterns",
        None,
        None,
    )
    .await;
    assert_eq!(status, 401);
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/acts/some-act/pattern",
        None,
        Some(json!({ "note": "How we did it." })),
    )
    .await;
    assert_eq!(status, 401);

    // A board is born giving, not begging: an ask to an unborn
    // place is refused in the birth sentence, verbatim.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/cards",
        Some(&knight),
        Some(json!({
            "board": "Niceville", "kind": "ask", "family": "TABLE", "gift": "time",
            "title": "Two dinners", "words": "Home from hospital Thursday.",
            "band": "errand"
        })),
    )
    .await;
    assert_eq!(status, 400, "{refusal}");
    assert_eq!(
        refusal["error"].as_str().expect("error"),
        "A board is born giving, not begging: Niceville has no board yet, and a board opens with its first offer. Post an offer and the board stands."
    );

    // The founding offer opens Niceville, with a chosen span.
    let (status, card) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/cards",
        Some(&knight),
        Some(json!({
            "board": "Niceville", "kind": "offer", "family": "TABLE", "gift": "time",
            "title": "Soup Sundays", "words": "I cook too much on Sundays.",
            "band": "errand", "expires_in_days": 365
        })),
    )
    .await;
    assert_eq!(status, 200, "{card}");
    assert_eq!(card["board"], "Niceville");
    let expires_at = card["expires_at"].as_u64().expect("expiry rides the card");
    assert!(expires_at > now + 364 * 86_400, "{card}");

    // A span outside 1..=365 refuses in plain words.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/cards",
        Some(&knight),
        Some(json!({
            "kind": "offer", "family": "OTHER", "gift": "time",
            "title": "A hand", "words": "A hand with the work.",
            "band": "errand", "expires_in_days": 0
        })),
    )
    .await;
    assert_eq!(status, 400, "{refusal}");
    assert_eq!(
        refusal["error"].as_str().expect("error"),
        "A card stands for 1 to 365 days."
    );

    // The boards list carries both boards and the new count.
    let (status, boards) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/boards",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{boards}");
    let places = boards["places"].as_array().expect("places");
    assert_eq!(places.len(), 2, "{boards}");
    assert_eq!(places[0]["place"], "Crestview");
    assert_eq!(places[1]["place"], "Niceville");
    assert_eq!(places[1]["open"], 1);
    assert_eq!(places[1]["unmet_needs"], 0);

    // The board reads under a folded name, answers with its
    // canonical spelling, its unmet count, and empty compost.
    let (status, board) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/boards/niceville",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{board}");
    assert_eq!(board["place"], "Niceville");
    assert_eq!(board["cards"].as_array().expect("cards").len(), 1);
    assert_eq!(board["unmet_needs"], 0);
    assert_eq!(board["composted"].as_array().expect("composted").len(), 0);
    // Crestview stands empty of that card: boards are apart.
    let (status, board) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/boards/Crestview",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(board["cards"].as_array().expect("cards").len(), 0);
    // An unknown place is no board at all.
    let (status, refusal) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/boards/Nowhere",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 404, "{refusal}");
    assert_eq!(refusal["error"].as_str().expect("error"), "No such board.");

    // A closed act on Crestview, then dame — its receiver —
    // marks it as a pattern.
    let closed = close_errand_over_http(&client, base, &knight, &dame).await;
    let act_id = closed["act"]["id"].as_str().expect("act id").to_string();
    let (status, pattern) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/acts/{act_id}/pattern"),
        Some(&dame),
        Some(json!({ "note": "Say yes fast, bring the tools in one trip, leave it cleaner." })),
    )
    .await;
    assert_eq!(status, 200, "{pattern}");
    assert_eq!(pattern["act_id"], act_id);
    assert_eq!(pattern["author"], "dame");
    assert_eq!(pattern["title"], "A hand with the work");
    assert_eq!(pattern["family"], "OTHER");
    assert_eq!(pattern["band"], "errand");
    // A second mark refuses.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/acts/{act_id}/pattern"),
        Some(&knight),
        Some(json!({ "note": "Again." })),
    )
    .await;
    assert_eq!(status, 400, "{refusal}");
    assert_eq!(
        refusal["error"].as_str().expect("error"),
        "This act already stands as a pattern."
    );
    // The commons shelf lists it for any member.
    let (status, list) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/patterns",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{list}");
    let patterns = list["patterns"].as_array().expect("patterns");
    assert_eq!(patterns.len(), 1);
    assert_eq!(patterns[0]["author"], "dame");
    // The Book shows the caller their own patterns: dame's
    // Book carries hers; knight's carries none of them.
    let (status, book) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/book?member=dame",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{book}");
    assert_eq!(book["patterns"].as_array().expect("patterns").len(), 1);
    assert_eq!(book["patterns"][0]["act_id"], act_id);
    let (status, book) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/book?member=knight",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{book}");
    assert_eq!(book["patterns"].as_array().expect("patterns").len(), 0);
}

#[tokio::test]
async fn benevolence_hearths_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let sage = seed_invitee(dir.path(), "knight", "sage", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // No session on the new roads: all four refuse the
    // anonymous.
    for (method, path, body) in [
        ("GET", "/api/v1/benevolence/hearths", None),
        (
            "POST",
            "/api/v1/benevolence/hearths",
            Some(json!({ "name": "Pantry", "neighborhood": "Downtown", "about": "Food." })),
        ),
        (
            "POST",
            "/api/v1/benevolence/hearths/some-hearth/witness",
            Some(json!({})),
        ),
        (
            "POST",
            "/api/v1/benevolence/hearths/some-hearth/fall",
            Some(json!({ "reason": "Gone." })),
        ),
    ] {
        let (status, _) = call(&client, base, method, path, None, body).await;
        assert_eq!(status, 401, "{method} {path}");
    }

    // Knight raises the food bank's hearth on Crestview: it
    // stands UNPROVEN, kept by him.
    let (status, hearth) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/hearths",
        Some(&knight),
        Some(json!({
            "name": "Crestview Food Bank", "neighborhood": "Downtown",
            "about": "We hand out groceries every Saturday morning."
        })),
    )
    .await;
    assert_eq!(status, 200, "{hearth}");
    assert_eq!(hearth["place"], "Crestview");
    assert_eq!(hearth["name"], "Crestview Food Bank");
    assert_eq!(hearth["steward"], "knight");
    assert_eq!(hearth["state"], "unproven");
    assert_eq!(hearth["proven_by"], Value::Null);
    let hearth_id = hearth["id"].as_str().expect("hearth id").to_string();

    // The hearths list reads it, under a folded place filter.
    let (status, list) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/hearths?place=crestview",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{list}");
    let hearths = list["hearths"].as_array().expect("hearths");
    assert_eq!(hearths.len(), 1);
    assert_eq!(hearths[0]["id"], hearth_id.as_str());
    let (status, list) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/hearths?place=Niceville",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{list}");
    assert_eq!(list["hearths"].as_array().expect("hearths").len(), 0);

    // The steward posts a shift card for the hearth; the
    // board read wears the hearth, UNPROVEN in plain sight.
    let (status, card) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/cards",
        Some(&knight),
        Some(json!({
            "kind": "ask", "family": "SHIFTS", "gift": "time",
            "title": "Saturday hands", "words": "Two hands for the Saturday work.",
            "band": "task", "hearth": hearth_id
        })),
    )
    .await;
    assert_eq!(status, 200, "{card}");
    assert_eq!(card["hearth"]["id"], hearth_id.as_str());
    assert_eq!(card["hearth"]["name"], "Crestview Food Bank");
    assert_eq!(card["hearth"]["state"], "unproven");
    let card_id = card["id"].as_str().expect("card id").to_string();
    let (status, board) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/boards/Crestview",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{board}");
    let board_card = board["cards"]
        .as_array()
        .expect("cards")
        .iter()
        .find(|c| c["id"] == card_id)
        .expect("hearth card on board");
    assert_eq!(board_card["hearth"]["name"], "Crestview Food Bank");
    assert_eq!(board_card["hearth"]["state"], "unproven");

    // Dame cannot post for the hearth.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/cards",
        Some(&dame),
        Some(json!({
            "kind": "ask", "family": "SHIFTS", "gift": "time",
            "title": "Saturday hands", "words": "Two hands for the Saturday work.",
            "band": "task", "hearth": hearth_id
        })),
    )
    .await;
    assert_eq!(status, 400, "{refusal}");
    assert_eq!(
        refusal["error"].as_str().expect("error"),
        "Only the hearth's steward posts for the hearth."
    );

    // An unknown hearth is a 404 in the one sentence.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/hearths/no-such-hearth/witness",
        Some(&dame),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 404, "{refusal}");
    assert_eq!(refusal["error"].as_str().expect("error"), "No such hearth.");

    // The steward cannot prove his own hearth; dame's visit
    // proves it, and the board's card now wears proven.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/hearths/{hearth_id}/witness"),
        Some(&knight),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 400, "{refusal}");
    assert_eq!(
        refusal["error"].as_str().expect("error"),
        "A hearth is proven by another member's visit — its own steward cannot prove it."
    );
    let (status, proven) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/hearths/{hearth_id}/witness"),
        Some(&dame),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200, "{proven}");
    assert_eq!(proven["state"], "proven");
    assert_eq!(proven["proven_by"], "dame");
    let (status, board) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/boards/Crestview",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{board}");
    let board_card = board["cards"]
        .as_array()
        .expect("cards")
        .iter()
        .find(|c| c["id"] == card_id)
        .expect("hearth card on board");
    assert_eq!(board_card["hearth"]["state"], "proven");

    // A member who holds no seat cannot mark a hearth fallen.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/hearths/{hearth_id}/fall"),
        Some(&dame),
        Some(json!({ "reason": "The pantry closed its doors." })),
    )
    .await;
    assert_eq!(status, 403, "{refusal}");
    assert_eq!(
        refusal["error"].as_str().expect("error"),
        "Only a seated member of the Round Table can mark a hearth fallen."
    );

    // Sage takes his seat at the Table, then the fall stands:
    // the record carries it whole, and the hearth's open card
    // stops on the board.
    let (status, seat) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/seat",
        Some(&sage),
        Some(json!({ "sit": true })),
    )
    .await;
    assert_eq!(status, 200, "{seat}");
    let (status, fallen) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/hearths/{hearth_id}/fall"),
        Some(&sage),
        Some(json!({ "reason": "The pantry closed its doors." })),
    )
    .await;
    assert_eq!(status, 200, "{fallen}");
    assert_eq!(fallen["state"], "fallen");
    assert_eq!(fallen["fallen_by"], "sage");
    assert_eq!(fallen["fallen_reason"], "The pantry closed its doors.");
    let (status, board) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/boards/Crestview",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{board}");
    let board_card = board["cards"]
        .as_array()
        .expect("cards")
        .iter()
        .find(|c| c["id"] == card_id)
        .expect("hearth card on board");
    assert_eq!(
        board_card["state"], "withdrawn",
        "the fallen hearth's cards stop"
    );
    assert_eq!(board_card["hearth"]["state"], "fallen");
    // The fallen hearth still reads on the list — its history
    // stays readable.
    let (status, list) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/hearths",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{list}");
    let hearths = list["hearths"].as_array().expect("hearths");
    assert_eq!(hearths.len(), 1);
    assert_eq!(hearths[0]["state"], "fallen");
}

#[tokio::test]
async fn benevolence_witness_and_gifts_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let sage = seed_invitee(dir.path(), "knight", "sage", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // No session, no gifts.
    let (status, _) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/gifts",
        None,
        None,
    )
    .await;
    assert_eq!(status, 401);

    // A Task walk with witness "sage" named on dame's first close key.
    let (status, card) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/cards",
        Some(&knight),
        Some(json!({
            "kind": "offer", "family": "WHEELS", "gift": "talent",
            "title": "Brakes, batteries, alternators",
            "words": "My driveway, your parts, Saturday.",
            "band": "task"
        })),
    )
    .await;
    assert_eq!(status, 200, "{card}");
    let card_id = card["id"].as_str().expect("card id").to_string();
    let (status, act) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/cards/{card_id}/answer"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{act}");
    let act_id = act["id"].as_str().expect("act id").to_string();
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/cards/{card_id}/accept"),
        Some(&knight),
        Some(json!({ "act_id": act_id })),
    )
    .await;
    assert_eq!(status, 200);
    let (status, first) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/acts/{act_id}/close"),
        Some(&dame),
        Some(json!({ "witness": "sage" })),
    )
    .await;
    assert_eq!(status, 200, "{first}");
    assert_eq!(first["close_pending"], true);
    assert_eq!(first["minted"].as_array().expect("minted").len(), 0);
    let (status, closed) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/benevolence/acts/{act_id}/close"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{closed}");
    let minted = closed["minted"].as_array().expect("minted");
    assert_eq!(minted.len(), 3, "{closed}");
    assert_eq!(minted[0]["member"], "knight");
    assert_eq!(minted[0]["amount"], 9);
    assert_eq!(minted[0]["role"], "helper");
    assert_eq!(minted[1]["member"], "dame");
    assert_eq!(minted[1]["amount"], 3);
    assert_eq!(minted[2]["member"], "sage");
    assert_eq!(minted[2]["amount"], 3);
    assert_eq!(minted[2]["role"], "witness");
    assert_eq!(closed["act"]["third_key_form"], "named_witness");
    assert_eq!(closed["act"]["witness"], "sage");
    // The Book shows it.
    let (status, book) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/book?member=dame",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{book}");
    let book_act = book["acts"]
        .as_array()
        .expect("acts")
        .iter()
        .find(|a| a["id"] == act_id)
        .expect("act in book");
    assert_eq!(book_act["third_key_form"], "named_witness");
    assert_eq!(book_act["witness"], "sage");

    // An Errand walk with NO witness: no third key form, exactly 2 lines.
    let closed_errand = close_errand_over_http(&client, base, &knight, &dame).await;
    assert_eq!(
        closed_errand["act"]["third_key_form"],
        Value::Null,
        "{closed_errand}"
    );
    assert_eq!(closed_errand["minted"].as_array().expect("minted").len(), 2);

    // Gifts: knight plants seeds for dame; dame answers all three in text.
    let (status, planted) = call(&client, base, "POST", "/api/v1/seeds/plant", Some(&knight), Some(json!({
        "invitee": "dame",
        "seeds": [
            { "gift": "time", "declaration": "My Saturdays.", "question": "What time is yours?" },
            { "gift": "talent", "declaration": "My hands.", "question": "What talent is yours?" },
            { "gift": "treasure", "declaration": "My truck.", "question": "What treasure is yours?" }
        ]
    }))).await;
    assert_eq!(status, 200, "{planted}");
    let bodies = [
        "Saturday mornings, a truck and a strong back",
        "Brakes and batteries on Saturdays",
        "A ladder and a spare mower",
    ];
    let seeds = planted["seeds"].as_array().expect("seeds").clone();
    assert_eq!(seeds.len(), 3, "{planted}");
    for (seed, body) in seeds.iter().zip(bodies.iter()) {
        let seed_id = seed["seed_id"].as_str().expect("seed id");
        let (status, answered) = call(
            &client,
            base,
            "POST",
            &format!("/api/v1/seeds/{seed_id}/answer"),
            Some(&dame),
            Some(json!({ "kind": "text", "body": body })),
        )
        .await;
        assert_eq!(status, 200, "{answered}");
    }

    // GET gifts as dame: her answers, all rested, no cards.
    let (status, gifts) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/gifts",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{gifts}");
    assert_eq!(gifts["member"], "dame");
    let entries = gifts["gifts"].as_array().expect("gifts");
    assert_eq!(entries.len(), 3, "{gifts}");
    for (entry, body) in entries.iter().zip(bodies.iter()) {
        assert_eq!(entry["answer"], *body, "{entry}");
        assert_eq!(entry["state"], "rested", "{entry}");
        assert_eq!(entry["card"], Value::Null, "{entry}");
    }

    // Light talent.
    let (status, lit) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/gifts/talent/light",
        Some(&dame),
        Some(json!({ "band": "task" })),
    )
    .await;
    assert_eq!(status, 200, "{lit}");
    assert_eq!(lit["gift"], "talent");
    assert_eq!(lit["state"], "lit");
    assert_eq!(lit["card"]["family"], "OTHER");
    assert_eq!(lit["card"]["gift"], "talent");
    assert_eq!(lit["card"]["expires_at"], Value::Null);
    let lit_card_id = lit["card"]["id"].as_str().expect("lit card id").to_string();

    // The standing card stands open on the Crestview board.
    let (status, board) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/boards/Crestview",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{board}");
    let standing_card = board["cards"]
        .as_array()
        .expect("cards")
        .iter()
        .find(|c| c["id"] == lit_card_id)
        .expect("standing card on board");
    assert_eq!(standing_card["state"], "open");

    // Light again refuses whole.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/gifts/talent/light",
        Some(&dame),
        Some(json!({ "band": "task" })),
    )
    .await;
    assert_eq!(status, 400, "{refusal}");
    assert_eq!(
        refusal["error"].as_str().expect("error"),
        "This gift already stands turned outward on the board."
    );

    // Rest it: the entry rests and the board shows the card withdrawn.
    let (status, rested) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/gifts/talent/rest",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{rested}");
    assert_eq!(rested["state"], "rested");
    let (status, board) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/boards/Crestview",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "{board}");
    let rested_card = board["cards"]
        .as_array()
        .expect("cards")
        .iter()
        .find(|c| c["id"] == lit_card_id)
        .expect("rested card on board");
    assert_eq!(rested_card["state"], "withdrawn");

    // Rest again refuses whole.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/gifts/talent/rest",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 400, "{refusal}");
    assert_eq!(
        refusal["error"].as_str().expect("error"),
        "This gift is not turned outward. It is resting."
    );

    // Knight has no door answers: his gifts read with null answers, and lighting refuses with the no-words sentence.
    let (status, gifts) = call(
        &client,
        base,
        "GET",
        "/api/v1/benevolence/gifts",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{gifts}");
    for entry in gifts["gifts"].as_array().expect("gifts") {
        assert_eq!(entry["answer"], Value::Null, "{entry}");
    }
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/benevolence/gifts/time/light",
        Some(&knight),
        Some(json!({ "band": "task" })),
    )
    .await;
    assert_eq!(status, 400, "{refusal}");
    assert_eq!(
        refusal["error"].as_str().expect("error"),
        "This gift has no words to turn outward. The words are the answer you gave at the door."
    );
    let _ = sage;
}
