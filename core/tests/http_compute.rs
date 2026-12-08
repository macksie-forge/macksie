//! THE FAIR, SLICE C1 (the Compute Market — TRANSCRIBE only)
//! over HTTP: one Core on the wire, two lab members — ada
//! sells compute, bob buys: offer (detected card) → sealed
//! refused in the plain sentence → job proposed → the input
//! crosses chunked into the job's scratch → accept → the
//! seller reads the assembled input back, hash-verified →
//! running → deliver (the Core hashes what it receives) →
//! the buyer reads the words, the seller reads the state →
//! confirm records the settlement into the Ledger face → a
//! second job disputed, its Table case standing on the job.
//! A family account is refused at every compute road.
//!
//! The transcription itself is proven in the lab proof, not
//! here: this wire test walks the roads with a small tape of
//! any content and asserts the state machine and the hash
//! plumbing. Lab accounts only; temp state only. No real
//! account is ever touched.

use macksie_core::accounts;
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

/// One raw chunk up the input road: the body is the chunk,
/// not JSON — the backup path's shape.
async fn call_raw(
    client: &reqwest::Client,
    base: &str,
    path: &str,
    token: &str,
    body: Vec<u8>,
) -> (u16, Value) {
    let response = client
        .post(format!("{base}{path}"))
        .bearer_auth(token)
        .body(body)
        .send()
        .await
        .expect("raw request");
    let status = response.status().as_u16();
    let parsed: Value = response.json().await.unwrap_or(Value::Null);
    (status, parsed)
}

