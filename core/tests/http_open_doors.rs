//! OPEN DOORS over HTTP (Lane G): the sign-up gate is off — an
//! unsaved troll reads every public room, and saving takes a name
//! and a password and nothing else — and the Round Table stays
//! invite-only: saving never grants knight/dame standing, a
//! moderation seat, stamp rights, the Daily Question, kind-keeping,
//! invites, or any founders' road. Public chatrooms read open
//! (signed out too); speaking still takes a saved account. Lab keys
//! and temp state only; no live account is touched.

use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use macksie_core::accounts;
use ring::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair},
};
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tempfile::TempDir;

// Two lab device keypairs (throwaway, generated for this suite).
const KEY1_PKCS8: &str = "MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQg/H2+k0t1d9tmG8LocDQuHZWYmoDLElv2EwwPbiVH8lyhRANCAASkKYKVlAKKw0OR1wpBslgASon+JivFouppLqjf0IVAJjqFajuefGw0urLkPzJQXpxCiObmMuEz7nKI/F6FpdaL";
const KEY1_SPKI: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEpCmClZQCisNDkdcKQbJYAEqJ/iYrxaLqaS6o39CFQCY6hWo7nnxsNLqy5D8yUF6cQojm5jLhM+5yiPxehaXWiw==";
const KEY2_SPKI: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAE76dTacHloayTv4Tpd1tm7Uqyyu0FYRUrzf52Bp0CCIFA3uLKQqsZ89JfORtRUeq9Hv1UmTQQOlBcJhipv7dUog==";

fn sign(pkcs8_b64: &str, message: &[u8]) -> String {
    let pkcs8 = STANDARD.decode(pkcs8_b64).expect("pkcs8");
    let rng = SystemRandom::new();
    let pair =
        EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &pkcs8, &rng).expect("keypair");
    let signature = pair.sign(&rng, message).expect("sign");
    URL_SAFE_NO_PAD.encode(signature.as_ref())
}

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

fn seed_member(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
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
    token: &str,
    body: Option<Value>,
) -> (u16, Value) {
    let mut request = match method {
        "GET" => client.get(format!("{base}{path}")),
        _ => client.post(format!("{base}{path}")),
    };
    request = request.bearer_auth(token);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    let value: Value = response.json().await.unwrap_or(Value::Null);
    (status, value)
}

/// Found the lab boards the way the door does: knight plants
/// three seeds for dame, dame answers them, and the completion
/// founds the gift boards with knight as their founder/host.
/// Returns the first board's topic id.
async fn found_board(client: &reqwest::Client, base: &str, knight: &str, dame: &str) -> String {
    let (status, planted) = call(
        client,
        base,
        "POST",
        "/api/v1/seeds/plant",
        knight,
        Some(json!({
            "invitee": "dame",
            "seeds": [
                {"gift": "time", "declaration": "My hours.", "question": "And yours?"},
                {"gift": "talent", "declaration": "My hands.", "question": "And yours?"},
                {"gift": "treasure", "declaration": "My shelf.", "question": "And yours?"}
            ]
        })),
    )
    .await;
    assert_eq!(status, 200, "{planted}");
    let (status, pending) = call(client, base, "GET", "/api/v1/seeds/pending", dame, None).await;
    assert_eq!(status, 200, "{pending}");
    let seeds = pending["seeds"].as_array().expect("seeds").clone();
    assert_eq!(seeds.len(), 3);
    for seed in &seeds {
        let seed_id = seed["seed_id"].as_str().expect("seed id");
        let (status, answered) = call(
            client,
            base,
            "POST",
            &format!("/api/v1/seeds/{seed_id}/answer"),
            dame,
            Some(json!({"kind": "text", "body": "Gladly."})),
        )
        .await;
        assert_eq!(status, 200, "{answered}");
    }
    let (status, boards) = call(client, base, "GET", "/api/v1/boards", knight, None).await;
    assert_eq!(status, 200, "{boards}");
    let boards = boards["boards"].as_array().expect("boards").clone();
    assert_eq!(boards.len(), 3, "{boards:?}");
    boards[0]["topic_id"]
        .as_str()
        .expect("topic id")
        .to_string()
}

async fn walk_in(core: &RunningCore, pkcs8: &str, spki: &str) -> (u16, Value) {
    let (status, challenge) = post(
        core,
        "/api/v1/accounts/troll/challenge",
        None,
        &[],
        json!({ "device_pubkey": spki }),
    )
    .await;
    if status != 200 {
        return (status, challenge);
    }
    let nonce = challenge["nonce"].as_str().expect("nonce");
    let bytes = URL_SAFE_NO_PAD.decode(nonce).expect("nonce bytes");
    post(
        core,
        "/api/v1/accounts/troll",
        None,
        &[],
        json!({ "device_pubkey": spki, "nonce": nonce, "signature": sign(pkcs8, &bytes) }),
    )
    .await
}

