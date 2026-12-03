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
        let bytes =
            fs::read(&path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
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

        // Replace any existing entry for this (file_id, recipient_device_id).
        guard
            .recipient_wrapped_ceks
            .retain(|e| !(e.file_id == file_id && e.recipient_device_id == recipient_device_id));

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
            .find(|e| {
                e.file_id == file_id && e.recipient_exchange_public_key_base64 == own_public
            })
            .ok_or_else(|| format!("No recipient-wrapped CEK for file {file_id}"))?;

        unwrap_cek(
            &entry.wrapped_cek_base64,
            &entry.wrapping_nonce_base64,
            device_exchange_private,
            sender_exchange_public,
            file_id,
        )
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

        let temporary = self.path.with_extension("json.tmp");
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&temporary)
            .map_err(|e| format!("Could not open {}: {e}", temporary.display()))?;
        file.write_all(&bytes)
            .and_then(|_| file.write_all(b"\n"))
            .and_then(|_| file.sync_all())
            .map_err(|e| format!("Could not write {}: {e}", temporary.display()))?;

        fs::rename(&temporary, &self.path)
            .map_err(|e| format!("Could not replace {}: {e}", self.path.display()))?;
        fs::set_permissions(&self.path, fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("Could not secure {}: {e}", self.path.display()))
    }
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
                    "file-1", &cek, "bob.example", "device-b", &bob_public,
                    &issuer_private, "grant-bob", 1_700_000_000,
                )
                .expect("grant to bob");
            index
                .store_recipient_wrapped_cek(
                    "file-1", &cek, "carol.example", "device-c", &carol_public,
                    &issuer_private, "grant-carol", 1_700_000_000,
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
        assert!(index.unwrap_recipient_cek("file-1", &bob_private, &issuer_public).is_err());
        let unwrapped = index
            .unwrap_recipient_cek("file-1", &carol_private, &issuer_public)
            .expect("carol still unwraps after bob's revocation");
        assert_eq!(unwrapped.as_bytes(), cek.as_bytes());

        let _ = std::fs::remove_file(&path);
    }

}
