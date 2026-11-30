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
    let invite = store.issue_invite(inviter, name, now).expect("issue invite");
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
        vec!["Earth", "North America", "United States", "Florida", "Okaloosa County"]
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
    let (status, mine) = call(&client, base, "GET", "/api/v1/places/mine", Some(&bob), None).await;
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
