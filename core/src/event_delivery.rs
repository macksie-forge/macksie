//! In-process implementation of [`EventDelivery`].
//!
//! Wraps [`KinStore`] and [`MessageStore`] and translates between the
//! trait's node-api types and the stores' native types. The Keep has
//! already verified every event's signature at the transport boundary
//! before calling these methods, so the adapter delegates to the
//! `accept_*_trusted` paths — no re-verification.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::kin::{KinStore, KIN_PROTOCOL_VERSION};
use crate::message::MessageStore;
use macksie_node_api::{
    DeliveryError, DeliveryReceipt, DeliveryStatus, EventDelivery, SignedCheckpoint,
    SignedGrant, SignedRelationshipProposal, SignedRevocation, StoredMessage,
};

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Type conversions: node-api → core
// ---------------------------------------------------------------------------

fn signed_grant_to_grant(sg: SignedGrant) -> crate::kin::Grant {
    crate::kin::Grant {
        protocol_version: KIN_PROTOCOL_VERSION,
        grant_id: sg.body.grant_id,
        relationship_id: sg.body.relationship_id,
        issuer_identity: sg.body.issuer_identity,
        audience_identity: sg.body.audience_identity,
        capability: parse_capability(&sg.body.capability),
        resource_id: sg.body.resource_id,
        audience_device_id: sg.body.audience_device_id,
        not_before_unix: sg.body.not_before_unix,
        expires_at_unix: sg.body.expires_at_unix,
        constraints: BTreeMap::new(),
        issued_at_unix: sg.body.issued_at_unix,
        signature: sg.signature_base64,
    }
}

fn signed_revocation_to_revocation(sr: SignedRevocation) -> crate::kin::Revocation {
    crate::kin::Revocation {
        protocol_version: KIN_PROTOCOL_VERSION,
        revocation_id: sr.body.revocation_id,
        grant_id: sr.body.grant_id,
        revoked_by_identity: sr.body.revoked_by_identity,
        revoked_at_unix: sr.body.revoked_at_unix,
        signature: sr.signature_base64,
    }
}

fn signed_proposal_to_proposal(
    sp: SignedRelationshipProposal,
) -> crate::kin::RelationshipProposal {
    crate::kin::RelationshipProposal {
        protocol_version: KIN_PROTOCOL_VERSION,
        relationship_id: sp.relationship_id,
        proposer_identity: sp.proposer_identity,
        recipient_identity: sp.recipient_identity,
        proposer_label: sp.proposer_label,
        proposed_at_unix: sp.proposed_at_unix,
        signature: sp.signature_base64,
    }
}

/// Map a capability string to the [`Capability`] enum, falling back to
/// `PresenceRead` for unknown capabilities so the adapter never panics
/// on a forward-compatible capability name.
fn parse_capability(s: &str) -> crate::kin::Capability {
    match s {
        "com.message.send" => crate::kin::Capability::ComMessageSend,
        "com.message.receive" => crate::kin::Capability::ComMessageReceive,
        "com.key.read" => crate::kin::Capability::ComKeyRead,
        "presence.read" => crate::kin::Capability::PresenceRead,
        "pic.album.read" => crate::kin::Capability::PicAlbumRead,
        "pic.album.contribute" => crate::kin::Capability::PicAlbumContribute,
        "files.resource.read" => crate::kin::Capability::FilesResourceRead,
        "backup.fragment.store" => crate::kin::Capability::BackupFragmentStore,
        "backup.restore.assist" => crate::kin::Capability::BackupRestoreAssist,
        "recovery.guardian.participate" => crate::kin::Capability::RecoveryGuardianParticipate,
        _ => crate::kin::Capability::PresenceRead,
    }
}

// ---------------------------------------------------------------------------
// InProcessEventDelivery
// ---------------------------------------------------------------------------

/// An [`EventDelivery`] backed by in-process [`KinStore`] + [`MessageStore`].
///
/// Events are assumed to have been verified by the Keep at the transport
/// boundary (signature checked against the Directory-resolved key). This
/// adapter converts node-api types to core types and stores them without
/// re-verifying signatures.
pub struct InProcessEventDelivery {
    kin: KinStore,
    messages: MessageStore,
}

impl InProcessEventDelivery {
    pub fn new(kin: KinStore, messages: MessageStore) -> Self {
        Self { kin, messages }
    }

    /// Access the underlying `KinStore` for operations not yet behind the
    /// trait (outbox queueing, relationship management).
    pub fn kin(&self) -> &KinStore {
        &self.kin
    }

    /// Access the underlying `MessageStore`.
    pub fn messages(&self) -> &MessageStore {
        &self.messages
    }
}

