//! THE KIT WALL over HTTP (KIT-WALL.md §8, slice W1): one
//! Core on the wire walking the Wall roads — an empty wall
//! answered honestly, a published kit standing with its LABEL
//! (and without the LABEL's server-side android words), the
//! install/remove round-trip, the unknown-kit 404 sentence,
//! the family 403 sentence at every road — and the Kart board
//! road beside them: a fixture store passed through faithfully,
//! and the honest unlit sentence when no store stands. Kits are
//! published through the store API in-process, before the Core
//! starts, exactly as `forge publish` stands them. Lab accounts
//! only; temp state only.

use macksie_core::accounts;
use macksie_core::wall::{KitBinding, KitEntry, KitLabel, KitPermission, KitSource, WallStore};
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
    if let (Some(target), Some(source)) = (config.as_object_mut(), extra.as_object()) {
        for (key, value) in source {
            target.insert(key.clone(), value.clone());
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

fn seed_family(dir: &Path, inviter: &str, name: &str, now: u64) -> String {
    let token = seed_invitee(dir, inviter, name, now);
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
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

const EMPTY_HASH: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

#[tokio::test]
async fn empty_wall_and_family_refusals_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let kiddo = seed_family(dir.path(), "knight", "kiddo", now);
    let core = spawn_core(dir.path(), json!({})).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    // No session, no Wall: the roads refuse the anonymous.
    let (status, _) = call(&client, base, "GET", "/api/v1/wall", None, None).await;
    assert_eq!(status, 401);

    // The empty wall, answered honestly: no kits, nothing
    // installed, and the chain's empty hash standing.
    let (status, wall) = call(&client, base, "GET", "/api/v1/wall", Some(&knight), None).await;
    assert_eq!(status, 200, "{wall}");
    assert_eq!(wall["kits"].as_array().expect("kits").len(), 0);
    assert_eq!(wall["installed"].as_array().expect("installed").len(), 0);
    assert_eq!(wall["index_hash"], EMPTY_HASH);

    // The Kart board with no store configured: the unlit
    // sentence, at 200 — and a family member may still read it
    // (the board is a reading face; Play stands in the family
    // version).
    for token in [&knight, &kiddo] {
        let (status, board) =
            call(&client, base, "GET", "/api/v1/play/kart", Some(token), None).await;
        assert_eq!(status, 200, "{board}");
        assert_eq!(
            board["unlit"],
            "Kingdom Kart has no board on this node yet."
        );
    }

    // A family member is refused at all three Wall roads, GET
    // included, in the one sentence.
    for (method, path, body) in [
        ("GET", "/api/v1/wall", None),
        (
            "POST",
            "/api/v1/wall/install",
            Some(json!({ "kit": "road" })),
        ),
        (
            "POST",
            "/api/v1/wall/remove",
            Some(json!({ "kit": "road" })),
        ),
    ] {
        let (status, refusal) = call(&client, base, method, path, Some(&kiddo), body).await;
        assert_eq!(status, 403, "{method} {path}: {refusal}");
        assert_eq!(
            refusal["error"],
            "A family member cannot use the Wall. The family version keeps every kit."
        );
    }
}

fn road_kit() -> KitEntry {
    KitEntry {
        id: "road".to_string(),
        name: "THE ROAD".to_string(),
        one_word: "ROAD".to_string(),
        sigil: "➤".to_string(),
        version: "1".to_string(),
        maker: "knight".to_string(),
        tier: macksie_core::wall::TIER.to_string(),
        tier_words: macksie_core::wall::TIER_WORDS.to_string(),
        open: true,
        price: "Free".to_string(),
        binding: KitBinding {
            kind: "space".to_string(),
            space: Some(28),
        },
        label: KitLabel {
            does: vec!["A full map of your region, held on this phone.".to_string()],
            permissions: vec![KitPermission {
                name: "Where you are".to_string(),
                purpose: "To show the map around you.".to_string(),
                android: Some("android.permission.ACCESS_FINE_LOCATION".to_string()),
            }],
            talks: "Your node only.".to_string(),
            keeps: "The Road keeps nothing of yours in its own corner.".to_string(),
            updates: "New versions are new drops.".to_string(),
            uninstall: "Taking it off takes its room only.".to_string(),
        },
        source: KitSource {
            recipe_repo_head: None,
            fingerprint: "ab".repeat(32),
        },
        published_at: 0,
    }
}

#[tokio::test]
async fn wall_walk_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    // Publish the Road through the store API in-process, as
    // `forge publish` stands it, before the Core starts.
    {
        let store = WallStore::load_from_path(dir.path().join("wall.json")).expect("wall store");
        store.publish(road_kit(), now).expect("publish");
    }
    let core = spawn_core(dir.path(), json!({})).await;
    let client = reqwest::Client::new();
    let base = &core.url;

    let (status, wall) = call(&client, base, "GET", "/api/v1/wall", Some(&knight), None).await;
    assert_eq!(status, 200, "{wall}");
    let kits = wall["kits"].as_array().expect("kits");
    assert_eq!(kits.len(), 1);
    assert_eq!(kits[0]["id"], "road");
    assert_eq!(kits[0]["tier"], "developer-signed");
    assert_eq!(kits[0]["binding"]["space"], 28);
    assert_eq!(kits[0]["label"]["permissions"][0]["name"], "Where you are");
    // The android word is publish-time data: it never rides
    // the road's answer.
    assert!(kits[0]["label"]["permissions"][0].get("android").is_none());
    // No record yet: the member holds everything that stands.
    assert_eq!(wall["installed"], json!(["road"]));
    assert_ne!(wall["index_hash"], EMPTY_HASH);

    // Remove, twice — idempotent — then take it back, twice.
    for _ in 0..2 {
        let (status, answer) = call(
            &client,
            base,
            "POST",
            "/api/v1/wall/remove",
            Some(&knight),
            Some(json!({ "kit": "road" })),
        )
        .await;
        assert_eq!(status, 200, "{answer}");
        assert_eq!(answer["installed"].as_array().expect("installed").len(), 0);
    }
    for _ in 0..2 {
        let (status, answer) = call(
            &client,
            base,
            "POST",
            "/api/v1/wall/install",
            Some(&knight),
            Some(json!({ "kit": "road" })),
        )
        .await;
        assert_eq!(status, 200, "{answer}");
        assert_eq!(answer["installed"], json!(["road"]));
    }

    // An unknown kit refuses at both acts, in the one sentence.
    for path in ["/api/v1/wall/install", "/api/v1/wall/remove"] {
        let (status, refusal) = call(
            &client,
            base,
            "POST",
            path,
            Some(&knight),
            Some(json!({ "kit": "nope" })),
        )
        .await;
        assert_eq!(status, 404, "{path}: {refusal}");
        assert_eq!(refusal["error"], "No kit by that name stands on the Wall.");
    }

    // wall.json rests owner-only in the state dir.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.path().join("wall.json"))
            .expect("wall file")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[tokio::test]
async fn kart_board_passes_the_store_through() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    // A fixture Kart store, in the game server's own shape.
    let store_dir = dir.path().join("kart-store");
    std::fs::create_dir_all(&store_dir).expect("kart store dir");
    let nights = json!([{
        "night": "2026-11-29",
        "races": [{ "track": "luigi-circuit", "winner": "knight" }],
    }]);
    let tracks = json!({ "luigi-circuit": { "races": 3, "fastest_lap_ms": 61234 } });
    std::fs::write(
        store_dir.join("leaderboard.json"),
        json!({ "nights": nights, "tracks": tracks, "version": 1 }).to_string(),
    )
    .expect("write leaderboard");
    let core = spawn_core(
        dir.path(),
        json!({ "kart_store_path": store_dir.to_string_lossy() }),
    )
    .await;
    let client = reqwest::Client::new();
    let (status, board) = call(
        &client,
        &core.url,
        "GET",
        "/api/v1/play/kart",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "{board}");
    // The store's own words, passed through faithfully — the
    // Core adds nothing and renames nothing.
    assert_eq!(board["nights"], nights);
    assert_eq!(board["tracks"], tracks);
    assert!(board.get("unlit").is_none());
}
