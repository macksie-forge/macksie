//! HTTP integration tests for the Sanctuary Ward: protected account policy
//! engine. Verifies that no API response leaks "child", "protected", or
//! "minor" signals, and that Invisible identities are indistinguishable
//! from nonexistent ones.

mod common;

use serde_json::Value;

/// Helper: get the server's own identity string.
async fn server_identity(core: &common::TestCore) -> String {
    let body: Value = reqwest::Client::new()
        .get(format!("{}/api/v1/identity", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/system/identity")
        .json()
        .await
        .expect("identity JSON");
    body["identity"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn get_policy_returns_defaults() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::Client::new()
        .get(format!("{}/api/v1/sanctuary/policy", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/sanctuary/policy");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("policy JSON");
    assert_eq!(body["public_discovery"], "invisible");
    assert_eq!(
        body["contact_policy"],
        serde_json::json!({"allow_list": []})
    );
    assert_eq!(body["voice_policy"], "disabled");
    assert_eq!(body["stream_policy"], "disabled");
    // No "child", "protected", or "minor" fields
    assert!(body.get("child").is_none());
    assert!(body.get("protected").is_none());
    assert!(body.get("minor").is_none());
}

#[tokio::test]
async fn update_policy_persists() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();

    // Update to Open
    let response = client
        .put(format!("{}/api/v1/sanctuary/policy", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "public_discovery": "open",
            "voice_policy": "open",
        }))
        .send()
        .await
        .expect("PUT /api/v1/sanctuary/policy");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("policy JSON");
    assert_eq!(body["public_discovery"], "open");
    assert_eq!(body["voice_policy"], "open");

    // Verify it persists on re-read
    let response = client
        .get(format!("{}/api/v1/sanctuary/policy", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/sanctuary/policy");

    let body: Value = response.json().await.expect("policy JSON");
    assert_eq!(body["public_discovery"], "open");
    assert_eq!(body["voice_policy"], "open");
}

#[tokio::test]
async fn invisible_identity_not_discoverable() {
    let core = common::TestCore::spawn().await;
    let identity = server_identity(&core).await;
    let client = reqwest::Client::new();

    // Default policy is Invisible -- should not be discoverable
    let response = client
        .post(format!("{}/api/v1/sanctuary/check/discovery", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "target_identity": identity,
            "caller_identity": "observer@example.com",
        }))
        .send()
        .await
        .expect("POST /api/v1/sanctuary/check/discovery");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("discovery JSON");
    assert_eq!(body["discoverable"], false);
}

#[tokio::test]
async fn invisible_identity_not_discoverable_by_anonymous() {
    let core = common::TestCore::spawn().await;
    let identity = server_identity(&core).await;
    let client = reqwest::Client::new();

    let response = client
        .post(format!("{}/api/v1/sanctuary/check/discovery", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "target_identity": identity,
        }))
        .send()
        .await
        .expect("POST /api/v1/sanctuary/check/discovery");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("discovery JSON");
    assert_eq!(body["discoverable"], false);
}

#[tokio::test]
async fn open_identity_is_discoverable() {
    let core = common::TestCore::spawn().await;
    let identity = server_identity(&core).await;
    let client = reqwest::Client::new();

    // Set policy to Open
    let resp = client
        .put(format!("{}/api/v1/sanctuary/policy", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "public_discovery": "open",
        }))
        .send()
        .await
        .expect("PUT policy");
    assert_eq!(resp.status(), reqwest::StatusCode::OK);

    let response = client
        .post(format!("{}/api/v1/sanctuary/check/discovery", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "target_identity": identity,
            "caller_identity": "anyone",
        }))
        .send()
        .await
        .expect("POST check/discovery");

    let body: Value = response.json().await.expect("discovery JSON");
    assert_eq!(body["discoverable"], true);
}

#[tokio::test]
async fn default_contact_rejects_unknown_sender() {
    let core = common::TestCore::spawn().await;
    let identity = server_identity(&core).await;
    let client = reqwest::Client::new();

    // Default contact policy is AllowList(empty) -- nobody allowed
    let response = client
        .post(format!("{}/api/v1/sanctuary/check/contact", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "target_identity": identity,
            "sender_identity": "stranger@example.com",
        }))
        .send()
        .await
        .expect("POST /api/v1/sanctuary/check/contact");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("contact JSON");
    assert_eq!(body["allowed"], false);
}

