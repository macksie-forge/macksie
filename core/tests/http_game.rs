//! THE FIELD over HTTP (GPS-GAME.md; completion item (d)): a
//! real Core, four lab members — knight (founder), dame (his
//! invitee), mabel (outside every circle), and a family-marked
//! kid — and the game's law proven on the wire: family accounts
//! refused everywhere, the Sentry flag gating the place-games,
//! a stone planted, hidden, and opened only within 33 paces,
//! a rendezvous asked, answered, walked, and wiped, and a
//! Bloom that stays dark at two tokens and flowers at three.
//! Lab accounts only; the production state is never touched —
//! the whole road runs in a tempdir.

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

fn seed_standalone(dir: &Path, name: &str, family: bool, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    if family {
        store.set_family(name, true, now).expect("mark family");
    }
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

const HOME: (f64, f64) = (30.7626, -86.5709);

fn token_hex(n: u64) -> String {
    format!("{n:064x}")
}

// ----- the test -----

#[tokio::test]
async fn the_field_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();

    // Seeding happens before boot: this Core build reads the
    // accounts file at load (the standing lab rule).
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let mabel = seed_standalone(dir.path(), "mabel", false, now);
    let kid = seed_standalone(dir.path(), "kid", true, now);

    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = core.url.as_str();

    // Tokenless: the member roads refuse; the anonymous Bloom
    // road answers but refuses a malformed offering in words.
    let (status, _) = call(&client, base, "GET", "/api/v1/game/mine", None, None).await;
    assert_eq!(status, 401);
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/game/bloom",
        None,
        Some(json!({ "cell": [30762, -86571], "token": "nope" })),
    )
    .await;
    assert_eq!(status, 400);

    // The family mark closes every member road.
    for (method, path, body) in [
        ("GET", "/api/v1/game/mine", None),
        ("GET", "/api/v1/game/rendezvous", None),
        (
            "POST",
            "/api/v1/game/stones",
            Some(
                json!({ "kind": "time", "note": "an hour", "lat": HOME.0, "lon": HOME.1, "accuracy_m": 8.0, "dwell_seconds": 200 }),
            ),
        ),
        (
            "POST",
            "/api/v1/game/rendezvous/ask",
            Some(json!({ "to": "knight" })),
        ),
    ] {
        let (status, body_out) = call(&client, base, method, path, Some(&kid), body).await;
        assert_eq!(
            status, 403,
            "family road {path} answered {status}: {body_out}"
        );
    }

    // The Sentry flag gates the place-games: knight has not
    // opted in, so planting refuses even with a good dwell.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/game/stones",
        Some(&knight),
        Some(json!({ "kind": "time", "note": "an hour of my hands", "lat": HOME.0, "lon": HOME.1, "accuracy_m": 8.0, "dwell_seconds": 200 })),
    )
    .await;
    assert_eq!(status, 403, "planting while sharing is off must refuse");

    // Both founders-to-be opt in.
    for token in [&knight, &dame] {
        let (status, _) = call(
            &client,
            base,
            "POST",
            "/api/v1/location/share",
            Some(token),
            Some(json!({ "on": true })),
        )
        .await;
        assert_eq!(status, 200);
    }

    // A short dwell is refused in words; a true stand plants.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/game/stones",
        Some(&knight),
        Some(json!({ "kind": "time", "note": "an hour of my hands", "lat": HOME.0, "lon": HOME.1, "accuracy_m": 8.0, "dwell_seconds": 60 })),
    )
    .await;
    assert_eq!(status, 400);
    let (status, planted) = call(
        &client,
        base,
        "POST",
        "/api/v1/game/stones",
        Some(&knight),
        Some(json!({ "kind": "time", "note": "an hour of my hands", "lat": HOME.0, "lon": HOME.1, "accuracy_m": 8.0, "dwell_seconds": 200 })),
    )
    .await;
    assert_eq!(status, 200, "plant answered {planted}");
    let stone_id = planted["stone"]["id"]
        .as_str()
        .expect("stone id")
        .to_string();

    // The near map shows the stone to another member — kind
    // and distance, never the note, never the planter.
    let (status, near) = call(
        &client,
        base,
        "GET",
        &format!(
            "/api/v1/game/stones?lat={}&lon={}&radius_m=1000",
            HOME.0, HOME.1
        ),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(near["stones"].as_array().expect("stones").len(), 1);
    let near_text = near.to_string();
    assert!(
        !near_text.contains("an hour of my hands"),
        "note leaked: {near_text}"
    );
    assert!(!near_text.contains("knight"), "planter leaked: {near_text}");

    // Too far refuses; within 33 paces the gift passes, signed.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/game/stones/open",
        Some(&dame),
        Some(json!({ "id": stone_id, "lat": HOME.0 + 0.0005, "lon": HOME.1, "accuracy_m": 8.0 })),
    )
    .await;
    assert_eq!(status, 400, "opening from ~55 m must refuse");
    let (status, opened) = call(
        &client,
        base,
        "POST",
        "/api/v1/game/stones/open",
        Some(&dame),
        Some(json!({ "id": stone_id, "lat": HOME.0 + 0.0002, "lon": HOME.1, "accuracy_m": 8.0 })),
    )
    .await;
    assert_eq!(status, 200, "open answered {opened}");
    assert_eq!(opened["gift"]["planter"], "knight");
    assert_eq!(opened["gift"]["note"], "an hour of my hands");
    assert!(
        opened["gift"]["lat"].is_null(),
        "the taken stone keeps no spot"
    );

    // The planter's own view names the opener; the pouch is full.
    let (status, mine) = call(
        &client,
        base,
        "GET",
        "/api/v1/game/mine",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(mine["pouch"], 3);
    assert_eq!(mine["planted"][0]["opened_by"], "dame");
    assert!(
        mine["partners"]
            .as_array()
            .expect("partners")
            .iter()
            .any(|name| name == "dame"),
        "the invitee stands among the partners: {mine}"
    );

    // The Rendezvous: a stranger to the circle cannot be asked.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/game/rendezvous/ask",
        Some(&knight),
        Some(json!({ "to": "mabel" })),
    )
    .await;
    assert_eq!(status, 400, "asking outside the circle must refuse");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/game/rendezvous/ask",
        Some(&knight),
        Some(json!({ "to": "kid" })),
    )
    .await;
    assert_eq!(status, 403, "asking a family account must refuse");

    // Knight asks dame; dame sees it, answers YES.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/game/rendezvous/ask",
        Some(&knight),
        Some(json!({ "to": "dame" })),
    )
    .await;
    assert_eq!(status, 200);
    let (_, view) = call(
        &client,
        base,
        "GET",
        "/api/v1/game/rendezvous",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(view["rendezvous"]["standing"], "asked_in");
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/game/rendezvous/answer",
        Some(&dame),
        Some(json!({ "yes": true })),
    )
    .await;
    assert_eq!(status, 200);

    // Both step; the compass speaks in fog: ~500 m north is
    // "a good walk", 500, bearing ~0 — and no coordinates of
    // dame's ever cross to knight.
    for (token, lat) in [(&knight, HOME.0), (&dame, HOME.0 + 0.0045)] {
        let (status, _) = call(
            &client,
            base,
            "POST",
            "/api/v1/game/rendezvous/fix",
            Some(token),
            Some(json!({ "lat": lat, "lon": HOME.1, "accuracy_m": 8.0 })),
        )
        .await;
        assert_eq!(status, 200);
    }
    let (_, view) = call(
        &client,
        base,
        "GET",
        "/api/v1/game/rendezvous",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(view["rendezvous"]["standing"], "together");
    let compass = &view["rendezvous"]["compass"];
    assert_eq!(compass["band"], "a good walk");
    assert_eq!(compass["distance_m"], 500);
    let view_text = view.to_string();
    assert!(
        !view_text.contains("30.7671"),
        "the partner's position must never cross the wire: {view_text}"
    );

    // Dame leaves: the wipe is total, and knight learns it once.
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/game/rendezvous/leave",
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    let (_, view) = call(
        &client,
        base,
        "GET",
        "/api/v1/game/rendezvous",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(view["rendezvous"]["standing"], "none");
    assert_eq!(view["rendezvous"]["ended"], "left");
    let (_, view) = call(
        &client,
        base,
        "GET",
        "/api/v1/game/rendezvous",
        Some(&knight),
        None,
    )
    .await;
    assert!(
        view["rendezvous"]["ended"].is_null(),
        "the ended word is spoken once"
    );

    // The Bloom: two anonymous tokens stay dark; the third flowers.
    for n in [11u64, 22] {
        let (status, _) = call(
            &client,
            base,
            "POST",
            "/api/v1/game/bloom",
            None,
            Some(json!({ "cell": [30762, -86571], "token": token_hex(n) })),
        )
        .await;
        assert_eq!(status, 200);
    }
    let (_, bloom) = call(
        &client,
        base,
        "GET",
        &format!(
            "/api/v1/game/bloom?lat={}&lon={}&radius_m=1000",
            HOME.0, HOME.1
        ),
        Some(&mabel),
        None,
    )
    .await;
    assert_eq!(bloom["flowers"].as_array().expect("flowers").len(), 0);
    let (status, _) = call(
        &client,
        base,
        "POST",
        "/api/v1/game/bloom",
        None,
        Some(json!({ "cell": [30762, -86571], "token": token_hex(33) })),
    )
    .await;
    assert_eq!(status, 200);
    let (_, bloom) = call(
        &client,
        base,
        "GET",
        &format!(
            "/api/v1/game/bloom?lat={}&lon={}&radius_m=1000",
            HOME.0, HOME.1
        ),
        Some(&mabel),
        None,
    )
    .await;
    assert_eq!(bloom["flowers"].as_array().expect("flowers").len(), 1);
}
