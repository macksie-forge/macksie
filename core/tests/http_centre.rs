//! THE CENTRE over HTTP (run #10, lane B): space 33, Heaven
//! and Hell — the moderation seat where the Table's verdicts
//! land. Five proofs, each in its own lab world:
//!
//! 1. A flagged Talk message is weighed and CLEARED: the case
//!    is stamped weighed-and-cleared, and the verdict stands
//!    in the public ledger any member may read. A member who
//!    does not sit at the Table cannot judge it.
//! 2. A flagged message is CAST to the Dark Side: gone from
//!    Talk, standing in the dark room marked red for an
//!    opted-in adult — while an adult who has not opted in
//!    finds the room dark. The cast stands in the ledger.
//! 3. A child can NEVER reach the Dark Side: with the veil
//!    lifted node-wide, a family-class account's every dark
//!    road answers byte-identically to a thing that does not
//!    exist. And harassment is moderated even in the dark: a
//!    flag on a cast item opens a case, and its remove
//!    verdict takes the item out of the room.
//! 4. An illegality verdict REMOVES whole: the words exist
//!    nowhere afterwards — not in Talk, not in the case's
//!    snapshot, not in the Dark Side, not in any state file.
//! 5. Intake: a Sink mark crossing the collapse line opens a
//!    case by itself; and a demoted member's held Ivy comment
//!    flows in as an Ivy case, whose keep verdict places the
//!    comment and whose cast verdict sends it to the Dark
//!    Side, still held everywhere else.
//!
//! Lab accounts only; temp state only; seeded before boot,
//! exactly as the table harness seeds its world.

mod common;

use base64::Engine as _;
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

fn seed_member(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    let code = store.issue_code(name, now).expect("issue code");
    activate(&store, name, &code, now)
}

/// Mark an account family/kid-class before boot — the same
/// record the `accounts family <name>` CLI writes.
fn mark_family(dir: &Path, name: &str, now: u64) {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.set_family(name, true, now).expect("set family");
}

/// Put a member under the demotion mask before boot.
fn seed_demoted(dir: &Path, name: &str, now: u64) -> String {
    let token = seed_member(dir, name, now);
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.set_demotion(name, 7, 3, now).expect("set demotion");
    token
}

