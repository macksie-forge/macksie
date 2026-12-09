//! THE BUSINESS DIRECTORY (BUSINESS-DIRECTORY.md §6) over
//! HTTP: one Core on the wire with a small fixture World Pack
//! and a small fixture business pack in the real format of §3 —
//! two businesses anchored in Crestview, one near it, one
//! listed under its county, one retired stub. The walk: every
//! road refuses the anonymous; coverage answers the fixture's
//! own counts; the place list and the search find the fixture
//! businesses; a business page renders its facts and its
//! in/near/listed-under words with an unmaterialized thread;
//! the first comment founds the thread and persists the
//! mapping; a second member comments and reads; a correction
//! comment carries its label; a family account hears the exact
//! family sentence on read and on write; a Sink mark collapses
//! a comment (and the Table's own marks view never shows the
//! namespaced id); a flag stands as a BusinessComment case at
//! the Table and a seated Remove verdict takes the comment out
//! of the thread; a duty-holder's Quarantine mark holds a
//! comment and freezes its author; and a thread survives a
//! restart. Lab accounts only; temp state only.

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
    handle: Option<macksie_core::CoreHandle>,
}

impl RunningCore {
    async fn stop(mut self) {
        if let Some(handle) = self.handle.take() {
            handle.stop().await.expect("stop Core");
        }
    }
}

async fn free_port() -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind for a free port");
    let port = listener.local_addr().expect("address").port();
    drop(listener);
    port
}

fn gzip_lines(lines: &[&str], path: &Path) {
    let file = std::fs::File::create(path).expect("fixture pack file");
    let mut encoder = flate2::write::GzEncoder::new(file, flate2::Compression::default());
    encoder
        .write_all(lines.join("\n").as_bytes())
        .expect("write fixture pack");
    encoder.finish().expect("finish fixture pack");
}

/// The fixture World Pack: the Crestview chain, in the real
/// pack's format at lab size.
fn write_world_pack(dir: &Path) -> String {
    let lines = [
        r#"{"format":"macksie-world-tree","format_version":1,"pack_version":"world-fixture"}"#,
        r#"{"i":"pl:EARTH","l":0,"n":"Earth"}"#,
        r#"{"i":"pl:CONT:NA","p":"pl:EARTH","l":1,"n":"North America"}"#,
        r#"{"i":"pl:US","p":"pl:CONT:NA","l":2,"n":"United States"}"#,
        r#"{"i":"pl:US:FL","p":"pl:US","l":3,"n":"Florida"}"#,
        r#"{"i":"pl:US:FL:Okaloosa","p":"pl:US:FL","l":4,"n":"Okaloosa County"}"#,
        r#"{"i":"pl:US:FL:Okaloosa:4152311","p":"pl:US:FL:Okaloosa","l":5,"n":"Crestview"}"#,
    ];
    let path = dir.join("world-fixture.mbk-tree.gz");
    gzip_lines(&lines, &path);
    path.to_string_lossy().to_string()
}

