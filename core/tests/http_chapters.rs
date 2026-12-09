//! COMMONS SLICE 3 (chapters and stewards) over HTTP: one
//! Core on the wire with the fixture World Pack, and a lab
//! world driven up the design's own thresholds —
//!
//! - Robesonia gathers nine members (a village): the steward
//!   is refused at eight, stands at nine, sets the welcome,
//!   and pins a board post; a non-steward's pin is refused.
//! - Crestview gathers thirty-three (a chapter): three
//!   volunteers seat its chapter; a case flagged in its rooms
//!   is judged by the chapter's bench — a founding seat is
//!   refused — and its appeal is heard by the founding Table.
//! - Niceville holds one member (no chapter): its case is
//!   born in trust, the founding Table judges it, and the
//!   place's ledger window shows the case marked in trust.
//! - Crestview's steward carries a second case up: the
//!   founding Table hears it from there, and the window
//!   shows the carried line.
//! - A petition under Crestview is decided by its chapter —
//!   the founding Table is refused — while a petition under
//!   chapterless Robesonia still goes to the founding Table.
//! - A second world seeds a place at 334 members (a city in
//!   full): the lot seats its chapter, the steward stands
//!   first on a council of three, and the council seats a
//!   Hunt duty-holder onto the kingdom's one roster.
//!
//! Lab accounts only; temp state only; the real pack is
//! never loaded — the fixture is fabricated in the pack's
//! own format, as in `http_places.rs`.

use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    io::Write as _,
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

/// The fixture pack: the Crestview chain (with Niceville
/// beside Crestview), the Robesonia chain, and Earth above.
fn write_fixture_pack(dir: &Path) -> String {
    let lines = [
        r#"{"format":"macksie-world-tree","format_version":1,"pack_version":"world-fixture"}"#,
        r#"{"i":"pl:EARTH","l":0,"n":"Earth"}"#,
        r#"{"i":"pl:CONT:NA","p":"pl:EARTH","l":1,"n":"North America"}"#,
        r#"{"i":"pl:US","p":"pl:CONT:NA","l":2,"n":"United States"}"#,
        r#"{"i":"pl:US:FL","p":"pl:US","l":3,"n":"Florida"}"#,
        r#"{"i":"pl:US:FL:Okaloosa","p":"pl:US:FL","l":4,"n":"Okaloosa County"}"#,
        r#"{"i":"pl:US:FL:Okaloosa:4152311","p":"pl:US:FL:Okaloosa","l":5,"n":"Crestview"}"#,
        r#"{"i":"pl:US:FL:Okaloosa:4152758","p":"pl:US:FL:Okaloosa","l":5,"n":"Niceville"}"#,
        r#"{"i":"pl:US:PA","p":"pl:US","l":3,"n":"Pennsylvania"}"#,
        r#"{"i":"pl:US:PA:Berks","p":"pl:US:PA","l":4,"n":"Berks County"}"#,
        r#"{"i":"pl:US:PA:Berks:5209065","p":"pl:US:PA:Berks","l":5,"n":"Robesonia"}"#,
    ];
    let path = dir.join("world-fixture.mbk-tree.gz");
    let file = std::fs::File::create(&path).expect("fixture pack file");
    let mut encoder = flate2::write::GzEncoder::new(file, flate2::Compression::default());
    encoder
        .write_all(lines.join("\n").as_bytes())
        .expect("write fixture pack");
    encoder.finish().expect("finish fixture pack");
    path.to_string_lossy().to_string()
}

