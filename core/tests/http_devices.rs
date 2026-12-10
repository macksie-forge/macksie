//! LOG IN ONCE over HTTP (completion item (g)): a real Core
//! and lab members walking the whole road on the wire —
//! activation, a TV's join request, the signed grant, the
//! poll that yields its session exactly once, revocation
//! killing its refresh — and the family walk beside it:
//! bring-in born linked, a second parent's link, a third
//! refused, graduation in two hands. Lab accounts only; the
//! whole road runs in tempdirs.

use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use macksie_core::accounts::{self, IssuedSession};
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

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

// Two lab device keypairs (throwaway, generated for this suite).
const KEY1_PKCS8: &str = "MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQg/H2+k0t1d9tmG8LocDQuHZWYmoDLElv2EwwPbiVH8lyhRANCAASkKYKVlAKKw0OR1wpBslgASon+JivFouppLqjf0IVAJjqFajuefGw0urLkPzJQXpxCiObmMuEz7nKI/F6FpdaL";
const KEY1_SPKI: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEpCmClZQCisNDkdcKQbJYAEqJ/iYrxaLqaS6o39CFQCY6hWo7nnxsNLqy5D8yUF6cQojm5jLhM+5yiPxehaXWiw==";
const KEY2_PKCS8: &str = "MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgMe7XgcEniYF2JoKSWCuK1gbcwB2qM6t53aLwxbiyiDChRANCAATvp1NpweWhrJO/hOl3W2btSrLK7QVhFSvN/nYGnQIIgUDe4spCqxnz0l85G1FR6r0e/VSZNBA6UFwmGKm/t1Si";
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