/// The fixture business pack (BUSINESS-DIRECTORY.md §3's real
/// format): a header line, then one compact line per business.
/// Returns the packs DIRECTORY the Core is configured with.
fn write_business_packs(dir: &Path) -> String {
    let packs = dir.join("packs");
    std::fs::create_dir_all(&packs).expect("packs dir");
    let lines = [
        r#"{"format":"macksie-business-directory","format_version":1,"pack_version":"biz-fixture-1","region":"US-FL","overture_release":"2026-11-18.0","ingested_at":"2026-12-01","attribution":"© Overture Maps Foundation, places theme. Data from Meta. Available under CDLA Permissive 2.0.","counts":{"total":5}}"#,
        r#"{"i":"biz:US:FL:1","g":"gers-1","n":"Sunrise Bakery","bc":"bakery","tx":"Bakery","addr":{"freeform":"123 Main St, Crestview, FL 32536","locality":"Crestview","region":"FL","postcode":"32536","country":"US"},"la":30.762,"lo":-86.571,"ph":["+1-850-555-0101"],"web":["https://sunrise.example"],"src":[{"dataset":"meta","id":"m-1","license":"CDLA-Permissive-2.0"},{"dataset":"Overture","id":null,"license":"CDLA-Permissive-2.0"}],"conf":0.9,"os":"operating","anchor":{"p":"pl:US:FL:Okaloosa:4152311","m":"name_match","d":0}}"#,
        r#"{"i":"biz:US:FL:2","g":"gers-2","n":"Crestview Hardware","bc":"hardware_store","anchor":{"p":"pl:US:FL:Okaloosa:4152311","m":"name_match","d":0}}"#,
        r#"{"i":"biz:US:FL:3","g":"gers-3","n":"Roadside Diner","bc":"restaurant","anchor":{"p":"pl:US:FL:Okaloosa:4152311","m":"nearest","d":4200,"g":"Baker"}}"#,
        r#"{"i":"biz:US:FL:4","g":"gers-4","n":"County Records Office","bc":"government_office","anchor":{"p":"pl:US:FL:Okaloosa","m":"admin","d":0}}"#,
        r#"{"i":"biz:US:FL:9","r":true}"#,
    ];
    gzip_lines(&lines, &packs.join("biz-v2026.1-US-FL.mbk-biz.gz"));
    packs.to_string_lossy().to_string()
}