async fn spawn_core(dir: &Path, pack_path: &str) -> RunningCore {
    let port = free_port().await;
    let config = json!({
        "listen_address": "127.0.0.1",
        "listen_port": port,
        "lan_enabled": false,
        "mesh_enabled": false,
        "world_pack_path": pack_path,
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

const CRESTVIEW: &str = "pl:US:FL:Okaloosa:4152311";
const NICEVILLE: &str = "pl:US:FL:Okaloosa:4152758";
const ROBESONIA: &str = "pl:US:PA:Berks:5209065";

async fn declare(client: &reqwest::Client, base: &str, token: &str, place: &str) {
    let (status, answer) = call(
        client,
        base,
        "POST",
        "/api/v1/places/declare",
        Some(token),
        Some(json!({ "home": place })),
    )
    .await;
    assert_eq!(status, 200, "declare {place}: {answer}");
}

async fn read_room(client: &reqwest::Client, base: &str, token: &str, place: &str) -> Value {
    let (status, answer) = call(
        client,
        base,
        "GET",
        &format!("/api/v1/places/{place}"),
        Some(token),
        None,
    )
    .await;
    assert_eq!(status, 200, "room {place}: {answer}");
    answer
}

async fn seat_founding(client: &reqwest::Client, base: &str, token: &str) {
    let (status, answer) = call(
        client,
        base,
        "POST",
        "/api/v1/table/seat",
        Some(token),
        Some(json!({ "sit": true })),
    )
    .await;
    assert_eq!(status, 200, "take a founding seat: {answer}");
}

async fn speak(client: &reqwest::Client, base: &str, author: &str, to: &str, words: &str) -> u64 {
    let (status, message) = call(
        client,
        base,
        "POST",
        "/api/v1/talk",
        Some(author),
        Some(json!({ "to": to, "body": words })),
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

fn case_in<'a>(state: &'a Value, case_id: u64) -> &'a Value {
    state["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .find(|case| case["id"] == case_id)
        .expect("the case stands in the state answer")
}

async fn vote(
    client: &reqwest::Client,
    base: &str,
    token: &str,
    case_id: u64,
    verdict: &str,
    ground: Option<&str>,
) -> (u16, Value) {
    let mut body = json!({ "case_id": case_id, "verdict": verdict, "reason": "A spoken reason" });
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

#[tokio::test]
async fn chapters_and_stewards_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let pack = write_fixture_pack(dir.path());
    let now = now_unix();
    let ada = seed_founder(dir.path(), "ada", now);
    let f1 = seed_invitee(dir.path(), "ada", "f1", now);
    let f2 = seed_invitee(dir.path(), "ada", "f2", now);
    // The chapter place's thirty-three, the village's nine,
    // and the trustee place's one — all lab members.
    let mut crest = Vec::new();
    for index in 1..=33 {
        crest.push(seed_invitee(
            dir.path(),
            "ada",
            &format!("c{index:02}"),
            now,
        ));
    }
    let mut robe = Vec::new();
    for index in 1..=9 {
        robe.push(seed_invitee(
            dir.path(),
            "ada",
            &format!("r{index:02}"),
            now,
        ));
    }
    let t1 = seed_invitee(dir.path(), "ada", "t1", now);

    let core = spawn_core(dir.path(), &pack).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // The founding Table sits: ada and two more.
    seat_founding(&client, base, &ada).await;
    seat_founding(&client, base, &f1).await;
    seat_founding(&client, base, &f2).await;

    // ----- the village: a steward at nine, and not before -----
    for token in robe.iter().take(8) {
        declare(&client, base, token, ROBESONIA).await;
    }
    let (status, refused) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/places/{ROBESONIA}/chapter/steward"),
        Some(&robe[0]),
        Some(json!({ "stand": true })),
    )
    .await;
    assert_eq!(status, 400, "eight members seat no steward: {refused}");
    assert!(
        refused["error"]
            .as_str()
            .expect("words")
            .contains("nine members"),
        "{refused}"
    );
    declare(&client, base, &robe[8], ROBESONIA).await;
    let (status, chapter) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/places/{ROBESONIA}/chapter/steward"),
        Some(&robe[0]),
        Some(json!({ "stand": true })),
    )
    .await;
    assert_eq!(status, 200, "the steward stands at nine: {chapter}");
    assert_eq!(chapter["steward"], "r01");
    assert_eq!(chapter["tier"], "village");
    assert_eq!(chapter["chapter_stands"], false);
    assert_eq!(chapter["court"], "held in trust by the founding Table");

    // The steward's housekeeping: the welcome words…
    let (status, chapter) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/places/{ROBESONIA}/chapter/welcome"),
        Some(&robe[0]),
        Some(json!({ "words": "Welcome to Robesonia." })),
    )
    .await;
    assert_eq!(status, 200, "the welcome is set: {chapter}");
    assert_eq!(chapter["welcome_words"], "Welcome to Robesonia.");
    // …and a pin, which is the steward's hand alone.
    let (status, post) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/places/{ROBESONIA}/board"),
        Some(&robe[1]),
        Some(json!({ "body": "The spring cleanup is Saturday." })),
    )
    .await;
    assert_eq!(status, 200, "a member posts: {post}");
    let post_id = post["post_id"].as_str().expect("post id").to_string();
    let (status, refused) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/places/{ROBESONIA}/chapter/pin"),
        Some(&robe[1]),
        Some(json!({ "post_id": post_id, "pinned": true })),
    )
    .await;
    assert_eq!(status, 400, "the poster's own hand does not pin: {refused}");
    let (status, chapter) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/places/{ROBESONIA}/chapter/pin"),
        Some(&robe[0]),
        Some(json!({ "post_id": post_id, "pinned": true })),
    )
    .await;
    assert_eq!(status, 200, "the steward pins: {chapter}");
    assert_eq!(chapter["pins"], json!([post_id]));

    // ----- the chapter: thirty-three, three seats -----
    for token in &crest {
        declare(&client, base, token, CRESTVIEW).await;
    }
    // A member of nowhere else may not stand here.
    let (status, refused) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/places/{CRESTVIEW}/chapter/volunteer"),
        Some(&f1),
        Some(json!({ "stand": true })),
    )
    .await;
    assert_eq!(
        status, 400,
        "a stranger to the place stands down: {refused}"
    );
    assert!(
        refused["error"]
            .as_str()
            .expect("words")
            .contains("Only a member of this place"),
        "{refused}"
    );
    for token in crest.iter().take(3) {
        let (status, chapter) = call(
            &client,
            base,
            "POST",
            &format!("/api/v1/places/{CRESTVIEW}/chapter/volunteer"),
            Some(token),
            Some(json!({ "stand": true })),
        )
        .await;
        assert_eq!(status, 200, "a volunteer stands: {chapter}");
    }
    // Crestview's steward stands too (the office rides on).
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/places/{CRESTVIEW}/chapter/steward"),
        Some(&crest[6]),
        Some(json!({ "stand": true })),
    )
    .await;
    assert_eq!(status, 200);
    let room = read_room(&client, base, &ada, CRESTVIEW).await;
    assert_eq!(room["member_count"], 33);
    assert_eq!(room["chapter"]["chapter_stands"], true);
    assert_eq!(room["chapter"]["seats"], json!(["c01", "c02", "c03"]));
    assert_eq!(room["chapter"]["court"], "its own chapter sits");
    assert_eq!(room["chapter"]["steward"], "c07");
    assert_eq!(
        room["furniture"]["table_chapter"],
        "Its own chapter of the Round Table sits here."
    );
    // A chapter-tier place seats no duty of its own.
    let (status, refused) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/places/{CRESTVIEW}/chapter/duty"),
        Some(&crest[0]),
        Some(json!({ "member": "c08", "seat": true })),
    )
    .await;
    assert_eq!(status, 400, "duty waits for the city: {refused}");
    assert!(
        refused["error"]
            .as_str()
            .expect("words")
            .contains("333 members"),
        "{refused}"
    );

    // ----- a case of the place, judged by its chapter -----
    let message_id = speak(
        &client,
        base,
        &crest[3],
        "c05",
        "Cheap watches, best prices.",
    )
    .await;
    let (status, case) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/flag",
        Some(&crest[4]),
        Some(json!({ "message_id": message_id, "place_id": CRESTVIEW })),
    )
    .await;
    assert_eq!(status, 200, "the flag lands in the place: {case}");
    let case_id = case["id"].as_u64().expect("case id");
    assert_eq!(case["place_id"], CRESTVIEW);
    assert_eq!(case["trustee"], false);
    let state = table_state(&client, base, &ada).await;
    assert_eq!(case_in(&state, case_id)["court"]["kind"], "chapter");
    assert_eq!(case_in(&state, case_id)["court"]["place_name"], "Crestview");
    // The founding bench does not judge here.
    let (status, refused) = vote(&client, base, &ada, case_id, "keep", None).await;
    assert_eq!(status, 403, "a founding seat is refused: {refused}");
    assert!(
        refused["error"]
            .as_str()
            .expect("words")
            .contains("this place's chapter"),
        "{refused}"
    );
    // The chapter's bench decides: two of its three.
    let (status, _) = vote(
        &client,
        base,
        &crest[0],
        case_id,
        "remove",
        Some("spam_fraud"),
    )
    .await;
    assert_eq!(status, 200);
    let (status, decided) = vote(
        &client,
        base,
        &crest[1],
        case_id,
        "remove",
        Some("spam_fraud"),
    )
    .await;
    assert_eq!(status, 200, "the chapter decides: {decided}");
    assert_eq!(decided["status"], "removed");

    // ----- the appeal road runs to the founding Table -----
    let (status, appealed) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/appeal",
        Some(&crest[3]),
        Some(json!({ "case_id": case_id })),
    )
    .await;
    assert_eq!(status, 200, "the author appeals: {appealed}");
    // A chapter seat has no voice on the appeal.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/appeal/vote",
        Some(&crest[0]),
        Some(json!({ "case_id": case_id, "verdict": "restore", "reason": "A spoken reason" })),
    )
    .await;
    assert_eq!(status, 403, "the appeal is not the chapter's: {status}");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/appeal/vote",
        Some(&ada),
        Some(json!({ "case_id": case_id, "verdict": "restore", "reason": "A spoken reason" })),
    )
    .await;
    assert_eq!(status, 200);
    let (status, restored) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/appeal/vote",
        Some(&f1),
        Some(json!({ "case_id": case_id, "verdict": "restore", "reason": "A spoken reason" })),
    )
    .await;
    assert_eq!(
        status, 200,
        "the founding Table hears the appeal: {restored}"
    );
    assert_eq!(restored["appeal"]["status"], "restored");
    assert_eq!(restored["status"], "restored");

    // ----- a trustee case: born in trust, judged in trust -----
    declare(&client, base, &t1, NICEVILLE).await;
    let message_id = speak(
        &client,
        base,
        &crest[5],
        "t1",
        "A trumpet for sale, hardly used.",
    )
    .await;
    let (status, case) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/flag",
        Some(&t1),
        Some(json!({ "message_id": message_id, "place_id": NICEVILLE })),
    )
    .await;
    assert_eq!(status, 200, "the trustee flag lands: {case}");
    let trustee_case = case["id"].as_u64().expect("case id");
    assert_eq!(case["trustee"], true);
    let state = table_state(&client, base, &ada).await;
    assert_eq!(case_in(&state, trustee_case)["court"]["kind"], "trustee");
    // The chapter's bench has no standing in a trustee case.
    let (status, refused) = vote(&client, base, &crest[0], trustee_case, "keep", None).await;
    assert_eq!(status, 403, "a chapter seat is refused in trust: {refused}");
    assert!(
        refused["error"]
            .as_str()
            .expect("words")
            .contains("take your seat at the Table first"),
        "{refused}"
    );
    let (status, _) = vote(&client, base, &ada, trustee_case, "keep", None).await;
    assert_eq!(status, 200);
    let (status, decided) = vote(&client, base, &f1, trustee_case, "keep", None).await;
    assert_eq!(
        status, 200,
        "the founding Table decides in trust: {decided}"
    );
    assert_eq!(decided["status"], "kept");
    // The place's own window shows the case, marked in trust.
    let room = read_room(&client, base, &ada, NICEVILLE).await;
    let window = room["ledger_window"]["entries"].as_array().expect("window");
    assert!(
        window.iter().any(|entry| {
            entry["case_id"] == trustee_case
                && entry["kind"] == "case_opened"
                && entry["court"] == "held in trust by the founding Table"
        }),
        "the trustee case stands marked in its window: {window:?}"
    );

    // ----- the steward carries a case up -----
    let message_id = speak(
        &client,
        base,
        &crest[5],
        "c05",
        "Miracle tonic, one night only.",
    )
    .await;
    let (status, case) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/flag",
        Some(&crest[4]),
        Some(json!({ "message_id": message_id, "place_id": CRESTVIEW })),
    )
    .await;
    assert_eq!(status, 200, "the second place case: {case}");
    let carried_case = case["id"].as_u64().expect("case id");
    // A chapter seat's hand does not carry.
    let (status, refused) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/carry",
        Some(&crest[0]),
        Some(json!({ "case_id": carried_case })),
    )
    .await;
    assert_eq!(status, 403, "carrying is the steward's: {refused}");
    let (status, carried) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/carry",
        Some(&crest[6]),
        Some(json!({ "case_id": carried_case })),
    )
    .await;
    assert_eq!(status, 200, "the steward carries: {carried}");
    assert_eq!(carried["carried_by"], "c07");
    let state = table_state(&client, base, &ada).await;
    assert_eq!(case_in(&state, carried_case)["court"]["kind"], "carried");
    // The chapter's bench is done with it; the founding hears it.
    let (status, _) = vote(&client, base, &crest[1], carried_case, "keep", None).await;
    assert_eq!(status, 403);
    let (status, _) = vote(&client, base, &ada, carried_case, "keep", None).await;
    assert_eq!(status, 200);
    let (status, decided) = vote(&client, base, &f1, carried_case, "keep", None).await;
    assert_eq!(
        status, 200,
        "the founding Table decides the carried case: {decided}"
    );
    assert_eq!(decided["status"], "kept");
    // Crestview's window tells the whole story of its cases:
    // the chapter's verdict, the appeal above it, and the
    // carried line.
    let room = read_room(&client, base, &ada, CRESTVIEW).await;
    let window = room["ledger_window"]["entries"].as_array().expect("window");
    assert!(
        window.iter().any(|entry| {
            entry["case_id"] == case_id
                && entry["kind"] == "verdict"
                && entry["court"] == "this place's chapter"
        }),
        "the chapter's verdict stands in the window: {window:?}"
    );
    assert!(
        window.iter().any(|entry| {
            entry["case_id"] == case_id
                && entry["kind"] == "appeal_verdict"
                && entry["court"] == "the founding Table, on appeal"
        }),
        "the appeal stands in the window: {window:?}"
    );
    assert!(
        window.iter().any(|entry| {
            entry["case_id"] == carried_case
                && entry["kind"] == "carried"
                && entry["court"] == "carried to the founding Table"
        }),
        "the carrying stands in the window: {window:?}"
    );

    // ----- petitions: the chapter decides under itself -----
    let (status, petition) = call(
        &client,
        base,
        "POST",
        "/api/v1/places/petitions",
        Some(&crest[7]),
        Some(json!({ "name": "Newtown", "parent_id": CRESTVIEW })),
    )
    .await;
    assert_eq!(status, 200, "the ask is made: {petition}");
    let petition_id = petition["id"].as_u64().expect("petition id");
    assert_eq!(petition["court"]["kind"], "chapter");
    assert_eq!(petition["court"]["place_name"], "Crestview");
    // The founding Table's hands are off it now.
    let (status, petitions) = call(
        &client,
        base,
        "GET",
        "/api/v1/places/petitions",
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let adas_view = petitions["petitions"]
        .as_array()
        .expect("petitions")
        .iter()
        .find(|petition| petition["id"] == petition_id)
        .expect("the petition stands");
    assert_eq!(adas_view["decidable"], false);
    let (status, refused) = call(
        &client,
        base,
        "POST",
        "/api/v1/places/petitions/decide",
        Some(&ada),
        Some(json!({ "id": petition_id, "decision": "place", "words": "" })),
    )
    .await;
    assert_eq!(status, 403, "the founding Table is refused: {refused}");
    assert!(
        refused["error"]
            .as_str()
            .expect("words")
            .contains("The chapter of Crestview decides"),
        "{refused}"
    );
    // A chapter seat decides, and the place is planted.
    let (status, decided) = call(
        &client,
        base,
        "POST",
        "/api/v1/places/petitions/decide",
        Some(&crest[0]),
        Some(json!({ "id": petition_id, "decision": "place", "words": "" })),
    )
    .await;
    assert_eq!(status, 200, "the chapter decides: {decided}");
    assert_eq!(decided["status"], "placed");
    assert_eq!(
        decided["place_id"],
        "pl:US:FL:Okaloosa:4152311:local:newtown"
    );
    assert_eq!(decided["decided_by"], "c01");
    let (status, tree) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/places/tree?from={CRESTVIEW}"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert!(
        tree["children"]
            .as_array()
            .expect("children")
            .iter()
            .any(|child| child["id"] == "pl:US:FL:Okaloosa:4152311:local:newtown"),
        "the planted place stands on the tree: {tree}"
    );

    // ----- and where no chapter sits, the founding Table still decides -----
    let (status, petition) = call(
        &client,
        base,
        "POST",
        "/api/v1/places/petitions",
        Some(&robe[2]),
        Some(json!({ "name": "Reading", "parent_id": ROBESONIA })),
    )
    .await;
    assert_eq!(status, 200, "the village ask: {petition}");
    assert_eq!(petition["court"]["kind"], "founding");
    let petition_id = petition["id"].as_u64().expect("petition id");
    let (status, decided) = call(
        &client,
        base,
        "POST",
        "/api/v1/places/petitions/decide",
        Some(&ada),
        Some(json!({ "id": petition_id, "decision": "place", "words": "" })),
    )
    .await;
    assert_eq!(
        status, 200,
        "the founding Table decides as before: {decided}"
    );
    assert_eq!(decided["status"], "placed");
}

