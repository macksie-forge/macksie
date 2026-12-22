//! Vault key index: manages the vault master key (VMK) and per-object
//! wrapped content-encryption keys (CEKs).
//!
//! The key index is stored at `vault_keys.json` (mode 0600). It maps
//! each encrypted Vault object to its wrapped CEK, and tracks which
//! recipients have been granted access to which objects.
//!
//! See `docs/ENCRYPTED_VAULT_DESIGN.md` §3.2 for the storage format.

use crate::vault_crypto::{
    ContentEncryptionKey, generate_vmk, unwrap_cek, unwrap_cek_with_vmk, wrap_cek_for_recipient,
    wrap_cek_with_vmk,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::PathBuf,
    sync::Mutex,
};

/// A CEK wrapped with the vault master key for recovery.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct VmkWrappedCek {
    pub file_id: String,
    pub wrapped_cek_base64: String,
    pub wrapping_nonce_base64: String,
    pub wrapping_algorithm: String,
}

/// A CEK wrapped for a specific recipient device via X25519 ECDH.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RecipientWrappedCek {
    pub file_id: String,
    pub recipient_identity: String,
    pub recipient_device_id: String,
    pub recipient_exchange_public_key_base64: String,
    pub wrapped_cek_base64: String,
    pub wrapping_nonce_base64: String,
    pub grant_id: String,
    pub issued_at_unix: u64,
}

/// One member's vault exchange key pair, held in this key index
/// (the 0600 `vault_keys.json`, the same keeping as the VMK
/// itself) so a share can be wrapped for that member and opened
/// by them on this Core. The private half never leaves the key
/// index: no route returns it and nothing logs it.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct MemberExchangeKey {
    pub member: String,
    pub exchange_private_key_base64: String,
    pub exchange_public_key_base64: String,
}

/// A recovery shard wrapped for a guardian device.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RecoveryShard {
    pub shard_index: u32,
    pub shard_threshold: u32,
    pub shard_total: u32,
    pub guardian_identity: String,
    pub guardian_device_id: String,
    pub wrapped_shard_base64: String,
    pub wrapping_nonce_base64: String,
    pub issued_at_unix: u64,
}

#[derive(Default, Deserialize, Serialize)]
struct VaultKeyFile {
    protocol_version: u8,
    /// The VMK itself, base64-encoded. Protected by the 0600 file mode
    /// on vault_keys.json. Future: wrap with device exchange key or
    /// platform secret before storing.
    #[serde(default)]
    vmk_base64: String,
    vmk_wrapped_cek: Vec<VmkWrappedCek>,
    recipient_wrapped_ceks: Vec<RecipientWrappedCek>,
    #[serde(default)]
    member_exchange_keys: Vec<MemberExchangeKey>,
    recovery_shards: Vec<RecoveryShard>,
}

/// Manages the vault master key and all wrapped CEKs. Thread-safe
/// via internal Mutex; persists atomically on every mutation.
pub struct VaultKeyIndex {
    path: PathBuf,
    vmk: [u8; 32],
    data: Mutex<VaultKeyFile>,
}

impl VaultKeyIndex {
    /// Loads an existing key index or creates a new one with a fresh VMK.
    pub fn load_or_create(path: PathBuf) -> Result<Self, String> {
        if path.exists() {
            Self::load(path)
        } else {
            Self::create_new(path)
        }
    }

    /// Creates a new key index with a freshly generated VMK.
    fn create_new(path: PathBuf) -> Result<Self, String> {
        let vmk = generate_vmk();
        let data = VaultKeyFile {
            protocol_version: 1,
            vmk_base64: STANDARD.encode(vmk),
            vmk_wrapped_cek: Vec::new(),
            recipient_wrapped_ceks: Vec::new(),
            member_exchange_keys: Vec::new(),
            recovery_shards: Vec::new(),
        };

        let index = Self {
            path,
            vmk,
            data: Mutex::new(data),
        };
        index.persist()?;
        Ok(index)
    }

    /// Loads an existing key index from disk, including the VMK.
    fn load(path: PathBuf) -> Result<Self, String> {
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("Could not secure {}: {e}", path.display()))?;
        let bytes = crate::state_seal::read(&path)
            .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
        let data: VaultKeyFile = serde_json::from_slice(&bytes)
            .map_err(|e| format!("Invalid vault key index {}: {e}", path.display()))?;

        let vmk = if data.vmk_base64.is_empty() {
            [0u8; 32]
        } else {
            let vmk_bytes = STANDARD
                .decode(&data.vmk_base64)
                .map_err(|e| format!("Invalid VMK encoding: {e}"))?;
            if vmk_bytes.len() != 32 {
                return Err(format!("VMK must be 32 bytes, got {}", vmk_bytes.len()));
            }
            let mut vmk = [0u8; 32];
            vmk.copy_from_slice(&vmk_bytes);
            vmk
        };