#[async_trait::async_trait]
impl EventDelivery for InProcessEventDelivery {
    async fn deliver_grant(
        &self,
        grant: SignedGrant,
    ) -> Result<DeliveryReceipt, DeliveryError> {
        let event_id = grant.body.grant_id.clone();
        let kin_grant = signed_grant_to_grant(grant);

        self.kin
            .accept_grant_trusted(kin_grant)
            .map_err(|e| {
                if e.contains("already exists") {
                    DeliveryError::Duplicate
                } else {
                    DeliveryError::Internal(e)
                }
            })?;

        Ok(DeliveryReceipt {
            event_id,
            delivery_status: DeliveryStatus::Remote,
            delivered_at_unix: now_unix(),
        })
    }

    async fn deliver_revocation(
        &self,
        revocation: SignedRevocation,
    ) -> Result<DeliveryReceipt, DeliveryError> {
        let event_id = revocation.body.revocation_id.clone();
        let kin_revocation = signed_revocation_to_revocation(revocation);

        self.kin
            .accept_revocation_trusted(kin_revocation)
            .map_err(|e| {
                if e.contains("already exists") {
                    DeliveryError::Duplicate
                } else {
                    DeliveryError::Internal(e)
                }
            })?;

        Ok(DeliveryReceipt {
            event_id,
            delivery_status: DeliveryStatus::Remote,
            delivered_at_unix: now_unix(),
        })
    }

    async fn deliver_message(
        &self,
        message: StoredMessage,
    ) -> Result<DeliveryReceipt, DeliveryError> {
        let event_id = message.message_id.clone();

        self.messages
            .accept_federated_trusted(message)
            .map_err(|e| {
                if e.contains("already exists") {
                    DeliveryError::Duplicate
                } else {
                    DeliveryError::Internal(e)
                }
            })?;

        Ok(DeliveryReceipt {
            event_id,
            delivery_status: DeliveryStatus::Remote,
            delivered_at_unix: now_unix(),
        })
    }

    async fn deliver_relationship_proposal(
        &self,
        proposal: SignedRelationshipProposal,
    ) -> Result<DeliveryReceipt, DeliveryError> {
        let event_id = proposal.relationship_id.clone();
        let kin_proposal = signed_proposal_to_proposal(proposal);

        self.kin
            .accept_relationship_proposal_trusted(kin_proposal)
            .map_err(|e| {
                if e.contains("already exists") {
                    DeliveryError::Duplicate
                } else {
                    DeliveryError::Internal(e)
                }
            })?;

        Ok(DeliveryReceipt {
            event_id,
            delivery_status: DeliveryStatus::Remote,
            delivered_at_unix: now_unix(),
        })
    }

