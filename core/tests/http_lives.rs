//! MEETINGS M2 over HTTP (MEETINGS-AND-WORK.md §§1.3, 1.4, 3):
//! two stub SFUs — a hearth and a relay — walking a relay room
//! create/join, the move hearth→relay with the join answer
//! changing houses, and a public live: create (announcement
//! captured at a stub entrance) → watch join → marks → pull_up
//! refused for an absent member → end with DeleteRoom observed
//! at the relay stub and the closing announcement captured →
//! a second live nobody ever joined ends the same way. The
//! relay stub models the REAL relay's DeleteRoom contract
//! (verified live): without the `roomCreate` grant in the
//! presented server token it answers 401, and with it, for a
//! room it has never heard of, it answers 404 — which the Core
//! must read as the room already being gone, i.e. success.
//! Lab accounts only; temp state only.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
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

fn decode_claims(token: &str) -> Value {
    let parts: Vec<&str> = token.split('.').collect();
    assert_eq!(parts.len(), 3, "a JWT has three segments");
    let bytes = URL_SAFE_NO_PAD.decode(parts[1]).expect("claims base64url");
    serde_json::from_slice(&bytes).expect("claims json")
}

// ----- stub SFU (empty rooms: present reads 0) -----

type TwirpCalls = Arc<Mutex<Vec<(String, Value)>>>;

#[derive(Clone)]
struct Stub {
    calls: TwirpCalls,
}

/// Decode a JWT's claims in the stub without verifying the
/// signature — test code only; the point is reading the grants
/// the Core actually presented, not trusting a stranger.
fn decode_claims_lenient(token: &str) -> Option<Value> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return None;
    }
    let bytes = URL_SAFE_NO_PAD.decode(parts[1]).ok()?;
    serde_json::from_slice(&bytes).ok()
}

async fn stub_handle(
    axum::extract::State(stub): axum::extract::State<Stub>,
    axum::extract::Path(method): axum::extract::Path<String>,
    headers: axum::http::HeaderMap,
    axum::Json(body): axum::Json<Value>,
) -> (axum::http::StatusCode, axum::Json<Value>) {
    stub.calls.lock().unwrap().push((method.clone(), body));
    if method == "ListParticipants" {
        return (
            axum::http::StatusCode::OK,
            axum::Json(json!({ "participants": [] })),
        );
    }
    if method == "DeleteRoom" {
        // The real relay's contract: DeleteRoom demands the
        // roomCreate grant on top of roomAdmin — without it the
        // answer is 401 "permissions denied" — and a room the
        // SFU has never heard of (every room here: the stub's
        // rooms are all empty and unregistered) answers 404
        // "requested room does not exist" once authorized.
        let presented = headers
            .get("authorization")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .and_then(decode_claims_lenient);
        let room_create = presented
            .as_ref()
            .and_then(|claims| claims.get("video"))
            .and_then(|video| video.get("roomCreate"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if !room_create {
            return (
                axum::http::StatusCode::UNAUTHORIZED,
                axum::Json(json!({ "code": "unauthenticated", "message": "permissions denied" })),
            );
        }
        return (
            axum::http::StatusCode::NOT_FOUND,
            axum::Json(json!({ "code": "not_found", "message": "requested room does not exist" })),
        );
    }
    (axum::http::StatusCode::OK, axum::Json(json!({})))
}

async fn spawn_stub() -> (String, TwirpCalls) {
    let calls: TwirpCalls = Arc::new(Mutex::new(Vec::new()));
    let app = axum::Router::new()
        .route(
            "/twirp/livekit.RoomService/{method}",
            axum::routing::post(stub_handle),
        )
        .with_state(Stub {
            calls: calls.clone(),
        });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind stub");
    let address = listener.local_addr().expect("stub address");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve stub");
    });
    (format!("http://{address}"), calls)
}

// ----- stub entrance (captures the announcement push) -----

type AnnounceCalls = Arc<Mutex<Vec<(String, Value)>>>;

#[derive(Clone)]
struct Entrance {
    calls: AnnounceCalls,
}

