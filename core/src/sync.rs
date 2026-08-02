//! Same-identity multi-device sync: lets a person's own devices (e.g. a
//! phone and a desktop, both registered under `maxwell.macksie.com`) keep
//! their messages and trusted-device lists in sync with each other. This is
//! distinct from `federation.rs`, which relays a single message to a
//! *different* identity — sync reconciles state between one identity's own
//! devices, discovered via the Directory's multi-device registration.

use crate::{
    crypto::DeviceKeys,
    error::AppResult,
    federation::SiblingDevice,
    kin::{KinStore, Revocation},
    message::{MessageStore, StoredMessage},
    pairing::{PairingManager, TrustedDevice},
    server::AppState,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

const SYNC_INTERVAL: Duration = Duration::from_secs(45);

/// A signed request from one of an identity's own devices, asking another
/// of that identity's devices for everything it has changed since
/// `since_unix`.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SyncPullRequest {
    pub protocol_version: u8,
    pub identity: String,
    pub device_id: String,
    pub since_unix: u64,
    pub signature: String,
}

#[derive(Serialize)]
struct SyncPullProof<'a> {
    protocol_version: u8,
    identity: &'a str,
    device_id: &'a str,
    since_unix: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SyncPullResponse {
    pub messages: Vec<StoredMessage>,
    pub trusted_devices: Vec<TrustedDevice>,
    pub revocations: Vec<Revocation>,
}

impl SyncPullRequest {
    fn sign(
        identity: &str,
        device_id: &str,
        since_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Self> {
        let proof = proof_bytes(identity, device_id, since_unix)?;

        Ok(Self {
            protocol_version: 1,
            identity: identity.to_string(),
            device_id: device_id.to_string(),
            since_unix,
            signature: keys.sign_base64(&proof),
        })
    }

    fn verify(&self, public_key_base64: &str) -> AppResult<()> {
        if self.protocol_version != 1 {
            return Err("Unsupported sync protocol version".to_string());
        }

        let public_key_data = STANDARD
            .decode(public_key_base64)
            .map_err(|error| format!("Invalid sibling public key encoding: {error}"))?;

        let public_key_bytes: [u8; 32] = public_key_data
            .try_into()
            .map_err(|_| "Sibling public key must contain 32 bytes".to_string())?;

        let verifying_key = VerifyingKey::from_bytes(&public_key_bytes)
            .map_err(|error| format!("Invalid sibling Ed25519 key: {error}"))?;

        let signature_data = STANDARD
            .decode(&self.signature)
            .map_err(|error| format!("Invalid signature encoding: {error}"))?;

        let signature = Signature::from_slice(&signature_data)
            .map_err(|error| format!("Invalid signature: {error}"))?;

        let proof = proof_bytes(&self.identity, &self.device_id, self.since_unix)?;

        verifying_key
            .verify_strict(&proof, &signature)
            .map_err(|_| "Sync request signature verification failed".to_string())
    }
}

fn proof_bytes(identity: &str, device_id: &str, since_unix: u64) -> AppResult<Vec<u8>> {
    serde_json::to_vec(&SyncPullProof {
        protocol_version: 1,
        identity,
        device_id,
        since_unix,
    })
    .map_err(|error| format!("Could not serialize sync proof: {error}"))
}

/// Cached list of an identity's own *other* devices, refreshed periodically
/// from the Directory (see `lib.rs::spawn_directory_registration`) and used
/// to authorize incoming sync-pull requests without a live Directory
/// round-trip per request.
pub struct SiblingCache {
    own_device_id: String,
    siblings: Mutex<Vec<SiblingDevice>>,
}

impl SiblingCache {
    pub fn new(own_device_id: String) -> Self {
        Self {
            own_device_id,
            siblings: Mutex::new(Vec::new()),
        }
    }

    /// Replaces the cached sibling list with a fresh one from the
    /// Directory, excluding this device's own entry.
    pub fn replace(&self, siblings: Vec<SiblingDevice>) {
        let mut guard = self.siblings.lock().expect("sibling cache lock");

        *guard = siblings
            .into_iter()
            .filter(|sibling| sibling.device_id != self.own_device_id)
            .collect();
    }

