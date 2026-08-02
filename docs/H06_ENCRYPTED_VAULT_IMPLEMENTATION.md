# H-06 Encrypted Vault: Implementation Design

**Author:** Qwen  
**Date:** 2026-08-02  
**Status:** Engineering specification  
**Depends on:** H-05 (Keep / Node boundary), H-06 vision (ENCRYPTED_VAULT_DESIGN.md)  
**Blocks:** H-11 (three-person real-network deployment)

---

## Overview

This document specifies the engineering detail for per-object encrypted Vault. It builds on the vision in `docs/ENCRYPTED_VAULT_DESIGN.md` and provides the byte layouts, struct definitions, API signatures, and test invariants a future implementer needs.

**Hard constraints:**
- Storage / content access / recovery are three SEPARATE permissions.
- No post-quantum crypto in v1 (future consideration only).
- The killer demo's chest-opening beat must still work (the demo object decrypts cleanly to reveal a photograph).
- Zero unsafe code.

---

## 1. ContentEncryptionKey (CEK) generation

### Data structure

```rust
/// A 256-bit content encryption key, freshly generated per object.
/// Never persisted in plaintext; always wrapped before storage.
pub struct ContentEncryptionKey([u8; 32]);

impl ContentEncryptionKey {
    /// Generate a fresh CEK from the OS CSPRNG (getrandom).
    pub fn generate() -> AppResult<Self> {
        let mut key = [0u8; 32];
        getrandom::fill(&mut key)
            .map_err(|e| format!("CSPRNG failure: {e}"))?;
        Ok(Self(key))
    }

    /// Borrow the raw key bytes for AES-256-GCM operations.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl Drop for ContentEncryptionKey {
    fn drop(&mut self) {
        // Zeroize on drop to minimize memory exposure.
        self.0.iter_mut().for_each(|b| *b = 0);
    }
}
```

### Generation policy

- **Source:** `getrandom::fill` (OS CSPRNG, `/dev/urandom` on Linux).
- **Entropy:** 256 bits per CEK.
- **Reuse:** CEK is never reused across objects. Reuse would be a 2^-256 birthday collision, which is negligible.
- **Lifetime:** CEK exists in memory only during the encrypt/decrypt operation. It is wrapped immediately and the plaintext CEK is zeroized on drop.

### Threat model

| Attack | Mitigation |
|---|---|
| CEK reuse across objects | Fresh generation per object from CSPRNG; reuse is a 2^-256 collision |
| CEK leaked from memory | Zeroize on drop; CEK is never logged or serialized in plaintext |
| Weak CSPRNG | `getrandom` fails closed if the OS entropy pool is exhausted |

---

## 2. On-disk object format

### Byte layout

Every private Vault object is stored as a single file at `~/.config/macksie/vault_files/<uuid>` with the following binary format:

```
Offset  Length  Field
------  ------  -----
0       8       magic: b"MACKVO1\x00" (ASCII "MACKVO1" + null byte)
8       1       version: 0x01 (u8)
9       12      nonce: random 96-bit AES-GCM nonce
21      16      tag: AES-256-GCM authentication tag
37      8       ciphertext_len: little-endian u64
45      N       ciphertext: AES-256-GCM encrypted bytes
45+N    4       ad_hash_len: little-endian u32 (length of associated_data_hash)
49+N    M       associated_data_hash: SHA-256(file_id || visibility || content_hash)
```

**Total overhead:** 49 bytes + 32 bytes (ad_hash) = 81 bytes per object.

### Rationale

- **Magic + version:** allows future format upgrades without breaking old readers.
- **Nonce + tag before ciphertext:** allows streaming decryption (read nonce, initialize GCM, stream ciphertext, verify tag at the end).
- **ciphertext_len:** allows the reader to allocate the exact buffer size.
- **associated_data_hash:** binds the ciphertext to its metadata. Swapping ciphertext between two objects fails verification because the ad_hash will not match.

### Data structures

