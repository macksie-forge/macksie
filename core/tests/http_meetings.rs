//! MEETINGS over HTTP (MEETINGS-AND-WORK.md §§1–2, slice M1):
//! two Cores on the wire — an unlit one answering every meetings
//! road in the one plain sentence, and a lit one whose LiveKit
//! API URL points at an in-test stub Twirp server, walking
//! create → read → post → join grants for host and floor →
//! hand → host stage action → the system line in the thread →
//! leave. Lab accounts only; temp state only.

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

// ----- boot (the http_library.rs pattern) -----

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

// ----- the stub LiveKit Twirp server -----

type TwirpCalls = Arc<Mutex<Vec<(String, Value)>>>;

#[derive(Clone)]
struct Stub {
    calls: TwirpCalls,
}

async fn stub_handle(
    axum::extract::State(stub): axum::extract::State<Stub>,
    axum::extract::Path(method): axum::extract::Path<String>,
    axum::Json(body): axum::Json<Value>,
) -> axum::Json<Value> {
    stub.calls.lock().unwrap().push((method.clone(), body));
    if method == "ListParticipants" {
        // The SFU's room stands empty in this walk: nobody's
        // client is really connected, so present reads 0.
        return axum::Json(json!({ "participants": [] }));
    }
    axum::Json(json!({}))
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

// ----- the walks -----

#[tokio::test]
async fn meetings_unlit_honesty_over_http() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let core = spawn_core(dir.path(), json!({})).await;
    let client = reqwest::Client::new();
    let base = core.url.as_str();

    // Tokenless: the member-session check refuses first.
    let (status, _) = call(&client, base, "GET", "/api/v1/meetings", None, None).await;
    assert_eq!(status, 401);

    // With a session, every road speaks the one unlit sentence —
    // never a fake empty room list.
    for (method, path, body) in [
        ("GET", "/api/v1/meetings", None),
        (
            "POST",
            "/api/v1/meetings",
            Some(json!({ "name": "Tea", "members": [] })),
        ),
        ("GET", "/api/v1/meetings/some-id", None),
        (
            "POST",
            "/api/v1/meetings/some-id/posts",
            Some(json!({ "body": "hi" })),
        ),
        ("POST", "/api/v1/meetings/some-id/join", None),
        (
            "POST",
            "/api/v1/meetings/some-id/hand",
            Some(json!({ "up": true })),
        ),
        (
            "POST",
            "/api/v1/meetings/some-id/host",
            Some(json!({ "action": "stage", "member": "knight" })),
        ),
        ("POST", "/api/v1/meetings/some-id/leave", None),
    ] {
        let (status, answer) = call(&client, base, method, path, Some(&knight), body).await;
        assert_eq!(status, 400, "{method} {path}: {answer}");
        assert_eq!(
            answer["error"], "Meetings are not set on this house yet.",
            "{method} {path}"
        );
    }
}