    async fn deliver_checkpoint(
        &self,
        checkpoint: SignedCheckpoint,
    ) -> Result<DeliveryReceipt, DeliveryError> {
        // Checkpoints are not yet persisted through a dedicated store in the
        // v0 adapter. H-08 (continuity ledger v2) will add checkpoint storage.
        // For now, acknowledge receipt so the Keep's delivery loop can move on.
        Ok(DeliveryReceipt {
            event_id: checkpoint.checkpoint_id,
            delivery_status: DeliveryStatus::Queued,
            delivered_at_unix: now_unix(),
        })
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use macksie_node_api::{GrantBody, RevocationBody};
    use std::sync::Arc;

    fn temp_kin_store() -> KinStore {
        let suffix = uuid::Uuid::new_v4();
        KinStore::load_from_path(
            std::env::temp_dir().join(format!("macksie-event-delivery-kin-{suffix}")),
        )
        .expect("test kin store")
    }

    fn temp_message_store() -> MessageStore {
        let suffix = uuid::Uuid::new_v4();
        MessageStore::load_from_path(
            std::env::temp_dir().join(format!("macksie-event-delivery-msg-{suffix}.json")),
        )
        .expect("test message store")
    }

    #[tokio::test]
    async fn deliver_message_stores_and_returns_receipt() {
        let delivery = Arc::new(InProcessEventDelivery::new(
            temp_kin_store(),
            temp_message_store(),
        )) as Arc<dyn EventDelivery>;

        let message = StoredMessage {
            message_id: uuid::Uuid::new_v4().to_string(),
            from_identity: "scarlett.macksie.com".into(),
            to_identity: "maxwell.macksie.com".into(),
            body: "hi dad".into(),
            content_type: "text/plain".into(),
            sent_at_unix: 1_700_000_000,
            signature_base64: "c2ln".into(),
        };

        let receipt = delivery.deliver_message(message).await.expect("deliver");
        assert!(!receipt.event_id.is_empty());
        assert!(matches!(receipt.delivery_status, DeliveryStatus::Remote));
        assert!(receipt.delivered_at_unix > 0);
    }

    #[tokio::test]
    async fn deliver_duplicate_message_returns_duplicate() {
        let delivery = Arc::new(InProcessEventDelivery::new(
            temp_kin_store(),
            temp_message_store(),
        )) as Arc<dyn EventDelivery>;

        let message_id = uuid::Uuid::new_v4().to_string();
        let message = StoredMessage {
            message_id: message_id.clone(),
            from_identity: "scarlett.macksie.com".into(),
            to_identity: "maxwell.macksie.com".into(),
            body: "hello".into(),
            content_type: "text/plain".into(),
            sent_at_unix: 1_700_000_000,
            signature_base64: "c2ln".into(),
        };

        delivery.deliver_message(message.clone()).await.expect("first");

        let err = delivery
            .deliver_message(message)
            .await
            .expect_err("duplicate");
        assert!(matches!(err, DeliveryError::Duplicate));
    }

    #[tokio::test]
    async fn deliver_checkpoint_returns_queued_receipt() {
        let delivery = Arc::new(InProcessEventDelivery::new(
            temp_kin_store(),
            temp_message_store(),
        )) as Arc<dyn EventDelivery>;

        let checkpoint = SignedCheckpoint {
            checkpoint_id: "cp-test-1".into(),
            producer_identity: "alice.macksie.com".into(),
            produced_at_unix: 1_700_000_000,
            grant_count: 5,
            revocation_count: 1,
            merkle_root_hex: "abc123".into(),
            signature_base64: "c2ln".into(),
        };

        let receipt = delivery
            .deliver_checkpoint(checkpoint)
            .await
            .expect("deliver checkpoint");
        assert_eq!(receipt.event_id, "cp-test-1");
        assert!(matches!(receipt.delivery_status, DeliveryStatus::Queued));
    }

    /// Proves the trait boundary is sound: InProcessEventDelivery can be
    /// used as `Arc<dyn EventDelivery>` and delivers events through the
    /// trait interface.
    #[tokio::test]
    async fn trait_boundary_is_sound() {
        let delivery: Arc<dyn EventDelivery> = Arc::new(InProcessEventDelivery::new(
            temp_kin_store(),
            temp_message_store(),
        ));

        let grant = SignedGrant {
            body: GrantBody {
                grant_id: uuid::Uuid::new_v4().to_string(),
                relationship_id: "self:self".into(),
                issuer_identity: "maxwell.macksie.com".into(),
                audience_identity: "maxwell.macksie.com".into(),
                capability: "presence.read".into(),
                resource_id: "presence.status".into(),
                audience_device_id: None,
                not_before_unix: 1_700_000_000,
                expires_at_unix: None,
                issued_at_unix: 1_700_000_000,
            },
            signature_base64: "c2ln".into(),
        };

        let receipt = delivery.deliver_grant(grant).await.expect("deliver grant");
        assert!(matches!(receipt.delivery_status, DeliveryStatus::Remote));
    }

    #[tokio::test]
    async fn deliver_self_grant_stores_in_kin_ledger() {
        let delivery = InProcessEventDelivery::new(temp_kin_store(), temp_message_store());

        let grant_id = uuid::Uuid::new_v4().to_string();
        let grant = SignedGrant {
            body: GrantBody {
                grant_id: grant_id.clone(),
                relationship_id: "self-grant".into(),
                issuer_identity: "maxwell.macksie.com".into(),
                audience_identity: "maxwell.macksie.com".into(),
                capability: "presence.read".into(),
                resource_id: "presence.status".into(),
                audience_device_id: None,
                not_before_unix: 1_700_000_000,
                expires_at_unix: None,
                issued_at_unix: 1_700_000_000,
            },
            signature_base64: "c2ln".into(),
        };

        delivery.deliver_grant(grant).await.expect("deliver");

        let grants = delivery.kin().grants().expect("list grants");
        assert_eq!(grants.len(), 1);
        assert_eq!(grants[0].grant_id, grant_id);
    }

    #[tokio::test]
    async fn deliver_duplicate_grant_returns_duplicate() {
        let delivery = InProcessEventDelivery::new(temp_kin_store(), temp_message_store());

        let grant = SignedGrant {
            body: GrantBody {
                grant_id: uuid::Uuid::new_v4().to_string(),
                relationship_id: "self-grant".into(),
                issuer_identity: "maxwell.macksie.com".into(),
                audience_identity: "maxwell.macksie.com".into(),
                capability: "presence.read".into(),
                resource_id: "presence.status".into(),
                audience_device_id: None,
                not_before_unix: 1_700_000_000,
                expires_at_unix: None,
                issued_at_unix: 1_700_000_000,
            },
            signature_base64: "c2ln".into(),
        };

        delivery.deliver_grant(grant.clone()).await.expect("first");

        let err = delivery
            .deliver_grant(grant)
            .await
            .expect_err("duplicate");
        assert!(matches!(err, DeliveryError::Duplicate));
    }
}
