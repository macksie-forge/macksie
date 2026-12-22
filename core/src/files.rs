use crate::error::AppResult;
use crate::paths::state_dir;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

const MAX_FILE_BYTES: usize = 50 * 1024 * 1024;
const REQUEST_FRESHNESS_SECONDS: u64 = 5 * 60;

/// A signed request from one of an identity's own trusted devices, asking
/// this Core's Vault for its file catalog — used over the LAN (a phone is a
/// different machine, so unlike the local dashboard it can't rely on
/// "reached 127.0.0.1" as proof of trust).
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FileListRequest {
    pub protocol_version: u8,
    pub device_id: String,
    pub requested_at_unix: u64,
    pub signature: String,
}

#[derive(Serialize)]
struct FileListProof<'a> {
    protocol_version: u8,
    device_id: &'a str,
    requested_at_unix: u64,
}

impl FileListRequest {
    pub fn verify(&self, device_public_key_base64: &str) -> AppResult<()> {
        if self.protocol_version != 1 {
            return Err("Unsupported vault protocol version".to_string());
        }

        let proof = serde_json::to_vec(&FileListProof {
            protocol_version: self.protocol_version,
            device_id: &self.device_id,
            requested_at_unix: self.requested_at_unix,
        })
        .map_err(|error| format!("Could not serialize vault list proof: {error}"))?;

        verify_signature(&proof, &self.signature, device_public_key_base64)
    }
}

/// A file's sharing level. `Private` (the default) is Vault proper — backup
/// that never leaves this identity's own trusted devices. `Public` marks a
/// file as a Portrait candidate: eligible to be shown on this identity's
/// public profile and, later, to carry a Treasury value block for tips. This
/// is a deliberately minimal seed of that split, not the Portrait feature
/// itself — see [[project-macksie-vision]] for the fuller theory.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    #[default]
    Private,
    Public,
}

impl Visibility {
    fn as_str(self) -> &'static str {
        match self {
            Visibility::Private => "private",
            Visibility::Public => "public",
        }
    }
}

/// A signed request uploading a file's bytes plus their claimed hash — the
/// server independently recomputes the hash of the decoded bytes and
/// rejects a mismatch, so a signed manifest can't be replayed with swapped
/// content.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FileUploadRequest {
    pub protocol_version: u8,
    pub device_id: String,
    pub file_name: String,
    pub content_type: String,
    pub content_hash: String,
    #[serde(default)]
    pub visibility: Visibility,
    pub uploaded_at_unix: u64,
    pub content_base64: String,
    pub signature: String,
}

#[derive(Serialize)]
struct FileUploadProof<'a> {
    protocol_version: u8,
    device_id: &'a str,
    file_name: &'a str,
    content_type: &'a str,
    content_hash: &'a str,
    visibility: &'a str,
    uploaded_at_unix: u64,
}

impl FileUploadRequest {
    pub fn verify(&self, device_public_key_base64: &str) -> AppResult<()> {
        if self.protocol_version != 1 {
            return Err("Unsupported vault protocol version".to_string());
        }

        let proof = serde_json::to_vec(&FileUploadProof {
            protocol_version: self.protocol_version,
            device_id: &self.device_id,
            file_name: &self.file_name,
            content_type: &self.content_type,
            content_hash: &self.content_hash,
            visibility: self.visibility.as_str(),
            uploaded_at_unix: self.uploaded_at_unix,
        })
        .map_err(|error| format!("Could not serialize vault upload proof: {error}"))?;

        verify_signature(&proof, &self.signature, device_public_key_base64)
    }
}

/// A signed request asking to download one file's bytes by ID.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FileDownloadRequest {
    pub protocol_version: u8,
    pub device_id: String,
    pub file_id: String,
    pub requested_at_unix: u64,
    pub signature: String,
}

#[derive(Serialize)]
struct FileDownloadProof<'a> {
    protocol_version: u8,
    device_id: &'a str,
    file_id: &'a str,
    requested_at_unix: u64,
}

impl FileDownloadRequest {
    pub fn verify(&self, device_public_key_base64: &str) -> AppResult<()> {
        if self.protocol_version != 1 {
            return Err("Unsupported vault protocol version".to_string());
        }

        let proof = serde_json::to_vec(&FileDownloadProof {
            protocol_version: self.protocol_version,
            device_id: &self.device_id,
            file_id: &self.file_id,
            requested_at_unix: self.requested_at_unix,
        })
        .map_err(|error| format!("Could not serialize vault download proof: {error}"))?;

        verify_signature(&proof, &self.signature, device_public_key_base64)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct FileDownloadResponse {
    pub file_name: String,
    pub content_type: String,
    pub size_bytes: u64,
    pub content_base64: String,
}

fn verify_signature(
    proof: &[u8],
    signature_base64: &str,
    public_key_base64: &str,
) -> AppResult<()> {
    let public_key_data = STANDARD
        .decode(public_key_base64)
        .map_err(|error| format!("Invalid device public key encoding: {error}"))?;

    let public_key_bytes: [u8; 32] = public_key_data
        .try_into()
        .map_err(|_| "Device public key must contain 32 bytes".to_string())?;

    let verifying_key = VerifyingKey::from_bytes(&public_key_bytes)
        .map_err(|error| format!("Invalid device Ed25519 key: {error}"))?;

    let signature_data = STANDARD
        .decode(signature_base64)
        .map_err(|error| format!("Invalid signature encoding: {error}"))?;

    let signature = Signature::from_slice(&signature_data)
        .map_err(|error| format!("Invalid signature: {error}"))?;

    verifying_key
        .verify_strict(proof, &signature)
        .map_err(|_| "Vault request signature verification failed".to_string())
}

/// Metadata for one file kept in this identity's Vault. The actual bytes live
/// in a separate file on disk, named after `file_id`, under this store's
/// `files_dir` — this struct is just the catalog entry.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StoredFile {
    pub file_id: String,
    pub file_name: String,
    pub content_type: String,
    /// Size of the original plaintext bytes (not the on-disk ciphertext).
    pub size_bytes: u64,
    pub content_hash: String,
    #[serde(default)]
    pub visibility: Visibility,
    pub uploaded_by_device_id: String,
    pub uploaded_at_unix: u64,
    /// `true` when the on-disk bytes are AES-256-GCM ciphertext.
    #[serde(default)]
    pub is_encrypted: bool,
    /// Algorithm identifier when encrypted (e.g. `"aes-256-gcm-v1"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encryption_algorithm: Option<String>,
    /// `true` when the file is marked for the Manor wall display in
    /// the killer demo's Beat 5 (photos on the walls). Defaults to
    /// `false` so existing files are unaffected.
    #[serde(default)]
    pub gallery_worthy: bool,
}

#[derive(Default, Deserialize, Serialize)]
struct FileIndex {
    files: Vec<StoredFile>,
}

pub struct FileStore {
    index_path: PathBuf,
    files_dir: PathBuf,
    index: Mutex<Vec<StoredFile>>,
    seen_requests: Mutex<HashMap<String, u64>>,
    /// Optional vault key index for per-object encryption. When `Some`,
    /// private objects are encrypted on save and decrypted on read.
    /// When `None`, the legacy plaintext behavior is preserved. Behind
    /// a lock so a running store can gain its index after construction
    /// (the test harness builds the store before the index exists).
    key_index: std::sync::RwLock<Option<std::sync::Arc<crate::vault_key_index::VaultKeyIndex>>>,
}

pub fn load_file_store(base_dir: Option<&Path>) -> AppResult<FileStore> {
    let dir = state_dir(base_dir)?;

    FileStore::load_from_paths(dir.join("vault_index.json"), dir.join("vault_files"))
}

impl FileStore {
    pub fn load_from_paths(index_path: PathBuf, files_dir: PathBuf) -> AppResult<Self> {
        let files = load_index(&index_path)?;

        Ok(Self {
            index_path,
            files_dir,
            index: Mutex::new(files),
            seen_requests: Mutex::new(HashMap::new()),
            key_index: std::sync::RwLock::new(None),
        })
    }

