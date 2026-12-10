//! Aerial over HTTP (Phase 8): the member's own TV login brings
//! their channels into Macksie; the credentials never appear in
//! any answer; playback rides opaque tokens through the proxy.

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

fn set_tv_source(dir: &Path, name: &str, source: Value, now: u64) {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    let keeping: accounts::IptvKeeping =
        serde_json::from_value(json!({ "source": source, "favorites": [] }))
            .expect("keeping shape");
    store
        .set_iptv(name, Some(keeping), now)
        .expect("set tv source");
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
    let value: Value = response.json().await.unwrap_or(Value::Null);
    (status, value)
}

/// A stub Xtream server: categories, two streams, a playlist and
/// a segment, and a short EPG whose titles ride base64.
async fn spawn_xtream() -> String {
    let app = axum::Router::new()
        .route(
            "/player_api.php",
            axum::routing::get(|axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>| async move {
                match q.get("action").map(|a| a.as_str()) {
                    Some("get_live_categories") => axum::Json(json!([{ "category_id": "1", "category_name": "News" }])),
                    Some("get_live_streams") => axum::Json(json!([
                        { "stream_id": 11, "name": "Channel One", "stream_icon": "", "category_id": "1" },
                        { "stream_id": 12, "name": "Channel Two", "stream_icon": "", "category_id": "1" }
                    ])),
                    Some("get_short_epg") => axum::Json(json!({
                        "epg_listings": [
                            { "title": "Tm93IFBsYXlpbmc=", "start": "2026-12-09 20:00:00", "end": "2026-12-09 21:00:00" },
                            { "title": "TmV4dCBVcA==", "start": "2026-12-09 21:00:00", "end": "2026-12-09 22:00:00" }
                        ]
                    })),
                    _ => axum::Json(json!({})),
                }
            }),
        )
        .route(
            "/live/{user}/{pass}/{stream}",
            axum::routing::get(|axum::extract::Path((_u, _p, stream)): axum::extract::Path<(String, String, String)>| async move {
                if stream.ends_with(".m3u8") {
                    (
                        [(axum::http::header::CONTENT_TYPE, "application/vnd.apple.mpegurl")],
                        "#EXTM3U\n#EXTINF:6,\nseg1.ts\n",
                    )
                } else {
                    (
                        [(axum::http::header::CONTENT_TYPE, "video/mp2t")],
                        "segment-bytes",
                    )
                }
            }),
        )
        .route(
            "/live/{user}/{pass}/seg/{seg}",
            axum::routing::get(|| async { "segment-bytes" }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind stub");
    let address = listener.local_addr().expect("stub address");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve stub");
    });
    format!("http://{address}")
}

#[tokio::test]
async fn aerial_brings_the_members_own_channels_and_plays_them() {
    let now = now_unix();
    let dir = TempDir::new().expect("tempdir");
    let knight = seed_founder(dir.path(), "knight", now);
    let client = reqwest::Client::new();

    // No login yet: the honest unconfigured answer.
    let core = spawn_core(dir.path()).await;
    let base = core.url.as_str();
    let (status, answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/aerial/channels",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(answer["configured"], false);
    drop(core);

    // The member's own Xtream login, kept on their own node.
    let server = spawn_xtream().await;
    set_tv_source(
        dir.path(),
        "knight",
        json!({ "kind": "xtream", "server": server, "username": "tvuser", "password": "tvpass" }),
        now,
    );
    let core = spawn_core(dir.path()).await;
    let base = core.url.as_str();
    let (status, answer) = call(
        &client,
        base,
        "GET",
        "/api/v1/aerial/channels",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "channels: {answer}");
    assert_eq!(answer["configured"], true);
    let channels = answer["channels"].as_array().expect("channels");
    assert_eq!(channels.len(), 2);
    assert_eq!(channels[0]["name"], "Channel One");
    assert_eq!(channels[0]["group"], "News");
    let text = answer.to_string();
    assert!(
        !text.contains("tvpass"),
        "the password never rides an answer: {text}"
    );
    assert!(
        !text.contains("tvuser"),
        "the username never rides an answer: {text}"
    );
    assert!(
        !text.contains("/live/"),
        "no stream address rides an answer: {text}"
    );

    // The guide decodes the base64 titles.
    let (status, guide) = call(
        &client,
        base,
        "GET",
        "/api/v1/aerial/guide/c0",
        Some(&knight),
        None,
    )
    .await;
    assert_eq!(status, 200, "guide: {guide}");
    assert_eq!(guide["listings"][0]["title"], "Now Playing");
    assert_eq!(guide["listings"][1]["title"], "Next Up");

    // Play: an opaque token, then bytes through the proxy —
    // the playlist rewritten so its segment rides a token too.
    let (status, play) = call(
        &client,
        base,
        "POST",
        "/api/v1/aerial/play",
        Some(&knight),
        Some(json!({ "ref_id": "c0" })),
    )
    .await;
    assert_eq!(status, 200, "play: {play}");
    let play_url = play["url"].as_str().expect("play url").to_string();
    assert!(
        !play_url.contains("tvpass"),
        "no credential in the play url"
    );
    let response = client
        .get(format!("{base}{play_url}"))
        .send()
        .await
        .expect("stream request");
    assert_eq!(response.status().as_u16(), 200);
    let playlist = response.text().await.expect("playlist body");
    assert!(
        playlist.contains("/api/v1/aerial/stream/"),
        "segments rewritten: {playlist}"
    );
    assert!(
        !playlist.contains("seg1.ts"),
        "no raw segment path: {playlist}"
    );
    let segment_path = playlist
        .lines()
        .find(|line| line.contains("/api/v1/aerial/stream/"))
        .expect("a segment line")
        .trim()
        .to_string();
    let response = client
        .get(format!("{base}{segment_path}"))
        .send()
        .await
        .expect("segment request");
    assert_eq!(response.status().as_u16(), 200);
    assert_eq!(
        response.text().await.expect("segment body"),
        "segment-bytes"
    );
    drop(core);
}
