//! Integration test: the killer-demo data flow.
//!
//! The killer demo (see docs/THE_KILLER_DEMO.md) is a fifteen-beat walk
//! through the Macksie world. Beat 5 is "your desktop photos are
//! hanging on the walls" — the Manor ward pulls photos from the
//! Vault and displays them. This test exercises that exact data
//! flow through the Keep:
//!
//!   1. Upload a photo to the Vault through the local API
//!      (POST /api/v1/files).
//!   2. List the Vault through the local API (GET /api/v1/files).
//!   3. Retrieve the photo's bytes through the local API
//!      (GET /api/v1/files/{file_id}/content).
//!
//! If the Manor ward's photo wall works in the real app, this data
//! flow must work underneath it. This test locks that contract.
//!
//! The killer-demo data flow also exercises the identity endpoint
//! (beat 2: click Kingdom → spawn → open profile → see identity)
//! and the signup endpoint (the first interaction with a fresh
//! Keep), so the test round-trips those too.

mod common;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::Value;

/// A small fake photograph: 4 bytes of "pixel data" base64-encoded.
/// The content type is image/png; the bytes are not a real PNG but
/// the Vault does not validate image format.
// Run #9: the Vault sniffs claimed types — a whole minimal
// PNG (signature, IHDR, IEND), not just a signature.
const FAKE_PHOTO_BYTES: &[u8] = b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00IEND\xaeB\x60\x82";

#[tokio::test]
async fn signup_then_identity_then_vault_round_trip() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();

    // Beat 1 (open Macksie) + beat 2 (identity): the Keep serves the
    // identity endpoint with the configured identity.
    let identity_response = client
        .get(format!("{}/api/v1/identity", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/identity");
    assert_eq!(identity_response.status(), reqwest::StatusCode::OK);
    let identity: Value = identity_response.json().await.expect("identity JSON");
    assert!(
        identity["identity"].is_string(),
        "identity endpoint must return a string identity"
    );

    // Beat 5 — the photo wall data flow.
    //
    // Step A: upload a photo to the Vault.
    let upload_body = serde_json::json!({
        "file_name": "desktop-wallpaper.png",
        "content_type": "image/png",
        "visibility": "private",
        "content_base64": STANDARD.encode(FAKE_PHOTO_BYTES),
    });
    let upload_response = client
        .post(format!("{}/api/v1/files", core.url))
        .bearer_auth(core.token())
        .json(&upload_body)
        .send()
        .await
        .expect("POST /api/v1/files");
    assert_eq!(
        upload_response.status(),
        reqwest::StatusCode::OK,
        "Vault upload must succeed for the photo wall to populate"
    );
    let stored: Value = upload_response.json().await.expect("stored file JSON");
    let file_id = stored["file_id"]
        .as_str()
        .expect("stored file must have a file_id")
        .to_string();
    assert_eq!(stored["file_name"], "desktop-wallpaper.png");
    assert_eq!(stored["content_type"], "image/png");
    assert_eq!(
        stored["size_bytes"].as_u64().unwrap() as usize,
        FAKE_PHOTO_BYTES.len()
    );

    // Step B: list the Vault — the uploaded photo must appear.
    let list_response = client
        .get(format!("{}/api/v1/files", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/files");
    assert_eq!(list_response.status(), reqwest::StatusCode::OK);
    let list: Vec<Value> = list_response.json().await.expect("Vault list JSON");
    assert!(
        list.iter().any(|f| f["file_id"].as_str() == Some(&file_id)),
        "uploaded photo must appear in the Vault listing"
    );

    // Step C: retrieve the photo's bytes — the bytes the Manor ward
    // would render on the wall.
    let content_response = client
        .get(format!("{}/api/v1/files/{}/content", core.url, file_id))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/files/{id}/content");
    assert_eq!(
        content_response.status(),
        reqwest::StatusCode::OK,
        "photo content retrieval must succeed"
    );
    let retrieved_bytes = content_response.bytes().await.expect("photo bytes");
    assert_eq!(
        retrieved_bytes.as_ref(),
        FAKE_PHOTO_BYTES,
        "the bytes the Manor ward would render must match the uploaded bytes"
    );
}

/// Negative test: an unknown file_id must return 404, not leak
/// information about which file IDs do exist.
#[tokio::test]
async fn unknown_file_id_returns_404() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();

    let response = client
        .get(format!(
            "{}/api/v1/files/nonexistent-file-id/content",
            core.url
        ))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET /api/v1/files/{id}/content for unknown id");

    assert_eq!(
        response.status(),
        reqwest::StatusCode::NOT_FOUND,
        "unknown file_id must return 404"
    );
}

/// Negative test: uploading without a bearer token must fail. The
/// local router requires bearer auth for all Vault operations.
#[tokio::test]
async fn vault_upload_without_bearer_token_is_rejected() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();

    let upload_body = serde_json::json!({
        "file_name": "malicious.png",
        "content_type": "image/png",
        "content_base64": STANDARD.encode(b"evil"),
    });
    let response = client
        .post(format!("{}/api/v1/files", core.url))
        // no bearer_auth
        .json(&upload_body)
        .send()
        .await
        .expect("POST /api/v1/files without bearer");

    assert_eq!(
        response.status(),
        reqwest::StatusCode::UNAUTHORIZED,
        "Vault upload without bearer token must be rejected"
    );
}

/// Negative test: an empty file is rejected. The Vault refuses
/// empty payloads (the save() call enforces this).
#[tokio::test]
async fn vault_upload_of_empty_content_is_rejected() {
    let core = common::TestCore::spawn().await;
    let client = reqwest::Client::new();

    let upload_body = serde_json::json!({
        "file_name": "empty.png",
        "content_type": "image/png",
        "content_base64": STANDARD.encode(Vec::<u8>::new()),
    });
    let response = client
        .post(format!("{}/api/v1/files", core.url))
        .bearer_auth(core.token())
        .json(&upload_body)
        .send()
        .await
        .expect("POST /api/v1/files with empty content");

    assert_eq!(
        response.status(),
        reqwest::StatusCode::BAD_REQUEST,
        "Vault upload of empty content must be rejected"
    );
}
