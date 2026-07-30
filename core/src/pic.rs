//! Pic's first Kin-gated resource.
//!
//! This module intentionally contains no image bytes or public HTTP route yet.
//! It establishes the security boundary first: even album metadata is returned
//! only after Kin authorizes an exact album resource for the requesting
//! identity and device.

use crate::kin::{AuthorizationRequest, Capability, Decision, Denial, KinLedger};

const MAX_ALBUM_ID_BYTES: usize = 128;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PrivateAlbum {
    album_id: String,
    owner_identity: String,
    title: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PrivateAlbumView<'a> {
    pub album_id: &'a str,
    pub owner_identity: &'a str,
    pub title: &'a str,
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
    pub fn read<'a>(
        &'a self,
        ledger: &KinLedger,
        audience_identity: &str,
        audience_device_id: &str,
        at_unix: u64,
    ) -> Result<PrivateAlbumView<'a>, Denial> {
        let resource_id = self.resource_id();
        let request = AuthorizationRequest {
            audience_identity,
            audience_device_id,
            capability: Capability::PicAlbumRead,
            resource_id: &resource_id,
            at_unix,
        };
        match ledger.authorize(&request) {
            Decision::Allowed { .. } => Ok(PrivateAlbumView {
                album_id: &self.album_id,
                owner_identity: &self.owner_identity,
                title: &self.title,
            }),
            Decision::Denied(reason) => Err(reason),
        }
    }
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
    use crate::kin::{Grant, KIN_PROTOCOL_VERSION};
    use base64::{Engine as _, engine::general_purpose::STANDARD};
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
        let mut ledger = KinLedger::default();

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
        let mut ledger = KinLedger::default();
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
}
