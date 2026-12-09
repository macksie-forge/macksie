//! LANTERN'S PUBLIC-PAGES PROXY ROAD over HTTP (Run #4, Lane 4):
//! a real Core, a local fixture page server, and no real internet.
//! Proves (a) a public page proxies through with its content
//! intact, (b) every refusal case refuses — a signed-in-looking
//! address, an own-node address, a .onion address, a non-http
//! address, and an oversized page — (c) no member auth or cookie
//! header reaches the fixture server, and (d) the fixture's
//! Set-Cookie is stripped and never reaches the member.
//!
//! The fixture stands on loopback, so the success Core is booted
//! with the lab-only `lantern_proxy_allow_loopback` config (off
//! by default in every real Core); the refusal Core is booted
//! without it, which is how the own-address refusal is proven
//! against the very same fixture address. Everything runs in a
//! tempdir; production state is never touched.

use serde_json::{Value, json};
use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

/// What the fixture server saw on its last request: (name, value)
/// header pairs, lower-cased names.
type SeenHeaders = Arc<Mutex<Vec<(String, String)>>>;

struct Fixture {
    base: String,
    seen: SeenHeaders,
}

/// A tiny HTTP server on loopback: `/public` is a small public
/// page that tries to set a cookie; `/big` is a page larger than
/// the proxy's size cap.
async fn spawn_fixture() -> Fixture {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("fixture bind");
    let port = listener.local_addr().expect("fixture address").port();
    let seen: SeenHeaders = Arc::new(Mutex::new(Vec::new()));
    let seen_task = seen.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            let seen_conn = seen_task.clone();
            tokio::spawn(async move {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let mut buf = vec![0u8; 16384];
                let Ok(read) = socket.read(&mut buf).await else {
                    return;
                };
                let request = String::from_utf8_lossy(&buf[..read]).to_string();
                let mut lines = request.lines();
                let path = lines
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("/")
                    .to_string();
                let headers: Vec<(String, String)> = lines
                    .filter_map(|line| {
                        let (name, value) = line.split_once(':')?;
                        Some((name.trim().to_ascii_lowercase(), value.trim().to_string()))
                    })
                    .collect();
                *seen_conn.lock().expect("seen lock") = headers;
                let (status, body) = if path == "/big" {
                    ("200 OK", "x".repeat(3 * 1024 * 1024))
                } else {
                    ("200 OK", "<html><title>Fixture</title><body><h1>A public page</h1><p>Carried whole.</p></body></html>".to_string())
                };
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nSet-Cookie: fixture-session=should-not-travel; Path=/\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = socket.write_all(response.as_bytes()).await;
            });
        }
    });
    Fixture {
        base: format!("http://127.0.0.1:{port}"),
        seen,
    }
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

