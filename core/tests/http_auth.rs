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
async fn health_probes_stay_open() {
    let core = common::TestCore::spawn().await;
    for path in ["/health", "/api/v1/health"] {
        let response = reqwest::get(format!("{}{path}", core.url))
            .await
            .expect(&format!("GET {path} without token"));
        assert_eq!(response.status(), StatusCode::OK, "{path} must stay probe-able");
    }
}

#[tokio::test]
async fn dashboard_page_carries_the_token_to_its_own_javascript() {
    let core = common::TestCore::spawn().await;
    let token = core.token();

    let response = reqwest::get(core.url.clone())
        .await
        .expect("GET / without token");
    assert_eq!(response.status(), StatusCode::OK);
    let text = response.text().await.expect("dashboard HTML");

    // The token is rendered into the page so the dashboard's own JS can
    // authenticate. A cross-origin attacker page cannot read it (SOP).
    assert!(
        text.contains(&format!("window.MACKSIE_AUTH_TOKEN = \"{token}\"")),
        "dashboard must embed the exact token for its own JavaScript"
    );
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
    let reloaded = std::fs::read_to_string(
        core.state_dir_path().join("auth-token"),
    )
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
    assert_eq!(mode & 0o777, 0o600, "auth token must be readable only by the owner");
}