async fn entrance_handle(
    axum::extract::State(entrance): axum::extract::State<Entrance>,
    headers: axum::http::HeaderMap,
    axum::Json(body): axum::Json<Value>,
) -> axum::Json<Value> {
    let secret = headers
        .get("x-bridge-secret")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_string();
    entrance.calls.lock().unwrap().push((secret, body));
    axum::Json(json!({ "ok": true }))
}

async fn spawn_entrance() -> (String, AnnounceCalls) {
    let calls: AnnounceCalls = Arc::new(Mutex::new(Vec::new()));
    let app = axum::Router::new()
        .route(
            "/internal/lives/announce",
            axum::routing::post(entrance_handle),
        )
        .with_state(Entrance {
            calls: calls.clone(),
        });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind entrance");
    let address = listener.local_addr().expect("entrance address");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve entrance");
    });
    (format!("http://{address}"), calls)
}

#[tokio::test]
async fn relay_move_and_live_walk_over_http_with_two_stub_sfus() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let sage = seed_invitee(dir.path(), "knight", "sage", now);

    // The bridge word the announcement push carries.
    let bridge_word = "a long enough bridge word for the lab";
    {
        let store = accounts::load_accounts_store(Some(dir.path())).expect("accounts store");
        store.set_bridge_word(bridge_word).expect("set bridge word");
    }

    let (hearth_url, _hearth_calls) = spawn_stub().await;
    let (relay_url, relay_calls) = spawn_stub().await;
    let (entrance_url, announce_calls) = spawn_entrance().await;
    let hearth_secret: PathBuf = dir.path().join("hearth-secret");
    std::fs::write(&hearth_secret, "hearth-secret\n").expect("write hearth secret");
    let relay_secret: PathBuf = dir.path().join("relay-secret");
    std::fs::write(&relay_secret, "relay-secret\n").expect("write relay secret");

    let core = spawn_core(
        dir.path(),
        json!({
            "livekit_hearth_url": "ws://127.0.0.1:7880",
            "livekit_api_url": hearth_url,
            "livekit_api_key": "APIhearth",
            "livekit_api_secret_file": hearth_secret.to_string_lossy(),
            "livekit_relay_url": "wss://live.example.test",
            "livekit_relay_api_url": relay_url,
            "livekit_relay_api_key": "APIrelay",
            "livekit_relay_api_secret_file": relay_secret.to_string_lossy(),
            "entrance_base_url": entrance_url,
        }),
    )
    .await;
    let client = reqwest::Client::new();
    let base = core.url.as_str();

    // --- A relay room at last: cap clamps at 100, unsealed by default ---
    let (status, room) = call(
        &client,
        base,
        "POST",
        "/api/v1/meetings",
        Some(&knight),
        Some(json!({ "name": "Big", "members": ["dame"], "placement": "relay", "cap": 500 })),
    )
    .await;
    assert_eq!(status, 200, "relay create: {room}");
    assert_eq!(room["placement"], "relay");
    assert_eq!(room["cap"], 100);
    assert_eq!(room["sealed"], false);
    let relay_room_id = room["id"].as_str().expect("room id").to_string();

    // Its join answers with the relay house and the relay key.
    let (status, join) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/meetings/{relay_room_id}/join"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "relay join: {join}");
    assert_eq!(join["url"], "wss://live.example.test");
    let claims = decode_claims(join["token"].as_str().expect("token"));
    assert_eq!(claims["iss"], "APIrelay");
    assert_eq!(claims["video"]["room"], relay_room_id);

    // --- The move: hearth → relay, and the join changes houses ---
    let (status, room) = call(
        &client,
        base,
        "POST",
        "/api/v1/meetings",
        Some(&knight),
        Some(json!({ "name": "Tea", "members": ["dame"] })),
    )
    .await;
    assert_eq!(status, 200, "hearth create: {room}");
    let room_id = room["id"].as_str().expect("room id").to_string();
    assert_eq!(room["placement"], "hearth");
    assert_eq!(room["sealed"], true);

    let (status, join) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/meetings/{room_id}/join"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(join["url"], "ws://127.0.0.1:7880");
    assert_eq!(
        decode_claims(join["token"].as_str().unwrap())["iss"],
        "APIhearth"
    );

    // A non-host cannot move it; moving to where it stands refuses.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/meetings/{room_id}/move"),
        Some(&dame),
        Some(json!({ "to": "relay" })),
    )
    .await;
    assert_eq!(status, 400, "non-host move refuses");
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/meetings/{room_id}/move"),
        Some(&knight),
        Some(json!({ "to": "hearth" })),
    )
    .await;
    assert_eq!(status, 400);
    assert!(
        answer["error"].as_str().unwrap().contains("already stands"),
        "{answer}"
    );

    let (status, detail) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/meetings/{room_id}/move"),
        Some(&knight),
        Some(json!({ "to": "relay" })),
    )
    .await;
    assert_eq!(status, 200, "move: {detail}");
    assert_eq!(detail["placement"], "relay");
    let posts = detail["posts"].as_array().unwrap();
    assert_eq!(
        posts.last().unwrap()["body"],
        "This room has outgrown the house — it stands on the kingdom's relay now. The relay carries it and can see it."
    );
    assert_eq!(posts.last().unwrap()["system"], true);

    let (status, join) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/meetings/{room_id}/join"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "join after move: {join}");
    assert_eq!(
        join["url"], "wss://live.example.test",
        "the join answer changed houses"
    );
    assert_eq!(
        decode_claims(join["token"].as_str().unwrap())["iss"],
        "APIrelay"
    );

    // --- Go Live: a public live on the relay ---
    let (status, live) = call(
        &client,
        base,
        "POST",
        "/api/v1/lives",
        Some(&knight),
        Some(json!({ "title": "Knight speaks", "door": "public" })),
    )
    .await;
    assert_eq!(status, 200, "live create: {live}");
    let live_id = live["id"].as_str().expect("live id").to_string();
    assert_eq!(live["host"], "knight");
    assert_eq!(live["door"], "public");
    assert_eq!(live["stage"], json!(["knight"]));
    assert_eq!(live["cap"], 200);
    assert_eq!(live["watchers"], 0);
    assert_eq!(live["on_air"], true);
    assert_eq!(live["marks"]["rise"], 0);

    // The announcement reached the entrance, bridge word and all.
    {
        let calls = announce_calls.lock().unwrap();
        assert_eq!(calls.len(), 1, "one announcement at start: {calls:?}");
        assert_eq!(calls[0].0, bridge_word);
        assert_eq!(calls[0].1["id"], live_id);
        assert_eq!(calls[0].1["title"], "Knight speaks");
        assert_eq!(calls[0].1["host"], "knight");
        assert_eq!(calls[0].1["on_air"], true);
        assert_eq!(calls[0].1["ended_at"], Value::Null);
    }

    // Watch join: subscribe-only on the relay.
    let (status, join) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/lives/{live_id}/join"),
        Some(&dame),
        Some(json!({ "role": "watch" })),
    )
    .await;
    assert_eq!(status, 200, "watch join: {join}");
    assert_eq!(join["url"], "wss://live.example.test");
    let claims = decode_claims(join["token"].as_str().expect("token"));
    assert_eq!(claims["iss"], "APIrelay");
    assert_eq!(claims["video"]["room"], live_id);
    assert_eq!(claims["video"]["canPublish"], false);
    assert_eq!(claims["video"]["canSubscribe"], true);

    // A visitor with no account sees the public live and watches it
    // from the crowd under a passing name, but cannot take the stage.
    let (status, list) = call(&client, base, "GET", "/api/v1/lives", None, None).await;
    assert_eq!(status, 200, "visitor list: {list}");
    assert!(
        list["lives"]
            .as_array()
            .is_some_and(|l| l.iter().any(|x| x["id"] == live_id.as_str())),
        "{list}"
    );
    let (status, _) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/lives/{live_id}"),
        None,
        None,
    )
    .await;
    assert_eq!(status, 200, "a visitor sees a public live");
    let (status, seen) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/lives/{live_id}/join"),
        None,
        Some(json!({ "role": "watch" })),
    )
    .await;
    assert_eq!(status, 200, "visitor watch: {seen}");
    let claims = decode_claims(seen["token"].as_str().expect("visitor token"));
    assert_eq!(claims["video"]["canPublish"], false);
    assert!(
        claims["sub"]
            .as_str()
            .is_some_and(|s| s.starts_with("visitor-")),
        "{claims}"
    );
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/lives/{live_id}/join"),
        None,
        Some(json!({ "role": "stage" })),
    )
    .await;
    assert_eq!(status, 401, "a visitor cannot take the stage");
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/lives/{live_id}/posts"),
        None,
        Some(json!({ "body": "hi" })),
    )
    .await;
    assert_eq!(status, 401, "a visitor cannot speak in the thread");

    // Stage join refuses a watcher; the host's stage join publishes.
    let (status, _) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/lives/{live_id}/join"),
        Some(&dame),
        Some(json!({ "role": "stage" })),
    )
    .await;
    assert_eq!(status, 400, "a watcher may not take the stage road");
    let (status, join) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/lives/{live_id}/join"),
        Some(&knight),
        Some(json!({ "role": "stage" })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        decode_claims(join["token"].as_str().unwrap())["video"]["canPublish"],
        true
    );

    // A post, then marks toggle.
    let (status, detail) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/lives/{live_id}/posts"),
        Some(&dame),
        Some(json!({ "body": "Hearing you." })),
    )
    .await;
    assert_eq!(status, 200, "live post: {detail}");
    assert_eq!(detail["posts"].as_array().unwrap().len(), 1);

    let (status, marks) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/lives/{live_id}/marks"),
        Some(&dame),
        Some(json!({ "mark": "rise" })),
    )
    .await;
    assert_eq!(status, 200, "mark: {marks}");
    assert_eq!(marks["placed"], true);
    assert_eq!(marks["counts"]["rise"], 1);
    let (status, marks) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/lives/{live_id}/marks"),
        Some(&dame),
        Some(json!({ "mark": "rise" })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(marks["placed"], false);
    assert_eq!(marks["counts"]["rise"], 0);

    // An invited live stands invisible to the unlisted (no oracle).
    let (status, invited) = call(
        &client,
        base,
        "POST",
        "/api/v1/lives",
        Some(&knight),
        Some(json!({ "title": "Small", "door": "invited", "members": ["dame"] })),
    )
    .await;
    assert_eq!(status, 200, "invited create: {invited}");
    let invited_id = invited["id"].as_str().expect("invited id").to_string();
    let (status, _) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/lives/{invited_id}"),
        None,
        None,
    )
    .await;
    assert_eq!(status, 404, "a visitor never sees an invited live");
    let (status, _) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/lives/{invited_id}"),
        Some(&sage),
        None,
    )
    .await;
    assert_eq!(status, 404, "the unlisted hear the no-oracle refusal");
    // And it was never announced.
    assert_eq!(announce_calls.lock().unwrap().len(), 1);

    // pull_up refuses plainly for a member not in the session.
    relay_calls.lock().unwrap().clear();
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/lives/{live_id}/host"),
        Some(&knight),
        Some(json!({ "action": "pull_up", "member": "sage" })),
    )
    .await;
    assert_eq!(status, 400, "pull_up of an absent member: {answer}");
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("not in the live"),
        "{answer}"
    );

    // pull_up and drop without a member refuse plainly (a 400
    // in words, never the 422 a mandatory field would give).
    for action in ["pull_up", "drop"] {
        let (status, answer) = call(
            &client,
            base,
            "POST",
            &format!("/api/v1/lives/{live_id}/host"),
            Some(&knight),
            Some(json!({ "action": action })),
        )
        .await;
        assert_eq!(status, 400, "{action} without a member: {answer}");
        assert!(
            answer["error"].as_str().unwrap().contains("needs a member"),
            "{answer}"
        );
    }

    // End: DeleteRoom lands at the relay stub (which answers
    // the real relay's 404 for this unregistered room — the
    // Core must tolerate it), the record closes, and the
    // closing announcement is pushed. The contract's
    // {action:"end"} carries NO member field at all.
    let (status, detail) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/lives/{live_id}/host"),
        Some(&knight),
        Some(json!({ "action": "end" })),
    )
    .await;
    assert_eq!(status, 200, "end: {detail}");
    assert_eq!(detail["on_air"], false);
    assert!(detail["ended_at"].is_number());
    let posts = detail["posts"].as_array().unwrap();
    assert_eq!(posts.last().unwrap()["body"], "The live has ended.");
    {
        let calls = relay_calls.lock().unwrap();
        assert!(
            calls
                .iter()
                .any(|(method, body)| method == "DeleteRoom" && body["room"] == live_id),
            "the relay stub must see DeleteRoom: {calls:?}"
        );
    }
    {
        let calls = announce_calls.lock().unwrap();
        assert_eq!(calls.len(), 2, "start + end announcements: {calls:?}");
        assert_eq!(calls[1].1["on_air"], false);
        assert!(calls[1].1["ended_at"].is_number());
    }

    // An ended live refuses joins in plain words.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/lives/{live_id}/join"),
        Some(&knight),
        Some(json!({ "role": "watch" })),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(answer["error"], "This live has ended.");

    // --- A live nobody ever joined ends the same way ---
    // No join was ever made on this one, so the relay has never
    // heard of its room: its stub answers DeleteRoom with the
    // real relay's 404 (the roomCreate grant is in the token —
    // without it the stub would have answered 401 and the end
    // would refuse, as it did against the live relay before the
    // fix). The 404 is the room already being gone, so the
    // record still closes.
    let (status, quiet) = call(
        &client,
        base,
        "POST",
        "/api/v1/lives",
        Some(&knight),
        Some(json!({ "title": "Quiet room", "door": "public" })),
    )
    .await;
    assert_eq!(status, 200, "never-joined live create: {quiet}");
    let quiet_id = quiet["id"].as_str().expect("quiet live id").to_string();
    assert_eq!(quiet["on_air"], true);
    assert_eq!(
        announce_calls.lock().unwrap().len(),
        3,
        "the quiet live's start announcement"
    );

    let (status, detail) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/lives/{quiet_id}/host"),
        Some(&knight),
        Some(json!({ "action": "end" })),
    )
    .await;
    assert_eq!(
        status, 200,
        "never-joined end (DeleteRoom answered 404): {detail}"
    );
    assert_eq!(detail["on_air"], false);
    assert!(detail["ended_at"].is_number());
    let posts = detail["posts"].as_array().unwrap();
    assert_eq!(posts.last().unwrap()["body"], "The live has ended.");
    {
        let calls = relay_calls.lock().unwrap();
        assert!(
            calls
                .iter()
                .any(|(method, body)| method == "DeleteRoom" && body["room"] == quiet_id),
            "the relay stub must see DeleteRoom for the quiet live: {calls:?}"
        );
    }
    {
        let calls = announce_calls.lock().unwrap();
        assert_eq!(
            calls.len(),
            4,
            "start + end for both public lives: {calls:?}"
        );
        assert_eq!(calls[3].1["id"], quiet_id);
        assert_eq!(calls[3].1["on_air"], false);
        assert!(calls[3].1["ended_at"].is_number());
    }

    // --- The stub's DeleteRoom contract, pinned directly ---
    // A hand-minted server token WITHOUT roomCreate (the
    // pre-fix shape) is refused 401 by the stub, exactly as the
    // real relay refused it; the same token WITH roomCreate is
    // authorized and meets the 404 for an unknown room. (The
    // stub decodes the JWT payload only — test code, no trust.)
    let fake_token = |video: Value| {
        format!(
            "{}.{}.{}",
            URL_SAFE_NO_PAD.encode("{}"),
            URL_SAFE_NO_PAD.encode(json!({ "video": video }).to_string()),
            URL_SAFE_NO_PAD.encode("sig")
        )
    };
    for (video, expected) in [
        (json!({ "roomAdmin": true, "room": "no-such-room" }), 401),
        (
            json!({ "roomAdmin": true, "roomCreate": true, "room": "no-such-room" }),
            404,
        ),
    ] {
        let response = client
            .post(format!("{relay_url}/twirp/livekit.RoomService/DeleteRoom"))
            .bearer_auth(fake_token(video))
            .json(&json!({ "room": "no-such-room" }))
            .send()
            .await
            .expect("direct DeleteRoom at the stub");
        assert_eq!(
            response.status().as_u16(),
            expected,
            "the stub's DeleteRoom contract"
        );
    }
}