```rust
/// The binary header of a Vault object file.
#[derive(Debug)]
pub struct VaultObjectHeader {
    pub magic: [u8; 8],        // b"MACKVO1\x00"
    pub version: u8,           // 0x01
    pub nonce: [u8; 12],       // random 96-bit nonce
    pub tag: [u8; 16],         // AES-256-GCM tag
    pub ciphertext_len: u64,   // little-endian
}

impl VaultObjectHeader {
    pub const SIZE: usize = 45;
    pub const MAGIC: [u8; 8] = *b"MACKVO1\x00";
    pub const VERSION: u8 = 0x01;

    pub fn serialize(&self) -> [u8; Self::SIZE] {
        let mut buf = [0u8; Self::SIZE];
        buf[0..8].copy_from_slice(&self.magic);
        buf[8] = self.version;
        buf[9..21].copy_from_slice(&self.nonce);
        buf[21..37].copy_from_slice(&self.tag);
        buf[37..45].copy_from_slice(&self.ciphertext_len.to_le_bytes());
        buf
    }

    pub fn deserialize(bytes: &[u8; Self::SIZE]) -> AppResult<Self> {
        if bytes[0..8] != Self::MAGIC {
            return Err("Invalid Vault object magic".to_string());
        }
        if bytes[8] != Self::VERSION {
            return Err(format!("Unsupported Vault object version: {}", bytes[8]));
        }
        let mut nonce = [0u8; 12];
        nonce.copy_from_slice(&bytes[9..21]);
        let mut tag = [0u8; 16];
        tag.copy_from_slice(&bytes[21..37]);
        let ciphertext_len = u64::from_le_bytes(bytes[37..45].try_into().unwrap());
        Ok(Self {
            magic: Self::MAGIC,
            version: Self::VERSION,
            nonce,
            tag,
            ciphertext_len,
        })
    }
}
```

### Public API

```rust
pub trait VaultObjectStore {
    /// Encrypt and write a Vault object to disk.
    fn write_object(
        &self,
        file_id: &str,
        visibility: Visibility,
        content_hash: &str,
        plaintext: &[u8],
        cek: &ContentEncryptionKey,
    ) -> AppResult<()>;

    /// Read and decrypt a Vault object from disk.
    fn read_object(
        &self,
        file_id: &str,
        visibility: Visibility,
        content_hash: &str,
        cek: &ContentEncryptionKey,
    ) -> AppResult<Vec<u8>>;
}
```

### Threat model

| Attack | Mitigation |
|---|---|
| Ciphertext swap between objects | associated_data_hash binds ciphertext to (file_id, visibility, content_hash) |
| Format downgrade | version byte checked on read; unsupported version fails closed |
| Magic collision | 8-byte magic is unique to Vault objects; other Macksie files use different magic |

---

## 3. CEK envelope

### Data structure

The CEK envelope wraps a CEK for a single recipient (owner, recipient, or recovery guardian). Each envelope is stored in `vault_keys.json`.

```rust
/// A wrapped CEK for a single recipient.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CekEnvelope {
    /// The file this CEK belongs to.
    pub file_id: String,

    /// The recipient's identity (e.g., "alice.macksie.com").
    pub recipient_identity: String,

    /// The recipient's device ID (UUID).
    pub recipient_device_id: String,

    /// The recipient's X25519 exchange public key (base64).
    pub recipient_exchange_public_key: String,

    /// The wrapped CEK (base64-encoded AES-256-GCM ciphertext).
    pub wrapped_cek: String,

    /// The nonce used to wrap the CEK (base64-encoded 12 bytes).
    pub wrapping_nonce: String,

    /// The Kin grant ID that authorized this wrap (if recipient).
    /// None for owner or recovery guardian.
    pub grant_id: Option<String>,

    /// The role of this recipient.
    pub role: CekEnvelopeRole,

    /// When this envelope was created (Unix timestamp).
    pub issued_at_unix: u64,

    /// Ed25519 signature over the envelope, signed by the owner's device key.
    pub signature: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CekEnvelopeRole {
    Owner,
    Recipient,
    RecoveryGuardian,
}
```

### Wrapping algorithm

