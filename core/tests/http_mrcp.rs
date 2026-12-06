//! HTTP integration tests for the MRCP endpoints: handle bindings,
//! reachability records, relay reservations, and purging — all exercised
//! through the real HTTP stack on a throwaway state dir.

mod common;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::SigningKey;
use macksie_core::mrcp::{
    ConnectionCandidate, HandleBindingV1, MacksieIdentityId, ReachabilityRecordV1,
};
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn test_key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn test_pk_base64(seed: u8) -> String {
    STANDARD.encode(test_key(seed).verifying_key().to_bytes())
}

fn test_identity_id(seed: u8) -> MacksieIdentityId {
    MacksieIdentityId::derive(&test_pk_base64(seed)).unwrap()
}

fn make_handle_binding(seed: u8, handle: &str) -> (HandleBindingV1, String) {
    let key = test_key(seed);
    let public_key = test_pk_base64(seed);
    let id = test_identity_id(seed);
    let n = now();
    let mut binding = HandleBindingV1 {
        version: 1,
        namespace: "macksie.com".to_string(),
        normalized_handle: handle.to_string(),
        identity_id: id,
        identity_key_epoch: 1,
        issued_at_unix: n,
        expires_at_unix: Some(n + 86400),
        previous_binding_hash: None,
        issuer_identity: "maxwell@macksie.com".to_string(),
        signature: String::new(),
    };
    binding.sign(&key).expect("sign binding");
    (binding, public_key)
}

fn make_reachability(seed: u8) -> (ReachabilityRecordV1, String) {
    let key = test_key(seed);
    let public_key = test_pk_base64(seed);
    let id = test_identity_id(seed);
    let n = now();
    let mut record = ReachabilityRecordV1 {
        version: 1,
        identity_id: id,
        node_id: "node-test-uuid".to_string(),
        sequence: 1,
        issued_at_unix: n,
        expires_at_unix: n + 3600,
        direct_candidates: vec![ConnectionCandidate {
            address: "203.0.113.1".to_string(),
            port: 7331,
            transport: "tcp".to_string(),
        }],
        relay_candidates: vec![],
        supported_transports: vec!["tcp".to_string()],
        supported_protocol_versions: vec![1],
        previous_record_hash: None,
        allow_private_addresses: false,
        signature: String::new(),
    };
    record.sign(&key).expect("sign reachability");
    (record, public_key)
}

#[tokio::test]
async fn mrcp_store_and_resolve_handle() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();
    let (binding, public_key) = make_handle_binding(10, "maxwell");
    let expected_id = binding.identity_id.to_string();

    // Store
    let response = client
        .post(format!("{}/api/v1/mrcp/handles", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "binding": binding,
            "public_key": public_key,
        }))
        .send()
        .await
        .expect("POST /api/v1/mrcp/handles");
    assert_eq!(response.status(), reqwest::StatusCode::OK);

    // Resolve
    let response = client
        .get(format!(
            "{}/api/v1/mrcp/resolve/macksie.com/maxwell",
            core.url
        ))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/mrcp/resolve/...");
    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("resolve JSON");
    assert_eq!(body["identity_id"].as_str().unwrap(), expected_id);
}

