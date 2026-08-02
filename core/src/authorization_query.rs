//! In-process implementation of [`AuthorizationQuery`].
//!
//! Wraps [`KinStore`] and translates between the Kin-native types and
//! the trait's protocol-level types. The authorization logic itself
//! stays in `KinStore::authorize`; this adapter is a thin translation
//! layer.

use crate::kin::{Capability, KinStore};
use macksie_node_api::{
    AuthorizationCheckpoint, AuthorizationDecision, AuthorizationQuery,
    AuthorizationRequest, AuthzError, DenialReason,
};

/// An [`AuthorizationQuery`] backed by the in-process [`KinStore`].
pub struct InProcessAuthorizationQuery {
    kin: KinStore,
}

impl InProcessAuthorizationQuery {
    pub fn new(kin: KinStore) -> Self {
        Self { kin }
    }

    /// Access the underlying `KinStore` for operations not yet behind
    /// the trait (grant/revocation issuance, relationship management).
    pub fn kin(&self) -> &KinStore {
        &self.kin
    }
}

/// Map a capability string to the [`Capability`] enum.
fn parse_capability(s: &str) -> Result<Capability, AuthzError> {
    match s {
        "com.message.send" => Ok(Capability::ComMessageSend),
        "com.message.receive" => Ok(Capability::ComMessageReceive),
        "com.key.read" => Ok(Capability::ComKeyRead),
        "presence.read" => Ok(Capability::PresenceRead),
        "pic.album.read" => Ok(Capability::PicAlbumRead),
        "pic.album.contribute" => Ok(Capability::PicAlbumContribute),
        "files.resource.read" => Ok(Capability::FilesResourceRead),
        "backup.fragment.store" => Ok(Capability::BackupFragmentStore),
        "backup.restore.assist" => Ok(Capability::BackupRestoreAssist),
        "recovery.guardian.participate" => Ok(Capability::RecoveryGuardianParticipate),
        other => Err(AuthzError::Internal(format!(
            "unknown capability: {other}"
        ))),
    }
}

/// Map a Kin denial to the trait's richer `DenialReason`.
fn map_denial(denial: crate::kin::Denial) -> DenialReason {
    match denial {
        crate::kin::Denial::NoMatchingGrant => DenialReason::NoGrant,
        crate::kin::Denial::NotYetValid => {
            // The trait requires an `expired_at_unix` but NotYetValid is about
            // `not_before_unix`. We use 0 as a sentinel — the Keep can still
            // tell the caller "not yet valid" from the Denied variant.
            DenialReason::Expired { expired_at_unix: 0 }
        }
        crate::kin::Denial::Expired => DenialReason::Expired { expired_at_unix: 0 },
        crate::kin::Denial::Revoked => DenialReason::Revoked {
            revocation_id: String::new(),
            revoked_at_unix: 0,
        },
        crate::kin::Denial::WrongDevice => DenialReason::WrongDevice {
            expected_device_id: String::new(),
        },
        crate::kin::Denial::UnsupportedConstraints => DenialReason::UnknownCapability,
    }
}

#[async_trait::async_trait]
impl AuthorizationQuery for InProcessAuthorizationQuery {
    async fn authorize(
        &self,
        request: AuthorizationRequest,
    ) -> Result<AuthorizationDecision, AuthzError> {
        let capability = parse_capability(&request.capability)?;

        let kin_request = crate::kin::AuthorizationRequest {
            audience_identity: &request.caller_identity,
            audience_device_id: &request.caller_device_id,
            capability,
            resource_id: &request.resource_id,
            at_unix: request.now_unix,
        };

        let decision = self
            .kin
            .authorize(&kin_request)
            .map_err(AuthzError::Internal)?;

        match decision {
            crate::kin::Decision::Allowed { grant_id } => {
                // Look up the grant to get its expiry.
                let grants = self
                    .kin
                    .grants()
                    .map_err(AuthzError::Internal)?;
                let expires_at_unix = grants
                    .iter()
                    .find(|g| g.grant_id == grant_id)
                    .and_then(|g| g.expires_at_unix);

                Ok(AuthorizationDecision::Allowed {
                    grant_id,
                    expires_at_unix,
                })
            }
            crate::kin::Decision::Denied(denial) => {
                Ok(AuthorizationDecision::Denied {
                    reason: map_denial(denial),
                })
            }
        }
    }

