//! COMMONS SLICE 1 (the lit path) over HTTP: one Core on the
//! wire with a small fixture World Pack, two lab members — ada
//! declares Crestview home and its whole ancestor path lights,
//! bob declares it too and it becomes a hearth; a far place
//! renders dark and honest; bob posts to Crestview's place
//! board and ada reads it; a member who does not belong is
//! refused at the board; `mine` answers the leaf; a family
//! account is refused at declare. Lab accounts only; temp
//! state only; the real 17 MB pack is never loaded here — the
//! fixture is fabricated in the pack's own format.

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

/// The fixture pack: the Crestview chain, a far Pennsylvania
/// town, and Earth above them — the real pack's format at lab
/// size (see COMMONS-WORLD.md Slice 0's BUILD-RECORD).
fn write_fixture_pack(dir: &Path) -> String {
    let lines = [
        r#"{"format":"macksie-world-tree","format_version":1,"pack_version":"world-fixture"}"#,
        r#"{"i":"pl:EARTH","l":0,"n":"Earth"}"#,
        r#"{"i":"pl:CONT:NA","p":"pl:EARTH","l":1,"n":"North America"}"#,
        r#"{"i":"pl:US","p":"pl:CONT:NA","l":2,"n":"United States"}"#,
        r#"{"i":"pl:US:FL","p":"pl:US","l":3,"n":"Florida"}"#,
        r#"{"i":"pl:US:FL:Okaloosa","p":"pl:US:FL","l":4,"n":"Okaloosa County"}"#,
        r#"{"i":"pl:US:FL:Okaloosa:4152311","p":"pl:US:FL:Okaloosa","l":5,"n":"Crestview"}"#,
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
    spawn_core_with_entrance(dir, pack_path, None).await
}

async fn spawn_core_with_entrance(
    dir: &Path,
    pack_path: &str,
    entrance_base_url: Option<&str>,
) -> RunningCore {
    let port = free_port().await;
    let mut config = json!({
        "listen_address": "127.0.0.1",
        "listen_port": port,
        "lan_enabled": false,
        "mesh_enabled": false,
        "world_pack_path": pack_path,
    });
    if let Some(base) = entrance_base_url {
        config["entrance_base_url"] = json!(base);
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

async fn call<'a>(
    client: &reqwest::Client,
    base: &str,
    method: &str,
    path: &str,
    token: Option<&'a str>,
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
const ROBESONIA: &str = "pl:US:PA:Berks:5209065";

#[tokio::test]
async fn places_the_lit_path_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let pack = write_fixture_pack(dir.path());
    let now = now_unix();
    let ada = seed_founder(dir.path(), "ada", now);
    let bob = seed_invitee(dir.path(), "ada", "bob", now);
    let carol = seed_invitee(dir.path(), "ada", "carol", now);
    let kiddo = seed_invitee(dir.path(), "ada", "kiddo", now);
    {
        let store = accounts::load_accounts_store(Some(dir.path())).expect("accounts store");
        store.set_family("kiddo", true, now).expect("mark family");
    }
    let core = spawn_core(dir.path(), &pack).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // Anonymous is refused at every places road.
    let (status, _) = call(&client, base, "GET", "/api/v1/places/tree", None, None).await;
    assert_eq!(status, 401);

    // Before anyone declares, Crestview is dark and honest.
    let (status, room) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/places/{CRESTVIEW}"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(room["state"], "dark");
    assert_eq!(room["member_count"], 0);
    // The Benevolence slot already answers Crestview's board:
    // the B1 board stands in Crestview, dark room or lit.
    assert_eq!(room["benevolence"], "Crestview");

    // Ada declares Crestview home: it wakes, and she is its
    // first light. Her leaf hangs under the town.
    let (status, declared) = call(
        &client,
        base,
        "POST",
        "/api/v1/places/declare",
        Some(&ada),
        Some(json!({ "home": CRESTVIEW })),
    )
    .await;
    assert_eq!(status, 200, "{declared}");
    assert_eq!(declared["newly_woken"], json!([CRESTVIEW]));
    assert_eq!(declared["leaf"], format!("{CRESTVIEW}/@ada"));

    // Exactly its ancestor path lights: Florida carries no
    // members of its own and is on a lit path.
    let (status, room) = call(
        &client,
        base,
        "GET",
        "/api/v1/places/pl:US:FL",
        Some(&bob),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(room["state"], "lit");
    assert_eq!(room["light"], "on a lit path");
    assert_eq!(room["member_count"], 0);

    // The far place renders dark.
    let (status, room) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/places/{ROBESONIA}"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(room["state"], "dark");
    assert_eq!(room["light"], "dark");

    // Bob declares Crestview too: no new waking, and the room
    // is a hearth of two — a count, never a roster (§4.2).
    let (status, declared) = call(
        &client,
        base,
        "POST",
        "/api/v1/places/declare",
        Some(&bob),
        Some(json!({ "home": CRESTVIEW })),
    )
    .await;
    assert_eq!(status, 200, "{declared}");
    assert_eq!(declared["newly_woken"], json!([]));
    let (status, room) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/places/{CRESTVIEW}"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(room["state"], "lit");
    assert_eq!(room["light"], "hearth");
    assert_eq!(room["member_count"], 2);
    assert_eq!(room["people"]["count"], 2);
    assert_eq!(room["people"]["listed"], json!([]));
    // The Benevolence slot answers Crestview's B1 board.
    assert_eq!(room["benevolence"], "Crestview");
    assert_eq!(room["furniture"]["benevolence"], "Crestview");
    assert_eq!(room["furniture"]["place_board"]["kind"], "place");
    assert_eq!(room["furniture"]["place_board"]["address"], CRESTVIEW);

    // The tree road walks: Crestview's chain, root-first.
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
    let chain: Vec<&str> = tree["ancestors"]
        .as_array()
        .expect("ancestors")
        .iter()
        .map(|node| node["name"].as_str().expect("name"))
        .collect();
    assert_eq!(
        chain,
        vec![
            "Earth",
            "North America",
            "United States",
            "Florida",
            "Okaloosa County"
        ]
    );
    // An unknown id is one plain refusal.
    let (status, _) = call(
        &client,
        base,
        "GET",
        "/api/v1/places/tree?from=pl:NOWHERE",
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 404);
    let (status, _) = call(
        &client,
        base,
        "GET",
        "/api/v1/places/pl:NOWHERE",
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 404);

    // Bob posts to Crestview's board; ada reads it — the
    // waking stone stands first, then bob's words.
    let (status, post) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/places/{CRESTVIEW}/board"),
        Some(&bob),
        Some(json!({ "body": "The bakery on Main is open again." })),
    )
    .await;
    assert_eq!(status, 200, "{post}");
    let (status, board) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/places/{CRESTVIEW}/board"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let posts = board["posts"].as_array().expect("posts");
    assert_eq!(posts.len(), 2, "{board}");
    assert!(posts[0]["body"].as_str().expect("stone").contains("woke"));
    assert_eq!(posts[1]["body"], "The bakery on Main is open again.");
    assert_eq!(posts[1]["author"], "bob");

    // Carol belongs nowhere: she may read the commons, but
    // the board refuses her post (§3.4).
    let (status, _) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/places/{CRESTVIEW}/board"),
        Some(&carol),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/places/{CRESTVIEW}/board"),
        Some(&carol),
        Some(json!({ "body": "Just passing through." })),
    )
    .await;
    assert_eq!(status, 403);

    // Mine answers bob's places and his leaf.
    let (status, mine) = call(
        &client,
        base,
        "GET",
        "/api/v1/places/mine",
        Some(&bob),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(mine["home"], CRESTVIEW);
    assert_eq!(mine["leaf"], format!("{CRESTVIEW}/@bob"));

    // A family account is refused at declare, with the family
    // sentence — and a declaration the pack does not hold is
    // refused whole.
    let (status, refused) = call(
        &client,
        base,
        "POST",
        "/api/v1/places/declare",
        Some(&kiddo),
        Some(json!({ "home": CRESTVIEW })),
    )
    .await;
    assert_eq!(status, 403);
    assert!(
        refused["error"]
            .as_str()
            .unwrap_or("")
            .contains("family version"),
        "{refused}"
    );
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/places/declare",
        Some(&carol),
        Some(json!({ "home": "pl:US:XX:Nowhere:1" })),
    )
    .await;
    assert_eq!(status, 400);
}

/// A stub entrance on loopback: a tiny HTTP responder the
/// test spawns, serving the one Scroll hands reading the Core
/// asks for. It answers every request with the same hands
/// JSON — the Core only ever asks the one road.
async fn spawn_hands_stub(body: String) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind hands stub");
    let port = listener.local_addr().expect("address").port();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let body = body.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let _ = socket.read(&mut buf).await;
                let response = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = socket.write_all(response.as_bytes()).await;
            });
        }
    });
    format!("http://127.0.0.1:{port}")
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

