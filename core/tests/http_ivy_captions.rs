//! Ivy captions sidecar (app-gaps brief 10) over HTTP: a real Core in a
//! tempdir with synthetic clips. A creator's WebVTT file is checked at the
//! door, kept beside the video, and follows the video's visibility.

use base64::Engine as _;
use macksie_core::accounts;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

struct RunningCore {
    url: String,
    lan: String,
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
    let (port, lan_port) = (free_port().await, free_port().await);
    let config = json!({
        "listen_address": "127.0.0.1",
        "listen_port": port,
        "lan_enabled": true,
        "lan_address": "127.0.0.1",
        "lan_port": lan_port,
        "mesh_enabled": false,
    });
    std::fs::write(dir.join("core.json"), config.to_string()).expect("write core.json");
    let handle = macksie_core::start(Some(dir.to_path_buf()), "linux-desktop")
        .await
        .expect("start Core");
    let core = RunningCore {
        url: format!("http://127.0.0.1:{port}"),
        lan: format!("http://127.0.0.1:{lan_port}"),
        _handle: handle,
    };
    let client = reqwest::Client::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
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

fn node_token(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("auth-token"))
        .expect("read the Core's auth token")
        .trim()
        .to_string()
}

fn seed_member(dir: &Path, name: &str, now: u64) -> String {
    let store = accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    let code = store.issue_code(name, now).expect("issue code");
    activate(&store, name, &code, now)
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
        "POST" => client.post(format!("{base}{path}")),
        "DELETE" => client.delete(format!("{base}{path}")),
        _ => client.get(format!("{base}{path}")),
    };
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    let text = response.text().await.expect("body");
    let value = serde_json::from_str(&text).unwrap_or(Value::Null);
    (status, value)
}

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// A minimal whole MP4 — ftyp, a timeless moov, and an mdat
/// carrying `tag` — because the Ivy door strips real containers
/// now (library §1b), and lab clips must be real containers.
/// A diary-free fixture rests byte-identical, so the stream
/// assertions below still read the very bytes that went up.
fn mp4(tag: &str) -> Vec<u8> {
    fn bx(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut b = Vec::with_capacity(payload.len() + 8);
        b.extend_from_slice(&((payload.len() + 8) as u32).to_be_bytes());
        b.extend_from_slice(kind);
        b.extend_from_slice(payload);
        b
    }
    let mut v = bx(b"ftyp", b"isom\x00\x00\x02\x00isomiso2");
    v.extend_from_slice(&bx(b"moov", &bx(b"mvhd", &[0u8; 100])));
    v.extend_from_slice(&bx(b"mdat", tag.as_bytes()));
    v
}

const VTT: &str = "WEBVTT\n\n00:00:00.000 --> 00:00:02.000\nGood morrow, all.\n";
const REFUSAL: &str = "Captions must be a WebVTT file, up to 256 KB.";

async fn upload(client: &reqwest::Client, base: &str, node: &str, audience: &str) -> String {
    upload_on(client, base, "/api/v1/ivy/videos", node, audience).await
}

/// Upload on a chosen road: the node's, or a member's own ("/api/v1/ivy/mine").
async fn upload_on(
    client: &reqwest::Client,
    base: &str,
    road: &str,
    token: &str,
    audience: &str,
) -> String {
    let (status, value) = call(
        client,
        base,
        "POST",
        road,
        Some(token),
        Some(json!({
            "title": "a lab clip",
            "description": "synthetic",
            "format": "short",
            "duration_seconds": 10,
            "audience": audience,
            "rights_attested": true,
            "adult_content": false,
            "file_name": "clip.mp4",
            "file_base64": b64(&mp4(audience)),
        })),
    )
    .await;
    assert_eq!(status, 200, "upload: {value}");
    value["video_id"].as_str().expect("video id").to_string()
}

async fn raw(client: &reqwest::Client, url: String, token: Option<&str>) -> (u16, String, Vec<u8>) {
    let mut request = client.get(url);
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    let response = request.send().await.expect("request");
    let status = response.status().as_u16();
    let kind = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_string();
    (
        status,
        kind,
        response.bytes().await.expect("bytes").to_vec(),
    )
}

/// Every captions file resting anywhere under the Core's data.
fn sidecars(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).expect("read dir").flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(sidecars(&path));
        } else if path.to_string_lossy().contains("_captions.vtt") {
            found.push(path);
        }
    }
    found
}

fn captions_path(video_id: &str) -> String {
    format!("/api/v1/ivy/videos/{video_id}/captions")
}

async fn add(
    client: &reqwest::Client,
    base: &str,
    token: Option<&str>,
    id: &str,
    bytes: &[u8],
) -> (u16, Value) {
    let body = json!({ "file_base64": b64(bytes) });
    call(client, base, "POST", &captions_path(id), token, Some(body)).await
}

