//! HTTP integration tests for the local API bearer token (P3): the local
//! listener refuses every protected route without a valid token, the
//! dashboard page is the token carrier, rotation invalidates the old token
//! immediately, and the token file is stored at 0600.

mod common;

use reqwest::StatusCode;

#[tokio::test]
async fn protected_routes_refuse_missing_or_wrong_token() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();
    let identity_url = format!("{}/api/v1/identity", core.url);

    // No token at all: 401, fail closed.
    let missing = client
        .get(&identity_url)
        .send()
        .await
        .expect("GET /api/v1/identity without token");
    assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);

    // Wrong token: 401.
    let wrong = client
        .get(&identity_url)
        .bearer_auth("not-the-token")
        .send()
        .await
        .expect("GET /api/v1/identity with wrong token");
    assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);

    // Right token: 200.
    let right = client
        .get(&identity_url)
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/identity with correct token");
    assert_eq!(right.status(), StatusCode::OK);
}

#[tokio::test]
async fn mutating_routes_also_require_the_token() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::Client::new()
        .post(format!("{}/api/v1/pairing/start", core.url))
        .send()
        .await
        .expect("POST /api/v1/pairing/start without token");

    assert_eq!(
        response.status(),
        StatusCode::UNAUTHORIZED,
        "writes to the local API must not be possible without the token"
    );
}

#[tokio::test]
async fn local_outbound_federation_send_is_not_auth_exempt() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::Client::new()
        .post(format!("{}/api/v1/federation/send", core.url))
        .json(&serde_json::json!({}))
        .send()
        .await
        .expect("POST /api/v1/federation/send without token");

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn lan_plaza_is_read_only_and_cannot_sign_for_anonymous_callers() {
    let core = common::TestCore::spawn_with_lan().await;
    let lan_url = core.lan_url.as_ref().expect("LAN URL");
    let client = reqwest::Client::new();

    let read = client
        .get(format!("{lan_url}/api/v1/plaza/topics"))
        .send()
        .await
        .expect("read public Plaza topics");
    assert_eq!(read.status(), StatusCode::OK);

    let write = client
        .post(format!("{lan_url}/api/v1/plaza/topics"))
        .json(&serde_json::json!({ "name": "forged", "rules": "none" }))
        .send()
        .await
        .expect("attempt anonymous Plaza write");
    assert_eq!(
        write.status(),
        StatusCode::METHOD_NOT_ALLOWED,
        "the LAN listener must never sign an anonymous Plaza mutation"
    );
}

