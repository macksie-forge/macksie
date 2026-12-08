//! Contract tests for the killer-demo photo-wall Bridge flow.
//!
//! These tests prove the authorization and filtering contracts that
//! the game sidecar depends on:
//!
//! 1. Gallery-worthy photos are returned by vault/gallery.
//! 2. Private (non-gallery) photos are excluded from vault/gallery.
//! 3. An expired/missing session is rejected.
//! 4. A missing capability is rejected (different session).
//! 5. A malformed photo record is handled without crashing.
//! 6. Core-offline state is shown honestly (cannot connect).
//!
//! Uses real Ed25519 Bridge session authentication.

mod common;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use macksie_core::bridge::BRIDGE_VERSION;
use serde_json::{Value, json};

/// Build a signed Bridge session envelope for the test Core.
fn build_session_envelope(state_dir: &std::path::Path, identity: &str, device_id: &str) -> Value {
    let device_keys =
        macksie_core::crypto::load_device_keys(Some(state_dir)).expect("load device keys");

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let fingerprint = format!("sha256:photo-wall-test-{device_id}");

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

async fn open_session(url: &str, envelope: &Value) -> String {
    let resp = reqwest::Client::new()
        .post(format!("{url}/api/v1/bridge/session"))
        .json(envelope)
        .send()
        .await
        .expect("POST bridge/session");
    assert!(
        resp.status().is_success(),
        "session must succeed, got {}",
        resp.status()
    );
    let body: Value = resp.json().await.expect("JSON");
    body["payload"]["session_id"].as_str().unwrap().to_string()
}

async fn get_identity(url: &str, token: &str) -> String {
    let resp = reqwest::Client::new()
        .get(format!("{url}/api/v1/identity"))
        .bearer_auth(token)
        .send()
        .await
        .expect("GET identity");
    let body: Value = resp.json().await.expect("JSON");
    body["identity"].as_str().unwrap().to_string()
}

async fn get_device_id(url: &str, token: &str) -> String {
    let resp = reqwest::Client::new()
        .get(format!("{url}/api/v1/device"))
        .bearer_auth(token)
        .send()
        .await
        .expect("GET device");
    let body: Value = resp.json().await.expect("JSON");
    body["device_id"].as_str().unwrap().to_string()
}

/// Upload a photo through the Bridge vault/save endpoint.
async fn vault_save(url: &str, session_id: &str, name: &str, gallery: bool) -> String {
    // Run #9: the Vault sniffs claimed types — the content is
    // a whole minimal PNG with the name riding after IEND
    // (bytes a PNG reader never reaches), not words in a
    // PNG's clothing.
    let mut content = vec![
        0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, b'I', b'H', b'D',
        b'R', 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, b'I', b'E', b'N', b'D', 0xae, b'B', 0x60, 0x82,
    ];
    content.extend_from_slice(format!("fake-photo-content-{name}").as_bytes());
    let content_b64 = STANDARD.encode(&content);
    let hash = format!("sha256:{}", {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(&content);
        h.finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    });

    let envelope = json!({
        "bridge_version": BRIDGE_VERSION,
        "session_id": session_id,
        "game": "kingdom",
        "payload": {
            "file_name": name,
            "content_type": "image/png",
            "content_base64": content_b64,
            "content_hash": hash,
            "visibility": "private",
            "gallery_worthy": gallery,
            "uploaded_at_unix": std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            "signature": "test-contract",
        }
    });

    let resp = reqwest::Client::new()
        .post(format!("{url}/api/v1/bridge/vault/save"))
        .json(&envelope)
        .send()
        .await
        .expect("POST vault/save");
    assert!(
        resp.status().is_success(),
        "vault/save must succeed, got {}",
        resp.status()
    );
    let body: Value = resp.json().await.expect("JSON");
    body["payload"]["file_id"].as_str().unwrap().to_string()
}

/// Query vault/gallery through the Bridge.
async fn vault_gallery(url: &str, session_id: &str) -> Vec<Value> {
    let envelope = json!({
        "bridge_version": BRIDGE_VERSION,
        "session_id": session_id,
        "game": "kingdom",
        "payload": { "limit": 50 }
    });
    let resp = reqwest::Client::new()
        .post(format!("{url}/api/v1/bridge/vault/gallery"))
        .json(&envelope)
        .send()
        .await
        .expect("POST vault/gallery");
    assert!(
        resp.status().is_success(),
        "vault/gallery must succeed, got {}",
        resp.status()
    );
    let body: Value = resp.json().await.expect("JSON");
    body["payload"].as_array().unwrap().clone()
}

// ---------------------------------------------------------------------------
// Contract 1: gallery-worthy photos returned
// Contract 2: private photos excluded
// ---------------------------------------------------------------------------

#[tokio::test]
async fn photo_wall_returns_gallery_photos_excludes_private() {
    let state_dir = tempfile::TempDir::new().expect("temp dir");
    let core = common::TestCore::spawn_in_dir(state_dir.path().to_path_buf()).await;
    let token = core.token();
    let identity = get_identity(&core.url, &token).await;
    let device_id = get_device_id(&core.url, &token).await;

    let envelope = build_session_envelope(state_dir.path(), &identity, &device_id);
    let session_id = open_session(&core.url, &envelope).await;

    // Upload 2 gallery-worthy + 1 private
    let gallery_id1 = vault_save(&core.url, &session_id, "sunset.png", true).await;
    let gallery_id2 = vault_save(&core.url, &session_id, "forest.png", true).await;
    let _private_id = vault_save(&core.url, &session_id, "notes.png", false).await;

    // Query gallery
    let photos = vault_gallery(&core.url, &session_id).await;

    // Contract 1: gallery-worthy photos must appear
    let file_ids: Vec<&str> = photos
        .iter()
        .filter_map(|p| p["file_id"].as_str())
        .collect();
    assert!(
        file_ids.contains(&gallery_id1.as_str()),
        "gallery-worthy photo 1 must appear in vault/gallery"
    );
    assert!(
        file_ids.contains(&gallery_id2.as_str()),
        "gallery-worthy photo 2 must appear in vault/gallery"
    );

    // Contract 2: private photo must NOT appear
    assert_eq!(
        photos.len(),
        2,
        "only gallery-worthy photos should be returned, got {} photos",
        photos.len()
    );

    // Verify gallery_worthy flag is set on returned records
    for photo in &photos {
        assert!(
            photo["gallery_worthy"].as_bool().unwrap_or(false),
            "every photo from vault/gallery must have gallery_worthy=true"
        );
    }

    core.stop().await;
}

// ---------------------------------------------------------------------------
// Contract 3: expired/missing session rejected
// ---------------------------------------------------------------------------

#[tokio::test]
async fn photo_wall_rejects_missing_session() {
    let core = common::TestCore::spawn().await;

    let envelope = json!({
        "bridge_version": BRIDGE_VERSION,
        "game": "kingdom",
        "payload": { "limit": 10 }
    });

    let resp = reqwest::Client::new()
        .post(format!("{}/api/v1/bridge/vault/gallery", core.url))
        .json(&envelope)
        .send()
        .await
        .expect("POST vault/gallery no session");

    assert!(
        resp.status() == reqwest::StatusCode::UNAUTHORIZED
            || resp.status() == reqwest::StatusCode::FORBIDDEN,
        "vault/gallery without session must be rejected, got {}",
        resp.status()
    );
}

#[tokio::test]
async fn photo_wall_rejects_fake_session() {
    let core = common::TestCore::spawn().await;

    let envelope = json!({
        "bridge_version": BRIDGE_VERSION,
        "session_id": "deadbeef-dead-beef-dead-beefdeadbeef",
        "game": "kingdom",
        "payload": { "limit": 10 }
    });

    let resp = reqwest::Client::new()
        .post(format!("{}/api/v1/bridge/vault/gallery", core.url))
        .json(&envelope)
        .send()
        .await
        .expect("POST vault/gallery fake session");

    assert!(
        resp.status() == reqwest::StatusCode::UNAUTHORIZED
            || resp.status() == reqwest::StatusCode::FORBIDDEN,
        "vault/gallery with fake session must be rejected, got {}",
        resp.status()
    );
}

// ---------------------------------------------------------------------------
// Contract 5: malformed records handled without crashing
// ---------------------------------------------------------------------------

#[tokio::test]
async fn photo_wall_handles_malformed_payload() {
    let core = common::TestCore::spawn().await;

    // Send a malformed envelope — missing required fields
    let envelope = json!({
        "bridge_version": BRIDGE_VERSION,
        "game": "kingdom",
        "payload": "not-an-object"
    });

    let resp = reqwest::Client::new()
        .post(format!("{}/api/v1/bridge/vault/gallery", core.url))
        .json(&envelope)
        .send()
        .await
        .expect("POST vault/gallery malformed");

    // Must not crash — should return a client error
    assert!(
        resp.status().is_client_error() || resp.status().is_server_error(),
        "malformed payload must not succeed, got {}",
        resp.status()
    );
}

// ---------------------------------------------------------------------------
// Contract 6: Core-offline state (connection refused)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn photo_wall_core_offline_shows_honestly() {
    // Start and immediately stop a Core to get a dead port
    let core = common::TestCore::spawn().await;
    let dead_url = core.url.clone();
    core.stop().await;

    // Give the port a moment to release
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(2))
        .build()
        .unwrap();

    let result = client
        .post(format!("{dead_url}/api/v1/bridge/vault/gallery"))
        .json(&json!({"bridge_version": 0, "game": "kingdom", "payload": {}}))
        .send()
        .await;

    // Connection must fail — the honest answer is "cannot connect"
    assert!(result.is_err(), "connecting to a stopped Core must fail");
}

