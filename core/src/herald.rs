//! Herald — owner-authored publishing records for articles, newsletters, and
//! books. Drafts stay in the private Core store. Publishing changes a signed
//! visibility field and makes that record available to the LAN read surface
//! and RSS feed; public-internet hosting remains a separate connector job.

use crate::{crypto::DeviceKeys, error::AppResult, paths::write_private_file_atomic};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const HERALD_PROTOCOL_VERSION: u8 = 1;
const MAX_TITLE_BYTES: usize = 256;
const MAX_SUMMARY_BYTES: usize = 8 * 1024;
const MAX_BODY_BYTES: usize = 512 * 1024;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PublicationKind {
    Article,
    Newsletter,
    Book,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PublicationStatus {
    Draft,
    Published,
}

/// Owner-authored publishing object. The device public key is carried so
/// readers can verify the record bytes; identity-to-key certification is a
/// separate profile/identity trust operation.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Publication {
    pub protocol_version: u8,
    pub publication_id: String,
    pub kind: PublicationKind,
    pub title: String,
    pub summary: String,
    pub body: String,
    pub author_identity: String,
    pub author_device: String,
    pub author_public_key: String,
    pub status: PublicationStatus,
    pub created_at_unix: u64,
    pub updated_at_unix: u64,
    pub published_at_unix: Option<u64>,
    pub revision: u32,
    pub signature: String,
}

#[derive(Serialize)]
struct PublicationProof<'a> {
    protocol_version: u8,
    publication_id: &'a str,
    kind: &'a PublicationKind,
    title: &'a str,
    summary: &'a str,
    body: &'a str,
    author_identity: &'a str,
    author_device: &'a str,
    author_public_key: &'a str,
    status: &'a PublicationStatus,
    created_at_unix: u64,
    updated_at_unix: u64,
    published_at_unix: Option<u64>,
    revision: u32,
}

impl Publication {
    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    fn signed(
        publication_id: String,
        kind: PublicationKind,
        title: String,
        summary: String,
        body: String,
        author_identity: &str,
        author_device: &str,
        status: PublicationStatus,
        created_at_unix: u64,
        updated_at_unix: u64,
        published_at_unix: Option<u64>,
        revision: u32,
        keys: &DeviceKeys,
    ) -> AppResult<Self> {
        validate_text(&title, "Title", MAX_TITLE_BYTES, true)?;
        validate_text(&summary, "Summary", MAX_SUMMARY_BYTES, false)?;
        validate_text(&body, "Body", MAX_BODY_BYTES, true)?;
        let mut publication = Self {
            protocol_version: HERALD_PROTOCOL_VERSION,
            publication_id,
            kind,
            title,
            summary,
            body,
            author_identity: author_identity.to_string(),
            author_device: author_device.to_string(),
            author_public_key: keys.public_key_base64(),
            status,
            created_at_unix,
            updated_at_unix,
            published_at_unix,
            revision,
            signature: String::new(),
        };
        publication.signature = keys.sign_base64(&publication.proof_bytes()?);
        Ok(publication)
    }

    pub fn verify(&self) -> AppResult<()> {
        if self.protocol_version != HERALD_PROTOCOL_VERSION {
            return Err("Unsupported Herald publication version".to_string());
        }
        let key_bytes: [u8; 32] = STANDARD
            .decode(&self.author_public_key)
            .map_err(|error| format!("Invalid Herald public key: {error}"))?
            .try_into()
            .map_err(|_| "Herald public key must contain 32 bytes".to_string())?;
        let verifying_key = VerifyingKey::from_bytes(&key_bytes)
            .map_err(|error| format!("Invalid Herald public key: {error}"))?;
        let signature = Signature::from_slice(
            &STANDARD
                .decode(&self.signature)
                .map_err(|error| format!("Invalid Herald signature encoding: {error}"))?,
        )
        .map_err(|error| format!("Invalid Herald signature: {error}"))?;
        verifying_key
            .verify_strict(&self.proof_bytes()?, &signature)
            .map_err(|_| "Herald publication signature verification failed".to_string())
    }

    fn proof_bytes(&self) -> AppResult<Vec<u8>> {
        serde_json::to_vec(&PublicationProof {
            protocol_version: self.protocol_version,
            publication_id: &self.publication_id,
            kind: &self.kind,
            title: &self.title,
            summary: &self.summary,
            body: &self.body,
            author_identity: &self.author_identity,
            author_device: &self.author_device,
            author_public_key: &self.author_public_key,
            status: &self.status,
            created_at_unix: self.created_at_unix,
            updated_at_unix: self.updated_at_unix,
            published_at_unix: self.published_at_unix,
            revision: self.revision,
        })
        .map_err(|error| format!("Could not serialize Herald publication proof: {error}"))
    }
}

#[derive(Default, Deserialize, Serialize)]
struct PublicationFile {
    #[serde(default)]
    publications: Vec<Publication>,
}

pub fn load_herald_store(base_dir: Option<&Path>) -> AppResult<HeraldStore> {
    let path = crate::paths::state_dir(base_dir)?.join("herald.json");
    HeraldStore::load_from_path(path)
}

pub struct HeraldStore {
    path: PathBuf,
    publications: Mutex<Vec<Publication>>,
}