async fn post(
    core: &RunningCore,
    path: &str,
    token: Option<&str>,
    headers: &[(&str, &str)],
    body: Value,
) -> (u16, Value) {
    let mut request = reqwest::Client::new()
        .post(format!("{}{path}", core.url))
        .json(&body);
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

async fn get(core: &RunningCore, path: &str, token: &str) -> (u16, Value) {
    let response = reqwest::Client::new()
        .get(format!("{}{path}", core.url))
        .bearer_auth(token)
        .send()
        .await
        .expect("request");
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

const WORD: &str = "a long enough passphrase";

fn founding_knight(dir: &Path, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account("knight", now).expect("seed knight");
    let code = store.issue_code("knight", now).expect("code");
    let token = activate(&store, "knight", &code, now);
    store.mark_founding("knight", now).expect("mark founding");
    token
}

async fn anon_get(core: &RunningCore, path: &str) -> (u16, Value) {
    let response = reqwest::Client::new()
        .get(format!("{}{path}", core.url))
        .send()
        .await
        .expect("request");
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

fn not_shut(status: u16) -> bool {
    status != 401 && status != 403
}

#[tokio::test]
async fn public_rooms_read_open_to_a_stranger_and_an_unsaved_troll_and_speak_only_when_saved() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = founding_knight(dir.path(), now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let first = found_board(&client, base, &knight, &dame).await;
    let (_, boards) = call(&client, base, "GET", "/api/v1/boards", &knight, None).await;
    let second = boards["boards"][1]["topic_id"]
        .as_str()
        .expect("second")
        .to_string();

    // One public room with a line in it, one room for the invited only.
    let (s, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/rooms/{first}/open"),
        &knight,
        Some(json!({"door": "public"})),
    )
    .await;
    assert_eq!(s, 200);
    let (s, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/rooms/{first}/join"),
        &knight,
        Some(json!({})),
    )
    .await;
    assert_eq!(s, 200);
    let (s, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/rooms/{first}/posts"),
        &knight,
        Some(json!({"body": "Welcome in, whoever you are."})),
    )
    .await;
    assert_eq!(s, 200);
    let (s, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/rooms/{second}/open"),
        &knight,
        Some(json!({"door": "invited", "invited": ["dame"]})),
    )
    .await;
    assert_eq!(s, 200);

    // A stranger with no session at all: the public room, its lines
    // and a share link; the invited room is not shown, nor read.
    let (s, list) = anon_get(&core, "/api/v1/rooms").await;
    assert_eq!(s, 200, "{list}");
    let rooms = list["rooms"].as_array().expect("rooms");
    assert_eq!(rooms.len(), 1, "{list}");
    assert_eq!(rooms[0]["topic_id"], first.as_str());
    assert_eq!(rooms[0]["link"], format!("/rooms/{first}"));
    assert!(list["member"].is_null());
    let (s, room) = anon_get(&core, &format!("/api/v1/rooms/{first}")).await;
    assert_eq!(s, 200, "{room}");
    assert_eq!(room["messages"][0]["body"], "Welcome in, whoever you are.");
    // Who stands in the room shows only the name worn — no account key.
    assert!(room["presence"][0].get("member").is_none(), "{room}");
    let (s, _) = anon_get(&core, &format!("/api/v1/rooms/{second}")).await;
    assert_eq!(s, 403);
    // A stranger can read but not speak.
    let (s, _) = reqwest::Client::new()
        .post(format!("{base}/api/v1/rooms/{first}/posts"))
        .json(&json!({"body": "hi"}))
        .send()
        .await
        .map(|r| (r.status().as_u16(), ()))
        .expect("post");
    assert!(s == 401 || s == 403, "{s}");

    // An unsaved troll: reads the public rooms and public content...
    let (status, troll) = walk_in(&core, KEY1_PKCS8, KEY1_SPKI).await;
    assert_eq!(status, 200, "{troll}");
    let token = troll["access_token"].as_str().expect("token").to_string();
    let (s, list) = get(&core, "/api/v1/rooms", &token).await;
    assert_eq!(s, 200, "{list}");
    assert_eq!(list["rooms"].as_array().expect("rooms").len(), 1);
    let (s, room) = get(&core, &format!("/api/v1/rooms/{first}"), &token).await;
    assert_eq!(s, 200, "{room}");
    assert_eq!(
        get(&core, &format!("/api/v1/rooms/{second}"), &token)
            .await
            .0,
        403
    );
    for path in [
        "/api/v1/boards",
        "/api/v1/seeds/boards",
        "/api/v1/tally/home",
        "/api/v1/tally/daily",
        "/api/v1/proof/home",
        "/api/v1/proof/book",
        "/api/v1/library/plaza",
    ] {
        let (s, answer) = get(&core, path, &token).await;
        assert!(
            not_shut(s),
            "{path} must read open for a troll: {s} {answer}"
        );
    }
    let (s, board) = get(&core, &format!("/api/v1/boards/{first}"), &token).await;
    assert!(not_shut(s), "{s} {board}");
    // ...and nothing private opens with it.
    for path in [
        "/api/v1/talk",
        "/api/v1/table",
        "/api/v1/library",
        "/api/v1/vault/shared-with-me",
        "/api/v1/accounts/family",
        "/api/v1/wallet",
        "/api/v1/mail",
    ] {
        let (s, answer) = get(&core, path, &token).await;
        assert_eq!(s, 403, "{path}: {answer}");
    }
    // Speaking is shut until saved, in the same plain words as before.
    let (s, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/rooms/{first}/join"),
        &token,
        Some(json!({})),
    )
    .await;
    assert_eq!(s, 403, "{answer}");
    assert_eq!(answer["error"], "Save your account to open this room.");
    let (s, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/tally/polls",
        &token,
        Some(json!({"question": "x", "yes_no": true})),
    )
    .await;
    assert_eq!(s, 403);

    // Saved with a name and a password, it speaks in the public room
    // under the name it saved — not the troll mask.
    let (s, saved) = post(
        &core,
        "/api/v1/accounts/troll/save",
        Some(&token),
        &[],
        json!({"name": "bramble", "password": WORD}),
    )
    .await;
    assert_eq!(s, 200, "{saved}");
    let (s, joined) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/rooms/{first}/join"),
        &token,
        Some(json!({})),
    )
    .await;
    assert_eq!(s, 200, "{joined}");
    assert_eq!(joined["worn_name"], "bramble");
    let (s, said) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/rooms/{first}/posts"),
        &token,
        Some(json!({"body": "Hello from a new troll."})),
    )
    .await;
    assert_eq!(s, 200, "{said}");
    // The invited room is still the invited room.
    let (s, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/rooms/{second}/join"),
        &token,
        Some(json!({})),
    )
    .await;
    assert_eq!(s, 403);
}

#[tokio::test]
async fn saving_an_account_never_joins_the_roundtable() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = founding_knight(dir.path(), now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // A brand-new troll, saved with a name and a password only —
    // no invite, no pass file.
    let (status, troll) = walk_in(&core, KEY1_PKCS8, KEY1_SPKI).await;
    assert_eq!(status, 200, "{troll}");
    let token = troll["access_token"].as_str().expect("token").to_string();
    let (s, saved) = post(
        &core,
        "/api/v1/accounts/troll/save",
        Some(&token),
        &[],
        json!({"name": "bramble", "password": WORD}),
    )
    .await;
    assert_eq!(s, 200, "{saved}");
    let (_, session) = post(
        &core,
        "/api/v1/accounts/login",
        None,
        &[],
        json!({"username": "bramble", "password": WORD}),
    )
    .await;
    let fresh = session["access_token"].as_str().expect("token").to_string();

    // No invites to give, and invitations are refused.
    let (_, me) = get(&core, "/api/v1/accounts/me", &fresh).await;
    assert_eq!(me["invites_left"], 0, "{me}");
    let (s, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/invite",
        &fresh,
        Some(json!({"invitee": "pal"})),
    )
    .await;
    assert_ne!(s, 200, "a saved troll gave an invite: {answer}");

    // No moderation seat at the Round Table.
    let (s, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/seat",
        &fresh,
        Some(json!({"sit": true})),
    )
    .await;
    assert_eq!(s, 403, "{answer}");
    let (_, table) = call(&client, base, "GET", "/api/v1/table", &knight, None).await;
    assert!(
        !table.to_string().contains("troll:"),
        "a troll is seated: {table}"
    );
    // The invited still sit by choice, as ever.
    let (s, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/seat",
        &dame,
        Some(json!({"sit": true})),
    )
    .await;
    assert_eq!(s, 200, "{answer}");

    // No stamp rights, no Daily Question, no kind-keeping, no founders' roads.
    let (s, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/proof/claims/none/stamp",
        &fresh,
        Some(json!({"verdict": "true"})),
    )
    .await;
    assert_eq!(s, 403, "{answer}");
    assert!(
        answer["error"]
            .as_str()
            .unwrap_or("")
            .contains("Round Table"),
        "{answer}"
    );
    let (s, answer) = call(&client, base, "POST", "/api/v1/tally/daily", &fresh, Some(json!({"question": "Tea or coffee?", "kind": "pick_one", "choices": [{"label": "Tea"}, {"label": "Coffee"}]}))).await;
    assert_eq!(s, 403, "{answer}");
    let (s, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/teddy/keepers",
        &fresh,
        Some(json!({"member": "bramble", "grant": true})),
    )
    .await;
    assert_eq!(s, 403);
    for path in [
        "/api/v1/joining/waiting",
        "/api/v1/bank/accrual",
        "/api/v1/split/ledger",
    ] {
        let (s, answer) = call(&client, base, "GET", path, &fresh, None).await;
        assert_eq!(s, 403, "{path}: {answer}");
    }
    // The same roads do answer a real founder (so the refusals above
    // are the boundary, not a broken road).
    let (s, _) = call(&client, base, "GET", "/api/v1/bank/accrual", &knight, None).await;
    assert_ne!(s, 403);
    let (s, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/table/seat",
        &knight,
        Some(json!({"sit": true})),
    )
    .await;
    assert_eq!(s, 200);
}
