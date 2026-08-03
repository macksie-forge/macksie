//! HTTP integration tests for the system/dashboard endpoints: health,
//! identity, device, network, the local root page, and the message inbox —
//! all exercised through the real HTTP stack on a throwaway state dir.

mod common;

use serde_json::Value;

#[tokio::test]
async fn health_reports_ok_and_version() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::get(format!("{}/api/v1/health", core.url))
        .await
        .expect("GET /api/v1/health");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("health JSON");

    assert_eq!(body["status"], "ok");
    assert_eq!(body["service"], "macksie-core");
    assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));
}

#[tokio::test]
async fn identity_endpoint_returns_configured_identity() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::Client::new()
        .get(format!("{}/api/v1/identity", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/identity");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("identity JSON");

    assert!(body["identity"].is_string());
    let id_str = body["identity"].as_str().unwrap();
    assert!(
        id_str.ends_with(".macksie.com") || id_str.ends_with(".macksie.local"),
        "identity should be either registered (.macksie.com) or starter (.macksie.local), got: {id_str}"
    );
    assert!(body["node_name"].is_string());
}

#[tokio::test]
async fn device_endpoint_returns_registered_device() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::Client::new()
        .get(format!("{}/api/v1/device", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/device");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("device JSON");

    assert_eq!(body["device_type"], "linux-desktop");
    assert!(body["device_id"].is_string());
}

#[tokio::test]
async fn network_reports_lan_disabled() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::Client::new()
        .get(format!("{}/api/v1/network", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/network");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("network JSON");

    assert_eq!(body["lan_enabled"], false);
}

#[tokio::test]
async fn messages_starts_empty() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::Client::new()
        .get(format!("{}/api/v1/messages", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/messages");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("messages JSON");

    assert_eq!(body.as_array().expect("messages array").len(), 0);
}

#[tokio::test]
async fn local_root_serves_the_dashboard_html_without_a_token() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::get(core.url.clone()).await.expect("GET /");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let text = response.text().await.expect("dashboard HTML");

    assert!(text.contains("<!doctype html>") || text.contains("<html"));
    // The dashboard page is not a token carrier. Authentication happens in
    // the desktop application's Rust layer, never in page JavaScript.
    assert!(!text.contains(core.token().as_str()));
}

#[tokio::test]
#[ignore = "requires TLS fixture files in core/tests/fixtures/"]
async fn tls_lan_listener_serves_https_and_rejects_plaintext() {
    let core = common::TestCore::spawn_with_tls_lan().await;
    let tls_url = core.lan_url.as_ref().expect("TLS LAN URL");
    let fixture_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let fingerprint = macksie_core::tls::load(
        &fixture_dir.join("tls-test-cert.pem"),
        &fixture_dir.join("tls-test-key.pem"),
    )
    .expect("load TLS fixture")
    .certificate_sha256;
    let client = macksie_core::tls::pinned_http_client(&fingerprint).expect("pinned TLS client");

    let secure = client
        .get(format!("{tls_url}/api/v1/health"))
        .send()
        .await
        .expect("HTTPS health request");
    assert_eq!(secure.status(), reqwest::StatusCode::OK);

    let wrong_pin = macksie_core::tls::pinned_http_client(&"00".repeat(32))
        .expect("wrong-pin client still builds");
    assert!(
        wrong_pin
            .get(format!("{tls_url}/api/v1/health"))
            .send()
            .await
            .is_err(),
        "a different certificate fingerprint must fail the TLS handshake"
    );

    let plaintext_url = tls_url.replacen("https://", "http://", 1);
    assert!(
        reqwest::get(format!("{plaintext_url}/api/v1/health"))
            .await
            .is_err(),
        "TLS listener must not accept plaintext HTTP"
    );
}

#[tokio::test]
async fn stop_shuts_the_server_down() {
    let core = common::TestCore::spawn().await;
    let address = core.url.trim_start_matches("http://").to_string();
    core.stop().await;

    for _ in 0..100 {
        if tokio::net::TcpStream::connect(&address).await.is_err() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("{address} still accepting connections after stop");
}