/// Seeds + activates a lab member before the Core boots (the
/// http_library pattern): the session rides key one.
fn seed_member(dir: &Path, name: &str, now: u64) -> IssuedSession {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed");
    let code = store.issue_code(name, now).expect("code");
    let ticket = store.begin_activation(name, &code, now).expect("ticket");
    store
        .complete_activation(
            &ticket,
            "correct horse battery",
            &format!("{name}@example.com"),
            KEY1_SPKI,
            None,
            now,
        )
        .expect("complete activation")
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

/// Refresh a session the way the app does: challenge, sign
/// the nonce with the device key, exchange.
async fn refresh(
    client: &reqwest::Client,
    base: &str,
    refresh_token: &str,
    pkcs8: &str,
) -> (u16, Value) {
    let (status, challenge) = call(
        client,
        base,
        "POST",
        "/api/v1/accounts/refresh/challenge",
        None,
        Some(json!({ "refresh_token": refresh_token })),
    )
    .await;
    if status != 200 {
        return (status, challenge);
    }
    let nonce = challenge["nonce"].as_str().expect("nonce").to_string();
    let nonce_bytes = URL_SAFE_NO_PAD.decode(&nonce).expect("nonce bytes");
    let signature = sign(pkcs8, &nonce_bytes);
    call(
        client,
        base,
        "POST",
        "/api/v1/accounts/refresh",
        None,
        Some(json!({
            "refresh_token": refresh_token,
            "nonce": nonce,
            "signature": signature,
        })),
    )
    .await
}

#[tokio::test]
async fn device_join_and_family_walk_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let dad = seed_member(dir.path(), "labdad", now);
    let mom = seed_member(dir.path(), "labmom", now);
    let third = seed_member(dir.path(), "labthird", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = core.url.as_str();
    let dad_token = dad.access_token.as_str();

    // Tokenless: the member roads refuse 401 (they are exempt
    // from the dashboard guard, so the 401 is the handlers'
    // own session check, both ways).
    for (method, path, body) in [
        ("GET", "/api/v1/accounts/devices", None),
        ("GET", "/api/v1/accounts/devices/pending", None),
        (
            "POST",
            "/api/v1/accounts/devices/revoke",
            Some(json!({ "device_id": "dev-x" })),
        ),
        ("GET", "/api/v1/accounts/family", None),
        (
            "POST",
            "/api/v1/accounts/family/bring-in",
            Some(json!({ "child_name": "x", "birth_year": 2020, "attestation": true })),
        ),
    ] {
        let (status, _) = call(&client, base, method, path, None, body).await;
        assert_eq!(status, 401, "tokenless {method} {path}");
    }

    // One device stands after activation, and the session rides it.
    let (status, devices) = call(
        &client,
        base,
        "GET",
        "/api/v1/accounts/devices",
        Some(dad_token),
        None,
    )
    .await;
    assert_eq!(status, 200, "devices: {devices}");
    let list = devices["devices"].as_array().expect("devices list");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["current"], true);
    assert_eq!(list[0]["added_by"], "activation");
    let first_device_id = list[0]["id"].as_str().expect("first id").to_string();

    // The TV asks to join — no session, a spoken code, ten minutes.
    let (status, join) = call(
        &client,
        base,
        "POST",
        "/api/v1/door/device-join",
        None,
        Some(json!({ "device_pubkey": KEY2_SPKI, "class": "tv", "name": "Lounge TV" })),
    )
    .await;
    assert_eq!(status, 200, "join create: {join}");
    let join_id = join["join_id"].as_str().expect("join id").to_string();
    let user_code = join["user_code"].as_str().expect("user code").to_string();
    let poll_secret = join["poll_secret"]
        .as_str()
        .expect("poll secret")
        .to_string();
    assert_eq!(user_code.len(), 8);

    // The bench shows the waiting device to the member — but
    // not its code: codes are spoken, and only founders see
    // them listed (phase 6). Dad approves by typing the code
    // the TV itself shows him.
    let (status, pending) = call(
        &client,
        base,
        "GET",
        "/api/v1/accounts/devices/pending",
        Some(dad_token),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let bench = pending["pending"].as_array().expect("bench");
    assert_eq!(bench.len(), 1);
    assert!(
        bench[0]["user_code"].is_null(),
        "a non-founder never sees a listed code: {bench:?}"
    );
    assert_eq!(bench[0]["class"], "tv");

    // The TV polls: still waiting.
    let (status, poll) = call(
        &client,
        base,
        "POST",
        "/api/v1/door/device-join/poll",
        None,
        Some(json!({ "join_id": join_id, "poll_secret": poll_secret })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(poll["status"], "pending");

    // A grant signed by the WRONG key (the joiner's own) refuses.
    let signed_bytes = format!("macksie-device-join-v1\n{join_id}\n{KEY2_SPKI}\n{user_code}");
    let wrong = sign(KEY2_PKCS8, signed_bytes.as_bytes());
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/devices/approve",
        Some(dad_token),
        Some(json!({ "user_code": user_code, "signature": wrong })),
    )
    .await;
    assert_eq!(status, 400, "wrong-key grant: {refusal}");

    // The real grant: dad's device key signs the join.
    let right = sign(KEY1_PKCS8, signed_bytes.as_bytes());
    let (status, granted) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/devices/approve",
        Some(dad_token),
        Some(json!({ "user_code": user_code, "signature": right })),
    )
    .await;
    assert_eq!(status, 200, "grant: {granted}");
    let tv_device_id = granted["device"]["id"].as_str().expect("tv id").to_string();
    assert_eq!(granted["device"]["added_by"], first_device_id);
    assert_eq!(granted["device"]["class"], "tv");

    // The poll yields the TV's session — exactly once.
    let (status, poll) = call(
        &client,
        base,
        "POST",
        "/api/v1/door/device-join/poll",
        None,
        Some(json!({ "join_id": join_id, "poll_secret": poll_secret })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(poll["status"], "approved");
    let tv_access = poll["access_token"]
        .as_str()
        .expect("tv access")
        .to_string();
    let tv_refresh = poll["refresh_token"]
        .as_str()
        .expect("tv refresh")
        .to_string();
    assert_eq!(poll["device_id"], tv_device_id);
    let (status, poll) = call(
        &client,
        base,
        "POST",
        "/api/v1/door/device-join/poll",
        None,
        Some(json!({ "join_id": join_id, "poll_secret": poll_secret })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(poll["status"], "approved");
    assert!(
        poll["access_token"].is_null(),
        "the session is delivered exactly once"
    );

    // /me on the new device.
    let (status, me) = call(
        &client,
        base,
        "GET",
        "/api/v1/accounts/me",
        Some(&tv_access),
        None,
    )
    .await;
    assert_eq!(status, 200, "tv /me: {me}");
    assert_eq!(me["account_name"], "labdad");

    // The TV refreshes with its own key.
    let (status, rotated) = refresh(&client, base, &tv_refresh, KEY2_PKCS8).await;
    assert_eq!(status, 200, "tv refresh: {rotated}");
    let tv_refresh = rotated["refresh_token"]
        .as_str()
        .expect("rotated refresh")
        .to_string();

    // Revoke the TV: its refresh dies in plain 401.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/devices/revoke",
        Some(dad_token),
        Some(json!({ "device_id": tv_device_id })),
    )
    .await;
    assert_eq!(status, 200);
    let (status, _) = refresh(&client, base, &tv_refresh, KEY2_PKCS8).await;
    assert_eq!(status, 401, "a revoked device's refresh answers 401");
    let (status, _) = call(
        &client,
        base,
        "GET",
        "/api/v1/accounts/me",
        Some(&tv_access),
        None,
    )
    .await;
    assert_eq!(status, 401, "a revoked device's access is dead too");

    // ---- The family walk ----
    // Without the attestation word, no child is born.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/family/bring-in",
        Some(dad_token),
        Some(json!({ "child_name": "labkid", "birth_year": 2019, "attestation": false })),
    )
    .await;
    assert_eq!(status, 400, "unattested bring-in: {refusal}");

    let (status, brought) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/family/bring-in",
        Some(dad_token),
        Some(json!({ "child_name": "labkid", "birth_year": 2019, "attestation": true })),
    )
    .await;
    assert_eq!(status, 200, "bring-in: {brought}");
    let kid_code = brought["code"].as_str().expect("kid code").to_string();

    // The child walks the door with their own code.
    let (status, begun) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/activate",
        None,
        Some(json!({ "username": "labkid", "code": kid_code })),
    )
    .await;
    assert_eq!(status, 200, "kid activate: {begun}");
    let ticket = begun["ticket"].as_str().expect("ticket").to_string();
    let (status, completed) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/activate/complete",
        None,
        Some(json!({
            "ticket": ticket,
            "password": "correct horse battery",
            "backup_email": "labkid@example.com",
            "device_pubkey": KEY1_SPKI,
        })),
    )
    .await;
    assert_eq!(status, 200, "kid complete: {completed}");
    let kid_token = completed["access_token"]
        .as_str()
        .expect("kid access")
        .to_string();

    // Dad sees the child; the child sees their own link.
    let (status, view) = call(
        &client,
        base,
        "GET",
        "/api/v1/accounts/family",
        Some(dad_token),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(view["children"].as_array().expect("children").len(), 1);
    assert_eq!(view["children"][0]["linked_parents"], json!(["labdad"]));
    let (status, view) = call(
        &client,
        base,
        "GET",
        "/api/v1/accounts/family",
        Some(&kid_token),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(view["own_link"]["birth_year"], 2019);

    // A kid is refused at a bond road.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/bond/ask",
        Some(&kid_token),
        Some(json!({ "to": "labdad" })),
    )
    .await;
    assert_eq!(status, 403, "a linked kid does not walk the bond road");

    // Mom appends her link; a third parent refuses.
    let mom_token = mom.access_token.as_str();
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/family/link",
        Some(mom_token),
        Some(json!({ "child": "labkid", "attestation": true })),
    )
    .await;
    assert_eq!(status, 200);
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/family/link",
        Some(third.access_token.as_str()),
        Some(json!({ "child": "labkid", "attestation": true })),
    )
    .await;
    assert_eq!(status, 400, "third parent: {refusal}");

    // Graduation in two hands.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/family/graduate",
        Some(dad_token),
        Some(json!({ "child": "labkid" })),
    )
    .await;
    assert_eq!(status, 200);
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/accounts/family/graduate/accept",
        Some(&kid_token),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let (status, view) = call(
        &client,
        base,
        "GET",
        "/api/v1/accounts/family",
        Some(&kid_token),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert!(
        view["own_link"].is_null(),
        "the link is gone after graduation"
    );
}

