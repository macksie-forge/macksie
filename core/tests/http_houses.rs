//! HOUSES, THE LEDGER, AND THE WORKBENCH VERSIONS over HTTP
//! (MEETINGS-AND-WORK.md §§4.3–4.5, slice W3): one Core on the
//! wire walking a house from its founding — hands named by the
//! owner, a Board post under the house's name and its Work
//! Record, the house's Papers drawer, its one persistent
//! meeting room, invoices raised and marked in piles with the
//! shop face beside them, and a library file's versions taken,
//! restored, and forgotten — plus the refusals: strangers learn
//! nothing, and family accounts are refused in each room's own
//! words. Lab accounts only; temp state only.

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

async fn spawn_core(dir: &Path, extra: Value) -> RunningCore {
    let port = free_port().await;
    let mut config = json!({
        "listen_address": "127.0.0.1",
        "listen_port": port,
        "lan_enabled": false,
        "mesh_enabled": false,
    });
    if let (Some(config), Some(extra)) = (config.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            config.insert(key.clone(), value.clone());
        }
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

async fn call_text(client: &reqwest::Client, base: &str, path: &str, token: &str) -> (u16, String) {
    let response = client
        .get(format!("{base}{path}"))
        .bearer_auth(token)
        .send()
        .await
        .expect("request");
    let status = response.status().as_u16();
    let text = response.text().await.expect("body");
    (status, text)
}

#[tokio::test]
async fn houses_ledger_and_versions_walk_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let files_root = TempDir::new().expect("files root");
    std::fs::create_dir_all(files_root.path().join("bench")).expect("bench folder");
    std::fs::write(files_root.path().join("bench/shirt.txt"), "first draft").expect("shirt file");

    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let sage = seed_invitee(dir.path(), "knight", "sage", now);
    let kid = seed_family(dir.path(), "kid", now);

    let core = spawn_core(
        dir.path(),
        json!({
            "library_files_dir": files_root.path().to_string_lossy(),
            // F1 fixture: knight owns this lab Core, so the
            // versions roads answer him; the family child still
            // meets the family gate first, in its own words.
            "backup_member_name": "knight",
        }),
    )
    .await;
    let client = reqwest::Client::new();
    let base = core.url.as_str();

    // No token: the member-session check refuses first.
    let (status, _) = call(&client, base, "GET", "/api/v1/houses", None, None).await;
    assert_eq!(status, 401);
    let (status, _) = call(&client, base, "GET", "/api/v1/ledger", None, None).await;
    assert_eq!(status, 401);

    // ----- the house and its hands -----

    let (status, house) = call(
        &client,
        base,
        "POST",
        "/api/v1/houses",
        Some(&knight),
        Some(json!({ "name": "Knight's Shirts" })),
    )
    .await;
    assert_eq!(status, 200, "create house: {house}");
    let house_id = house["id"].as_str().expect("house id").to_string();
    assert_eq!(house["owner"], "knight");
    assert_eq!(house["hands"], json!([]));

    // A stranger cannot see it, in the list or by its door.
    let (status, list) = call(&client, base, "GET", "/api/v1/houses", Some(&sage), None).await;
    assert_eq!(status, 200);
    assert_eq!(list["houses"].as_array().unwrap().len(), 0);
    let (status, _) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/houses/{house_id}"),
        Some(&sage),
        None,
    )
    .await;
    assert_eq!(status, 404, "a stranger at the house's door");

    // Hands: a member who does not stand, the owner as a hand,
    // and a stranger naming hands all refuse; the owner names
    // Dame, and Dame then stands in the house.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/houses/{house_id}/hands"),
        Some(&knight),
        Some(json!({ "member": "ghost", "action": "add" })),
    )
    .await;
    assert_eq!(status, 400);
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("stands in this house")
    );
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/houses/{house_id}/hands"),
        Some(&knight),
        Some(json!({ "member": "knight", "action": "add" })),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(
        answer["error"],
        "The owner already stands at the head of this house."
    );
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/houses/{house_id}/hands"),
        Some(&sage),
        Some(json!({ "member": "sage", "action": "add" })),
    )
    .await;
    assert_eq!(status, 404, "a non-owner naming hands learns nothing");
    let (status, house) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/houses/{house_id}/hands"),
        Some(&knight),
        Some(json!({ "member": "dame", "action": "add" })),
    )
    .await;
    assert_eq!(status, 200, "add hand: {house}");
    assert_eq!(house["hands"], json!(["dame"]));
    let (status, list) = call(&client, base, "GET", "/api/v1/houses", Some(&dame), None).await;
    assert_eq!(status, 200);
    assert_eq!(list["houses"].as_array().unwrap().len(), 1);

    // ----- the Board under the house's name -----

    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/work",
        Some(&sage),
        Some(json!({ "house": house_id, "kind": "need", "title": "Print the shirts" })),
    )
    .await;
    assert_eq!(status, 404, "a stranger cannot post under the house");
    let (status, post) = call(
        &client,
        base,
        "POST",
        "/api/v1/work",
        Some(&dame),
        Some(json!({
            "house": house_id,
            "kind": "need",
            "title": "Print the shirts",
            "price": "40 dollars",
        })),
    )
    .await;
    assert_eq!(status, 200, "a hand posts under the house: {post}");
    let post_id = post["id"].as_str().expect("post id").to_string();
    assert_eq!(post["house"]["id"], house_id);
    assert_eq!(post["house"]["name"], "Knight's Shirts");

    // The house's Board section: its open posts, for any member.
    let (status, list) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/work?house={house_id}"),
        Some(&sage),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(list["posts"].as_array().unwrap().len(), 1);

    // Knight takes the hand's post; the two-key close writes a
    // record that carries the house.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{post_id}/take"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{post_id}/close"),
        Some(&dame),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200);
    let (status, closed) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/work/{post_id}/close"),
        Some(&knight),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200, "close: {closed}");
    assert_eq!(closed["record"]["house"]["id"], house_id);
    assert_eq!(closed["record"]["house"]["name"], "Knight's Shirts");

    // The house's records: owner and hands read them by the
    // house; a stranger gets the no-oracle answer — and still
    // reads a member's acts by the member road, as always.
    let (status, records) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/work/records?house={house_id}"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(records["records"].as_array().unwrap().len(), 1);
    let (status, _) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/work/records?house={house_id}"),
        Some(&sage),
        None,
    )
    .await;
    assert_eq!(status, 404, "a stranger at the house's records");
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
    assert_eq!(records["records"].as_array().unwrap().len(), 1);
    assert_eq!(records["records"][0]["house"]["id"], house_id);

    // ----- the Papers drawer -----

    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/papers",
        Some(&sage),
        Some(json!({ "house": house_id, "title": "Terms", "text": "Sage was here." })),
    )
    .await;
    assert_eq!(status, 404, "a stranger rests no paper in the drawer");
    let (status, paper) = call(
        &client,
        base,
        "POST",
        "/api/v1/papers",
        Some(&dame),
        Some(json!({ "house": house_id, "title": "Print terms", "text": "Paid on delivery." })),
    )
    .await;
    assert_eq!(status, 200, "a hand rests a paper: {paper}");
    assert_eq!(paper["house"]["name"], "Knight's Shirts");
    let paper_id = paper["id"].as_str().expect("paper id").to_string();
    // The house's owner reads the drawer's paper by its door
    // too — it is the house's paper, not only its maker's.
    let (status, read) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/papers/{paper_id}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "the owner reads the drawer: {read}");
    assert_eq!(read["text"], "Paid on delivery.");
    let (status, _) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/papers/{paper_id}"),
        Some(&sage),
        None,
    )
    .await;
    assert_eq!(status, 404, "a stranger at the drawer's paper");
    let (status, list) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/papers?house={house_id}"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(list["papers"].as_array().unwrap().len(), 1);
    let (status, _) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/papers?house={house_id}"),
        Some(&sage),
        None,
    )
    .await;
    assert_eq!(status, 404, "a stranger at the house's drawer");

    // ----- the morning room -----

    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/houses/{house_id}/room"),
        Some(&sage),
        None,
    )
    .await;
    assert_eq!(status, 404, "a stranger opens no room");
    let (status, room) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/houses/{house_id}/room"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "a hand opens the room: {room}");
    let room_id = room["id"].as_str().expect("room id").to_string();
    assert_eq!(room["host"], "knight", "the owner hosts, whoever asked");
    assert_eq!(room["persistent"], true);
    assert_eq!(room["house_id"], house_id);
    let members = room["members"].as_array().unwrap();
    assert!(members.iter().any(|m| m == "knight"));
    assert!(members.iter().any(|m| m == "dame"));
    // A second call answers the same standing room.
    let (status, room2) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/houses/{house_id}/room"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(room2["id"], room_id, "one house, one room");

    // ----- the Ledger -----

    // Knight keeps a shop first, so the face can face it.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/shop",
        Some(&knight),
        Some(json!({ "shop": {
            "sign": "Knight's Shirts",
            "open": true,
            "listings": [
                { "id": "mug", "title": "A mug", "words": "Thrown by hand.", "price_cents": 500, "kind": "thing" },
                { "id": "tee", "title": "A tee", "words": "Printed to order.", "price_cents": 2500, "kind": "thing" },
            ],
        } })),
    )
    .await;
    assert_eq!(status, 200);
    let (status, order) = call(
        &client,
        base,
        "POST",
        "/api/v1/shops/order",
        Some(&sage),
        Some(json!({ "shop": "knight", "listing_id": "mug", "words": "One, please." })),
    )
    .await;
    assert_eq!(status, 200, "an order on the shop: {order}");

    // A personal invoice, tied to the closed Board post.
    let (status, invoice) = call(
        &client,
        base,
        "POST",
        "/api/v1/ledger/invoices",
        Some(&knight),
        Some(json!({
            "payer": "sage",
            "memo": "For printing the shirts.",
            "amount": "40 dollars",
            "post_id": post_id,
        })),
    )
    .await;
    assert_eq!(status, 200, "raise invoice: {invoice}");
    let invoice_id = invoice["id"].as_str().expect("invoice id").to_string();
    assert_eq!(invoice["state"], "unpaid");
    assert_eq!(invoice["post_id"], post_id);

    // The piles: Knight issued one unpaid; Sage owes one
    // unpaid; Dame's face is empty of it. The shop face stands
    // beside the piles: two listings, one order asked.
    let (status, face) = call(&client, base, "GET", "/api/v1/ledger", Some(&knight), None).await;
    assert_eq!(status, 200, "issuer face: {face}");
    assert_eq!(face["piles"]["issued_unpaid"], 1);
    assert_eq!(face["piles"]["issued_paid"], 0);
    assert_eq!(face["issued_unpaid"].as_array().unwrap().len(), 1);
    assert_eq!(face["shop"]["listings"], 2);
    assert_eq!(face["shop"]["orders"].as_array().unwrap().len(), 1);
    assert_eq!(face["shop"]["orders"][0]["state"], "asked");
    let (status, face) = call(&client, base, "GET", "/api/v1/ledger", Some(&sage), None).await;
    assert_eq!(status, 200);
    assert_eq!(face["piles"]["owed_unpaid"], 1);
    let (status, face) = call(&client, base, "GET", "/api/v1/ledger", Some(&dame), None).await;
    assert_eq!(status, 200);
    assert_eq!(face["piles"]["issued_unpaid"], 0);
    assert_eq!(face["piles"]["owed_unpaid"], 0);

    // The issuer cannot mark it paid — that answer is the
    // no-oracle one. The payer marks it, with a receipt note.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/ledger/invoices/{invoice_id}/paid"),
        Some(&knight),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 404, "the issuer marking paid learns nothing");
    let (status, paid) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/ledger/invoices/{invoice_id}/paid"),
        Some(&sage),
        Some(json!({ "receipt_ref": "bank note 4" })),
    )
    .await;
    assert_eq!(status, 200, "payer marks paid: {paid}");
    assert_eq!(paid["state"], "paid");
    assert_eq!(paid["paid_by"], "sage");
    assert_eq!(paid["receipt_ref"], "bank note 4");
    let paid_at = paid["paid_at"].as_u64().expect("paid_at");
    let (status, face) = call(&client, base, "GET", "/api/v1/ledger", Some(&knight), None).await;
    assert_eq!(status, 200);
    assert_eq!(face["piles"]["issued_paid"], 1);
    assert_eq!(face["piles"]["issued_unpaid"], 0);

    // The issuer marks it unpaid again: the piles move back,
    // the paid fields clear, and the last paid time stays.
    let (status, unpaid) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/ledger/invoices/{invoice_id}/unpaid"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "issuer marks unpaid: {unpaid}");
    assert_eq!(unpaid["state"], "unpaid");
    assert_eq!(unpaid["paid_at"], Value::Null);
    assert_eq!(unpaid["paid_by"], Value::Null);
    assert_eq!(unpaid["was_paid_at"], paid_at);
    let (status, face) = call(&client, base, "GET", "/api/v1/ledger", Some(&sage), None).await;
    assert_eq!(status, 200);
    assert_eq!(face["piles"]["owed_unpaid"], 1);
    assert_eq!(face["owed_unpaid"][0]["was_paid_at"], paid_at);

    // A house invoice: a hand raises it under the house's name;
    // the house face shows it to owner and hand, and a stranger
    // asking for that face learns nothing.
    let (status, house_invoice) = call(
        &client,
        base,
        "POST",
        "/api/v1/ledger/invoices",
        Some(&dame),
        Some(json!({
            "house": house_id,
            "payer": "sage",
            "memo": "For two shirts.",
            "amount": "50 dollars",
        })),
    )
    .await;
    assert_eq!(status, 200, "house invoice: {house_invoice}");
    assert_eq!(house_invoice["house"], house_id);
    for token in [&knight, &dame] {
        let (status, face) = call(
            &client,
            base,
            "GET",
            &format!("/api/v1/ledger?house={house_id}"),
            Some(token),
            None,
        )
        .await;
        assert_eq!(status, 200, "house face: {face}");
        assert_eq!(face["piles"]["issued_unpaid"], 1);
    }
    let (status, _) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/ledger?house={house_id}"),
        Some(&sage),
        None,
    )
    .await;
    assert_eq!(status, 404, "a stranger at the house's money face");
    // The house invoice does not stand on Dame's personal face.
    let (status, face) = call(&client, base, "GET", "/api/v1/ledger", Some(&dame), None).await;
    assert_eq!(status, 200);
    assert_eq!(face["piles"]["issued_unpaid"], 0);

    // ----- the Workbench versions -----

    // A path that steps out of the shelf refuses plainly.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/versions",
        Some(&knight),
        Some(json!({ "path": "../core.json", "note": "Escape try" })),
    )
    .await;
    assert_eq!(status, 400, "path escape: {answer}");

    let (status, version) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/versions",
        Some(&knight),
        Some(json!({ "path": "bench/shirt.txt", "note": "First draft" })),
    )
    .await;
    assert_eq!(status, 200, "take a version: {version}");
    let version_id = version["id"].as_str().expect("version id").to_string();
    assert_eq!(version["size"], 11);
    assert_eq!(version["sha256"].as_str().unwrap().len(), 64);
    assert_eq!(version["by"], "knight");

    // The file changes on the shelf; the version list names the
    // snapshot, and the restore brings the first bytes back.
    std::fs::write(
        files_root.path().join("bench/shirt.txt"),
        "second draft, longer",
    )
    .expect("change the file");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/rescan",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let (status, list) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/versions?path=bench/shirt.txt",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(list["versions"].as_array().unwrap().len(), 1);
    assert_eq!(list["versions"][0]["note"], "First draft");
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/library/versions/{version_id}/restore"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let (status, text) = call_text(
        &client,
        base,
        "/api/v1/library/bytes?shelf=files&path=bench/shirt.txt",
        &knight,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(text, "first draft", "the restored bytes are the snapshot's");

    // Forget drops the version; the file stands untouched.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/library/versions/{version_id}/forget"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let (status, list) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/versions?path=bench/shirt.txt",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(list["versions"].as_array().unwrap().len(), 0);

    // A version whose folder no longer stands cannot restore.
    let (status, version) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/versions",
        Some(&knight),
        Some(json!({ "path": "bench/shirt.txt", "note": "Before the move" })),
    )
    .await;
    assert_eq!(status, 200);
    let gone_id = version["id"].as_str().expect("version id").to_string();
    std::fs::remove_dir_all(files_root.path().join("bench")).expect("remove the folder");
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/library/versions/{gone_id}/restore"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 400, "restore with no folder: {answer}");
    assert_eq!(answer["error"], "The file's folder no longer stands.");

    // ----- the family gate, in each room's own words -----

    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/houses",
        Some(&kid),
        Some(json!({ "name": "Kid Shirts" })),
    )
    .await;
    assert_eq!(status, 403);
    assert_eq!(
        answer["error"],
        "A family member cannot use Houses. The family version has no Houses."
    );
    let (status, answer) = call(&client, base, "GET", "/api/v1/ledger", Some(&kid), None).await;
    assert_eq!(status, 403);
    assert_eq!(
        answer["error"],
        "A family member cannot use the Ledger. The family version has no Ledger."
    );
    let (status, _answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/ledger/invoices",
        Some(&kid),
        Some(json!({ "payer": "dame", "memo": "M", "amount": "1" })),
    )
    .await;
    assert_eq!(status, 403);
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/library/versions",
        Some(&kid),
        Some(json!({ "path": "bench/shirt.txt", "note": "Kid version" })),
    )
    .await;
    assert_eq!(status, 403);
    assert_eq!(
        answer["error"],
        "A family member cannot use Versions. The family version has no Versions."
    );
    let (status, _answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/library/versions?path=bench/shirt.txt",
        Some(&kid),
        None,
    )
    .await;
    assert_eq!(status, 403);

    // ----- the files on disk -----
    // houses.json, ledger.json, and versions.json rest
    // owner-only in the state dir; the version bytes rest under
    // the state dir's versions folder, never in the synced root.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for name in ["houses.json", "ledger.json", "versions.json"] {
            let mode = std::fs::metadata(dir.path().join(name))
                .unwrap_or_else(|_| panic!("{name} stands"))
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600, "{name} is owner-only");
        }
        let snapshots: Vec<_> = std::fs::read_dir(dir.path().join("versions"))
            .expect("versions folder")
            .collect();
        assert_eq!(
            snapshots.len(),
            1,
            "one snapshot still rests (the forgotten one is gone)"
        );
        assert!(
            !files_root.path().join("versions").exists(),
            "no version bytes inside the library root"
        );
    }
}