/// Lift the adult veil for the whole lab node before boot:
/// the Sanctuary feed preferences file the Core reads at
/// load, with adult content no longer hidden. (The gate is
/// the shipped one; this is the member's own spoken word,
/// written the way the Sanctuary store writes it.)
fn lift_the_veil(dir: &Path) {
    std::fs::write(
        dir.join("sanctuary.feed.json"),
        json!({
            "included_topic_ids": [],
            "muted_authors": [],
            "muted_phrases": [],
            "included_languages": [],
            "hide_adult_content": false,
        })
        .to_string(),
    )
    .expect("write sanctuary feed preferences");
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

async fn flag(client: &reqwest::Client, base: &str, token: &str, message_id: u64) -> u64 {
    let (status, case) = call(
        client,
        base,
        "POST",
        "/api/v1/table/flag",
        Some(token),
        Some(json!({ "message_id": message_id })),
    )
    .await;
    assert_eq!(status, 200, "the flag opens the case: {case}");
    case["id"].as_u64().expect("case id")
}

async fn vote(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    case_id: u64,
    verdict: &str,
    reason: &str,
    ground: Option<&str>,
) -> (u16, Value) {
    let mut body = json!({ "case_id": case_id, "verdict": verdict, "reason": reason });
    if let Some(ground) = ground {
        body["ground"] = json!(ground);
    }
    call(
        client,
        base,
        "POST",
        "/api/v1/table/vote",
        Some(token),
        Some(body),
    )
    .await
}

/// The two seated judges speak the same verdict; the second
/// voice decides it.
#[allow(clippy::too_many_arguments)] // test helper; a parameter struct is a design change, not a lint fix
async fn decide(
    client: &reqwest::Client,
    base: &str,
    judge_a: &str,
    judge_b: &str,
    case_id: u64,
    verdict: &str,
    reason: &str,
    ground: Option<&str>,
) -> Value {
    let (status, first) = vote(client, base, judge_a, case_id, verdict, reason, ground).await;
    assert_eq!(status, 200, "the first voice: {first}");
    let (status, second) = vote(client, base, judge_b, case_id, verdict, reason, ground).await;
    assert_eq!(status, 200, "the deciding voice: {second}");
    second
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

async fn talk_listing(client: &reqwest::Client, base: &str, token: &str) -> Value {
    let (status, listing) = call(client, base, "GET", "/api/v1/talk", Some(token), None).await;
    assert_eq!(status, 200, "the talk listing: {listing}");
    listing
}

fn listed_body(listing: &Value, message_id: u64) -> String {
    let messages = listing["messages"].as_array().expect("messages array");
    let message = messages
        .iter()
        .find(|message| message["id"] == message_id)
        .expect("the message stands in the listing");
    message["body"].as_str().unwrap_or("").to_string()
}

#[tokio::test]
async fn cleared_words_stand_stamped_and_in_the_public_ledger() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let author = seed_founder(dir.path(), "author", now);
    let flagger = seed_invitee(dir.path(), "author", "flagger", now);
    let judge = seed_invitee(dir.path(), "author", "judge", now);
    let bystander = seed_invitee(dir.path(), "author", "bystander", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    seat(&client, base, &flagger).await;
    seat(&client, base, &judge).await;

    let message_id = speak(&client, base, &author, "A perfectly ordinary hello.").await;
    let case_id = flag(&client, base, &flagger, message_id).await;

    // A member who does not sit at the Table cannot judge.
    let (status, refusal) = vote(
        &client,
        base,
        &bystander,
        case_id,
        "keep",
        "I would clear it.",
        None,
    )
    .await;
    assert_eq!(status, 403, "the unseated are refused: {refusal}");
    assert!(
        refusal.to_string().contains("Only the seated may judge"),
        "{refusal}"
    );

    let decided = decide(
        &client,
        base,
        &flagger,
        &judge,
        case_id,
        "keep",
        "Nothing here breaks the law of the house.",
        None,
    )
    .await;
    assert_eq!(decided["status"], "kept", "{decided}");
    assert_eq!(
        decided["weighed_and_cleared"], true,
        "the Centre's stamp: {decided}"
    );

    // The words stand in Talk, untouched.
    let listing = talk_listing(&client, base, &flagger).await;
    assert_eq!(
        listed_body(&listing, message_id),
        "A perfectly ordinary hello."
    );

    // The verdict stands in the public ledger, readable by a
    // member who neither sat nor spoke in the case.
    let (status, ledger) = call(
        &client,
        base,
        "GET",
        "/api/v1/centre/ledger",
        Some(&bystander),
        None,
    )
    .await;
    assert_eq!(status, 200, "the ledger road: {ledger}");
    let line = ledger["ledger"]
        .as_array()
        .expect("ledger lines")
        .iter()
        .find(|entry| entry["kind"] == "verdict" && entry["case_id"] == case_id)
        .expect("the verdict line stands in the ledger")
        .clone();
    assert_eq!(line["verdict"], "keep");
    assert_eq!(line["actor"], "judge");
}

#[tokio::test]
async fn cast_words_leave_talk_and_stand_marked_red_behind_the_gate() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let author = seed_founder(dir.path(), "author", now);
    let flagger = seed_invitee(dir.path(), "author", "flagger", now);
    let judge = seed_invitee(dir.path(), "author", "judge", now);
    // No veil lifted in this world: the room stands dark.
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    seat(&client, base, &flagger).await;
    seat(&client, base, &judge).await;

    let words = "Lawful words, far too ripe for the open rooms.";
    let message_id = speak(&client, base, &author, words).await;
    let case_id = flag(&client, base, &flagger, message_id).await;
    let decided = decide(
        &client,
        base,
        &flagger,
        &judge,
        case_id,
        "cast",
        "Lawful — but it belongs behind the gate.",
        None,
    )
    .await;
    assert_eq!(decided["status"], "cast", "{decided}");

    // Gone from Talk: the listing withholds the words.
    let listing = talk_listing(&client, base, &flagger).await;
    assert_eq!(
        listed_body(&listing, message_id),
        "",
        "cast words leave Talk"
    );

    // The dark room, unlifted: it answers, and names nothing.
    let (status, room) = call(
        &client,
        base,
        "GET",
        "/api/v1/centre/dark",
        Some(&judge),
        None,
    )
    .await;
    assert_eq!(status, 200, "the dark answer: {room}");
    assert_eq!(room["standing"], "dark");
    assert_eq!(room["items"].as_array().expect("items").len(), 0);
    assert!(
        !room.to_string().contains("ripe for the open rooms"),
        "a dark room leaks nothing: {room}"
    );

    // The cast stands in the public ledger and the accounting.
    let state = table_state(&client, base, &judge).await;
    assert_eq!(state["accounting"]["casts"], 1, "{state}");
    let line = state["ledger"]
        .as_array()
        .expect("ledger")
        .iter()
        .find(|entry| entry["kind"] == "verdict" && entry["case_id"] == case_id)
        .expect("the cast line")
        .clone();
    assert_eq!(line["verdict"], "cast");
}

#[tokio::test]
async fn a_child_never_reaches_the_dark_side_and_harassment_is_moderated_there() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let author = seed_founder(dir.path(), "author", now);
    let flagger = seed_invitee(dir.path(), "author", "flagger", now);
    let judge = seed_invitee(dir.path(), "author", "judge", now);
    let kid = seed_invitee(dir.path(), "author", "kid", now);
    mark_family(dir.path(), "kid", now);
    // The veil is lifted for the whole node — and the child
    // is still hard-blocked. The gate is not the preference.
    lift_the_veil(dir.path());
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    seat(&client, base, &flagger).await;
    seat(&client, base, &judge).await;

    let words = "Cast words, standing in the dark.";
    let message_id = speak(&client, base, &author, words).await;
    let case_id = flag(&client, base, &flagger, message_id).await;
    decide(
        &client,
        base,
        &flagger,
        &judge,
        case_id,
        "cast",
        "Behind the gate with it.",
        None,
    )
    .await;

    // An opted-in adult finds the room lit, the item red.
    let (status, room) = call(
        &client,
        base,
        "GET",
        "/api/v1/centre/dark",
        Some(&judge),
        None,
    )
    .await;
    assert_eq!(status, 200, "the lit room: {room}");
    assert_eq!(room["standing"], "lit");
    let items = room["items"].as_array().expect("items").clone();
    assert_eq!(items.len(), 1, "{room}");
    assert_eq!(items[0]["marked_red"], true);
    assert_eq!(items[0]["body"], words);
    let item_id = items[0]["id"].as_u64().expect("item id");

    // The child: the room does not exist, on every road, and
    // the answers are byte-identical whether the item stands
    // or not — no oracle.
    let (kid_room_status, kid_room) = call(
        &client,
        base,
        "GET",
        "/api/v1/centre/dark",
        Some(&kid),
        None,
    )
    .await;
    assert_eq!(kid_room_status, 404, "the child's room: {kid_room}");
    let (kid_flag_status, kid_flag) = call(
        &client,
        base,
        "POST",
        "/api/v1/centre/dark/flag",
        Some(&kid),
        Some(json!({ "item_id": item_id })),
    )
    .await;
    let (kid_flag_missing_status, kid_flag_missing) = call(
        &client,
        base,
        "POST",
        "/api/v1/centre/dark/flag",
        Some(&kid),
        Some(json!({ "item_id": 999 })),
    )
    .await;
    assert_eq!(kid_flag_status, 404);
    assert_eq!(
        (kid_flag_status, &kid_flag),
        (kid_flag_missing_status, &kid_flag_missing),
        "a standing item and a missing one answer the child identically"
    );
    // And the same words an adult hears for a missing item.
    let (adult_missing_status, adult_missing) = call(
        &client,
        base,
        "POST",
        "/api/v1/centre/dark/flag",
        Some(&judge),
        Some(json!({ "item_id": 999 })),
    )
    .await;
    assert_eq!(
        (kid_flag_status, &kid_flag),
        (adult_missing_status, &adult_missing),
        "the child's refusal is the missing room's refusal"
    );

    // Harassment is moderated even in the dark: an adult
    // flags the cast item, a case opens on its words, and a
    // remove verdict takes it out of the room.
    let (status, flagged) = call(
        &client,
        base,
        "POST",
        "/api/v1/centre/dark/flag",
        Some(&judge),
        Some(json!({ "item_id": item_id })),
    )
    .await;
    assert_eq!(status, 200, "the dark flag: {flagged}");
    let dark_case_id = flagged["case"]["id"].as_u64().expect("dark case id");
    decide(
        &client,
        base,
        &flagger,
        &judge,
        dark_case_id,
        "remove",
        "It names and hounds one member. Even here, that is moderated.",
        Some("targeted_harassment"),
    )
    .await;
    let (status, room) = call(
        &client,
        base,
        "GET",
        "/api/v1/centre/dark",
        Some(&judge),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        room["items"].as_array().expect("items").len(),
        0,
        "the room stands empty after the verdict: {room}"
    );
}

