//! THE ARRANGEMENT'S PER-DEVICE COPIES over HTTP (Modules
//! Plan Wave 3): one Core on the wire walking the device
//! roads — the shared read answering exactly as it always
//! has, a copy made for one desk, a pin changed in the copy
//! only, the three reads (this desk / no device / a second
//! desk) telling their three truths, the frame and family
//! refusals holding inside a copy, and the drop returning
//! the desk to the shared butterfly whole. Lab accounts
//! only; temp state only.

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

fn seed_founder(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    store.mark_founding(name, now).expect("mark founding");
    let code = store.issue_code(name, now).expect("issue code");
    activate(&store, name, &code, now)
}

fn seed_family(dir: &Path, inviter: &str, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    let invite = store
        .issue_invite(inviter, name, now)
        .expect("issue invite");
    let token = activate(&store, name, &invite.code, now);
    store.set_family(name, true, now).expect("mark family");
    token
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

#[tokio::test]
async fn device_copy_walk_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // No session, no arrangement: the device roads refuse
    // the anonymous, like every arrangement road.
    let (status, _) = call(
        &client,
        base,
        "GET",
        "/api/v1/arrangement?device=lab-desk",
        None,
        None,
    )
    .await;
    assert_eq!(status, 401);
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/arrangement/device",
        None,
        Some(json!({ "device": "lab-desk", "arrangement": { "version": 1, "spaces": {}, "devices": {} } })),
    )
    .await;
    assert_eq!(status, 401);

    // The shared arrangement: space 4 quiet, written whole
    // the Wave 1 way.
    let shared = json!({ "version": 1, "spaces": { "4": { "quiet": true } }, "devices": {} });
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/arrangement",
        Some(&knight),
        Some(json!({ "arrangement": shared })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");

    // Reading with no device key answers the shared truth in
    // exactly the old shape — no device words anywhere.
    let (status, read) = call(
        &client,
        base,
        "GET",
        "/api/v1/arrangement",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{read}");
    assert_eq!(read["arrangement"]["spaces"]["4"]["quiet"], true);
    assert!(
        read.get("shared").is_none(),
        "the old shape carries no shared key"
    );
    assert!(
        read.get("device").is_none(),
        "the old shape carries no device key"
    );

    // Reading with a device key before any copy stands: the
    // effective arrangement IS the shared one, and the copy
    // stands null.
    let (status, read) = call(
        &client,
        base,
        "GET",
        "/api/v1/arrangement?device=lab-desk",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{read}");
    assert_eq!(read["device"]["key"], "lab-desk");
    assert_eq!(read["device"]["copy"], Value::Null);
    assert_eq!(read["arrangement"]["spaces"]["4"]["quiet"], true);
    assert_eq!(read["shared"]["spaces"]["4"]["quiet"], true);

    // Make this desk's copy: an empty copy, starting from
    // the shared state.
    let (status, made) = call(
        &client,
        base,
        "POST",
        "/api/v1/arrangement/device",
        Some(&knight),
        Some(json!({ "device": "lab-desk", "arrangement": { "version": 1, "spaces": {}, "devices": {} } })),
    )
    .await;
    assert_eq!(status, 200, "{made}");
    assert_eq!(
        made["device"]["copy"]["spaces"],
        json!({}),
        "a fresh copy records no differences"
    );
    assert_eq!(
        made["arrangement"]["spaces"]["4"]["quiet"], true,
        "the desk still sees the shared butterfly"
    );

    // Change a pin in the copy only: space 9 pinned on this
    // desk. The shared arrangement does not move.
    let (status, saved) = call(
        &client,
        base,
        "POST",
        "/api/v1/arrangement/device",
        Some(&knight),
        Some(json!({ "device": "lab-desk", "arrangement": { "version": 1, "spaces": { "9": { "pinned": true } }, "devices": {} } })),
    )
    .await;
    assert_eq!(status, 200, "{saved}");
    assert_eq!(saved["device"]["copy"]["spaces"]["9"]["pinned"], true);
    assert_eq!(saved["arrangement"]["spaces"]["9"]["pinned"], true);
    assert_eq!(
        saved["arrangement"]["spaces"]["4"]["quiet"], true,
        "shared entries stand under the copy"
    );
    assert!(
        saved["shared"]["spaces"].get("9").is_none(),
        "the shared truth never moved"
    );

    // The three reads tell their three truths.
    let (status, desk) = call(
        &client,
        base,
        "GET",
        "/api/v1/arrangement?device=lab-desk",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{desk}");
    assert_eq!(
        desk["arrangement"]["spaces"]["9"]["pinned"], true,
        "this desk reads its copy"
    );
    let (status, plain) = call(
        &client,
        base,
        "GET",
        "/api/v1/arrangement",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{plain}");
    assert!(
        plain["arrangement"]["spaces"].get("9").is_none(),
        "no device key reads the shared truth"
    );
    let (status, phone) = call(
        &client,
        base,
        "GET",
        "/api/v1/arrangement?device=lab-phone",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{phone}");
    assert_eq!(phone["device"]["copy"], Value::Null);
    assert!(
        phone["arrangement"]["spaces"].get("9").is_none(),
        "a second desk reads the shared truth"
    );

    // The copy rests in arrangements.json in the state dir —
    // the very file the member backup's recursive walk of
    // that dir carries sealed with the rest of the member's
    // world, so a copy survives a backup round-trip by the
    // same road the shared arrangement does.
    let on_disk = macksie_core::state_seal::read_to_string(dir.path().join("arrangements.json"))
        .expect("arrangements file");
    assert!(on_disk.contains("lab-desk"), "{on_disk}");
    assert!(on_disk.contains("pinned"), "{on_disk}");

    // Drop the copy: the desk follows the shared butterfly
    // again, whole.
    let (status, dropped) = call(
        &client,
        base,
        "POST",
        "/api/v1/arrangement/device/drop",
        Some(&knight),
        Some(json!({ "device": "lab-desk" })),
    )
    .await;
    assert_eq!(status, 200, "{dropped}");
    assert_eq!(dropped["device"]["copy"], Value::Null);
    let (status, desk) = call(
        &client,
        base,
        "GET",
        "/api/v1/arrangement?device=lab-desk",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{desk}");
    assert_eq!(desk["device"]["copy"], Value::Null);
    assert!(
        desk["arrangement"]["spaces"].get("9").is_none(),
        "the shared truth again"
    );
    assert_eq!(desk["arrangement"]["spaces"]["4"]["quiet"], true);
}

#[tokio::test]
async fn device_copy_refusals_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let kiddo = seed_family(dir.path(), "knight", "kiddo", now);
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // Space 22 inside a copy: refused whole, in the frame's
    // own sentence, and nothing stands afterwards.
    let (status, refusal) = call(
        &client,
        base,
        "POST",
        "/api/v1/arrangement/device",
        Some(&knight),
        Some(json!({ "device": "lab-desk", "arrangement": { "version": 1, "spaces": { "22": { "quiet": true } }, "devices": {} } })),
    )
    .await;
    assert_eq!(status, 400, "{refusal}");
    assert!(
        refusal["error"]
            .as_str()
            .expect("error words")
            .contains("Space 22 is never arranged"),
        "{refusal}"
    );
    let (status, read) = call(
        &client,
        base,
        "GET",
        "/api/v1/arrangement?device=lab-desk",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{read}");
    assert_eq!(
        read["device"]["copy"],
        Value::Null,
        "a refused copy leaves nothing standing"
    );

    // A nameless device: refused in the device sentence, at
    // the write and at the read alike.
    for (method, path, body) in [
        (
            "POST",
            "/api/v1/arrangement/device",
            Some(
                json!({ "device": "  ", "arrangement": { "version": 1, "spaces": {}, "devices": {} } }),
            ),
        ),
        ("GET", "/api/v1/arrangement?device=%20%20", None),
    ] {
        let (status, refusal) = call(&client, base, method, path, Some(&knight), body).await;
        assert_eq!(status, 400, "{method} {path}: {refusal}");
        assert_eq!(
            refusal["error"],
            "A per-device copy needs a plain device name. Nothing was saved."
        );
    }

    // A family member's own device writes are refused in
    // the family sentence, at the save and at the drop —
    // a child's copies are the parent's hand, like a
    // child's arrangement.
    for (path, body) in [
        (
            "/api/v1/arrangement/device",
            json!({ "device": "lab-desk", "arrangement": { "version": 1, "spaces": { "9": { "pinned": true } }, "devices": {} } }),
        ),
        (
            "/api/v1/arrangement/device/drop",
            json!({ "device": "lab-desk" }),
        ),
    ] {
        let (status, refusal) = call(&client, base, "POST", path, Some(&kiddo), Some(body)).await;
        assert_eq!(status, 403, "{path}: {refusal}");
        assert_eq!(
            refusal["error"],
            "A family member's butterfly is arranged by their parent. The family version keeps every kit."
        );
    }
    // But a family member may still READ with a device key —
    // reading their butterfly was never the refusal.
    let (status, read) = call(
        &client,
        base,
        "GET",
        "/api/v1/arrangement?device=lab-desk",
        Some(&kiddo),
        None,
    )
    .await;
    assert_eq!(status, 200, "{read}");
    assert_eq!(read["device"]["copy"], Value::Null);
}