#[tokio::test]
async fn meetings_walk_over_http_with_a_stub_sfu() {
    let dir = TempDir::new().expect("tempdir");
    let now = now_unix();
    let knight = seed_founder(dir.path(), "knight", now);
    let dame = seed_invitee(dir.path(), "knight", "dame", now);
    let sage = seed_invitee(dir.path(), "knight", "sage", now);

    let (stub_url, twirp_calls) = spawn_stub().await;
    let secret_path: PathBuf = dir.path().join("livekit-secret");
    std::fs::write(&secret_path, "stub-secret\n").expect("write secret");

    let core = spawn_core(
        dir.path(),
        json!({
            "livekit_hearth_url": "ws://127.0.0.1:7880",
            "livekit_api_url": stub_url,
            "livekit_api_key": "APItest",
            "livekit_api_secret_file": secret_path.to_string_lossy(),
            "meetings_hearth_cap": 12,
        }),
    )
    .await;
    let client = reqwest::Client::new();
    let base = core.url.as_str();

    // Create: the host is a member and on stage; the door shows
    // the SFU's zero and never the E2EE key.
    let (status, room) = call(
        &client,
        base,
        "POST",
        "/api/v1/meetings",
        Some(&knight),
        Some(json!({ "name": "Tea", "members": ["dame"], "persistent": true })),
    )
    .await;
    assert_eq!(status, 200, "create: {room}");
    let room_id = room["id"].as_str().expect("room id").to_string();
    assert_eq!(room["host"], "knight");
    assert_eq!(room["members"], json!(["knight", "dame"]));
    assert_eq!(room["placement"], "hearth");
    assert_eq!(room["cap"], 12);
    assert_eq!(room["sealed"], true);
    assert_eq!(room["present"], 0);
    assert_eq!(room["stage"], json!(["knight"]));
    assert!(
        room.get("e2ee_key").is_none(),
        "the door never carries the key: {room}"
    );

    // An unknown member refuses in plain words.
    let (status, answer) = call(
        &client,
        base,
        "POST",
        "/api/v1/meetings",
        Some(&knight),
        Some(json!({ "name": "Nope", "members": ["ghost"] })),
    )
    .await;
    assert_eq!(status, 400);
    assert!(
        answer["error"].as_str().unwrap().contains("ghost"),
        "{answer}"
    );

    // A scheduled room too (no wake configured on this Core, so
    // the knock is a quiet no-op and the read is knock-free).
    let (status, scheduled) = call(
        &client,
        base,
        "POST",
        "/api/v1/meetings",
        Some(&knight),
        Some(json!({ "name": "Later", "members": ["dame"], "scheduled_at": now + 3600 })),
    )
    .await;
    assert_eq!(status, 200, "scheduled create: {scheduled}");
    assert_eq!(scheduled["scheduled_at"], now + 3600);

    // The list: both rooms stand on dame's door too.
    let (status, list) = call(&client, base, "GET", "/api/v1/meetings", Some(&dame), None).await;
    assert_eq!(status, 200);
    assert_eq!(list["rooms"].as_array().unwrap().len(), 2);

    // A non-member hears the no-oracle refusal.
    let (status, _) = call(
        &client,
        base,
        "GET",
        &format!("/api/v1/meetings/{room_id}"),
        Some(&sage),
        None,
    )
    .await;
    assert_eq!(status, 404, "non-member detail");

    // Post in the thread.
    let (status, detail) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/meetings/{room_id}/posts"),
        Some(&knight),
        Some(json!({ "body": "Tea at four." })),
    )
    .await;
    assert_eq!(status, 200, "post: {detail}");
    assert_eq!(detail["posts"].as_array().unwrap().len(), 1);
    assert_eq!(detail["posts"][0]["body"], "Tea at four.");
    assert_eq!(detail["posts"][0]["system"], false);

    // Join as the floor: subscribe only, but the sealed key is
    // spoken to a member here and only here.
    let (status, join) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/meetings/{room_id}/join"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200, "floor join: {join}");
    assert_eq!(join["url"], "ws://127.0.0.1:7880");
    assert_eq!(join["sealed"], true);
    assert_eq!(join["stage"], false);
    assert_eq!(join["voice"], false);
    let key = join["e2ee_key"].as_str().expect("the join speaks the key");
    assert_eq!(
        base64::engine::general_purpose::STANDARD
            .decode(key)
            .expect("key base64")
            .len(),
        32
    );
    let claims = decode_claims(join["token"].as_str().expect("token"));
    assert_eq!(claims["sub"], "dame");
    assert_eq!(claims["video"]["room"], room_id);
    assert_eq!(claims["video"]["canPublish"], false);
    assert_eq!(claims["video"]["canSubscribe"], true);

    // Join as the host: on stage from creation, full grants.
    let (status, join) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/meetings/{room_id}/join"),
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "host join: {join}");
    assert_eq!(join["stage"], true);
    let claims = decode_claims(join["token"].as_str().expect("token"));
    assert_eq!(claims["video"]["canPublish"], true);
    assert_eq!(claims["video"]["canPublishData"], true);
    assert_eq!(
        claims["video"]["canPublishSources"],
        json!(["camera", "microphone", "screen_share", "screen_share_audio"])
    );

    // Hand up, then the host raises dame to the stage — the SFU
    // stub must see the UpdateParticipant before the state moves.
    let (status, door) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/meetings/{room_id}/hand"),
        Some(&dame),
        Some(json!({ "up": true })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(door["hands"], json!(["dame"]));

    twirp_calls.lock().unwrap().clear();
    let (status, detail) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/meetings/{room_id}/host"),
        Some(&knight),
        Some(json!({ "action": "stage", "member": "dame" })),
    )
    .await;
    assert_eq!(status, 200, "host stage: {detail}");
    assert_eq!(detail["stage"], json!(["knight", "dame"]));
    assert_eq!(detail["hands"], json!([]));
    let posts = detail["posts"].as_array().unwrap();
    let system_line = posts.last().expect("system line");
    assert_eq!(system_line["system"], true);
    assert_eq!(system_line["body"], "knight raised dame to the stage");
    {
        let calls = twirp_calls.lock().unwrap();
        assert!(
            calls
                .iter()
                .any(|(method, body)| method == "UpdateParticipant"
                    && body["identity"] == "dame"
                    && body["permission"]["canPublish"] == true),
            "the stub must see the media truth first: {calls:?}"
        );
    }

    // Dame's next join carries stage grants now.
    let (status, join) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/meetings/{room_id}/join"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(join["stage"], true);

    // Leave: dame steps off the stage.
    let (status, door) = call(
        &client,
        base,
        "POST",
        &format!("/api/v1/meetings/{room_id}/leave"),
        Some(&dame),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(door["stage"], json!(["knight"]));
}

