//! HTTP integration tests for the communication (com) area: pairing and
//! federated messages, exercised over the real HTTP stack on a throwaway
//! state dir with no federation configured.

mod common;

use serde_json::Value;

#[tokio::test]
async fn pairing_info_exposes_public_information() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::Client::new()
        .get(format!("{}/api/v1/pairing/info", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/pairing/info");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("pairing info JSON");

    assert_eq!(body["protocol_version"], 1);
    assert!(body["identity"].is_string());
    assert!(body["public_key"].is_string());
}

#[tokio::test]
async fn pairing_start_returns_a_six_digit_code() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::Client::new()
        .post(format!("{}/api/v1/pairing/start", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("POST /api/v1/pairing/start");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("pairing start JSON");

    let code = body["code"].as_str().expect("pairing code");
    assert_eq!(code.len(), 6);
    assert!(code.chars().all(|character| character.is_ascii_digit()));
}

#[tokio::test]
async fn federated_message_rejected_when_federation_unconfigured() {
    let core = common::TestCore::spawn().await;
    let identity: Value = reqwest::Client::new()
        .get(format!("{}/api/v1/identity", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/identity")
        .json()
        .await
        .expect("identity JSON");

    let response = reqwest::Client::new()
        .post(format!("{}/api/v1/federation/messages", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "protocol_version": 1,
            "message_id": "test-message-id",
            "from_identity": "scarlett.macksie.com",
            "to_identity": identity["identity"],
            "body": "hi dad",
            "content_type": "text/plain",
            "sent_at_unix": 1,
            "signature": "sig",
        }))
        .send()
        .await
        .expect("POST /api/v1/federation/messages");

    assert_eq!(
        response.status(),
        reqwest::StatusCode::SERVICE_UNAVAILABLE,
        "without federation configured, inbound messages must be refused"
    );
}

/// Helper: publish the local node's key so subsequent lookup/list tests
/// have something to find. The publish route ignores the caller's body
/// fields and signs the local identity/device keys instead.
async fn publish_local_key(core: &common::TestCore) {
    let response = reqwest::Client::new()
        .post(format!("{}/api/v1/com/key", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "identity": "ignored-by-route",
            "exchange_public_key_base64": "ignored",
            "device_id": "ignored",
            "device_name": "ignored",
        }))
        .send()
        .await
        .expect("POST /api/v1/com/key");
    assert_eq!(
        response.status(),
        reqwest::StatusCode::OK,
        "publish should succeed"
    );
}

#[tokio::test]
async fn key_lookup_succeeds_for_local_identity_after_publish() {
    let core = common::TestCore::spawn().await;
    publish_local_key(&core).await;

    let identity: Value = reqwest::Client::new()
        .get(format!("{}/api/v1/identity", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/identity")
        .json()
        .await
        .expect("identity JSON");

    let response = reqwest::Client::new()
        .get(format!(
            "{}/api/v1/com/key/{}",
            core.url,
            identity["identity"].as_str().unwrap()
        ))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/com/key/<self>");

    assert_eq!(
        response.status(),
        reqwest::StatusCode::OK,
        "local identity can look up its own key publication"
    );
    let body: Value = response.json().await.expect("lookup JSON");
    assert_eq!(body["identity"], identity["identity"]);
    assert!(body["exchange_public_key_base64"].is_string());
}

#[tokio::test]
async fn key_lookup_for_unrelated_identity_returns_404_without_enumerating() {
    let core = common::TestCore::spawn().await;
    publish_local_key(&core).await;

    let response = reqwest::Client::new()
        .get(format!("{}/api/v1/com/key/stranger.macksie.com", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/com/key/<stranger>");

    assert_eq!(
        response.status(),
        reqwest::StatusCode::NOT_FOUND,
        "a lookup for an unrelated identity (no active grant) must be refused"
    );

    let body: Value = response.json().await.expect("error JSON");
    let message = body["error"].as_str().unwrap_or("");
    assert!(
        !message.contains("stranger"),
        "error must not echo the target identity name"
    );
}

#[tokio::test]
async fn key_lookup_for_nonexistent_identity_returns_same_404() {
    let core = common::TestCore::spawn().await;
    let response = reqwest::Client::new()
        .get(format!(
            "{}/api/v1/com/key/does.not.exist.macksie.com",
            core.url
        ))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/com/key/<nonexistent>");

    assert_eq!(response.status(), reqwest::StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn list_keys_returns_only_local_identity_publication() {
    let core = common::TestCore::spawn().await;
    publish_local_key(&core).await;

    let identity: Value = reqwest::Client::new()
        .get(format!("{}/api/v1/identity", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/identity")
        .json()
        .await
        .expect("identity JSON");

    let response = reqwest::Client::new()
        .get(format!("{}/api/v1/com/key", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/com/key");

    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("list JSON");
    let items = body.as_array().expect("list is an array");

    for item in items {
        assert_eq!(
            item["identity"].as_str().unwrap(),
            identity["identity"].as_str().unwrap(),
            "list_keys must not expose publications for other identities"
        );
    }
}
