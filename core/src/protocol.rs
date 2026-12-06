//! # The Macksie Protocol v1
//!
//! The unified wire protocol for the Macksie network. Every message that
//! flows between Macksie nodes — whether over HTTP, mesh UDP, BLE, or
//! future transports — travels inside a [`MacksieEnvelope`]: a signed,
//! typed, routable container.
//!
//! ## Design principles
//!
//! 1. **One envelope, many payloads.** Identity, routing, and integrity
//!    live in the envelope. The payload is whatever the sender needs to
//!    say. This means new message types can be added without changing the
//!    routing or verification layer.
//!
//! 2. **Signed at the edge.** Every envelope is signed by the originating
//!    device's Ed25519 key. Intermediate nodes forward without re-signing.
//!    The recipient verifies the original sender, not the last hop.
//!
//! 3. **Mesh-routable.** Envelopes carry an optional `route` (remaining
//!    hops) and `trace` (nodes already traversed). Any node can forward
//!    any envelope. Loop detection uses the trace. TTL prevents infinite
//!    propagation.
//!
//! 4. **Offline-first.** Nodes announce themselves, discover peers, and
//!    reconcile state without any central server. The Directory is a
//!    convenience, not a requirement.
//!
//! 5. **Capability-aware.** Announcements advertise what a node can do
//!    (which Wards it runs, how much storage it has, whether it relays).
//!    Peers negotiate capabilities before exchanging data.
//!
//! ## Wire format
//!
//! The envelope is JSON for v1. Future versions may use a binary format
//! (MessagePack, CBOR) for constrained transports. The `protocol` field
//! gates version negotiation.

use crate::{crypto::DeviceKeys, error::AppResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

pub const MACKSIE_PROTOCOL_VERSION: u8 = 1;
pub const DEFAULT_TTL: u8 = 7;
pub const MAX_TRACE_HOPS: usize = 16;
pub const MAX_PAYLOAD_BYTES: usize = 256 * 1024;

// ─── Envelope ───────────────────────────────────────────────────────

/// The universal Macksie Protocol container. Every message that flows
/// between nodes — announcement, relay, reconcile, user message, kin
/// event — travels inside this envelope.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct MacksieEnvelope {
    pub protocol: u8,
    pub envelope_id: String,
    pub message_type: MessageType,
    pub sender_identity: String,
    pub sender_device_id: String,
    pub recipient_identity: Option<String>,
    pub payload: Value,
    pub route: Vec<String>,
    pub trace: Vec<String>,
    pub ttl: u8,
    pub sent_at_unix: u64,
    pub signature: String,
}

/// Every kind of message the Macksie Protocol carries.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageType {
    /// "I exist, here's what I can do." Broadcast on mesh, registered
    /// with Directory. The first message any node ever sends.
    Announce,

    /// "Let's talk. Here's what I speak." Sent when two nodes first
    /// connect. Exchanges capability sets and protocol versions.
    Handshake,

    /// "Here's what changed since we last met." Bidirectional state
    /// sync — messages, grants, files, relationships.
    Reconcile,

    /// "Still alive." Lightweight liveness check.
    Heartbeat,

    /// "Please forward this toward the recipient." Multi-hop relay
    /// through intermediate nodes. The inner payload is another
    /// envelope (nested) or a direct message type.
    Relay,

    /// A signed text/binary message from one identity to another.
    /// The same content as the existing `message.rs` format, wrapped
    /// in the protocol envelope.
    Message,

    /// A Kin grant issuance or acceptance.
    Grant,

    /// A Kin grant revocation.
    Revocation,

    /// A Kin relationship proposal, response, or ending.
    Relationship,

    /// A Plaza topic, post, comment, or troll flag.
    Plaza,

    /// A Vault file operation (upload metadata, download request,
    /// continuity fragment storage).
    Vault,

    /// "Who out there can do X?" Capability-based discovery. Nodes
    /// matching the query respond with an Announce.
    Discover,
}