#[tokio::test]
async fn media_state_reports_the_three_honest_states() {
    // App-gaps brief 3: GET /api/v1/meetings/media answers a state
    // word and a sentence — never a URL, key, or secret.
    let now = now_unix();
    let client = reqwest::Client::new();

    // Unauthenticated: the vague 401.
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let core = spawn_core(dir.path(), json!({})).await;
    let base = core.url.as_str();
    let (status, _) = call(&client, base, "GET", "/api/v1/meetings/media", None, None).await;
    assert_eq!(status, 401, "no token, no road");
    // Unconfigured: not set up, in the standing words.
    let (status, answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/meetings/media",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(answer["state"], "not_set_up");
    assert_eq!(answer["words"], "Meetings are not set on this house yet.");
    assert_eq!(answer["relay"], "not_built");
    drop(core);

    // Configured against the answering stub: answering, and the
    // probe is cached — two asks, one ListRooms call.
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let (stub_url, twirp_calls) = spawn_stub().await;
    let secret_path: PathBuf = dir.path().join("livekit-secret");
    std::fs::write(&secret_path, "stub-secret\n").expect("write secret");
    let core = spawn_core(
        dir.path(),
        json!({
            "livekit_hearth_url": "ws://127.0.0.1:7880",
            "livekit_api_url": stub_url,
            "livekit_api_key": "APItest",
            "livekit_api_secret_file": secret_path.to_string_lossy(),
        }),
    )
    .await;
    let base = core.url.as_str();
    for _ in 0..2 {
        let (status, answer) = call(
            &client,
            base,
            "GET",
            "/api/v1/meetings/media",
            Some(&knight),
            None,
        )
        .await;
        assert_eq!(status, 200);
        assert_eq!(answer["state"], "answering");
        let text = answer.to_string();
        assert!(!text.contains("APItest"), "no key in the answer: {text}");
        assert!(
            !text.contains("stub-secret"),
            "no secret in the answer: {text}"
        );
        assert!(!text.contains("127.0.0.1"), "no URL in the answer: {text}");
    }
    let list_rooms = twirp_calls
        .lock()
        .unwrap()
        .iter()
        .filter(|(method, _)| method == "ListRooms")
        .count();
    assert_eq!(list_rooms, 1, "the second ask rode the cache");
    drop(core);

    // Configured against a closed port: not answering.
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let secret_path: PathBuf = dir.path().join("livekit-secret");
    std::fs::write(&secret_path, "stub-secret\n").expect("write secret");
    let core = spawn_core(
        dir.path(),
        json!({
            "livekit_hearth_url": "ws://127.0.0.1:7880",
            "livekit_api_url": "http://127.0.0.1:9",
            "livekit_api_key": "APItest",
            "livekit_api_secret_file": secret_path.to_string_lossy(),
        }),
    )
    .await;
    let base = core.url.as_str();
    let (status, answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/meetings/media",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(answer["state"], "not_answering");
    drop(core);
}