#[tokio::test]
async fn lan_listener_does_not_enumerate_private_topology() {
    let core = common::TestCore::spawn_with_lan().await;
    let lan_url = core.lan_url.as_ref().expect("LAN URL");
    let client = reqwest::Client::new();

    let peers = client
        .get(format!("{lan_url}/api/v1/mesh/peers"))
        .send()
        .await
        .expect("GET LAN mesh peers");
    assert_eq!(peers.status(), StatusCode::NOT_FOUND);

    let discovery = client
        .post(format!("{lan_url}/api/v1/protocol/discover"))
        .json(&serde_json::json!({ "wards": ["beacon"] }))
        .send()
        .await
        .expect("POST LAN protocol discovery");
    assert_eq!(discovery.status(), StatusCode::NOT_FOUND);

    let iptv = client
        .post(format!("{lan_url}/api/v1/iptv/catalog"))
        .json(&serde_json::json!({
            "server": "https://example.com",
            "username": "nobody",
            "password": "nothing"
        }))
        .send()
        .await
        .expect("POST LAN IPTV catalog");
    assert_eq!(iptv.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn health_probes_stay_open() {
    let core = common::TestCore::spawn().await;
    for path in ["/health", "/api/v1/health"] {
        let response = reqwest::get(format!("{}{path}", core.url))
            .await
            .unwrap_or_else(|_| panic!("GET {path} without token"));
        assert_eq!(
            response.status(),
            StatusCode::OK,
            "{path} must stay probe-able"
        );
    }
}

#[tokio::test]
async fn dashboard_page_never_carries_the_token_to_javascript() {
    let core = common::TestCore::spawn().await;
    let token = core.token();

    let response = reqwest::get(core.url.clone())
        .await
        .expect("GET / without token");
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(reqwest::header::CACHE_CONTROL),
        Some(&reqwest::header::HeaderValue::from_static(
            "no-store, max-age=0"
        ))
    );
    let text = response.text().await.expect("dashboard HTML");

    // An unauthenticated GET / is readable by any local process, so it must
    // carry no bearer token, in any encoding, anywhere in the body.
    assert!(
        !text.contains(token.as_str()),
        "unauthenticated dashboard must not contain the auth token"
    );
    assert!(
        !text.contains("window.MACKSIE_AUTH_TOKEN ="),
        "unauthenticated dashboard must not assign a bearer token"
    );
}

/// H-02: the IPTV page used to be auth-exempt and unconditionally injected
/// the bearer token into its JavaScript. Both are now fixed — the page
/// requires a valid token like every other non-exempt route.
#[tokio::test]
async fn iptv_page_requires_auth() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();

    // No token: 401.
    let unauthed = client
        .get(format!("{}/iptv", core.url))
        .send()
        .await
        .expect("GET /iptv without token");
    assert_eq!(
        unauthed.status(),
        StatusCode::UNAUTHORIZED,
        "/iptv must require a bearer token"
    );

    // Valid token: 200, and the page must NOT embed the token.
    let authed = client
        .get(format!("{}/iptv", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /iptv with token");
    assert_eq!(authed.status(), StatusCode::OK);
    let body = authed.text().await.expect("IPTV HTML");
    assert!(
        !body.contains("window.MACKSIE_AUTH_TOKEN ="),
        "IPTV page must not assign the bearer token even when authenticated"
    );
}

#[tokio::test]
async fn local_listener_rejects_dns_rebinding_host_before_serving_token() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::Client::new()
        .get(core.url.clone())
        .header(reqwest::header::HOST, "attacker.example:7331")
        .send()
        .await
        .expect("GET dashboard with attacker Host");

    assert_eq!(response.status(), StatusCode::MISDIRECTED_REQUEST);
    let body = response.text().await.expect("rejection body");
    assert!(!body.contains("MACKSIE_AUTH_TOKEN"));
}

#[tokio::test]
async fn rotation_invalidates_the_old_token_immediately() {
    let core = common::TestCore::spawn().await;
    let old_token = core.token();
    let client = reqwest::Client::new();

    let response = client
        .post(format!("{}/api/v1/auth/rotate", core.url))
        .bearer_auth(&old_token)
        .send()
        .await
        .expect("POST /api/v1/auth/rotate");
    assert_eq!(response.status(), StatusCode::OK);
    let body: serde_json::Value = response.json().await.expect("rotate JSON");
    let new_token = body["token"].as_str().expect("rotated token").to_string();

    assert_ne!(new_token, old_token, "rotation must produce a fresh token");

    // Old token dead, new token live — no grace period.
    let with_old = client
        .get(format!("{}/api/v1/identity", core.url))
        .bearer_auth(&old_token)
        .send()
        .await
        .expect("GET with old token");
    assert_eq!(with_old.status(), StatusCode::UNAUTHORIZED);

    let with_new = client
        .get(format!("{}/api/v1/identity", core.url))
        .bearer_auth(&new_token)
        .send()
        .await
        .expect("GET with new token");
    assert_eq!(with_new.status(), StatusCode::OK);

    // The new token is durable across a restart (reload from disk).
    let reloaded = std::fs::read_to_string(core.state_dir_path().join("auth-token"))
        .expect("reload rotated token");
    assert_eq!(reloaded.trim(), new_token);
}

#[tokio::test]
async fn rotation_requires_the_current_token() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::Client::new()
        .post(format!("{}/api/v1/auth/rotate", core.url))
        .send()
        .await
        .expect("POST /api/v1/auth/rotate without token");

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn token_file_is_owner_only() {
    let core = common::TestCore::spawn().await;
    let path = core.state_dir_path().join("auth-token");
    use std::os::unix::fs::PermissionsExt;

    let mode = std::fs::metadata(&path)
        .expect("token file metadata")
        .permissions()
        .mode();
    assert_eq!(
        mode & 0o777,
        0o600,
        "auth token must be readable only by the owner"
    );
}

#[tokio::test]
async fn lan_rate_limit_returns_retry_after() {
    let core = common::TestCore::spawn_with_lan().await;
    let url = format!("{}/api/v1/health", core.lan_url.as_ref().expect("LAN URL"));
    let client = reqwest::Client::new();

    for _ in 0..240 {
        let response = client.get(&url).send().await.expect("allowed LAN request");
        assert_eq!(response.status(), StatusCode::OK);
    }

    let limited = client.get(&url).send().await.expect("rate-limited request");
    assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(
        limited
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .is_some()
    );
}