impl MessageType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Announce => "announce",
            Self::Handshake => "handshake",
            Self::Reconcile => "reconcile",
            Self::Heartbeat => "heartbeat",
            Self::Relay => "relay",
            Self::Message => "message",
            Self::Grant => "grant",
            Self::Revocation => "revocation",
            Self::Relationship => "relationship",
            Self::Plaza => "plaza",
            Self::Vault => "vault",
            Self::Discover => "discover",
        }
    }
}

// ─── Announcement payload ───────────────────────────────────────────

/// What a node advertises about itself. Sent in Announce envelopes and
/// used by the Directory, mesh discovery, and Handshake exchanges.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct NodeManifest {
    pub display_name: String,
    pub node_name: String,
    pub address: Option<String>,
    pub capabilities: Vec<WardCapability>,
    pub relay: bool,
    pub storage_quota_bytes: Option<u64>,
    pub storage_used_bytes: Option<u64>,
    pub uptime_seconds: Option<u64>,
    /// The Fair's storage-holder reading (Slice S1, §3): this
    /// node's gift + market free GiB, when it holds for others.
    /// Additive and absent when the node holds nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storage_holder: Option<StorageHolderInfo>,
    /// The compute-market advertisement (§3, Slice C1): this
    /// member sells compute, and a job runner stands fresh on
    /// this node. Additive and serde-defaulted, like the
    /// storage reading above.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compute: Option<ComputeInfo>,
}

/// A node's compute advertisement (§3): the member sells
/// compute (a standing open offer), a job runner's heartbeat
/// stands fresh on the node, and the model card that would
/// listen, when the member sells.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ComputeInfo {
    pub seller: bool,
    pub job_runner: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// A node's storage-holder advertisement (§3): free space on
/// the gift shelf and on the market shelf, in GiB, read from
/// the shelves themselves.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct StorageHolderInfo {
    pub gift_free_gib: f64,
    pub market_free_gib: f64,
}

/// A single Ward this node runs, with its readiness level.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct WardCapability {
    pub ward: String,
    pub status: WardStatus,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WardStatus {
    Live,
    Progress,
    Foretold,
}

// ─── Reconcile payload ──────────────────────────────────────────────

/// State changes since `since_unix`. The sender includes everything
/// that changed; the recipient merges by envelope_id deduplication.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ReconcilePayload {
    pub since_unix: u64,
    pub messages: Vec<Value>,
    pub grants: Vec<Value>,
    pub revocations: Vec<Value>,
    pub relationships: Vec<Value>,
    pub plaza_topics: Vec<Value>,
    pub plaza_posts: Vec<Value>,
    pub plaza_comments: Vec<Value>,
    pub calendar_events: Vec<Value>,
}

// ─── Envelope construction ──────────────────────────────────────────

impl MacksieEnvelope {
    /// Creates and signs a new envelope. The payload is hashed with
    /// BLAKE3 and included in the proof bytes, binding the content
    /// to the signature without requiring the full payload in the
    /// proof (keeps proof size constant regardless of payload).
    pub fn signed(
        message_type: MessageType,
        sender_identity: String,
        sender_device_id: String,
        recipient_identity: Option<String>,
        payload: Value,
        keys: &DeviceKeys,
    ) -> AppResult<Self> {
        let payload_bytes = serde_json::to_vec(&payload)
            .map_err(|e| format!("Could not serialize payload: {e}"))?;

        if payload_bytes.len() > MAX_PAYLOAD_BYTES {
            return Err(format!(
                "Payload exceeds {MAX_PAYLOAD_BYTES} byte limit ({} bytes)",
                payload_bytes.len()
            ));
        }

        let mut envelope = Self {
            protocol: MACKSIE_PROTOCOL_VERSION,
            envelope_id: Uuid::new_v4().to_string(),
            message_type,
            sender_identity,
            sender_device_id,
            recipient_identity,
            payload,
            route: Vec::new(),
            trace: Vec::new(),
            ttl: DEFAULT_TTL,
            sent_at_unix: now_unix()?,
            signature: "pending".to_string(),
        };

        envelope.resign(keys)?;

        Ok(envelope)
    }