#[tokio::test]
async fn market_compute_over_http() {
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
        "/api/v1/market/compute/offers",
        None,
        None,
    )
    .await;
    assert_eq!(status, 401);

    // A family account is refused at the compute roads, in
    // the compute family sentence.
    let (status, body) = call(
        &client,
        base,
        "POST",
        "/api/v1/market/compute/offers",
        Some(&kiddo),
        Some(json!({"price": "$1"})),
    )
    .await;
    assert_eq!(status, 403);
    assert!(
        body["error"]
            .as_str()
            .unwrap_or("")
            .contains("family version has no compute market"),
        "family sentence missing: {body}"
    );

    // Ada publishes an offer. The request carries NO hardware
    // words — the card comes back DETECTED from this machine,
    // and the privacy truth rides the answer.
    let (status, offer) = call(
        &client,
        base,
        "POST",
        "/api/v1/market/compute/offers",
        Some(&ada),
        Some(json!({"price": "$2 a tape", "window_start_hour": 0, "window_end_hour": 0, "max_queue": 3})),
    )
    .await;
    assert_eq!(status, 200, "offer: {offer}");
    assert_eq!(offer["class"], "transcribe");
    assert_eq!(offer["price"], "$2 a tape");
    assert!(offer["hardware"]["cores"].as_u64().unwrap_or(0) >= 1);
    assert!(!offer["hardware"]["cpu"].as_str().unwrap_or("").is_empty());
    assert_eq!(offer["model"], macksie_core::market::TRANSCRIBE_MODEL);
    assert!(
        offer["words"]
            .as_str()
            .unwrap_or("")
            .contains("Compute sees its inputs"),
        "privacy truth missing: {offer}"
    );

    // The board shows it to bob.
    let (status, board) = call(
        &client,
        base,
        "GET",
        "/api/v1/market/compute/offers",
        Some(&bob),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(board["offers"].as_array().map(|a| a.len()), Some(1));
    assert_eq!(board["offers"][0]["member"], "ada");

    // A SEALED job is refused in the plain sentence (§1.4):
    // the market will not run what it cannot see.
    let tape = b"a small tape of somebody saying something".to_vec();
    let tape_hash = sha256_hex(&tape);
    let (status, body) = call(
        &client,
        base,
        "POST",
        "/api/v1/market/compute/jobs",
        Some(&bob),
        Some(json!({"seller": "ada", "privacy": "sealed", "input_hash": tape_hash, "input_bytes": tape.len(), "input_seconds": 3.0})),
    )
    .await;
    assert_eq!(status, 400, "sealed: {body}");
    assert!(
        body["error"]
            .as_str()
            .unwrap_or("")
            .contains("cannot run a sealed job"),
        "sealed sentence missing: {body}"
    );

    // A personal job proposes at the offer's price, as written.
    let (status, job) = call(
        &client,
        base,
        "POST",
        "/api/v1/market/compute/jobs",
        Some(&bob),
        Some(json!({"seller": "ada", "privacy": "personal", "input_hash": tape_hash, "input_bytes": tape.len(), "input_seconds": 3.0})),
    )
    .await;
    assert_eq!(status, 200, "propose: {job}");
    assert_eq!(job["state"], "proposed");
    assert_eq!(job["price"], "$2 a tape");
    let job_id = job["id"].as_str().expect("job id").to_string();

    // The input crosses chunked, two crossings, into the
    // job's scratch on this node.
    let (first, second) = tape.split_at(17);
    let (status, up) = call_raw(
        &client,
        base,
        &format!("/api/v1/market/compute/jobs/{job_id}/inputs"),
        &bob,
        first.to_vec(),
    )
    .await;
    assert_eq!(status, 200, "chunk 1: {up}");
    assert_eq!(up["chunks"], 1);
    let (status, up) = call_raw(
        &client,
        base,
        &format!("/api/v1/market/compute/jobs/{job_id}/inputs"),
        &bob,
        second.to_vec(),
    )
    .await;
    assert_eq!(status, 200, "chunk 2: {up}");
    assert_eq!(up["chunks"], 2);
    assert_eq!(up["bytes"], tape.len() as u64);

    // The buyer cannot read the input back — that road is the
    // seller's. Before acceptance the seller cannot either.
    let response = client
        .get(format!("{base}/api/v1/market/compute/jobs/{job_id}/input"))
        .bearer_auth(&bob)
        .send()
        .await
        .expect("buyer input read");
    assert_eq!(response.status().as_u16(), 404);
    let response = client
        .get(format!("{base}/api/v1/market/compute/jobs/{job_id}/input"))
        .bearer_auth(&ada)
        .send()
        .await
        .expect("early seller input read");
    assert_eq!(response.status().as_u16(), 400);

    // Ada accepts (window 0–0 sells all day).
    let (status, accepted) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/market/compute/jobs/{job_id}/accept"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200, "accept: {accepted}");
    assert_eq!(accepted["state"], "accepted");

    // Now the seller's runner reads the input back: assembled
    // and hash-verified by the Core — the bytes are the tape.
    let response = client
        .get(format!("{base}/api/v1/market/compute/jobs/{job_id}/input"))
        .bearer_auth(&ada)
        .send()
        .await
        .expect("seller input read");
    assert_eq!(response.status().as_u16(), 200);
    let crossed = response.bytes().await.expect("input bytes");
    assert_eq!(crossed.to_vec(), tape);

    // Running, then deliver. The Core hashes what it
    // receives — the hash is the Core's own.
    let (status, running) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/market/compute/jobs/{job_id}/running"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200, "running: {running}");
    let words = "somebody saying something, in words";
    let (status, done) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/market/compute/jobs/{job_id}/deliver"),
        Some(&ada),
        Some(json!({"text": words, "seconds_wall": 3.0, "seconds_cpu": 5.0, "input_seconds": 3.0, "model": ""})),
    )
    .await;
    assert_eq!(status, 200, "deliver: {done}");
    assert_eq!(done["state"], "done");
    assert_eq!(done["result"]["hash"], sha256_hex(words.as_bytes()));
    assert_eq!(done["metering"]["cpu_share"], 5.0 / 3.0);
    // The deliver road itself does not hand the seller the
    // text back.
    assert!(done["result"]["text"].is_null());

    // The BUYER reads the words; the SELLER reads the state,
    // the hash and the meter — not a second copy of the text.
    let (status, result) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/market/compute/jobs/{job_id}/result"),
        Some(&bob),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(result["result"]["text"], words);
    let (status, result) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/market/compute/jobs/{job_id}/result"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert!(result["result"]["text"].is_null());
    assert_eq!(result["result"]["hash"], sha256_hex(words.as_bytes()));

    // Bob confirms: the settlement FACT is recorded — amount
    // as written, payment hash — and stands in the Ledger
    // face's compute reading for the seller.
    let (status, confirmed) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/market/compute/jobs/{job_id}/confirm"),
        Some(&bob),
        Some(json!({"amount": "$2 as agreed", "payment_hash": "receipt-hash-c1"})),
    )
    .await;
    assert_eq!(status, 200, "confirm: {confirmed}");
    assert_eq!(confirmed["state"], "confirmed");
    let (status, face) = call(&client, base, "GET", "/api/v1/ledger", Some(&ada), None).await;
    assert_eq!(status, 200, "ledger face: {face}");
    let settlements = face["compute_settlements"]
        .as_array()
        .expect("compute settlements ride the Ledger face");
    assert_eq!(settlements.len(), 1);
    assert_eq!(settlements[0]["job_id"], job_id);
    assert_eq!(settlements[0]["payment_hash"], "receipt-hash-c1");

    // Mine shows both sides the one job.
    let (status, mine) = call(
        &client,
        base,
        "GET",
        "/api/v1/market/compute/jobs/mine",
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(mine["jobs"].as_array().map(|a| a.len()), Some(1));

    // A second job, declined by the seller.
    let (status, second) = call(
        &client,
        base,
        "POST",
        "/api/v1/market/compute/jobs",
        Some(&bob),
        Some(json!({"seller": "ada", "privacy": "open", "input_hash": tape_hash, "input_bytes": tape.len(), "input_seconds": 3.0})),
    )
    .await;
    assert_eq!(status, 200);
    let second_id = second["id"].as_str().expect("second id").to_string();
    let (status, declined) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/market/compute/jobs/{second_id}/decline"),
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200, "decline: {declined}");
    assert_eq!(declined["state"], "declined");

    // A third job runs to done and is DISPUTED: the dispute
    // stands on the job, the evidence packet rides it, and a
    // Table case stands — its id recorded back on the job.
    let (status, third) = call(
        &client,
        base,
        "POST",
        "/api/v1/market/compute/jobs",
        Some(&bob),
        Some(json!({"seller": "ada", "privacy": "personal", "input_hash": tape_hash, "input_bytes": tape.len(), "input_seconds": 3.0})),
    )
    .await;
    assert_eq!(status, 200);
    let third_id = third["id"].as_str().expect("third id").to_string();
    for (road, token, body) in [
        ("accept", &ada, None),
        ("running", &ada, None),
        (
            "deliver",
            &ada,
            Some(
                json!({"text": "words the buyer disputes", "seconds_wall": 2.0, "seconds_cpu": 2.0, "input_seconds": 3.0, "model": ""}),
            ),
        ),
    ] {
        let (status, answer) = call(
            &client,
            base,
            "POST",
            &format!("/api/v1/market/compute/jobs/{third_id}/{road}"),
            Some(token),
            body,
        )
        .await;
        assert_eq!(status, 200, "{road}: {answer}");
    }
    let (status, disputed) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/market/compute/jobs/{third_id}/dispute"),
        Some(&bob),
        Some(json!({"reason": "These are not the words on the tape."})),
    )
    .await;
    assert_eq!(status, 200, "dispute: {disputed}");
    assert_eq!(disputed["state"], "disputed");
    assert_eq!(disputed["dispute"]["by"], "bob");
    assert!(
        disputed["dispute"]["table_case_id"].as_u64().is_some(),
        "a Table case should stand for the dispute: {disputed}"
    );

    // Ada takes her offer down.
    let (status, removed) = call(
        &client,
        base,
        "DELETE",
        "/api/v1/market/compute/offers/mine",
        Some(&ada),
        None,
    )
    .await;
    assert_eq!(status, 200, "remove: {removed}");
    let (_, board) = call(
        &client,
        base,
        "GET",
        "/api/v1/market/compute/offers",
        Some(&bob),
        None,
    )
    .await;
    assert_eq!(board["offers"].as_array().map(|a| a.len()), Some(0));
}
