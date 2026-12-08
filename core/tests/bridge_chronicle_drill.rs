//! Integration test: Bridge-authenticated Chronicle persistence drill.
//!
//! Proves the five-step lifecycle required by the killer demo slice:
//!
//!   1. Session creation with real Ed25519 authentication.
//!   2. Authenticated Chronicle publication — event is signed by the Keep
//!      and persisted to disk before the response returns.
//!   3. Process/store reopen — the event survives a full Core restart.
//!   4. Event retrieval through a new Bridge session on the restarted Core.
//!   5. Unauthorized session denial — a fake session_id is rejected.
//!
//! This test uses `TestCore::spawn_in_dir` to control the state directory,
//! enabling a real stop-then-start cycle with the same persistent data.

mod common;

use macksie_core::bridge::BRIDGE_VERSION;
use serde_json::{Value, json};
use tempfile::TempDir;

/// Load device keys from the given state directory and sign a Bridge
/// session request. Returns the signed envelope ready to POST.
fn build_session_envelope(state_dir: &std::path::Path, identity: &str, device_id: &str) -> Value {
    let device_keys = macksie_core::crypto::load_device_keys(Some(state_dir))
        .expect("load device keys from test state dir");

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let fingerprint = format!("sha256:drill-test-{device_id}");

    let proof = json!({
        "identity": identity,
        "device_id": device_id,
        "device_fingerprint": fingerprint,
        "requested_at_unix": now,
    });
    let proof_bytes = serde_json::to_vec(&proof).expect("serialize proof");
    let signature = device_keys.sign_base64(&proof_bytes);

    json!({
        "bridge_version": BRIDGE_VERSION,
        "game": "kingdom",
        "payload": {
            "identity": identity,
            "device_id": device_id,
            "device_fingerprint": fingerprint,
            "requested_at_unix": now,
            "signature": signature,
        }
    })
}

/// Open a Bridge session and return the session_id.
async fn open_session(url: &str, envelope: &Value) -> String {
    let response = reqwest::Client::new()
        .post(format!("{url}/api/v1/bridge/session"))
        .json(envelope)
        .send()
        .await
        .expect("POST bridge/session");

    assert!(
        response.status().is_success(),
        "session request must succeed, got {} — {}",
        response.status(),
        response.text().await.unwrap_or_default()
    );

    let body: Value = response.json().await.expect("session JSON");
    body["payload"]["session_id"]
        .as_str()
        .expect("session grant must contain session_id")
        .to_string()
}

/// Publish a Chronicle event through the Bridge and return the event_id.
async fn publish_chronicle(url: &str, session_id: &str, event_id: &str, title: &str) {
    let envelope = json!({
        "bridge_version": BRIDGE_VERSION,
        "session_id": session_id,
        "game": "kingdom",
        "payload": {
            "event_id": event_id,
            "event_type": "kingdom.photo.viewed",
            "title": title,
            "occurred_at_unix": std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            "payload_hash": "sha256:demo-drill",
            "visibility": "public",
            "tags": ["killer-demo", "photo-wall"],
            "participants": [],
            "signature": "test-game-signature",
        }
    });

    let response = reqwest::Client::new()
        .post(format!("{url}/api/v1/bridge/chronicle/publish"))
        .json(&envelope)
        .send()
        .await
        .expect("POST chronicle/publish");

    assert!(
        response.status().is_success(),
        "Chronicle publish must succeed, got {} — {}",
        response.status(),
        response.text().await.unwrap_or_default()
    );
}

/// Read Chronicle events and assert that at least one matches.
async fn read_chronicle_events(url: &str, session_id: &str, identity: &str) -> Vec<Value> {
    let envelope = json!({
        "bridge_version": BRIDGE_VERSION,
        "session_id": session_id,
        "game": "kingdom",
        "payload": {
            "identity": identity,
            "limit": 50,
        }
    });

    let response = reqwest::Client::new()
        .post(format!("{url}/api/v1/bridge/chronicle/read"))
        .json(&envelope)
        .send()
        .await
        .expect("POST chronicle/read");

    assert!(
        response.status().is_success(),
        "Chronicle read must succeed, got {}",
        response.status()
    );

    let body: Value = response.json().await.expect("chronicle read JSON");
    body["payload"]
        .as_array()
        .expect("payload must be an array")
        .clone()
}

/// Get the identity string from the running Core.
async fn get_identity(url: &str, token: &str) -> String {
    let response = reqwest::Client::new()
        .get(format!("{url}/api/v1/identity"))
        .bearer_auth(token)
        .send()
        .await
        .expect("GET identity");
    let body: Value = response.json().await.expect("identity JSON");
    body["identity"].as_str().unwrap().to_string()
}

/// Get the device ID from the running Core.
async fn get_device_id(url: &str, token: &str) -> String {
    let response = reqwest::Client::new()
        .get(format!("{url}/api/v1/device"))
        .bearer_auth(token)
        .send()
        .await
        .expect("GET device");
    let body: Value = response.json().await.expect("device JSON");
    body["device_id"].as_str().unwrap().to_string()
}

// ---------------------------------------------------------------------------
// The drill
// ---------------------------------------------------------------------------