```rust
/// Wrap a CEK for a recipient using X25519 ECDH + HKDF-SHA256 + AES-256-GCM.
pub fn wrap_cek(
    device_exchange_private: &X25519PrivateKey,
    recipient_exchange_public: &X25519PublicKey,
    file_id: &str,
    cek: &ContentEncryptionKey,
) -> AppResult<(Vec<u8>, [u8; 12])> {
    let shared_secret = device_exchange_private.diffie_hellman(recipient_exchange_public);
    let wrapping_key = hkdf_sha256(
        shared_secret.as_bytes(),
        file_id.as_bytes(),  // salt
        b"macksie-vault-key-wrap-v1",  // info
    );
    let mut nonce = [0u8; 12];
    getrandom::fill(&mut nonce)?;
    let wrapped = aes_256_gcm_encrypt(&wrapping_key, &nonce, cek.as_bytes(), &[])?;
    Ok((wrapped, nonce))
}

/// Unwrap a CEK using the recipient's device exchange key.
pub fn unwrap_cek(
    device_exchange_private: &X25519PrivateKey,
    sender_exchange_public: &X25519PublicKey,
    file_id: &str,
    wrapped_cek: &[u8],
    nonce: &[u8; 12],
) -> AppResult<ContentEncryptionKey> {
    let shared_secret = device_exchange_private.diffie_hellman(sender_exchange_public);
    let wrapping_key = hkdf_sha256(
        shared_secret.as_bytes(),
        file_id.as_bytes(),
        b"macksie-vault-key-wrap-v1",
    );
    let cek_bytes = aes_256_gcm_decrypt(&wrapping_key, nonce, wrapped_cek, &[])?;
    let mut cek = [0u8; 32];
    cek.copy_from_slice(&cek_bytes);
    Ok(ContentEncryptionKey(cek))
}
```

### Signature

The envelope is signed by the owner's device key (Ed25519) to prevent tampering. The signed payload is:

```
file_id || recipient_identity || recipient_device_id || recipient_exchange_public_key || wrapped_cek || wrapping_nonce || role || issued_at_unix
```

### Threat model

| Attack | Mitigation |
|---|---|
| Envelope tampering | Ed25519 signature over the envelope; tampering fails verification |
| Envelope replay | Each envelope is bound to a specific file_id and recipient; replay to a different file or recipient fails |
| Wrapping key compromise | Wrapping key is derived from X25519 ECDH; compromise of one device's exchange key does not compromise other devices |

---

## 4. Vault master key (VMK)

### Data structure

```rust
/// The 256-bit vault master key, used to wrap CEKs for recovery.
pub struct VaultMasterKey([u8; 32]);

impl VaultMasterKey {
    /// Generate a fresh VMK from the OS CSPRNG.
    pub fn generate() -> AppResult<Self> {
        let mut key = [0u8; 32];
        getrandom::fill(&mut key)?;
        Ok(Self(key))
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Wrap a CEK with the VMK for recovery.
    pub fn wrap_cek(&self, cek: &ContentEncryptionKey) -> AppResult<(Vec<u8>, [u8; 12])> {
        let mut nonce = [0u8; 12];
        getrandom::fill(&mut nonce)?;
        let wrapped = aes_256_gcm_encrypt(self.as_bytes(), &nonce, cek.as_bytes(), &[])?;
        Ok((wrapped, nonce))
    }

    /// Unwrap a CEK with the VMK.
    pub fn unwrap_cek(&self, wrapped_cek: &[u8], nonce: &[u8; 12]) -> AppResult<ContentEncryptionKey> {
        let cek_bytes = aes_256_gcm_decrypt(self.as_bytes(), nonce, wrapped_cek, &[])?;
        let mut cek = [0u8; 32];
        cek.copy_from_slice(&cek_bytes);
        Ok(ContentEncryptionKey(cek))
    }
}

impl Drop for VaultMasterKey {
    fn drop(&mut self) {
        self.0.iter_mut().for_each(|b| *b = 0);
    }
}
```

### Storage

