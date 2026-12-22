//! LOCATION SHARING over HTTP (founder's order 2026-11-29): a
//! real Core, three members — knight, his invitee dame, and
//! mabel, who stands outside the circle — and the consent law
//! proven on the wire: nothing is kept while sharing is off,
//! off wipes what was kept, and a position is visible to
//! exactly the invite circle, in both directions, and to
//! nobody else. The production state is never touched; the
//! whole road runs in a tempdir.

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

// ----- boot -----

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
    // Wait until the door answers.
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

/// A founding member through the real door machinery.
fn seed_founder(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    store.mark_founding(name, now).expect("mark founding");
    let code = store.issue_code(name, now).expect("issue code");
    activate(&store, name, &code, now)
}

/// A standalone member — no inviter, no invitees: outside
/// everybody's circle.
fn seed_standalone(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    let code = store.issue_code(name, now).expect("issue code");
    activate(&store, name, &code, now)
}

/// A member carried in by `inviter`'s invite — the founding
/// pair's shape (knight → dame).
fn seed_invitee(dir: &Path, inviter: &str, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    let invite = store
        .issue_invite(inviter, name, now)
        .expect("issue invite");
    activate(&store, name, &invite.code, now)
}

// ----- small wire helpers -----

async fn share(client: &reqwest::Client, base: &str, token: &str, on: bool) -> (u16, Value) {
    let response = client
        .post(format!("{base}/api/v1/location/share"))
        .bearer_auth(token)
        .json(&json!({ "on": on }))
        .send()
        .await
        .expect("share request");
    let status = response.status().as_u16();
    let body: Value = response.json().await.expect("share json");
    (status, body)
}

async fn publish(client: &reqwest::Client, base: &str, token: &str, body: Value) -> (u16, Value) {
    let response = client
        .post(format!("{base}/api/v1/location/publish"))
        .bearer_auth(token)
        .json(&body)
        .send()
        .await
        .expect("publish request");
    let status = response.status().as_u16();
    let parsed: Value = response.json().await.expect("publish json");
    (status, parsed)
}

async fn circle(client: &reqwest::Client, base: &str, token: &str) -> Value {
    let response = client
        .get(format!("{base}/api/v1/location/circle"))
        .bearer_auth(token)
        .send()
        .await
        .expect("circle request");
    assert_eq!(response.status(), 200);
    response.json().await.expect("circle json")
}

async fn me(client: &reqwest::Client, base: &str, token: &str) -> Value {
    let response = client
        .get(format!("{base}/api/v1/location/me"))
        .bearer_auth(token)
        .send()
        .await
        .expect("me request");
    assert_eq!(response.status(), 200);
    response.json().await.expect("me json")
}

fn people_names(view: &Value) -> Vec<String> {
    view["people"]
        .as_array()
        .expect("people array")
        .iter()
        .map(|person| person["name"].as_str().expect("name").to_string())
        .collect()
}

// ----- the test -----