    /// Attaches a vault key index for per-object encryption. Private
    /// objects saved after this call will be encrypted; reads will
    /// transparently decrypt. Public objects remain unencrypted.
    pub fn set_key_index(&self, key_index: std::sync::Arc<crate::vault_key_index::VaultKeyIndex>) {
        if let Ok(mut guard) = self.key_index.write() {
            *guard = Some(key_index);
        }
    }

    /// Returns whether this FileStore has encryption enabled.
    pub fn has_key_index(&self) -> bool {
        self.attached_key_index().is_some()
    }

    /// The attached vault key index, when one is set.
    fn attached_key_index(&self) -> Option<std::sync::Arc<crate::vault_key_index::VaultKeyIndex>> {
        self.key_index.read().ok().and_then(|guard| guard.clone())
    }

    /// Accept a signed LAN request exactly once and only near its signed time.
    ///
    /// Signatures prove who made a request, but without this check a captured
    /// download request could be replayed indefinitely. The short time window
    /// tolerates ordinary device clock drift; the in-memory signature cache
    /// rejects replays inside that window. Restarting Core clears the cache,
    /// but the freshness window still bounds any replay opportunity.
    pub fn accept_signed_request(&self, signature: &str, signed_at_unix: u64) -> AppResult<()> {
        let now = now_unix()?;
        if now.abs_diff(signed_at_unix) > REQUEST_FRESHNESS_SECONDS {
            return Err("Vault request timestamp is outside the allowed window".to_string());
        }

        let mut seen = self
            .seen_requests
            .lock()
            .map_err(|_| "Vault replay cache lock failed".to_string())?;
        seen.retain(|_, timestamp| now.abs_diff(*timestamp) <= REQUEST_FRESHNESS_SECONDS);

        if seen.contains_key(signature) {
            return Err("Vault request has already been used".to_string());
        }
        seen.insert(signature.to_string(), signed_at_unix);
        Ok(())
    }

    pub fn list(&self) -> AppResult<Vec<StoredFile>> {
        let index = self
            .index
            .lock()
            .map_err(|_| "Vault index lock failed".to_string())?;

        Ok(index.clone())
    }

    /// Stores a new file's bytes plus its catalog entry. `content_hash` is a
    /// hex-encoded BLAKE3 digest of `bytes`, verified against the caller's
    /// claimed hash when one is supplied (the signed remote-upload path) —
    /// callers acting locally on their own behalf can pass `None`.
    pub fn save(
        &self,
        file_name: String,
        content_type: String,
        bytes: &[u8],
        claimed_hash: Option<&str>,
        visibility: Visibility,
        uploaded_by_device_id: String,
    ) -> AppResult<StoredFile> {
        if file_name.trim().is_empty() {
            return Err("file_name must not be empty".to_string());
        }

        if bytes.is_empty() {
            return Err("File contents must not be empty".to_string());
        }

        if bytes.len() > MAX_FILE_BYTES {
            return Err("File exceeds the 50 MiB Vault limit".to_string());
        }

        // Type sniffing (run #9, lane E): the name and the
        // claimed content type are claims; the bytes must prove
        // the kind before anything rests in the Vault. A renamed
        // executable or script claiming to be a picture, and a
        // truncated or corrupt header, are refused here — the
        // shared check lives with the library's strip parsers it
        // reuses (`crate::library::verify_upload_bytes`).
        crate::library::verify_upload_bytes(&file_name, Some(&content_type), bytes)?;

        // SHA-256, not BLAKE3 (used elsewhere in this crate) — this hash is
        // also computed independently by Android clients via the platform's
        // built-in MessageDigest to verify a signed upload's claimed hash,
        // and Android has no built-in BLAKE3.
        let content_hash = hex_encode(&Sha256::digest(bytes));

        if let Some(claimed) = claimed_hash
            && claimed != content_hash
        {
            return Err("Uploaded content does not match the signed hash".to_string());
        }

        let file_id = Uuid::new_v4().to_string();

        fs::create_dir_all(&self.files_dir)
            .map_err(|error| format!("Could not create {}: {error}", self.files_dir.display()))?;

        let content_path = self.files_dir.join(&file_id);

        // Encrypt private objects when a key index is available.
        // Public objects (Portrait candidates) remain unencrypted.
        let should_encrypt =
            visibility == Visibility::Private && self.attached_key_index().is_some();
        let (disk_bytes, is_encrypted, encryption_algorithm) = if should_encrypt {
            let key_index = self.attached_key_index().unwrap();
            let cek = crate::vault_crypto::ContentEncryptionKey::generate();
            let aad = crate::vault_crypto::build_associated_data(
                &file_id,
                visibility.as_str(),
                &content_hash,
            );
            let ciphertext = crate::vault_crypto::encrypt_object(&cek, bytes, &aad)
                .map_err(|e| format!("Vault encryption failed: {e}"))?;

            key_index
                .store_vmk_wrapped_cek(&file_id, &cek)
                .map_err(|e| format!("Could not store vault key: {e}"))?;

            (ciphertext, true, Some("aes-256-gcm-v1".to_string()))
        } else {
            (bytes.to_vec(), false, None)
        };

        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&content_path)
            .map_err(|error| format!("Could not create {}: {error}", content_path.display()))?;

        file.write_all(&disk_bytes)
            .map_err(|error| format!("Could not write {}: {error}", content_path.display()))?;