async fn spawn_core(dir: &Path, world_pack: &str, packs_dir: &str) -> RunningCore {
    let port = free_port().await;
    let config = json!({
        "listen_address": "127.0.0.1",
        "listen_port": port,
        "lan_enabled": false,
        "mesh_enabled": false,
        "world_pack_path": world_pack,
        "business_packs_dir": packs_dir,
    });
    std::fs::write(dir.join("core.json"), config.to_string()).expect("write core.json");
    let handle = macksie_core::start(Some(dir.to_path_buf()), "linux-desktop")
        .await
        .expect("start Core");
    let core = RunningCore {
        url: format!("http://127.0.0.1:{port}"),
        handle: Some(handle),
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
const OKALOOSA: &str = "pl:US:FL:Okaloosa";
const BAKERY: &str = "biz:US:FL:1";
const HARDWARE: &str = "biz:US:FL:2";
const DINER: &str = "biz:US:FL:3";
const OFFICE: &str = "biz:US:FL:4";
const RETIRED: &str = "biz:US:FL:9";
const FAMILY_WORDS: &str =
    "A family member's words stay inside the family. The family version has no business directory.";

#[tokio::test]
async fn directory_the_whole_walk_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let world = write_world_pack(dir.path());
    let packs = write_business_packs(dir.path());
    let now = now_unix();
    let ada = seed_founder(dir.path(), "ada", now);
    let bob = seed_invitee(dir.path(), "ada", "bob", now);
    let kiddo = seed_invitee(dir.path(), "ada", "kiddo", now);
    {
        let store = accounts::load_accounts_store(Some(dir.path())).expect("accounts store");
        store.set_family("kiddo", true, now).expect("mark family");
        store.set_hunt_duty("ada", true, now).expect("hunt duty");
    }
    let core = spawn_core(dir.path(), &world, &packs).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // Anonymous is refused at every directory road.
    for (method, path) in [
        ("GET", "/api/v1/directory/coverage".to_string()),
        ("GET", "/api/v1/directory/search?q=sunrise".to_string()),
        ("GET", format!("/api/v1/directory/places/{CRESTVIEW}")),
        ("GET", format!("/api/v1/directory/businesses/{BAKERY}")),
        (
            "GET",
            format!("/api/v1/directory/businesses/{BAKERY}/comments"),
        ),
        (
            "POST",
            format!("/api/v1/directory/businesses/{BAKERY}/comments"),
        ),
        (
            "POST",
            format!("/api/v1/directory/businesses/{BAKERY}/comments/some-post/mark"),
        ),
    ] {
        // A POST carries a JSON body even tokenless, so the
        // refusal measured is the handler's 401, not the
        // extractor's.
        let body = if method == "POST" {
            Some(json!({ "body": "words", "mark": "sink" }))
        } else {
            None
        };
        let (status, _) = call(&client, base, method, &path, None, body).await;
        assert_eq!(status, 401, "anonymous {method} {path}");
    }

    // Coverage answers the fixture's own counts, its release,
    // and its attribution — the directory's only boast is a
    // count it can prove.
    let (status, coverage) = call(
        &client,
        base,
        "GET",
        "/api/v1/directory/coverage",
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(coverage["total_businesses"], 4);
    assert_eq!(coverage["total_records"], 5);
    assert_eq!(coverage["regions"][0]["region"], "US-FL");
    assert_eq!(coverage["regions"][0]["count"], 5);
    assert_eq!(coverage["regions"][0]["overture_release"], "2026-11-18.0");
    assert!(
        coverage["attribution"]
            .as_str()
            .unwrap_or("")
            .contains("Overture Maps"),
        "attribution carried: {coverage}"
    );

    // The place list: Crestview holds its three; the county
    // holds the whole subtree, the office included.
    let (status, list) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/directory/places/{CRESTVIEW}"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(list["count"], 3);
    assert_eq!(list["businesses"].as_array().expect("list").len(), 3);
    let (status, county) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/directory/places/{OKALOOSA}"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(county["count"], 4);

    // The place room's furniture carries the same count.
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
    assert_eq!(room["furniture"]["businesses"]["count"], 3);

    // Search finds by name, and by name within a place.
    let (status, found) = call(
        &client,
        base,
        "GET",
        "/api/v1/directory/search?q=sunrise",
        Some(&bob),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(found["count"], 1);
    assert_eq!(found["businesses"][0]["id"], BAKERY);
    let (status, found) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/directory/search?q=hardware&place={CRESTVIEW}"),
        Some(&bob),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(found["count"], 1);
    assert_eq!(found["businesses"][0]["id"], HARDWARE);

    // The bakery's page: facts, sources with their licence,
    // the "in" words, and a thread that does not exist yet.
    let (status, page) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/directory/businesses/{BAKERY}"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(page["business"]["name"], "Sunrise Bakery");
    assert_eq!(page["business"]["anchor"]["words"], "in Crestview");
    assert_eq!(
        page["business"]["sources"][0]["license"],
        "CDLA-Permissive-2.0"
    );
    // The pack's Overture source entry as shipped: a null
    // record id, carried as null, never a refusal.
    assert_eq!(page["business"]["sources"][1]["dataset"], "Overture");
    assert!(page["business"]["sources"][1]["id"].is_null());
    assert_eq!(
        page["business"]["refresh"]["overture_release"],
        "2026-11-18.0"
    );
    assert_eq!(page["thread"]["materialized"], false);
    assert_eq!(page["thread"]["comment_count"], 0);

    // The diner is "near", the office is "listed under", and
    // the retired stub speaks its closed/moved words with its
    // (empty) thread summary intact.
    let (_, page) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/directory/businesses/{DINER}"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(page["business"]["anchor"]["words"], "near Crestview");
    assert_eq!(page["business"]["anchor"]["distance_m"], json!(4200.0));
    assert_eq!(page["business"]["anchor"]["gazetteer_name"], "Baker");
    let (_, page) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/directory/businesses/{OFFICE}"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(
        page["business"]["anchor"]["words"],
        "listed under Okaloosa County"
    );
    let (status, page) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/directory/businesses/{RETIRED}"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        page["words"],
        "This listing has closed or moved in the directory's sources."
    );
    assert_eq!(page["thread"]["materialized"], false);

    // The thread reads honest-empty before anyone speaks.
    let (status, thread) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/directory/businesses/{BAKERY}/comments"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(thread["materialized"], false);

    // An empty comment is refused — and founds nothing.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/directory/businesses/{HARDWARE}/comments"),
        Some(&bob),
        Some(json!({ "body": "   " })),
    )
    .await;
    assert_eq!(status, 400);
    let (_, page) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/directory/businesses/{HARDWARE}"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(page["thread"]["materialized"], false);

    // The first comment founds the thread: the topic stands,
    // the mapping is persisted, the comment carries number 1.
    let (status, spoken) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/directory/businesses/{BAKERY}/comments"),
        Some(&bob),
        Some(json!({ "body": "The morning rolls are worth the drive." })),
    )
    .await;
    assert_eq!(status, 200, "first comment: {spoken}");
    assert_eq!(spoken["materialized"], true);
    assert_eq!(spoken["comment"]["comment_no"], 1);
    assert_eq!(spoken["comment"]["author"], "bob");
    let first_post = spoken["comment"]["post_id"]
        .as_str()
        .expect("post id")
        .to_string();
    let (_, page) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/directory/businesses/{BAKERY}"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(page["thread"]["materialized"], true);
    assert_eq!(page["thread"]["comment_count"], 1);
    assert_eq!(page["thread"]["founded_by"], "bob");

    // A second member comments, with a proposed correction —
    // the label stands on the comment and the count on the page.
    let (status, spoken) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/directory/businesses/{BAKERY}/comments"),
        Some(&ada),
        Some(json!({ "body": "The phone number has changed.", "correction": true })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(spoken["comment"]["comment_no"], 2);
    assert_eq!(spoken["comment"]["correction_label"], "Correction proposed");
    let (_, page) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/directory/businesses/{BAKERY}"),
        Some(&bob),
        None,
    )
    .await;
    assert_eq!(page["thread"]["comment_count"], 2);
    assert_eq!(page["thread"]["correction_count"], 1);

    // Both comments read back, oldest first.
    let (status, thread) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/directory/businesses/{BAKERY}/comments"),
        Some(&bob),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(thread["count"], 2);
    assert_eq!(
        thread["comments"][0]["body"],
        "The morning rolls are worth the drive."
    );
    assert_eq!(thread["comments"][1]["correction"], true);

    // A family account is refused on read and on write, with
    // the exact family sentence.
    let (status, refused) = call(
        &client,
        base,
        "GET",
        "/api/v1/directory/coverage",
        Some(&kiddo),
        None,
    )
    .await;
    assert_eq!(status, 403);
    assert_eq!(refused["error"], FAMILY_WORDS);
    let (status, refused) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/directory/businesses/{BAKERY}/comments"),
        Some(&kiddo),
        Some(json!({ "body": "I like the bakery." })),
    )
    .await;
    assert_eq!(status, 403);
    assert_eq!(refused["error"], FAMILY_WORDS);

    // A Sink mark collapses bob's comment (net sink 1 is the
    // arithmetic's crossing), and the Table's own marks view
    // never shows the namespaced id.
    let (status, marked) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/directory/businesses/{BAKERY}/comments/{first_post}/mark"),
        Some(&ada),
        Some(json!({ "mark": "sink" })),
    )
    .await;
    assert_eq!(status, 200, "sink: {marked}");
    assert_eq!(marked["counts"]["sink"], 1);
    assert_eq!(marked["collapsed"], true);
    let (_, thread) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/directory/businesses/{BAKERY}/comments"),
        Some(&bob),
        None,
    )
    .await;
    assert_eq!(thread["comments"][0]["state"], "collapsed");
    assert_eq!(thread["comments"][0]["collapsed"], true);
    let (status, table) = call(&client, base, "GET", "/api/v1/table", Some(&ada), None).await;
    assert_eq!(status, 200);
    for view in table["marks"].as_array().expect("marks") {
        assert!(
            view["message_id"].as_u64().expect("id") < (1u64 << 62),
            "no namespaced id at the Table: {view}"
        );
    }

    // A flag stands as a business-comment case at the Table,
    // born into the anchor place; the seated verdict removes.
    let (status, spoken) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/directory/businesses/{BAKERY}/comments"),
        Some(&bob),
        Some(json!({ "body": "BUY FOLLOWERS CHEAP CHEAP CHEAP" })),
    )
    .await;
    assert_eq!(status, 200);
    let spam_post = spoken["comment"]["post_id"]
        .as_str()
        .expect("post id")
        .to_string();
    let (status, marked) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/directory/businesses/{BAKERY}/comments/{spam_post}/mark"),
        Some(&ada),
        Some(json!({ "mark": "flag" })),
    )
    .await;
    assert_eq!(status, 200, "flag: {marked}");
    assert_eq!(marked["case"]["kind"], "business_comment");
    assert_eq!(marked["case"]["business"]["biz_id"], BAKERY);
    assert_eq!(marked["case"]["business"]["post_id"], spam_post);
    assert_eq!(marked["case"]["place_id"], CRESTVIEW);
    let case_id = marked["case"]["id"].as_u64().expect("case id");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/seat",
        Some(&ada),
        Some(json!({ "sit": true })),
    )
    .await;
    assert_eq!(status, 200);
    let (status, decided) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/vote",
        Some(&ada),
        Some(json!({
            "case_id": case_id,
            "verdict": "remove",
            "reason": "Spam on its face.",
            "ground": "spam_fraud",
        })),
    )
    .await;
    assert_eq!(status, 200, "vote: {decided}");
    assert_eq!(decided["status"], "removed");
    let (_, thread) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/directory/businesses/{BAKERY}/comments"),
        Some(&ada),
        None,
    )
    .await;
    let spam = thread["comments"]
        .as_array()
        .expect("comments")
        .iter()
        .find(|comment| comment["post_id"] == spam_post)
        .expect("the judged comment renders as its state");
    assert_eq!(spam["state"], "removed");
    assert!(spam["body"].is_null());

    // A duty-holder's Quarantine mark holds bob's next comment
    // at once and freezes bob: the comment leaves every read's
    // body, and bob cannot speak until the review.
    let (status, spoken) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/directory/businesses/{BAKERY}/comments"),
        Some(&bob),
        Some(json!({ "body": "Words the Hunt must look at." })),
    )
    .await;
    assert_eq!(status, 200);
    let hunted_post = spoken["comment"]["post_id"]
        .as_str()
        .expect("post id")
        .to_string();
    let (status, marked) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/directory/businesses/{BAKERY}/comments/{hunted_post}/mark"),
        Some(&ada),
        Some(json!({ "mark": "quarantine", "category": "child_safety" })),
    )
    .await;
    assert_eq!(status, 200, "quarantine: {marked}");
    assert_eq!(marked["case"]["kind"], "hunt");
    assert_eq!(marked["case"]["business"]["biz_id"], BAKERY);
    let (_, thread) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/directory/businesses/{BAKERY}/comments"),
        Some(&ada),
        None,
    )
    .await;
    let hunted = thread["comments"]
        .as_array()
        .expect("comments")
        .iter()
        .find(|comment| comment["post_id"] == hunted_post)
        .expect("the quarantined comment renders as its state");
    assert_eq!(hunted["state"], "quarantined");
    assert!(hunted["body"].is_null());
    let (status, refused) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/directory/businesses/{BAKERY}/comments"),
        Some(&bob),
        Some(json!({ "body": "Can I still speak?" })),
    )
    .await;
    assert_eq!(status, 403);
    assert!(
        refused["error"].as_str().unwrap_or("").contains("frozen"),
        "the freeze speaks: {refused}"
    );

    core.stop().await;
}

#[tokio::test]
async fn directory_a_thread_survives_a_restart() {
    let dir = TempDir::new().expect("tempdir");
    let world = write_world_pack(dir.path());
    let packs = write_business_packs(dir.path());
    let now = now_unix();
    let ada = seed_founder(dir.path(), "ada", now);
    let core = spawn_core(dir.path(), &world, &packs).await;
    let client = reqwest::Client::new();
    let (status, spoken) = call(
        &client,
        &core.url,
        "POST",
        &format!("/api/v1/directory/businesses/{BAKERY}/comments"),
        Some(&ada),
        Some(json!({ "body": "Still here after the house sleeps." })),
    )
    .await;
    assert_eq!(status, 200, "comment: {spoken}");
    core.stop().await;

    // The same state dir, a fresh Core: the thread mapping and
    // the comment stand — founded in the store, not in memory.
    let core = spawn_core(dir.path(), &world, &packs).await;
    let (status, thread) = call(
        &client,
        &core.url,
        "GET",
        &format!("/api/v1/directory/businesses/{BAKERY}/comments"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(thread["materialized"], true);
    assert_eq!(thread["count"], 1);
    assert_eq!(
        thread["comments"][0]["body"],
        "Still here after the house sleeps."
    );
    core.stop().await;
}
