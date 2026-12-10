//! THE SHOPS + THE PULSE + DEMOTION over HTTP (PULSE.md §§5–6,
//! MODERATION.md §2.5; completion item (e), Core half): a real
//! Core and four lab members — knight (founder), dame (his
//! invitee, a shopkeeper), mabel (the member the Table's
//! conduct road walks), and pia (whose seed answers found a
//! board) — proving the whole road on the wire: shop keeping
//! on the account, the public shelf with the fulfillment note
//! stripped, the order state machine with the note spoken only
//! to the seller, announcements and the followed river, and
//! the full demotion walk — two removals, a warning, a further
//! removal, a cited demotion, the mask on `/me`, a board post
//! born held and placed by a seated member, an appeal that
//! restores, a second demotion, and the knock that lifts it.
//! Lab accounts only; the production state is never touched —
//! the whole road runs in a tempdir, seeded before boot.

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

// ----- boot (the http_game.rs pattern) -----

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

// ----- small wire helpers -----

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

/// Both seated judges speak Remove; the second voice decides.
async fn decide_remove(
    client: &reqwest::Client,
    base: &str,
    case_id: u64,
    knight: &str,
    dame: &str,
    ground: Option<&str>,
) -> Value {
    let (status, _) = call(
        client,
        base,
        "POST",
        "/api/v1/table/vote",
        Some(knight),
        Some(json!({ "case_id": case_id, "verdict": "remove", "reason": "Judged and found wanting.", "ground": ground })),
    )
    .await;
    assert_eq!(status, 200, "knight's vote on case {case_id}");
    let (status, case) = call(
        client,
        base,
        "POST",
        "/api/v1/table/vote",
        Some(dame),
        Some(json!({ "case_id": case_id, "verdict": "remove", "reason": "Judged and found wanting.", "ground": ground })),
    )
    .await;
    assert_eq!(status, 200, "dame's vote on case {case_id}");
    assert_eq!(case["status"], "removed", "case {case_id} decided: {case}");
    case
}

/// Mabel speaks; knight flags; the court removes.
async fn remove_mabels_words(
    client: &reqwest::Client,
    base: &str,
    mabel: &str,
    knight: &str,
    dame: &str,
    words: &str,
) -> u64 {
    let (status, message) = call(
        client,
        base,
        "POST",
        "/api/v1/talk",
        Some(mabel),
        Some(json!({ "to": "knight", "body": words })),
    )
    .await;
    assert_eq!(status, 200, "mabel speaks: {message}");
    let message_id = message["id"].as_u64().expect("message id");
    let (status, case) = call(
        client,
        base,
        "POST",
        "/api/v1/table/flag",
        Some(knight),
        Some(json!({ "message_id": message_id })),
    )
    .await;
    assert_eq!(status, 200, "flag: {case}");
    let case_id = case["id"].as_u64().expect("case id");
    decide_remove(client, base, case_id, knight, dame, Some("spam_fraud")).await;
    case_id
}