        let stored = StoredFile {
            file_id,
            file_name,
            content_type,
            size_bytes: bytes.len() as u64,
            content_hash,
            visibility,
            uploaded_by_device_id,
            uploaded_at_unix: now_unix()?,
            is_encrypted,
            encryption_algorithm,
            gallery_worthy: false,
        };

        let mut index = self
            .index
            .lock()
            .map_err(|_| "Vault index lock failed".to_string())?;

        index.push(stored.clone());
        save_index(&self.index_path, &index)?;

        Ok(stored)
    }

    /// Like `save()`, but also sets the `gallery_worthy` flag on the
    /// stored file. Used by the Bridge vault/save route when a game
    /// client marks an upload as destined for the Manor wall display.
    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    pub fn save_gallery(
        &self,
        file_name: String,
        content_type: String,
        bytes: &[u8],
        claimed_hash: Option<&str>,
        visibility: Visibility,
        uploaded_by_device_id: String,
        gallery_worthy: bool,
    ) -> AppResult<StoredFile> {
        let mut stored = self.save(
            file_name,
            content_type,
            bytes,
            claimed_hash,
            visibility,
            uploaded_by_device_id,
        )?;

        if gallery_worthy {
            stored.gallery_worthy = true;

            let mut index = self
                .index
                .lock()
                .map_err(|_| "Vault index lock failed".to_string())?;

            if let Some(entry) = index.iter_mut().find(|f| f.file_id == stored.file_id) {
                entry.gallery_worthy = true;
            }
            save_index(&self.index_path, &index)?;
        }

        Ok(stored)
    }

    /// Returns only files where `gallery_worthy == true` — used by the
    /// Manor wall display (killer demo Beat 5) to filter photos.
    pub fn list_gallery_worthy(&self) -> AppResult<Vec<StoredFile>> {
        let index = self
            .index
            .lock()
            .map_err(|_| "Vault index lock failed".to_string())?;

        Ok(index.iter().filter(|f| f.gallery_worthy).cloned().collect())
    }

    /// One-time migration: encrypts every private plaintext object on
    /// disk. Resumable — files already encrypted (`is_encrypted = true`)
    /// are skipped. Public objects are left unencrypted. The migration
    /// retains a per-file atomicity guarantee: each file is either fully
    /// migrated or fully untouched.
    ///
    /// Returns the number of files migrated.
    pub fn migrate_to_encrypted(&self) -> AppResult<usize> {
        let key_index = self
            .attached_key_index()
            .ok_or_else(|| "Cannot migrate: no vault key index attached".to_string())?;

        let to_migrate: Vec<StoredFile> = {
            let index = self
                .index
                .lock()
                .map_err(|_| "Vault index lock failed".to_string())?;
            index
                .iter()
                .filter(|f| !f.is_encrypted && f.visibility == Visibility::Private)
                .cloned()
                .collect()
        };

        let mut migrated = 0usize;

        for metadata in &to_migrate {
            let content_path = self.files_dir.join(&metadata.file_id);

            // Read the current on-disk bytes (plaintext).
            let plaintext = crate::state_seal::read(&content_path).map_err(|e| {
                format!("Migration: could not read {}: {e}", content_path.display())
            })?;

            // Skip if the file is already encrypted on disk (resumption
            // from a prior partial migration).
            if crate::vault_crypto::is_encrypted_object(&plaintext) {
                // Update the index entry to reflect encryption.
                let mut index = self
                    .index
                    .lock()
                    .map_err(|_| "Vault index lock failed".to_string())?;
                if let Some(entry) = index.iter_mut().find(|f| f.file_id == metadata.file_id) {
                    entry.is_encrypted = true;
                    entry.encryption_algorithm = Some("aes-256-gcm-v1".to_string());
                }
                save_index(&self.index_path, &index)?;
                migrated += 1;
                continue;
            }

            // Generate a CEK and encrypt.
            let cek = crate::vault_crypto::ContentEncryptionKey::generate();
            let aad = crate::vault_crypto::build_associated_data(
                &metadata.file_id,
                metadata.visibility.as_str(),
                &metadata.content_hash,
            );
            let ciphertext =
                crate::vault_crypto::encrypt_object(&cek, &plaintext, &aad).map_err(|e| {
                    format!("Migration: encryption failed for {}: {e}", metadata.file_id)
                })?;

            // Write ciphertext atomically: write to .tmp, fsync, rename.
            let temporary = content_path.with_extension("tmp");
            {
                let mut tmp = OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(true)
                    .mode(0o600)
                    .open(&temporary)
                    .map_err(|e| format!("Migration: could not create temp file: {e}"))?;
                tmp.write_all(&ciphertext)
                    .and_then(|_| tmp.sync_all())
                    .map_err(|e| format!("Migration: could not write temp file: {e}"))?;
            }
            fs::rename(&temporary, &content_path).map_err(|e| {
                format!(
                    "Migration: could not replace {}: {e}",
                    content_path.display()
                )
            })?;

            // Store the VMK-wrapped CEK.
            key_index
                .store_vmk_wrapped_cek(&metadata.file_id, &cek)
                .map_err(|e| {
                    format!(
                        "Migration: could not store key for {}: {e}",
                        metadata.file_id
                    )
                })?;

            // Update the index entry.
            {
                let mut index = self
                    .index
                    .lock()
                    .map_err(|_| "Vault index lock failed".to_string())?;
                if let Some(entry) = index.iter_mut().find(|f| f.file_id == metadata.file_id) {
                    entry.is_encrypted = true;
                    entry.encryption_algorithm = Some("aes-256-gcm-v1".to_string());
                }
                save_index(&self.index_path, &index)?;
            }

            migrated += 1;
        }

        Ok(migrated)
    }

    pub fn read(&self, file_id: &str) -> AppResult<(StoredFile, Vec<u8>)> {
        let metadata = {
            let index = self
                .index
                .lock()
                .map_err(|_| "Vault index lock failed".to_string())?;

            index
                .iter()
                .find(|file| file.file_id == file_id)
                .cloned()
                .ok_or_else(|| "Unknown file".to_string())?
        };

        let content_path = self.files_dir.join(&metadata.file_id);

        let disk_bytes = crate::state_seal::read(&content_path)
            .map_err(|error| format!("Could not read {}: {error}", content_path.display()))?;

        // Transparently decrypt if the object is encrypted and we have
        // the key index. Falls back to returning raw bytes for legacy
        // plaintext objects (pre-migration) or when no key index is set.
        let bytes = if metadata.is_encrypted {
            if let Some(key_index) = self.attached_key_index() {
                let cek = key_index
                    .unwrap_cek_with_vmk(file_id)
                    .map_err(|e| format!("Could not unwrap vault key: {e}"))?;
                let aad = crate::vault_crypto::build_associated_data(
                    file_id,
                    metadata.visibility.as_str(),
                    &metadata.content_hash,
                );
                crate::vault_crypto::decrypt_object(&cek, &disk_bytes, &aad)
                    .map_err(|e| format!("Vault decryption failed: {e}"))?
            } else {
                return Err("File is encrypted but no vault key index is available".to_string());
            }
        } else {
            disk_bytes
        };

        Ok((metadata, bytes))
    }
}