#[tokio::test]
async fn places_petitions_and_raised_hands_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let pack = write_fixture_pack(dir.path());
    let now = now_unix();
    let ada = seed_founder(dir.path(), "ada", now);
    let bob = seed_invitee(dir.path(), "ada", "bob", now);
    let cara = seed_invitee(dir.path(), "ada", "cara", now);
    let kiddo = seed_invitee(dir.path(), "ada", "kiddo", now);
    {
        let store = accounts::load_accounts_store(Some(dir.path())).expect("accounts store");
        store.set_family("kiddo", true, now).expect("mark family");
    }
    // The stub entrance counts hands by place name — lowercase
    // "crestview" in the stub must count for "Crestview".
    let entrance = spawn_hands_stub(
        json!({
            "hands": [
                { "place": "crestview", "count": 7 },
                { "place": "wrights", "count": 3 },
            ]
        })
        .to_string(),
    )
    .await;
    let core = spawn_core_with_entrance(dir.path(), &pack, Some(&entrance)).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // A family account is refused at propose, as at declare.
    let (status, refused) = call(
        &client,
        base,
        "POST",
        "/api/v1/places/petitions",
        Some(&kiddo),
        Some(json!({ "name": "Wrights", "parent_id": CRESTVIEW })),
    )
    .await;
    assert_eq!(status, 403);
    assert!(
        refused["error"]
            .as_str()
            .unwrap_or("")
            .contains("family version"),
        "{refused}"
    );

    // Ada petitions for Wrights under Crestview: the pack does
    // not hold it, and the ask stands open before the Table.
    let (status, petition) = call(
        &client,
        base,
        "POST",
        "/api/v1/places/petitions",
        Some(&ada),
        Some(json!({ "name": "Wrights", "parent_id": CRESTVIEW })),
    )
    .await;
    assert_eq!(status, 200, "{petition}");
    assert_eq!(petition["id"], 1);
    assert_eq!(petition["status"], "open");
    assert_eq!(petition["parent_name"], "Crestview");
    assert_eq!(petition["mine"], true);
    assert_eq!(petition["decidable"], false);
    assert_eq!(petition["place_id"], Value::Null);

    // The same ask again, from anyone, refuses: it stands open.
    let (status, refused) = call(
        &client,
        base,
        "POST",
        "/api/v1/places/petitions",
        Some(&bob),
        Some(json!({ "name": " wrights ", "parent_id": CRESTVIEW })),
    )
    .await;
    assert_eq!(status, 400);
    assert!(
        refused["error"]
            .as_str()
            .unwrap_or("")
            .contains("already asked for under Crestview"),
        "{refused}"
    );

    // Bob holds no seat: the seat gate refuses his decision.
    let (status, refused) = call(
        &client,
        base,
        "POST",
        "/api/v1/places/petitions/decide",
        Some(&bob),
        Some(json!({ "id": 1, "decision": "place" })),
    )
    .await;
    assert_eq!(status, 403);
    assert_eq!(
        refused["error"],
        "Only a seated member of the Round Table can decide a place petition."
    );

    // Ada and cara take their seats at the Table.
    seat(&client, base, &ada).await;
    seat(&client, base, &cara).await;

    // Ada may not decide her own petition, seated or not.
    let (status, refused) = call(
        &client,
        base,
        "POST",
        "/api/v1/places/petitions/decide",
        Some(&ada),
        Some(json!({ "id": 1, "decision": "place" })),
    )
    .await;
    assert_eq!(status, 403);
    assert_eq!(
        refused["error"],
        "A member does not decide their own petition. Another seat of the Table decides it."
    );

    // An unknown number is a plain 404.
    let (status, refused) = call(
        &client,
        base,
        "POST",
        "/api/v1/places/petitions/decide",
        Some(&cara),
        Some(json!({ "id": 999, "decision": "place" })),
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(refused["error"], "No petition by that number stands.");

    // Cara places it: Wrights is planted under Crestview with
    // its planted id, one level down.
    let planted_id = format!("{CRESTVIEW}:local:wrights");
    let (status, decided) = call(
        &client,
        base,
        "POST",
        "/api/v1/places/petitions/decide",
        Some(&cara),
        Some(json!({ "id": 1, "decision": "place", "words": "The map missed it." })),
    )
    .await;
    assert_eq!(status, 200, "{decided}");
    assert_eq!(decided["status"], "placed");
    assert_eq!(decided["place_id"], planted_id);
    assert_eq!(decided["decided_by"], "cara");
    assert_eq!(decided["decision_words"], "The map missed it.");

    // The tree now walks to it: Crestview's children include
    // Wrights, carrying the hands the entrance counted for it.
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
    let children = tree["children"].as_array().expect("children");
    assert_eq!(children.len(), 1, "{tree}");
    assert_eq!(children[0]["id"], planted_id);
    assert_eq!(children[0]["name"], "Wrights");
    assert_eq!(children[0]["level"], 6);
    assert_eq!(children[0]["hands_raised"], 3);
    // And Crestview's own door carries its hands.
    assert_eq!(tree["place"]["hands_raised"], 7);

    // Ada declares the planted place home and its room lights.
    let (status, declared) = call(
        &client,
        base,
        "POST",
        "/api/v1/places/declare",
        Some(&ada),
        Some(json!({ "home": planted_id })),
    )
    .await;
    assert_eq!(status, 200, "{declared}");
    assert_eq!(declared["newly_woken"], json!([planted_id]));
    let (status, room) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/places/{planted_id}"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(room["state"], "lit");
    assert_eq!(room["light"], "first light");

    // Crestview's room reads the hands raised for its name —
    // the stub's lowercase "crestview" counts for "Crestview".
    let (status, room) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/places/{CRESTVIEW}"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(room["hands_raised"], 7);
    assert_eq!(room["place"]["hands_raised"], 7);

    // A declined petition plants nothing.
    let (status, petition) = call(
        &client,
        base,
        "POST",
        "/api/v1/places/petitions",
        Some(&ada),
        Some(json!({ "name": "Nowhereville", "parent_id": CRESTVIEW })),
    )
    .await;
    assert_eq!(status, 200, "{petition}");
    assert_eq!(petition["id"], 2);
    let (status, decided) = call(
        &client,
        base,
        "POST",
        "/api/v1/places/petitions/decide",
        Some(&cara),
        Some(json!({ "id": 2, "decision": "decline", "words": "Not a place." })),
    )
    .await;
    assert_eq!(status, 200, "{decided}");
    assert_eq!(decided["status"], "declined");
    assert_eq!(decided["place_id"], Value::Null);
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
    assert_eq!(tree["children"].as_array().expect("children").len(), 1);

    // The list reads decided newest first once nothing stands
    // open: the decline (2) before the placement (1).
    let (status, list) = call(
        &client,
        base,
        "GET",
        "/api/v1/places/petitions",
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let petitions = list["petitions"].as_array().expect("petitions");
    assert_eq!(petitions.len(), 2, "{list}");
    assert_eq!(petitions[0]["id"], 2);
    assert_eq!(petitions[0]["status"], "declined");
    assert_eq!(petitions[1]["id"], 1);
    assert_eq!(petitions[1]["status"], "placed");
    assert_eq!(petitions[1]["decidable"], false);
}
