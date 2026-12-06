# H-06: Encrypted Vault and Permission Separation

**Author:** Qwen
**Date:** 2026-08-01
**Status:** Design draft for review
**Depends on:** H-05 (Keep / Node boundary)
**Blocks:** H-11 (three-person real-network deployment)

---

## 1. Problem statement

Today, `FileStore::save` in `core/src/files.rs:288` writes file bytes
directly to `~/.config/macksie/vault_files/<uuid>` with mode 0600.
The file mode protects against other local Unix users, but it does
**not** protect against:

- a root user or administrator who can `cat` any file;
- an attacker who steals the disk or an unencrypted backup image;
- a bug in the Keep that reads arbitrary file paths;
- a confused-deputy attack where a backup peer is handed the
  plaintext bytes instead of the opaque fragment it was supposed to
  receive.

For "maximum user privacy" (the v1.0 posture), v1.0 must add
**application-layer encryption**: every private Vault object is
encrypted before it hits the disk, with a per-object key that only
the authorized reader(s) can unwrap.

This also cleanly separates the three permissions that today's
architecture implicitly conflates:

| Permission | Who holds it | What it grants |
|---|---|---|
| **Storage authority** | backup peers with `backup.fragment.store` | store + return opaque fragments; **cannot** identify filenames, decrypt content, or obtain object keys |
| **Content access** | identities/devices with `files.resource.read` | decrypt the exact authorized resource; **cannot** restore from backup or act as a recovery guardian |
| **Recovery authority** | guardians with `recovery.guardian.participate` | participate in a quorum to reconstruct the vault master key; **cannot** read file content alone or impersonate the owner |

---

## 2. Cryptographic design

### 2.1 Per-object encryption

Every private Vault object is encrypted with **AES-256-GCM**:

```
plaintext_bytes || associated_data -> ciphertext || nonce || tag
```

- 256-bit content-encryption key (CEK) generated fresh per object
  from the OS CSPRNG (`getrandom`).
- 96-bit random nonce per object.
- Associated data: `file_id || visibility || content_hash` — binds
  the ciphertext to its metadata so swapping the bytes between two
  objects fails verification.
- Authentication tag is the standard 16-byte GCM tag.

### 2.2 Content-key wrapping

Each CEK is wrapped for every authorized recipient using X25519 ECDH
+ HKDF-SHA256 + AES-256-GCM:

```
for each (recipient_identity, recipient_device_id):
    shared_secret = X25519(device_exchange_private,
                           recipient_exchange_public)
    wrapping_key  = HKDF-SHA256(shared_secret,
                                salt = file_id,
                                info = "macksie-vault-key-wrap-v1")
    wrapped_cek   = AES-256-GCM(wrapping_key, nonce=random, plaintext=CEK)
```

The wrapping is **per-object, per-recipient**. When a new grant is
issued for an existing object, the Node adds a new wrapped-CEK entry
for the new recipient. When a grant is revoked, the Node removes the
corresponding wrapped-CEK entry. (Already-delivered plaintext
remains with the recipient — honest-state disclaimer applies.)

### 2.3 Vault master key (recovery)

A 256-bit vault master key (VMK) is generated at identity creation.
It wraps a second copy of every CEK as a **recovery shard**:

```
vmk_wrapped_cek = AES-256-GCM(VMK, nonce=random, plaintext=CEK)
```

The VMK is then **Shamir-split** (k-of-n, default 3-of-5) into
recovery shards. Each shard is given to one recovery guardian
(another identity the owner trusts). The shards are wrapped for the
guardian's device key, exactly like CEK wrapping above.

Recovery procedure:

1. Owner collects k shards from k guardians.
2. Each guardian's device unwraps its shard with its device key.
3. Owner reconstructs VMK via Shamir.
4. Owner re-wraps every CEK with a fresh VMK (rotation after recovery).
5. Old VMK shards are invalidated.