        Ok(Self {
            path,
            vmk,
            data: Mutex::new(data),
        })
    }

    /// Sets the vault master key. Must be called after loading from
    /// disk, before any wrap/unwrap operations.
    pub fn set_vmk(&mut self, vmk: [u8; 32]) {
        self.vmk = vmk;
    }

    /// Returns a reference to the VMK bytes.
    pub fn vmk(&self) -> &[u8; 32] {
        &self.vmk
    }

    // -----------------------------------------------------------------------
    // CEK management
    // -----------------------------------------------------------------------

    /// Wraps a CEK with the VMK and stores it. Called when a new private
    /// object is created.
    pub fn store_vmk_wrapped_cek(
        &self,
        file_id: &str,
        cek: &ContentEncryptionKey,
    ) -> Result<(), String> {
        let (wrapped, nonce) = wrap_cek_with_vmk(cek, &self.vmk)?;

        let mut guard = self
            .data
            .lock()
            .map_err(|_| "Vault key index lock failed".to_string())?;

        // Replace any existing entry for this file_id.
        guard.vmk_wrapped_cek.retain(|e| e.file_id != file_id);
        guard.vmk_wrapped_cek.push(VmkWrappedCek {
            file_id: file_id.to_string(),
            wrapped_cek_base64: wrapped,
            wrapping_nonce_base64: nonce,
            wrapping_algorithm: "aes-256-gcm".to_string(),
        });

        drop(guard);
        self.persist()?;
        Ok(())
    }

    /// Unwraps a CEK using the VMK. Used when the owner reads their
    /// own private objects.
    pub fn unwrap_cek_with_vmk(&self, file_id: &str) -> Result<ContentEncryptionKey, String> {
        let guard = self
            .data
            .lock()
            .map_err(|_| "Vault key index lock failed".to_string())?;

        let entry = guard
            .vmk_wrapped_cek
            .iter()
            .find(|e| e.file_id == file_id)
            .ok_or_else(|| format!("No VMK-wrapped CEK for file {file_id}"))?;

        unwrap_cek_with_vmk(
            &entry.wrapped_cek_base64,
            &entry.wrapping_nonce_base64,
            &self.vmk,
        )
    }

    /// Wraps a CEK for a specific recipient and stores it. Called when
    /// a new grant is issued for an existing object.
    #[allow(clippy::too_many_arguments)]
    pub fn store_recipient_wrapped_cek(
        &self,
        file_id: &str,
        cek: &ContentEncryptionKey,
        recipient_identity: &str,
        recipient_device_id: &str,
        recipient_exchange_public: &[u8; 32],
        device_exchange_private: &[u8; 32],
        grant_id: &str,
        issued_at_unix: u64,
    ) -> Result<(), String> {
        let (wrapped, nonce) = wrap_cek_for_recipient(
            cek,
            device_exchange_private,
            recipient_exchange_public,
            file_id,
        )?;

        let mut guard = self
            .data
            .lock()
            .map_err(|_| "Vault key index lock failed".to_string())?;

        // Replace any existing entry for this very wrap: the same
        // file, the same recipient device AND the same recipient
        // exchange key. Keying the replace on the device id alone
        // let a grant to one recipient silently delete another
        // recipient's wrap whenever their devices carried the same
        // device id - the first holder lost access the moment the
        // second grant landed (Lane B second pass, 2026-12-03).
        let recipient_public_b64 = STANDARD.encode(recipient_exchange_public);
        guard.recipient_wrapped_ceks.retain(|e| {
            !(e.file_id == file_id
                && e.recipient_device_id == recipient_device_id
                && e.recipient_exchange_public_key_base64 == recipient_public_b64)
        });

        guard.recipient_wrapped_ceks.push(RecipientWrappedCek {
            file_id: file_id.to_string(),
            recipient_identity: recipient_identity.to_string(),
            recipient_device_id: recipient_device_id.to_string(),
            recipient_exchange_public_key_base64: STANDARD.encode(recipient_exchange_public),
            wrapped_cek_base64: wrapped,
            wrapping_nonce_base64: nonce,
            grant_id: grant_id.to_string(),
            issued_at_unix,
        });

        drop(guard);
        self.persist()?;
        Ok(())
    }

    /// Unwraps a CEK that was wrapped for this device by another identity.
    ///
    /// The wrap is chosen by the caller's own exchange public key,
    /// derived from `device_exchange_private`: a file may carry
    /// wraps for several recipients (one per grant), and only the
    /// wrap made for this device can be opened with its private
    /// key. Taking the first entry for the file instead made every
    /// grant after the first unusable — the second recipient's
    /// unwrap read the first recipient's wrap and failed.
    pub fn unwrap_recipient_cek(
        &self,
        file_id: &str,
        device_exchange_private: &[u8; 32],
        sender_exchange_public: &[u8; 32],
    ) -> Result<ContentEncryptionKey, String> {
        let guard = self
            .data
            .lock()
            .map_err(|_| "Vault key index lock failed".to_string())?;

        let own_public = STANDARD.encode(x25519_dalek::x25519(
            *device_exchange_private,
            x25519_dalek::X25519_BASEPOINT_BYTES,
        ));
        let entry = guard
            .recipient_wrapped_ceks
            .iter()
            .find(|e| e.file_id == file_id && e.recipient_exchange_public_key_base64 == own_public)
            .ok_or_else(|| format!("No recipient-wrapped CEK for file {file_id}"))?;

        unwrap_cek(
            &entry.wrapped_cek_base64,
            &entry.wrapping_nonce_base64,
            device_exchange_private,
            sender_exchange_public,
            file_id,
        )
    }

    /// Returns the member's vault exchange key pair, generating
    /// and persisting a fresh X25519 pair the first time the
    /// member takes part in a share (as its recipient). The pair
    /// is this member's vault identity on this Core: shares are
    /// wrapped to its public half and opened with its private
    /// half, both through this index only.
    pub fn member_exchange_keypair(&self, member: &str) -> Result<([u8; 32], [u8; 32]), String> {
        {
            let guard = self
                .data
                .lock()
                .map_err(|_| "Vault key index lock failed".to_string())?;
            if let Some(entry) = guard
                .member_exchange_keys
                .iter()
                .find(|e| e.member == member)
            {
                let private = decode_key32(&entry.exchange_private_key_base64)?;
                let public = decode_key32(&entry.exchange_public_key_base64)?;
                return Ok((private, public));
            }
        }

        // Generate a fresh clamped X25519 key pair, the same
        // shape the device exchange keys use.
        use getrandom::rand_core::Rng;
        let mut private = [0u8; 32];
        getrandom::rand_core::UnwrapErr(getrandom::SysRng).fill_bytes(&mut private);
        private[0] &= 248;
        private[31] &= 127;
        private[31] |= 64;
        let public = x25519_dalek::x25519(private, x25519_dalek::X25519_BASEPOINT_BYTES);

        let mut guard = self
            .data
            .lock()
            .map_err(|_| "Vault key index lock failed".to_string())?;
        // Another caller may have created the pair while this
        // one was being generated; keep the first.
        if let Some(entry) = guard
            .member_exchange_keys
            .iter()
            .find(|e| e.member == member)
        {
            let private = decode_key32(&entry.exchange_private_key_base64)?;
            let public = decode_key32(&entry.exchange_public_key_base64)?;
            return Ok((private, public));
        }
        guard.member_exchange_keys.push(MemberExchangeKey {
            member: member.to_string(),
            exchange_private_key_base64: STANDARD.encode(private),
            exchange_public_key_base64: STANDARD.encode(public),
        });
        drop(guard);
        self.persist()?;
        Ok((private, public))
    }

    /// The member's vault exchange private key, when they
    /// already hold one. Never creates a pair: the opening road
    /// must not mint a key for a member who was never granted a
    /// share.
    pub fn member_exchange_private(&self, member: &str) -> Option<[u8; 32]> {
        let guard = self.data.lock().ok()?;
        let entry = guard
            .member_exchange_keys
            .iter()
            .find(|e| e.member == member)?;
        decode_key32(&entry.exchange_private_key_base64).ok()
    }

    /// Every recipient wrap in the index — the share records
    /// themselves. Callers filter by file or by recipient.
    pub fn recipient_wraps(&self) -> Vec<RecipientWrappedCek> {
        match self.data.lock() {
            Ok(guard) => guard.recipient_wrapped_ceks.clone(),
            Err(_) => Vec::new(),
        }
    }

    /// Removes all wrapped CEKs for a file. Called when an object is
    /// deleted or when a grant is revoked.
    pub fn remove_ceks_for_file(&self, file_id: &str) -> Result<(), String> {
        let mut guard = self
            .data
            .lock()
            .map_err(|_| "Vault key index lock failed".to_string())?;

        guard.vmk_wrapped_cek.retain(|e| e.file_id != file_id);
        guard
            .recipient_wrapped_ceks
            .retain(|e| e.file_id != file_id);

        drop(guard);
        self.persist()?;
        Ok(())
    }

    /// Removes the recipient-wrapped CEK for a specific grant. Called
    /// when a single grant is revoked (other grants for the same file
    /// remain).
    pub fn remove_recipient_cek_for_grant(&self, grant_id: &str) -> Result<(), String> {
        let mut guard = self
            .data
            .lock()
            .map_err(|_| "Vault key index lock failed".to_string())?;

        guard
            .recipient_wrapped_ceks
            .retain(|e| e.grant_id != grant_id);

        drop(guard);
        self.persist()?;
        Ok(())
    }

    /// Returns the number of files with VMK-wrapped CEKs.
    pub fn encrypted_file_count(&self) -> Result<usize, String> {
        let guard = self
            .data
            .lock()
            .map_err(|_| "Vault key index lock failed".to_string())?;
        Ok(guard.vmk_wrapped_cek.len())
    }

    /// Returns whether a file has a VMK-wrapped CEK (i.e. is encrypted).
    pub fn has_cek(&self, file_id: &str) -> Result<bool, String> {
        let guard = self
            .data
            .lock()
            .map_err(|_| "Vault key index lock failed".to_string())?;
        Ok(guard.vmk_wrapped_cek.iter().any(|e| e.file_id == file_id))
    }

    // -----------------------------------------------------------------------
    // Persistence
    // -----------------------------------------------------------------------

    fn persist(&self) -> Result<(), String> {
        let guard = self
            .data
            .lock()
            .map_err(|_| "Vault key index lock failed".to_string())?;

        let parent = self
            .path
            .parent()
            .ok_or_else(|| format!("Invalid vault key index path: {}", self.path.display()))?;
        fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create {}: {e}", parent.display()))?;

        let bytes = serde_json::to_vec_pretty(&*guard)
            .map_err(|e| format!("Could not serialize vault key index: {e}"))?;
        // The trailing newline goes inside the sealed box (sealed at rest, state_seal).
        let bytes = {
            let mut plain = bytes;
            plain.push(b'\n');
            crate::state_seal::seal_for(&self.path, &plain)?
        };

        let temporary = self.path.with_extension("json.tmp");
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|e| format!("Could not open {}: {e}", temporary.display()))?;
        file.write_all(&bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| format!("Could not write {}: {e}", temporary.display()))?;

        fs::rename(&temporary, &self.path)
            .map_err(|e| format!("Could not replace {}: {e}", self.path.display()))?;
        fs::set_permissions(&self.path, fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("Could not secure {}: {e}", self.path.display()))
    }
}