#[tokio::test]
async fn the_location_circle_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();

    // Seeding happens before boot: this Core build reads the
    // accounts snapshot at start (the standing lab rule).
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let mabel = seed_standalone(dir.path(), "mabel", now);

    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // No token, no road at all.
    let response = client
        .get(format!("{base}/api/v1/location/circle"))
        .send()
        .await
        .expect("request");
    assert_eq!(response.status(), 401);
    let response = client
        .post(format!("{base}/api/v1/location/share"))
        .json(&json!({ "on": true }))
        .send()
        .await
        .expect("request");
    assert_eq!(response.status(), 401);

    // Dame has never opted in: her position is refused, and
    // nothing is kept. Her /me says so plainly, and names her
    // circle — knight, her inviter.
    let (status, _) = publish(
        &client,
        base,
        &dame,
        json!({ "lat": 30.4419, "lon": -85.6823, "accuracy_m": 12.0, "at": now }),
    )
    .await;
    assert_eq!(status, 403, "publish while off must be refused");
    let view = me(&client, base, &dame).await;
    assert_eq!(view["sharing"], false);
    assert_eq!(view["position"], Value::Null);
    assert_eq!(view["visible_to"], json!(["knight"]));

    // She turns sharing on — her own hand — and publishes.
    let (status, body) = share(&client, base, &dame, true).await;
    assert_eq!(status, 200);
    assert_eq!(body["sharing"], true);
    let (status, _) = publish(
        &client,
        base,
        &dame,
        json!({ "lat": 30.4419, "lon": -85.6823, "accuracy_m": 12.0, "at": now }),
    )
    .await;
    assert_eq!(status, 200);

    // Knight sees her, with the fix as offered.
    let view = circle(&client, base, &knight).await;
    assert_eq!(people_names(&view), ["dame"]);
    let person = &view["people"][0];
    assert_eq!(person["lat"], 30.4419);
    assert_eq!(person["lon"], -85.6823);
    assert_eq!(person["accuracy_m"], 12.0);
    assert_eq!(person["at"], now);

    // Dame sees nobody yet: knight has not chosen to share.
    let view = circle(&client, base, &dame).await;
    assert_eq!(people_names(&view), Vec::<String>::new());

    // Knight shares too — the circle reads both ways.
    share(&client, base, &knight, true).await;
    let (status, _) = publish(
        &client,
        base,
        &knight,
        json!({ "lat": 30.5, "lon": -85.6, "accuracy_m": 20.0, "at": now }),
    )
    .await;
    assert_eq!(status, 200);
    let view = circle(&client, base, &dame).await;
    assert_eq!(people_names(&view), ["knight"]);

    // Mabel shares eagerly — and is visible to nobody here.
    // Outside the circle is outside, however loudly she offers.
    share(&client, base, &mabel, true).await;
    let (status, _) = publish(
        &client,
        base,
        &mabel,
        json!({ "lat": 31.25, "lon": -86.0, "accuracy_m": 8.0, "at": now }),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        people_names(&circle(&client, base, &knight).await),
        ["dame"]
    );
    assert_eq!(
        people_names(&circle(&client, base, &dame).await),
        ["knight"]
    );
    assert_eq!(
        people_names(&circle(&client, base, &mabel).await),
        Vec::<String>::new(),
        "mabel's circle is empty — she carried nobody in and was carried by nobody"
    );

    // Unbelievable offerings are refused with words.
    let (status, _) = publish(
        &client,
        base,
        &dame,
        json!({ "lat": 123.0, "lon": 0.0, "accuracy_m": 1.0, "at": now }),
    )
    .await;
    assert_eq!(status, 400);
    let (status, _) = publish(
        &client,
        base,
        &dame,
        json!({ "lat": 30.0, "lon": -85.0, "accuracy_m": 1.0, "at": now - 30 * 86_400 }),
    )
    .await;
    assert_eq!(status, 400, "a month-old fix is a story, not a position");

    // Dame turns sharing off. The wipe is total: knight's circle
    // empties, her own /me holds nothing, a new publish is
    // refused, and the coordinates are gone from the disk itself.
    let (status, body) = share(&client, base, &dame, false).await;
    assert_eq!(status, 200);
    assert_eq!(body["sharing"], false);
    assert_eq!(body["position"], Value::Null);
    assert_eq!(
        people_names(&circle(&client, base, &knight).await),
        Vec::<String>::new()
    );
    let (status, _) = publish(
        &client,
        base,
        &dame,
        json!({ "lat": 30.4419, "lon": -85.6823, "accuracy_m": 12.0, "at": now }),
    )
    .await;
    assert_eq!(status, 403);
    let text = macksie_core::state_seal::read_to_string(dir.path().join("locations.json"))
        .expect("locations file");
    assert!(
        !text.contains("30.4419"),
        "off means the server keeps nothing — the fix lingered in the file: {text}"
    );
    // The file is private: 0600, like every state file in the Keep.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.path().join("locations.json"))
            .expect("metadata")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "locations.json must be 0600");
    }

    // Back on is a clean slate — the old fix does not resurrect.
    share(&client, base, &dame, true).await;
    assert_eq!(
        people_names(&circle(&client, base, &knight).await),
        Vec::<String>::new()
    );
    let (status, _) = publish(
        &client,
        base,
        &dame,
        json!({ "lat": 30.9, "lon": -85.9, "accuracy_m": 15.0, "at": now }),
    )
    .await;
    assert_eq!(status, 200);
    let view = circle(&client, base, &knight).await;
    assert_eq!(people_names(&view), ["dame"]);
    assert_eq!(view["people"][0]["lat"], 30.9);
}
