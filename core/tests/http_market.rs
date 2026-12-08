//! THE FAIR, SLICE S1 (the Storage Market) over HTTP: one
//! Core on the wire, two lab members — ada sells storage,
//! bob buys: offer → propose → accept, the board carrying
//! witnessed counts, a settlement recorded (no money moves —
//! the record is the truth), a decline on a second proposal,
//! and a family account refused at the Fair. Then the proof
//! challenge proven end-to-end between two throwaway holder
//! state dirs: the buyer's chunks cross to the holder's
//! market shelf through the backup holder service, a challenge
//! is answered and verified, the contract quota refuses while
//! the gift shelf stands unaffected, and a tampered chunk
//! fails. Lab accounts only; temp state only. No real
//! account, and no live gift backup, is ever touched.

use macksie_core::{accounts, member_backup};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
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

fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    digest.iter().map(|b| format!("{b:02x}")).collect()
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
        "DELETE" => client.delete(format!("{base}{path}")),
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
async fn market_storage_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let ada = seed_founder(dir.path(), "ada", now);
    let bob = seed_invitee(dir.path(), "ada", "bob", now);
    let kiddo = seed_invitee(dir.path(), "ada", "kiddo", now);
    {
        let store = accounts::load_accounts_store(Some(dir.path())).expect("accounts store");
        store.set_family("kiddo", true, now).expect("mark family");
    }
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // Anonymous is refused at the board.
    let (status, _) = call(
        &client,
        base,
        "GET",
        "/api/v1/market/storage/offers",
        None,
        None,
    )
    .await;
    assert_eq!(status, 401);

    // A family account is refused at every Fair road, in the
    // family sentence.
    let (status, body) = call(
        &client,
        base,
        "POST",
        "/api/v1/market/storage/offers",
        Some(&kiddo),
        Some(json!({"gib_offered": 10.0, "price": "$1", "trickle_gib_day": 1.0, "min_months": 1})),
    )
    .await;
    assert_eq!(status, 403);
    assert!(
        body["error"]
            .as_str()
            .unwrap_or("")
            .contains("family version has no storage market"),
        "family sentence missing: {body}"
    );

    // Ada publishes an offer — the price is free-form and
    // stands exactly as written.
    let (status, offer) = call(
        &client,
        base,
        "POST",
        "/api/v1/market/storage/offers",
        Some(&ada),
        Some(json!({"gib_offered": 100.0, "price": "a song and $7.25", "trickle_gib_day": 2.0, "min_months": 1})),
    )
    .await;
    assert_eq!(status, 200, "offer: {offer}");
    assert_eq!(offer["price"], "a song and $7.25");
    assert_eq!(offer["gib_free"], 100.0);
    assert_eq!(offer["holding"]["proofs_answered"], 0);

    // The board shows it to bob, chronological, counts attached.
    let (status, board) = call(
        &client,
        base,
        "GET",
        "/api/v1/market/storage/offers",
        Some(&bob),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(board["offers"].as_array().map(|a| a.len()), Some(1));
    assert_eq!(board["offers"][0]["member"], "ada");

    // Bob proposes; ada accepts; the contract stands active
    // at the offer's price, as written.
    let (status, contract) = call(
        &client,
        base,
        "POST",
        "/api/v1/market/storage/contracts",
        Some(&bob),
        Some(json!({"holder": "ada", "gib": 5.0, "months": 3, "trickle_gib_day": 1.0})),
    )
    .await;
    assert_eq!(status, 200, "propose: {contract}");
    assert_eq!(contract["state"], "proposed");
    assert_eq!(contract["price"], "a song and $7.25");
    let contract_id = contract["id"].as_str().expect("contract id").to_string();

    let (status, accepted) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/market/storage/contracts/{contract_id}/accept"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200, "accept: {accepted}");
    assert_eq!(accepted["state"], "active");

    // The board's free space drops by the standing contract.
    let (_, board) = call(
        &client,
        base,
        "GET",
        "/api/v1/market/storage/offers",
        Some(&bob),
        None,
    )
    .await;
    assert_eq!(board["offers"][0]["gib_free"], 95.0);

    // Bob registers his envelope index — hashes only.
    let chunk = b"bob-sealed-chunk".to_vec();
    let chunk_hash = sha256_hex(&chunk);
    let (status, registered) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/market/storage/contracts/{contract_id}/envelope"),
        Some(&bob),
        Some(json!({"envelope_id": "bob-pkg-1", "chunk_hashes": [chunk_hash]})),
    )
    .await;
    assert_eq!(status, 200, "envelope: {registered}");
    assert_eq!(registered["envelope_id"], "bob-pkg-1");
    assert_eq!(registered["envelope_chunks"], 1);

    // A month settles: the FACT is recorded — amount as
    // written, the payment hash, the proof rate. No money
    // moves through this record.
    let (status, settled) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/market/storage/contracts/{contract_id}/settle"),
        Some(&bob),
        Some(json!({"amount": "$21.75 for the season", "payment_hash": "receipt-hash-1"})),
    )
    .await;
    assert_eq!(status, 200, "settle: {settled}");
    assert_eq!(
        settled["settled_months"].as_array().map(|a| a.len()),
        Some(1)
    );
    assert_eq!(
        settled["settled_months"][0]["amount"],
        "$21.75 for the season"
    );
    assert_eq!(
        settled["settled_months"][0]["payment_hash"],
        "receipt-hash-1"
    );

    // The settlement stands in the Ledger face's reading for
    // both parties (additively, beside the invoice piles).
    let (status, face) = call(&client, base, "GET", "/api/v1/ledger", Some(&ada), None).await;
    assert_eq!(status, 200, "ledger face: {face}");
    let settlements = face["market_settlements"]
        .as_array()
        .expect("market settlements ride the Ledger face");
    assert_eq!(settlements.len(), 1);
    assert_eq!(settlements[0]["contract_id"], contract_id);
    assert_eq!(settlements[0]["payment_hash"], "receipt-hash-1");

    // Mine shows both sides, with proof rates.
    let (status, mine) = call(
        &client,
        base,
        "GET",
        "/api/v1/market/storage/contracts/mine",
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(mine["contracts"].as_array().map(|a| a.len()), Some(1));
    assert_eq!(mine["contracts"][0]["proof_rate"], 1.0);

    // A second proposal, declined: closed, marked declined.
    let (status, second) = call(
        &client,
        base,
        "POST",
        "/api/v1/market/storage/contracts",
        Some(&bob),
        Some(json!({"holder": "ada", "gib": 5.0, "months": 3, "trickle_gib_day": 1.0})),
    )
    .await;
    assert_eq!(status, 200);
    let second_id = second["id"].as_str().expect("second id").to_string();
    let (status, declined) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/market/storage/contracts/{second_id}/decline"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200, "decline: {declined}");
    assert_eq!(declined["state"], "closed");
    assert_eq!(declined["declined"], true);

    // Ada takes her offer down.
    let (status, removed) = call(
        &client,
        base,
        "DELETE",
        "/api/v1/market/storage/offers/mine",
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200, "remove: {removed}");
    let (_, board) = call(
        &client,
        base,
        "GET",
        "/api/v1/market/storage/offers",
        Some(&bob),
        None,
    )
    .await;
    assert_eq!(board["offers"].as_array().map(|a| a.len()), Some(0));
}