#[tokio::test]
async fn a_city_seats_its_own_duty_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let pack = write_fixture_pack(dir.path());
    let now = now_unix();
    let ada = seed_founder(dir.path(), "ada", now);
    let council1 = seed_invitee(dir.path(), "ada", "council1", now);
    let council2 = seed_invitee(dir.path(), "ada", "council2", now);
    let council3 = seed_invitee(dir.path(), "ada", "council3", now);
    let citysteward = seed_invitee(dir.path(), "ada", "citysteward", now);
    let dutyholder = seed_invitee(dir.path(), "ada", "dutyholder", now);

    // The city's crowd: 334 declarers written straight into
    // the activations file — the five real lab accounts among
    // 329 synthetic neighbours. The count is the places
    // store's own arithmetic; the offices are held by the
    // real accounts alone.
    let mut members: Vec<String> = (1..=329).map(|index| format!("city{index:03}")).collect();
    for name in [
        "council1",
        "council2",
        "council3",
        "citysteward",
        "dutyholder",
    ] {
        members.push(name.to_string());
    }
    let activations = json!({
        NICEVILLE: {
            "members": members,
            "roots": [],
            "road": [],
            "woken_at": 1_700_000_000_u64,
            "dormant": false,
            "board_topic_id": null,
        }
    });
    std::fs::write(
        dir.path().join("place-activations.json"),
        activations.to_string(),
    )
    .expect("seed activations");

    let core = spawn_core(dir.path(), &pack).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // The steward stands, and three members stand for the pool.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/places/{NICEVILLE}/chapter/steward"),
        Some(&citysteward),
        Some(json!({ "stand": true })),
    )
    .await;
    assert_eq!(status, 200);
    for token in [&council1, &council2, &council3] {
        let (status, _) = call(
            &client,
            base,
            "POST",
            &format!("/api/v1/places/{NICEVILLE}/chapter/volunteer"),
            Some(token),
            Some(json!({ "stand": true })),
        )
        .await;
        assert_eq!(status, 200);
    }
    let room = read_room(&client, base, &ada, NICEVILLE).await;
    let chapter = &room["chapter"];
    assert_eq!(room["member_count"], 334);
    assert_eq!(chapter["tier"], "city in full");
    assert_eq!(chapter["chapter_stands"], true);
    assert_eq!(chapter["sortition"]["pool_size"], 3);
    // The lot drew the chapter's bench from the pool — all
    // three volunteers, in the lot's own order.
    let mut seats: Vec<&str> = chapter["seats"]
        .as_array()
        .expect("seats")
        .iter()
        .map(|seat| seat.as_str().expect("a name"))
        .collect();
    seats.sort();
    assert_eq!(seats, vec!["council1", "council2", "council3"]);
    // The steward stands first on a council of three.
    let council = chapter["council"].as_array().expect("council");
    assert_eq!(council.len(), 3);
    assert_eq!(council[0], "citysteward");
    assert_eq!(chapter["steward"], Value::Null);

    // A pool member the lot left off the council cannot seat duty.
    let councillors: Vec<String> = council
        .iter()
        .map(|name| name.as_str().expect("a name").to_string())
        .collect();
    let off_council = ["council1", "council2", "council3"]
        .iter()
        .find(|name| !councillors.iter().any(|held| held == *name))
        .expect("one volunteer stands off the council");
    let off_token = match *off_council {
        "council1" => &council1,
        "council2" => &council2,
        _ => &council3,
    };
    let (status, refused) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/places/{NICEVILLE}/chapter/duty"),
        Some(off_token),
        Some(json!({ "member": "dutyholder", "seat": true })),
    )
    .await;
    assert_eq!(status, 400, "duty is the council's to seat: {refused}");
    assert!(
        refused["error"]
            .as_str()
            .expect("words")
            .contains("seated by this place's council"),
        "{refused}"
    );
    // A councillor seats the duty-holder — a drawn councillor,
    // read from the room itself (council[1] is a pool member).
    let drawn = councillors[1].clone();
    let drawn_token = match drawn.as_str() {
        "council1" => &council1,
        "council2" => &council2,
        _ => &council3,
    };
    let (status, chapter) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/places/{NICEVILLE}/chapter/duty"),
        Some(drawn_token),
        Some(json!({ "member": "dutyholder", "seat": true })),
    )
    .await;
    assert_eq!(status, 200, "the council seats duty: {chapter}");
    assert_eq!(chapter["duty_holders"], json!(["dutyholder"]));
    // The grant stands on the kingdom's one roster.
    let state = table_state(&client, base, &ada).await;
    assert!(
        state["duty"]
            .as_array()
            .expect("the roster")
            .iter()
            .any(|name| name == "dutyholder"),
        "the duty roster names the place's holder: {state}"
    );
    // And the council lifts it again, off the roster too.
    let (status, chapter) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/places/{NICEVILLE}/chapter/duty"),
        Some(drawn_token),
        Some(json!({ "member": "dutyholder", "seat": false })),
    )
    .await;
    assert_eq!(status, 200, "the council lifts duty: {chapter}");
    assert_eq!(chapter["duty_holders"], json!([]));
    let state = table_state(&client, base, &ada).await;
    assert!(
        !state["duty"]
            .as_array()
            .expect("the roster")
            .iter()
            .any(|name| name == "dutyholder"),
        "the roster forgets the lifted holder: {state}"
    );
    let _ = dutyholder;
}