/// The website device face's CORS allowance, on the wire: a
/// face road called from https://macksie.com carries the grant
/// (on a refusal too, so the browser can read the Core's plain
/// words); any other origin — or none — gains nothing; a
/// preflight to a face road is answered 204 with the exact
/// allowance, and a preflight anywhere else is not intercepted.
#[tokio::test]
async fn website_face_cors_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let dad = seed_member(dir.path(), "labcors", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = core.url.as_str();
    let face = "https://macksie.com";

    let acao = |response: &reqwest::Response| {
        response
            .headers()
            .get("access-control-allow-origin")
            .and_then(|value| value.to_str().ok())
            .map(str::to_string)
    };

    // A refusal the browser must be able to read: tokenless /me
    // from the face origin answers 401 WITH the grant.
    let response = client
        .get(format!("{base}/api/v1/accounts/me"))
        .header("Origin", face)
        .send()
        .await
        .expect("me with face origin");
    assert_eq!(response.status().as_u16(), 401);
    assert_eq!(acao(&response).as_deref(), Some(face));
    let vary = response
        .headers()
        .get("vary")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_string();
    assert!(vary.contains("Origin"), "vary: {vary}");

    // The same road with the member's token: 200 WITH the grant.
    let response = client
        .get(format!("{base}/api/v1/accounts/me"))
        .header("Origin", face)
        .bearer_auth(dad.access_token.as_str())
        .send()
        .await
        .expect("me with token and face origin");
    assert_eq!(response.status().as_u16(), 200);
    assert_eq!(acao(&response).as_deref(), Some(face));

    // Another origin gains nothing, on the refusal or the 200.
    for origin in [
        "https://www.macksie.com",
        "http://macksie.com",
        "https://evil.example",
    ] {
        let response = client
            .get(format!("{base}/api/v1/accounts/me"))
            .header("Origin", origin)
            .send()
            .await
            .expect("me with other origin");
        assert_eq!(response.status().as_u16(), 401);
        assert!(acao(&response).is_none(), "origin {origin} gained a grant");
    }

    // No Origin header at all (the app, curl): untouched.
    let response = client
        .get(format!("{base}/api/v1/accounts/me"))
        .send()
        .await
        .expect("me without origin");
    assert_eq!(response.status().as_u16(), 401);
    assert!(acao(&response).is_none());

    // A preflight to a face road: 204 with the exact allowance.
    let response = client
        .request(
            reqwest::Method::OPTIONS,
            format!("{base}/api/v1/accounts/devices"),
        )
        .header("Origin", face)
        .header("Access-Control-Request-Method", "GET")
        .send()
        .await
        .expect("preflight to a face road");
    assert_eq!(response.status().as_u16(), 204);
    assert_eq!(acao(&response).as_deref(), Some(face));
    let header = |name: &str| {
        response
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string)
    };
    assert_eq!(
        header("access-control-allow-methods").as_deref(),
        Some("GET, POST")
    );
    assert_eq!(
        header("access-control-allow-headers").as_deref(),
        Some("authorization, content-type")
    );
    assert_eq!(header("access-control-max-age").as_deref(), Some("600"));

    // A preflight to a road outside the set is not intercepted
    // and gains no grant.
    let response = client
        .request(
            reqwest::Method::OPTIONS,
            format!("{base}/api/v1/accounts/family"),
        )
        .header("Origin", face)
        .header("Access-Control-Request-Method", "GET")
        .send()
        .await
        .expect("preflight to a non-face road");
    assert_ne!(response.status().as_u16(), 204);
    assert!(acao(&response).is_none());

    // A preflight from another origin is not intercepted either.
    let response = client
        .request(
            reqwest::Method::OPTIONS,
            format!("{base}/api/v1/accounts/devices"),
        )
        .header("Origin", "https://evil.example")
        .header("Access-Control-Request-Method", "GET")
        .send()
        .await
        .expect("preflight from another origin");
    assert_ne!(response.status().as_u16(), 204);
    assert!(acao(&response).is_none());
}