#[tokio::test]
async fn captions_are_kept_byte_for_byte_and_leave_with_their_video() {
    let dir = tempfile::tempdir().expect("tempdir");
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let node = node_token(dir.path());
    let id = upload(&client, base, &node, "public").await;
    let url = format!("{base}{}", captions_path(&id));

    assert_eq!(
        raw(&client, url.clone(), Some(&node)).await.0,
        404,
        "none yet"
    );
    let (status, value) = add(&client, base, Some(&node), &id, VTT.as_bytes()).await;
    assert_eq!(status, 200, "{value}");
    assert!(value["captions_file_name"].is_string());
    let (status, kind, bytes) = raw(&client, url.clone(), Some(&node)).await;
    assert_eq!((status, bytes.as_slice()), (200, VTT.as_bytes()));
    assert!(kind.starts_with("text/vtt"), "{kind}");
    let (status, _, bytes) =
        raw(&client, format!("{}{}", core.lan, captions_path(&id)), None).await;
    assert_eq!(
        (status, bytes.as_slice()),
        (200, VTT.as_bytes()),
        "public clip, public captions"
    );

    let second = format!("{VTT}\n00:00:03.000 --> 00:00:04.000\nFare well.\n");
    assert_eq!(
        add(&client, base, Some(&node), &id, second.as_bytes())
            .await
            .0,
        200
    );
    assert_eq!(
        raw(&client, url.clone(), Some(&node)).await.2,
        second.as_bytes()
    );
    assert_eq!(sidecars(dir.path()).len(), 1, "replaced, not piled up");

    let (status, value) = call(
        &client,
        base,
        "DELETE",
        &captions_path(&id),
        Some(&node),
        None,
    )
    .await;
    assert_eq!(status, 200, "{value}");
    assert!(value["captions_file_name"].is_null());
    assert!(sidecars(dir.path()).is_empty());
    assert_eq!(raw(&client, url, Some(&node)).await.0, 404);
    assert_eq!(
        call(
            &client,
            base,
            "DELETE",
            &captions_path(&id),
            Some(&node),
            None
        )
        .await
        .0,
        404
    );

    assert_eq!(
        add(&client, base, Some(&node), &id, VTT.as_bytes()).await.0,
        200
    );
    let video = format!("/api/v1/ivy/videos/{id}");
    assert_eq!(
        call(&client, base, "DELETE", &video, Some(&node), None)
            .await
            .0,
        200
    );
    assert!(
        sidecars(dir.path()).is_empty(),
        "the sidecar leaves with the video"
    );
    assert_eq!(
        add(&client, base, Some(&node), &id, VTT.as_bytes()).await.0,
        404
    );
}

#[tokio::test]
async fn a_file_that_is_not_webvtt_or_is_too_big_is_refused_in_plain_words() {
    let dir = tempfile::tempdir().expect("tempdir");
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let node = node_token(dir.path());
    let id = upload(&client, base, &node, "public").await;

    let mut big = VTT.as_bytes().to_vec();
    big.resize(256 * 1024 + 1, b'a');
    let cases: [(&str, Vec<u8>); 6] = [
        (
            "subtitles of another kind",
            b"1\n00:00:00,000 --> 00:00:01,000\nhi\n".to_vec(),
        ),
        ("a run-on first word", b"WEBVTTX\n".to_vec()),
        ("a NUL byte", b"WEBVTT\n\n\0".to_vec()),
        ("not UTF-8", b"WEBVTT\n\n\xff\xfe".to_vec()),
        ("empty", Vec::new()),
        ("over the cap", big.clone()),
    ];
    for (why, bytes) in cases {
        let (status, value) = add(&client, base, Some(&node), &id, &bytes).await;
        assert_eq!(status, 400, "{why}: {value}");
        assert_eq!(value["error"], REFUSAL, "{why}");
    }
    assert!(sidecars(dir.path()).is_empty(), "nothing refused is kept");
    big.truncate(256 * 1024);
    assert_eq!(
        add(&client, base, Some(&node), &id, &big).await.0,
        200,
        "exactly at the cap"
    );
}

#[tokio::test]
async fn only_the_owner_writes_captions_and_private_or_held_ones_stay_private() {
    let dir = tempfile::tempdir().expect("tempdir");
    let now = now_unix();
    let member = seed_member(dir.path(), "capfan", now);
    let demoted = seed_member(dir.path(), "capdemoted", now);
    accounts::load_accounts_store(Some(dir.path()))
        .expect("accounts store")
        .set_demotion("capdemoted", 1, 1, now)
        .expect("demote");
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let base = &core.url;
    let node = node_token(dir.path());
    // The demoted member's own clip: only a clip's maker publishes it.
    let id = upload_on(&client, base, "/api/v1/ivy/mine", &demoted, "private").await;

    // A visitor is asked to sign in; a signed-in member is told the
    // road is the owner's (403, never counted as a wrong key).
    assert_eq!(add(&client, base, None, &id, VTT.as_bytes()).await.0, 401);
    assert_eq!(
        add(&client, base, Some(member.as_str()), &id, VTT.as_bytes())
            .await
            .0,
        403
    );
    assert_eq!(
        add(&client, base, Some(&node), &id, VTT.as_bytes()).await.0,
        200
    );
    for (token, refused) in [(None, 401), (Some(member.as_str()), 403)] {
        assert_eq!(
            call(&client, base, "DELETE", &captions_path(&id), token, None)
                .await
                .0,
            refused
        );
        assert_eq!(
            raw(&client, format!("{base}{}", captions_path(&id)), token)
                .await
                .0,
            refused
        );
    }
    let lan = format!("{}{}", core.lan, captions_path(&id));
    assert_eq!(
        raw(&client, lan.clone(), None).await.0,
        404,
        "private clip, private captions"
    );
    let posted = client
        .post(&lan)
        .json(&json!({ "file_base64": b64(VTT.as_bytes()) }))
        .send()
        .await
        .expect("LAN post");
    assert_eq!(posted.status().as_u16(), 405, "the LAN writes nothing");

    // A demoted member's publishing is born held: the LAN sees neither.
    let publish = format!("/api/v1/ivy/videos/{id}/publish");
    let body = Some(json!({ "rights_attested": true }));
    let (status, value) = call(&client, base, "POST", &publish, Some(&demoted), body).await;
    assert_eq!(status, 200, "{value}");
    assert_eq!(value["held"], true);
    assert_eq!(
        raw(&client, lan, None).await.0,
        404,
        "held clip, held captions"
    );
    assert_eq!(
        raw(
            &client,
            format!("{base}{}", captions_path(&id)),
            Some(&node)
        )
        .await
        .0,
        200
    );
}
