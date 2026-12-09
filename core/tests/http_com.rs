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

// ===== Offline-LAN federation: a mesh peer's key names the sender =====
//
// The tests above pin the refusal when NO source can name the sender.
// These pin the other half: with no Directory configured, a sender the
// mesh already knows — a nearby node whose signed announcement bound
// its identity to its key — is accepted, provided the message verifies
// and sanctuary lets them write. A forged signature and a sender
// sanctuary has not allowed are still refused.

/// The exact signed bytes of a federated message (mirrors the wire
/// proof in `federation.rs`; if that format changes, verification in
/// these tests fails, which is the point).
#[derive(serde::Serialize)]
struct FederatedProof<'a> {
    protocol_version: u8,
    message_id: &'a str,
    from_identity: &'a str,
    to_identity: &'a str,
    body: &'a str,
    content_type: Option<&'a str>,
    sent_at_unix: u64,
}

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_secs()
}

fn signed_federated_message(
    keys: &macksie_core::crypto::DeviceKeys,
    from_identity: &str,
    to_identity: &str,
    body: &str,
) -> Value {
    let message_id = uuid::Uuid::new_v4().to_string();
    let sent_at_unix = now_unix();
    let proof = FederatedProof {
        protocol_version: 1,
        message_id: &message_id,
        from_identity,
        to_identity,
        body,
        content_type: None,
        sent_at_unix,
    };
    let proof_bytes = serde_json::to_vec(&proof).expect("serialize proof");
    serde_json::json!({
        "protocol_version": 1,
        "message_id": message_id,
        "from_identity": from_identity,
        "to_identity": to_identity,
        "body": body,
        "content_type": "text/plain",
        "sent_at_unix": sent_at_unix,
        "signature": keys.sign_base64(&proof_bytes),
    })
}

/// Boots a Core whose mesh table already knows `peer.macksie.local`
/// (keyed by `sender_keys`) and whose sanctuary allows exactly the
/// identities in `allow_list` to write. The peer table and sanctuary
/// files are seeded into the state dir before the serving boot, the
/// same state a node that heard announcements on a LAN would hold.
async fn spawn_core_with_mesh_peer(
    sender_keys: &macksie_core::crypto::DeviceKeys,
    allow_list: &[&str],
) -> (common::TestCore, tempfile::TempDir) {
    let dir = tempfile::TempDir::new().expect("state dir");
    let path = dir.path().to_path_buf();

    // First boot mints this Core's identity in the dir.
    let probe = common::TestCore::spawn_in_dir(path.clone()).await;
    let identity: Value = reqwest::Client::new()
        .get(format!("{}/api/v1/identity", probe.url))
        .bearer_auth(probe.token())
        .send()
        .await
        .expect("GET identity")
        .json()
        .await
        .expect("identity JSON");
    let own_identity = identity["identity"]
        .as_str()
        .expect("own identity")
        .to_string();
    probe.stop().await;

    let peer_table = serde_json::json!({
        "peer.macksie.local": {
            "identity": "peer.macksie.local",
            "device_id": uuid::Uuid::new_v4().to_string(),
            "address": "https://127.0.0.1:9",
            "public_key": sender_keys.public_key_base64(),
            "exchange_public_key": sender_keys.public_key_base64(),
            "tls_certificate_sha256": null,
            "relay_port": 47332,
            "last_seen_unix": now_unix(),
        }
    });
    std::fs::write(
        path.join("mesh_peers.json"),
        serde_json::to_string(&peer_table).expect("peer table JSON"),
    )
    .expect("seed mesh peers");

    let sanctuary = serde_json::json!({
        "policies": [{
            "identity": own_identity,
            "public_discovery": "open",
            "contact_policy": {"allow_list": allow_list},
            "voice_policy": "disabled",
            "stream_policy": "disabled",
            "updated_at_unix": now_unix(),
        }]
    });
    std::fs::write(
        path.join("sanctuary.json"),
        serde_json::to_string(&sanctuary).expect("sanctuary JSON"),
    )
    .expect("seed sanctuary");

    let core = common::TestCore::spawn_in_dir(path).await;
    (core, dir)
}

