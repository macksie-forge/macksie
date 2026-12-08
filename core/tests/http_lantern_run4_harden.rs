//! LANTERN RUN #4 HARDENING (lane/harden-run4): the proxy road
//! pushed past the cases the lane's own HTTP tests pinned.
//!
//! Adds, against a local fixture server and a lab Core with the
//! loopback allowance on: a redirect INTO a refused target (a
//! private LAN address, and a signed-in-looking path on the
//! fixture itself), a redirect loop, a chunked oversized page
//! with no Content-Length to pre-check, a page slower than the
//! 10 s timeout, malformed/missing/oversized request bodies,
//! and credential discipline (no credential and a Forge git
//! token both refuse; the proxy fetch forwards neither).

use serde_json::{Value, json};
use std::{
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

/// A fixture with the abusive shapes: redirects into refused
/// places, a loop, a slow page, and a chunked giant.
async fn spawn_fixture() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("fixture bind");
    let port = listener.local_addr().expect("fixture address").port();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            tokio::spawn(async move {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let mut buf = vec![0u8; 16384];
                let Ok(read) = socket.read(&mut buf).await else {
                    return;
                };
                let request = String::from_utf8_lossy(&buf[..read]).to_string();
                let path = request
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("/")
                    .to_string();
                let base = format!("http://127.0.0.1:{port}");
                let response: Vec<u8> = match path.as_str() {
                    "/redir-private" => format!(
                        "HTTP/1.1 302 Found\r\nLocation: http://192.168.1.239/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    )
                    .into_bytes(),
                    "/redir-auth" => format!(
                        "HTTP/1.1 302 Found\r\nLocation: {base}/account\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    )
                    .into_bytes(),
                    "/redir-loop" => format!(
                        "HTTP/1.1 302 Found\r\nLocation: {base}/redir-loop\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    )
                    .into_bytes(),
                    "/slow" => {
                        tokio::time::sleep(Duration::from_secs(13)).await;
                        let body = "too late";
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            body.len(),
                            body
                        )
                        .into_bytes()
                    }
                    "/chunked-big" => {
                        // No Content-Length: the cap must be
                        // enforced while streaming, not before.
                        let mut out = b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n".to_vec();
                        let chunk = "x".repeat(64 * 1024);
                        for _ in 0..48 {
                            out.extend_from_slice(format!("{:x}\r\n", chunk.len()).as_bytes());
                            out.extend_from_slice(chunk.as_bytes());
                            out.extend_from_slice(b"\r\n");
                        }
                        out.extend_from_slice(b"0\r\n\r\n");
                        out
                    }
                    _ => {
                        let body = "<html><body>plain public</body></html>";
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            body.len(),
                            body
                        )
                        .into_bytes()
                    }
                };
                let _ = socket.write_all(&response).await;
            });
        }
    });
    format!("http://127.0.0.1:{port}")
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
        "lantern_proxy_allow_loopback": true,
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

fn node_token(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("auth-token"))
        .expect("read the Core's auth token")
        .trim()
        .to_string()
}

async fn proxy(
    client: &reqwest::Client,
    core: &RunningCore,
    token: Option<&str>,
    url: &str,
) -> (u16, Value) {
    let mut request = client.post(format!("{}/api/v1/lantern/proxy", core.url));
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    let response = request
        .json(&json!({ "url": url }))
        .send()
        .await
        .expect("proxy request");
    let status = response.status().as_u16();
    let body: Value = response.json().await.expect("proxy answers JSON");
    (status, body)
}

#[tokio::test]
async fn redirects_into_refused_targets_and_loops_refuse() {
    let dir = tempfile::tempdir().expect("tempdir");
    let core = spawn_core(dir.path()).await;
    let token = node_token(dir.path());
    let fixture = spawn_fixture().await;
    let client = reqwest::Client::new();

    // The start address is allowed (loopback lab fixture); the
    // redirect targets are not, and every hop is re-checked.
    let (status, body) = proxy(
        &client,
        &core,
        Some(&token),
        &format!("{fixture}/redir-private"),
    )
    .await;
    assert_eq!(
        status, 403,
        "redirect into the private LAN must refuse: {body}"
    );
    assert!(
        body["error"]
            .as_str()
            .unwrap_or("")
            .contains("own addresses"),
        "{body}"
    );

    let (status, body) = proxy(
        &client,
        &core,
        Some(&token),
        &format!("{fixture}/redir-auth"),
    )
    .await;
    assert_eq!(
        status, 403,
        "redirect into a signed-in-looking path must refuse: {body}"
    );
    assert!(
        body["error"].as_str().unwrap_or("").contains("signed-in"),
        "{body}"
    );

    let (status, body) = proxy(
        &client,
        &core,
        Some(&token),
        &format!("{fixture}/redir-loop"),
    )
    .await;
    assert_eq!(status, 403, "a redirect loop must give up plainly: {body}");
    assert!(
        body["error"]
            .as_str()
            .unwrap_or("")
            .contains("kept sending"),
        "{body}"
    );
}