The VMK is **never stored in plaintext**. It is Shamir-split into `n` shards, each wrapped for a recovery guardian's device key. The shards are stored in `vault_keys.json` under the `recovery_shards` array.

### Shamir splitting

**Default parameters:** `k = 3`, `n = 5` (3-of-5 quorum).

**Configurable range:** `2 <= k <= n <= 10`. The user can choose at identity creation or later via the guardian ceremony.

**Shamir implementation:** Add a new module `core/src/shamir.rs` implementing Shamir's Secret Sharing over GF(256). The module must:
- Split a 32-byte secret into `n` shares, any `k` of which can reconstruct the secret.
- Use a cryptographically secure random polynomial (coefficients from `getrandom`).
- Provide `split(secret: &[u8; 32], k: u8, n: u8) -> AppResult<Vec<Shard>>` and `reconstruct(shards: &[Shard]) -> AppResult<[u8; 32]>`.

```rust
/// A single Shamir shard.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Shard {
    pub index: u8,          // 1-based index (0 is reserved for the secret itself)
    pub value: [u8; 32],    // the shard value
}

pub fn split(secret: &[u8; 32], k: u8, n: u8) -> AppResult<Vec<Shard>>;
pub fn reconstruct(shards: &[Shard]) -> AppResult<[u8; 32]>;
```

### Shard wrapping

Each shard is wrapped for a guardian's device key using the same X25519 ECDH + HKDF + AES-256-GCM algorithm as CEK wrapping. The wrapped shard is stored in a `RecoveryShard` envelope:

```rust
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RecoveryShard {
    pub shard_index: u8,
    pub shard_threshold: u8,  // k
    pub shard_total: u8,      // n
    pub guardian_identity: String,
    pub guardian_device_id: String,
    pub guardian_exchange_public_key: String,
    pub wrapped_shard: String,      // base64
    pub wrapping_nonce: String,     // base64
    pub issued_at_unix: u64,
    pub signature: String,          // Ed25519 signature by owner's device key
}
```

### Threat model

| Attack | Mitigation |
|---|---|
| VMK leaked from memory | Zeroize on drop; VMK is never logged or serialized in plaintext |
| Single guardian reconstructing VMK | Shamir k-of-n requires k shards; single shard is useless |
| Guardian collusion (k guardians) | k guardians can reconstruct VMK, but VMK alone does not grant content access (they need the CEK envelopes, which are stored separately) |
| Shard corruption | Each shard is signed by the owner's device key; corruption fails verification |

---

## 5. Recovery flow

### Overview

When a user loses their device, they initiate a recovery flow that gathers `k` shards from `k` guardians and reconstructs the VMK.

### Steps

1. **Initiate recovery:** The user logs into a new device and selects "Recover vault from guardians."
2. **Request shards:** The new device sends a signed recovery request to each guardian. The request includes:
   - The owner's identity.
   - A new device exchange public key.
   - An out-of-band proof (e.g., a code sent via SMS or a video call).
3. **Guardian approval:** Each guardian verifies the out-of-band proof and approves the request. Their device unwraps the shard with their device key and re-wraps it for the owner's new device key.
4. **Shard collection:** The owner's new device collects at least `k` re-wrapped shards.
5. **VMK reconstruction:** The new device unwraps each shard and reconstructs the VMK via Shamir.
6. **CEK re-wrapping:** The new device uses the VMK to unwrap each CEK (from the `vmk_wrapped_cek` entries in `vault_keys.json`) and re-wraps each CEK for the new device's exchange key.
7. **VMK rotation:** The owner generates a fresh VMK, splits it into new shards, and distributes the new shards to guardians. The old shards are invalidated.
8. **Old node declared dead:** The owner's old device is marked as dead in the Kin ledger, and all its grants are revoked.

### Integration with guardian ceremony

The recovery flow integrates with the existing guardian ceremony (`docs/GUARDIAN_CEREMONY_DESIGN.md`):

- **Step 2 (request shards)** uses the ceremony's "out-of-band proof" mechanism.
- **Step 3 (guardian approval)** uses the ceremony's "guardian approval" flow.
- **Step 7 (VMK rotation)** triggers a new guardian ceremony to distribute the new shards.