#[tokio::test]
async fn bridge_chronicle_persistence_drill() {
    let state_dir = TempDir::new().expect("temp state directory");
    let state_path = state_dir.path().to_path_buf();

    let event_id = "drill-photo-viewed-001";
    let event_title = "Viewed Sunset on the Manor Wall";

    // ── Phase 1: Start Core, open session, publish event ───────────

    let core = common::TestCore::spawn_in_dir(state_path.clone()).await;
    let token = core.token();
    let identity = get_identity(&core.url, &token).await;
    let device_id = get_device_id(&core.url, &token).await;
    let url = core.url.clone();

    // Step 1: session creation with real Ed25519 auth.
    let envelope = build_session_envelope(&state_path, &identity, &device_id);
    let session_id = open_session(&url, &envelope).await;
    assert!(
        !session_id.is_empty(),
        "Step 1 FAILED: session creation must return a non-empty session_id"
    );

    // Step 2: authenticated Chronicle publication.
    publish_chronicle(&url, &session_id, event_id, event_title).await;

    // Verify the event is readable immediately.
    let events = read_chronicle_events(&url, &session_id, &identity).await;
    assert!(
        events
            .iter()
            .any(|e| e["event_id"].as_str() == Some(event_id)),
        "Step 2 FAILED: published event must be immediately readable"
    );

    // ── Phase 2: Stop Core completely ──────────────────────────────

    core.stop().await;

    // ── Phase 3: Restart Core in the same state directory ──────────

    let core2 = common::TestCore::spawn_in_dir(state_path.clone()).await;
    let token2 = core2.token();
    let identity2 = get_identity(&core2.url, &token2).await;
    let device_id2 = get_device_id(&core2.url, &token2).await;
    let url2 = core2.url.clone();

    // Step 3: prove the event survived restart by reading it through
    // a new Bridge session.
    let envelope2 = build_session_envelope(&state_path, &identity2, &device_id2);
    let session_id2 = open_session(&url2, &envelope2).await;

    // Step 4: event retrieval after restart.
    let events_after = read_chronicle_events(&url2, &session_id2, &identity2).await;
    let found = events_after
        .iter()
        .any(|e| e["event_id"].as_str() == Some(event_id));
    assert!(
        found,
        "Step 4 FAILED: Chronicle event must survive Core restart. \
         Found {} events, none with event_id={event_id}",
        events_after.len()
    );

    // Verify the event content is intact.
    let stored_event = events_after
        .iter()
        .find(|e| e["event_id"].as_str() == Some(event_id))
        .unwrap();
    assert_eq!(
        stored_event["title"].as_str().unwrap(),
        event_title,
        "event title must survive restart"
    );
    assert_eq!(
        stored_event["event_type"].as_str().unwrap(),
        "kingdom.photo.viewed",
        "event type must survive restart"
    );

    // Step 5: unauthorized session denial.
    let fake_envelope = json!({
        "bridge_version": BRIDGE_VERSION,
        "session_id": "00000000-0000-0000-0000-000000000000",
        "game": "kingdom",
        "payload": {
            "identity": identity2,
            "limit": 10,
        }
    });
    let response = reqwest::Client::new()
        .post(format!("{url2}/api/v1/bridge/chronicle/read"))
        .json(&fake_envelope)
        .send()
        .await
        .expect("POST chronicle/read with fake session");

    assert!(
        response.status() == reqwest::StatusCode::UNAUTHORIZED
            || response.status() == reqwest::StatusCode::FORBIDDEN,
        "Step 5 FAILED: fake session_id must be rejected, got {}",
        response.status()
    );

    core2.stop().await;
}

/// Negative test: Chronicle publish with an expired/missing session is
/// rejected. This proves the authorization boundary is enforced.
#[tokio::test]
async fn chronicle_publish_without_session_is_rejected() {
    let core = common::TestCore::spawn().await;

    let envelope = json!({
        "bridge_version": BRIDGE_VERSION,
        "game": "kingdom",
        "payload": {
            "event_id": "unauthorized-event",
            "event_type": "kingdom.photo.viewed",
            "title": "Should Not Persist",
            "occurred_at_unix": std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            "payload_hash": "sha256:test",
            "visibility": "public",
            "tags": [],
            "participants": [],
            "signature": "test",
        }
    });

    let response = reqwest::Client::new()
        .post(format!("{}/api/v1/bridge/chronicle/publish", core.url))
        .json(&envelope)
        .send()
        .await
        .expect("POST chronicle/publish without session");

    assert!(
        response.status() == reqwest::StatusCode::UNAUTHORIZED
            || response.status() == reqwest::StatusCode::FORBIDDEN,
        "Chronicle publish without session must be rejected, got {}",
        response.status()
    );
}

/// Negative test: Chronicle publish with a valid-format but non-existent
/// session_id is rejected.
#[tokio::test]
async fn chronicle_publish_with_fake_session_is_rejected() {
    let core = common::TestCore::spawn().await;

    let envelope = json!({
        "bridge_version": BRIDGE_VERSION,
        "session_id": "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
        "game": "kingdom",
        "payload": {
            "event_id": "fake-session-event",
            "event_type": "kingdom.photo.viewed",
            "title": "Should Not Persist",
            "occurred_at_unix": std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            "payload_hash": "sha256:test",
            "visibility": "public",
            "tags": [],
            "participants": [],
            "signature": "test",
        }
    });

    let response = reqwest::Client::new()
        .post(format!("{}/api/v1/bridge/chronicle/publish", core.url))
        .json(&envelope)
        .send()
        .await
        .expect("POST chronicle/publish with fake session");

    assert!(
        response.status() == reqwest::StatusCode::UNAUTHORIZED
            || response.status() == reqwest::StatusCode::FORBIDDEN,
        "Chronicle publish with fake session must be rejected, got {}",
        response.status()
    );
}