#[tokio::test]
async fn an_illegality_verdict_removes_the_words_from_everywhere() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let author = seed_founder(dir.path(), "author", now);
    let flagger = seed_invitee(dir.path(), "author", "flagger", now);
    let judge = seed_invitee(dir.path(), "author", "judge", now);
    lift_the_veil(dir.path());
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    seat(&client, base, &flagger).await;
    seat(&client, base, &judge).await;

    let secret = "zqxj-forbidden-words-that-must-vanish";
    let message_id = speak(&client, base, &author, secret).await;
    let case_id = flag(&client, base, &flagger, message_id).await;
    let decided = decide(
        &client,
        base,
        &flagger,
        &judge,
        case_id,
        "remove",
        "This is outside the law. It is not relocated; it is removed.",
        Some("illegality"),
    )
    .await;
    assert_eq!(decided["status"], "removed");
    assert_eq!(decided["decided_ground"], "illegality");

    // Not in Talk.
    let listing = talk_listing(&client, base, &flagger).await;
    assert_eq!(listed_body(&listing, message_id), "");
    // Not in the case's own snapshot — the hash stands, the
    // words do not.
    let state = table_state(&client, base, &judge).await;
    let case = case_in(&state, case_id).clone();
    assert_eq!(case["body"], "", "the snapshot is scrubbed: {case}");
    assert!(
        case["content_hash"]
            .as_str()
            .is_some_and(|hash| !hash.is_empty()),
        "the hash stands: {case}"
    );
    // Not in the Dark Side.
    let (status, room) = call(
        &client,
        base,
        "GET",
        "/api/v1/centre/dark",
        Some(&judge),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(room["items"].as_array().expect("items").len(), 0);
    assert!(!room.to_string().contains(secret), "{room}");
    // Not in any state file on disk.
    for entry in std::fs::read_dir(dir.path()).expect("read state dir") {
        let path = entry.expect("entry").path();
        if path.extension().is_some_and(|ext| ext == "json") {
            let raw = macksie_core::state_seal::read_to_string(&path).expect("read state file");
            assert!(
                !raw.contains(secret),
                "the forbidden words survive in {}",
                path.display()
            );
        }
    }
}