### Data structures

```rust
/// A signed recovery request from the owner's new device.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RecoveryRequest {
    pub owner_identity: String,
    pub new_device_id: String,
    pub new_device_exchange_public_key: String,
    pub out_of_band_proof: String,  // e.g., a code or a hash of a video call
    pub requested_at_unix: u64,
    pub signature: String,          // Ed25519 signature by owner's identity key
}

/// A guardian's response to a recovery request, containing a re-wrapped shard.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RecoveryResponse {
    pub guardian_identity: String,
    pub guardian_device_id: String,
    pub shard_index: u8,
    pub re_wrapped_shard: String,   // base64, wrapped for new device key
    pub wrapping_nonce: String,     // base64
    pub responded_at_unix: u64,
    pub signature: String,          // Ed25519 signature by guardian's device key
}
```

### Threat model

| Attack | Mitigation |
|---|---|
| Bogus recovery request | Out-of-band proof required; guardian verifies before approving |
| Guardian spam | Recovery requests are rate-limited; guardian can ignore or block |
| Shard interception in transit | Shards are wrapped for the new device's exchange key; interception yields only ciphertext |
| Old device still active | Old device is marked dead in Kin ledger; all its grants are revoked |

---

## 6. Grant → wrap binding

### Overview

When a Kin grant for `files.resource.read` is issued, the Vault must wrap the CEK for the grant's audience. When the grant is revoked, the wrap must be deleted.

### Event listeners

The Vault subscribes to two events on the Kin ledger:

1. **`GrantIssued`** — when a new grant is issued with capability `FilesResourceRead`.
2. **`GrantRevoked`** — when a grant is revoked.

### Listener implementation

```rust
impl VaultKeyIndex {
    /// Called when a Kin grant is issued.
    pub fn on_grant_issued(
        &mut self,
        grant: &Grant,
        owner_device_exchange_private: &X25519PrivateKey,
    ) -> AppResult<()> {
        if grant.capability != Capability::FilesResourceRead {
            return Ok(());  // not a file-read grant
        }

        let file_id = grant.resource_id.as_deref()
            .ok_or("FilesResourceRead grant must specify resource_id")?;

        let cek = self.load_cek(file_id)?;  // unwrap from VMK-wrapped copy

        let (wrapped_cek, nonce) = wrap_cek(
            owner_device_exchange_private,
            &grant.audience_exchange_public_key,
            file_id,
            &cek,
        )?;

        let envelope = CekEnvelope {
            file_id: file_id.to_string(),
            recipient_identity: grant.audience_identity.clone(),
            recipient_device_id: grant.audience_device_id.clone(),
            recipient_exchange_public_key: grant.audience_exchange_public_key_base64.clone(),
            wrapped_cek: base64_encode(&wrapped_cek),
            wrapping_nonce: base64_encode(&nonce),
            grant_id: Some(grant.grant_id.clone()),
            role: CekEnvelopeRole::Recipient,
            issued_at_unix: now_unix()?,
            signature: String::new(),  // filled in below
        };

        let signed_envelope = sign_envelope(&envelope, owner_device_signing_key)?;
        self.recipient_wrapped_ceks.push(signed_envelope);
        self.save()?;
        Ok(())
    }

    /// Called when a Kin grant is revoked.
    pub fn on_grant_revoked(&mut self, grant_id: &str) -> AppResult<()> {
        self.recipient_wrapped_ceks.retain(|env| env.grant_id.as_deref() != Some(grant_id));
        self.save()?;
        Ok(())
    }
}
```

### Honest-state disclaimer

When a grant is issued, the UI must display:

> "This recipient can now decrypt this object. If you revoke this grant, their wrapped key will be deleted, but any copy they have already downloaded cannot be erased remotely."

When a grant is revoked, the UI must display:

> "This recipient's wrapped key has been deleted. They can no longer decrypt this object from the Vault. However, if they downloaded a copy before revocation, that copy remains on their device and cannot be erased remotely."

