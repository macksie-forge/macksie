//! FUNCTIONALITY WITHOUT LOGGING IN over HTTP: a real Core
//! on a tempdir, a device with no account, the troll road,
//! its limits, and the save that keeps everything. Lab keys
//! only.

use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use ring::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair},
};
use serde_json::{Value, json};
use std::{path::Path, time::Duration};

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

const WORD: &str = "a long enough passphrase";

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

#[tokio::test]
async fn a_troll_uses_the_rooms_saves_by_name_and_loses_nothing() {
    let dir = tempfile::tempdir().expect("tempdir");
    let core = spawn_core(dir.path()).await;

    let (status, troll) = walk_in(&core, KEY1_PKCS8, KEY1_SPKI).await;
    assert_eq!(status, 200, "{troll}");
    assert_eq!(troll["troll"], true);
    let token = troll["access_token"].as_str().expect("token").to_string();
    let key = troll["account_name"].as_str().expect("name").to_string();
    assert!(key.starts_with("troll:"));

    // Rooms of its own work, and hold what is put in them.
    let (status, made) = post(
        &core,
        "/api/v1/contacts",
        Some(&token),
        &[],
        json!({ "name": "Ada" }),
    )
    .await;
    assert_eq!(status, 200, "{made}");
    let (status, list) = post(
        &core,
        "/api/v1/planner/lists",
        Some(&token),
        &[],
        json!({ "name": "Chores", "kind": "list" }),
    )
    .await;
    assert_eq!(status, 200, "{list}");
    let (status, _) = post(
        &core,
        "/api/v1/accounts/tongue",
        Some(&token),
        &[],
        json!({ "tongue": "fr" }),
    )
    .await;
    assert_eq!(status, 200);
    let (_, contacts_before) = get(&core, "/api/v1/contacts", &token).await;
    let (_, lists_before) = get(&core, "/api/v1/planner/lists", &token).await;
    assert!(contacts_before.to_string().contains("Ada"));
    assert!(lists_before.to_string().contains("Chores"));

    // What a troll may not do is shut, in plain words.
    for path in [
        "/api/v1/talk",
        "/api/v1/table",
        "/api/v1/library",
        "/api/v1/mail",
        "/api/v1/accounts/family",
        "/api/v1/play/systems",
        "/api/v1/vault/shared-with-me",
        "/api/v1/wallet",
    ] {
        let (status, answer) = get(&core, path, &token).await;
        assert_eq!(status, 403, "{path}: {answer}");
        assert_eq!(
            answer["error"], "Save your account to open this room.",
            "{path}"
        );
    }
    let (status, answer) = post(
        &core,
        "/api/v1/accounts/invite",
        Some(&token),
        &[],
        json!({ "invitee": "pal" }),
    )
    .await;
    assert_eq!(status, 403, "{answer}");
    // Never a phone number.
    let (status, answer) = post(
        &core,
        "/api/v1/accounts/phone",
        Some(&token),
        &[],
        json!({ "number": "+15551234567" }),
    )
    .await;
    assert_eq!(status, 403, "{answer}");
    assert!(
        answer["error"]
            .as_str()
            .unwrap_or("")
            .starts_with("A phone number comes with a seat at the Round Table"),
        "{answer}"
    );

    // Save: a name and a password, nothing else.
    let (status, saved) = post(
        &core,
        "/api/v1/accounts/troll/save",
        Some(&token),
        &[],
        json!({ "name": "bramble", "password": WORD }),
    )
    .await;
    assert_eq!(status, 200, "{saved}");
    assert_eq!(saved["display_name"], "bramble");

    // The same session, and a fresh sign-in by name, see it all.
    let (_, contacts_after) = get(&core, "/api/v1/contacts", &token).await;
    let (_, lists_after) = get(&core, "/api/v1/planner/lists", &token).await;
    assert_eq!(contacts_after, contacts_before);
    assert_eq!(lists_after, lists_before);
    let (status, session) = post(
        &core,
        "/api/v1/accounts/login",
        None,
        &[],
        json!({ "username": "bramble", "password": WORD }),
    )
    .await;
    assert_eq!(status, 200, "{session}");
    assert_eq!(session["troll"], false);
    assert_eq!(session["account_name"], key.as_str());
    let fresh = session["access_token"].as_str().expect("token");
    let (_, me) = get(&core, "/api/v1/accounts/me", fresh).await;
    assert_eq!(me["display_name"], "bramble");
    assert_eq!(me["tongue"], "fr");
    assert_eq!(me["invites_left"], 0);
    assert_eq!(
        get(&core, "/api/v1/contacts", fresh).await.1,
        contacts_before
    );
    // Saved, the troll limits are lifted.
    let (status, _) = get(&core, "/api/v1/talk", fresh).await;
    assert_ne!(status, 403);
    // And the device key alone no longer opens it.
    let (status, answer) = walk_in(&core, KEY1_PKCS8, KEY1_SPKI).await;
    assert_eq!(status, 403, "{answer}");
}

#[tokio::test]
async fn a_request_carried_from_elsewhere_cannot_make_a_troll() {
    let dir = tempfile::tempdir().expect("tempdir");
    let core = spawn_core(dir.path()).await;
    for header in [
        "x-macksie-relayed",
        "x-forwarded-for",
        "cf-connecting-ip",
        "forwarded",
    ] {
        for path in ["/api/v1/accounts/troll/challenge", "/api/v1/accounts/troll"] {
            let body = json!({ "device_pubkey": KEY2_SPKI, "nonce": "AAAA", "signature": "AAAA" });
            let (status, answer) = post(&core, path, None, &[(header, "203.0.113.9")], body).await;
            assert_eq!(status, 403, "{header} {path}: {answer}");
        }
    }
}