#[tokio::test]
async fn mrcp_resolve_unknown_handle_returns_404() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();

    let response = client
        .get(format!(
            "{}/api/v1/mrcp/resolve/macksie.com/nobody-here",
            core.url
        ))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET unknown handle");
    assert_eq!(response.status(), reqwest::StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn mrcp_list_handles() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();

    let (binding1, pk1) = make_handle_binding(10, "alice");
    let (binding2, pk2) = make_handle_binding(20, "bob");

    for (binding, public_key) in [(binding1, pk1), (binding2, pk2)] {
        let response = client
            .post(format!("{}/api/v1/mrcp/handles", core.url))
            .bearer_auth(core.token())
            .json(&serde_json::json!({
                "binding": binding,
                "public_key": public_key,
            }))
            .send()
            .await
            .expect("POST handle");
        assert_eq!(response.status(), reqwest::StatusCode::OK);
    }

    let response = client
        .get(format!("{}/api/v1/mrcp/handles", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/mrcp/handles");
    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("list JSON");
    assert_eq!(body.as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn mrcp_store_and_resolve_reachability() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();
    let (record, public_key) = make_reachability(30);
    let expected_id = record.identity_id.to_string();

    // Store
    let response = client
        .post(format!("{}/api/v1/mrcp/reachability", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "record": record,
            "public_key": public_key,
        }))
        .send()
        .await
        .expect("POST /api/v1/mrcp/reachability");
    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("store JSON");
    assert_eq!(body["stored"], true);

    // Resolve
    let response = client
        .get(format!(
            "{}/api/v1/mrcp/reachability/{}",
            core.url, expected_id
        ))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/mrcp/reachability/...");
    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("reachability JSON");
    let records = body.as_array().unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["identity_id"].as_str().unwrap(), expected_id);
}

#[tokio::test]
async fn mrcp_purge_expired() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();

    // Build a binding that has already expired (issued in the past, expires in the past).
    let key = test_key(40);
    let public_key = test_pk_base64(40);
    let id = test_identity_id(40);
    let past = now() - 7200;
    let mut binding = HandleBindingV1 {
        version: 1,
        namespace: "macksie.com".to_string(),
        normalized_handle: "expired-user".to_string(),
        identity_id: id,
        identity_key_epoch: 1,
        issued_at_unix: past,
        expires_at_unix: Some(past + 60),
        previous_binding_hash: None,
        issuer_identity: "maxwell@macksie.com".to_string(),
        signature: String::new(),
    };
    binding.sign(&key).expect("sign expired binding");

    // Store — we bypass the validate() expiry check by calling the resolver
    // directly through the HTTP endpoint; the resolver's store_handle_binding
    // calls binding.verify() which calls validate() which checks expiry.
    //
    // To store an expired binding we need to use a binding that is not yet
    // expired at store time, then wait for it to expire. But that's not
    // practical in a test. Instead we store a valid one and purge after
    // manipulating time... Actually, the resolver's purge works on the
    // stored data regardless of whether validate() accepted it originally.
    //
    // The simplest approach: store a binding with a very short lifetime,
    // then directly set its expires_at_unix to the past via the resolver.
    // But we can't do that through HTTP. Let's instead use a binding that
    // expires very soon (1 second), then sleep briefly.

    let n = now();
    let mut short_lived = HandleBindingV1 {
        version: 1,
        namespace: "macksie.com".to_string(),
        normalized_handle: "short-lived".to_string(),
        identity_id: test_identity_id(40),
        identity_key_epoch: 1,
        issued_at_unix: n,
        expires_at_unix: Some(n + 2), // expires in 2 seconds
        previous_binding_hash: None,
        issuer_identity: "maxwell@macksie.com".to_string(),
        signature: String::new(),
    };
    short_lived.sign(&key).expect("sign short-lived binding");

    let response = client
        .post(format!("{}/api/v1/mrcp/handles", core.url))
        .bearer_auth(core.token())
        .json(&serde_json::json!({
            "binding": short_lived,
            "public_key": public_key,
        }))
        .send()
        .await
        .expect("POST short-lived binding");
    assert_eq!(
        response.status(),
        reqwest::StatusCode::OK,
        "short-lived binding should be accepted"
    );

    // Wait for it to expire
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;

    // Purge
    let response = client
        .post(format!("{}/api/v1/mrcp/purge", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("POST /api/v1/mrcp/purge");
    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body: Value = response.json().await.expect("purge JSON");
    assert!(
        body["purged"].as_u64().unwrap() >= 1,
        "at least one record should be purged"
    );

    // Verify it's gone
    let response = client
        .get(format!("{}/api/v1/mrcp/handles", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET handles after purge");
    let body: Value = response.json().await.expect("handles JSON");
    assert_eq!(
        body.as_array().unwrap().len(),
        0,
        "expired binding should be purged"
    );

    // Drop the unused binding to silence warnings
    let _ = (binding, past);
}