/// Decodes one base64 32-byte key field of the key index.
fn decode_key32(encoded: &str) -> Result<[u8; 32], String> {
    let bytes = STANDARD
        .decode(encoded)
        .map_err(|e| format!("Invalid key encoding in vault key index: {e}"))?;
    bytes
        .try_into()
        .map_err(|_| "Key in vault key index must contain 32 bytes".to_string())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault_crypto::ContentEncryptionKey;
    use getrandom::rand_core::Rng;
    use getrandom::{SysRng, rand_core::UnwrapErr};

    fn temp_key_index() -> VaultKeyIndex {
        let suffix = uuid::Uuid::new_v4();
        let path = std::env::temp_dir().join(format!("macksie-vault-keys-{suffix}.json"));
        let mut index = VaultKeyIndex::load_or_create(path).expect("create key index");
        index.set_vmk(generate_vmk());
        index
    }

    #[test]
    fn member_exchange_keypair_is_stable_per_member_and_distinct_across_members() {
        let index = temp_key_index();

        // No pair exists before the member first takes part in
        // a share: the opening road must not mint one.
        assert!(index.member_exchange_private("dame").is_none());

        let (dame_private, dame_public) = index.member_exchange_keypair("dame").expect("dame pair");
        let (again_private, again_public) = index
            .member_exchange_keypair("dame")
            .expect("dame pair again");
        assert!(dame_private == again_private && dame_public == again_public);
        assert!(index.member_exchange_private("dame").is_some());

        let (_other_private, other_public) = index
            .member_exchange_keypair("scarlett")
            .expect("scarlett pair");
        assert!(dame_public != other_public);
    }

    #[test]
    fn create_new_generates_fresh_vmk() {
        let index = temp_key_index();
        assert_ne!(index.vmk(), &[0u8; 32]);
    }

    #[test]
    fn store_and_unwrap_vmk_cek_round_trip() {
        let index = temp_key_index();
        let cek = ContentEncryptionKey::generate();

        index.store_vmk_wrapped_cek("file-1", &cek).expect("store");

        let unwrapped = index.unwrap_cek_with_vmk("file-1").expect("unwrap");
        assert_eq!(unwrapped.as_bytes(), cek.as_bytes());
    }

    #[test]
    fn unwrap_nonexistent_file_fails() {
        let index = temp_key_index();
        let err = index.unwrap_cek_with_vmk("nonexistent").unwrap_err();
        assert!(err.contains("No VMK-wrapped CEK"));
    }

    #[test]
    fn store_recipient_cek_and_unwrap() {
        let index = temp_key_index();
        let cek = ContentEncryptionKey::generate();

        // Simulate two devices.
        let mut a_private = [0u8; 32];
        let mut b_private = [0u8; 32];
        UnwrapErr(SysRng).fill_bytes(&mut a_private);
        UnwrapErr(SysRng).fill_bytes(&mut b_private);
        a_private[0] &= 248;
        a_private[31] &= 127;
        a_private[31] |= 64;
        b_private[0] &= 248;
        b_private[31] &= 127;
        b_private[31] |= 64;

        let b_public = x25519_dalek::x25519(b_private, x25519_dalek::X25519_BASEPOINT_BYTES);
        let a_public = x25519_dalek::x25519(a_private, x25519_dalek::X25519_BASEPOINT_BYTES);

        index
            .store_recipient_wrapped_cek(
                "file-1",
                &cek,
                "bob.macksie.com",
                "device-b",
                &b_public,
                &a_private,
                "grant-1",
                1_700_000_000,
            )
            .expect("store recipient CEK");

        let unwrapped = index
            .unwrap_recipient_cek("file-1", &b_private, &a_public)
            .expect("unwrap recipient CEK");

        assert_eq!(unwrapped.as_bytes(), cek.as_bytes());
    }

    #[test]
    fn remove_ceks_cleans_both_vmk_and_recipient() {
        let index = temp_key_index();
        let cek = ContentEncryptionKey::generate();

        index
            .store_vmk_wrapped_cek("file-1", &cek)
            .expect("store vmk");

        let mut a_private = [0u8; 32];
        let mut b_private = [0u8; 32];
        UnwrapErr(SysRng).fill_bytes(&mut a_private);
        UnwrapErr(SysRng).fill_bytes(&mut b_private);
        a_private[0] &= 248;
        a_private[31] &= 127;
        a_private[31] |= 64;
        b_private[0] &= 248;
        b_private[31] &= 127;
        b_private[31] |= 64;
        let b_public = x25519_dalek::x25519(b_private, x25519_dalek::X25519_BASEPOINT_BYTES);

        index
            .store_recipient_wrapped_cek(
                "file-1",
                &cek,
                "bob.macksie.com",
                "device-b",
                &b_public,
                &a_private,
                "grant-1",
                1_700_000_000,
            )
            .expect("store recipient");

        assert!(index.has_cek("file-1").expect("has cek"));
        assert_eq!(index.encrypted_file_count().expect("count"), 1);

        index.remove_ceks_for_file("file-1").expect("remove");

        assert!(!index.has_cek("file-1").expect("no cek"));
        assert_eq!(index.encrypted_file_count().expect("count"), 0);
    }

    #[test]
    fn remove_grant_only_removes_that_recipient() {
        let index = temp_key_index();
        let cek = ContentEncryptionKey::generate();

        index
            .store_vmk_wrapped_cek("file-1", &cek)
            .expect("store vmk");

        let mut a_private = [0u8; 32];
        UnwrapErr(SysRng).fill_bytes(&mut a_private);
        a_private[0] &= 248;
        a_private[31] &= 127;
        a_private[31] |= 64;

        let mut b_private = [0u8; 32];
        UnwrapErr(SysRng).fill_bytes(&mut b_private);
        b_private[0] &= 248;
        b_private[31] &= 127;
        b_private[31] |= 64;
        let b_public = x25519_dalek::x25519(b_private, x25519_dalek::X25519_BASEPOINT_BYTES);

        let mut c_private = [0u8; 32];
        UnwrapErr(SysRng).fill_bytes(&mut c_private);
        c_private[0] &= 248;
        c_private[31] &= 127;
        c_private[31] |= 64;
        let c_public = x25519_dalek::x25519(c_private, x25519_dalek::X25519_BASEPOINT_BYTES);

        index
            .store_recipient_wrapped_cek(
                "file-1",
                &cek,
                "bob.macksie.com",
                "device-b",
                &b_public,
                &a_private,
                "grant-1",
                1_700_000_000,
            )
            .expect("store bob");

        index
            .store_recipient_wrapped_cek(
                "file-1",
                &cek,
                "carol.macksie.com",
                "device-c",
                &c_public,
                &a_private,
                "grant-2",
                1_700_000_001,
            )
            .expect("store carol");

        // Revoke grant-1 (bob's access).
        index
            .remove_recipient_cek_for_grant("grant-1")
            .expect("revoke");

        // VMK-wrapped CEK should still exist (owner can still read).
        assert!(index.has_cek("file-1").expect("still has cek"));

        // Carol's recipient CEK should still exist.
        let a_public = x25519_dalek::x25519(a_private, x25519_dalek::X25519_BASEPOINT_BYTES);
        let carol_cek = index.unwrap_recipient_cek("file-1", &c_private, &a_public);
        assert!(carol_cek.is_ok());

        // Bob's recipient CEK should be gone.
        let bob_cek = index.unwrap_recipient_cek("file-1", &b_private, &a_public);
        assert!(bob_cek.is_err());
    }

    #[test]
    fn persistence_round_trip() {
        let suffix = uuid::Uuid::new_v4();
        let path = std::env::temp_dir().join(format!("macksie-vault-keys-persist-{suffix}.json"));

        let vmk = generate_vmk();
        let cek = ContentEncryptionKey::generate();

        {
            let mut index = VaultKeyIndex::load_or_create(path.clone()).expect("create");
            index.set_vmk(vmk);
            index.store_vmk_wrapped_cek("file-1", &cek).expect("store");
        }

        // Reload from disk.
        let mut index = VaultKeyIndex::load_or_create(path).expect("reload");
        index.set_vmk(vmk);

        let unwrapped = index
            .unwrap_cek_with_vmk("file-1")
            .expect("unwrap after reload");
        assert_eq!(unwrapped.as_bytes(), cek.as_bytes());
    }
    fn lab_device() -> ([u8; 32], [u8; 32]) {
        let mut private = [0u8; 32];
        UnwrapErr(SysRng).fill_bytes(&mut private);
        private[0] &= 248;
        private[31] &= 127;
        private[31] |= 64;
        let public = x25519_dalek::x25519(private, x25519_dalek::X25519_BASEPOINT_BYTES);
        (private, public)
    }

    #[test]
    fn grant_issue_use_revoke_round_trip_survives_a_reload() {
        // The full grant road in one trip: a CEK is wrapped for a
        // recipient under a grant, the grant survives a reload of
        // the index from disk and still unwraps for its recipient,
        // and revoking that one grant — again across a reload —
        // ends its unwrap while a second grant on the same file
        // keeps working.
        let suffix = uuid::Uuid::new_v4();
        let path = std::env::temp_dir().join(format!("macksie-vault-keys-{suffix}.json"));
        let cek = ContentEncryptionKey::generate();
        let (issuer_private, issuer_public) = lab_device();
        let (bob_private, bob_public) = lab_device();
        let (carol_private, carol_public) = lab_device();

        {
            let index = VaultKeyIndex::load_or_create(path.clone()).expect("create");
            index
                .store_recipient_wrapped_cek(
                    "file-1",
                    &cek,
                    "bob.example",
                    "device-b",
                    &bob_public,
                    &issuer_private,
                    "grant-bob",
                    1_700_000_000,
                )
                .expect("grant to bob");
            index
                .store_recipient_wrapped_cek(
                    "file-1",
                    &cek,
                    "carol.example",
                    "device-c",
                    &carol_public,
                    &issuer_private,
                    "grant-carol",
                    1_700_000_000,
                )
                .expect("grant to carol");
        }

        // Reload: both grants unwrap for their own recipients
        // while both stand — the second recipient's wrap is as
        // usable as the first's.
        let index = VaultKeyIndex::load_or_create(path.clone()).expect("reload");
        let unwrapped = index
            .unwrap_recipient_cek("file-1", &bob_private, &issuer_public)
            .expect("bob unwraps after reload");
        assert_eq!(unwrapped.as_bytes(), cek.as_bytes());
        let unwrapped = index
            .unwrap_recipient_cek("file-1", &carol_private, &issuer_public)
            .expect("carol unwraps after reload, while bob's grant also stands");
        assert_eq!(unwrapped.as_bytes(), cek.as_bytes());

        // Revoke Bob's grant only; across another reload his unwrap
        // is gone and Carol's still stands.
        index
            .remove_recipient_cek_for_grant("grant-bob")
            .expect("revoke bob");
        let index = VaultKeyIndex::load_or_create(path.clone()).expect("second reload");
        assert!(
            index
                .unwrap_recipient_cek("file-1", &bob_private, &issuer_public)
                .is_err()
        );
        let unwrapped = index
            .unwrap_recipient_cek("file-1", &carol_private, &issuer_public)
            .expect("carol still unwraps after bob's revocation");
        assert_eq!(unwrapped.as_bytes(), cek.as_bytes());

        let _ = std::fs::remove_file(&path);
    }

    // -----------------------------------------------------------------
    // Lane B second pass (2026-12-03): the sharing surface audited for
    // siblings of the first-wrap bug. Lab devices only.
    // -----------------------------------------------------------------

    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    fn grant_one(
        index: &VaultKeyIndex,
        file_id: &str,
        cek: &ContentEncryptionKey,
        issuer_private: &[u8; 32],
        recipient_identity: &str,
        recipient_device_id: &str,
        recipient_public: &[u8; 32],
        grant_id: &str,
    ) {
        index
            .store_recipient_wrapped_cek(
                file_id,
                cek,
                recipient_identity,
                recipient_device_id,
                recipient_public,
                issuer_private,
                grant_id,
                1_700_000_000,
            )
            .expect("grant");
    }

    #[test]
    fn four_holders_open_in_any_order() {
        // (a) 3+ holders on one file: every holder unwraps the same
        // CEK, in forward, reverse and interleaved orders — no
        // holder's open depends on who opened (or was granted) first.
        let index = temp_key_index();
        let cek = ContentEncryptionKey::generate();
        let (issuer_private, issuer_public) = lab_device();
        let holders: Vec<([u8; 32], [u8; 32])> = (0..4).map(|_| lab_device()).collect();
        for (i, (_, public)) in holders.iter().enumerate() {
            grant_one(
                &index,
                "file-1",
                &cek,
                &issuer_private,
                &format!("holder-{i}.example"),
                &format!("device-{i}"),
                public,
                &format!("grant-{i}"),
            );
        }
        for order in [vec![0, 1, 2, 3], vec![3, 2, 1, 0], vec![2, 0, 3, 1]] {
            for i in order {
                let unwrapped = index
                    .unwrap_recipient_cek("file-1", &holders[i].0, &issuer_public)
                    .unwrap_or_else(|e| panic!("holder {i} unwraps: {e}"));
                assert_eq!(unwrapped.as_bytes(), cek.as_bytes());
            }
        }
    }

    #[test]
    fn two_recipients_sharing_a_device_id_keep_both_wraps() {
        // Sibling hunt: the store's replace rule keyed on
        // (file_id, recipient_device_id) alone — two DIFFERENT
        // recipients whose devices carry the same device id would
        // clobber each other's wrap, the first holder silently
        // losing access when the second grant lands. Both wraps
        // must stand.
        let index = temp_key_index();
        let cek = ContentEncryptionKey::generate();
        let (issuer_private, issuer_public) = lab_device();
        let (bob_private, bob_public) = lab_device();
        let (carol_private, carol_public) = lab_device();
        grant_one(
            &index,
            "file-1",
            &cek,
            &issuer_private,
            "bob.example",
            "device-1",
            &bob_public,
            "grant-bob",
        );
        grant_one(
            &index,
            "file-1",
            &cek,
            &issuer_private,
            "carol.example",
            "device-1",
            &carol_public,
            "grant-carol",
        );
        let unwrapped = index
            .unwrap_recipient_cek("file-1", &bob_private, &issuer_public)
            .expect("bob still unwraps after carol's grant on the same device id");
        assert_eq!(unwrapped.as_bytes(), cek.as_bytes());
        let unwrapped = index
            .unwrap_recipient_cek("file-1", &carol_private, &issuer_public)
            .expect("carol unwraps");
        assert_eq!(unwrapped.as_bytes(), cek.as_bytes());
    }

    #[test]
    fn revoke_then_regrant_same_and_new_recipient() {
        // (c) revoke ends the unwrap; a re-grant to the SAME
        // recipient under a new grant restores it; revoking again
        // and granting a DIFFERENT recipient moves the access whole.
        let index = temp_key_index();
        let cek = ContentEncryptionKey::generate();
        let (issuer_private, issuer_public) = lab_device();
        let (bob_private, bob_public) = lab_device();
        let (dave_private, dave_public) = lab_device();
        grant_one(
            &index,
            "file-1",
            &cek,
            &issuer_private,
            "bob.example",
            "device-b",
            &bob_public,
            "grant-bob-1",
        );
        index
            .remove_recipient_cek_for_grant("grant-bob-1")
            .expect("revoke");
        assert!(
            index
                .unwrap_recipient_cek("file-1", &bob_private, &issuer_public)
                .is_err()
        );
        grant_one(
            &index,
            "file-1",
            &cek,
            &issuer_private,
            "bob.example",
            "device-b",
            &bob_public,
            "grant-bob-2",
        );
        let unwrapped = index
            .unwrap_recipient_cek("file-1", &bob_private, &issuer_public)
            .expect("bob unwraps after re-grant");
        assert_eq!(unwrapped.as_bytes(), cek.as_bytes());
        index
            .remove_recipient_cek_for_grant("grant-bob-2")
            .expect("revoke again");
        grant_one(
            &index,
            "file-1",
            &cek,
            &issuer_private,
            "dave.example",
            "device-d",
            &dave_public,
            "grant-dave",
        );
        assert!(
            index
                .unwrap_recipient_cek("file-1", &bob_private, &issuer_public)
                .is_err()
        );
        let unwrapped = index
            .unwrap_recipient_cek("file-1", &dave_private, &issuer_public)
            .expect("dave unwraps after the grant moved to him");
        assert_eq!(unwrapped.as_bytes(), cek.as_bytes());
    }

    #[test]
    fn revoking_a_stale_grant_id_keeps_the_regrant() {
        // (c) a re-grant replaces the wrap and moves it under the
        // new grant id; revoking the OLD grant id afterwards must
        // not end the access the new grant stands for.
        let index = temp_key_index();
        let cek = ContentEncryptionKey::generate();
        let (issuer_private, issuer_public) = lab_device();
        let (bob_private, bob_public) = lab_device();
        grant_one(
            &index,
            "file-1",
            &cek,
            &issuer_private,
            "bob.example",
            "device-b",
            &bob_public,
            "grant-old",
        );
        grant_one(
            &index,
            "file-1",
            &cek,
            &issuer_private,
            "bob.example",
            "device-b",
            &bob_public,
            "grant-new",
        );
        index
            .remove_recipient_cek_for_grant("grant-old")
            .expect("revoke stale");
        let unwrapped = index
            .unwrap_recipient_cek("file-1", &bob_private, &issuer_public)
            .expect("the standing re-grant still unwraps");
        assert_eq!(unwrapped.as_bytes(), cek.as_bytes());
    }

    #[test]
    fn wrong_account_probes_fail_on_the_recipient_road() {
        // (h) a device with no grant, a holder probing a file they
        // were not granted, and a holder naming the wrong sender
        // all fail — no wrap leaks across accounts or files.
        let index = temp_key_index();
        let cek = ContentEncryptionKey::generate();
        let (issuer_private, issuer_public) = lab_device();
        let (bob_private, bob_public) = lab_device();
        let (eve_private, _eve_public) = lab_device();
        let (_other_private, other_public) = lab_device();
        grant_one(
            &index,
            "file-1",
            &cek,
            &issuer_private,
            "bob.example",
            "device-b",
            &bob_public,
            "grant-bob",
        );
        assert!(
            index
                .unwrap_recipient_cek("file-1", &eve_private, &issuer_public)
                .is_err(),
            "no grant, no unwrap"
        );
        assert!(
            index
                .unwrap_recipient_cek("file-2", &bob_private, &issuer_public)
                .is_err(),
            "a grant on one file opens no other file"
        );
        assert!(
            index
                .unwrap_recipient_cek("file-1", &bob_private, &other_public)
                .is_err(),
            "the wrong sender key opens nothing"
        );
    }

    #[test]
    fn concurrent_holders_open_together() {
        // (f) holders opening at the same moment all succeed; the
        // index's lock keeps every concurrent unwrap whole.
        let index = std::sync::Arc::new(temp_key_index());
        let cek = ContentEncryptionKey::generate();
        let (issuer_private, issuer_public) = lab_device();
        let holders: Vec<([u8; 32], [u8; 32])> = (0..3).map(|_| lab_device()).collect();
        for (i, (_, public)) in holders.iter().enumerate() {
            grant_one(
                &index,
                "file-1",
                &cek,
                &issuer_private,
                &format!("holder-{i}.example"),
                &format!("device-{i}"),
                public,
                &format!("grant-{i}"),
            );
        }
        let expected = *cek.as_bytes();
        let mut threads = Vec::new();
        for (private, _) in &holders {
            let index = std::sync::Arc::clone(&index);
            let private = *private;
            threads.push(std::thread::spawn(move || {
                for _ in 0..10 {
                    let unwrapped = index
                        .unwrap_recipient_cek("file-1", &private, &issuer_public)
                        .expect("concurrent unwrap");
                    assert_eq!(unwrapped.as_bytes(), &expected);
                }
            }));
        }
        for thread in threads {
            thread.join().expect("holder thread");
        }
    }
}