/// The challenge, end to end between two throwaway holder
/// state dirs: chunks cross through the backup holder
/// service's market intake, the challenge is answered with a
/// hash only and verifies against the buyer's own copy, the
/// contract quota refuses at its own ceiling while the gift
/// shelf stands unaffected, and a tampered chunk fails.
#[tokio::test]
async fn market_challenge_end_to_end_between_holders() {
    let holder_dir = TempDir::new().expect("holder tempdir");
    let buyer_dir = TempDir::new().expect("buyer tempdir");
    let holder = holder_dir.path();
    let buyer = buyer_dir.path();

    // The holder pairs the buyer and sets the contract quota:
    // 40 bytes only — the second chunk will not fit.
    let token = member_backup::pair_member(Some(holder), "bob").expect("pair");
    let contract = "contract-lab-1";
    member_backup::set_market_quota(Some(holder), contract, 40, false).expect("quota");

    // The holder service stands up on its own port.
    let port = free_port().await;
    let config = json!({
        "backup_holder_enabled": true,
        "backup_holder_port": port,
        "backup_quota_bytes_per_member": 20 * 1024 * 1024 * 1024u64,
    });
    std::fs::write(holder.join("core.json"), config.to_string()).expect("holder config");
    let holder_state = holder.to_path_buf();
    std::thread::spawn(move || {
        let _ = member_backup::serve_holder(Some(&holder_state));
    });
    let address = format!("http://127.0.0.1:{port}");
    // Wait for the listener.
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        if std::net::TcpStream::connect(format!("127.0.0.1:{port}")).is_ok() {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "holder never woke");
        std::thread::sleep(Duration::from_millis(100));
    }

    // The buyer's chunks cross through the market destination
    // (contract id attached), over the gift client's own road.
    let chunk_a = vec![7u8; 24];
    let chunk_b = vec![9u8; 24];
    let status =
        member_backup::send_market_chunk(&address, &token, contract, &chunk_a).expect("send a");
    assert_eq!(status, 201);
    // 24 + 24 > the contract's 40-byte quota: refused at the
    // CONTRACT quota…
    let status =
        member_backup::send_market_chunk(&address, &token, contract, &chunk_b).expect("send b");
    assert_eq!(status, 413);
    // …while the gift shelf stands unaffected: nothing landed
    // in held-backups, and the gift usage is zero.
    assert!(
        !holder
            .join("held-backups")
            .join("bob")
            .join("chunks")
            .exists()
    );
    let held = member_backup::list_held(Some(holder)).expect("list held");
    assert!(held.iter().all(|(_, _, bytes)| *bytes == 0));
    assert_eq!(member_backup::market_held_usage(Some(holder), contract), 24);
    // A market write can never land in the gift namespace.
    assert!(
        holder
            .join("held-market")
            .join(contract)
            .join("chunks")
            .join(sha256_hex(&chunk_a))
            .exists()
    );

    // The challenge: the holder answers ONLY the hash, and it
    // verifies against the buyer's own copy of the chunk.
    let answer = member_backup::market_challenge(&address, &token, contract, 0, "nonce-lab")
        .expect("challenge")
        .expect("an answer");
    let expected = macksie_core::market::proof_hash(&chunk_a, "nonce-lab");
    assert_eq!(answer, expected);

    // A wrong pairing token is refused by the same machinery
    // the gift roads use.
    assert!(
        member_backup::market_challenge(&address, "WRONGTOKEN", contract, 0, "n").is_err()
            || member_backup::market_challenge(&address, "WRONGTOKEN", contract, 0, "n")
                .expect("call")
                .is_none()
    );

    // Tamper with the held chunk on disk: the answer no
    // longer matches the buyer's copy — the proof fails.
    let chunk_path = holder
        .join("held-market")
        .join(contract)
        .join("chunks")
        .join(sha256_hex(&chunk_a));
    std::fs::write(&chunk_path, vec![3u8; 24]).expect("tamper");
    let answer = member_backup::market_challenge(&address, &token, contract, 0, "nonce-lab")
        .expect("challenge after tamper")
        .expect("an answer");
    assert_ne!(answer, expected);

    let _ = buyer;
}
