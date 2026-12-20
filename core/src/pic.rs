//! Pic's first Kin-gated resource.
//!
//! This module intentionally contains no image bytes or public HTTP route yet.
//! It establishes the security boundary first: even album metadata is returned
//! only after Kin authorizes an exact album resource for the requesting
//! identity and device.

use crate::{
    crypto::{EncryptedPayload, encrypt_e2ee},
    error::AppResult,
    files::{FileStore, encode_base64},
    kin::{AuthorizationRequest, Capability, Decision, Denial, KinLedger, KinStore},
    paths::{state_dir, write_private_file},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

const MAX_ALBUM_ID_BYTES: usize = 128;
pub const TEST_ALBUM_ID: &str = "maxwell-scarlett-test";

/// Owner-controlled Portrait biography stored by the local Core. Audience is
/// a saved preference only; it does not publish data or create Kin grants.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PortraitProfile {
    pub display_name: String,
    pub headline: String,
    pub about: String,
    pub location: String,
    pub audience: String,
}

impl PortraitProfile {
    pub fn empty(display_name: &str) -> Self {
        Self {
            display_name: display_name.to_string(),
            headline: String::new(),
            about: String::new(),
            location: String::new(),
            audience: "kin".to_string(),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        for (name, value, max) in [
            ("display name", &self.display_name, 80),
            ("headline", &self.headline, 160),
            ("about", &self.about, 1200),
            ("location", &self.location, 120),
        ] {
            if value.trim().chars().count() > max {
                return Err(format!("Portrait {name} exceeds {max} characters"));
            }
        }
        if !["public", "kin", "private"].contains(&self.audience.as_str()) {
            return Err("Portrait audience must be public, kin, or private".to_string());
        }
        Ok(())
    }
}

pub struct PortraitProfileStore {
    path: PathBuf,
    profile: Mutex<Option<PortraitProfile>>,
}

pub fn load_portrait_profile_store(base_dir: Option<&Path>) -> AppResult<PortraitProfileStore> {
    PortraitProfileStore::load_from_path(state_dir(base_dir)?.join("pic-profile.json"))
}

impl PortraitProfileStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let profile = if path.exists() {
            Some(
                serde_json::from_str::<PortraitProfile>(
                    &crate::state_seal::read_to_string(&path)
                        .map_err(|e| format!("Could not read {}: {e}", path.display()))?,
                )
                .map_err(|e| format!("Invalid Portrait profile {}: {e}", path.display()))?,
            )
        } else {
            None
        };
        if let Some(profile) = &profile {
            profile
                .validate()
                .map_err(|error| format!("Invalid Portrait profile {}: {error}", path.display()))?;
        }
        Ok(Self {
            path,
            profile: Mutex::new(profile),
        })
    }
    pub fn get(&self, fallback_name: &str) -> AppResult<PortraitProfile> {
        self.profile
            .lock()
            .map_err(|_| "Portrait profile lock failed".to_string())
            .map(|p| {
                p.clone()
                    .unwrap_or_else(|| PortraitProfile::empty(fallback_name))
            })
    }
    pub fn save(&self, profile: PortraitProfile) -> AppResult<PortraitProfile> {
        profile.validate()?;
        let mut current = self
            .profile
            .lock()
            .map_err(|_| "Portrait profile lock failed".to_string())?;
        write_private_file(
            &self.path,
            format!(
                "{}\n",
                serde_json::to_string_pretty(&profile)
                    .map_err(|e| format!("Could not serialize Portrait profile: {e}"))?
            ),
        )?;
        *current = Some(profile.clone());
        Ok(profile)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PrivateAlbum {
    pub album_id: String,
    pub owner_identity: String,
    pub title: String,
    #[serde(default)]
    pub file_ids: Vec<String>,
    #[serde(default)]
    pub created_at_unix: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct PrivateAlbumView {
    pub album_id: String,
    pub owner_identity: String,
    pub title: String,
    pub file_ids: Vec<String>,
    pub created_at_unix: u64,
}

#[derive(Serialize)]
struct SharedAlbumFilePlaintext {
    file_id: String,
    file_name: String,
    content_type: String,
    content_base64: String,
}

#[derive(Serialize)]
struct SharedPrivateAlbumPlaintext {
    album: PrivateAlbumView,
    files: Vec<SharedAlbumFilePlaintext>,
}

pub struct PrivateAlbumStore {
    path: PathBuf,
    albums: Mutex<Vec<PrivateAlbum>>,
}

pub fn load_private_album_store(base_dir: Option<&Path>) -> AppResult<PrivateAlbumStore> {
    PrivateAlbumStore::load_from_path(state_dir(base_dir)?.join("pic-albums.json"))
}

impl PrivateAlbumStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let albums = if path.exists() {
            serde_json::from_str(
                &crate::state_seal::read_to_string(&path)
                    .map_err(|error| format!("Could not read {}: {error}", path.display()))?,
            )
            .map_err(|error| format!("Invalid private album catalog {}: {error}", path.display()))?
        } else {
            Vec::new()
        };
        Ok(Self {
            path,
            albums: Mutex::new(albums),
        })
    }

    pub fn list(&self) -> AppResult<Vec<PrivateAlbumView>> {
        Ok(self.lock()?.iter().map(PrivateAlbum::owner_view).collect())
    }

    pub fn get(&self, album_id: &str) -> AppResult<PrivateAlbum> {
        validate_album_id(album_id)?;
        self.lock()?
            .iter()
            .find(|album| album.album_id == album_id)
            .cloned()
            .ok_or_else(|| "Private album not found".to_string())
    }

    pub fn create(
        &self,
        owner_identity: &str,
        title: String,
        file_ids: Vec<String>,
        created_at_unix: u64,
    ) -> AppResult<PrivateAlbumView> {
        validate_file_ids(&file_ids)?;
        let album = PrivateAlbum::with_files(
            Uuid::new_v4().to_string(),
            owner_identity.to_string(),
            title,
            file_ids,
            created_at_unix,
        )?;
        let mut albums = self.lock()?;
        albums.push(album.clone());
        self.persist(&albums)?;
        Ok(album.owner_view())
    }

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, Vec<PrivateAlbum>>> {
        self.albums
            .lock()
            .map_err(|_| "Private album catalog lock failed".to_string())
    }

    fn persist(&self, albums: &[PrivateAlbum]) -> AppResult<()> {
        write_private_file(
            &self.path,
            format!(
                "{}\n",
                serde_json::to_string_pretty(albums)
                    .map_err(|error| format!("Could not serialize private albums: {error}"))?
            ),
        )
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SignedAlbumReadRequest {
    pub protocol_version: u8,
    pub device_id: String,
    pub album_id: String,
    pub requested_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SignedKinAlbumReadRequest {
    pub protocol_version: u8,
    pub audience_identity: String,
    pub audience_device_id: String,
    pub audience_exchange_public_key_base64: String,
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

#[derive(Serialize)]
struct KinAlbumReadProof<'a> {
    protocol_version: u8,
    audience_identity: &'a str,
    audience_device_id: &'a str,
    audience_exchange_public_key_base64: &'a str,
    album_id: &'a str,
    requested_at_unix: u64,
}

impl PrivateAlbum {
    pub fn new(album_id: String, owner_identity: String, title: String) -> Result<Self, String> {
        validate_album_fields(&album_id, &owner_identity, &title)?;
        Ok(Self {
            album_id,
            owner_identity,
            title,
            file_ids: Vec::new(),
            created_at_unix: 0,
        })
    }

    pub fn with_files(
        album_id: String,
        owner_identity: String,
        title: String,
        file_ids: Vec<String>,
        created_at_unix: u64,
    ) -> Result<Self, String> {
        validate_album_fields(&album_id, &owner_identity, &title)?;
        validate_file_ids(&file_ids)?;
        Ok(Self {
            album_id,
            owner_identity,
            title,
            file_ids,
            created_at_unix,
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

    /// Applies the live exact-resource Kin decision before reading any Vault
    /// bytes, then encrypts the complete album bundle to the recipient key
    /// covered by the signed request.
    pub fn read_encrypted_from_store(
        &self,
        store: &KinStore,
        files_store: &FileStore,
        request: &SignedKinAlbumReadRequest,
        at_unix: u64,
    ) -> AppResult<EncryptedPayload> {
        let album = self.read_from_store(
            store,
            &request.audience_identity,
            &request.audience_device_id,
            at_unix,
        )?;
        let mut files = Vec::with_capacity(self.file_ids.len());
        for file_id in &self.file_ids {
            let (metadata, bytes) = files_store
                .read(file_id)
                .map_err(|error| format!("Album references unavailable Vault content: {error}"))?;
            files.push(SharedAlbumFilePlaintext {
                file_id: metadata.file_id,
                file_name: metadata.file_name,
                content_type: metadata.content_type,
                content_base64: encode_base64(&bytes),
            });
        }
        let plaintext = serde_json::to_string(&SharedPrivateAlbumPlaintext { album, files })
            .map_err(|error| format!("Could not serialize private album payload: {error}"))?;
        encrypt_e2ee(&plaintext, &request.audience_exchange_public_key_base64)
    }

    pub(crate) fn owner_view(&self) -> PrivateAlbumView {
        PrivateAlbumView {
            album_id: self.album_id.clone(),
            owner_identity: self.owner_identity.clone(),
            title: self.title.clone(),
            file_ids: self.file_ids.clone(),
            created_at_unix: self.created_at_unix,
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

impl SignedKinAlbumReadRequest {
    pub fn proof_bytes(&self) -> Result<Vec<u8>, String> {
        if self.protocol_version != 1 {
            return Err("Unsupported Kin Pic request protocol version".to_string());
        }
        if self.audience_identity.trim().is_empty() || self.audience_identity.len() > 256 {
            return Err("Kin Pic audience identity must contain 1 to 256 bytes".to_string());
        }
        if self.audience_device_id.trim().is_empty() || self.audience_device_id.len() > 256 {
            return Err("Kin Pic audience device ID must contain 1 to 256 bytes".to_string());
        }
        let exchange_key = STANDARD
            .decode(&self.audience_exchange_public_key_base64)
            .map_err(|error| format!("Invalid Kin Pic exchange key encoding: {error}"))?;
        if exchange_key.len() != 32 {
            return Err("Kin Pic exchange public key must contain exactly 32 bytes".to_string());
        }
        validate_album_id(&self.album_id)?;
        serde_json::to_vec(&KinAlbumReadProof {
            protocol_version: self.protocol_version,
            audience_identity: &self.audience_identity,
            audience_device_id: &self.audience_device_id,
            audience_exchange_public_key_base64: &self.audience_exchange_public_key_base64,
            album_id: &self.album_id,
            requested_at_unix: self.requested_at_unix,
        })
        .map_err(|error| format!("Could not serialize Kin Pic read proof: {error}"))
    }

    pub fn verify(&self, audience_public_key_base64: &str) -> Result<(), String> {
        let public_key_data = STANDARD
            .decode(audience_public_key_base64)
            .map_err(|error| format!("Invalid Kin Pic public key encoding: {error}"))?;
        let public_key_bytes: [u8; 32] = public_key_data
            .try_into()
            .map_err(|_| "Kin Pic public key must contain exactly 32 bytes".to_string())?;
        let verifying_key = VerifyingKey::from_bytes(&public_key_bytes)
            .map_err(|error| format!("Invalid Kin Pic public key: {error}"))?;
        let signature_data = STANDARD
            .decode(&self.signature)
            .map_err(|error| format!("Invalid Kin Pic signature encoding: {error}"))?;
        let signature = Signature::from_slice(&signature_data)
            .map_err(|error| format!("Invalid Kin Pic signature: {error}"))?;
        verifying_key
            .verify_strict(&self.proof_bytes()?, &signature)
            .map_err(|_| "Kin Pic request signature verification failed".to_string())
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

fn validate_album_fields(album_id: &str, owner_identity: &str, title: &str) -> Result<(), String> {
    validate_album_id(album_id)?;
    if owner_identity.trim().is_empty() {
        return Err("Pic album owner identity cannot be empty".to_string());
    }
    if title.trim().is_empty() {
        return Err("Pic album title cannot be empty".to_string());
    }
    if title.len() > 256 {
        return Err("Pic album title exceeds 256 bytes".to_string());
    }
    Ok(())
}

fn validate_file_ids(file_ids: &[String]) -> Result<(), String> {
    if file_ids.is_empty() {
        return Err("Pic album must contain at least one file reference".to_string());
    }
    if file_ids.len() > 1_000 {
        return Err("Pic album cannot contain more than 1000 file references".to_string());
    }
    if file_ids
        .iter()
        .any(|id| id.trim().is_empty() || id.len() > 128)
    {
        return Err("Pic album file IDs must contain 1 to 128 bytes".to_string());
    }
    let mut unique = std::collections::BTreeSet::new();
    if !file_ids.iter().all(|id| unique.insert(id)) {
        return Err("Pic album cannot contain duplicate file references".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kin::{
        Grant, KIN_PROTOCOL_VERSION, RelationshipDecision, RelationshipProposal,
        RelationshipResponse, Revocation,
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
        assert!(
            PrivateAlbum::with_files(
                "empty-album".to_string(),
                "maxwell.macksie.com".to_string(),
                "Empty".to_string(),
                Vec::new(),
                1,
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

    #[test]
    fn general_private_albums_persist_owner_only_and_keep_exact_resources() {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("pic-albums.json");
        let store = PrivateAlbumStore::load_from_path(path.clone()).unwrap();
        let album = store
            .create(
                "maxwell.macksie.com",
                "Family summer".into(),
                vec!["file-one".into()],
                42,
            )
            .unwrap();
        assert_eq!(album.file_ids, vec!["file-one"]);
        assert_eq!(
            album_resource_id(&album.album_id),
            format!("pic.album/{}", album.album_id)
        );
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            PrivateAlbumStore::load_from_path(path)
                .unwrap()
                .list()
                .unwrap(),
            vec![album]
        );
    }

    #[test]
    fn cross_identity_album_request_covers_identity_device_album_and_time() {
        let key = SigningKey::from_bytes(&[11; 32]);
        let public_key = STANDARD.encode(key.verifying_key().to_bytes());
        let mut request = SignedKinAlbumReadRequest {
            protocol_version: 1,
            audience_identity: "scarlett.macksie.com".into(),
            audience_device_id: "scarlett-phone".into(),
            audience_exchange_public_key_base64: STANDARD.encode([12; 32]),
            album_id: "family-summer".into(),
            requested_at_unix: 200,
            signature: String::new(),
        };
        request.signature = STANDARD.encode(key.sign(&request.proof_bytes().unwrap()).to_bytes());
        request.verify(&public_key).unwrap();
        let original_exchange_key = request.audience_exchange_public_key_base64.clone();
        request.audience_exchange_public_key_base64 = STANDARD.encode([13; 32]);
        assert!(request.verify(&public_key).is_err());
        request.audience_exchange_public_key_base64 = original_exchange_key;
        request.album_id = "different-album".into();
        assert!(request.verify(&public_key).is_err());
    }

    #[test]
    fn encrypted_album_read_delivers_exact_content_then_revocation_denies_future_reads() {
        use crate::{
            crypto::{decrypt_e2ee, load_or_create_device_keys},
            files::{FileStore, Visibility},
        };

        let directory = tempfile::tempdir().unwrap();
        let files = FileStore::load_from_paths(
            directory.path().join("vault-index.json"),
            directory.path().join("vault-files"),
        )
        .unwrap();
        let stored = files
            .save(
                "summer.jpg".into(),
                "image/jpeg".into(),
                // Run #9: the Vault sniffs claimed types, so the
                // fixture is a real (tiny) JPEG.
                &vec![
                    0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x07, b'J', b'F', b'I', b'F', 0x00, 0xFF, 0xDA,
                    0x00, 0x08, 1, 2, 3, 0xFF, 0x00, 9, 0xFF, 0xD9,
                ],
                None,
                Visibility::Private,
                "maxwell-desktop".into(),
            )
            .unwrap();
        let album = PrivateAlbum::with_files(
            "family-summer".into(),
            "maxwell.macksie.com".into(),
            "Family summer".into(),
            vec![stored.file_id.clone()],
            30,
        )
        .unwrap();

        let maxwell_key = SigningKey::from_bytes(&[21; 32]);
        let maxwell_public = STANDARD.encode(maxwell_key.verifying_key().to_bytes());
        let scarlett_key = SigningKey::from_bytes(&[22; 32]);
        let scarlett_public = STANDARD.encode(scarlett_key.verifying_key().to_bytes());
        let recipient_keys =
            load_or_create_device_keys(&directory.path().join("recipient-keys.json")).unwrap();
        let store = KinStore::load_from_path(directory.path().join("kin.json")).unwrap();

        let mut proposal = RelationshipProposal {
            protocol_version: KIN_PROTOCOL_VERSION,
            relationship_id: "relationship-maxwell-scarlett".into(),
            proposer_identity: "maxwell.macksie.com".into(),
            recipient_identity: "scarlett.macksie.com".into(),
            proposer_label: "parent".into(),
            proposed_at_unix: 10,
            signature: "pending".into(),
        };
        proposal.signature = STANDARD.encode(
            maxwell_key
                .sign(&proposal.proof_bytes().unwrap())
                .to_bytes(),
        );
        store
            .accept_relationship_proposal_verified(proposal, &maxwell_public)
            .unwrap();

        let mut response = RelationshipResponse {
            protocol_version: KIN_PROTOCOL_VERSION,
            relationship_id: "relationship-maxwell-scarlett".into(),
            responder_identity: "scarlett.macksie.com".into(),
            responder_label: "child".into(),
            decision: RelationshipDecision::Accepted,
            responded_at_unix: 20,
            signature: "pending".into(),
        };
        response.signature = STANDARD.encode(
            scarlett_key
                .sign(&response.proof_bytes().unwrap())
                .to_bytes(),
        );
        store
            .accept_relationship_response_verified(response, &scarlett_public)
            .unwrap();

        let mut grant = Grant {
            protocol_version: KIN_PROTOCOL_VERSION,
            grant_id: "grant-family-summer".into(),
            relationship_id: "relationship-maxwell-scarlett".into(),
            issuer_identity: "maxwell.macksie.com".into(),
            audience_identity: "scarlett.macksie.com".into(),
            capability: Capability::PicAlbumRead,
            resource_id: album.resource_id(),
            audience_device_id: Some("scarlett-phone".into()),
            not_before_unix: 100,
            expires_at_unix: None,
            constraints: BTreeMap::new(),
            issued_at_unix: 100,
            signature: "pending".into(),
        };
        grant.signature =
            STANDARD.encode(maxwell_key.sign(&grant.proof_bytes().unwrap()).to_bytes());
        store
            .accept_grant_verified(grant.clone(), &maxwell_public)
            .unwrap();

        let mut request = SignedKinAlbumReadRequest {
            protocol_version: 1,
            audience_identity: "scarlett.macksie.com".into(),
            audience_device_id: "scarlett-phone".into(),
            audience_exchange_public_key_base64: recipient_keys.exchange_public_key_base64(),
            album_id: album.album_id.clone(),
            requested_at_unix: 200,
            signature: "pending".into(),
        };
        request.signature = STANDARD.encode(
            scarlett_key
                .sign(&request.proof_bytes().unwrap())
                .to_bytes(),
        );
        request.verify(&scarlett_public).unwrap();

        let encrypted = album
            .read_encrypted_from_store(&store, &files, &request, 200)
            .unwrap();
        let plaintext = decrypt_e2ee(&encrypted, recipient_keys.exchange_private()).unwrap();
        let wrong_recipient =
            load_or_create_device_keys(&directory.path().join("wrong-recipient-keys.json"))
                .unwrap();
        assert!(decrypt_e2ee(&encrypted, wrong_recipient.exchange_private()).is_err());
        let payload: serde_json::Value = serde_json::from_str(&plaintext).unwrap();
        assert_eq!(payload["album"]["album_id"], "family-summer");
        assert_eq!(payload["files"].as_array().unwrap().len(), 1);
        assert_eq!(
            STANDARD
                .decode(payload["files"][0]["content_base64"].as_str().unwrap())
                .unwrap(),
            // The exact bytes the Vault was handed at the top
            // of this test (the tiny honest JPEG, run #9).
            vec![
                0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x07, b'J', b'F', b'I', b'F', 0x00, 0xFF, 0xDA, 0x00,
                0x08, 1, 2, 3, 0xFF, 0x00, 9, 0xFF, 0xD9,
            ]
        );

        let mut revocation = Revocation {
            protocol_version: KIN_PROTOCOL_VERSION,
            revocation_id: "revoke-family-summer".into(),
            grant_id: grant.grant_id,
            revoked_by_identity: "maxwell.macksie.com".into(),
            revoked_at_unix: 300,
            signature: "pending".into(),
        };
        revocation.signature = STANDARD.encode(
            maxwell_key
                .sign(&revocation.proof_bytes().unwrap())
                .to_bytes(),
        );
        store
            .accept_revocation_verified(revocation, &maxwell_public)
            .unwrap();
        assert!(
            album
                .read_encrypted_from_store(&store, &files, &request, 301)
                .unwrap_err()
                .contains("Revoked")
        );
    }
}