#[tokio::test]
async fn shops_pulse_and_the_demotion_walk_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();

    // Seeding happens before boot: this Core build reads the
    // accounts file at load (the standing lab rule).
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let mabel = seed_standalone(dir.path(), "mabel", now);
    let pia = seed_standalone(dir.path(), "pia", now);

    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = core.url.as_str();

    // Tokenless: every new road refuses.
    for (method, path, body) in [
        (
            "POST",
            "/api/v1/accounts/shop",
            Some(json!({ "shop": null })),
        ),
        (
            "POST",
            "/api/v1/accounts/pulse-follows",
            Some(json!({ "follows": [] })),
        ),
        ("GET", "/api/v1/shops", None),
        (
            "POST",
            "/api/v1/shops/order",
            Some(json!({ "shop": "dame", "listing_id": "mug", "words": "" })),
        ),
        (
            "POST",
            "/api/v1/shops/order/answer",
            Some(json!({ "order_id": 1, "answer": "agreed" })),
        ),
        ("GET", "/api/v1/shops/mine", None),
        (
            "POST",
            "/api/v1/shops/announce",
            Some(json!({ "title": "t", "words": "w" })),
        ),
        ("GET", "/api/v1/pulse", None),
        (
            "POST",
            "/api/v1/table/conduct",
            Some(json!({ "kind": "warning", "subject": "mabel", "reason": "r", "cited": [] })),
        ),
        ("POST", "/api/v1/table/knock", Some(json!({ "words": "w" }))),
        (
            "POST",
            "/api/v1/boards/place",
            Some(json!({ "post_id": "x", "place": true })),
        ),
    ] {
        let (status, _) = call(&client, base, method, path, None, body).await;
        assert_eq!(status, 401, "tokenless {method} {path} answered {status}");
    }

    // ----- the shops -----
    let dame_shop = json!({
        "sign": "Dame's Shelf",
        "open": true,
        "listings": [
            { "id": "mug", "title": "A stoneware mug", "words": "Thrown by hand.", "price_cents": 500, "kind": "thing" },
            { "id": "shirt", "title": "The Macksie tee", "words": "Printed to order.", "price_cents": 2500, "kind": "print", "printful": "Macksie Tee — Gildan 5000" },
        ],
    });
    let (status, body) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/shop",
        Some(&dame),
        Some(json!({ "shop": dame_shop })),
    )
    .await;
    assert_eq!(status, 200, "dame sets her shop: {body}");
    // A refused shop writes nothing: an over-long sign is
    // refused whole, and the standing shop is untouched.
    let (status, body) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/shop",
        Some(&dame),
        Some(json!({ "shop": { "sign": "x".repeat(61), "open": true, "listings": [] } })),
    )
    .await;
    assert_eq!(status, 400, "an over-long sign refuses: {body}");
    let (status, me) = call(
        &client,
        base,
        "GET",
        "/api/v1/accounts/me",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        me["shop"]["sign"], "Dame's Shelf",
        "the refused shop wrote nothing: {me}"
    );
    assert_eq!(
        me["shop"]["listings"][1]["printful"], "Macksie Tee — Gildan 5000",
        "the keeper's own face carries her note"
    );
    assert_eq!(me["warning"], Value::Null);
    assert_eq!(me["demotion"], Value::Null);

    // Knight keeps a shop too; mabel's stands shut.
    let (status, _) = call(
        &client, base, "POST", "/api/v1/accounts/shop", Some(&knight),
        Some(json!({ "shop": { "sign": "Knight's Forge", "open": true, "listings": [
            { "id": "song", "title": "A song, made", "words": "For your occasion.", "price_cents": 0, "kind": "making" }
        ] } })),
    )
    .await;
    assert_eq!(status, 200);
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/shop",
        Some(&mabel),
        Some(
            json!({ "shop": { "sign": "Mabel's Stall", "open": false, "listings": [
            { "id": "jam", "title": "Jam", "words": "Plum.", "price_cents": 300, "kind": "thing" }
        ] } }),
        ),
    )
    .await;
    assert_eq!(status, 200);

    // The public shelf: open shops only, and the fulfillment
    // note nowhere in the answer at all.
    let (status, body) = call(&client, base, "GET", "/api/v1/shops", Some(&knight), None).await;
    assert_eq!(status, 200);
    let text = body.to_string();
    assert!(
        text.contains("Dame's Shelf") && text.contains("Knight's Forge"),
        "{body}"
    );
    assert!(
        !text.contains("Mabel's Stall"),
        "a shut shop is not on the street: {body}"
    );
    assert!(
        !text.contains("Gildan"),
        "the note never reaches the street: {body}"
    );
    let (status, body) = call(
        &client,
        base,
        "GET",
        "/api/v1/shops?member=mabel",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body["open"], false);
    assert_eq!(
        body["listings"],
        json!([]),
        "the shutter is the shutter: {body}"
    );

    // ----- orders -----
    // One's own shop, a shut shop, and a missing listing all
    // refuse in words.
    for (shop, listing, why) in [
        ("dame", "mug", "one's own shop"),
        ("mabel", "jam", "a shut shop"),
        ("dame", "nope", "a missing listing"),
    ] {
        let token = if shop == "dame" { &dame } else { &knight };
        let (status, body) = call(
            &client,
            base,
            "POST",
            "/api/v1/shops/order",
            Some(token),
            Some(json!({ "shop": shop, "listing_id": listing, "words": "One, please." })),
        )
        .await;
        assert_eq!(status, 400, "{why} refuses: {body}");
    }
    let (status, order) = call(
        &client,
        base,
        "POST",
        "/api/v1/shops/order",
        Some(&knight),
        Some(json!({ "shop": "dame", "listing_id": "shirt", "words": "One, in my size." })),
    )
    .await;
    assert_eq!(status, 200, "knight asks for the tee: {order}");
    assert_eq!(order["state"], "asked");
    assert!(
        order.get("printful").is_none(),
        "the buyer's answer carries no note: {order}"
    );
    let order_id = order["id"].as_u64().expect("order id");
    // The buyer cannot answer; the seller can, and her answer
    // carries her fulfillment reminder.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/shops/order/answer",
        Some(&knight),
        Some(json!({ "order_id": order_id, "answer": "agreed" })),
    )
    .await;
    assert_eq!(status, 400, "the buyer does not answer");
    let (status, answered) = call(
        &client,
        base,
        "POST",
        "/api/v1/shops/order/answer",
        Some(&dame),
        Some(json!({ "order_id": order_id, "answer": "agreed" })),
    )
    .await;
    assert_eq!(status, 200, "dame agrees: {answered}");
    assert_eq!(answered["state"], "agreed");
    assert_eq!(answered["printful"], "Macksie Tee — Gildan 5000");
    let (status, done) = call(
        &client,
        base,
        "POST",
        "/api/v1/shops/order/answer",
        Some(&dame),
        Some(json!({ "order_id": order_id, "answer": "done" })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(done["state"], "done");
    // The two noticeboards: dame's in-box carries the note,
    // knight's out-box never does.
    let (status, mine) = call(
        &client,
        base,
        "GET",
        "/api/v1/shops/mine",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        mine["orders_in"][0]["printful"],
        "Macksie Tee — Gildan 5000"
    );
    let (status, mine) = call(
        &client,
        base,
        "GET",
        "/api/v1/shops/mine",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert!(
        !mine.to_string().contains("Gildan"),
        "the buyer's board is clean: {mine}"
    );
    assert_eq!(mine["orders_out"][0]["state"], "done");

    // ----- the Pulse -----
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/pulse-follows",
        Some(&mabel),
        Some(json!({ "follows": ["dame", "knight", "troll:bramble"] })),
    )
    .await;
    assert_eq!(status, 200);
    let (status, _) = call(
        &client, base, "POST", "/api/v1/shops/announce", Some(&dame),
        Some(json!({ "title": "Mugs are back", "words": "Fresh from the kiln.", "listing_id": "mug" })),
    )
    .await;
    assert_eq!(status, 200);
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/shops/announce",
        Some(&knight),
        Some(json!({ "title": "Songs, free this week", "words": "Ask and receive." })),
    )
    .await;
    assert_eq!(status, 200);
    // A shut shop does not announce.
    let (status, body) = call(
        &client,
        base,
        "POST",
        "/api/v1/shops/announce",
        Some(&mabel),
        Some(json!({ "title": "Jam soon", "words": "When the plums land." })),
    )
    .await;
    assert_eq!(status, 400, "mabel's shut shop is silent: {body}");
    let (status, pulse) = call(&client, base, "GET", "/api/v1/pulse", Some(&mabel), None).await;
    assert_eq!(status, 200);
    let titles: Vec<&str> = pulse["announcements"]
        .as_array()
        .expect("announcements")
        .iter()
        .map(|a| a["title"].as_str().expect("title"))
        .collect();
    assert_eq!(
        titles,
        vec!["Songs, free this week", "Mugs are back"],
        "newest first: {pulse}"
    );
    let (status, pulse) = call(&client, base, "GET", "/api/v1/pulse", Some(&dame), None).await;
    assert_eq!(status, 200);
    assert_eq!(
        pulse["announcements"],
        json!([]),
        "following nobody is an empty river"
    );

    // ----- the Table sits -----
    for token in [&knight, &dame] {
        let (status, _) = call(
            &client,
            base,
            "POST",
            "/api/v1/table/seat",
            Some(token),
            Some(json!({ "sit": true })),
        )
        .await;
        assert_eq!(status, 200, "a seat is taken");
    }

    // ----- the demotion walk -----
    // One removal is not a pattern: the warning refuses.
    remove_mabels_words(&client, base, &mabel, &knight, &dame, "First judged words.").await;
    let (status, body) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/conduct",
        Some(&knight),
        Some(json!({ "kind": "warning", "subject": "mabel", "reason": "A pattern.", "cited": [] })),
    )
    .await;
    assert_eq!(status, 400, "one removal is not a pattern: {body}");
    assert!(body.to_string().contains("two decided removals"), "{body}");
    let second = remove_mabels_words(
        &client,
        base,
        &mabel,
        &knight,
        &dame,
        "Second judged words.",
    )
    .await;
    let _ = second;
    // The warning opens and decides; /me shows it plainly.
    let (status, warning) = call(
        &client, base, "POST", "/api/v1/table/conduct", Some(&knight),
        Some(json!({ "kind": "warning", "subject": "mabel", "reason": "Twice removed.", "cited": [] })),
    )
    .await;
    assert_eq!(status, 200, "the warning opens: {warning}");
    assert_eq!(warning["kind"], "warning");
    assert_eq!(warning["message_id"], 0);
    let warning_id = warning["id"].as_u64().expect("warning id");
    decide_remove(&client, base, warning_id, &knight, &dame, None).await;
    let (status, me) = call(
        &client,
        base,
        "GET",
        "/api/v1/accounts/me",
        Some(&mabel),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        me["warning"]["case_id"], warning_id,
        "the warning stands on her face: {me}"
    );
    assert_eq!(me["demotion"], Value::Null);
    // Demotion before a further removal refuses: warned, but
    // not yet continued.
    let (status, body) = call(
        &client, base, "POST", "/api/v1/table/conduct", Some(&knight),
        Some(json!({ "kind": "demotion", "subject": "mabel", "reason": "The mask.", "cited": [warning_id] })),
    )
    .await;
    assert_eq!(status, 400, "no continuation yet: {body}");
    let third =
        remove_mabels_words(&client, base, &mabel, &knight, &dame, "Third judged words.").await;
    // The citations are enforced on the wire too.
    let (status, body) = call(
        &client, base, "POST", "/api/v1/table/conduct", Some(&knight),
        Some(json!({ "kind": "demotion", "subject": "mabel", "reason": "The mask.", "cited": [third] })),
    )
    .await;
    assert_eq!(status, 400, "the warning must be cited: {body}");
    let (status, demotion) = call(
        &client, base, "POST", "/api/v1/table/conduct", Some(&knight),
        Some(json!({ "kind": "demotion", "subject": "mabel", "reason": "Warned, and continued.", "cited": [warning_id, third] })),
    )
    .await;
    assert_eq!(status, 200, "the demotion opens: {demotion}");
    let demotion_id = demotion["id"].as_u64().expect("demotion id");
    decide_remove(&client, base, demotion_id, &knight, &dame, None).await;
    let (status, me) = call(
        &client,
        base,
        "GET",
        "/api/v1/accounts/me",
        Some(&mabel),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        me["demotion"]["case_id"], demotion_id,
        "the mask stands on her face: {me}"
    );
    assert_eq!(me["demotion"]["warning_case_id"], warning_id);

    // The appeal restores her: the subject speaks it, a fresh
    // panel lifts the mask.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/appeal",
        Some(&mabel),
        Some(json!({ "case_id": demotion_id })),
    )
    .await;
    assert_eq!(status, 200, "mabel appeals her demotion");
    for token in [&knight, &dame] {
        let (status, appealed) = call(
            &client, base, "POST", "/api/v1/table/appeal/vote", Some(token),
            Some(json!({ "case_id": demotion_id, "verdict": "restore", "reason": "The mask has done its work." })),
        )
        .await;
        assert_eq!(status, 200, "appeal vote: {appealed}");
    }
    let (status, me) = call(
        &client,
        base,
        "GET",
        "/api/v1/accounts/me",
        Some(&mabel),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        me["demotion"],
        Value::Null,
        "the appeal lifted the mask: {me}"
    );

    // A second demotion — the warning still stands in the
    // ledger, the continuation still stands — and this one
    // ends by the knock.
    let (status, demotion) = call(
        &client, base, "POST", "/api/v1/table/conduct", Some(&knight),
        Some(json!({ "kind": "demotion", "subject": "mabel", "reason": "Warned, and continued.", "cited": [warning_id, third] })),
    )
    .await;
    assert_eq!(status, 200, "the second demotion opens: {demotion}");
    let demotion_id = demotion["id"].as_u64().expect("demotion id");
    decide_remove(&client, base, demotion_id, &knight, &dame, None).await;
    let (status, me) = call(
        &client,
        base,
        "GET",
        "/api/v1/accounts/me",
        Some(&mabel),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(me["demotion"]["case_id"], demotion_id);

    // ----- a board, a held post, a placement -----
    let (status, planted) = call(
        &client, base, "POST", "/api/v1/seeds/plant", Some(&knight),
        Some(json!({
            "invitee": "pia",
            "seeds": [
                { "gift": "time", "declaration": "An hour, freely.", "question": "What is your hour?" },
                { "gift": "talent", "declaration": "A skill, shared.", "question": "What is your skill?" },
                { "gift": "treasure", "declaration": "A thing, kept.", "question": "What is your treasure?" },
            ],
        })),
    )
    .await;
    assert_eq!(status, 200, "knight plants for pia: {planted}");
    for seed in planted["seeds"].as_array().expect("seeds") {
        let seed_id = seed["seed_id"].as_str().expect("seed id");
        let (status, _) = call(
            &client,
            base,
            "POST",
            &format!("/api/v1/seeds/{seed_id}/answer"),
            Some(&pia),
            Some(json!({ "kind": "text", "body": "My answer, spoken plainly." })),
        )
        .await;
        assert_eq!(status, 200, "pia answers {seed_id}");
    }
    let (status, boards) = call(&client, base, "GET", "/api/v1/boards", Some(&knight), None).await;
    assert_eq!(status, 200);
    let topic_id = boards["boards"][0]["topic_id"]
        .as_str()
        .expect("a founded board")
        .to_string();

    // Demoted, mabel's new board post is born held: she reads
    // it herself, marked; knight does not read it at all.
    let (status, post) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/boards/{topic_id}"),
        Some(&mabel),
        Some(json!({ "body": "Words from behind the mask." })),
    )
    .await;
    assert_eq!(status, 200, "mabel posts: {post}");
    assert_eq!(post["held"], true, "born held: {post}");
    let post_id = post["post_id"].as_str().expect("post id").to_string();
    let (status, board) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/boards/{topic_id}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert!(
        !board.to_string().contains("Words from behind the mask."),
        "held words are withheld from other readers: {board}"
    );
    let (status, board) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/boards/{topic_id}"),
        Some(&mabel),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert!(
        board.to_string().contains("Words from behind the mask."),
        "the author reads her own held words: {board}"
    );
    // Placement is a seated member's act: mabel does not sit.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/boards/place",
        Some(&mabel),
        Some(json!({ "post_id": post_id, "place": true })),
    )
    .await;
    assert_eq!(status, 403, "the unseated do not place");
    let (status, placed) = call(
        &client,
        base,
        "POST",
        "/api/v1/boards/place",
        Some(&dame),
        Some(json!({ "post_id": post_id, "place": true })),
    )
    .await;
    assert_eq!(status, 200, "dame places the post: {placed}");
    assert_eq!(placed["held"], false);
    assert_eq!(placed["placed_by"], "dame");
    let (status, board) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/boards/{topic_id}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert!(
        board.to_string().contains("Words from behind the mask."),
        "placed words stand in the open: {board}"
    );
    assert!(
        board.to_string().contains("\"placed_by\":\"dame\""),
        "the placer is named: {board}"
    );

    // ----- the knock -----
    // No one knocks for another: knight wears no mask.
    let (status, body) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/knock",
        Some(&knight),
        Some(json!({ "words": "Let me back." })),
    )
    .await;
    assert_eq!(status, 400, "knight wears no mask: {body}");
    let (status, restoration) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/knock",
        Some(&mabel),
        Some(json!({ "words": "I have learned the road. Let me back." })),
    )
    .await;
    assert_eq!(status, 200, "mabel knocks: {restoration}");
    assert_eq!(restoration["kind"], "restoration");
    let restoration_id = restoration["id"].as_u64().expect("restoration id");
    // Remove lifts the mask — the restoration case judges the
    // demotion itself, so removal is the merciful verdict.
    decide_remove(&client, base, restoration_id, &knight, &dame, None).await;
    let (status, me) = call(
        &client,
        base,
        "GET",
        "/api/v1/accounts/me",
        Some(&mabel),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        me["demotion"],
        Value::Null,
        "the knock lifted the mask: {me}"
    );
    // And unmasked, her next board post stands in the open at
    // its birth.
    let (status, post) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/boards/{topic_id}"),
        Some(&mabel),
        Some(json!({ "body": "Words in the open again." })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        post["held"], false,
        "restored words are born standing: {post}"
    );
}