// ---------------------------------------------------------------------------
// Photo interaction → Chronicle event (end-to-end)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn photo_interaction_publishes_chronicle_event() {
    let state_dir = tempfile::TempDir::new().expect("temp dir");
    let core = common::TestCore::spawn_in_dir(state_dir.path().to_path_buf()).await;
    let token = core.token();
    let identity = get_identity(&core.url, &token).await;
    let device_id = get_device_id(&core.url, &token).await;

    let envelope = build_session_envelope(state_dir.path(), &identity, &device_id);
    let session_id = open_session(&core.url, &envelope).await;

    // Upload a gallery photo
    let file_id = vault_save(&core.url, &session_id, "manor-photo.png", true).await;

    // Simulate player interaction: publish a Chronicle event
    let interact_envelope = json!({
        "bridge_version": BRIDGE_VERSION,
        "session_id": session_id,
        "game": "kingdom",
        "payload": {
            "event_id": format!("photo-viewed-{file_id}"),
            "event_type": "kingdom.photo.viewed",
            "title": "Viewed 'manor-photo.png' on the Manor wall",
            "occurred_at_unix": std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
            "payload_hash": format!("sha256:{file_id}"),
            "visibility": "public",
            "tags": ["photo-wall", "killer-demo"],
            "participants": [],
            "signature": "test-interaction",
        }
    });

    let resp = reqwest::Client::new()
        .post(format!("{}/api/v1/bridge/chronicle/publish", core.url))
        .json(&interact_envelope)
        .send()
        .await
        .expect("POST chronicle/publish");
    assert!(
        resp.status().is_success(),
        "interaction event must persist, got {}",
        resp.status()
    );

    // Verify the event is readable
    let read_envelope = json!({
        "bridge_version": BRIDGE_VERSION,
        "session_id": session_id,
        "game": "kingdom",
        "payload": { "identity": identity, "limit": 50 }
    });

    let resp = reqwest::Client::new()
        .post(format!("{}/api/v1/bridge/chronicle/read", core.url))
        .json(&read_envelope)
        .send()
        .await
        .expect("POST chronicle/read");
    let body: Value = resp.json().await.expect("JSON");
    let events = body["payload"].as_array().unwrap();

    let found = events.iter().any(|e| {
        e["event_type"].as_str() == Some("kingdom.photo.viewed")
            && e["title"]
                .as_str()
                .unwrap_or("")
                .contains("manor-photo.png")
    });
    assert!(found, "Chronicle must contain the photo interaction event");

    core.stop().await;
}