This gives `recovery.guardian.participate` the narrow power to
participate in a quorum. No single guardian can reconstruct the VMK,
and the guardians cannot read file content (they never see the CEKs
directly).

---

## 3. Storage format

### 3.1 Object file (`vault_files/<uuid>`)

```
┌──────────────────────────────────────────────────────┐
│ magic[8]        = "MACKVO1\x00"                      │
│ version[1]      = 0x01                                │
│ nonce[12]       = random 96-bit AES-GCM nonce         │
│ tag[16]         = AES-256-GCM authentication tag      │
│ ciphertext_len[8] (little-endian u64)                 │
│ ciphertext[...]                                       │
└──────────────────────────────────────────────────────┘
```

Total overhead: 45 bytes per object.

### 3.2 Key index (`vault_keys.json`)

```json
{
  "protocol_version": 1,
  "vmk_wrapped_cek": [
    {
      "file_id": "<uuid>",
      "wrapped_cek_base64": "<base64>",
      "wrapping_nonce_base64": "<base64>",
      "wrapping_algorithm": "aes-256-gcm-with-x25519-hkdf-sha256"
    }
  ],
  "recipient_wrapped_ceks": [
    {
      "file_id": "<uuid>",
      "recipient_identity": "alice.macksie.com",
      "recipient_device_id": "<uuid>",
      "recipient_exchange_public_key_base64": "<base64>",
      "wrapped_cek_base64": "<base64>",
      "wrapping_nonce_base64": "<base64>",
      "grant_id": "<uuid>",
      "issued_at_unix": 1754121600
    }
  ],
  "recovery_shards": [
    {
      "shard_index": 1,
      "shard_threshold": 3,
      "shard_total": 5,
      "guardian_identity": "bob.macksie.com",
      "guardian_device_id": "<uuid>",
      "wrapped_shard_base64": "<base64>",
      "wrapping_nonce_base64": "<base64>",
      "issued_at_unix": 1754121600
    }
  ]
}
```

The key index is itself encrypted with the VMK and stored at 0600.

### 3.3 Index changes (`vault_index.json`)

Existing `StoredFile` gains:

```rust
pub struct StoredFile {
    // ... existing fields ...
    pub encryption_algorithm: Option<String>,  // "aes-256-gcm-v1" if encrypted
    pub is_encrypted: bool,
}
```

Public objects (visibility = `Public`) are **not encrypted** — they
are Portrait candidates intended to be shown to others. Private
objects (the default) are encrypted.

---

## 4. Migration from plaintext

A one-time migration runs on first boot after this change lands:

1. Enumerate every `StoredFile` with `is_encrypted = false`.
2. For each:
   a. Read the plaintext bytes.
   b. Generate a fresh CEK, encrypt, write the ciphertext object.
   c. Add a `vmk_wrapped_cek` entry.
   d. For every existing `files.resource.read` grant on this file,
      compute the recipient-wrapped CEK and add a
      `recipient_wrapped_ceks` entry.
   e. Update the `StoredFile` record: set `is_encrypted = true`,
      record `encryption_algorithm`.
   f. `fsync()` the new object, the key index, and the file index.
   g. Delete the plaintext object (best-effort — disk may retain
      bytes; honest disclaimer in the migration log).
3. The migration is **resumable**: if it crashes mid-way, the next
   boot picks up where it left off (the `is_encrypted` flag is the
   source of truth).
4. The migration retains a verified rollback copy: if the user
   invokes `macksie-core vault rollback-migration`, the plaintext
   copies are restored from a tarball the migration writes to
   `~/.local/share/macksie/backups/vault-pre-encryption-<ts>.tar.zst`.

---

## 5. Permission-separation negative tests

Three required negative tests that prove the permissions are
genuinely separate:

### Test 1: storage peer cannot decrypt

1. Set up a storage peer with only `backup.fragment.store`.
2. Ask it to store fragments for a private file.
3. Verify the peer receives only opaque ciphertext fragments.
4. Verify the peer cannot obtain the CEK or the filename from the
   fragment metadata.