#[tokio::test]
async fn pay_words_ride_the_shop_and_reach_the_buyer_only_after_agreement() {
    // App-gaps brief 6b: the seller's payment words stand on the
    // shop page; the buyer's order carries them only once the
    // seller has agreed — never before, and an over-long set of
    // words is refused in words.
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let seller = seed_founder(dir.path(), "seller", now);
    let buyer = seed_invitee(dir.path(), "seller", "buyer", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    let shop = json!({
        "sign": "Seller's Shelf",
        "open": true,
        "pay_words": "Cash at pickup, or a check in the post.",
        "listings": [
            { "id": "mug", "title": "A mug", "words": "Stoneware.", "price_cents": 500, "kind": "thing" }
        ],
    });
    let (status, body) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/shop",
        Some(&seller),
        Some(json!({ "shop": shop })),
    )
    .await;
    assert_eq!(status, 200, "the shop sets with its words: {body}");

    // Over-long words refuse the whole set.
    let mut long_shop = shop.clone();
    long_shop["pay_words"] = json!("x".repeat(281));
    let (status, body) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/shop",
        Some(&seller),
        Some(json!({ "shop": long_shop })),
    )
    .await;
    assert_eq!(status, 400, "281 letters refuse: {body}");

    // The public shop page carries the words.
    let (status, view) = call(
        &client,
        base,
        "GET",
        "/api/v1/shops?member=seller",
        Some(&buyer),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(view["pay_words"], "Cash at pickup, or a check in the post.");

    // The buyer asks: no payment words on the asked order.
    let (status, order) = call(
        &client,
        base,
        "POST",
        "/api/v1/shops/order",
        Some(&buyer),
        Some(json!({ "shop": "seller", "listing_id": "mug", "words": "One, please." })),
    )
    .await;
    assert_eq!(status, 200, "the ask lands: {order}");
    assert!(
        order.get("pay_words").is_none(),
        "nothing before agreement: {order}"
    );
    let order_id = order["id"].as_u64().expect("order id");

    // The seller agrees; the buyer's own list now carries them.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/shops/order/answer",
        Some(&seller),
        Some(json!({ "order_id": order_id, "answer": "agreed" })),
    )
    .await;
    assert_eq!(status, 200);
    let (status, mine) = call(
        &client,
        base,
        "GET",
        "/api/v1/shops/mine",
        Some(&buyer),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let agreed = mine["orders_out"]
        .as_array()
        .expect("orders out")
        .iter()
        .find(|o| o["id"] == order_id)
        .expect("the order stands in the buyer's list")
        .clone();
    assert_eq!(
        agreed["pay_words"],
        "Cash at pickup, or a check in the post."
    );
    drop(core);
}