impl HeraldStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let publications = if path.exists() {
            let text = crate::state_seal::read_to_string(&path).map_err(|error| {
                format!("Could not read Herald state {}: {error}", path.display())
            })?;
            serde_json::from_str::<PublicationFile>(&text)
                .map_err(|error| format!("Invalid Herald state {}: {error}", path.display()))?
                .publications
        } else {
            Vec::new()
        };
        Ok(Self {
            path,
            publications: Mutex::new(publications),
        })
    }

    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    pub fn create_draft(
        &self,
        kind: PublicationKind,
        title: String,
        summary: String,
        body: String,
        author_identity: &str,
        author_device: &str,
        now: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Publication> {
        let publication = Publication::signed(
            Uuid::new_v4().to_string(),
            kind,
            title,
            summary,
            body,
            author_identity,
            author_device,
            PublicationStatus::Draft,
            now,
            now,
            None,
            1,
            keys,
        )?;
        let mut publications = self.lock()?;
        let mut next = publications.clone();
        next.push(publication.clone());
        self.persist(&next)?;
        *publications = next;
        Ok(publication)
    }

    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    pub fn update_draft(
        &self,
        publication_id: &str,
        kind: PublicationKind,
        title: String,
        summary: String,
        body: String,
        author_identity: &str,
        author_device: &str,
        now: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Publication> {
        let mut publications = self.lock()?;
        let current = publications
            .iter()
            .find(|entry| entry.publication_id == publication_id)
            .cloned()
            .ok_or_else(|| "Herald draft not found".to_string())?;
        if current.author_identity != author_identity {
            return Err("This Core cannot edit another author's publication".to_string());
        }
        if current.status != PublicationStatus::Draft {
            return Err("Unpublish this item before editing it".to_string());
        }
        let updated = Publication::signed(
            current.publication_id.clone(),
            kind,
            title,
            summary,
            body,
            author_identity,
            author_device,
            PublicationStatus::Draft,
            current.created_at_unix,
            now,
            None,
            current.revision.saturating_add(1),
            keys,
        )?;
        let mut next = publications.clone();
        let entry = next
            .iter_mut()
            .find(|entry| entry.publication_id == publication_id)
            .ok_or_else(|| "Herald draft not found".to_string())?;
        *entry = updated.clone();
        self.persist(&next)?;
        *publications = next;
        Ok(updated)
    }

    pub fn set_published(
        &self,
        publication_id: &str,
        published: bool,
        author_identity: &str,
        author_device: &str,
        now: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Publication> {
        let mut publications = self.lock()?;
        let current = publications
            .iter()
            .find(|entry| entry.publication_id == publication_id)
            .cloned()
            .ok_or_else(|| "Herald publication not found".to_string())?;
        if current.author_identity != author_identity {
            return Err("This Core cannot publish another author's work".to_string());
        }
        let status = if published {
            PublicationStatus::Published
        } else {
            PublicationStatus::Draft
        };
        if current.status == status {
            return Ok(current);
        }
        let updated = Publication::signed(
            current.publication_id.clone(),
            current.kind.clone(),
            current.title.clone(),
            current.summary.clone(),
            current.body.clone(),
            author_identity,
            author_device,
            status,
            current.created_at_unix,
            now,
            published.then_some(now),
            current.revision.saturating_add(1),
            keys,
        )?;
        let mut next = publications.clone();
        let entry = next
            .iter_mut()
            .find(|entry| entry.publication_id == publication_id)
            .ok_or_else(|| "Herald publication not found".to_string())?;
        *entry = updated.clone();
        self.persist(&next)?;
        *publications = next;
        Ok(updated)
    }

    /// All owner records, most recently changed first.
    pub fn all(&self) -> AppResult<Vec<Publication>> {
        let mut entries = self.lock()?.clone();
        entries.sort_by_key(|a| std::cmp::Reverse(a.updated_at_unix));
        Ok(entries)
    }

    /// Public records only. Drafts can never leak through a read-only route.
    pub fn published(&self) -> AppResult<Vec<Publication>> {
        Ok(self
            .all()?
            .into_iter()
            .filter(|entry| entry.status == PublicationStatus::Published)
            .collect())
    }

    pub fn get(&self, publication_id: &str) -> AppResult<Publication> {
        self.lock()?
            .iter()
            .find(|entry| entry.publication_id == publication_id)
            .cloned()
            .ok_or_else(|| "Herald publication not found".to_string())
    }

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, Vec<Publication>>> {
        self.publications
            .lock()
            .map_err(|_| "Herald store lock failed".to_string())
    }

    fn persist(&self, publications: &[Publication]) -> AppResult<()> {
        let data = PublicationFile {
            publications: publications.to_vec(),
        };
        let text = serde_json::to_vec_pretty(&data)
            .map_err(|error| format!("Could not serialize Herald state: {error}"))?;
        write_private_file_atomic(&self.path, [text.as_slice(), b"\n"].concat())
    }
}

fn validate_text(value: &str, label: &str, limit: usize, required: bool) -> AppResult<()> {
    if (required && value.trim().is_empty()) || value.len() > limit {
        return Err(format!(
            "{label} must {} and be at most {limit} bytes",
            if required {
                "not be empty"
            } else {
                "not exceed the limit"
            }
        ));
    }
    Ok(())
}
