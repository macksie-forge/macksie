//! The read-only Herald page (app-gaps brief 11, Branch A): served by the
//! Core's LAN listener from the published-only roads. No drafts, every
//! stored word escaped, and nothing of it on the owner's local router.

use serde_json::{Value, json};
use std::{path::Path, time::Duration};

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

fn node_token(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("auth-token"))
        .expect("read the Core's auth token")
        .trim()
        .to_string()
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

async fn draft(
    client: &reqwest::Client,
    base: &str,
    node: &str,
    title: &str,
    body: &str,
) -> String {
    let request = json!({ "kind": "article", "title": title, "summary": "A summary <b>here</b>", "body": body });
    let (status, value) = call(
        client,
        base,
        "POST",
        "/api/v1/herald/publications",
        Some(node),
        Some(request),
    )
    .await;
    assert_eq!(status, 200, "draft: {value}");
    value["publication_id"].as_str().expect("id").to_string()
}

async fn set(client: &reqwest::Client, base: &str, node: &str, id: &str, verb: &str) {
    let path = format!("/api/v1/herald/publications/{id}/{verb}");
    let (status, value) = call(client, base, "POST", &path, Some(node), Some(json!({}))).await;
    assert_eq!(status, 200, "{verb}: {value}");
}

async fn page(client: &reqwest::Client, url: String) -> (u16, String, String) {
    let response = client.get(url).send().await.expect("request");
    let status = response.status().as_u16();
    let header = |name: &str| {
        response
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_string()
    };
    let kind = header("content-type");
    (status, kind, response.text().await.expect("text"))
}

const SCOPE: &str = "Published on this computer. This page is visible on this network only.";

#[tokio::test]
async fn the_page_shows_published_work_only_and_unpublishing_takes_it_down() {
    let dir = tempfile::tempdir().expect("tempdir");
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let node = node_token(dir.path());
    let (base, lan) = (&core.url, &core.lan);

    let (status, kind, html) = page(&client, format!("{lan}/herald")).await;
    assert_eq!(status, 200);
    assert!(kind.starts_with("text/html"), "{kind}");
    assert!(html.contains(SCOPE));
    assert!(html.contains("Nothing has been published yet."));
    assert!(html.contains("Comments are for members, in the app."));
    assert!(html.contains("href=\"/api/v1/herald/feed.xml\""));

    let shown = draft(&client, base, &node, "The open road", "First.\n\nSecond.").await;
    let hidden = draft(&client, base, &node, "Secret draft", "Not yet.").await;
    set(&client, base, &node, &shown, "publish").await;

    let (_, _, list) = page(&client, format!("{lan}/herald")).await;
    assert!(list.contains("The open road"));
    assert!(list.contains("Article · "));
    assert!(list.contains("with this node&apos;s key") || list.contains("with this node's key"));
    assert!(!list.contains("Secret draft") && !list.contains(&hidden));

    let (status, _, detail) = page(&client, format!("{lan}/herald/{shown}")).await;
    assert_eq!(status, 200);
    assert!(detail.contains(SCOPE));
    assert!(detail.contains("<p>First.</p><p>Second.</p>"));

    let (status, _, detail) = page(&client, format!("{lan}/herald/{hidden}")).await;
    assert_eq!(status, 404, "a draft is not here, even by its id");
    assert!(!detail.contains("Secret draft") && !detail.contains("Not yet."));
    assert_eq!(
        page(&client, format!("{lan}/herald/no-such-id")).await.0,
        404
    );

    set(&client, base, &node, &shown, "unpublish").await;
    assert!(
        !page(&client, format!("{lan}/herald"))
            .await
            .2
            .contains("The open road")
    );
    assert_eq!(page(&client, format!("{lan}/herald/{shown}")).await.0, 404);
}

#[tokio::test]
async fn stored_words_are_text_never_markup() {
    let dir = tempfile::tempdir().expect("tempdir");
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let node = node_token(dir.path());
    let id = draft(
        &client,
        &core.url,
        &node,
        "<script>alert(1)</script>",
        "<img src=x onerror=alert(2)> & \"quoted\"",
    )
    .await;
    set(&client, &core.url, &node, &id, "publish").await;
    for path in ["/herald".to_string(), format!("/herald/{id}")] {
        let (_, _, html) = page(&client, format!("{}{path}", core.lan)).await;
        assert!(
            !html.contains("<script>") && !html.contains("<img") && !html.contains("<b>"),
            "{html}"
        );
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    }
}

#[tokio::test]
async fn the_page_stands_on_the_lan_listener_and_not_on_the_local_one() {
    let dir = tempfile::tempdir().expect("tempdir");
    let core = spawn_core(dir.path()).await;
    let client = reqwest::Client::new();
    let node = node_token(dir.path());
    let local = client
        .get(format!("{}/herald", core.url))
        .bearer_auth(&node)
        .send()
        .await
        .expect("local");
    assert!(!local.text().await.expect("text").contains(SCOPE));
    assert_eq!(page(&client, format!("{}/herald", core.lan)).await.0, 200);
}
