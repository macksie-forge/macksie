//! THE WORK BOARD over HTTP (MEETINGS-AND-WORK.md §4.1 + §4.1.1,
//! slice W1): one Core on the wire walking post → take → the
//! two-key close with the Work Record landing → the records read
//! by a third member → the refusals (own take, third-party close,
//! close before a take, a second close) → the withdraw → the
//! family refusal. Lab accounts only; temp state only.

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

fn seed_family(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    store.set_family(name, true, now).expect("mark family");
    let code = store.issue_code(name, now).expect("issue code");
    activate(&store, name, &code, now)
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
async fn work_board_walk_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let sage = seed_invitee(dir.path(), "knight", "sage", now);
    let kid = seed_family(dir.path(), "kid", now);

    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = core.url.as_str();

    // No token: the member-session check refuses first.
    let (status, _) = call(&client, base, "GET", "/api/v1/work", None, None).await;
    assert_eq!(status, 401);

    // Knight posts a need, with a free-form price in his own words.
    let (status, post) = call(
        &client,
        base,
        "POST",
        "/api/v1/work",
        Some(&knight),
        Some(json!({
            "kind": "need",
            "title": "Fix the gate",
            "body": "The gate hangs crooked.",
            "price": "20 dollars",
            "where": "The farm road",
            "when_text": "Saturday morning",
        })),
    )
    .await;
    assert_eq!(status, 200, "create need: {post}");
    let need_id = post["id"].as_str().expect("post id").to_string();
    assert_eq!(post["author"], "knight");
    assert_eq!(post["kind"], "need");
    assert_eq!(post["price"], "20 dollars");
    assert_eq!(post["state"], "open");
    assert_eq!(post["taken_by"], Value::Null);

    // A bad kind refuses in plain words.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/work",
        Some(&knight),
        Some(json!({ "kind": "chore", "title": "X" })),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(
        answer["error"],
        "A work post is a need, a skill, or a shift."
    );

    // The open post stands on the Board for every member, and the
    // kind filter narrows the list.
    let (status, list) = call(&client, base, "GET", "/api/v1/work", Some(&sage), None).await;
    assert_eq!(status, 200);
    assert_eq!(list["posts"].as_array().unwrap().len(), 1);
    let (status, list) = call(
        &client,
        base,
        "GET",
        "/api/v1/work?kind=skill",
        Some(&sage),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(list["posts"].as_array().unwrap().len(), 0);

    // Refusals before a take: the author cannot take their own
    // post, and untaken work cannot be closed.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{need_id}/take"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(answer["error"], "You cannot take your own post.");
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{need_id}/close"),
        Some(&knight),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(
        answer["error"],
        "Work must be taken before it can be closed."
    );

    // Dame takes it. A taken post leaves the public Board: a
    // third member can neither see it nor close it (the
    // no-oracle answer), while its parties still can.
    let (status, taken) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{need_id}/take"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "take: {taken}");
    assert_eq!(taken["state"], "taken");
    assert_eq!(taken["taken_by"], "dame");
    let (status, _) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/work/{need_id}"),
        Some(&sage),
        None,
    )
    .await;
    assert_eq!(status, 404, "third member detail of a taken post");
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{need_id}/close"),
        Some(&sage),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 404, "third-party close");

    // The two-key close: the author opens it — pending, no
    // record. The same key again completes nothing.
    let (status, first) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{need_id}/close"),
        Some(&knight),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200, "first key: {first}");
    assert_eq!(first["record"], Value::Null);
    assert_eq!(first["close_pending"], true);
    assert_eq!(first["post"]["close_pending_by"], "knight");
    let (status, again) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{need_id}/close"),
        Some(&knight),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(again["record"], Value::Null);
    let (status, records) = call(
        &client,
        base,
        "GET",
        "/api/v1/work/records?member=dame",
        Some(&sage),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(records["records"].as_array().unwrap().len(), 0);

    // The other key completes it: the post closes and the Work
    // Record lands, with the receipt words hashed in, the need
    // post's worker derived as the one who took it, and no
    // standing anywhere in the shape.
    let (status, done) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{need_id}/close"),
        Some(&dame),
        Some(json!({ "receipt_ref": "paid in cash at the gate" })),
    )
    .await;
    assert_eq!(status, 200, "second key: {done}");
    assert_eq!(done["post"]["state"], "closed");
    let record = &done["record"];
    assert_eq!(record["poster"], "knight");
    assert_eq!(record["worker"], "dame");
    assert_eq!(record["title"], "Fix the gate");
    assert_eq!(record["price"], "20 dollars");
    assert_eq!(record["receipt_ref"], "paid in cash at the gate");
    assert_eq!(
        record["prev_hash"],
        "0000000000000000000000000000000000000000000000000000000000000000"
    );
    assert_eq!(record["hash"].as_str().unwrap().len(), 64);
    assert!(
        record
            .as_object()
            .unwrap()
            .keys()
            .all(|key| !key.contains("standing")),
        "a Work Record carries no standing: {record}"
    );

    // A second close on closed work refuses.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{need_id}/close"),
        Some(&knight),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(answer["error"], "This work is already closed.");

    // The records are public by default: a third member reads
    // dame's acts and knight's acts, and both lists hold this act.
    for member in ["dame", "knight"] {
        let (status, records) = call(
            &client,
            base,
            "GET",
            &format!("/api/v1/work/records?member={member}"),
            Some(&sage),
            None,
        )
        .await;
        assert_eq!(status, 200, "records for {member}: {records}");
        assert_eq!(records["records"].as_array().unwrap().len(), 1);
        assert_eq!(records["records"][0]["id"], record["id"]);
    }

    // A skill post: the author did the work, so the record names
    // the author as worker even though dame took the post.
    let (status, skill) = call(
        &client,
        base,
        "POST",
        "/api/v1/work",
        Some(&knight),
        Some(json!({ "kind": "skill", "title": "I fix brakes", "price": "by the job" })),
    )
    .await;
    assert_eq!(status, 200, "create skill: {skill}");
    let skill_id = skill["id"].as_str().expect("skill id").to_string();
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{skill_id}/take"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{skill_id}/close"),
        Some(&dame),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200);
    let (status, done) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{skill_id}/close"),
        Some(&knight),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200, "skill close: {done}");
    assert_eq!(done["record"]["worker"], "knight");
    assert_eq!(done["record"]["poster"], "knight");
    // The chain links: this record stands on the first one's hash.
    assert_eq!(done["record"]["prev_hash"], record["hash"]);

    // A shift post: dame posts her shift, knight takes it, and
    // the record names the one who took the shift as worker.
    let (status, shift) = call(
        &client,
        base,
        "POST",
        "/api/v1/work",
        Some(&dame),
        Some(json!({
            "kind": "shift",
            "title": "Night shift at the store",
            "where": "The store on Main Street",
            "when_text": "Friday night",
        })),
    )
    .await;
    assert_eq!(status, 200, "create shift: {shift}");
    let shift_id = shift["id"].as_str().expect("shift id").to_string();
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{shift_id}/take"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{shift_id}/close"),
        Some(&knight),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200);
    let (status, done) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{shift_id}/close"),
        Some(&dame),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200, "shift close: {done}");
    assert_eq!(done["record"]["worker"], "knight");
    assert_eq!(done["record"]["poster"], "dame");

    // The withdraw: only the author, and withdrawn work leaves
    // the Board for everyone but its parties.
    let (status, extra) = call(
        &client,
        base,
        "POST",
        "/api/v1/work",
        Some(&knight),
        Some(json!({ "kind": "need", "title": "Carry the boxes" })),
    )
    .await;
    assert_eq!(status, 200);
    let extra_id = extra["id"].as_str().expect("extra id").to_string();
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{extra_id}/withdraw"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(
        answer["error"],
        "Only the person who posted this work can withdraw it."
    );
    let (status, withdrawn) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{extra_id}/withdraw"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(withdrawn["state"], "withdrawn");
    let (status, _) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/work/{extra_id}"),
        Some(&sage),
        None,
    )
    .await;
    assert_eq!(status, 404, "withdrawn post detail for a third member");

    // Mine: knight's posts in every state, and his records beside
    // them — the Board card's witnessed-history link.
    let (status, mine) = call(
        &client,
        base,
        "GET",
        "/api/v1/work/mine",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "mine: {mine}");
    assert_eq!(mine["posts"].as_array().unwrap().len(), 3);
    assert_eq!(mine["records"].as_array().unwrap().len(), 3);

    // The family gate: a family account has no Work Board — not
    // to post, not to take, not to read the Board or the records.
    for (method, path, body) in [
        ("GET", "/api/v1/work".to_string(), None),
        (
            "POST",
            "/api/v1/work".to_string(),
            Some(json!({ "kind": "need", "title": "Gate" })),
        ),
        ("POST", format!("/api/v1/work/{need_id}/take"), None),
        ("GET", "/api/v1/work/records?member=dame".to_string(), None),
        ("GET", "/api/v1/work/mine".to_string(), None),
    ] {
        let (status, answer) = call(&client, base, method, &path, Some(&kid), body).await;
        assert_eq!(status, 403, "{method} {path}: {answer}");
        assert_eq!(
            answer["error"],
            "A family member cannot use the Work Board. The family version has no Work Board.",
            "{method} {path}"
        );
    }

    // The files on disk: posts 0600, and the records chain file
    // holding one line per closed job.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.path().join("work.json"))
            .expect("work.json")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        let chain = std::fs::read_to_string(dir.path().join("work-records.jsonl"))
            .expect("work-records.jsonl");
        assert_eq!(chain.lines().count(), 3);
        let mode = std::fs::metadata(dir.path().join("work-records.jsonl"))
            .expect("records file")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
