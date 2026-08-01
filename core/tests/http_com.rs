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