    /// Recomputes and applies the signature for the envelope's current
    /// field values. Route/trace/ttl/payload are all part of the signed
    /// proof (see `proof_bytes`), so this must run *after* every field is
    /// in its final state — call it again any time you mutate an envelope
    /// post-construction (as `build_relay` does) rather than assuming the
    /// signature from `signed()` still applies.
    fn resign(&mut self, keys: &DeviceKeys) -> AppResult<()> {
        let payload_bytes = serde_json::to_vec(&self.payload)
            .map_err(|e| format!("Could not serialize payload: {e}"))?;
        let payload_hash = blake3::hash(&payload_bytes).to_hex().to_string();
        let proof = self.proof_bytes(&payload_hash)?;
        self.signature = keys.sign_base64(&proof);
        Ok(())
    }

    /// Verifies the envelope's signature against a trusted public key.
    /// The payload hash is recomputed from the actual payload to detect
    /// tampering with either the payload or the signature.
    pub fn verify(&self, sender_public_key_base64: &str) -> AppResult<()> {
        if self.protocol != MACKSIE_PROTOCOL_VERSION {
            return Err(format!(
                "Unsupported Macksie Protocol version: {}",
                self.protocol
            ));
        }

        let payload_bytes = serde_json::to_vec(&self.payload)
            .map_err(|e| format!("Could not serialize payload for verification: {e}"))?;
        let payload_hash = blake3::hash(&payload_bytes).to_hex().to_string();
        let proof = self.proof_bytes(&payload_hash)?;

        let public_key_bytes = base64::Engine::decode(
            &base64::engine::general_purpose::STANDARD,
            sender_public_key_base64,
        )
        .map_err(|e| format!("Invalid public key encoding: {e}"))?;

        let key_array: [u8; 32] = public_key_bytes
            .try_into()
            .map_err(|_| "Public key must contain 32 bytes".to_string())?;

        let verifying_key = ed25519_dalek::VerifyingKey::from_bytes(&key_array)
            .map_err(|e| format!("Invalid Ed25519 key: {e}"))?;

        let sig_bytes =
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, &self.signature)
                .map_err(|e| format!("Invalid signature encoding: {e}"))?;

        let signature = ed25519_dalek::Signature::from_slice(&sig_bytes)
            .map_err(|e| format!("Invalid signature: {e}"))?;

        verifying_key
            .verify_strict(&proof, &signature)
            .map_err(|_| "Macksie envelope signature verification failed".to_string())
    }

    /// Deterministic proof bytes for the envelope signature. Uses
    /// BLAKE3 hash of the payload rather than the raw payload, keeping
    /// proof size constant.
    fn proof_bytes(&self, payload_hash: &str) -> AppResult<Vec<u8>> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"MACKSIE-PROTOCOL-V1");
        frame(&mut bytes, &[self.protocol]);
        frame(&mut bytes, self.envelope_id.as_bytes());
        frame(&mut bytes, self.message_type.as_str().as_bytes());
        frame(&mut bytes, self.sender_identity.as_bytes());
        frame(&mut bytes, self.sender_device_id.as_bytes());
        frame(
            &mut bytes,
            self.recipient_identity.as_deref().unwrap_or("").as_bytes(),
        );
        frame(&mut bytes, &self.ttl.to_be_bytes());
        frame(&mut bytes, &self.sent_at_unix.to_be_bytes());
        frame(&mut bytes, payload_hash.as_bytes());

        // Route and trace: length-prefixed list of device IDs
        frame(&mut bytes, &(self.route.len() as u16).to_be_bytes());
        for hop in &self.route {
            frame(&mut bytes, hop.as_bytes());
        }
        frame(&mut bytes, &(self.trace.len() as u16).to_be_bytes());
        for hop in &self.trace {
            frame(&mut bytes, hop.as_bytes());
        }

        Ok(bytes)
    }

    // ─── Routing ────────────────────────────────────────────────────

    /// Prepares this envelope for relay through a specific next hop.
    /// Adds the current device to the trace, decrements TTL, and
    /// sets the remaining route. Returns `None` if the envelope
    /// should not be forwarded (TTL exhausted or loop detected).
    pub fn prepare_relay(&self, my_device_id: &str, next_hops: Vec<String>) -> Option<Self> {
        if self.ttl == 0 {
            return None;
        }

        if self.trace.contains(&my_device_id.to_string()) {
            return None; // loop detected
        }

        if self.trace.len() >= MAX_TRACE_HOPS {
            return None;
        }

        let mut relayed = self.clone();
        relayed.trace.push(my_device_id.to_string());
        relayed.route = next_hops;
        relayed.ttl -= 1;
        Some(relayed)
    }

    /// Whether this envelope has reached its intended recipient.
    pub fn is_delivered_to(&self, identity: &str) -> bool {
        self.recipient_identity.as_deref() == Some(identity)
    }

    /// Whether this envelope needs further relay.
    pub fn needs_relay(&self) -> bool {
        !self.route.is_empty() && self.ttl > 0
    }
}