5. Verify a restore through the storage peer alone returns the
   ciphertext — decryption requires the Node.

### Test 2: content reader cannot restore or guardian

1. Set up a recipient with only `files.resource.read` for one file.
2. Verify the recipient can decrypt that exact file and no other.
3. Verify the recipient cannot invoke the backup-restore endpoint
   (returns 403).
4. Verify the recipient cannot participate in a recovery quorum
   (returns 403).

### Test 3: guardian cannot read content alone

1. Set up 5 guardians, each with `recovery.guardian.participate`.
2. Verify any single guardian cannot read any file content.
3. Verify any k-1 guardians together cannot read any file content.
4. Verify k guardians together can reconstruct the VMK.
5. Verify the reconstructed VMK does not, by itself, give the
   guardians access to file content — they must hand the VMK to the
   owner, who does the final unwrap.

---

## 6. Threat model

| Attack | Mitigation |
|---|---|
| Disk theft / backup image theft | Application-layer AES-256-GCM; ciphertext is useless without the VMK, which is Shamir-split across guardians |
| Root user reading vault files | Same — 0600 plus encryption |
| Keep bug reading arbitrary paths | Keep never sees plaintext; Node decrypts and returns only to authorized callers |
| Backup peer receiving plaintext by accident | Backup peer is handed only opaque fragments via the `backup.fragment.store` capability |
| Guardian going rogue | Single guardian holds only one Shamir shard; k-of-n required |
| Grant revoked but old wrapped CEK still on disk | Node deletes the recipient's wrapped CEK entry on revocation; previously-delivered plaintext cannot be erased (honest disclaimer) |
| CEK reuse across objects | CEK is freshly generated per object from the OS CSPRNG; reuse would be a 2^-256 birthday collision |
| Nonce reuse in AES-GCM | 96-bit random nonce per object; reuse probability is negligible |
| Metadata leakage (filename, content_hash) | Filename is stored only in the index (which is itself encrypted with the VMK); content_hash is in associated_data but is not secret |

---

## 7. Acceptance criteria

- [ ] Every private Vault object is encrypted at rest (verified by
      grep + by reading the raw bytes of a freshly-saved object).
- [ ] The three negative tests in §5 pass.
- [ ] Migration from plaintext is resumable and retains a verified
      rollback copy.
- [ ] The VMK is Shamir-split at identity creation; the shards are
      distributed to guardians.
- [ ] Recovery reconstructs the VMK from k shards and re-wraps
      every CEK.
- [ ] Revoking a grant removes the recipient's wrapped CEK.
- [ ] Public objects are not encrypted; private objects are.
- [ ] Honest-state disclaimers appear wherever the UI suggests
      erasure: "Downloaded copies cannot be erased remotely" is
      shown on every grant issuance screen.
- [ ] `scripts/prime-directive.sh 10` still passes 27/27 after
      migration.
- [ ] No unsafe code added.

---

## 8. Out of scope

- Full HSM-backed key storage (v1.1 or later; the software-wrapped
  CEKs are acceptable for v1.0 with the threat model above).
- Post-quantum key wrapping (v2.0 consideration).
- Encrypted search / searchable encryption (out of scope; search is
  a separate Ward).

---

## 9. Open questions for Maxwell

1. **Shamir defaults**: 3-of-5 guardians is the default. Should
   Scarlett's protected identity use a higher threshold (e.g.
   3-of-4, with Maxwell holding 2 shards)?
2. **Migration opt-out**: should the plaintext migration be
   mandatory, or should users be able to keep plaintext Vault
   objects if they explicitly accept the risk?
3. **Public objects**: is the "public = not encrypted" rule the
   right default, or should every object be encrypted regardless of
   visibility (defense in depth)?
4. **Guardian UX**: how do guardians learn they're holding a shard,
   and how do they participate in a recovery without being spammed
   by bogus recovery requests?