async fn spawn_core(dir: &Path, allow_loopback: bool) -> RunningCore {
    let port = free_port().await;
    let config = json!({
        "listen_address": "127.0.0.1",
        "listen_port": port,
        "lan_enabled": false,
        "mesh_enabled": false,
        "lantern_proxy_allow_loopback": allow_loopback,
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

fn activate(
    store: &macksie_core::accounts::AccountsStore,
    name: &str,
    code: &str,
    now: u64,
) -> String {
    use base64::Engine as _;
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

fn seed_member(dir: &Path, name: &str, now: u64) -> String {
    let store = macksie_core::accounts::load_accounts_store(Some(dir)).expect("accounts store");
    store.seed_account(name, now).expect("seed account");
    let code = store.issue_code(name, now).expect("issue code");
    activate(&store, name, &code, now)
}

fn node_token(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("auth-token"))
        .expect("read the Core's auth token")
        .trim()
        .to_string()
}

/// POST the proxy road. The member-side request deliberately
/// carries the node token (the local-auth layer demands it) AND
/// a cookie, so the fixture can prove neither is forwarded.
async fn proxy(
    client: &reqwest::Client,
    core: &RunningCore,
    token: &str,
    url: &str,
) -> (u16, Value, reqwest::header::HeaderMap) {
    let response = client
        .post(format!("{}/api/v1/lantern/proxy", core.url))
        .bearer_auth(token)
        .header(reqwest::header::COOKIE, "member-session=must-not-travel")
        .json(&json!({ "url": url }))
        .send()
        .await
        .expect("proxy request");
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let body: Value = response.json().await.expect("proxy answers JSON");
    (status, body, headers)
}

#[tokio::test]
async fn a_public_page_proxies_through_with_content_intact_and_nothing_of_the_members_forwarded() {
    let dir = tempfile::tempdir().expect("tempdir");
    // Seed the lab member before boot: the Core loads its
    // accounts store once, at start.
    let member = seed_member(dir.path(), "lanternmember", now_unix());
    let core = spawn_core(dir.path(), true).await;
    let token = node_token(dir.path());
    let fixture = spawn_fixture().await;
    let client = reqwest::Client::new();

    let target = format!("{}/public", fixture.base);
    let (status, body, headers) = proxy(&client, &core, &token, &target).await;
    assert_eq!(status, 200, "proxy answer: {body}");
    assert_eq!(body["status"], 200);
    assert!(
        body["body"]
            .as_str()
            .expect("body text")
            .contains("A public page"),
        "content intact: {body}"
    );
    assert_eq!(body["url"], target);

    // (d) The fixture's Set-Cookie never reaches the member.
    assert!(
        headers.get(reqwest::header::SET_COOKIE).is_none(),
        "Set-Cookie must be stripped"
    );

    // (c) The fixture saw no Authorization, no Cookie, and no
    // session-shaped header of any kind.
    let seen = fixture.seen.lock().expect("seen lock").clone();
    assert!(!seen.is_empty(), "the fixture saw the proxy's request");
    for (name, _value) in &seen {
        assert!(
            !matches!(
                name.as_str(),
                "authorization" | "cookie" | "x-session" | "x-auth-token"
            ),
            "the fixture must never receive a member header, saw: {name}"
        );
    }
    assert!(
        seen.iter().all(|(_, value)| !value.contains(&token)),
        "the node token must never reach the fixture"
    );

    // The phone's credential shape works too: a member session
    // (seeded lab account) is accepted by the handler — and is
    // likewise never forwarded to the fixture.
    let (status, body, _) = proxy(&client, &core, &member, &target).await;
    assert_eq!(status, 200, "member-session proxy answer: {body}");
    let seen = fixture.seen.lock().expect("seen lock").clone();
    assert!(
        seen.iter().all(|(_, value)| !value.contains(&member)),
        "the member session must never reach the fixture"
    );
}

#[tokio::test]
async fn the_proxy_refuses_each_refusal_case_in_plain_words() {
    let dir = tempfile::tempdir().expect("tempdir");
    // No loopback allowance: this is the default Core every
    // member runs, and the fixture's own address must refuse.
    let core = spawn_core(dir.path(), false).await;
    let token = node_token(dir.path());
    let fixture = spawn_fixture().await;
    let client = reqwest::Client::new();
    let _ = now_unix();

    let cases: Vec<(String, &str)> = vec![
        // Signed-in-looking addresses (path and query forms).
        (
            format!(
                "{}/account",
                fixture.base.replace("127.0.0.1", "example.org")
            ),
            "signed-in",
        ),
        (
            "https://example.org/page?token=<redacted>".to_string(),
            "signed-in",
        ),
        ("https://example.org/login".to_string(), "signed-in"),
        // Macksie / own-node addresses.
        (
            "https://macksie.com/plaza".to_string(),
            "never opened through",
        ),
        (format!("{}/public", fixture.base), "own addresses"),
        ("http://192.168.1.239/".to_string(), "own addresses"),
        // .onion: Tor mode only, and this road is not Tor.
        ("http://abcdef.onion/page".to_string(), ".onion"),
        // Non-http schemes.
        ("ftp://example.org/file".to_string(), "http and https"),
        ("file:///etc/passwd".to_string(), "http and https"),
    ];
    for (url, needle) in cases {
        let (status, body, _) = proxy(&client, &core, &token, &url).await;
        assert_eq!(status, 403, "{url} must refuse, got: {body}");
        let error = body["error"].as_str().expect("plain-words error");
        assert!(
            error.contains(needle),
            "{url}: refusal should say {needle:?}, said: {error}"
        );
    }
}

#[tokio::test]
async fn an_oversized_page_refuses_instead_of_being_carried() {
    let dir = tempfile::tempdir().expect("tempdir");
    let core = spawn_core(dir.path(), true).await;
    let token = node_token(dir.path());
    let fixture = spawn_fixture().await;
    let client = reqwest::Client::new();

    let (status, body, _) = proxy(&client, &core, &token, &format!("{}/big", fixture.base)).await;
    assert_eq!(status, 403, "oversized answer: {body}");
    assert!(
        body["error"].as_str().expect("error").contains("too large"),
        "{body}"
    );
}