impl FileStore {
    /// Shares one private, encrypted Vault item with a named
    /// member: the item's content key is unwrapped with the VMK
    /// (the owner's side) and re-wrapped for the recipient
    /// member's exchange key, and the wrap — the share record —
    /// is stored in the key index under `grant_id`. The item
    /// itself does not move and its visibility does not change.
    ///
    /// `sender_exchange_private` is this Core's device exchange
    /// private key: the wrap is made from this device, so the
    /// recipient opens it against this device's exchange public
    /// key. Plain refusals name the reason; a missing item is
    /// the store's ordinary "Unknown file".
    pub fn share_with_member(
        &self,
        file_id: &str,
        recipient_member: &str,
        recipient_device_id: &str,
        sender_exchange_private: &[u8; 32],
        grant_id: &str,
        issued_at_unix: u64,
    ) -> AppResult<(StoredFile, crate::vault_key_index::RecipientWrappedCek)> {
        let metadata = {
            let index = self
                .index
                .lock()
                .map_err(|_| "Vault index lock failed".to_string())?;
            index
                .iter()
                .find(|file| file.file_id == file_id)
                .cloned()
                .ok_or_else(|| "Unknown file".to_string())?
        };

        if metadata.visibility != Visibility::Private {
            return Err(
                "Only private vault items can be shared — this item is public.".to_string(),
            );
        }
        let key_index = self.attached_key_index().ok_or_else(|| {
            "This vault has no encryption keys, so it cannot share items.".to_string()
        })?;
        if !metadata.is_encrypted {
            return Err("This item is not encrypted, so it cannot be shared yet.".to_string());
        }

        let cek = key_index
            .unwrap_cek_with_vmk(file_id)
            .map_err(|e| format!("Could not unwrap vault key: {e}"))?;
        let (_recipient_private, recipient_public) =
            key_index.member_exchange_keypair(recipient_member)?;
        key_index.store_recipient_wrapped_cek(
            file_id,
            &cek,
            recipient_member,
            recipient_device_id,
            &recipient_public,
            sender_exchange_private,
            grant_id,
            issued_at_unix,
        )?;

        let wrap = key_index
            .recipient_wraps()
            .into_iter()
            .find(|wrap| wrap.grant_id == grant_id)
            .ok_or_else(|| "The share was stored but could not be read back.".to_string())?;
        Ok((metadata, wrap))
    }

    /// Opens one item shared with `recipient_member`, decrypting
    /// it with the CEK from that member's own recipient wrap.
    /// Every failure — no such item, no wrap for this member, no
    /// key — is the same "Unknown file", so this road cannot be
    /// used to probe for items the caller was not given.
    pub fn read_shared_with_member(
        &self,
        file_id: &str,
        recipient_member: &str,
        sender_exchange_public: &[u8; 32],
    ) -> AppResult<(StoredFile, Vec<u8>)> {
        let unknown = || "Unknown file".to_string();

        let metadata = {
            let index = self.index.lock().map_err(|_| unknown())?;
            index
                .iter()
                .find(|file| file.file_id == file_id)
                .cloned()
                .ok_or_else(unknown)?
        };

        let key_index = self.attached_key_index().ok_or_else(unknown)?;
        let recipient_private = key_index
            .member_exchange_private(recipient_member)
            .ok_or_else(unknown)?;
        let cek = key_index
            .unwrap_recipient_cek(file_id, &recipient_private, sender_exchange_public)
            .map_err(|_| unknown())?;

        let content_path = self.files_dir.join(&metadata.file_id);
        let disk_bytes = crate::state_seal::read(&content_path).map_err(|_| unknown())?;
        let aad = crate::vault_crypto::build_associated_data(
            file_id,
            metadata.visibility.as_str(),
            &metadata.content_hash,
        );
        let bytes =
            crate::vault_crypto::decrypt_object(&cek, &disk_bytes, &aad).map_err(|_| unknown())?;

        Ok((metadata, bytes))
    }

    /// The live shares on one item (empty when the item has
    /// none, or when no key index is attached).
    pub fn shares_for_file(
        &self,
        file_id: &str,
    ) -> Vec<crate::vault_key_index::RecipientWrappedCek> {
        match self.attached_key_index() {
            Some(key_index) => key_index
                .recipient_wraps()
                .into_iter()
                .filter(|wrap| wrap.file_id == file_id)
                .collect(),
            None => Vec::new(),
        }
    }

    /// The live shares granted to one member.
    pub fn shares_for_member(
        &self,
        member: &str,
    ) -> Vec<crate::vault_key_index::RecipientWrappedCek> {
        match self.attached_key_index() {
            Some(key_index) => key_index
                .recipient_wraps()
                .into_iter()
                .filter(|wrap| wrap.recipient_identity == member)
                .collect(),
            None => Vec::new(),
        }
    }

    /// Takes one share back by removing its recipient wrap.
    /// Returns whether a live share with that id existed on
    /// that file; other shares on the same item stand.
    pub fn revoke_share(&self, file_id: &str, grant_id: &str) -> AppResult<bool> {
        let Some(key_index) = self.attached_key_index() else {
            return Ok(false);
        };
        let exists = key_index
            .recipient_wraps()
            .iter()
            .any(|wrap| wrap.grant_id == grant_id && wrap.file_id == file_id);
        if !exists {
            return Ok(false);
        }
        key_index.remove_recipient_cek_for_grant(grant_id)?;
        Ok(true)
    }
}

fn load_index(path: &Path) -> AppResult<Vec<StoredFile>> {
    if !path.exists() {
        return Ok(Vec::new());
    }

    let text = crate::state_seal::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;

    let index: FileIndex = serde_json::from_str(&text)
        .map_err(|error| format!("Invalid vault index {}: {error}", path.display()))?;

    Ok(index.files)
}

fn save_index(path: &Path, files: &[StoredFile]) -> AppResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid vault index path: {}", path.display()))?;

    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

    let text = serde_json::to_string_pretty(&FileIndex {
        files: files.to_vec(),
    })
    .map_err(|error| format!("Could not serialize vault index: {error}"))?;

    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| format!("Could not open {}: {error}", path.display()))?;

    file.write_all(&crate::state_seal::seal_for(
        path,
        format!("{text}\n").as_bytes(),
    )?)
    .map_err(|error| format!("Could not write {}: {error}", path.display()))?;

    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("Could not secure {}: {error}", path.display()))
}