### Threat model

| Attack | Mitigation |
|---|---|
| Grant issued but wrap not created | Event listener is synchronous; wrap is created before the grant is considered complete |
| Grant revoked but wrap not deleted | Event listener is synchronous; wrap is deleted before the revocation is considered complete |
| Recipient retains access after revocation | Wrapped CEK is deleted; recipient can no longer decrypt from the Vault. Already-downloaded plaintext cannot be erased (honest disclaimer). |

---

## 7. Migration from plaintext

### Strategy: eager migration

The migration is **eager** (all objects on first boot), not lazy (on next access).

**Rationale:**
- Lazy migration leaves plaintext objects on disk indefinitely, which defeats the purpose of encryption.
- Eager migration ensures all objects are encrypted before the user interacts with the Vault.
- The migration is resumable, so a crash mid-way does not lose progress.

### Steps

1. **Enumerate plaintext objects:** Load `vault_index.json` and find all `StoredFile` entries with `is_encrypted = false` (or the field is missing, which implies plaintext).
2. **Backup:** Create a tarball of all plaintext objects at `~/.local/share/macksie/backups/vault-pre-encryption-<timestamp>.tar.zst`. Verify the tarball's integrity (SHA-256 hash).
3. **For each plaintext object:**
   a. Read the plaintext bytes.
   b. Generate a fresh CEK.
   c. Encrypt the object with AES-256-GCM and write the ciphertext to `vault_files/<uuid>`.
   d. Wrap the CEK with the VMK and add a `vmk_wrapped_cek` entry to `vault_keys.json`.
   e. For every existing `files.resource.read` grant on this file, wrap the CEK for the recipient and add a `recipient_wrapped_ceks` entry.
   f. Update the `StoredFile` record: set `is_encrypted = true`, record `encryption_algorithm = "aes-256-gcm-v1"`.
   g. `fsync()` the new object, the key index, and the file index.
   h. Delete the plaintext object (best-effort; disk may retain bytes).
4. **Log:** Write a migration log to `~/.local/share/macksie/logs/vault-migration-<timestamp>.log` listing each object migrated and whether the plaintext deletion succeeded.

### Data structures

```rust
/// Migration state, persisted to disk to allow resumption.
#[derive(Debug, Deserialize, Serialize)]
pub struct MigrationState {
    pub started_at_unix: u64,
    pub backup_path: String,
    pub backup_hash: String,
    pub objects_migrated: Vec<String>,  // file_ids
    pub objects_remaining: Vec<String>,
    pub completed: bool,
}
```

### Resumability

The migration state is written to `~/.local/share/macksie/vault-migration-state.json` after each object is migrated. On next boot, if the state file exists and `completed = false`, the migration resumes from where it left off.

### Threat model

| Attack | Mitigation |
|---|---|
| Migration crash leaves partial state | Migration is resumable; state file tracks progress |
| Backup tarball corruption | SHA-256 hash verified after creation; rollback fails if hash mismatches |
| Plaintext not deleted | Best-effort deletion; honest disclaimer in migration log |

---

## 8. Test suite

### Positive tests

1. **`test_cek_generation_produces_256_bits`** — CEK generation produces a 32-byte key from the CSPRNG.
2. **`test_vault_object_roundtrip`** — Encrypting and decrypting a Vault object with the same CEK yields the original plaintext.
3. **`test_cek_wrap_unwrap_roundtrip`** — Wrapping and unwrapping a CEK with X25519 ECDH yields the original CEK.
4. **`test_vmk_wrap_unwrap_roundtrip`** — Wrapping and unwrapping a CEK with the VMK yields the original CEK.
5. **`test_shamir_split_reconstruct`** — Splitting a secret into 5 shards and reconstructing with any 3 yields the original secret.
6. **`test_recovery_flow_reconstructs_vmk`** — A recovery flow with 3 guardians successfully reconstructs the VMK.
7. **`test_grant_issued_creates_wrap`** — Issuing a `files.resource.read` grant creates a recipient wrapped CEK.
8. **`test_grant_revoked_deletes_wrap`** — Revoking a grant deletes the recipient's wrapped CEK.
9. **`test_migration_encrypts_all_objects`** — Migration encrypts all plaintext objects and marks them as encrypted.
10. **`test_migration_resumes_after_crash`** — Migration resumes from the last migrated object after a simulated crash.