#[tokio::test]
async fn the_marks_threshold_and_the_held_queue_flow_into_cases() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let author = seed_founder(dir.path(), "author", now);
    let _flagger = seed_invitee(dir.path(), "author", "flagger", now);
    let bystander = seed_invitee(dir.path(), "author", "bystander", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // One Sink crosses the collapse line (net sink 1): the
    // words collapse, and a case opens with the crossing
    // member as its bringer — no flag was ever spoken.
    let message_id = speak(&client, base, &author, "Words the room sinks.").await;
    let (status, marked) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/mark",
        Some(&bystander),
        Some(json!({ "message_id": message_id, "mark": "sink" })),
    )
    .await;
    assert_eq!(status, 200, "the mark: {marked}");
    assert_eq!(marked["collapsed"], true, "{marked}");
    let case = &marked["case"];
    assert!(
        case["id"].as_u64().is_some(),
        "the crossing opened a case: {marked}"
    );
    assert_eq!(case["flagged_by"], "bystander");
    let state = table_state(&client, base, &bystander).await;
    let standing = case_in(&state, case["id"].as_u64().expect("case id")).clone();
    assert_eq!(standing["status"], "open");
}

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// A minimal whole MP4 — ftyp, a timeless moov, and an mdat
/// carrying `tag` (the lane C fixture shape).
fn mp4(tag: &str) -> Vec<u8> {
    fn bx(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut b = Vec::with_capacity(payload.len() + 8);
        b.extend_from_slice(&((payload.len() + 8) as u32).to_be_bytes());
        b.extend_from_slice(kind);
        b.extend_from_slice(payload);
        b
    }
    let mut v = bx(b"ftyp", b"isom\x00\x00\x02\x00isomiso2");
    v.extend_from_slice(&bx(b"moov", &bx(b"mvhd", &[0u8; 100])));
    v.extend_from_slice(&bx(b"mdat", tag.as_bytes()));
    v
}

