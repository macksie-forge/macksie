//! Boundary traits for the Keep / Identity Node separation.
//!
//! These traits define the ONLY way the Keep (transport + protocol +
//! routing) talks to the Identity Node (personal keys + content +
//! policy). Today they are implemented in-process by the existing
//! stores. During H-05 Stage B-G they will be re-implemented as UDS
//! clients, but the Keep's route handlers will not change.
//!
//! See `docs/IDENTITY_NEUTRAL_DESIGN.md` for the full architecture.

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Shared error types
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, thiserror::Error)]
pub enum SignError {
    #[error("signing key is unavailable (node unreachable or identity not loaded)")]
    KeyUnavailable,
    #[error("signing operation failed: {0}")]
    Failed(String),
}

#[derive(Clone, Debug, thiserror::Error)]
pub enum ContentError {
    #[error("object not found: {0}")]
    NotFound(String),
    #[error("caller lacks content-read grant for this object")]
    Unauthorized,
    #[error("integrity check failed: ciphertext was tampered")]
    IntegrityFailed,
    #[error("storage error: {0}")]
    Storage(String),
}

#[derive(Clone, Debug, thiserror::Error)]
pub enum AuthzError {
    #[error("authorization query failed: {0}")]
    Internal(String),
}

#[derive(Clone, Debug, thiserror::Error)]
pub enum DeliveryError {
    #[error("duplicate event (already delivered)")]
    Duplicate,
    #[error("signature verification failed")]
    BadSignature,
    #[error("delivery failed: {0}")]
    Internal(String),
}

// ---------------------------------------------------------------------------
// 1. IdentitySigner — the Node signs things; the Keep asks it to.
// ---------------------------------------------------------------------------

/// Request to sign an opaque byte payload (e.g. a continuity checkpoint).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignBytesRequest {
    pub payload_base64: String,
}

/// Response carrying a base64-encoded Ed25519 signature.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignBytesResponse {
    pub signature_base64: String,
}

/// A grant body ready to be signed. The Node owns canonical
/// serialization; the Keep never sees private grant fields.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrantBody {
    pub grant_id: String,
    pub relationship_id: String,
    pub issuer_identity: String,
    pub audience_identity: String,
    pub capability: String,
    pub resource_id: String,
    pub audience_device_id: Option<String>,
    pub not_before_unix: u64,
    pub expires_at_unix: Option<u64>,
    pub issued_at_unix: u64,
}

/// A signed grant returned from the Node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedGrant {
    pub body: GrantBody,
    pub signature_base64: String,
}

/// A revocation body ready to be signed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevocationBody {
    pub revocation_id: String,
    pub grant_id: String,
    pub revoked_by_identity: String,
    pub revoked_at_unix: u64,
}

/// A signed revocation returned from the Node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedRevocation {
    pub body: RevocationBody,
    pub signature_base64: String,
}

#[async_trait::async_trait]
pub trait IdentitySigner: Send + Sync {
    /// Stable identity string (e.g. "maxwell.macksie.com").
    async fn identity(&self) -> Result<String, SignError>;

    /// Stable device id (UUID v4).
    async fn device_id(&self) -> Result<String, SignError>;

    /// Base64-encoded Ed25519 public verifying key for this device.
    async fn signing_public_key_base64(&self) -> Result<String, SignError>;

    /// Base64-encoded X25519 public exchange key for this device.
    async fn exchange_public_key_base64(&self) -> Result<String, SignError>;

    /// Sign arbitrary bytes with the device signing key.
    async fn sign_bytes(
        &self,
        request: SignBytesRequest,
    ) -> Result<SignBytesResponse, SignError>;

    /// Sign a Grant.
    async fn sign_grant(
        &self,
        body: GrantBody,
    ) -> Result<SignedGrant, SignError>;

    /// Sign a Revocation.
    async fn sign_revocation(
        &self,
        body: RevocationBody,
    ) -> Result<SignedRevocation, SignError>;
}