    pub fn snapshot(&self) -> Vec<SiblingDevice> {
        self.siblings.lock().expect("sibling cache lock").clone()
    }

    fn public_key_for(&self, device_id: &str) -> Option<String> {
        self.siblings
            .lock()
            .expect("sibling cache lock")
            .iter()
            .find(|sibling| sibling.device_id == device_id)
            .map(|sibling| sibling.public_key.clone())
    }
}

/// Handles an incoming sync-pull request from a sibling device: verifies it
/// against the sibling cache, then returns this Core's own messages since
/// the requested time plus its full trusted-device list. Deliberately
/// authorized against the *sibling* cache, not the trusted-device list —
/// siblings are this identity's other Cores (learned from the Directory),
/// while trusted devices are what this Core's own owner has paired.
pub fn handle_pull(
    request: &SyncPullRequest,
    cache: &SiblingCache,
    messages: &MessageStore,
    pairing: &PairingManager,
    kin: &KinStore,
) -> AppResult<SyncPullResponse> {
    let public_key = cache
        .public_key_for(&request.device_id)
        .ok_or_else(|| "Unknown sibling device".to_string())?;

    request.verify(&public_key)?;

    let revocations = kin
        .revocations()
        .map_err(|error| format!("Could not read revocations: {error}"))?;

    Ok(SyncPullResponse {
        messages: messages.list_since(request.since_unix)?,
        trusted_devices: pairing.trusted_devices()?,
        revocations,
    })
}

// The brain remembers what the network teaches it.
/// Spawns the periodic sync loop: for each known sibling device, pulls
/// whatever it has that this Core doesn't, and merges it in. Runs
/// indefinitely — cancelled implicitly when the owning task is dropped
/// (same lifecycle as the directory-registration loop).
pub(crate) fn spawn_periodic_sync(state: Arc<AppState>) {
    tokio::spawn(async move {
        let mut last_synced: HashMap<String, u64> = HashMap::new();

        loop {
            for sibling in state.sibling_cache.snapshot() {
                let since_unix = last_synced.get(&sibling.device_id).copied().unwrap_or(0);

                match pull_from_sibling(&state, &sibling, since_unix).await {
                    Ok(now) => {
                        last_synced.insert(sibling.device_id.clone(), now);
                    }
                    Err(error) => {
                        eprintln!("Sync with {} failed: {error}", sibling.device_id);
                    }
                }
            }

            tokio::time::sleep(SYNC_INTERVAL).await;
        }
    });
}

async fn pull_from_sibling(
    state: &AppState,
    sibling: &SiblingDevice,
    since_unix: u64,
) -> AppResult<u64> {
    let request = SyncPullRequest::sign(
        &state.identity.identity,
        &state.device.device_id.to_string(),
        since_unix,
        &state.device_keys,
    )?;

    let url = format!("{}/api/v1/sync/pull", sibling.address.trim_end_matches('/'));

    let response = state
        .http
        .post(&url)
        .json(&request)
        .send()
        .await
        .map_err(|error| format!("Could not reach sibling device: {error}"))?;

    if !response.status().is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(format!("Sibling device rejected sync pull: {text}"));
    }

    let payload: SyncPullResponse = response
        .json()
        .await
        .map_err(|error| format!("Invalid sync response: {error}"))?;

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(since_unix);

    // Every sync is a conversation between two minds. No agenda required.
    state.messages.merge(payload.messages)?;
    state
        .pairing
        .merge_trusted_devices(payload.trusted_devices)?;

    for revocation in payload.revocations {
        let _ = state.kin.accept_revocation_trusted(revocation);
    }

