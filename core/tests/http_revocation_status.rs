//! HTTP integration tests for H-07: revocation status endpoint and
//! sync propagation of revocations.

mod common;

use serde_json::Value;

/// Helper: get the server's own identity string.
async fn server_identity(core: &common::TestCore) -> String {
    let body: Value = reqwest::Client::new()
        .get(format!("{}/api/v1/identity", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/identity")
        .json()
        .await
        .expect("identity JSON");
    body["identity"].as_str().unwrap().to_string()
}

/// Helper: issue a self-grant (no relationship needed).
async fn issue_self_grant(core: &common::TestCore, resource_id: &str) -> String {
    let identity = server_identity(core).await;
    let resp = reqwest::Client::new()
        .post(format!("{}/api/v1/kin/grants", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "audience_identity": identity,
            "capability": "ComMessageSend",
            "resource_id": resource_id,
        }))
        .send()
        .await
        .expect("POST /api/v1/kin/grants");
    assert_eq!(
        resp.status(),
        reqwest::StatusCode::OK,
        "grant creation failed: {}",
        resp.text().await.unwrap_or_default()
    );
    let body: Value = resp.json().await.expect("grant JSON");
    body["grant"]["grant_id"]
        .as_str()
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn non_revoked_grant_returns_revoked_false() {
    let core = common::TestCore::spawn().await;
    let grant_id = issue_self_grant(&core, "resource-alpha").await;

    let resp = reqwest::Client::new()
        .get(format!(
            "{}/api/v1/kin/grants/{}/revocation-status",
            core.url, grant_id
        ))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET revocation-status");

    assert_eq!(resp.status(), reqwest::StatusCode::OK);
    let body: Value = resp.json().await.expect("status JSON");
    assert_eq!(body["revoked"], false);
    assert!(body["revocation_id"].is_null());
    assert!(body["revoked_at_unix"].is_null());
    assert!(body["remote_delivery"].is_null());
    assert!(body["honest_warning"].is_string());
    assert!(body["honest_warning"]
        .as_str()
        .unwrap()
        .contains("cannot erase"));
}

#[tokio::test]
async fn revoked_grant_returns_revoked_true() {
    let core = common::TestCore::spawn().await;
    let grant_id = issue_self_grant(&core, "resource-beta").await;

    let resp = reqwest::Client::new()
        .post(format!(
            "{}/api/v1/kin/grants/{}/revoke",
            core.url, grant_id
        ))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("POST revoke");
    assert_eq!(resp.status(), reqwest::StatusCode::OK);

    let resp = reqwest::Client::new()
        .get(format!(
            "{}/api/v1/kin/grants/{}/revocation-status",
            core.url, grant_id
        ))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET revocation-status");

    assert_eq!(resp.status(), reqwest::StatusCode::OK);
    let body: Value = resp.json().await.expect("status JSON");
    assert_eq!(body["revoked"], true);
    assert!(body["revocation_id"].is_string());
    assert!(body["revoked_at_unix"].is_number());
    assert!(body["honest_warning"].is_string());
}

#[tokio::test]
async fn unknown_grant_returns_404() {
    let core = common::TestCore::spawn().await;

    let resp = reqwest::Client::new()
        .get(format!(
            "{}/api/v1/kin/grants/nonexistent-grant-id/revocation-status",
            core.url
        ))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET revocation-status for nonexistent grant");

    assert_eq!(resp.status(), reqwest::StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn revocation_status_without_auth_is_rejected() {
    let core = common::TestCore::spawn().await;

    let resp = reqwest::Client::new()
        .get(format!(
            "{}/api/v1/kin/grants/some-grant/revocation-status",
            core.url
        ))
        .send()
        .await
        .expect("GET without auth");

    assert_eq!(resp.status(), reqwest::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn honest_warning_always_present_even_when_not_revoked() {
    let core = common::TestCore::spawn().await;
    let grant_id = issue_self_grant(&core, "resource-gamma").await;

    let resp = reqwest::Client::new()
        .get(format!(
            "{}/api/v1/kin/grants/{}/revocation-status",
            core.url, grant_id
        ))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET revocation-status");

    let body: Value = resp.json().await.expect("status JSON");
    assert!(
        body.get("honest_warning").is_some(),
        "honest_warning must always be present"
    );
}

#[tokio::test]
async fn self_grant_revocation_shows_no_remote_delivery() {
    let core = common::TestCore::spawn().await;
    let grant_id = issue_self_grant(&core, "resource-delta").await;

    let resp = reqwest::Client::new()
        .post(format!(
            "{}/api/v1/kin/grants/{}/revoke",
            core.url, grant_id
        ))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("POST revoke");
    assert_eq!(resp.status(), reqwest::StatusCode::OK);

    let resp = reqwest::Client::new()
        .get(format!(
            "{}/api/v1/kin/grants/{}/revocation-status",
            core.url, grant_id
        ))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET revocation-status");

    let body: Value = resp.json().await.expect("status JSON");
    assert_eq!(body["revoked"], true);
    assert!(
        body["remote_delivery"].is_null(),
        "self-grant revocation should not have remote_delivery"
    );
}

#[tokio::test]
async fn multiple_grants_independent_revocation_status() {
    let core = common::TestCore::spawn().await;
    let grant1 = issue_self_grant(&core, "resource-epsilon").await;
    let grant2 = issue_self_grant(&core, "resource-zeta").await;

    let resp = reqwest::Client::new()
        .post(format!(
            "{}/api/v1/kin/grants/{}/revoke",
            core.url, grant1
        ))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("POST revoke grant1");
    assert_eq!(resp.status(), reqwest::StatusCode::OK);

    let resp = reqwest::Client::new()
        .get(format!(
            "{}/api/v1/kin/grants/{}/revocation-status",
            core.url, grant1
        ))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET status grant1");
    let body: Value = resp.json().await.expect("status JSON");
    assert_eq!(body["revoked"], true);

    let resp = reqwest::Client::new()
        .get(format!(
            "{}/api/v1/kin/grants/{}/revocation-status",
            core.url, grant2
        ))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET status grant2");
    let body: Value = resp.json().await.expect("status JSON");
    assert_eq!(body["revoked"], false);
}