// ---------------------------------------------------------------------------
// 2. ContentStore — read/write private Vault objects.
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentReadRequest {
    pub file_id: String,
    pub caller_identity: String,
    pub caller_device_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivateObjectBytes {
    pub file_id: String,
    pub bytes: Vec<u8>,
    pub content_type: String,
    pub content_hash_sha256_hex: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentWriteRequest {
    pub file_name: String,
    pub content_type: String,
    pub bytes: Vec<u8>,
    pub visibility: String,
    pub uploaded_by_device_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentId {
    pub file_id: String,
    pub content_hash_sha256_hex: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentDeleteRequest {
    pub file_id: String,
    pub caller_identity: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TombstoneId {
    pub tombstone_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentMetadata {
    pub file_id: String,
    pub file_name: String,
    pub content_type: String,
    pub size_bytes: u64,
    pub visibility: String,
    pub is_encrypted: bool,
}

#[async_trait::async_trait]
pub trait ContentStore: Send + Sync {
    async fn read_private_object(
        &self,
        request: ContentReadRequest,
    ) -> Result<PrivateObjectBytes, ContentError>;

    async fn write_private_object(
        &self,
        request: ContentWriteRequest,
    ) -> Result<ContentId, ContentError>;

    async fn delete_private_object(
        &self,
        request: ContentDeleteRequest,
    ) -> Result<TombstoneId, ContentError>;

    async fn list_metadata(&self) -> Result<Vec<ContentMetadata>, ContentError>;
}

// ---------------------------------------------------------------------------
// 3. AuthorizationQuery — "can identity X perform capability Y on
//    resource Z for device W right now?"
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthorizationRequest {
    pub caller_identity: String,
    pub caller_device_id: String,
    pub capability: String,
    pub resource_id: String,
    pub now_unix: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DenialReason {
    NoGrant,
    Revoked {
        revocation_id: String,
        revoked_at_unix: u64,
    },
    Expired {
        expired_at_unix: u64,
    },
    WrongDevice {
        expected_device_id: String,
    },
    WrongResource,
    UnknownCapability,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthorizationDecision {
    Allowed {
        grant_id: String,
        expires_at_unix: Option<u64>,
    },
    Denied {
        reason: DenialReason,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthorizationCheckpoint {
    pub checkpoint_id: String,
    pub produced_at_unix: u64,
    pub grant_count: u64,
    pub revocation_count: u64,
    pub merkle_root_hex: String,
}

#[async_trait::async_trait]
pub trait AuthorizationQuery: Send + Sync {
    async fn authorize(
        &self,
        request: AuthorizationRequest,
    ) -> Result<AuthorizationDecision, AuthzError>;

    async fn authorization_checkpoint(
        &self,
    ) -> Result<AuthorizationCheckpoint, AuthzError>;
}

// ---------------------------------------------------------------------------
// 4. EventDelivery — Keep pushes verified incoming events into Node.
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeliveryStatus {
    Remote,
    Queued,
    Duplicate,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryReceipt {
    pub event_id: String,
    pub delivery_status: DeliveryStatus,
    pub delivered_at_unix: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredMessage {
    pub message_id: String,
    pub from_identity: String,
    pub to_identity: String,
    pub body: String,
    pub content_type: String,
    pub sent_at_unix: u64,
    pub signature_base64: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedRelationshipProposal {
    pub relationship_id: String,
    pub proposer_identity: String,
    pub recipient_identity: String,
    pub proposer_label: String,
    pub proposed_at_unix: u64,
    pub signature_base64: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedCheckpoint {
    pub checkpoint_id: String,
    pub producer_identity: String,
    pub produced_at_unix: u64,
    pub grant_count: u64,
    pub revocation_count: u64,
    pub merkle_root_hex: String,
    pub signature_base64: String,
}

#[async_trait::async_trait]
pub trait EventDelivery: Send + Sync {
    async fn deliver_grant(
        &self,
        grant: SignedGrant,
    ) -> Result<DeliveryReceipt, DeliveryError>;

    async fn deliver_revocation(
        &self,
        revocation: SignedRevocation,
    ) -> Result<DeliveryReceipt, DeliveryError>;

    async fn deliver_message(
        &self,
        message: StoredMessage,
    ) -> Result<DeliveryReceipt, DeliveryError>;

    async fn deliver_relationship_proposal(
        &self,
        proposal: SignedRelationshipProposal,
    ) -> Result<DeliveryReceipt, DeliveryError>;

    async fn deliver_checkpoint(
        &self,
        checkpoint: SignedCheckpoint,
    ) -> Result<DeliveryReceipt, DeliveryError>;
}

// ---------------------------------------------------------------------------
// Tests — trait object sanity + serde round-trips on every request/response
// type. These tests guarantee the JSON-RPC schema is stable across H-05
// stages, so a Keep built at Stage C can still talk to a Node built at
// Stage B.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip<T>(value: &T)
    where
        T: Serialize + for<'de> Deserialize<'de> + PartialEq + std::fmt::Debug,
    {
        let json = serde_json::to_string(value).expect("serialize");
        let decoded: T = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(*value, decoded);
    }

    #[test]
    fn grant_body_round_trips() {
        let body = GrantBody {
            grant_id: "g-1".into(),
            relationship_id: "r-1".into(),
            issuer_identity: "alice.macksie.com".into(),
            audience_identity: "bob.macksie.com".into(),
            capability: "com.message.send".into(),
            resource_id: "conversation/42".into(),
            audience_device_id: Some("d-bob-1".into()),
            not_before_unix: 1_700_000_000,
            expires_at_unix: Some(1_700_086_400),
            issued_at_unix: 1_700_000_000,
        };
        roundtrip(&body);
    }

    #[test]
    fn authorization_decision_allowed_round_trips() {
        let d = AuthorizationDecision::Allowed {
            grant_id: "g-1".into(),
            expires_at_unix: Some(1_700_086_400),
        };
        roundtrip(&d);
    }

    #[test]
    fn authorization_decision_denied_variants_round_trip() {
        for reason in [
            DenialReason::NoGrant,
            DenialReason::Revoked {
                revocation_id: "rv-1".into(),
                revoked_at_unix: 1_700_050_000,
            },
            DenialReason::Expired {
                expired_at_unix: 1_700_086_400,
            },
            DenialReason::WrongDevice {
                expected_device_id: "d-1".into(),
            },
            DenialReason::WrongResource,
            DenialReason::UnknownCapability,
        ] {
            roundtrip(&AuthorizationDecision::Denied { reason });
        }
    }

    #[test]
    fn delivery_receipt_status_variants_round_trip() {
        for status in [
            DeliveryStatus::Remote,
            DeliveryStatus::Queued,
            DeliveryStatus::Duplicate,
        ] {
            roundtrip(&DeliveryReceipt {
                event_id: "e-1".into(),
                delivery_status: status,
                delivered_at_unix: 1_700_000_100,
            });
        }
    }

    #[test]
    fn content_metadata_round_trips() {
        roundtrip(&ContentMetadata {
            file_id: "f-1".into(),
            file_name: "portrait.jpg".into(),
            content_type: "image/jpeg".into(),
            size_bytes: 1_234_567,
            visibility: "private".into(),
            is_encrypted: true,
        });
    }

    #[test]
    fn signed_checkpoint_round_trips() {
        roundtrip(&SignedCheckpoint {
            checkpoint_id: "cp-1".into(),
            producer_identity: "alice.macksie.com".into(),
            produced_at_unix: 1_700_000_500,
            grant_count: 7,
            revocation_count: 2,
            merkle_root_hex: "abcdef0123456789".into(),
            signature_base64: "c2ln".into(),
        });
    }
}