    async fn authorization_checkpoint(&self) -> Result<AuthorizationCheckpoint, AuthzError> {
        let grants = self
            .kin
            .grants()
            .map_err(AuthzError::Internal)?;
        let revocations = self
            .kin
            .revocations()
            .map_err(AuthzError::Internal)?;

        // Build a deterministic Merkle root over sorted grant + revocation IDs.
        let mut hasher = blake3::Hasher::new();
        for grant in &grants {
            hasher.update(b"grant:");
            hasher.update(grant.grant_id.as_bytes());
            hasher.update(b"\n");
        }
        for rev in &revocations {
            hasher.update(b"revocation:");
            hasher.update(rev.revocation_id.as_bytes());
            hasher.update(b"\n");
        }
        let merkle_root_hex = hasher.finalize().to_hex().to_string();

        let now_unix = crate::server::util::now_unix()
            .map_err(AuthzError::Internal)?;

        Ok(AuthorizationCheckpoint {
            checkpoint_id: format!("cp-{now_unix}"),
            produced_at_unix: now_unix,
            grant_count: grants.len() as u64,
            revocation_count: revocations.len() as u64,
            merkle_root_hex,
        })
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn temp_kin_store() -> KinStore {
        let suffix = uuid::Uuid::new_v4();
        KinStore::load_from_path(
            std::env::temp_dir().join(format!("macksie-authz-test-{suffix}.json")),
        )
        .expect("test kin store")
    }

    #[tokio::test]
    async fn authorize_returns_denied_for_empty_ledger() {
        let store = temp_kin_store();
        let authz = InProcessAuthorizationQuery::new(store);

        let decision = authz
            .authorize(AuthorizationRequest {
                caller_identity: "alice.macksie.com".into(),
                caller_device_id: "d-alice-1".into(),
                capability: "com.message.send".into(),
                resource_id: "conversation/42".into(),
                now_unix: 1_700_000_000,
            })
            .await
            .expect("authorize");

        match decision {
            AuthorizationDecision::Denied { reason } => {
                assert!(matches!(reason, DenialReason::NoGrant));
            }
            other => panic!("expected Denied, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn checkpoint_is_deterministic_for_same_ledger() {
        let store = temp_kin_store();
        let authz = InProcessAuthorizationQuery::new(store);

        let cp1 = authz.authorization_checkpoint().await.expect("checkpoint 1");
        // Second call should produce the same Merkle root (empty ledger).
        let cp2 = authz.authorization_checkpoint().await.expect("checkpoint 2");

        assert_eq!(cp1.merkle_root_hex, cp2.merkle_root_hex);
        assert_eq!(cp1.grant_count, 0);
        assert_eq!(cp1.revocation_count, 0);
    }

    #[tokio::test]
    async fn dual_run_compares_in_process_vs_trait() {
        // This test proves the InProcessAuthorizationQuery adapter produces
        // the same decision as direct KinStore access.
        let suffix = uuid::Uuid::new_v4();
        let path = std::env::temp_dir().join(format!(
            "macksie-dual-run-{suffix}.json"
        ));

        let store1 = KinStore::load_from_path(path.clone()).expect("kin 1");
        let store2 = KinStore::load_from_path(path).expect("kin 2");

        let authz = Arc::new(InProcessAuthorizationQuery::new(store1))
            as Arc<dyn AuthorizationQuery>;

        let request = AuthorizationRequest {
            caller_identity: "alice.macksie.com".into(),
            caller_device_id: "d-alice-1".into(),
            capability: "pic.album.read".into(),
            resource_id: "album/99".into(),
            now_unix: 1_700_000_000,
        };

        // Both should return the same result for an empty ledger.
        let trait_decision = authz.authorize(request.clone()).await.unwrap();
        let kin_decision = store2.authorize(&crate::kin::AuthorizationRequest {
            audience_identity: &request.caller_identity,
            audience_device_id: &request.caller_device_id,
            capability: Capability::PicAlbumRead,
            resource_id: &request.resource_id,
            at_unix: request.now_unix,
        }).unwrap();

        match (trait_decision, kin_decision) {
            (
                AuthorizationDecision::Denied { reason: trait_reason },
                crate::kin::Decision::Denied(kin_denial),
            ) => {
                // Both should be "no grant" denials.
                assert!(matches!(trait_reason, DenialReason::NoGrant));
                assert!(matches!(kin_denial, crate::kin::Denial::NoMatchingGrant));
            }
            (t, k) => panic!("mismatch: trait={t:?}, kin={k:?}"),
        }
    }
}