#[tokio::test]
async fn held_ivy_comments_flow_in_and_the_verdicts_land() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    // The Core's own identity, written before boot (the lane
    // C shape): clips uploaded on this Core are authored by
    // it, and the member of the same name is their owner.
    std::fs::write(
        dir.path().join("identity.json"),
        json!({
            "identity": "heldowner.macksie.local",
            "node_name": "lab-core",
            "display_name": "Held Owner",
        })
        .to_string(),
    )
    .expect("write identity");
    lift_the_veil(dir.path());
    let owner = seed_member(dir.path(), "heldowner.macksie.local", now);
    let masked = seed_demoted(dir.path(), "heldmasked", now);
    let judgeone = seed_member(dir.path(), "judgeone", now);
    let judgetwo = seed_member(dir.path(), "judgetwo", now);
    let bystander = seed_member(dir.path(), "heldbystander", now);
    let core = common::TestCore::spawn_in_dir(dir.path().to_path_buf()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let node = core.token();
    seat(&client, base, &judgeone).await;
    seat(&client, base, &judgetwo).await;

    // The owner's public clip.
    let (status, clip) = call(
        &client,
        base,
        "POST",
        "/api/v1/ivy/videos",
        Some(node.as_str()),
        Some(json!({
            "title": "owner clip", "description": "a lab clip", "format": "short",
            "duration_seconds": 10, "audience": "public", "rights_attested": true,
            "adult_content": false, "file_name": "clip.mp4",
            "file_base64": b64(&mp4("owner-clip-bytes-0123456")),
            "width": 720, "height": 1280,
        })),
    )
    .await;
    assert_eq!(status, 200, "upload: {clip}");
    let video_id = clip["video_id"].as_str().expect("video id").to_string();
    let comments_path = format!("/api/v1/ivy/videos/{video_id}/comments");

    // Two comments from the demoted member: both born held,
    // and each opens an Ivy case at the Table in the breath
    // it is born.
    let mut comment_ids = Vec::new();
    for words in ["held words to clear", "held words to cast"] {
        let (status, comment) = call(
            &client,
            base,
            "POST",
            &comments_path,
            Some(&masked),
            Some(json!({ "body": words })),
        )
        .await;
        assert_eq!(status, 200, "comment: {comment}");
        assert_eq!(comment["held"], true, "born held: {comment}");
        comment_ids.push(
            comment["comment_id"]
                .as_str()
                .expect("comment id")
                .to_string(),
        );
    }
    let state = table_state(&client, base, &judgeone).await;
    let ivy_cases: Vec<&Value> = state["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .filter(|case| case["kind"] == "ivy")
        .collect();
    assert_eq!(ivy_cases.len(), 2, "both held comments flowed in: {state}");
    let clear_case = *ivy_cases
        .iter()
        .find(|case| case["ivy"]["comment_id"] == comment_ids[0])
        .expect("the first comment's case");
    let cast_case = *ivy_cases
        .iter()
        .find(|case| case["ivy"]["comment_id"] == comment_ids[1])
        .expect("the second comment's case");

    // KEEP clears: the comment is placed and stands for every
    // reader, and its case wears the stamp.
    let decided = decide(
        &client,
        base,
        &judgeone,
        &judgetwo,
        clear_case["id"].as_u64().expect("case id"),
        "keep",
        "Held only by the mask; the words themselves are fine.",
        None,
    )
    .await;
    assert_eq!(decided["weighed_and_cleared"], true, "{decided}");
    let (status, list) = call(&client, base, "GET", &comments_path, Some(&bystander), None).await;
    assert_eq!(status, 200);
    let visible: Vec<&Value> = list
        .as_array()
        .expect("comments")
        .iter()
        .filter(|comment| comment["comment_id"] == comment_ids[0])
        .collect();
    assert_eq!(visible.len(), 1, "the cleared comment stands: {list}");
    assert_eq!(visible[0]["held"], false);

    // CAST: the second comment stays held in Ivy — and
    // stands in the Dark Side, marked red.
    decide(
        &client,
        base,
        &judgeone,
        &judgetwo,
        cast_case["id"].as_u64().expect("case id"),
        "cast",
        "Lawful, but it stands behind the gate.",
        None,
    )
    .await;
    let (status, list) = call(&client, base, "GET", &comments_path, Some(&bystander), None).await;
    assert_eq!(status, 200);
    assert!(
        list.as_array()
            .expect("comments")
            .iter()
            .all(|comment| comment["comment_id"] != comment_ids[1]),
        "the cast comment stands for no ordinary reader: {list}"
    );
    let (status, room) = call(
        &client,
        base,
        "GET",
        "/api/v1/centre/dark",
        Some(&judgeone),
        None,
    )
    .await;
    assert_eq!(status, 200, "the lit room: {room}");
    let items = room["items"].as_array().expect("items");
    assert_eq!(items.len(), 1, "{room}");
    assert_eq!(items[0]["kind"], "ivy_comment");
    assert_eq!(items[0]["body"], "held words to cast");
    assert_eq!(items[0]["marked_red"], true);

    // The owner's held list still names the cast comment as
    // held (its Ivy state never moved) — and no longer names
    // the cleared one.
    let held_path = format!("/api/v1/ivy/videos/{video_id}/comments/held");
    let (status, held) = call(&client, base, "GET", &held_path, Some(&owner), None).await;
    assert_eq!(status, 200, "the owner's held list: {held}");
    let held_ids: Vec<&str> = held
        .as_array()
        .expect("held")
        .iter()
        .map(|comment| comment["comment_id"].as_str().expect("id"))
        .collect();
    assert_eq!(held_ids, vec![comment_ids[1].as_str()], "{held}");
}