fn now_unix() -> AppResult<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|error| format!("System clock is invalid: {error}"))
}

/// Decodes base64 file content from an API request, used by both the local
/// unsigned upload handler and the signed remote one.
pub fn decode_base64(content_base64: &str) -> AppResult<Vec<u8>> {
    STANDARD
        .decode(content_base64)
        .map_err(|error| format!("Invalid base64 file content: {error}"))
}

pub fn encode_base64(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn test_store() -> (tempfile::TempDir, FileStore) {
        let directory = tempdir().expect("temporary directory");
        let store = FileStore::load_from_paths(
            directory.path().join("vault_index.json"),
            directory.path().join("vault_files"),
        )
        .expect("file store");

        (directory, store)
    }

    /// The smallest honest JPEG: SOI, a JFIF APP0, then SOS +
    /// scan bytes + EOI — the shape the library's strip parser
    /// accepts (run #9: the Vault now sniffs, so test fixtures
    /// claiming to be pictures must be pictures).
    fn honest_jpeg() -> Vec<u8> {
        vec![
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x07, b'J', b'F', b'I', b'F', 0x00, 0xFF, 0xDA, 0x00,
            0x08, 1, 2, 3, 0xFF, 0x00, 9, 0xFF, 0xD9,
        ]
    }

    /// The smallest honest PNG: signature, an IHDR chunk, IEND.
    fn honest_png() -> Vec<u8> {
        let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
        let chunk = |png: &mut Vec<u8>, kind: &[u8; 4], payload: &[u8]| {
            png.extend_from_slice(&(payload.len() as u32).to_be_bytes());
            png.extend_from_slice(kind);
            png.extend_from_slice(payload);
            png.extend_from_slice(&[0, 0, 0, 0]);
        };
        chunk(&mut png, b"IHDR", &[0u8; 13]);
        chunk(&mut png, b"IEND", &[]);
        png
    }

    #[test]
    fn saves_and_lists_a_file() {
        let (_directory, store) = test_store();

        let stored = store
            .save(
                "notes.txt".to_string(),
                "text/plain".to_string(),
                b"hello vault",
                None,
                Visibility::Private,
                "desktop".to_string(),
            )
            .expect("save file");

        assert_eq!(stored.file_name, "notes.txt");
        assert_eq!(stored.size_bytes, 11);

        let listed = store.list().expect("list files");
        assert_eq!(listed, vec![stored]);
    }

    #[test]
    fn read_returns_original_bytes() {
        let (_directory, store) = test_store();

        let stored = store
            .save(
                "photo.jpg".to_string(),
                "image/jpeg".to_string(),
                &honest_jpeg(),
                None,
                Visibility::Private,
                "desktop".to_string(),
            )
            .expect("save file");

        let (metadata, bytes) = store.read(&stored.file_id).expect("read file");

        assert_eq!(metadata, stored);
        assert_eq!(bytes, honest_jpeg());
    }

    #[test]
    fn rejects_content_not_matching_claimed_hash() {
        let (_directory, store) = test_store();

        let error = store
            .save(
                "notes.txt".to_string(),
                "text/plain".to_string(),
                b"hello vault",
                Some("0000000000000000000000000000000000000000000000000000000000000000"),
                Visibility::Private,
                "phone".to_string(),
            )
            .expect_err("mismatched hash must fail");

        assert!(error.contains("does not match"));
    }

    // ----- run #9, lane E: Vault type sniffing -----

    #[test]
    fn sniffing_refuses_a_renamed_executable_or_script_claiming_to_be_a_picture() {
        let (_directory, store) = test_store();
        // A Windows executable wearing a .jpg name.
        let mut exe = b"MZ".to_vec();
        exe.extend_from_slice(&[0x90; 64]);
        let error = store
            .save(
                "photo.jpg".to_string(),
                "image/jpeg".to_string(),
                &exe,
                None,
                Visibility::Private,
                "desktop".to_string(),
            )
            .expect_err("an executable is not a jpeg");
        assert!(error.contains("not the kind of file"), "{error}");
        // A shell script wearing a .png name.
        let error = store
            .save(
                "shot.png".to_string(),
                "image/png".to_string(),
                b"#!/bin/sh\nrm -rf /\n",
                None,
                Visibility::Private,
                "desktop".to_string(),
            )
            .expect_err("a script is not a png");
        assert!(error.contains("not the kind of file"), "{error}");
        // An ELF binary claiming to be a PDF.
        let mut elf = vec![0x7F, b'E', b'L', b'F'];
        elf.extend_from_slice(&[0; 32]);
        assert!(
            store
                .save(
                    "doc.pdf".to_string(),
                    "application/pdf".to_string(),
                    &elf,
                    None,
                    Visibility::Private,
                    "desktop".to_string(),
                )
                .is_err()
        );
        // Nothing rested from any of the refusals.
        assert!(store.list().expect("list").is_empty());
    }

    #[test]
    fn sniffing_accepts_honest_files_of_each_accepted_kind() {
        let (_directory, store) = test_store();
        let mut mp3 = b"ID3".to_vec();
        mp3.extend_from_slice(&[0; 32]);
        let mut wav = b"RIFF".to_vec();
        wav.extend_from_slice(&[36, 0, 0, 0]);
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&[0; 16]);
        let mut zip = b"PK\x03\x04".to_vec();
        zip.extend_from_slice(&[0; 32]);
        let cases: Vec<(String, String, Vec<u8>)> = vec![
            ("a.jpg".into(), "image/jpeg".into(), honest_jpeg()),
            ("a.png".into(), "image/png".into(), honest_png()),
            (
                "a.gif".into(),
                "image/gif".into(),
                b"GIF89a\x01\x00\x01\x00\x00\x00\x00".to_vec(),
            ),
            (
                "a.pdf".into(),
                "application/pdf".into(),
                b"%PDF-1.4\nbody".to_vec(),
            ),
            ("a.mp3".into(), "audio/mpeg".into(), mp3),
            (
                "a.ogg".into(),
                "audio/ogg".into(),
                b"OggS\x00\x02fake-opus".to_vec(),
            ),
            ("a.wav".into(), "audio/wav".into(), wav),
            (
                "a.flac".into(),
                "audio/flac".into(),
                b"fLaC\x00\x00\x00\x22".to_vec(),
            ),
            ("a.zip".into(), "application/zip".into(), zip),
            ("a.txt".into(), "text/plain".into(), b"plain words".to_vec()),
            // An honest generic claim: a .bin may be anything,
            // even a program kept on purpose.
            (
                "tool.bin".into(),
                "application/octet-stream".into(),
                b"MZ\x90\x00kept on purpose".to_vec(),
            ),
        ];
        for (name, content_type, bytes) in &cases {
            store
                .save(
                    name.clone(),
                    content_type.clone(),
                    bytes,
                    None,
                    Visibility::Private,
                    "desktop".to_string(),
                )
                .unwrap_or_else(|error| panic!("{name} must pass the sniff: {error}"));
        }
        assert_eq!(store.list().expect("list").len(), cases.len());
    }

    #[test]
    fn sniffing_refuses_truncated_and_corrupt_headers_without_crashing() {
        let (_directory, store) = test_store();
        for (name, content_type, bytes) in [
            ("a.jpg", "image/jpeg", &[0xFF, 0xD8, 0xFF][..]),
            ("a.png", "image/png", &[137, 80, 78, 71][..]),
            ("a.mp4", "video/mp4", &b"\x00\x00\x00\x18ftyp"[..]),
            ("a.flac", "audio/flac", &b"fLa"[..]),
            ("a.zip", "application/zip", &b"PK"[..]),
        ] {
            assert!(
                store
                    .save(
                        name.to_string(),
                        content_type.to_string(),
                        bytes,
                        None,
                        Visibility::Private,
                        "desktop".to_string(),
                    )
                    .is_err(),
                "{name} with a truncated header must be refused"
            );
        }
        assert!(store.list().expect("list").is_empty());
    }

    #[test]
    fn sniffing_refuses_when_name_and_claimed_type_disagree() {
        let (_directory, store) = test_store();
        let error = store
            .save(
                "photo.png".to_string(),
                "image/jpeg".to_string(),
                &honest_jpeg(),
                None,
                Visibility::Private,
                "desktop".to_string(),
            )
            .expect_err("name and type name different kinds");
        assert!(error.contains("different kinds of file"), "{error}");
    }

    #[test]
    fn sniffing_confirms_an_ogv_really_is_ogg() {
        let (_directory, store) = test_store();
        store
            .save(
                "clip.ogv".to_string(),
                "video/ogg".to_string(),
                b"OggS\x00\x02fake-theora",
                None,
                Visibility::Private,
                "desktop".to_string(),
            )
            .expect("real ogg passes");
        assert!(
            store
                .save(
                    "clip2.ogv".to_string(),
                    "video/ogg".to_string(),
                    b"not ogg at all, honestly",
                    None,
                    Visibility::Private,
                    "desktop".to_string(),
                )
                .is_err()
        );
    }

    #[test]
    fn persists_across_reload() {
        let directory = tempdir().expect("temporary directory");
        let index_path = directory.path().join("vault_index.json");
        let files_dir = directory.path().join("vault_files");

        let stored = FileStore::load_from_paths(index_path.clone(), files_dir.clone())
            .expect("file store")
            .save(
                "notes.txt".to_string(),
                "text/plain".to_string(),
                b"hello vault",
                None,
                Visibility::Private,
                "desktop".to_string(),
            )
            .expect("save file");

        let reloaded = FileStore::load_from_paths(index_path, files_dir)
            .expect("reload file store")
            .list()
            .expect("list files");

        assert_eq!(reloaded, vec![stored]);
    }

    /// Lane Reconcile1 (2026-12-22): on a sealed house vault_index.json
    /// rests sealed, so it is not UTF-8 text (a reader without state_seal
    /// fails with "stream did not contain valid UTF-8", which is how the
    /// canonical binary failed on megadesk); this tree's reader opens it.
    #[test]
    fn a_sealed_vault_index_round_trips_through_the_reader() {
        let directory = tempdir().expect("temporary directory");
        crate::state_seal::register(directory.path(), &[11u8; 32]);
        let index_path = directory.path().join("vault_index.json");
        let files_dir = directory.path().join("vault_files");

        let stored = FileStore::load_from_paths(index_path.clone(), files_dir.clone())
            .expect("file store")
            .save(
                "film-notes.txt".to_string(),
                "text/plain".to_string(),
                b"notes for the film night",
                None,
                Visibility::Private,
                "desktop".to_string(),
            )
            .expect("save file");

        let on_disk = std::fs::read(&index_path).expect("index on disk");
        assert!(
            crate::state_seal::is_sealed(&on_disk),
            "the index rests sealed"
        );
        let plain_read = std::fs::read_to_string(&index_path).expect_err("not UTF-8 text");
        assert!(
            plain_read.to_string().contains("valid UTF-8"),
            "{plain_read}"
        );
        assert!(
            !on_disk.windows(14).any(|w| w == b"film-notes.txt"),
            "no file name in the clear"
        );

        let reloaded = FileStore::load_from_paths(index_path.clone(), files_dir.clone())
            .expect("reload sealed index");
        assert_eq!(reloaded.list().expect("list"), vec![stored.clone()]);
        let (_, bytes) = reloaded.read(&stored.file_id).expect("read file");
        assert_eq!(bytes, b"notes for the film night".to_vec());

        // Without the device key opened, the sealed index is refused in words.
        crate::state_seal::unregister(directory.path());
        let error = FileStore::load_from_paths(index_path, files_dir)
            .err()
            .expect("refused without the key");
        assert!(error.contains("sealed"), "{error}");
    }

    #[test]
    fn unknown_file_id_returns_error() {
        let (_directory, store) = test_store();

        let error = store.read("nope").expect_err("unknown file must fail");
        assert!(error.contains("Unknown file"));
    }

    #[test]
    fn rejects_stale_and_replayed_signed_requests() {
        let (_directory, store) = test_store();
        let now = now_unix().expect("current time");

        store
            .accept_signed_request("fresh-signature", now)
            .expect("fresh request");

        let replay = store
            .accept_signed_request("fresh-signature", now)
            .expect_err("replay must fail");
        assert!(replay.contains("already been used"));

        let stale = store
            .accept_signed_request("old-signature", now - REQUEST_FRESHNESS_SECONDS - 1)
            .expect_err("stale request must fail");
        assert!(stale.contains("outside the allowed window"));
    }

    fn generate_key() -> ed25519_dalek::SigningKey {
        use getrandom::{SysRng, rand_core::UnwrapErr};
        let mut random = UnwrapErr(SysRng);
        ed25519_dalek::SigningKey::generate(&mut random)
    }

    #[test]
    fn signed_list_request_verifies_against_matching_key() {
        use ed25519_dalek::Signer;

        let key = generate_key();
        let public_key = STANDARD.encode(key.verifying_key().to_bytes());

        let mut request = FileListRequest {
            protocol_version: 1,
            device_id: "phone".to_string(),
            requested_at_unix: 1,
            signature: String::new(),
        };

        let proof = serde_json::to_vec(&FileListProof {
            protocol_version: request.protocol_version,
            device_id: &request.device_id,
            requested_at_unix: request.requested_at_unix,
        })
        .expect("serialize proof");

        let signature: Signature = key.sign(&proof);
        request.signature = STANDARD.encode(signature.to_bytes());

        request
            .verify(&public_key)
            .expect("valid signature must verify");
    }

    #[test]
    fn signed_upload_request_rejects_tampering() {
        use ed25519_dalek::Signer;

        let key = generate_key();
        let public_key = STANDARD.encode(key.verifying_key().to_bytes());

        let mut request = FileUploadRequest {
            protocol_version: 1,
            device_id: "phone".to_string(),
            file_name: "notes.txt".to_string(),
            content_type: "text/plain".to_string(),
            content_hash: "abc123".to_string(),
            visibility: Visibility::Private,
            uploaded_at_unix: 1,
            content_base64: STANDARD.encode(b"hello"),
            signature: String::new(),
        };

        let proof = serde_json::to_vec(&FileUploadProof {
            protocol_version: request.protocol_version,
            device_id: &request.device_id,
            file_name: &request.file_name,
            content_type: &request.content_type,
            content_hash: &request.content_hash,
            visibility: request.visibility.as_str(),
            uploaded_at_unix: request.uploaded_at_unix,
        })
        .expect("serialize proof");

        let signature: Signature = key.sign(&proof);
        request.signature = STANDARD.encode(signature.to_bytes());
        request.content_hash = "tampered".to_string();

        let error = request
            .verify(&public_key)
            .expect_err("tampered request must fail");

        assert!(error.contains("signature verification failed"));
    }

    // -------------------------------------------------------------------
    // H-06: Encryption and permission separation tests
    // -------------------------------------------------------------------

    fn test_store_with_encryption() -> (tempfile::TempDir, FileStore) {
        let directory = tempdir().expect("temporary directory");
        let store = FileStore::load_from_paths(
            directory.path().join("vault_index.json"),
            directory.path().join("vault_files"),
        )
        .expect("file store");

        let key_path = directory.path().join("vault_keys.json");
        let mut key_index = crate::vault_key_index::VaultKeyIndex::load_or_create(key_path)
            .expect("vault key index");
        key_index.set_vmk(crate::vault_crypto::generate_vmk());

        store.set_key_index(std::sync::Arc::new(key_index));
        (directory, store)
    }

    #[test]
    fn encrypted_save_writes_ciphertext_not_plaintext() {
        let (_directory, store) = test_store_with_encryption();

        let plaintext = b"secret vault content";
        let stored = store
            .save(
                "secret.txt".into(),
                "text/plain".into(),
                plaintext,
                None,
                Visibility::Private,
                "desktop".into(),
            )
            .expect("save");

        assert!(stored.is_encrypted);
        assert_eq!(
            stored.encryption_algorithm.as_deref(),
            Some("aes-256-gcm-v1")
        );

        // Read the raw bytes from disk — they must NOT be the plaintext.
        let content_path = store.files_dir.join(&stored.file_id);
        let disk_bytes = crate::state_seal::read(&content_path).expect("read disk");
        assert!(
            crate::vault_crypto::is_encrypted_object(&disk_bytes),
            "on-disk bytes must be encrypted"
        );
        assert_ne!(
            &disk_bytes, plaintext,
            "on-disk bytes must not be plaintext"
        );
    }

    #[test]
    fn encrypted_read_returns_plaintext() {
        let (_directory, store) = test_store_with_encryption();

        let plaintext = b"round-trip through encryption";
        let stored = store
            .save(
                "roundtrip.txt".into(),
                "text/plain".into(),
                plaintext,
                None,
                Visibility::Private,
                "desktop".into(),
            )
            .expect("save");

        let (metadata, bytes) = store.read(&stored.file_id).expect("read");
        assert_eq!(bytes, plaintext);
        assert!(metadata.is_encrypted);
    }

    #[test]
    fn public_objects_remain_unencrypted() {
        let (_directory, store) = test_store_with_encryption();

        let jpeg = honest_jpeg();
        let plaintext = &jpeg[..];
        let stored = store
            .save(
                "avatar.jpg".into(),
                "image/jpeg".into(),
                plaintext,
                None,
                Visibility::Public,
                "desktop".into(),
            )
            .expect("save public");

        assert!(!stored.is_encrypted);
        assert!(stored.encryption_algorithm.is_none());

        let content_path = store.files_dir.join(&stored.file_id);
        let disk_bytes = crate::state_seal::read(&content_path).expect("read disk");
        assert_eq!(disk_bytes, plaintext, "public files stay plaintext on disk");
    }

    #[test]
    fn storage_peer_cannot_decrypt_on_disk_bytes() {
        // A storage peer receives opaque fragments — it never gets the
        // CEK. Prove that reading the on-disk ciphertext without the
        // key index fails.
        let (_directory, store) = test_store_with_encryption();

        let plaintext = b"only the owner can read this";
        let stored = store
            .save(
                "private.txt".into(),
                "text/plain".into(),
                plaintext,
                None,
                Visibility::Private,
                "desktop".into(),
            )
            .expect("save");

        // Read the raw ciphertext from disk (simulating a storage peer).
        let content_path = store.files_dir.join(&stored.file_id);
        let disk_bytes = crate::state_seal::read(&content_path).expect("read disk");

        // Try to decrypt with a random key — must fail.
        let wrong_cek = crate::vault_crypto::ContentEncryptionKey::generate();
        let aad = crate::vault_crypto::build_associated_data(
            &stored.file_id,
            "private",
            &stored.content_hash,
        );
        let err = crate::vault_crypto::decrypt_object(&wrong_cek, &disk_bytes, &aad).unwrap_err();
        assert!(err.contains("tampered or wrong key"));
    }

    #[test]
    fn read_without_key_index_fails_closed() {
        // If a file is encrypted but the key index is not attached,
        // read must fail — never return ciphertext as plaintext.
        let (directory, _encrypted_store) = test_store_with_encryption();

        // Save a file with encryption.
        let plaintext = b"encrypted content";
        let stored = _encrypted_store
            .save(
                "secret.txt".into(),
                "text/plain".into(),
                plaintext,
                None,
                Visibility::Private,
                "desktop".into(),
            )
            .expect("save");

        // Open a new FileStore WITHOUT the key index.
        let no_key_store = FileStore::load_from_paths(
            directory.path().join("vault_index.json"),
            directory.path().join("vault_files"),
        )
        .expect("open without key index");

        let err = no_key_store.read(&stored.file_id).unwrap_err();
        assert!(
            err.contains("no vault key index"),
            "must fail closed, got: {err}"
        );
    }

    #[test]
    fn migration_encrypts_existing_plaintext_files() {
        let directory = tempdir().expect("temporary directory");

        // Create a FileStore WITHOUT encryption and save some files.
        let store = FileStore::load_from_paths(
            directory.path().join("vault_index.json"),
            directory.path().join("vault_files"),
        )
        .expect("file store");

        let private_data = b"pre-existing private file";
        let stored_private = store
            .save(
                "old.txt".into(),
                "text/plain".into(),
                private_data,
                None,
                Visibility::Private,
                "desktop".into(),
            )
            .expect("save private plaintext");

        let public_jpeg = honest_jpeg();
        let public_data = &public_jpeg[..];
        let stored_public = store
            .save(
                "avatar.jpg".into(),
                "image/jpeg".into(),
                public_data,
                None,
                Visibility::Public,
                "desktop".into(),
            )
            .expect("save public plaintext");

        // Attach encryption and run migration.
        let key_path = directory.path().join("vault_keys.json");
        let mut key_index = crate::vault_key_index::VaultKeyIndex::load_or_create(key_path)
            .expect("vault key index");
        key_index.set_vmk(crate::vault_crypto::generate_vmk());
        store.set_key_index(std::sync::Arc::new(key_index));

        let migrated = store.migrate_to_encrypted().expect("migrate");
        assert_eq!(migrated, 1, "only the private file should be migrated");

        // Verify the private file is now encrypted on disk.
        let content_path = store.files_dir.join(&stored_private.file_id);
        let disk_bytes = crate::state_seal::read(&content_path).expect("read migrated file");
        assert!(
            crate::vault_crypto::is_encrypted_object(&disk_bytes),
            "migrated file must be encrypted"
        );

        // Verify we can still read it through the store.
        let (_, bytes) = store.read(&stored_private.file_id).expect("read migrated");
        assert_eq!(bytes, private_data);

        // Verify the public file is still plaintext on disk.
        let public_path = store.files_dir.join(&stored_public.file_id);
        let public_disk = crate::state_seal::read(&public_path).expect("read public file");
        assert_eq!(public_disk, public_data, "public file stays plaintext");
    }

    #[test]
    fn migration_is_idempotent() {
        let (_directory, store) = test_store_with_encryption();

        // Save a file (already encrypted by the save path).
        store
            .save(
                "already.txt".into(),
                "text/plain".into(),
                b"already encrypted",
                None,
                Visibility::Private,
                "desktop".into(),
            )
            .expect("save");

        // Migration should be a no-op — everything is already encrypted.
        let migrated = store.migrate_to_encrypted().expect("migrate");
        assert_eq!(migrated, 0, "already-encrypted files are skipped");
    }

    // -------------------------------------------------------------------
    // P0-6: gallery_worthy filter tests
    // -------------------------------------------------------------------

    #[test]
    fn gallery_worthy_defaults_to_false() {
        let (_directory, store) = test_store();

        let stored = store
            .save(
                "ordinary.txt".into(),
                "text/plain".into(),
                b"not gallery material",
                None,
                Visibility::Private,
                "desktop".into(),
            )
            .expect("save");

        assert!(
            !stored.gallery_worthy,
            "gallery_worthy must default to false"
        );
    }

    #[test]
    fn save_gallery_marks_file_as_gallery_worthy() {
        let (_directory, store) = test_store();

        let stored = store
            .save_gallery(
                "sunset.jpg".into(),
                "image/jpeg".into(),
                &honest_jpeg(),
                None,
                Visibility::Private,
                "desktop".into(),
                true,
            )
            .expect("save_gallery");

        assert!(stored.gallery_worthy, "gallery_worthy must be true");
    }

    #[test]
    fn save_gallery_false_keeps_default() {
        let (_directory, store) = test_store();

        let stored = store
            .save_gallery(
                "notes.txt".into(),
                "text/plain".into(),
                b"just notes",
                None,
                Visibility::Private,
                "desktop".into(),
                false,
            )
            .expect("save_gallery false");

        assert!(!stored.gallery_worthy, "gallery_worthy must stay false");
    }

    #[test]
    fn list_gallery_worthy_returns_only_tagged_files() {
        let (_directory, store) = test_store();

        store
            .save(
                "receipt.pdf".into(),
                "application/pdf".into(),
                b"%PDF-1.4\nboring receipt",
                None,
                Visibility::Private,
                "desktop".into(),
            )
            .expect("save non-gallery");

        let gallery_file = store
            .save_gallery(
                "family.jpg".into(),
                "image/jpeg".into(),
                &honest_jpeg(),
                None,
                Visibility::Private,
                "desktop".into(),
                true,
            )
            .expect("save gallery");

        store
            .save_gallery(
                "notes.txt".into(),
                "text/plain".into(),
                b"not worthy",
                None,
                Visibility::Private,
                "desktop".into(),
                false,
            )
            .expect("save non-gallery via save_gallery");

        let worthy = store.list_gallery_worthy().expect("list gallery");
        assert_eq!(worthy.len(), 1, "only one file should be gallery worthy");
        assert_eq!(worthy[0].file_id, gallery_file.file_id);
        assert_eq!(worthy[0].file_name, "family.jpg");
    }

    #[test]
    fn list_gallery_worthy_empty_when_none_tagged() {
        let (_directory, store) = test_store();

        store
            .save(
                "plain.txt".into(),
                "text/plain".into(),
                b"plain content",
                None,
                Visibility::Private,
                "desktop".into(),
            )
            .expect("save");

        let worthy = store.list_gallery_worthy().expect("list gallery");
        assert!(worthy.is_empty(), "no files should be gallery worthy");
    }

    #[test]
    fn gallery_worthy_persists_across_reload() {
        let directory = tempdir().expect("temporary directory");
        let index_path = directory.path().join("vault_index.json");
        let files_dir = directory.path().join("vault_files");

        let stored = FileStore::load_from_paths(index_path.clone(), files_dir.clone())
            .expect("file store")
            .save_gallery(
                "wall.jpg".into(),
                "image/jpeg".into(),
                &honest_jpeg(),
                None,
                Visibility::Private,
                "desktop".into(),
                true,
            )
            .expect("save gallery");

        let reloaded = FileStore::load_from_paths(index_path, files_dir)
            .expect("reload file store")
            .list_gallery_worthy()
            .expect("list gallery after reload");

        assert_eq!(reloaded.len(), 1);
        assert_eq!(reloaded[0].file_id, stored.file_id);
        assert!(
            reloaded[0].gallery_worthy,
            "gallery_worthy must survive reload"
        );
    }
}