// ─── Helpers ────────────────────────────────────────────────────────

/// Length-prefixed framing, same format as Kin protocol proofs.
fn frame(buffer: &mut Vec<u8>, data: &[u8]) {
    buffer.extend_from_slice(&(data.len() as u32).to_be_bytes());
    buffer.extend_from_slice(data);
}

fn now_unix() -> AppResult<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(|e| format!("System clock is before Unix epoch: {e}"))
}

// ─── Protocol-level operations ──────────────────────────────────────

/// Builds a signed Announce envelope advertising this node's capabilities.
pub fn build_announce(
    identity: &str,
    device_id: &str,
    manifest: NodeManifest,
    keys: &DeviceKeys,
) -> AppResult<MacksieEnvelope> {
    let payload = serde_json::to_value(&manifest)
        .map_err(|e| format!("Could not serialize manifest: {e}"))?;

    MacksieEnvelope::signed(
        MessageType::Announce,
        identity.to_string(),
        device_id.to_string(),
        None,
        payload,
        keys,
    )
}

/// Builds a signed Reconcile envelope requesting state changes since
/// a given timestamp. The recipient responds with another Reconcile
/// envelope containing the actual changes.
pub fn build_reconcile_request(
    identity: &str,
    device_id: &str,
    recipient_identity: &str,
    since_unix: u64,
    keys: &DeviceKeys,
) -> AppResult<MacksieEnvelope> {
    let payload = serde_json::json!({
        "kind": "request",
        "since_unix": since_unix
    });

    MacksieEnvelope::signed(
        MessageType::Reconcile,
        identity.to_string(),
        device_id.to_string(),
        Some(recipient_identity.to_string()),
        payload,
        keys,
    )
}

/// Builds a signed Reconcile response with state changes.
pub fn build_reconcile_response(
    identity: &str,
    device_id: &str,
    recipient_identity: &str,
    reconcile: ReconcilePayload,
    keys: &DeviceKeys,
) -> AppResult<MacksieEnvelope> {
    let payload = serde_json::to_value(&reconcile)
        .map_err(|e| format!("Could not serialize reconcile payload: {e}"))?;

    MacksieEnvelope::signed(
        MessageType::Reconcile,
        identity.to_string(),
        device_id.to_string(),
        Some(recipient_identity.to_string()),
        payload,
        keys,
    )
}

