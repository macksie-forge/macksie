//! Pic's first Kin-gated resource.
//!
//! This module intentionally contains no image bytes or public HTTP route yet.
//! It establishes the security boundary first: even album metadata is returned
//! only after Kin authorizes an exact album resource for the requesting
//! identity and device.

use crate::kin::{AuthorizationRequest, Capability, Decision, Denial, KinLedger, KinStore};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};

const MAX_ALBUM_ID_BYTES: usize = 128;
pub const TEST_ALBUM_ID: &str = "maxwell-scarlett-test";

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct PrivateAlbum {
    album_id: String,
    owner_identity: String,
    title: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct PrivateAlbumView {
    pub album_id: String,
    pub owner_identity: String,
    pub title: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SignedAlbumReadRequest {
    pub protocol_version: u8,
    pub device_id: String,
    pub album_id: String,
    pub requested_at_unix: u64,
    pub signature: String,
}

#[derive(Serialize)]
struct AlbumReadProof<'a> {
    protocol_version: u8,
    device_id: &'a str,
    album_id: &'a str,
    requested_at_unix: u64,
}

impl PrivateAlbum {
    pub fn new(album_id: String, owner_identity: String, title: String) -> Result<Self, String> {
        validate_album_id(&album_id)?;
        if owner_identity.trim().is_empty() {
            return Err("Pic album owner identity cannot be empty".to_string());
        }
        if title.trim().is_empty() {
            return Err("Pic album title cannot be empty".to_string());
        }
        Ok(Self {
            album_id,
            owner_identity,
            title,
        })
    }

    pub fn resource_id(&self) -> String {
        album_resource_id(&self.album_id)
    }

    /// Returns private metadata only after an exact Kin read grant succeeds.
    pub fn read(
        &self,
        ledger: &KinLedger,
        audience_identity: &str,
        audience_device_id: &str,
        at_unix: u64,
    ) -> Result<PrivateAlbumView, Denial> {
        let resource_id = self.resource_id();
        let request = AuthorizationRequest {
            audience_identity,
            audience_device_id,
            capability: Capability::PicAlbumRead,
            resource_id: &resource_id,
            at_unix,
        };
        match ledger.authorize(&request) {
            Decision::Allowed { .. } => Ok(self.owner_view()),
            Decision::Denied(reason) => Err(reason),
        }
    }

    pub fn read_from_store(
        &self,
        store: &KinStore,
        audience_identity: &str,
        audience_device_id: &str,
        at_unix: u64,
    ) -> Result<PrivateAlbumView, String> {
        let resource_id = self.resource_id();
        let request = AuthorizationRequest {
            audience_identity,
            audience_device_id,
            capability: Capability::PicAlbumRead,
            resource_id: &resource_id,
            at_unix,
        };
        match store.authorize(&request)? {
            Decision::Allowed { .. } => Ok(self.owner_view()),
            Decision::Denied(reason) => Err(format!("Kin denied private album access: {reason:?}")),
        }
    }

    pub(crate) fn owner_view(&self) -> PrivateAlbumView {
        PrivateAlbumView {
            album_id: self.album_id.clone(),
            owner_identity: self.owner_identity.clone(),
            title: self.title.clone(),
        }
    }
}

impl SignedAlbumReadRequest {
    pub fn verify(&self, trusted_device_public_key_base64: &str) -> Result<(), String> {
        if self.protocol_version != 1 {
            return Err("Unsupported Pic request protocol version".to_string());
        }
        validate_album_id(&self.album_id)?;
        let proof = serde_json::to_vec(&AlbumReadProof {
            protocol_version: self.protocol_version,
            device_id: &self.device_id,
            album_id: &self.album_id,
            requested_at_unix: self.requested_at_unix,
        })
        .map_err(|error| format!("Could not serialize Pic read proof: {error}"))?;
        let public_key_data = STANDARD
            .decode(trusted_device_public_key_base64)
            .map_err(|error| format!("Invalid Pic public key encoding: {error}"))?;
        let public_key_bytes: [u8; 32] = public_key_data
            .try_into()
            .map_err(|_| "Pic public key must contain exactly 32 bytes".to_string())?;
        let verifying_key = VerifyingKey::from_bytes(&public_key_bytes)
            .map_err(|error| format!("Invalid Pic public key: {error}"))?;
        let signature_data = STANDARD
            .decode(&self.signature)
            .map_err(|error| format!("Invalid Pic signature encoding: {error}"))?;
        let signature = Signature::from_slice(&signature_data)
            .map_err(|error| format!("Invalid Pic signature: {error}"))?;
        verifying_key
            .verify_strict(&proof, &signature)
            .map_err(|_| "Pic request signature verification failed".to_string())
    }
}

pub fn test_album(owner_identity: &str) -> Result<PrivateAlbum, String> {
    PrivateAlbum::new(
        TEST_ALBUM_ID.to_string(),
        owner_identity.to_string(),
        "Maxwell and Scarlett — Private Kin Test".to_string(),
    )
}

pub fn album_resource_id(album_id: &str) -> String {
    format!("pic.album/{album_id}")
}

fn validate_album_id(album_id: &str) -> Result<(), String> {
    if album_id.trim().is_empty() {
        return Err("Pic album ID cannot be empty".to_string());
    }
    if album_id.len() > MAX_ALBUM_ID_BYTES {
        return Err(format!("Pic album ID exceeds {MAX_ALBUM_ID_BYTES} bytes"));
    }
    if !album_id
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(
            "Pic album ID may contain only ASCII letters, numbers, '-' and '_'".to_string(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kin::{
        Grant, KIN_PROTOCOL_VERSION, RelationshipDecision, RelationshipProposal,
        RelationshipResponse,
    };
    use base64::engine::general_purpose::STANDARD;
    use ed25519_dalek::{Signer, SigningKey};
    use std::collections::BTreeMap;

    fn private_album() -> PrivateAlbum {
        PrivateAlbum::new(
            "maxwell-scarlett-test".to_string(),
            "maxwell.macksie.com".to_string(),
            "Maxwell and Scarlett".to_string(),
        )
        .expect("private album")
    }

    /// Establishes the Active relationship `signed_read_grant`'s fixed
    /// `relationship_id` requires, so tests can focus on album-grant
    /// behavior rather than re-deriving relationship setup each time.
    fn ledger_with_active_maxwell_scarlett_relationship() -> KinLedger {
        let proposer_key = SigningKey::from_bytes(&[3; 32]);
        let proposer_public_key = STANDARD.encode(proposer_key.verifying_key().to_bytes());
        let responder_key = SigningKey::from_bytes(&[4; 32]);
        let responder_public_key = STANDARD.encode(responder_key.verifying_key().to_bytes());

        let mut ledger = KinLedger::default();
        let mut proposal = RelationshipProposal {
            protocol_version: KIN_PROTOCOL_VERSION,
            relationship_id: "relationship-maxwell-scarlett".to_string(),
            proposer_identity: "maxwell.macksie.com".to_string(),
            recipient_identity: "scarlett.macksie.com".to_string(),
            proposer_label: "parent".to_string(),
            proposed_at_unix: 10,
            signature: "placeholder".to_string(),
        };
        proposal.signature = STANDARD.encode(
            proposer_key
                .sign(&proposal.proof_bytes().expect("proposal proof"))
                .to_bytes(),
        );
        ledger
            .accept_relationship_proposal_verified(proposal, &proposer_public_key)
            .expect("propose relationship");

        let mut response = RelationshipResponse {
            protocol_version: KIN_PROTOCOL_VERSION,
            relationship_id: "relationship-maxwell-scarlett".to_string(),
            responder_identity: "scarlett.macksie.com".to_string(),
            responder_label: "child".to_string(),
            decision: RelationshipDecision::Accepted,
            responded_at_unix: 20,
            signature: "placeholder".to_string(),
        };
        response.signature = STANDARD.encode(
            responder_key
                .sign(&response.proof_bytes().expect("response proof"))
                .to_bytes(),
        );
        ledger
            .accept_relationship_response_verified(response, &responder_public_key)
            .expect("accept relationship");
        ledger
    }

    fn signed_read_grant(album: &PrivateAlbum, key: &SigningKey) -> Grant {
        let mut grant = Grant {
            protocol_version: KIN_PROTOCOL_VERSION,
            grant_id: "grant-private-test-album".to_string(),
            relationship_id: "relationship-maxwell-scarlett".to_string(),
            issuer_identity: "maxwell.macksie.com".to_string(),
            audience_identity: "scarlett.macksie.com".to_string(),
            capability: Capability::PicAlbumRead,
            resource_id: album.resource_id(),
            audience_device_id: Some("scarlett-phone".to_string()),
            not_before_unix: 100,
            expires_at_unix: Some(1_000),
            constraints: BTreeMap::new(),
            issued_at_unix: 100,
            signature: "replaced-by-signature".to_string(),
        };
        grant.signature = STANDARD.encode(
            key.sign(&grant.proof_bytes().expect("grant proof"))
                .to_bytes(),
        );
        grant
    }

    #[test]
    fn private_album_metadata_requires_a_verified_exact_grant() {
        let album = private_album();
        let issuer = SigningKey::from_bytes(&[7; 32]);
        let public_key = STANDARD.encode(issuer.verifying_key().to_bytes());
        let mut ledger = ledger_with_active_maxwell_scarlett_relationship();

        assert_eq!(
            album
                .read(&ledger, "scarlett.macksie.com", "scarlett-phone", 200)
                .expect_err("no grant must deny"),
            Denial::NoMatchingGrant
        );

        ledger
            .accept_grant_verified(signed_read_grant(&album, &issuer), &public_key)
            .expect("verified read grant");
        let view = album
            .read(&ledger, "scarlett.macksie.com", "scarlett-phone", 200)
            .expect("authorized private album");
        assert_eq!(view.title, "Maxwell and Scarlett");
    }

    #[test]
    fn grant_for_one_album_or_device_does_not_leak_another() {
        let album = private_album();
        let other_album = PrivateAlbum::new(
            "different-album".to_string(),
            "maxwell.macksie.com".to_string(),
            "Still private".to_string(),
        )
        .expect("other private album");
        let issuer = SigningKey::from_bytes(&[7; 32]);
        let public_key = STANDARD.encode(issuer.verifying_key().to_bytes());
        let mut ledger = ledger_with_active_maxwell_scarlett_relationship();
        ledger
            .accept_grant_verified(signed_read_grant(&album, &issuer), &public_key)
            .expect("verified read grant");

        assert_eq!(
            other_album
                .read(&ledger, "scarlett.macksie.com", "scarlett-phone", 200)
                .expect_err("wrong album must deny"),
            Denial::NoMatchingGrant
        );
        assert_eq!(
            album
                .read(&ledger, "scarlett.macksie.com", "untrusted-tablet", 200)
                .expect_err("wrong device must deny"),
            Denial::WrongDevice
        );
    }

    #[test]
    fn album_ids_have_one_canonical_safe_resource_form() {
        assert_eq!(
            album_resource_id("maxwell-scarlett-test"),
            "pic.album/maxwell-scarlett-test"
        );
        assert!(
            PrivateAlbum::new(
                "../escape".to_string(),
                "maxwell.macksie.com".to_string(),
                "Invalid".to_string()
            )
            .is_err()
        );
    }

    #[test]
    fn signed_album_request_verifies_and_detects_tampering() {
        let key = SigningKey::from_bytes(&[9; 32]);
        let public_key = STANDARD.encode(key.verifying_key().to_bytes());
        let mut request = SignedAlbumReadRequest {
            protocol_version: 1,
            device_id: "scarlett-phone".to_string(),
            album_id: TEST_ALBUM_ID.to_string(),
            requested_at_unix: 200,
            signature: "pending".to_string(),
        };
        let proof = serde_json::to_vec(&AlbumReadProof {
            protocol_version: request.protocol_version,
            device_id: &request.device_id,
            album_id: &request.album_id,
            requested_at_unix: request.requested_at_unix,
        })
        .expect("Pic read proof");
        request.signature = STANDARD.encode(key.sign(&proof).to_bytes());
        request
            .verify(&public_key)
            .expect("valid signed Pic request");

        request.album_id = "different-album".to_string();
        let error = request
            .verify(&public_key)
            .expect_err("tampering must invalidate signature");
        assert!(error.contains("signature verification failed"));
    }
}