async fn own_identity(core: &common::TestCore) -> String {
    let identity: Value = reqwest::Client::new()
        .get(format!("{}/api/v1/identity", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET identity")
        .json()
        .await
        .expect("identity JSON");
    identity["identity"]
        .as_str()
        .expect("own identity")
        .to_string()
}

#[tokio::test]
async fn federated_message_from_known_mesh_peer_accepted_without_directory() {
    let sender_dir = tempfile::TempDir::new().expect("sender dir");
    let sender_keys =
        macksie_core::crypto::load_device_keys(Some(sender_dir.path())).expect("sender keys");
    let (core, _dir) = spawn_core_with_mesh_peer(&sender_keys, &["peer.macksie.local"]).await;
    let to = own_identity(&core).await;

    let message = signed_federated_message(&sender_keys, "peer.macksie.local", &to, "lan hello");
    let response = reqwest::Client::new()
        .post(format!("{}/api/v1/federation/messages", core.url))
        .json(&message)
        .send()
        .await
        .expect("POST federated message from a mesh peer");
    assert_eq!(response.status(), reqwest::StatusCode::OK);

    let messages: Value = reqwest::Client::new()
        .get(format!("{}/api/v1/messages", core.url))
        .bearer_auth(core.token())
        .send()
        .await
        .expect("GET messages")
        .json()
        .await
        .expect("messages JSON");
    assert!(
        messages.as_array().is_some_and(|list| list
            .iter()
            .any(|m| m["body"].as_str() == Some("lan hello")
                && m["identity"].as_str() == Some("peer.macksie.local"))),
        "the accepted message must be stored: {messages}"
    );
    core.stop().await;
}

#[tokio::test]
async fn federated_message_from_mesh_peer_with_forged_signature_refused() {
    let sender_dir = tempfile::TempDir::new().expect("sender dir");
    let sender_keys =
        macksie_core::crypto::load_device_keys(Some(sender_dir.path())).expect("sender keys");
    let forger_dir = tempfile::TempDir::new().expect("forger dir");
    let forger_keys =
        macksie_core::crypto::load_device_keys(Some(forger_dir.path())).expect("forger keys");
    let (core, _dir) = spawn_core_with_mesh_peer(&sender_keys, &["peer.macksie.local"]).await;
    let to = own_identity(&core).await;

    // The message claims the known peer's identity but is signed with
    // a different key: the mesh table's key must refuse it.
    let message = signed_federated_message(&forger_keys, "peer.macksie.local", &to, "forged");
    let response = reqwest::Client::new()
        .post(format!("{}/api/v1/federation/messages", core.url))
        .json(&message)
        .send()
        .await
        .expect("POST forged federated message");
    assert_eq!(response.status(), reqwest::StatusCode::BAD_REQUEST);
    core.stop().await;
}

#[tokio::test]
async fn federated_message_from_mesh_peer_blocked_by_sanctuary() {
    let sender_dir = tempfile::TempDir::new().expect("sender dir");
    let sender_keys =
        macksie_core::crypto::load_device_keys(Some(sender_dir.path())).expect("sender keys");
    // The peer is known to the mesh, but sanctuary has NOT allowed them.
    let (core, _dir) =
        spawn_core_with_mesh_peer(&sender_keys, &["someone-else.macksie.local"]).await;
    let to = own_identity(&core).await;

    let message = signed_federated_message(&sender_keys, "peer.macksie.local", &to, "not allowed");
    let response = reqwest::Client::new()
        .post(format!("{}/api/v1/federation/messages", core.url))
        .json(&message)
        .send()
        .await
        .expect("POST federated message blocked by sanctuary");
    assert_eq!(response.status(), reqwest::StatusCode::FORBIDDEN);
    core.stop().await;
}
