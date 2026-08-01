//! Kin continuity ledger v1 — the private, per-person history.
//!
//! Spec: `docs/KIN_CONTINUITY_LEDGER_V1.md`. This is the first-prototype
//! deterministic simulator: signed append-only events, resource manifests,
//! tombstones, checkpoints with Merkle roots, deterministic conflict rules,
//! and a three-peer drill that proves repair, no resurrection, and identical
//! roots on healthy peers. Test-only identities and synthetic content, per
//! the spec. Production crypto, erasure coding, and compression libraries
//! need separate review before integration (owner: P7).

use crate::error::AppResult;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const CONTINUITY_PROTOCOL_VERSION: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventType {
    Create,
    Update,
    Delete,
    Grant,
    Revoke,
    KeyEpoch,
    Recovery,
}

impl EventType {
    pub fn as_str(&self) -> &'static str {
        match self {
            EventType::Create => "create",
            EventType::Update => "update",
            EventType::Delete => "delete",
            EventType::Grant => "grant",
            EventType::Revoke => "revoke",
            EventType::KeyEpoch => "key-epoch",
            EventType::Recovery => "recovery",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErasureParameters {
    pub required: usize,
    pub total: usize,
}

// ---------------------------------------------------------------------------
// Signed records. Each record derives its ID from its own canonical proof
// bytes, then signs the proof bytes bound to that ID, so verification is:
// recompute the ID, compare, then verify the signature.
// ---------------------------------------------------------------------------

fn frame(destination: &mut Vec<u8>, value: &[u8]) {
    destination.extend_from_slice(&(value.len() as u32).to_be_bytes());
    destination.extend_from_slice(value);
}

fn verify_ed25519(
    proof: &[u8],
    signature_base64: &str,
    public_key_base64: &str,
    record_name: &str,
) -> Result<(), String> {
    let public_key_data = STANDARD
        .decode(public_key_base64)
        .map_err(|e| format!("invalid {record_name} public key encoding: {e}"))?;
    let public_key_bytes: [u8; 32] = public_key_data
        .try_into()
        .map_err(|_| format!("{record_name} public key must be 32 bytes"))?;
    let verifying_key = VerifyingKey::from_bytes(&public_key_bytes)
        .map_err(|e| format!("invalid {record_name} public key: {e}"))?;
    let signature_data = STANDARD
        .decode(signature_base64)
        .map_err(|e| format!("invalid {record_name} signature encoding: {e}"))?;
    let signature = Signature::from_slice(&signature_data)
        .map_err(|e| format!("invalid {record_name} signature: {e}"))?;
    verifying_key
        .verify_strict(proof, &signature)
        .map_err(|_| format!("{record_name} signature verification failed"))
}

fn sign_ed25519(proof: &[u8], key: &SigningKey) -> Result<String, String> {
    let signature: Signature = key.sign(proof);
    Ok(STANDARD.encode(signature.to_bytes()))
}

fn bind_id_and_sign(proof: &[u8], id: &str, key: &SigningKey) -> Result<String, String> {
    let mut bound = proof.to_vec();
    frame(&mut bound, id.as_bytes());
    sign_ed25519(&bound, key)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    pub protocol_version: u8,
    pub event_id: String,
    pub event_type: EventType,
    pub issuer_identity: String,
    pub issuer_device: String,
    pub resource_id: String,
    pub causal_parents: Vec<String>,
    pub key_epoch: u64,
    pub logical_sequence: u64,
    pub created_at_unix: u64,
    pub expires_at_unix: Option<u64>,
    pub payload_hash: String,
    pub signature: String,
}

impl Event {
    pub fn proof_bytes(&self) -> Result<Vec<u8>, String> {
        if self.protocol_version != CONTINUITY_PROTOCOL_VERSION {
            return Err("unsupported continuity protocol version".into());
        }
        let mut proof = Vec::new();
        proof.extend_from_slice(b"MACKSIE-CONTINUITY-EVENT");
        frame(&mut proof, &[self.protocol_version]);
        frame(&mut proof, self.event_type.as_str().as_bytes());
        frame(&mut proof, self.issuer_identity.as_bytes());
        frame(&mut proof, self.issuer_device.as_bytes());
        frame(&mut proof, self.resource_id.as_bytes());
        frame(
            &mut proof,
            &(self.causal_parents.len() as u32).to_be_bytes(),
        );
        for parent in &self.causal_parents {
            frame(&mut proof, parent.as_bytes());
        }
        frame(&mut proof, &self.key_epoch.to_be_bytes());
        frame(&mut proof, &self.logical_sequence.to_be_bytes());
        frame(&mut proof, &self.created_at_unix.to_be_bytes());
        frame(
            &mut proof,
            &self.expires_at_unix.unwrap_or(u64::MAX).to_be_bytes(),
        );
        frame(&mut proof, self.payload_hash.as_bytes());
        Ok(proof)
    }

    pub fn derived_event_id(&self) -> Result<String, String> {
        Ok(blake3::hash(&self.proof_bytes()?).to_hex().to_string())
    }

    fn signed_bytes(&self) -> Result<Vec<u8>, String> {
        let mut proof = self.proof_bytes()?;
        frame(&mut proof, self.event_id.as_bytes());
        Ok(proof)
    }

    /// Signs this event in place: derives its ID, then signs proof||id.
    pub fn sign(&mut self, key: &SigningKey) -> Result<(), String> {
        self.event_id = self.derived_event_id()?;
        self.signature = bind_id_and_sign(&self.proof_bytes()?, &self.event_id, key)?;
        Ok(())
    }

    pub fn verify(&self, public_key_base64: &str) -> Result<(), String> {
        let derived = self.derived_event_id()?;
        if derived != self.event_id {
            return Err("event ID does not match its own proof bytes".into());
        }
        verify_ed25519(
            &self.signed_bytes()?,
            &self.signature,
            public_key_base64,
            "continuity event",
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceManifest {
    pub protocol_version: u8,
    pub resource_id: String,
    pub version_event_id: String,
    pub ciphertext_object_id: String,
    pub ciphertext_length: u64,
    pub chunking_algorithm: String,
    pub compression_algorithm: String,
    pub encryption_suite: String,
    pub key_epoch: u64,
    pub erasure_parameters: ErasureParameters,
    pub fragment_commitments: Vec<String>,
    pub previous_version_event_id: Option<String>,
    pub retention_class: String,
}

// A tombstone is a scar. It guards the forks so no deleted timeline resurfaces.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tombstone {
    pub protocol_version: u8,
    pub tombstone_id: String,
    pub resource_id: String,
    pub deleted_version_boundary: String,
    pub issuer_identity: String,
    pub issuer_device: String,
    pub deletion_epoch: u64,
    pub retention_until_unix: Option<u64>,
    pub signature: String,
}

impl Tombstone {
    pub fn proof_bytes(&self) -> Result<Vec<u8>, String> {
        if self.protocol_version != CONTINUITY_PROTOCOL_VERSION {
            return Err("unsupported continuity protocol version".into());
        }
        let mut proof = Vec::new();
        proof.extend_from_slice(b"MACKSIE-CONTINUITY-TOMBSTONE");
        frame(&mut proof, &[self.protocol_version]);
        frame(&mut proof, self.resource_id.as_bytes());
        frame(&mut proof, self.deleted_version_boundary.as_bytes());
        frame(&mut proof, self.issuer_identity.as_bytes());
        frame(&mut proof, self.issuer_device.as_bytes());
        frame(&mut proof, &self.deletion_epoch.to_be_bytes());
        frame(
            &mut proof,
            &self.retention_until_unix.unwrap_or(u64::MAX).to_be_bytes(),
        );
        Ok(proof)
    }

    pub fn derived_tombstone_id(&self) -> Result<String, String> {
        Ok(blake3::hash(&self.proof_bytes()?).to_hex().to_string())
    }

    fn signed_bytes(&self) -> Result<Vec<u8>, String> {
        let mut proof = self.proof_bytes()?;
        frame(&mut proof, self.tombstone_id.as_bytes());
        Ok(proof)
    }

    pub fn sign(&mut self, key: &SigningKey) -> Result<(), String> {
        self.tombstone_id = self.derived_tombstone_id()?;
        self.signature = bind_id_and_sign(&self.proof_bytes()?, &self.tombstone_id, key)?;
        Ok(())
    }

    pub fn verify(&self, public_key_base64: &str) -> Result<(), String> {
        let derived = self.derived_tombstone_id()?;
        if derived != self.tombstone_id {
            return Err("tombstone ID does not match its own proof bytes".into());
        }
        verify_ed25519(
            &self.signed_bytes()?,
            &self.signature,
            public_key_base64,
            "continuity tombstone",
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Checkpoint {
    pub protocol_version: u8,
    pub checkpoint_id: String,
    pub identity: String,
    pub device: String,
    pub accepted_event_root: String,
    pub resource_head_root: String,
    pub tombstone_root: String,
    pub revoked_device_root: String,
    pub key_epoch: u64,
    pub previous_checkpoint: Option<String>,
    pub signature: String,
}

impl Checkpoint {
    pub fn proof_bytes(&self) -> Result<Vec<u8>, String> {
        if self.protocol_version != CONTINUITY_PROTOCOL_VERSION {
            return Err("unsupported continuity protocol version".into());
        }
        let mut proof = Vec::new();
        proof.extend_from_slice(b"MACKSIE-CONTINUITY-CHECKPOINT");
        frame(&mut proof, &[self.protocol_version]);
        frame(&mut proof, self.identity.as_bytes());
        frame(&mut proof, self.device.as_bytes());
        frame(&mut proof, self.accepted_event_root.as_bytes());
        frame(&mut proof, self.resource_head_root.as_bytes());
        frame(&mut proof, self.tombstone_root.as_bytes());
        frame(&mut proof, self.revoked_device_root.as_bytes());
        frame(&mut proof, &self.key_epoch.to_be_bytes());
        frame(
            &mut proof,
            self.previous_checkpoint.as_deref().unwrap_or("").as_bytes(),
        );
        Ok(proof)
    }

    pub fn derived_checkpoint_id(&self) -> Result<String, String> {
        Ok(blake3::hash(&self.proof_bytes()?).to_hex().to_string())
    }

    fn signed_bytes(&self) -> Result<Vec<u8>, String> {
        let mut proof = self.proof_bytes()?;
        frame(&mut proof, self.checkpoint_id.as_bytes());
        Ok(proof)
    }

    pub fn sign(&mut self, key: &SigningKey) -> Result<(), String> {
        self.checkpoint_id = self.derived_checkpoint_id()?;
        self.signature = bind_id_and_sign(&self.proof_bytes()?, &self.checkpoint_id, key)?;
        Ok(())
    }

    pub fn verify(&self, public_key_base64: &str) -> Result<(), String> {
        let derived = self.derived_checkpoint_id()?;
        if derived != self.checkpoint_id {
            return Err("checkpoint ID does not match its own proof bytes".into());
        }
        verify_ed25519(
            &self.signed_bytes()?,
            &self.signature,
            public_key_base64,
            "continuity checkpoint",
        )
    }
}

// ---------------------------------------------------------------------------
// Merkle roots
// ---------------------------------------------------------------------------

/// Deterministic Merkle root over an unordered set of items. Items are sorted
/// before hashing so two peers that applied the same set in any order compute
/// the same root. The empty set has a fixed root.
pub fn merkle_root(items: &[String]) -> String {
    let mut leaves: Vec<String> = items.to_vec();
    leaves.sort();
    let mut level: Vec<[u8; 32]> = leaves
        .iter()
        .map(|item| {
            let mut h = blake3::Hasher::new();
            h.update(b"macksie-continuity-leaf");
            h.update(item.as_bytes());
            *h.finalize().as_bytes()
        })
        .collect();
    while level.len() > 1 {
        let mut next: Vec<[u8; 32]> = Vec::with_capacity(level.len().div_ceil(2));
        for pair in level.chunks(2) {
            let mut h = blake3::Hasher::new();
            h.update(&pair[0]);
            if pair.len() == 2 {
                h.update(&pair[1]);
            } else {
                h.update(&pair[0]);
            }
            next.push(*h.finalize().as_bytes());
        }
        level = next;
    }
    match level.first() {
        Some(root) => blake3::Hash::from_bytes(*root).to_hex().to_string(),
        None => {
            let mut h = blake3::Hasher::new();
            h.update(b"macksie-continuity-empty");
            h.finalize().to_hex().to_string()
        }
    }
}

// ---------------------------------------------------------------------------
// Ledger
// ---------------------------------------------------------------------------

/// A private, per-person continuity ledger. Peers are devices of one identity
/// with registered public keys. Events are accepted only from registered,
/// non-revoked devices, and never resurrect a tombstoned resource.
#[derive(Debug)]
pub struct ContinuityLedger {
    pub identity: String,
    pub device: String,
    signing_key: SigningKey,
    device_public_keys: BTreeMap<String, String>,
    revoked_devices: BTreeSet<String>,
    accepted_events: BTreeMap<String, Event>,
    resource_heads: BTreeMap<String, String>,
    tombstones: BTreeMap<String, Tombstone>,
    manifests: BTreeMap<String, ResourceManifest>,
    key_epoch: u64,
}

impl ContinuityLedger {
    pub fn new(identity: &str, device: &str, signing_key: SigningKey) -> Self {
        let mut ledger = Self {
            identity: identity.to_string(),
            device: device.to_string(),
            signing_key,
            device_public_keys: BTreeMap::new(),
            revoked_devices: BTreeSet::new(),
            accepted_events: BTreeMap::new(),
            resource_heads: BTreeMap::new(),
            tombstones: BTreeMap::new(),
            manifests: BTreeMap::new(),
            key_epoch: 1,
        };
        ledger.register_device(device, &ledger.signing_key.verifying_key());
        ledger
    }

    pub fn signing_public_key_base64(&self) -> String {
        STANDARD.encode(self.signing_key.verifying_key().to_bytes())
    }

    pub fn register_device(&mut self, device: &str, verifying_key: &VerifyingKey) {
        self.device_public_keys.insert(
            device.to_string(),
            STANDARD.encode(verifying_key.to_bytes()),
        );
    }

    /// Issues a signed device-revocation event. A revoked device cannot
    /// publish new state anywhere the event has replicated.
    pub fn revoke_device(&mut self, target: &str) -> AppResult<Event> {
        if target == self.device {
            return Err("cannot revoke this ledger's own device".into());
        }
        if !self.device_public_keys.contains_key(target) {
            return Err(format!("unknown device '{target}'"));
        }
        self.issue_event(
            EventType::Revoke,
            &format!("device:{target}"),
            vec![],
            0,
            "device-revocation",
        )
    }

    fn mark_revoked(&mut self, target: &str) {
        self.revoked_devices.insert(target.to_string());
        self.device_public_keys.remove(target);
        self.key_epoch += 1;
    }

    pub fn is_device_revoked(&self, device: &str) -> bool {
        self.revoked_devices.contains(device)
    }

    pub fn key_epoch(&self) -> u64 {
        self.key_epoch
    }

    fn device_key(&self, device: &str) -> Result<&String, String> {
        self.device_public_keys
            .get(device)
            .ok_or_else(|| format!("unknown or revoked device '{device}'"))
    }

    // -- event issuance ----------------------------------------------------

    /// Builds and signs a new event from this device. `parent` is the current
    /// head event ID of `resource_id` when the caller provides it.
    #[allow(clippy::too_many_arguments)]
    pub fn issue_event(
        &mut self,
        event_type: EventType,
        resource_id: &str,
        causal_parents: Vec<String>,
        logical_sequence: u64,
        payload_hash: &str,
    ) -> AppResult<Event> {
        let mut event = Event {
            protocol_version: CONTINUITY_PROTOCOL_VERSION,
            event_id: String::new(),
            event_type,
            issuer_identity: self.identity.clone(),
            issuer_device: self.device.clone(),
            resource_id: resource_id.to_string(),
            causal_parents,
            key_epoch: self.key_epoch,
            logical_sequence,
            created_at_unix: 1_800_000_000,
            expires_at_unix: None,
            payload_hash: payload_hash.to_string(),
            signature: String::new(),
        };
        event
            .sign(&self.signing_key)
            .map_err(|e| format!("could not sign event: {e}"))?;
        self.apply_event(event.clone())
            .map_err(|e| format!("issued event rejected by own ledger: {e}"))?;
        Ok(event)
    }

    // -- event acceptance --------------------------------------------------

    // The future is never written. The ledger only remembers what was.
    pub fn apply_event(&mut self, event: Event) -> Result<(), String> {
        if event.protocol_version != CONTINUITY_PROTOCOL_VERSION {
            return Err("unsupported continuity protocol version".into());
        }
        if event.issuer_identity != self.identity {
            return Err(format!(
                "event from foreign identity '{}' not accepted on '{}'",
                event.issuer_identity, self.identity
            ));
        }
        let public_key = self.device_key(&event.issuer_device)?.clone();
        event.verify(&public_key)?;

        // A revoked device cannot publish new state.
        if self.is_device_revoked(&event.issuer_device) {
            return Err(format!(
                "revoked device '{}' cannot publish new state",
                event.issuer_device
            ));
        }

        // Idempotent: an event already in the accepted set is history and is
        // not re-examined. This lets reconciliation replay the full event set
        // even after a tombstone exists; the tombstone only blocks NEW events.
        if self.accepted_events.contains_key(&event.event_id) {
            return Ok(());
        }

        // Tombstones beat older events for the same resource: no resurrection.
        if let Some(tombstone) = self.tombstones.get(&event.resource_id) {
            let boundary = self
                .accepted_events
                .get(&tombstone.deleted_version_boundary)
                .map(|e| e.logical_sequence)
                .unwrap_or(u64::MAX);
            if event.logical_sequence <= boundary {
                return Err(format!(
                    "resource '{}' was deleted through sequence {boundary}; event sequence {} would resurrect it",
                    event.resource_id, event.logical_sequence
                ));
            }
        }

        // Both offline edits are retained; the head is chosen deterministically
        // by (sequence desc, event_id desc), not by arrival order.
        let is_revoke = event.event_type == EventType::Revoke;
        self.accepted_events
            .insert(event.event_id.clone(), event.clone());

        if is_revoke {
            let target = event
                .resource_id
                .strip_prefix("device:")
                .ok_or("revoke event resource must be 'device:<id>'")?
                .to_string();
            self.mark_revoked(&target);
            return Ok(());
        }

        let promote = match self.resource_heads.get(&event.resource_id) {
            Some(current_id) => {
                let current = &self.accepted_events[current_id];
                event.logical_sequence > current.logical_sequence
                    || (event.logical_sequence == current.logical_sequence
                        && event.event_id > current.event_id)
            }
            None => true,
        };
        if promote {
            self.resource_heads
                .insert(event.resource_id.clone(), event.event_id.clone());
        }
        Ok(())
    }

    // -- manifests ---------------------------------------------------------

    pub fn apply_manifest(&mut self, manifest: ResourceManifest) -> Result<(), String> {
        if !self
            .accepted_events
            .contains_key(&manifest.version_event_id)
        {
            return Err(format!(
                "manifest references unknown version event '{}'",
                manifest.version_event_id
            ));
        }
        self.manifests
            .insert(manifest.version_event_id.clone(), manifest);
        Ok(())
    }

    pub fn manifest_for(&self, version_event_id: &str) -> Option<&ResourceManifest> {
        self.manifests.get(version_event_id)
    }

    // -- tombstones --------------------------------------------------------

    pub fn issue_tombstone(
        &mut self,
        resource_id: &str,
        version_event_id: &str,
    ) -> AppResult<Tombstone> {
        let mut tombstone = Tombstone {
            protocol_version: CONTINUITY_PROTOCOL_VERSION,
            tombstone_id: String::new(),
            resource_id: resource_id.to_string(),
            deleted_version_boundary: version_event_id.to_string(),
            issuer_identity: self.identity.clone(),
            issuer_device: self.device.clone(),
            deletion_epoch: self.key_epoch,
            retention_until_unix: None,
            signature: String::new(),
        };
        tombstone
            .sign(&self.signing_key)
            .map_err(|e| format!("could not sign tombstone: {e}"))?;
        self.apply_tombstone(tombstone.clone())
            .map_err(|e| format!("issued tombstone rejected by own ledger: {e}"))?;
        Ok(tombstone)
    }

    pub fn apply_tombstone(&mut self, tombstone: Tombstone) -> Result<(), String> {
        if tombstone.protocol_version != CONTINUITY_PROTOCOL_VERSION {
            return Err("unsupported continuity protocol version".into());
        }
        if tombstone.issuer_identity != self.identity {
            return Err("tombstone from foreign identity rejected".into());
        }
        let public_key = self.device_key(&tombstone.issuer_device)?.clone();
        tombstone.verify(&public_key)?;
        self.resource_heads.remove(&tombstone.resource_id);
        self.tombstones
            .insert(tombstone.resource_id.clone(), tombstone);
        Ok(())
    }

    // -- queries -----------------------------------------------------------

    pub fn event(&self, event_id: &str) -> Option<&Event> {
        self.accepted_events.get(event_id)
    }

    pub fn accepted_event_ids(&self) -> Vec<String> {
        self.accepted_events.keys().cloned().collect()
    }

    pub fn head(&self, resource_id: &str) -> Option<&Event> {
        self.resource_heads
            .get(resource_id)
            .and_then(|id| self.accepted_events.get(id))
    }

    pub fn head_event_id(&self, resource_id: &str) -> Option<&String> {
        self.resource_heads.get(resource_id)
    }

    pub fn is_deleted(&self, resource_id: &str) -> bool {
        self.tombstones.contains_key(resource_id)
    }

    pub fn tombstone(&self, resource_id: &str) -> Option<&Tombstone> {
        self.tombstones.get(resource_id)
    }

    pub fn revoked_devices(&self) -> Vec<String> {
        self.revoked_devices.iter().cloned().collect()
    }

    // -- Merkle roots ------------------------------------------------------

    pub fn accepted_event_root(&self) -> String {
        merkle_root(&self.accepted_event_ids())
    }

    pub fn resource_head_root(&self) -> String {
        let heads: Vec<String> = self
            .resource_heads
            .iter()
            .map(|(resource, event_id)| format!("{resource}\0{event_id}"))
            .collect();
        merkle_root(&heads)
    }

    pub fn tombstone_root(&self) -> String {
        let tombstones: Vec<String> = self
            .tombstones
            .iter()
            .map(|(resource, t)| format!("{resource}\0{}", t.tombstone_id))
            .collect();
        merkle_root(&tombstones)
    }

    pub fn revoked_device_root(&self) -> String {
        merkle_root(&self.revoked_devices())
    }

    // -- checkpoints -------------------------------------------------------

    pub fn build_checkpoint(&self) -> AppResult<Checkpoint> {
        let mut checkpoint = Checkpoint {
            protocol_version: CONTINUITY_PROTOCOL_VERSION,
            checkpoint_id: String::new(),
            identity: self.identity.clone(),
            device: self.device.clone(),
            accepted_event_root: self.accepted_event_root(),
            resource_head_root: self.resource_head_root(),
            tombstone_root: self.tombstone_root(),
            revoked_device_root: self.revoked_device_root(),
            key_epoch: self.key_epoch,
            previous_checkpoint: None,
            signature: String::new(),
        };
        checkpoint
            .sign(&self.signing_key)
            .map_err(|e| format!("could not sign checkpoint: {e}"))?;
        Ok(checkpoint)
    }

    // -- reconciliation ----------------------------------------------------

    // Two minds converging on the same truth. Dudes, this is how memory heals.
    /// Applies every record this peer knows to `other` in deterministic order
    /// (sorted event IDs), so both converge on the same accepted set and heads.
    pub fn reconcile_into(&self, other: &mut ContinuityLedger) -> Result<(), String> {
        let mut events: Vec<Event> = self.accepted_events.values().cloned().collect();
        events.sort_by(|a, b| a.event_id.cmp(&b.event_id));
        for event in events {
            other.apply_event(event)?;
        }
        let mut tombstones: Vec<Tombstone> = self.tombstones.values().cloned().collect();
        tombstones.sort_by(|a, b| a.tombstone_id.cmp(&b.tombstone_id));
        for tombstone in tombstones {
            other.apply_tombstone(tombstone)?;
        }
        let mut manifests: Vec<ResourceManifest> = self.manifests.values().cloned().collect();
        manifests.sort_by(|a, b| a.version_event_id.cmp(&b.version_event_id));
        for manifest in manifests {
            other.apply_manifest(manifest)?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Three-peer drill
// ---------------------------------------------------------------------------

use crate::replicator::{OpaqueFragment, reconstruct_object, seal_object};

/// Runs the spec's 10-step three-peer drill in-process with test-only
/// identities and synthetic content. Returns one line per step; every step
/// must pass or the drill fails with an error. This is the acceptance test
/// for the continuity ledger (P7), exercised here and by `cargo test`.
pub fn three_peer_drill() -> Result<Vec<String>, String> {
    let mut steps: Vec<String> = Vec::new();
    let identity = "maxwell.macksie.com";

    let phone_key = SigningKey::from_bytes(&[1; 32]);
    let tablet_key = SigningKey::from_bytes(&[2; 32]);
    let desktop_key = SigningKey::from_bytes(&[3; 32]);
    let rogue_key = SigningKey::from_bytes(&[9; 32]);

    let mut phone = ContinuityLedger::new(identity, "phone", phone_key.clone());
    let mut tablet = ContinuityLedger::new(identity, "tablet", tablet_key.clone());
    let mut desktop = ContinuityLedger::new(identity, "desktop", desktop_key.clone());

    for other in [&mut tablet, &mut desktop] {
        other.register_device("phone", &phone_key.verifying_key());
        other.register_device("tablet", &tablet_key.verifying_key());
        other.register_device("desktop", &desktop_key.verifying_key());
        other.register_device("rogue", &rogue_key.verifying_key());
    }
    phone.register_device("tablet", &tablet_key.verifying_key());
    phone.register_device("desktop", &desktop_key.verifying_key());
    phone.register_device("rogue", &rogue_key.verifying_key());

    let album = "album/family-photo";
    let note = "notes/old-todo";

    // Step 1: create, compress, encrypt symbolically, and fragment objects.
    let album_v1 = format!("family-photo v1: {}", "A".repeat(512));
    let note_v1 = "old todo, to be deleted".repeat(8);
    let (album_v1_event, album_v1_sealed, album_v1_frags) =
        seal_and_create(&mut phone, album, None, &album_v1)?;
    let (note_event, _note_sealed, _note_frags) =
        seal_and_create(&mut phone, note, None, &note_v1)?;
    let album_v1_key = album_v1_sealed.object_key;
    steps.push(
        "1. created test objects, compressed, encrypted with fresh keys, and fragmented (2-of-3)"
            .into(),
    );

    // Step 2: replicate signed manifests and events to two peers; storage
    // peers receive opaque fragments and manifests, never the object key.
    for peer in [&mut tablet, &mut desktop] {
        if let Some(event) = phone.event(&album_v1_event.event_id) {
            peer.apply_event(event.clone())?;
        }
        if let Some(event) = phone.event(&note_event.event_id) {
            peer.apply_event(event.clone())?;
        }
        if let Some(manifest) = phone.manifest_for(&album_v1_event.event_id) {
            peer.apply_manifest(manifest.clone())?;
        }
    }
    // Distribute v1 fragments: shard 1 to tablet, shard 2 to desktop.
    // Shard 0 stays with the owner (phone).
    let mut tablet_frags: Vec<OpaqueFragment> = Vec::new();
    let mut desktop_frags: Vec<OpaqueFragment> = Vec::new();
    for frag in &album_v1_frags {
        match frag.index {
            1 => tablet_frags.push(frag.clone()),
            2 => desktop_frags.push(frag.clone()),
            _ => {}
        }
    }
    for frag in &tablet_frags {
        assert_no_key(frag, &album_v1_key, "tablet")?;
    }
    for frag in &desktop_frags {
        assert_no_key(frag, &album_v1_key, "desktop")?;
    }
    steps.push(
        "2. signed manifests and events replicated to two peers; storage peers hold fragments only, no object keys"
            .into(),
    );

    // Step 3: take one peer (desktop) offline.
    steps.push("3. desktop peer taken offline".into());

    // Step 4: update one resource and delete another, while desktop is down.
    let album_v2 = format!("family-photo v2: {}", "B".repeat(768));
    let (album_v2_event, album_v2_sealed, album_v2_frags) = seal_and_create(
        &mut phone,
        album,
        Some(album_v1_event.event_id.clone()),
        &album_v2,
    )?;
    let tombstone = phone.issue_tombstone(note, &note_event.event_id)?;

    // The head must advance to v2, and the deleted resource must be gone.
    if phone.head_event_id(album) != Some(&album_v2_event.event_id) {
        return Err("step 4: updated resource head did not advance to v2".into());
    }
    if phone.head(note).is_some() {
        return Err("step 4: deleted resource still has a head".into());
    }
    steps.push(
        "4. updated family-photo to v2 and signed a tombstone for old-todo (desktop offline)"
            .into(),
    );

    // Replicate v2 to the online peer only: v2 event, manifest, and the
    // tombstone. Distribute v2 shard 1 to tablet; shard 0 stays on phone.
    tablet.apply_event(album_v2_event.clone())?;
    tablet.apply_manifest(album_v2_sealed.manifest.clone())?;
    tablet.apply_tombstone(tombstone.clone())?;
    tablet_frags.clear();
    for frag in &album_v2_frags {
        if frag.index == 1 {
            tablet_frags.push(frag.clone());
        }
    }
    let phone_v2_frags: Vec<OpaqueFragment> = album_v2_frags
        .iter()
        .filter(|f| f.index == 0)
        .cloned()
        .collect();

    // Step 5: remove enough active fragments to degrade redundancy. Only two
    // v2 shards exist (phone shard 0, tablet shard 1); drop tablet's copy,
    // leaving a single shard for a 2-of-3 code.
    tablet_frags.clear();
    let surviving_v2 = phone_v2_frags.len() + tablet_frags.len();
    if surviving_v2 >= 2 {
        return Err(format!(
            "step 5: redundancy was not degraded (still {surviving_v2} shards)"
        ));
    }
    steps.push(
        "5. degraded redundancy below the 2-of-3 recovery threshold (only one v2 fragment left)"
            .into(),
    );

    // Step 6: return the old peer.
    steps.push("6. desktop peer returns online".into());

    // Step 7: prove the valid current resource repairs. Desktop had only the
    // v1 state; it reconciles, learns v2, and the owner re-seeds fragments so
    // the object reconstructs and redundancy is restored to 3 copies.
    phone.reconcile_into(&mut desktop)?;
    phone.reconcile_into(&mut tablet)?;
    // Re-seed redundancy: shard 1 back to tablet, shard 2 now to desktop.
    tablet_frags.clear();
    desktop_frags.clear();
    for frag in &album_v2_frags {
        match frag.index {
            1 => tablet_frags.push(frag.clone()),
            2 => desktop_frags.push(frag.clone()),
            _ => {}
        }
    }
    let mut repair_frags = phone_v2_frags.clone();
    repair_frags.extend(tablet_frags.iter().cloned());
    repair_frags.extend(desktop_frags.iter().cloned());
    let restored = reconstruct_object(&album_v2_sealed, &repair_frags)
        .map_err(|e| format!("step 7: current resource failed to reconstruct: {e}"))?;
    if restored != album_v2.as_bytes() {
        return Err("step 7: reconstructed content does not match v2 plaintext".into());
    }
    if desktop.head_event_id(album) != Some(&album_v2_event.event_id) {
        return Err("step 7: desktop did not converge on the v2 head".into());
    }
    if repair_frags.len() < 3 {
        return Err("step 7: redundancy was not restored to 3 fragments".into());
    }
    steps.push(
        "7. v2 reconstructed correctly from fragments; desktop converged on v2; 3 fragments restored"
            .into(),
    );

    // Step 8: prove the deleted resource does not resurrect. Desktop still
    // holds the old note create event (replicated in step 2) and old v1
    // fragments; the tombstone must win. A fresh event for the deleted
    // resource with a sequence inside the deleted boundary must be rejected,
    // even though it is signed by a legitimate, non-revoked device.
    let mut resurrect = Event {
        protocol_version: CONTINUITY_PROTOCOL_VERSION,
        event_id: String::new(),
        event_type: EventType::Update,
        issuer_identity: identity.to_string(),
        issuer_device: "phone".to_string(),
        resource_id: note.to_string(),
        causal_parents: vec![note_event.event_id.clone()],
        key_epoch: 1,
        logical_sequence: 1,
        created_at_unix: 1_800_000_002,
        expires_at_unix: None,
        payload_hash: "resurrect-attempt".to_string(),
        signature: String::new(),
    };
    resurrect
        .sign(&phone_key)
        .map_err(|e| format!("could not sign resurrect event: {e}"))?;
    for (name, peer) in [
        ("phone", &mut phone),
        ("tablet", &mut tablet),
        ("desktop", &mut desktop),
    ] {
        if peer.apply_event(resurrect.clone()).is_ok() {
            return Err(format!("step 8: deleted resource resurrected on {name}"));
        }
    }
    if desktop.head(note).is_some() {
        return Err("step 8: deleted resource has a head after reconcile".into());
    }
    if !desktop.is_deleted(note) {
        return Err("step 8: desktop does not hold the tombstone".into());
    }
    steps.push("8. deleted old-todo did not resurrect: tombstone beats newer signed events".into());

    // Step 9: prove a revoked device cannot publish new state. The revocation
    // is itself a signed event, so it propagates to every peer.
    let revoke_event = phone.revoke_device("rogue").map_err(|e| e.to_string())?;
    phone.reconcile_into(&mut tablet)?;
    phone.reconcile_into(&mut desktop)?;
    if !tablet.is_device_revoked("rogue") || !desktop.is_device_revoked("rogue") {
        return Err("step 9: revocation did not propagate to all peers".into());
    }
    let mut rogue_event = Event {
        protocol_version: CONTINUITY_PROTOCOL_VERSION,
        event_id: String::new(),
        event_type: EventType::Update,
        issuer_identity: identity.to_string(),
        issuer_device: "rogue".to_string(),
        resource_id: album.to_string(),
        causal_parents: vec![album_v2_event.event_id.clone()],
        key_epoch: phone.key_epoch(),
        logical_sequence: 3,
        created_at_unix: 1_800_000_001,
        expires_at_unix: None,
        payload_hash: "rogue-update".to_string(),
        signature: String::new(),
    };
    rogue_event
        .sign(&rogue_key)
        .map_err(|e| format!("could not sign rogue event: {e}"))?;
    for (name, peer) in [
        ("phone", &mut phone),
        ("tablet", &mut tablet),
        ("desktop", &mut desktop),
    ] {
        if peer.apply_event(rogue_event.clone()).is_ok() {
            return Err(format!(
                "step 9: revoked device published new state on {name}"
            ));
        }
    }
    let _ = revoke_event;
    steps.push("9. revoked rogue device rejected on all three peers".into());

    // Step 10: identical accepted-event and resource-head Merkle roots on all
    // healthy peers (desktop returned in step 6, so all three are online).
    let p = phone.build_checkpoint().map_err(|e| e.to_string())?;
    let t = tablet.build_checkpoint().map_err(|e| e.to_string())?;
    let d = desktop.build_checkpoint().map_err(|e| e.to_string())?;
    if p.accepted_event_root != t.accepted_event_root
        || p.accepted_event_root != d.accepted_event_root
    {
        return Err("step 10: accepted-event roots differ across peers".into());
    }
    if p.resource_head_root != t.resource_head_root || p.resource_head_root != d.resource_head_root
    {
        return Err("step 10: resource-head roots differ across peers".into());
    }
    if p.tombstone_root != t.tombstone_root || p.tombstone_root != d.tombstone_root {
        return Err("step 10: tombstone roots differ across peers".into());
    }
    if p.revoked_device_root != t.revoked_device_root
        || p.revoked_device_root != d.revoked_device_root
    {
        return Err("step 10: revoked-device roots differ across peers".into());
    }
    steps.push(
        "10. all three peers share identical accepted-event, resource-head, tombstone, and revoked-device Merkle roots"
            .into(),
    );

    Ok(steps)
}

fn assert_no_key(fragment: &OpaqueFragment, key: &[u8; 32], peer: &str) -> Result<(), String> {
    if fragment.data.windows(4).any(|w| w == &key[..4]) {
        return Err(format!(
            "storage peer {peer} received a fragment containing object key material"
        ));
    }
    Ok(())
}

fn seal_and_create(
    owner: &mut ContinuityLedger,
    resource_id: &str,
    parent: Option<String>,
    plaintext: &str,
) -> Result<(Event, crate::replicator::SealedObject, Vec<OpaqueFragment>), String> {
    let event_type = if parent.is_some() {
        EventType::Update
    } else {
        EventType::Create
    };
    let seq = parent_sequence(owner, resource_id) + 1;
    let payload_hash = blake3::hash(plaintext.as_bytes()).to_hex().to_string();
    let event = owner
        .issue_event(
            event_type,
            resource_id,
            parent.clone().into_iter().collect(),
            seq,
            &payload_hash,
        )
        .map_err(|e| e.to_string())?;
    let sealed = seal_object(
        plaintext.as_bytes(),
        resource_id,
        &event.event_id,
        owner.key_epoch(),
        "rle-v1",
    )?;
    owner
        .apply_manifest(sealed.manifest.clone())
        .map_err(|e| format!("could not record manifest: {e}"))?;
    let fragments = sealed.fragments();
    Ok((event, sealed, fragments))
}

fn parent_sequence(ledger: &ContinuityLedger, resource_id: &str) -> u64 {
    ledger
        .head(resource_id)
        .map(|event| event.logical_sequence)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merkle_roots_are_order_independent_and_empty_is_fixed() {
        let items = vec!["b".to_string(), "a".to_string(), "c".to_string()];
        let sorted = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        assert_eq!(merkle_root(&items), merkle_root(&sorted));
        assert_eq!(
            merkle_root(&["z".to_string()]),
            merkle_root(&["z".to_string()])
        );
        assert_eq!(merkle_root(&[]), merkle_root(&[]));
    }

    #[test]
    fn event_signs_and_verifies() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let mut event = Event {
            protocol_version: CONTINUITY_PROTOCOL_VERSION,
            event_id: String::new(),
            event_type: EventType::Create,
            issuer_identity: "maxwell.macksie.com".into(),
            issuer_device: "phone".into(),
            resource_id: "album/family-photo".into(),
            causal_parents: vec![],
            key_epoch: 1,
            logical_sequence: 1,
            created_at_unix: 1_800_000_000,
            expires_at_unix: None,
            payload_hash: "abc".into(),
            signature: String::new(),
        };
        event.sign(&key).expect("sign");
        let public_key = STANDARD.encode(key.verifying_key().to_bytes());
        event.verify(&public_key).expect("verify");
        event.logical_sequence += 1;
        assert!(
            event.verify(&public_key).is_err(),
            "tampering must be detected"
        );
    }

    #[test]
    fn tombstone_blocks_resurrection() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let mut ledger = ContinuityLedger::new("maxwell.macksie.com", "phone", key.clone());
        let created = ledger
            .issue_event(EventType::Update, "notes/old-todo", vec![], 1, "h")
            .expect("create");
        ledger
            .issue_tombstone("notes/old-todo", &created.event_id)
            .expect("tombstone");
        let old = Event {
            protocol_version: CONTINUITY_PROTOCOL_VERSION,
            event_id: created.event_id.clone(),
            event_type: EventType::Create,
            issuer_identity: ledger.identity.clone(),
            issuer_device: ledger.device.clone(),
            resource_id: "notes/old-todo".into(),
            causal_parents: vec![],
            key_epoch: 1,
            logical_sequence: 1,
            created_at_unix: 1_800_000_000,
            expires_at_unix: None,
            payload_hash: "h".into(),
            signature: created.signature.clone(),
        };
        assert!(
            ledger.apply_event(old).is_err(),
            "old event must not resurrect"
        );
    }

    #[test]
    fn revoked_device_cannot_publish() {
        let root_key = SigningKey::from_bytes(&[1; 32]);
        let rogue_key = SigningKey::from_bytes(&[9; 32]);
        let mut ledger = ContinuityLedger::new("maxwell.macksie.com", "phone", root_key);
        ledger.register_device("rogue", &rogue_key.verifying_key());
        ledger.revoke_device("rogue").expect("revoke rogue device");
        let mut rogue = Event {
            protocol_version: CONTINUITY_PROTOCOL_VERSION,
            event_id: String::new(),
            event_type: EventType::Update,
            issuer_identity: ledger.identity.clone(),
            issuer_device: "rogue".into(),
            resource_id: "album/family-photo".into(),
            causal_parents: vec![],
            key_epoch: ledger.key_epoch(),
            logical_sequence: 1,
            created_at_unix: 1_800_000_000,
            expires_at_unix: None,
            payload_hash: "h".into(),
            signature: String::new(),
        };
        rogue.sign(&rogue_key).expect("rogue signs");
        assert!(ledger.apply_event(rogue).is_err());
    }

    #[test]
    fn two_offline_edits_both_retained_deterministic_head() {
        let key_a = SigningKey::from_bytes(&[1; 32]);
        let key_b = SigningKey::from_bytes(&[2; 32]);
        let mut a = ContinuityLedger::new("maxwell.macksie.com", "phone", key_a.clone());
        let mut b = ContinuityLedger::new("maxwell.macksie.com", "tablet", key_b.clone());
        a.register_device("tablet", &key_b.verifying_key());
        b.register_device("phone", &key_a.verifying_key());

        let base = a
            .issue_event(EventType::Update, "doc", vec![], 5, "base")
            .unwrap();
        b.apply_event(base.clone()).unwrap();

        let e1 = a
            .issue_event(
                EventType::Update,
                "doc",
                vec![base.event_id.clone()],
                6,
                "a",
            )
            .unwrap();
        let e2 = b
            .issue_event(
                EventType::Update,
                "doc",
                vec![base.event_id.clone()],
                6,
                "b",
            )
            .unwrap();
        a.apply_event(e2).unwrap();
        b.apply_event(e1).unwrap();

        assert_eq!(a.accepted_event_root(), b.accepted_event_root());
        assert_eq!(a.resource_head_root(), b.resource_head_root());
        assert_eq!(a.head_event_id("doc"), b.head_event_id("doc"));
    }

    #[test]
    fn three_peer_drill_passes() {
        let steps = three_peer_drill().expect("drill passes");
        assert_eq!(steps.len(), 10, "all ten steps reported");
    }
}