/// Wraps an inner envelope for relay through the mesh. The outer
/// envelope is signed by the relay node; the inner envelope retains
/// the original sender's signature untouched (it's carried as opaque
/// payload, never mutated) — this is *why* wrapping rather than
/// in-place mutation is the only sound way to relay a signed envelope
/// without the original signer's private key: route/trace/ttl are part
/// of what gets signed (see `proof_bytes`), so any node that isn't the
/// original signer can only add its own new, honestly-labeled layer on
/// top, never edit the original's signed fields and keep them valid.
///
/// TTL-exhaustion and loop-detection reuse `prepare_relay`'s existing
/// checks against the *inner* envelope's own route/trace/ttl, rather
/// than duplicating that logic here.
pub fn build_relay(
    relay_identity: &str,
    relay_device_id: &str,
    inner: &MacksieEnvelope,
    next_hops: Vec<String>,
    keys: &DeviceKeys,
) -> AppResult<MacksieEnvelope> {
    let prepped = inner
        .prepare_relay(relay_device_id, next_hops)
        .ok_or_else(|| "Relay loop detected or TTL exhausted".to_string())?;

    let inner_json = serde_json::to_value(inner)
        .map_err(|e| format!("Could not serialize inner envelope: {e}"))?;

    let mut relay = MacksieEnvelope::signed(
        MessageType::Relay,
        relay_identity.to_string(),
        relay_device_id.to_string(),
        inner.recipient_identity.clone(),
        inner_json,
        keys,
    )?;

    relay.route = prepped.route;
    relay.ttl = prepped.ttl;
    relay.trace = prepped.trace;

    // route/trace/ttl just changed after `signed()` already computed a
    // signature over their old values — re-sign so the outer envelope's
    // own signature actually matches what it's carrying now (real bug,
    // 2026-07-31: the old code returned an envelope whose self-signature
    // could never verify).
    relay.resign(keys)?;

    Ok(relay)
}

