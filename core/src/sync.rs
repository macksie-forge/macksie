//! Same-identity multi-device sync: lets a person's own devices (e.g. a
//! phone and a desktop, both registered under `maxwell.macksie.com`) keep
//! their messages and trusted-device lists in sync with each other. This is
//! distinct from `federation.rs`, which relays a single message to a
//! *different* identity — sync reconciles state between one identity's own
//! devices, discovered via the Directory's multi-device registration.

use crate::{
    contacts::{ContactsSlice, ContactsStore},
    crypto::DeviceKeys,
    error::AppResult,
    federation::SiblingDevice,
    kin::{KinStore, Revocation},
    message::{MessageStore, StoredMessage},
    pairing::{PairingManager, TrustedDevice},
    planner::{PlannerSlice, PlannerStore},
    saves::{SavesSlice, SavesStore},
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
    /// The planner slice (run #8): the mapped owner's lists,
    /// items, and tombstones changed since the puller's
    /// watermark. Defaulted (empty) so responses from peers
    /// built before planner sync still parse.
    #[serde(default)]
    pub planner: PlannerSlice,
    /// The contacts slice (run #9): the mapped owner's contacts
    /// and tombstones changed since the puller's watermark.
    /// Defaulted (empty) so pre-contacts peers still parse.
    #[serde(default)]
    pub contacts: ContactsSlice,
    /// The saves slice (run #15): the mapped owner's game-save
    /// bundles changed since the puller's watermark.
    /// Defaulted (empty) so pre-saves peers still parse.
    #[serde(default)]
    pub saves: SavesSlice,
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

/// The member whose planner, contacts, and game saves a
/// node's sync serves and accepts: the served member named
/// in the node's Core config (`backup_member_name` — the
/// member whose world this Core serves, the same definition
/// `member_backup` and the Library use, surfaced to the sync
/// layer through the Library's owner) when one is set,
/// otherwise the sync identity's first label (the
/// `*_owner_for_identity` mapping).
///
/// This is the account split's hinge (run #18): a node's
/// network identity and the member it serves are two
/// different facts. A node may keep identity
/// `knight.macksie.local` — its Directory registration, its
/// device keys, its federation name — while its config names
/// `maxwell` as the served member; sync then carries
/// maxwell's planner, contacts, and saves, and knight's
/// slices are refused on that node exactly as any other
/// member's would be. With no served member named, nothing
/// changes: the identity label is the owner, as before.
pub fn sync_owner_for(identity: &str, served_member: Option<&str>) -> Option<String> {
    if let Some(name) = served_member
        .map(|name| name.trim().to_lowercase())
        .filter(|name| !name.is_empty())
    {
        return Some(name);
    }
    crate::planner::planner_owner_for_identity(identity)
}

/// Handles an incoming sync-pull request from a sibling device: verifies it
/// against the sibling cache, then returns this Core's own messages since
/// the requested time plus its full trusted-device list. Deliberately
/// authorized against the *sibling* cache, not the trusted-device list —
/// siblings are this identity's other Cores (learned from the Directory),
/// while trusted devices are what this Core's own owner has paired.
#[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
pub fn handle_pull(
    request: &SyncPullRequest,
    cache: &SiblingCache,
    messages: &MessageStore,
    pairing: &PairingManager,
    kin: &KinStore,
    planner: &PlannerStore,
    contacts: &ContactsStore,
    saves: &SavesStore,
) -> AppResult<SyncPullResponse> {
    handle_pull_as(
        request, cache, messages, pairing, kin, planner, contacts, saves, None,
    )
}

/// [`handle_pull`] for a node whose Core config names a
/// served member (`backup_member_name`) different from its
/// identity label: the planner, contacts, and saves slices
/// are the served member's, resolved by [`sync_owner_for`].
/// Messages, trusted devices, and revocations are the
/// identity's own and are served exactly as in
/// `handle_pull`.
#[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
pub fn handle_pull_served(
    request: &SyncPullRequest,
    cache: &SiblingCache,
    messages: &MessageStore,
    pairing: &PairingManager,
    kin: &KinStore,
    planner: &PlannerStore,
    contacts: &ContactsStore,
    saves: &SavesStore,
    served_member: Option<&str>,
) -> AppResult<SyncPullResponse> {
    handle_pull_as(
        request,
        cache,
        messages,
        pairing,
        kin,
        planner,
        contacts,
        saves,
        served_member,
    )
}

#[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
fn handle_pull_as(
    request: &SyncPullRequest,
    cache: &SiblingCache,
    messages: &MessageStore,
    pairing: &PairingManager,
    kin: &KinStore,
    planner: &PlannerStore,
    contacts: &ContactsStore,
    saves: &SavesStore,
    served_member: Option<&str>,
) -> AppResult<SyncPullResponse> {
    let public_key = cache
        .public_key_for(&request.device_id)
        .ok_or_else(|| "Unknown sibling device".to_string())?;

    request.verify(&public_key)?;

    let revocations = kin
        .revocations()
        .map_err(|error| format!("Could not read revocations: {error}"))?;

    // Planner, contacts, saves: serve ONLY the entries of
    // the one owner this node's sync speaks for (see
    // `sync_owner_for` — the served member when the config
    // names one, else the request identity's mapped owner),
    // stamped after the puller's watermark. No owner -> empty
    // slices.
    let owner = sync_owner_for(&request.identity, served_member);
    let planner_slice = match &owner {
        Some(owner) => planner.slice_for_owner(owner, request.since_unix)?,
        None => PlannerSlice::default(),
    };
    let contacts_slice = match &owner {
        Some(owner) => contacts.slice_for_owner(owner, request.since_unix)?,
        None => ContactsSlice::default(),
    };
    let saves_slice = match &owner {
        Some(owner) => saves.slice_for_owner(owner, request.since_unix)?,
        None => SavesSlice::default(),
    };

    Ok(SyncPullResponse {
        messages: messages.list_since(request.since_unix)?,
        trusted_devices: pairing.trusted_devices()?,
        revocations,
        planner: planner_slice,
        contacts: contacts_slice,
        saves: saves_slice,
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

    // Planner, contacts, saves merge: the owner is this
    // node's sync owner (see `sync_owner_for` — the served
    // member named in its Core config when one is set, else
    // its identity's mapped owner), and each store itself
    // refuses anything that is not that owner's (defence in
    // depth).
    if let Some(owner) = sync_owner_for(&state.identity.identity, state.library.shelf_owner()) {
        state
            .planner
            .merge_slice_for_owner(payload.planner, &owner)?;
        state
            .contacts
            .merge_slice_for_owner(payload.contacts, &owner)?;
        state.saves.merge_slice_for_owner(payload.saves, &owner)?;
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
        let kin = KinStore::load_from_path(tempdir().expect("tempdir").path().join("kin.json"))
            .expect("kin store");
        let cache = SiblingCache::new("desktop".to_string());
        let planner =
            PlannerStore::load_from_path(tempdir().expect("tempdir").path().join("planner.json"))
                .expect("planner store");
        let contacts = contacts_store();

        let keys = test_keys();
        let request =
            SyncPullRequest::sign("maxwell.macksie.com", "phone", 0, &keys).expect("sign request");

        let error = handle_pull(
            &request,
            &cache,
            &messages,
            &pairing,
            &kin,
            &planner,
            &contacts,
            &saves_store(),
        )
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

        let kin = KinStore::load_from_path(tempdir().expect("tempdir").path().join("kin.json"))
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

        let planner =
            PlannerStore::load_from_path(tempdir().expect("tempdir").path().join("planner.json"))
                .expect("planner store");
        let contacts = contacts_store();
        let response = handle_pull(
            &request,
            &cache,
            &messages,
            &pairing,
            &kin,
            &planner,
            &contacts,
            &saves_store(),
        )
        .expect("handle known sibling");

        assert_eq!(response.messages.len(), 1);
        assert_eq!(response.messages[0].body, "hello from desktop");
        assert!(response.trusted_devices.is_empty());
    }

    #[test]
    fn handle_pull_includes_revocations_in_response() {
        use crate::kin::{Grant, KIN_PROTOCOL_VERSION, Revocation};

        let messages =
            MessageStore::load_from_path(tempdir().expect("tempdir").path().join("messages.json"))
                .expect("message store");
        let pairing = PairingManager::load_from_path(
            tempdir().expect("tempdir").path().join("trusted.json"),
            "maxwell.macksie.com",
        )
        .expect("pairing manager");
        let kin = KinStore::load_from_path(tempdir().expect("tempdir").path().join("kin.json"))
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
        kin.accept_revocation_trusted(revocation)
            .expect("seed revocation");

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

        let planner =
            PlannerStore::load_from_path(tempdir().expect("tempdir").path().join("planner.json"))
                .expect("planner store");
        let contacts = contacts_store();
        let response = handle_pull(
            &request,
            &cache,
            &messages,
            &pairing,
            &kin,
            &planner,
            &contacts,
            &saves_store(),
        )
        .expect("handle known sibling");

        assert_eq!(response.revocations.len(), 1);
        assert_eq!(response.revocations[0].revocation_id, "rv-test-1");
        assert_eq!(response.revocations[0].grant_id, "g-test-1");
    }

    #[test]
    fn duplicate_revocation_is_idempotent() {
        use crate::kin::{Grant, KIN_PROTOCOL_VERSION, Revocation};

        let kin = KinStore::load_from_path(tempdir().expect("tempdir").path().join("kin.json"))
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
    // ---- Run #8 Lane C: planner node-to-node sync proofs ----
    //
    // Two lab stores sharing identity "labmember.test" / account
    // "labmember", plus a second member "othermember" on node A.
    // Pulls go through the real `handle_pull` (signed request,
    // sibling cache) and land through the real `merge_slice`.

    fn planner_store() -> PlannerStore {
        PlannerStore::load_from_path(tempdir().expect("tempdir").path().join("planner.json"))
            .expect("planner store")
    }

    fn contacts_store() -> ContactsStore {
        ContactsStore::load_from_path(tempdir().expect("tempdir").path().join("contacts.json"))
            .expect("contacts store")
    }

    fn saves_store() -> SavesStore {
        let store = SavesStore::load_from_path(
            tempdir().expect("tempdir").path().join("saves.json"),
            "test-device",
        )
        .expect("saves store");
        // Keep the lab store away from any real Cemu install.
        store.set_cemu_data_dir_override(None);
        store
    }

    /// Pull `planner`'s slice for `identity` at `since` through
    /// the real handle_pull, with fresh dummy stores for the
    /// other sync slices.
    fn pull_slice(planner: &PlannerStore, identity: &str, since: u64) -> PlannerSlice {
        let messages =
            MessageStore::load_from_path(tempdir().expect("tempdir").path().join("messages.json"))
                .expect("message store");
        let pairing = PairingManager::load_from_path(
            tempdir().expect("tempdir").path().join("trusted.json"),
            identity,
        )
        .expect("pairing manager");
        let kin = KinStore::load_from_path(tempdir().expect("tempdir").path().join("kin.json"))
            .expect("kin store");
        let cache = SiblingCache::new("desktop".to_string());
        let phone_keys = test_keys();
        cache.replace(vec![SiblingDevice {
            identity: identity.to_string(),
            device_id: "phone".to_string(),
            address: "http://192.168.1.20:7332".to_string(),
            public_key: phone_keys.public_key_base64(),
            tls_certificate_sha256: None,
            last_seen_unix: 1,
        }]);
        let request =
            SyncPullRequest::sign(identity, "phone", since, &phone_keys).expect("sign request");
        let contacts = contacts_store();
        handle_pull(
            &request,
            &cache,
            &messages,
            &pairing,
            &kin,
            planner,
            &contacts,
            &saves_store(),
        )
        .expect("handle pull")
        .planner
    }

    #[test]
    fn planner_sync_create_edit_complete_travels_and_other_member_never_does() {
        let a = planner_store();
        let b = planner_store();
        let list = a
            .create_list("labmember", "Bills", "list", 1000)
            .expect("list");
        let item = a
            .add_item("labmember", &list.id, "pay rent", None, None, None, 1000)
            .expect("item");
        let other_list = a
            .create_list("othermember", "Secrets", "list", 1000)
            .expect("other list");
        a.add_item(
            "othermember",
            &other_list.id,
            "not yours",
            None,
            None,
            None,
            1000,
        )
        .expect("other item");

        // (e, serving side) othermember never appears in the slice.
        let slice = pull_slice(&a, "labmember.test", 0);
        assert!(slice.lists.iter().all(|l| l.owner == "labmember"));
        assert_eq!(slice.lists.len(), 1);
        assert_eq!(slice.items.len(), 1);

        // (a) create lands on B.
        b.merge_slice(slice, "labmember.test").expect("merge");
        let b_lists = b.lists_for("labmember", "2026-01-05").expect("b lists");
        assert_eq!(b_lists.len(), 1);
        assert_eq!(b.items_of(&list.id).expect("b items").len(), 1);
        assert!(
            b.lists_for("othermember", "2026-01-05")
                .expect("b other")
                .is_empty()
        );

        // (a) edit + complete on A land on B via an incremental pull.
        a.edit_item(
            "labmember",
            &item.id,
            Some("pay rent late"),
            None,
            None,
            None,
            None,
            2000,
        )
        .expect("edit");
        a.mark_done("labmember", &item.id, 3000, "2026-01-05")
            .expect("done");
        let slice = pull_slice(&a, "labmember.test", 1500);
        b.merge_slice(slice, "labmember.test").expect("merge 2");
        let b_item = &b.items_of(&list.id).expect("b items")[0];
        assert_eq!(b_item.words, "pay rent late");
        assert!(b_item.done);
        assert_eq!(b_item.done_at, Some(3000));
    }

    #[test]
    fn planner_sync_delete_tombstones_and_stale_copies_cannot_resurrect() {
        let a = planner_store();
        let b = planner_store();
        let list = a
            .create_list("labmember", "Bills", "list", 1000)
            .expect("list");
        let item = a
            .add_item("labmember", &list.id, "pay rent", None, None, None, 1000)
            .expect("item");
        let stale_slice = pull_slice(&a, "labmember.test", 0);
        b.merge_slice(stale_slice.clone(), "labmember.test")
            .expect("merge");
        assert_eq!(b.items_of(&list.id).expect("items").len(), 1);

        // (b) delete on A -> tombstone -> B's copy dies.
        a.remove_item("labmember", &item.id, 6000).expect("remove");
        let slice = pull_slice(&a, "labmember.test", 0);
        assert_eq!(slice.tombstones.len(), 1);
        assert!(slice.items.is_empty());
        b.merge_slice(slice, "labmember.test")
            .expect("merge delete");
        assert!(b.items_of(&list.id).expect("items").is_empty());

        // A later full re-pull of the stale pre-delete slice does
        // NOT resurrect the item (the recorded tombstone blocks it).
        b.merge_slice(stale_slice, "labmember.test")
            .expect("merge stale");
        assert!(b.items_of(&list.id).expect("items").is_empty());

        // List removal tombstones the list and its remaining items.
        let item2 = a
            .add_item("labmember", &list.id, "pay water", None, None, None, 6500)
            .expect("item2");
        let slice = pull_slice(&a, "labmember.test", 0);
        b.merge_slice(slice, "labmember.test").expect("merge item2");
        assert_eq!(b.items_of(&list.id).expect("items").len(), 1);
        a.remove_list("labmember", &list.id, 7000)
            .expect("remove list");
        let slice = pull_slice(&a, "labmember.test", 0);
        assert!(
            slice
                .tombstones
                .iter()
                .any(|t| t.id == list.id && t.list_id.is_empty())
        );
        assert!(slice.tombstones.iter().any(|t| t.id == item2.id));
        b.merge_slice(slice, "labmember.test")
            .expect("merge list delete");
        assert!(
            b.list_for_owner(&list.id, "labmember")
                .expect("look")
                .is_none()
        );
        assert!(b.items_of(&list.id).expect("items").is_empty());
    }

    #[test]
    fn planner_sync_newer_completion_survives_older_not_done_copy() {
        let a = planner_store();
        let b = planner_store();
        let list = a
            .create_list("labmember", "Bills", "list", 1000)
            .expect("list");
        let item = a
            .add_item("labmember", &list.id, "call mom", None, None, None, 1000)
            .expect("item");
        b.merge_slice(pull_slice(&a, "labmember.test", 0), "labmember.test")
            .expect("merge");

        // (c) B completes at a newer time; A still holds not-done.
        b.mark_done("labmember", &item.id, 5000, "2026-01-05")
            .expect("b done");
        // Reverse pull (A's older copy into B) leaves B's completion standing.
        b.merge_slice(pull_slice(&a, "labmember.test", 0), "labmember.test")
            .expect("merge old into b");
        let b_item = &b.items_of(&list.id).expect("items")[0];
        assert!(
            b_item.done,
            "newer completion must survive the older not-done copy"
        );
        assert_eq!(b_item.done_at, Some(5000));
        // And B's completion travels to A.
        a.merge_slice(pull_slice(&b, "labmember.test", 0), "labmember.test")
            .expect("merge b into a");
        let a_item = &a.items_of(&list.id).expect("items")[0];
        assert!(a_item.done);
        assert_eq!(a_item.done_at, Some(5000));
    }

    #[test]
    fn planner_sync_habit_days_union_across_nodes() {
        let a = planner_store();
        let b = planner_store();
        let habits = a
            .create_list("labmember", "Habits", "habits", 1000)
            .expect("habits");
        let item = a
            .add_item("labmember", &habits.id, "push-ups", None, None, None, 1000)
            .expect("item");
        a.mark_done("labmember", &item.id, 2000, "2026-01-05")
            .expect("a day5");
        b.merge_slice(pull_slice(&a, "labmember.test", 0), "labmember.test")
            .expect("merge");

        // (d) days marked on both nodes union; none lost.
        b.mark_done("labmember", &item.id, 3000, "2026-01-06")
            .expect("b day6");
        a.mark_done("labmember", &item.id, 4000, "2026-01-07")
            .expect("a day7");
        b.merge_slice(pull_slice(&a, "labmember.test", 0), "labmember.test")
            .expect("merge a into b");
        a.merge_slice(pull_slice(&b, "labmember.test", 0), "labmember.test")
            .expect("merge b into a");
        for store in [&a, &b] {
            let items = store.items_of(&habits.id).expect("items");
            assert_eq!(
                items[0].days,
                vec![
                    "2026-01-05".to_string(),
                    "2026-01-06".to_string(),
                    "2026-01-07".to_string()
                ],
                "habit days must union across nodes"
            );
        }
    }

    #[test]
    fn planner_sync_forged_slice_for_another_member_is_refused() {
        let b = planner_store();
        // (e, merging side) a hand-forged slice carrying
        // othermember's entries is refused wholesale by B's merge.
        let forged = PlannerSlice {
            lists: vec![crate::planner::PlannerList {
                id: "forged-list".to_string(),
                owner: "othermember".to_string(),
                name: "Secrets".to_string(),
                kind: "list".to_string(),
                created_at: 1000,
                updated_at: 1000,
            }],
            items: vec![crate::planner::PlannerItem {
                id: "forged-item".to_string(),
                list_id: "forged-list".to_string(),
                words: "not yours".to_string(),
                done: false,
                done_at: None,
                due_at: None,
                remind_at: None,
                reminded_at: None,
                repeat: "none".to_string(),
                days: Vec::new(),
                weekdays: Vec::new(),
                created_at: 1000,
                updated_at: 1000,
            }],
            tombstones: vec![crate::planner::PlannerTombstone {
                id: "forged-item".to_string(),
                owner: "othermember".to_string(),
                list_id: "forged-list".to_string(),
                deleted_at: 2000,
            }],
        };
        b.merge_slice(forged, "labmember.test")
            .expect("merge forged");
        assert!(
            b.lists_for("othermember", "2026-01-05")
                .expect("lists")
                .is_empty()
        );
        assert!(b.items_of("forged-list").expect("items").is_empty());
        assert!(
            b.lists_for("labmember", "2026-01-05")
                .expect("lists")
                .is_empty()
        );
    }

    // ---- Run #9 Lane A: contacts node-to-node sync proofs ----
    fn pull_contacts_slice(contacts: &ContactsStore, identity: &str, since: u64) -> ContactsSlice {
        let messages =
            MessageStore::load_from_path(tempdir().expect("tempdir").path().join("messages.json"))
                .expect("message store");
        let pairing = PairingManager::load_from_path(
            tempdir().expect("tempdir").path().join("trusted.json"),
            identity,
        )
        .expect("pairing manager");
        let kin = KinStore::load_from_path(tempdir().expect("tempdir").path().join("kin.json"))
            .expect("kin store");
        let planner = planner_store();
        let cache = SiblingCache::new("desktop".to_string());
        let phone_keys = test_keys();
        cache.replace(vec![SiblingDevice {
            identity: identity.to_string(),
            device_id: "phone".to_string(),
            address: "http://192.168.1.20:7332".to_string(),
            public_key: phone_keys.public_key_base64(),
            tls_certificate_sha256: None,
            last_seen_unix: 1,
        }]);
        let request =
            SyncPullRequest::sign(identity, "phone", since, &phone_keys).expect("sign request");
        handle_pull(
            &request,
            &cache,
            &messages,
            &pairing,
            &kin,
            &planner,
            contacts,
            &saves_store(),
        )
        .expect("handle pull")
        .contacts
    }
    fn cinput(name: &str) -> crate::contacts::ContactInput {
        crate::contacts::ContactInput {
            name: name.to_string(),
            phones: vec!["555-0100".to_string()],
            emails: vec![],
            address: None,
            note: None,
        }
    }

    #[test]
    fn contacts_sync_create_edit_delete_travels_no_resurrection_and_newer_wins() {
        let a = contacts_store();
        let b = contacts_store();
        let c = a.create("labmember", &cinput("Ada"), 1000).expect("create");
        a.create("othermember", &cinput("Secret"), 1000)
            .expect("other");
        let slice = pull_contacts_slice(&a, "labmember.test", 0);
        assert_eq!(slice.contacts.len(), 1, "other member never served");
        assert!(slice.contacts.iter().all(|x| x.owner == "labmember"));
        let stale = slice.clone();
        b.merge_slice(slice, "labmember.test").expect("merge");
        assert_eq!(b.list_for("labmember").expect("list").len(), 1);
        // newer edit beats older copy
        a.edit_partial(
            "labmember",
            &c.id,
            Some("Ada New"),
            None,
            None,
            None,
            None,
            2000,
        )
        .expect("edit");
        b.merge_slice(
            pull_contacts_slice(&a, "labmember.test", 1500),
            "labmember.test",
        )
        .expect("merge edit");
        assert_eq!(b.list_for("labmember").expect("list")[0].name, "Ada New");
        b.merge_slice(stale, "labmember.test")
            .expect("merge stale older");
        assert_eq!(
            b.list_for("labmember").expect("list")[0].name,
            "Ada New",
            "older copy must not overwrite newer edit"
        );
        // delete + tombstone, stale replay does not resurrect
        let stale2 = pull_contacts_slice(&a, "labmember.test", 0);
        a.remove("labmember", &c.id, 6000).expect("remove");
        let del = pull_contacts_slice(&a, "labmember.test", 0);
        assert_eq!(del.tombstones.len(), 1);
        b.merge_slice(del, "labmember.test").expect("merge delete");
        assert!(b.list_for("labmember").expect("list").is_empty());
        b.merge_slice(stale2, "labmember.test")
            .expect("merge stale pre-delete");
        assert!(
            b.list_for("labmember").expect("list").is_empty(),
            "deleted contact must stay deleted"
        );
    }

    #[test]
    fn contacts_sync_forged_slice_for_another_member_is_refused_wholesale() {
        let b = contacts_store();
        let forged = ContactsSlice {
            contacts: vec![
                crate::contacts::Contact {
                    id: "forged-1".to_string(),
                    owner: "othermember".to_string(),
                    name: "Secret".to_string(),
                    phones: vec![],
                    emails: vec![],
                    address: None,
                    note: None,
                    created_at: 1000,
                    updated_at: 1000,
                },
                crate::contacts::Contact {
                    id: "legit-1".to_string(),
                    owner: "labmember".to_string(),
                    name: "Legit".to_string(),
                    phones: vec![],
                    emails: vec![],
                    address: None,
                    note: None,
                    created_at: 1000,
                    updated_at: 1000,
                },
            ],
            tombstones: vec![],
        };
        b.merge_slice(forged, "labmember.test")
            .expect("merge forged");
        assert!(b.list_for("othermember").expect("list").is_empty());
        assert!(
            b.list_for("labmember").expect("list").is_empty(),
            "mixed forged slice is refused wholesale"
        );
    }

    #[test]
    fn old_format_sync_response_without_contacts_field_still_parses() {
        let parsed: SyncPullResponse =
            serde_json::from_str(r#"{"messages":[],"trusted_devices":[],"revocations":[]}"#)
                .expect("old-format must parse");
        assert!(parsed.contacts.contacts.is_empty());
        assert!(parsed.contacts.tombstones.is_empty());
    }

    #[test]
    fn old_format_sync_response_without_planner_field_still_parses() {
        // (f) a pre-planner-sync peer's response has no planner field.
        let parsed: SyncPullResponse =
            serde_json::from_str(r#"{"messages":[],"trusted_devices":[],"revocations":[]}"#)
                .expect("old-format response must parse");
        assert!(parsed.planner.lists.is_empty());
        assert!(parsed.planner.items.is_empty());
        assert!(parsed.planner.tombstones.is_empty());
    }

    // ---- Run #15 Lane A: saves node-to-node sync proof ----
    fn pull_saves_slice(saves: &SavesStore, identity: &str, since: u64) -> SavesSlice {
        let messages =
            MessageStore::load_from_path(tempdir().expect("tempdir").path().join("messages.json"))
                .expect("message store");
        let pairing = PairingManager::load_from_path(
            tempdir().expect("tempdir").path().join("trusted.json"),
            identity,
        )
        .expect("pairing manager");
        let kin = KinStore::load_from_path(tempdir().expect("tempdir").path().join("kin.json"))
            .expect("kin store");
        let planner = planner_store();
        let contacts = contacts_store();
        let cache = SiblingCache::new("desktop".to_string());
        let phone_keys = test_keys();
        cache.replace(vec![SiblingDevice {
            identity: identity.to_string(),
            device_id: "phone".to_string(),
            address: "http://192.168.1.20:7332".to_string(),
            public_key: phone_keys.public_key_base64(),
            tls_certificate_sha256: None,
            last_seen_unix: 1,
        }]);
        let request =
            SyncPullRequest::sign(identity, "phone", since, &phone_keys).expect("sign request");
        handle_pull(
            &request, &cache, &messages, &pairing, &kin, &planner, &contacts, saves,
        )
        .expect("handle pull")
        .saves
    }

    #[test]
    fn saves_sync_bundle_travels_end_to_end_and_other_member_never_does() {
        use crate::saves::{SaveBundle, SaveFile, SavesSlice};
        use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
        use sha2::{Digest, Sha256};
        let bytes = b"grand-prix-gold";
        let hash: String = Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let file = SaveFile {
            path: "save.dat".to_string(),
            sha256: hash,
            data_b64: B64.encode(bytes),
        };
        let a = saves_store();
        let b = saves_store();
        a.merge_slice(
            SavesSlice {
                bundles: vec![SaveBundle {
                    game_id: "mario-kart-8-wiiu".to_string(),
                    owner: "labmember".to_string(),
                    stamp: 1000,
                    origin_device: "device-a".to_string(),
                    files: vec![file],
                }],
            },
            "labmember.test",
        )
        .expect("seed a");
        // Another member's save standing on A is never served to labmember.
        let other = SaveBundle {
            game_id: "mario-kart-8-wiiu".to_string(),
            owner: "othermember".to_string(),
            stamp: 1000,
            origin_device: "device-a".to_string(),
            files: vec![SaveFile {
                path: "x.dat".to_string(),
                sha256: Sha256::digest(b"x")
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect(),
                data_b64: B64.encode(b"x"),
            }],
        };
        a.merge_slice(
            SavesSlice {
                bundles: vec![other],
            },
            "othermember.test",
        )
        .expect("seed other");
        let slice = pull_saves_slice(&a, "labmember.test", 0);
        assert_eq!(slice.bundles.len(), 1);
        assert_eq!(slice.bundles[0].owner, "labmember");
        b.merge_slice(slice, "labmember.test")
            .expect("merge into b");
        let b_slice = b.slice_for_owner("labmember", 0).expect("b slice");
        assert_eq!(b_slice.bundles.len(), 1);
        assert_eq!(
            B64.decode(b_slice.bundles[0].files[0].data_b64.as_bytes())
                .expect("decode"),
            bytes
        );
        assert!(
            b.slice_for_owner("othermember", 0)
                .expect("b other")
                .bundles
                .is_empty()
        );
        // An incremental pull after the stamp serves nothing new.
        assert!(
            pull_saves_slice(&a, "labmember.test", 1000)
                .bundles
                .is_empty()
        );
    }

    #[test]
    fn old_format_sync_response_without_saves_field_still_parses() {
        let parsed: SyncPullResponse =
            serde_json::from_str(r#"{"messages":[],"trusted_devices":[],"revocations":[]}"#)
                .expect("old-format must parse");
        assert!(parsed.saves.bundles.is_empty());
    }

    // ---- Run #18: the served member (account split) ----
    //
    // A node whose identity still reads `knight.*` but whose
    // Core config names `maxwell` as the served member syncs
    // maxwell's planner, contacts, and saves — and only
    // maxwell's. With no served member named, the identity
    // label remains the owner, exactly as before.

    #[test]
    fn sync_owner_for_prefers_the_served_member_and_falls_back_to_the_identity() {
        assert_eq!(
            sync_owner_for("knight.macksie.local", Some("maxwell")).as_deref(),
            Some("maxwell")
        );
        assert_eq!(
            sync_owner_for("knight.macksie.local", Some("  Maxwell ")).as_deref(),
            Some("maxwell"),
            "the served name is normalized like every owner name"
        );
        assert_eq!(
            sync_owner_for("knight.macksie.local", None).as_deref(),
            Some("knight")
        );
        assert_eq!(
            sync_owner_for("knight.macksie.local", Some("  ")).as_deref(),
            Some("knight"),
            "a blank served name is no name at all"
        );
        assert_eq!(sync_owner_for("", None), None);
    }

    fn pull_served(
        planner: &PlannerStore,
        contacts: &ContactsStore,
        saves: &SavesStore,
        identity: &str,
        served: Option<&str>,
    ) -> SyncPullResponse {
        let messages =
            MessageStore::load_from_path(tempdir().expect("tempdir").path().join("messages.json"))
                .expect("message store");
        let pairing = PairingManager::load_from_path(
            tempdir().expect("tempdir").path().join("trusted.json"),
            identity,
        )
        .expect("pairing manager");
        let kin = KinStore::load_from_path(tempdir().expect("tempdir").path().join("kin.json"))
            .expect("kin store");
        let cache = SiblingCache::new("desktop".to_string());
        let phone_keys = test_keys();
        cache.replace(vec![SiblingDevice {
            identity: identity.to_string(),
            device_id: "phone".to_string(),
            address: "http://192.168.1.20:7332".to_string(),
            public_key: phone_keys.public_key_base64(),
            tls_certificate_sha256: None,
            last_seen_unix: 1,
        }]);
        let request =
            SyncPullRequest::sign(identity, "phone", 0, &phone_keys).expect("sign request");
        handle_pull_served(
            &request, &cache, &messages, &pairing, &kin, planner, contacts, saves, served,
        )
        .expect("handle pull served")
    }

    #[test]
    fn served_member_syncs_on_a_knight_identity_node_and_knight_no_longer_does() {
        use crate::saves::{SaveBundle, SaveFile, SavesSlice};
        use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
        use sha2::{Digest, Sha256};
        // Node A: identity knight.*, served member maxwell.
        let planner_a = planner_store();
        planner_a
            .create_list("maxwell", "Bills", "list", 100)
            .expect("maxwell list");
        planner_a
            .create_list("knight", "Public", "list", 100)
            .expect("knight list");
        let contacts_a = contacts_store();
        contacts_a
            .create("maxwell", &cinput("Ada"), 1000)
            .expect("maxwell contact");
        contacts_a
            .create("knight", &cinput("Public"), 1000)
            .expect("knight contact");
        let saves_a = saves_store();
        let file = |bytes: &[u8]| SaveFile {
            path: "save.dat".to_string(),
            sha256: Sha256::digest(bytes)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect(),
            data_b64: B64.encode(bytes),
        };
        saves_a
            .merge_slice_for_owner(
                SavesSlice {
                    bundles: vec![SaveBundle {
                        game_id: "mario-kart-8-wiiu".to_string(),
                        owner: "maxwell".to_string(),
                        stamp: 1000,
                        origin_device: "device-a".to_string(),
                        files: vec![file(b"maxwell-save")],
                    }],
                },
                "maxwell",
            )
            .expect("seed maxwell save");
        // The served pull carries maxwell's world only.
        let response = pull_served(
            &planner_a,
            &contacts_a,
            &saves_a,
            "knight.macksie.local",
            Some("maxwell"),
        );
        assert_eq!(response.planner.lists.len(), 1);
        assert!(
            response
                .planner
                .lists
                .iter()
                .all(|list| list.owner == "maxwell")
        );
        assert_eq!(response.contacts.contacts.len(), 1);
        assert!(
            response
                .contacts
                .contacts
                .iter()
                .all(|c| c.owner == "maxwell")
        );
        assert_eq!(response.saves.bundles.len(), 1);
        assert_eq!(response.saves.bundles[0].owner, "maxwell");
        // Node B (same identity, same served member) lands it
        // under maxwell; a knight slice is refused there.
        let planner_b = planner_store();
        planner_b
            .merge_slice_for_owner(response.planner.clone(), "maxwell")
            .expect("merge planner");
        assert_eq!(
            planner_b
                .lists_for("maxwell", "2026-01-05")
                .expect("lists")
                .len(),
            1
        );
        assert!(
            planner_b
                .lists_for("knight", "2026-01-05")
                .expect("lists")
                .is_empty()
        );
        let saves_b = saves_store();
        saves_b
            .merge_slice_for_owner(response.saves.clone(), "maxwell")
            .expect("merge saves");
        assert_eq!(
            saves_b
                .slice_for_owner("maxwell", 0)
                .expect("slice")
                .bundles
                .len(),
            1
        );
        saves_b
            .merge_slice_for_owner(
                SavesSlice {
                    bundles: vec![SaveBundle {
                        game_id: "mario-kart-8-wiiu".to_string(),
                        owner: "knight".to_string(),
                        stamp: 2000,
                        origin_device: "device-a".to_string(),
                        files: vec![file(b"knight-save")],
                    }],
                },
                "maxwell",
            )
            .expect("knight bundle offered to a maxwell node");
        assert!(
            saves_b
                .slice_for_owner("knight", 0)
                .expect("slice")
                .bundles
                .is_empty()
        );
        // And the plain identity pull on the same stores still
        // serves knight — the served member is the node's
        // config choice, not a rename of the identity.
        let identity_response = pull_served(
            &planner_a,
            &contacts_a,
            &saves_a,
            "knight.macksie.local",
            None,
        );
        assert!(
            identity_response
                .planner
                .lists
                .iter()
                .all(|list| list.owner == "knight")
        );
        assert_eq!(identity_response.planner.lists.len(), 1);
    }
}