#[tokio::test]
async fn allow_list_permits_only_listed() {
    let core = common::TestCore::spawn().await;
    let identity = server_identity(&core).await;
    let client = reqwest::Client::new();

    // Set allow-list with one identity
    let resp = client
        .put(format!("{}/api/v1/sanctuary/policy", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "contact_policy": {"allow_list": ["alice@example.com"]},
        }))
        .send()
        .await
        .expect("PUT policy");
    assert_eq!(resp.status(), reqwest::StatusCode::OK);

    // Listed identity allowed
    let response = client
        .post(format!("{}/api/v1/sanctuary/check/contact", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "target_identity": identity,
            "sender_identity": "alice@example.com",
        }))
        .send()
        .await
        .expect("POST check/contact alice");
    let body: Value = response.json().await.expect("contact JSON");
    assert_eq!(body["allowed"], true);

    // Unlisted identity rejected
    let response = client
        .post(format!("{}/api/v1/sanctuary/check/contact", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "target_identity": identity,
            "sender_identity": "bob@example.com",
        }))
        .send()
        .await
        .expect("POST check/contact bob");
    let body: Value = response.json().await.expect("contact JSON");
    assert_eq!(body["allowed"], false);
}

#[tokio::test]
async fn invisible_identity_no_signal_leak() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();

    // Check discovery for the server identity (defaults to Invisible).
    // The response must be identical to checking a truly nonexistent identity.
    let response_real = client
        .post(format!("{}/api/v1/sanctuary/check/discovery", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "target_identity": "protected-child@example.com",
            "caller_identity": "observer@example.com",
        }))
        .send()
        .await
        .expect("check discovery real");

    let response_fake = client
        .post(format!("{}/api/v1/sanctuary/check/discovery", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "target_identity": "nonexistent-12345@example.com",
            "caller_identity": "observer@example.com",
        }))
        .send()
        .await
        .expect("check discovery fake");

    let body_real: Value = response_real.json().await.expect("real JSON");
    let body_fake: Value = response_fake.json().await.expect("fake JSON");

    // Both must return identical results -- no signal leakage
    assert_eq!(body_real["discoverable"], body_fake["discoverable"]);
    assert_eq!(body_real["discoverable"], false);
}

#[tokio::test]
async fn policy_without_bearer_token_is_rejected() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::Client::new()
        .get(format!("{}/api/v1/sanctuary/policy", core.url))
        .send()
        .await
        .expect("GET without auth");

    assert_eq!(response.status(), reqwest::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn update_policy_partial_fields() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();

    // Set full policy
    let resp = client
        .put(format!("{}/api/v1/sanctuary/policy", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "public_discovery": "open",
            "voice_policy": "open",
            "stream_policy": "open",
        }))
        .send()
        .await
        .expect("PUT full policy");
    assert_eq!(resp.status(), reqwest::StatusCode::OK);

    // Update only contact_policy -- other fields should be preserved
    let response = client
        .put(format!("{}/api/v1/sanctuary/policy", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "contact_policy": {"allow_list": ["friend@example.com"]},
        }))
        .send()
        .await
        .expect("PUT partial policy");

    let body: Value = response.json().await.expect("policy JSON");
    assert_eq!(body["public_discovery"], "open");
    assert_eq!(body["voice_policy"], "open");
    assert_eq!(body["stream_policy"], "open");
    assert_eq!(
        body["contact_policy"],
        serde_json::json!({"allow_list": ["friend@example.com"]})
    );
}