// ─── Tests ──────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::load_or_create_device_keys;
    use tempfile::tempdir;

    fn test_keys(name: &str) -> DeviceKeys {
        let dir = tempdir().expect("temp dir");
        load_or_create_device_keys(&dir.path().join(format!("{name}-keys.json"))).expect("keys")
    }

    #[test]
    fn announce_signs_and_verifies() {
        let keys = test_keys("megadesk");
        let manifest = NodeManifest {
            display_name: "Maxwell".to_string(),
            node_name: "megadesk".to_string(),
            address: Some("100.69.126.85:7332".to_string()),
            capabilities: vec![
                WardCapability {
                    ward: "plaza".to_string(),
                    status: WardStatus::Live,
                },
                WardCapability {
                    ward: "vault".to_string(),
                    status: WardStatus::Progress,
                },
                WardCapability {
                    ward: "court".to_string(),
                    status: WardStatus::Foretold,
                },
            ],
            relay: true,
            storage_quota_bytes: Some(1_073_741_824),
            storage_used_bytes: Some(524_288_000),
            uptime_seconds: Some(86_400),
            storage_holder: Some(StorageHolderInfo {
                gift_free_gib: 20.0,
                market_free_gib: 95.0,
            }),
            compute: None,
        };

        let envelope = build_announce("maxwell.macksie.com", "device-001", manifest, &keys)
            .expect("build announce");

        assert_eq!(envelope.message_type, MessageType::Announce);
        assert_eq!(envelope.protocol, MACKSIE_PROTOCOL_VERSION);
        assert!(envelope.recipient_identity.is_none());

        envelope
            .verify(&keys.public_key_base64())
            .expect("verification must pass");
    }

    #[test]
    fn tampered_payload_fails_verification() {
        let keys = test_keys("megadesk");
        let mut envelope = MacksieEnvelope::signed(
            MessageType::Heartbeat,
            "maxwell.macksie.com".to_string(),
            "device-001".to_string(),
            None,
            serde_json::json!({"alive": true}),
            &keys,
        )
        .expect("sign envelope");

        envelope.verify(&keys.public_key_base64()).expect("valid");

        // Tamper with the payload
        envelope.payload = serde_json::json!({"alive": false});
        envelope
            .verify(&keys.public_key_base64())
            .expect_err("tampered payload must fail");
    }

    #[test]
    fn relay_loop_detection_and_ttl() {
        let keys = test_keys("megadesk");
        let envelope = MacksieEnvelope::signed(
            MessageType::Message,
            "maxwell.macksie.com".to_string(),
            "device-001".to_string(),
            Some("scarlett.macksie.com".to_string()),
            serde_json::json!({"body": "hello"}),
            &keys,
        )
        .expect("sign");

        // First relay: device-002 forwards to device-003
        let relayed = envelope
            .prepare_relay("device-002", vec!["device-003".to_string()])
            .expect("first relay");
        assert_eq!(relayed.trace, vec!["device-002"]);
        assert_eq!(relayed.ttl, DEFAULT_TTL - 1);

        // Loop: device-002 tries to relay again
        let looped = relayed.prepare_relay("device-002", vec![]);
        assert!(looped.is_none(), "loop must be detected");

        // TTL exhaustion
        let mut exhausted = envelope.clone();
        exhausted.ttl = 0;
        assert!(exhausted.prepare_relay("device-002", vec![]).is_none());
    }

    #[test]
    fn reconcile_roundtrip() {
        let keys_a = test_keys("maxwell");
        let keys_b = test_keys("scarlett");

        let request = build_reconcile_request(
            "maxwell.macksie.com",
            "device-m",
            "scarlett.macksie.com",
            1_800_000_000,
            &keys_a,
        )
        .expect("reconcile request");

        request
            .verify(&keys_a.public_key_base64())
            .expect("verifies");
        assert_eq!(request.message_type, MessageType::Reconcile);
        assert_eq!(
            request.recipient_identity.as_deref(),
            Some("scarlett.macksie.com")
        );

        let response = build_reconcile_response(
            "scarlett.macksie.com",
            "device-s",
            "maxwell.macksie.com",
            ReconcilePayload {
                since_unix: 1_800_000_000,
                messages: vec![serde_json::json!({"id": "msg-1"})],
                grants: vec![],
                revocations: vec![],
                relationships: vec![],
                plaza_topics: vec![],
                plaza_posts: vec![],
                plaza_comments: vec![],
                calendar_events: vec![],
            },
            &keys_b,
        )
        .expect("reconcile response");

        response
            .verify(&keys_b.public_key_base64())
            .expect("verifies");
    }

    #[test]
    fn relay_preserves_original_signature() {
        let sender_keys = test_keys("maxwell");
        let relay_keys = test_keys("intermediary");

        let original = MacksieEnvelope::signed(
            MessageType::Message,
            "maxwell.macksie.com".to_string(),
            "device-m".to_string(),
            Some("scarlett.macksie.com".to_string()),
            serde_json::json!({"body": "secret message"}),
            &sender_keys,
        )
        .expect("sign original");

        let relay = build_relay(
            "intermediary.macksie.com",
            "device-i",
            &original,
            vec!["device-s".to_string()],
            &relay_keys,
        )
        .expect("build relay");

        // The relay envelope is signed by the intermediary
        relay
            .verify(&relay_keys.public_key_base64())
            .expect("relay signature valid");

        // The inner envelope retains the original sender's signature
        let inner: MacksieEnvelope =
            serde_json::from_value(relay.payload.clone()).expect("deserialize inner");
        inner
            .verify(&sender_keys.public_key_base64())
            .expect("original signature preserved through relay");
    }

    #[test]
    fn wrong_key_fails_verification() {
        let sender_keys = test_keys("maxwell");
        let wrong_keys = test_keys("imposter");

        let envelope = MacksieEnvelope::signed(
            MessageType::Heartbeat,
            "maxwell.macksie.com".to_string(),
            "device-m".to_string(),
            None,
            serde_json::json!({"alive": true}),
            &sender_keys,
        )
        .expect("sign");

        envelope
            .verify(&wrong_keys.public_key_base64())
            .expect_err("wrong key must fail");
    }
}