### Negative tests

11. **`test_revoked_recipient_cannot_decrypt`** — A recipient whose grant is revoked cannot decrypt the object (the wrapped CEK is deleted).
12. **`test_single_guardian_cannot_reconstruct_vmk`** — A single guardian with one shard cannot reconstruct the VMK (requires k shards).
13. **`test_storage_peer_cannot_decrypt`** — A storage peer with only `backup.fragment.store` cannot decrypt the object (they receive only opaque fragments).
14. **`test_ciphertext_swap_fails`** — Swapping ciphertext between two objects fails verification (associated_data_hash mismatch).
15. **`test_envelope_tampering_fails`** — Tampering with a CEK envelope fails signature verification.

---

## 9. Honest-state surface

The Vault must be able to say the following sentences after this change:

1. **Object encryption status:**
   > "This object is encrypted with AES-256-GCM. Only the following recipients can decrypt it: [list]."

2. **Recipient list:**
   > "Recipients: Alice (alice.macksie.com, device abc123), Bob (bob.macksie.com, device def456)."

3. **Grant issuance disclaimer:**
   > "This recipient can now decrypt this object. If you revoke this grant, their wrapped key will be deleted, but any copy they have already downloaded cannot be erased remotely."

4. **Grant revocation disclaimer:**
   > "This recipient's wrapped key has been deleted. They can no longer decrypt this object from the Vault. However, if they downloaded a copy before revocation, that copy remains on their device and cannot be erased remotely."

5. **Recovery status:**
   > "Your vault master key is split into 5 shards, held by 5 guardians. You need 3 shards to recover your vault."

6. **Migration status:**
   > "All vault objects are encrypted. A backup of the plaintext objects is stored at [path]. You can roll back with `macksie-core vault rollback-migration`."

7. **Plaintext deletion disclaimer (during migration):**
   > "Plaintext objects have been deleted from disk, but the disk may retain bytes in unallocated space. For full erasure, securely wipe the disk."

---

## 10. Migration rollback

### Rollback procedure

If the migration fails halfway, the user can invoke:

```bash
macksie-core vault rollback-migration
```

This command:

1. Reads the migration state from `~/.local/share/macksie/vault-migration-state.json`.
2. Verifies the backup tarball's SHA-256 hash.
3. Extracts the plaintext objects from the tarball and writes them back to `vault_files/<uuid>`.
4. Updates `vault_index.json` to set `is_encrypted = false` for all objects.
5. Deletes `vault_keys.json` (the wrapped CEKs are no longer valid).
6. Deletes the migration state file.
7. Logs the rollback to `~/.local/share/macksie/logs/vault-rollback-<timestamp>.log`.

### Failure modes

- **Backup tarball missing or corrupt:** Rollback fails with an error message. The user must manually restore from an external backup.
- **Partial migration:** Rollback restores all objects to plaintext, even those already migrated.

---

## 11. Performance budget

### Target

Encrypting a 50MB Vault object must complete in under 2 seconds on Dick's laptop (Celeron N4120, 4GB RAM, 58GB eMMC).

### Breakdown

| Operation | Estimated time (Celeron N4120) |
|---|---|
| Read 50MB from disk | ~50ms (eMMC sequential read ~500MB/s) |
| SHA-256 hash (for associated_data) | ~100ms (SHA-256 ~500MB/s on modern CPU) |
| AES-256-GCM encrypt (50MB) | ~200ms (AES-NI hardware acceleration ~2GB/s) |
| Write 50MB to disk | ~50ms (eMMC sequential write ~500MB/s) |
| CEK wrap (X25519 ECDH + HKDF + AES-GCM) | ~5ms |
| fsync() | ~10ms |
| **Total** | **~415ms** |

### Margin