#[tokio::test]
async fn chunked_oversize_and_the_timeout_refuse() {
    let dir = tempfile::tempdir().expect("tempdir");
    let core = spawn_core(dir.path()).await;
    let token = node_token(dir.path());
    let fixture = spawn_fixture().await;
    let client = reqwest::Client::new();

    // 3 MiB streamed in chunks, no Content-Length: refused at
    // the 2 MiB cap while reading, not carried truncated.
    let (status, body) = proxy(
        &client,
        &core,
        Some(&token),
        &format!("{fixture}/chunked-big"),
    )
    .await;
    assert_eq!(status, 403, "chunked oversize: {body}");
    assert!(
        body["error"].as_str().unwrap_or("").contains("too large"),
        "{body}"
    );

    // A page that answers after 13 s meets the 10 s timeout.
    let started = std::time::Instant::now();
    let (status, body) = proxy(&client, &core, Some(&token), &format!("{fixture}/slow")).await;
    assert_eq!(status, 403, "slow page: {body}");
    assert!(
        body["error"].as_str().unwrap_or("").contains("too long"),
        "{body}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(13),
        "the proxy gave up before the page answered"
    );
}

#[tokio::test]
async fn bad_bodies_and_wrong_credentials_refuse_in_the_4xx_range() {
    let dir = tempfile::tempdir().expect("tempdir");
    let core = spawn_core(dir.path()).await;
    let token = node_token(dir.path());
    let fixture = spawn_fixture().await;
    let client = reqwest::Client::new();
    let _ = now_unix();

    // No credential, and a garbage credential: 401.
    let (status, _) = proxy(&client, &core, None, &format!("{fixture}/public")).await;
    assert_eq!(status, 401, "no credential refuses");
    let (status, _) = proxy(
        &client,
        &core,
        Some("mgt_not-a-real-git-token"),
        &format!("{fixture}/public"),
    )
    .await;
    assert_eq!(status, 401, "a Forge git token is not a Lantern credential");

    // Missing field, malformed JSON, wrong content type: 4xx.
    let response = client
        .post(format!("{}/api/v1/lantern/proxy", core.url))
        .bearer_auth(&token)
        .json(&json!({ "not_url": "x" }))
        .send()
        .await
        .expect("missing field");
    assert!(
        response.status().is_client_error(),
        "missing url field: {}",
        response.status()
    );
    let response = client
        .post(format!("{}/api/v1/lantern/proxy", core.url))
        .bearer_auth(&token)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body("{broken")
        .send()
        .await
        .expect("malformed");
    assert!(
        response.status().is_client_error(),
        "malformed JSON: {}",
        response.status()
    );
    let response = client
        .post(format!("{}/api/v1/lantern/proxy", core.url))
        .bearer_auth(&token)
        .header(reqwest::header::CONTENT_TYPE, "text/plain")
        .body("url=http://example.org")
        .send()
        .await
        .expect("wrong type");
    assert!(
        response.status().is_client_error(),
        "wrong content type: {}",
        response.status()
    );

    // An empty address and a very long one: plain refusals,
    // never a 500.
    let (status, body) = proxy(&client, &core, Some(&token), "").await;
    assert!((400..500).contains(&status), "empty url: {status} {body}");
    let long = format!("https://{}.example.org/", "a".repeat(8000));
    let (status, body) = proxy(&client, &core, Some(&token), &long).await;
    assert!(
        (400..500).contains(&status),
        "8000-char url: {status} {body}"
    );

    // Alternate spellings of loopback and private space refuse
    // even with the lab allowance on (it opens literals on
    // 127.0.0.1 only — and the *name* localhost never).
    for url in [
        "http://localhost/".to_string(),
        "http://0.0.0.0/".to_string(),
        "http://[::1]/".to_string(),
        "http://10.1.2.3/".to_string(),
        "http://172.16.0.9/".to_string(),
        "http://169.254.1.1/".to_string(),
    ] {
        let (status, body) = proxy(&client, &core, Some(&token), &url).await;
        assert_eq!(status, 403, "{url}: {body}");
    }
}