    Ok(now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::load_or_create_device_keys;
    use tempfile::tempdir;

    use crate::kin::KinStore;

    fn test_keys() -> DeviceKeys {
        let directory = tempdir().expect("temporary directory");
        load_or_create_device_keys(&directory.path().join("keys.json")).expect("device keys")
    }

    #[test]
    fn signed_request_verifies_against_matching_key() {
        let keys = test_keys();
        let request =
            SyncPullRequest::sign("maxwell.macksie.com", "phone", 0, &keys).expect("sign request");

        request
            .verify(&keys.public_key_base64())
            .expect("valid signature must verify");
    }

    #[test]
    fn signed_request_rejects_tampering() {
        let keys = test_keys();
        let mut request =
            SyncPullRequest::sign("maxwell.macksie.com", "phone", 0, &keys).expect("sign request");

        request.since_unix = 999;

        let error = request
            .verify(&keys.public_key_base64())
            .expect_err("tampered request must fail");

        assert!(error.contains("signature verification failed"));
    }

    #[test]
    fn handle_pull_rejects_unknown_sibling() {
        let messages =
            MessageStore::load_from_path(tempdir().expect("tempdir").path().join("messages.json"))
                .expect("message store");
        let pairing = PairingManager::load_from_path(
            tempdir().expect("tempdir").path().join("trusted.json"),
            "maxwell.macksie.com",
        )
        .expect("pairing manager");
        let kin = KinStore::load_from_path(
            tempdir().expect("tempdir").path().join("kin.json"),
        )
        .expect("kin store");
        let cache = SiblingCache::new("desktop".to_string());

        let keys = test_keys();
        let request =
            SyncPullRequest::sign("maxwell.macksie.com", "phone", 0, &keys).expect("sign request");

        let error = handle_pull(&request, &cache, &messages, &pairing, &kin)
            .expect_err("unregistered sibling must be rejected");

        assert!(error.contains("Unknown sibling device"));
    }

    #[test]
    fn handle_pull_returns_messages_and_trusted_devices_for_known_sibling() {
        let messages =
            MessageStore::load_from_path(tempdir().expect("tempdir").path().join("messages.json"))
                .expect("message store");
        messages
            .merge(vec![StoredMessage {
                protocol_version: 1,
                message_id: uuid::Uuid::new_v4().to_string(),
                identity: "maxwell.macksie.com".to_string(),
                sender_device_id: "desktop".to_string(),
                body: "hello from desktop".to_string(),
                content_type: "text/plain".to_string(),
                sent_at_unix: 1,
                accepted_at_unix: 1,
                signature: "sig".to_string(),
            }])
            .expect("seed message");

        let pairing = PairingManager::load_from_path(
            tempdir().expect("tempdir").path().join("trusted.json"),
            "maxwell.macksie.com",
        )
        .expect("pairing manager");

        let kin = KinStore::load_from_path(
            tempdir().expect("tempdir").path().join("kin.json"),
        )
        .expect("kin store");

        let cache = SiblingCache::new("desktop".to_string());

        let phone_keys = test_keys();
        cache.replace(vec![SiblingDevice {
            identity: "maxwell.macksie.com".to_string(),
            device_id: "phone".to_string(),
            address: "http://192.168.1.20:7332".to_string(),
            public_key: phone_keys.public_key_base64(),
            tls_certificate_sha256: None,
            last_seen_unix: 1,
        }]);

        let request = SyncPullRequest::sign("maxwell.macksie.com", "phone", 0, &phone_keys)
            .expect("sign request");

        let response =
            handle_pull(&request, &cache, &messages, &pairing, &kin).expect("handle known sibling");

        assert_eq!(response.messages.len(), 1);
        assert_eq!(response.messages[0].body, "hello from desktop");
        assert!(response.trusted_devices.is_empty());
    }

    #[test]
    fn handle_pull_includes_revocations_in_response() {
        use crate::kin::{Grant, Revocation, KIN_PROTOCOL_VERSION};

        let messages =
            MessageStore::load_from_path(tempdir().expect("tempdir").path().join("messages.json"))
                .expect("message store");
        let pairing = PairingManager::load_from_path(
            tempdir().expect("tempdir").path().join("trusted.json"),
            "maxwell.macksie.com",
        )
        .expect("pairing manager");
        let kin = KinStore::load_from_path(
            tempdir().expect("tempdir").path().join("kin.json"),
        )
        .expect("kin store");

        // Seed a grant
        let grant = Grant {
            protocol_version: KIN_PROTOCOL_VERSION,
            grant_id: "g-test-1".to_string(),
            relationship_id: "rel-test-1".to_string(),
            issuer_identity: "maxwell.macksie.com".to_string(),
            audience_identity: "maxwell.macksie.com".to_string(),
            capability: crate::kin::Capability::ComMessageSend,
            resource_id: "test".to_string(),
            audience_device_id: None,
            not_before_unix: 100,
            issued_at_unix: 100,
            expires_at_unix: None,
            constraints: std::collections::BTreeMap::new(),
            signature: "sig".to_string(),
        };
        kin.accept_grant_trusted(grant).expect("seed grant");

        // Seed a revocation
        let revocation = Revocation {
            protocol_version: KIN_PROTOCOL_VERSION,
            revocation_id: "rv-test-1".to_string(),
            grant_id: "g-test-1".to_string(),
            revoked_by_identity: "maxwell.macksie.com".to_string(),
            revoked_at_unix: 200,
            signature: "sig".to_string(),
        };
        kin.accept_revocation_trusted(revocation).expect("seed revocation");

        let cache = SiblingCache::new("desktop".to_string());
        let phone_keys = test_keys();
        cache.replace(vec![SiblingDevice {
            identity: "maxwell.macksie.com".to_string(),
            device_id: "phone".to_string(),
            address: "http://192.168.1.20:7332".to_string(),
            public_key: phone_keys.public_key_base64(),
            tls_certificate_sha256: None,
            last_seen_unix: 1,
        }]);

        let request = SyncPullRequest::sign("maxwell.macksie.com", "phone", 0, &phone_keys)
            .expect("sign request");

        let response =
            handle_pull(&request, &cache, &messages, &pairing, &kin).expect("handle known sibling");

        assert_eq!(response.revocations.len(), 1);
        assert_eq!(response.revocations[0].revocation_id, "rv-test-1");
        assert_eq!(response.revocations[0].grant_id, "g-test-1");
    }

    #[test]
    fn duplicate_revocation_is_idempotent() {
        use crate::kin::{Grant, Revocation, KIN_PROTOCOL_VERSION};

        let kin = KinStore::load_from_path(
            tempdir().expect("tempdir").path().join("kin.json"),
        )
        .expect("kin store");

        // Seed a grant
        let grant = Grant {
            protocol_version: KIN_PROTOCOL_VERSION,
            grant_id: "g-dup-1".to_string(),
            relationship_id: "rel-dup-1".to_string(),
            issuer_identity: "maxwell.macksie.com".to_string(),
            audience_identity: "maxwell.macksie.com".to_string(),
            capability: crate::kin::Capability::ComMessageSend,
            resource_id: "test".to_string(),
            audience_device_id: None,
            not_before_unix: 100,
            issued_at_unix: 100,
            expires_at_unix: None,
            constraints: std::collections::BTreeMap::new(),
            signature: "sig".to_string(),
        };
        kin.accept_grant_trusted(grant).expect("seed grant");

        let revocation = Revocation {
            protocol_version: KIN_PROTOCOL_VERSION,
            revocation_id: "rv-dup-1".to_string(),
            grant_id: "g-dup-1".to_string(),
            revoked_by_identity: "maxwell.macksie.com".to_string(),
            revoked_at_unix: 200,
            signature: "sig".to_string(),
        };

        // First application — should succeed
        kin.accept_revocation_trusted(revocation.clone())
            .expect("first revocation should succeed");

        // Second application — should be rejected (duplicate), not panic
        let result = kin.accept_revocation_trusted(revocation);
        assert!(result.is_err());
        assert!(
            result.unwrap_err().contains("already exists"),
            "duplicate should be detected as already exists"
        );
    }
}