The estimated time is ~415ms, which is well under the 2-second budget. This leaves a 4.8x margin for:
- Slower eMMC (real-world performance may be lower than peak).
- Thermal throttling (Celeron N4120 is fanless).
- Concurrent I/O (other processes may be using the disk).

### Optimization

If the budget is exceeded, the following optimizations are available:
- **Streaming encryption:** Encrypt the object in 1MB chunks to reduce memory pressure.
- **Async I/O:** Use `tokio::fs` to overlap disk I/O with CPU work.

---

## 12. Killer demo compatibility

### The chest-opening beat

The killer demo's chest-opening beat (`docs/THE_KILLER_DEMO.md`, beat 7) must still work after this change. The demo object (a photograph) must decrypt cleanly to reveal the image.

### Implementation

The demo object is a private Vault object with `visibility = Private`. It is encrypted like any other object. The demo flow:

1. User opens the chest (Vault UI).
2. The Keep decrypts the object using the owner's device exchange key.
3. The photograph is displayed.

### Acceptance test

The demo must pass the following test:

> "Open the chest. The photograph decrypts and displays within 2 seconds. The UI shows: 'This object is encrypted. Only you can decrypt it.'"

---

## 13. Additions to existing modules

### `core/src/crypto.rs`

- Add `hkdf_sha256` function (if not already present).
- Add `aes_256_gcm_encrypt` and `aes_256_gcm_decrypt` functions (if not already present).

### `core/src/files.rs`

- Add `is_encrypted: bool` and `encryption_algorithm: Option<String>` fields to `StoredFile`.
- Modify `FileStore::save` to encrypt private objects before writing.
- Modify `FileStore::read` to decrypt private objects after reading.
- Add `VaultObjectStore` trait implementation for `FileStore`.

### `core/src/shamir.rs` (new module)

- Implement Shamir's Secret Sharing over GF(256).

### `core/src/vault_keys.rs` (new module)

- Implement `VaultKeyIndex` with `vmk_wrapped_cek`, `recipient_wrapped_ceks`, and `recovery_shards` arrays.
- Implement `on_grant_issued` and `on_grant_revoked` event listeners.

### `core/src/migration.rs` (new module)

- Implement the plaintext-to-encrypted migration.
- Implement the rollback procedure.

---

## 14. Out of scope

- **Post-quantum crypto:** v1 uses X25519 + AES-256-GCM. Post-quantum key wrapping (e.g., ML-KEM) is a v2 consideration.
- **HSM-backed key storage:** v1 uses software-wrapped CEKs. HSM integration is a v1.1 feature.
- **Encrypted search:** Search is a separate Ward (H-10).

---

## 15. Acceptance criteria

- [ ] Every private Vault object is encrypted at rest (verified by reading raw bytes).
- [ ] The 15 tests in §8 pass.
- [ ] Migration from plaintext is eager, resumable, and retains a verified rollback copy.
- [ ] The VMK is Shamir-split at identity creation; shards are distributed to guardians.
- [ ] Recovery reconstructs the VMK from k shards and re-wraps every CEK.
- [ ] Revoking a grant removes the recipient's wrapped CEK.
- [ ] Public objects are not encrypted; private objects are.
- [ ] Honest-state disclaimers appear in the UI.
- [ ] `scripts/prime-directive.sh 10` still passes 27/27 after migration.
- [ ] The killer demo's chest-opening beat works (photograph decrypts cleanly).
- [ ] Encrypting a 50MB object completes in under 2 seconds on Dick's laptop.
- [ ] No unsafe code added.

---

## 16. Open questions

1. **Shamir defaults for protected children:** Should Scarlett's protected identity use a higher threshold (e.g., 3-of-4, with Maxwell holding 2 shards)?
2. **Migration opt-out:** Should users be able to keep plaintext Vault objects if they explicitly accept the risk?
3. **Public objects:** Should every object be encrypted regardless of visibility (defense in depth)?
4. **Guardian UX:** How do guardians learn they're holding a shard, and how do they participate in recovery without being spammed?

---

**End of document.**
