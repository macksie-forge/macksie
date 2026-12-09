# M-03: Durable Export, Migration, and Rollback Tooling

**Author:** Qwen  
**Date:** 2026-08-02  
**Status:** Design draft for review  
**Depends on:** H-05 (Keep / Node boundary), H-06 (encrypted Vault + VMK)  
**Blocked by:** none  
**Blocks:** H-11 (three-person real-network deployment)

---

## 1. Purpose

A Macksie user must be able to take their entire identity and data out
of Macksie in a portable, signed, encrypted archive — and restore it
on a fresh machine or roll back to a previous state. This is the
**exit door** that makes Macksie trustworthy: if you can leave with
everything, you are not locked in.

This specification defines one versioned export format, three CLI
subcommands, a migration story, a rollback story, a threat model,
an honest-state surface, and a test suite.

### 1.1 Hard constraints (from AGENTS.md and the charter)

- **Storage / content access / recovery separation must be preserved.**
  A storage peer receiving an export fragment must not be able to
  decrypt. The export is a recovery artifact, not a storage artifact.
- **The killer demo must still work after this tooling lands.** The
  export CLI is a separate binary subcommand; it does not touch the
  Kingdom fork, the Manor UI, or any Ward surface.
- **Kin never becomes a central identity provider.** The export is
  self-contained — no Directory call is required to produce or
  consume one.
- **No unsafe code. No TODO comments.**

### 1.2 Non-goals

- Cloud backup integration (the archive is a local file; uploading it
  is the user's choice).
- Incremental / differential export (v1.0 is full-snapshot; v1.1 may
  add delta exports).
- Cross-identity export (one archive = one identity, always).
- Live migration with zero downtime (the Keep is paused during export
  to guarantee a consistent snapshot).

---

## 2. The export format

### 2.1 Physical format

The archive is a **zstd-compressed tar** file with the extension
`.macksie`. Zstd was chosen over gzip for speed on large Vault
payloads and over xz for decompression speed. The compression level
is 3 (fast, sufficient for already-encrypted Vault objects that do
not compress further).

```
maxwell.macksie.com.2026-08-02T14-30-00Z.macksie
```

The filename is informational only. The manifest inside is
authoritative.

### 2.2 File layout

```
┌─────────────────────────────────────────────────────────┐
│ archive.macksie (zstd-compressed tar)                   │
│                                                         │
│  manifest.json           ← plaintext, signed            │
│  manifest.sig            ← Ed25519 signature of manifest│
│  identity/                                              │
│    identity.json.enc     ← passphrase-wrapped           │
│    device.json.enc       ← passphrase-wrapped           │
│  keys/                                                  │
│    signing_key.enc       ← passphrase-wrapped           │
│    exchange_key.enc      ← passphrase-wrapped           │
│    vault_keys.json.enc   ← passphrase-wrapped           │
│  vault/                                                 │
│    <uuid-1>.mvo          ← already-encrypted Vault obj  │
│    <uuid-2>.mvo          ← (MACKVO1 format from H-06)   │
│    ...                                                  │
│    vault_index.json.enc  ← passphrase-wrapped           │
│  kin/                                                   │
│    events.json.enc       ← passphrase-wrapped           │
│  continuity/                                            │
│    ledger.json.enc       ← passphrase-wrapped           │
│    checkpoints.json.enc  ← passphrase-wrapped           │
│  guardian/                                              │
│    shards.json.enc       ← passphrase-wrapped           │
│  attachments/                                           │
│    (reserved for future Ward data; empty in v1.0)       │
└─────────────────────────────────────────────────────────┘
```

### 2.3 What is plaintext

Only two files are plaintext:

| File | Why plaintext |
|---|---|
| `manifest.json` | The verifier (`macksie-core verify`) must read it without the passphrase to check hashes and the signature. |
| `manifest.sig` | The detached Ed25519 signature over the manifest bytes. |

Everything else is encrypted.

### 2.4 What is encrypted, and with what

Two layers of encryption coexist:

**Layer 1 — passphrase-derived key (the export wrapper).**
A 256-bit key is derived from the user's passphrase via Argon2id
(parameters: `m=65536, t=3, p=4`, 32-byte random salt stored in the
manifest). This key wraps every file marked `.enc` in the layout
above using AES-256-GCM with a 96-bit random nonce per file.

The export wrapper protects:
- The identity record and device record.
- The Ed25519 signing key and X25519 exchange key.
- The vault key index (CEK wraps, VMK, recipient-wrapped CEKs).
- The vault file index (metadata: filenames, sizes, hashes).
- The Kin events file (grants, revocations, relationships).
- The continuity ledger and checkpoints.
- The guardian shard records.

**Layer 2 — per-object Vault encryption (from H-06).**
Vault object files (`<uuid>.mvo`) are already encrypted at rest with
their own per-object CEKs (AES-256-GCM, magic `MACKVO1`). They are
included in the archive **as-is** — not re-encrypted with the
passphrase key. The CEKs needed to decrypt them are in the
`vault_keys.json.enc` file, which IS wrapped by Layer 1.

This two-layer design means:
- A passphrase-holder can decrypt the key index and then the Vault
  objects — full access.
- A storage peer that somehow obtains the archive cannot decrypt
  anything: the Vault objects are ciphertext, and the key index is
  passphrase-wrapped.
- The passphrase never touches the per-object CEKs directly. It wraps
  the VMK, which wraps the CEKs. The separation from H-06 is
  preserved end-to-end.

### 2.5 Signing scheme

The `manifest.sig` is a detached Ed25519 signature over the raw bytes
of `manifest.json`, produced by the identity's signing key (the same
key that signs Kin grants and continuity events).

The signature covers:
- Every object's BLAKE3 hash.
- Every object's classification and key identifier.
- The archive format version.
- The export timestamp.
- The Argon2id salt (so the salt cannot be swapped).

Verification: `macksie-core verify` reads the manifest, extracts the
identity's public verifying key (which is in the plaintext manifest),
and checks the signature. It then reads every object file in the
archive, computes its BLAKE3 hash, and compares against the manifest.
No decryption is required — the hashes are over the ciphertext bytes.

### 2.6 Vault object format (`.mvo`)

Vault objects in the archive use the same format as H-06 §3.1:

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

Objects with `visibility = Public` are stored as raw bytes with no
encryption envelope (the magic header is absent). The manifest
records their classification as `vault-public` so the importer knows
to write them without the `.mvo` decryption path.

---

## 3. The manifest schema

```json
{
  "format_version": 1,
  "min_import_version": 1,
  "identity": "maxwell.macksie.com",
  "node_name": "megadesk",
  "display_name": "Maxwell",
  "exported_at_unix": 1754144400,
  "exported_by_device": "desktop-uuid-xxxx",
  "signing_public_key_base64": "<base64 Ed25519 verifying key>",
  "argon2id_salt_base64": "<base64 32-byte salt>",
  "argon2id_params": {
    "memory_kib": 65536,
    "iterations": 3,
    "parallelism": 4
  },
  "objects": [
    {
      "path": "identity/identity.json.enc",
      "classification": "identity",
      "hash_blake3": "<hex>",
      "size_bytes": 312,
      "encryption": "aes-256-gcm-passphrase-v1",
      "key_id": "export-passphrase"
    },
    {
      "path": "keys/signing_key.enc",
      "classification": "key-material",
      "hash_blake3": "<hex>",
      "size_bytes": 128,
      "encryption": "aes-256-gcm-passphrase-v1",
      "key_id": "export-passphrase"
    },
    {
      "path": "vault/550e8400-e29b.mvo",
      "classification": "vault-private",
      "hash_blake3": "<hex>",
      "size_bytes": 45678,
      "encryption": "aes-256-gcm-v1 (H-06 per-object)",
      "key_id": "vmk-wrapped-cek"
    },
    {
      "path": "vault/6ba7b810-9dad.mvo",
      "classification": "vault-public",
      "hash_blake3": "<hex>",
      "size_bytes": 102400,
      "encryption": "none",
      "key_id": null
    },
    {
      "path": "kin/events.json.enc",
      "classification": "kin",
      "hash_blake3": "<hex>",
      "size_bytes": 8901,
      "encryption": "aes-256-gcm-passphrase-v1",
      "key_id": "export-passphrase"
    },
    {
      "path": "continuity/ledger.json.enc",
      "classification": "continuity",
      "hash_blake3": "<hex>",
      "size_bytes": 23456,
      "encryption": "aes-256-gcm-passphrase-v1",
      "key_id": "export-passphrase"
    },
    {
      "path": "continuity/checkpoints.json.enc",
      "classification": "continuity",
      "hash_blake3": "<hex>",
      "size_bytes": 1234,
      "encryption": "aes-256-gcm-passphrase-v1",
      "key_id": "export-passphrase"
    },
    {
      "path": "guardian/shards.json.enc",
      "classification": "guardian",
      "hash_blake3": "<hex>",
      "size_bytes": 2048,
      "encryption": "aes-256-gcm-passphrase-v1",
      "key_id": "export-passphrase"
    }
  ],
  "summary": {
    "identity_records": 1,
    "key_material_records": 4,
    "vault_private_objects": 42,
    "vault_public_objects": 3,
    "kin_events": 87,
    "continuity_events": 156,
    "continuity_checkpoints": 5,
    "continuity_tombstones": 2,
    "guardian_shards": 5,
    "attachments": 0
  },
  "export_warnings": [
    "2 in-flight messages were queued but not delivered; they are included in kin/events.json.enc with status 'queued'"
  ]
}
```

### 3.1 Classifications

| Classification | What it covers | Encrypted? |
|---|---|---|
| `identity` | identity.json, device.json | yes (passphrase) |
| `key-material` | signing key, exchange key, vault_keys.json | yes (passphrase) |
| `vault-private` | Encrypted Vault objects (`.mvo`) | yes (H-06 per-object CEK) |
| `vault-public` | Public Vault objects (raw bytes) | no |
| `vault-index` | vault_index.json | yes (passphrase) |
| `kin` | Kin events (grants, revocations, relationships) | yes (passphrase) |
| `continuity` | Continuity events, manifests, tombstones, checkpoints | yes (passphrase) |
| `guardian` | Guardian shard records and receipts | yes (passphrase) |
| `attachment` | Reserved for future Ward data | yes (passphrase) |

### 3.2 Forward compatibility

- `format_version` is the version of this specification that
  produced the archive. The current value is `1`.
- `min_import_version` is the lowest format version an importer
  must support to consume this archive. For v1.0 archives, this is
  `1`.
- An importer MUST accept any archive whose `format_version` is ≤
  the importer's `max_supported_version`.
- An importer MUST reject (with a clear error) any archive whose
  `format_version` is > the importer's `max_supported_version`,
  telling the user to upgrade.
- Unknown classifications in the `objects` array are preserved
  byte-for-byte into an `unknown/` directory on import. They are
  listed in the post-import honest-state output but not interpreted.
- New optional fields may be added to the manifest in future
  versions. Importers MUST ignore unknown top-level fields.
- The `objects` array may contain new classifications in future
  versions. Importers MUST preserve them, not discard them.

---

## 4. The CLI

Three subcommands on the existing `macksie-core` binary.

### 4.1 `export`

```
macksie-core export --out <path> --passphrase <env>
```

| Flag | Required | Description |
|---|---|---|
| `--out <path>` | yes | Output file path. Must end in `.macksie`. Parent directory must exist. |
| `--passphrase <env>` | yes | Name of the environment variable holding the passphrase (e.g. `MACKSIE_EXPORT_PASSPHRASE`). The passphrase itself is never a CLI argument (avoids shell history). |
| `--state-dir <path>` | no | Override `~/.config/macksie/`. Useful for testing. |
| `--include-public` | no | Include public Vault objects. Default: yes. |
| `--exclude-attachments` | no | Exclude attachment directory. Default: yes (v1.0 has none). |

**Behavior:**

1. Acquire a read lock on the Keep's state directory (blocks if
   another export or import is in progress).
2. Signal the running Keep to **pause writes** (the Keep enters a
   brief quiescent state: in-flight requests complete, new writes are
   queued). If the Keep is not running, export proceeds directly.
3. Read every state file: identity, device, keys, vault index, vault
   objects, vault key index, kin events, continuity ledger,
   continuity checkpoints, guardian shards.
4. Derive the export wrapper key from the passphrase via Argon2id.
5. Encrypt every `.enc` file with AES-256-GCM using the wrapper key.
6. Copy Vault objects as-is (already encrypted).
7. Build the manifest: compute BLAKE3 hash of every object, record
   classification, size, encryption, key_id.
8. Sign the manifest with the identity's Ed25519 signing key.
9. Write the tar archive: manifest.json, manifest.sig, then all
   objects in the directory layout above.
10. Compress with zstd level 3.
11. Release the Keep from quiescent state.
12. Print the honest-state output (see §7).

**Exit codes:**

| Code | Meaning |
|---|---|
| 0 | Success |
| 1 | Partial failure (some objects could not be exported; see stdout) |
| 2 | Passphrase environment variable not set or empty |
| 3 | State directory not found or unreadable |
| 4 | Could not acquire state lock |
| 5 | Signing key not found |
| 10 | Internal error |

### 4.2 `verify`

```
macksie-core verify <archive>
```

| Argument | Required | Description |
|---|---|---|
| `<archive>` | yes | Path to the `.macksie` file. |

**Behavior:**

1. Decompress and extract the archive to a temporary directory.
2. Read `manifest.json` and `manifest.sig`.
3. Extract the `signing_public_key_base64` from the manifest.
4. Verify the Ed25519 signature of `manifest.json` against
   `manifest.sig`.
5. For every object in the manifest's `objects` array:
   a. Read the file at the declared `path`.
   b. Compute its BLAKE3 hash.
   c. Compare against the declared `hash_blake3`.
6. Report results (see §7).

**Important:** `verify` does NOT decrypt anything. It does NOT
require the passphrase. It proves that the archive has not been
tampered with since it was signed, and that the signer held the
identity's private key at export time.

**Exit codes:**

| Code | Meaning |
|---|---|
| 0 | All hashes match, signature valid |
| 1 | Signature verification failed |
| 2 | One or more hash mismatches |
| 3 | Archive is corrupt (zstd or tar error) |
| 4 | Manifest is missing or malformed |
| 10 | Internal error |

### 4.3 `import`

```
macksie-core import <archive> --passphrase <env>
```

| Flag | Required | Description |
|---|---|---|
| `<archive>` | yes | Path to the `.macksie` file. |
| `--passphrase <env>` | yes | Name of the environment variable holding the passphrase. |
| `--state-dir <path>` | no | Override `~/.config/macksie/`. |
| `--target <fresh|overwrite>` | no | `fresh` (default) requires the state directory to be empty or absent. `overwrite` replaces an existing state directory (after creating a pre-import backup). |
| `--dry-run` | no | Verify and decrypt but do not write to the state directory. |

**Behavior:**

1. Run `verify` internally (steps 1–6 above). Abort on failure.
2. Derive the export wrapper key from the passphrase via Argon2id
   (using the salt and params from the manifest).
3. Decrypt every `.enc` file. If any decryption fails (wrong
   passphrase), abort with exit code 6 and a clear message.
4. If `--target fresh`: verify the state directory is empty or
   absent. If it contains data, abort with exit code 7.
5. If `--target overwrite`: create a pre-import backup at
   `~/.local/share/macksie/backups/pre-import-<timestamp>.tar.zst`.
6. Write identity, device, keys, vault index, vault key index, kin
   events, continuity ledger, continuity checkpoints, guardian
   shards to the state directory.
7. Write Vault objects to `vault_files/` (they are already in the
   correct on-disk format from H-06).
8. Set file permissions: 0600 on all key files and encrypted
   objects, 0700 on directories.
9. Print the honest-state output (see §7).

**Exit codes:**

| Code | Meaning |
|---|---|
| 0 | Success |
| 1 | Partial import (some objects could not be written; see stdout) |
| 2 | Passphrase environment variable not set or empty |
| 3 | Archive not found or unreadable |
| 4 | Archive verification failed (signature or hash) |
| 5 | Archive format version not supported |
| 6 | Decryption failed (wrong passphrase) |
| 7 | State directory is not empty (use `--target overwrite`) |
| 8 | Pre-import backup failed |
| 10 | Internal error |

---

## 5. The migration story

### 5.1 Machine A → Machine B, zero data loss

**On machine A (source):**

1. The user runs `macksie-core export --out ~/export.macksie --passphrase MACKSIE_EXPORT_PASSPHRASE`.
2. The Keep is paused briefly (step 2 in §4.1). In-flight messages
   are **not dropped** — they are recorded in the Kin events file
   with status `queued` and included in the export. The
   `export_warnings` array in the manifest lists them.
3. The archive is written to disk.
4. The Keep resumes.

**Transfer:**

5. The user copies `export.macksie` to machine B by any means:
   USB drive, Tailscale file share, `scp`, AirDrop. The archive is
   encrypted and signed; the transport does not need to be trusted.

**On machine B (destination):**

6. The user installs Macksie and runs `macksie-core import ~/export.macksie --passphrase MACKSIE_EXPORT_PASSPHRASE`.
7. The import writes the full state directory.
8. The user starts the Keep on machine B.
9. The Keep issues a signed continuity event of type `Recovery`:
   "this device is now the active device for this identity." The
   event propagates through Kin to all peers.
10. Peers update their device records. The old device (machine A) is
    still recognized by peers that have not yet received the
    recovery event — but once they do, machine A's device key is
    marked as superseded.

### 5.2 What happens to in-flight state

| State | During export | After import |
|---|---|---|
| In-flight messages (sent but not acknowledged) | Recorded in Kin events with status `queued`. Included in archive. | Re-queued on machine B's Keep for delivery. |
| Pending grant proposals (sent but not accepted) | Recorded in Kin events with status `proposed`. | Restored as-is. The recipient's response will arrive at machine B. |
| Pending guardian shard deliveries | Recorded in guardian/shards.json with status `pending`. | Restored. If the guardian's node is reachable from machine B, delivery resumes. |
| Continuity ledger | Exported in full (all events, manifests, tombstones, checkpoints). | Restored in full. The Merkle roots match machine A's at export time. |
| Mesh peer cache | **Not exported.** Machine B discovers peers fresh via Beacon. | New mesh discovery runs on first boot. |
| Bearer tokens, session state | **Not exported.** These are platform secrets, not identity state. | Machine B generates fresh tokens. |

### 5.3 Identity continuity

The identity's Ed25519 signing key is the same on machine A and
machine B. The identity string (`maxwell.macksie.com`) is the same.
Peers see no discontinuity: the recovery event tells them the device
changed, but the identity did not. Grants, relationships, and
authorizations continue without re-issuance.

### 5.4 Machine A after migration

Machine A is not automatically shut down. If the user continues
running the Keep on machine A, two devices will briefly hold the
same identity. The continuity ledger handles this: the recovery
event from machine B supersedes machine A's device key. Machine A
can still read its local state but cannot publish new state that
peers will accept (once they receive the recovery event).

The honest recommendation, shown in the post-export output, is:

> "Export complete. If you are migrating to a new machine, stop the
> Keep on this machine to avoid a split-brain."

---

## 6. The rollback story

### 6.1 Rolling back to a previous export

**Scenario:** The user exported at time T1. Between T1 and T2,
something went wrong (corrupt data, bad migration, user error). The
user wants to restore the T1 state.

1. The user stops the Keep.
2. The user runs `macksie-core import export-T1.macksie --passphrase MACKSIE_EXPORT_PASSPHRASE --target overwrite`.
3. The import creates a pre-import backup of the current (T2) state
   at `~/.local/share/macksie/backups/pre-import-<timestamp>.tar.zst`.
4. The T1 archive is restored.
5. The user starts the Keep.

### 6.2 What happens to T2-only data

Data that existed at T2 but not at T1 is **not silently deleted**.
The pre-import backup preserves it. Additionally, the import
process creates an **orphan record**:

```
~/.local/share/macksie/orphans/<timestamp>/
  orphan_manifest.json    ← lists every object that existed at T2
                             but not in the T1 archive
  kin/                    ← T2-only Kin events
  continuity/             ← T2-only continuity events
  vault/                  ← T2-only Vault objects
```

The orphan manifest is a JSON file:

```json
{
  "orphaned_at_unix": 1754144400,
  "source": "pre-import backup of T2 state",
  "rolled_back_to": "export-T1.macksie (exported 2026-07-30T12:00:00Z)",
  "orphaned_objects": [
    {
      "path": "kin/events.json",
      "classification": "kin",
      "note": "12 Kin events issued after T1 export"
    },
    {
      "path": "vault/abc123.mvo",
      "classification": "vault-private",
      "note": "Vault object uploaded after T1 export"
    }
  ],
  "recovery_instructions": "To recover orphaned data, manually review the orphan directory and re-import specific objects using macksie-core import-object (future tool, v1.1)."
}
```

### 6.3 Continuity after rollback

The continuity ledger is restored to its T1 state. Events that
occurred between T1 and T2 are in the orphan record but not in the
active ledger. This means:

- Tombstones issued between T1 and T2 are not active. Resources
  that were deleted between T1 and T2 reappear.
- Grants issued between T1 and T2 are not active. They are in the
  orphan record and can be re-issued manually.
- The continuity ledger's Merkle roots revert to T1 values. Peers
  that received T2 events will see the rollback as a **fork** in
  the ledger. The recovery event issued on the rolled-back node
  resolves the fork: peers accept the rolled-back node's ledger as
  authoritative (the identity's signing key says so).

### 6.4 What is NOT rolled back

- **Guardian shards.** Guardians still hold their shards. The
  rollback does not revoke or re-issue shards. If the VMK was
  rotated between T1 and T2, the T1 archive contains the T1 VMK,
  and guardians' shards still correspond to the T1 VMK (they were
  issued at identity creation, which predates T1).
- **Peer state.** Peers that received T2 events retain them. The
  rollback does not reach into peers to delete T2 data. The honest
  disclaimer says: "Peers may still hold data you created after the
  export. This rollback affects only your local node."

---

## 7. The threat model

### 7.1 Attacker capabilities

| Attacker has... | Can learn | Can do | Cannot do |
|---|---|---|---|
| **Archive file only** (no passphrase, no key) | Identity string, node name, display name, export timestamp, number of objects per classification, file sizes | Verify the signature (confirms the identity held the signing key at export time) | Decrypt any content, read filenames, read relationships, read messages, impersonate the identity |
| **Passphrase only** (no archive) | Nothing | Nothing | — |
| **Archive + passphrase** (no identity key on a live node) | Everything in the archive: files, relationships, grants, continuity events, guardian shard metadata | Restore the identity on a new machine, decrypt all Vault objects, read all Kin events | Impersonate the identity to peers who have already received a newer recovery event (the continuity ledger rejects superseded devices) |
| **Archive + passphrase + a live network position** | Same as above, plus can attempt to publish events to peers | Restore and operate the identity from a new machine | Impersonate to peers who have received a revocation of this device's key (the attacker would need to race the recovery event) |

### 7.2 Specific threats

| Threat | Mitigation |
|---|---|
| Archive file stolen from disk / USB / cloud backup | All sensitive content is encrypted with passphrase-derived key. Attacker learns only metadata counts and sizes. |
| Passphrase brute-force | Argon2id with `m=65536, t=3, p=4` makes each attempt expensive (~200ms on modern CPU). A strong passphrase (≥16 characters) is effectively unbreakable. |
| Passphrase shoulder-surfed during export | Passphrase is read from an environment variable, never echoed to the terminal. The CLI prompt uses `read -s`. |
| Attacker modifies archive in transit | Ed25519 signature over the manifest + BLAKE3 hashes of every object. `verify` catches any modification. |
| Attacker replays an old archive to restore a superseded identity | The continuity ledger on peers tracks device epochs. An old archive's device key may be superseded. The import succeeds locally but the node cannot publish to peers that have moved on. |
| Attacker with passphrase restores archive on their own machine | They get a local copy of the user's state. They cannot impersonate to peers without also controlling the network path (the recovery event mechanism limits this). |
| Storage peer obtains the archive | Vault objects are already encrypted (H-06). The key index is passphrase-wrapped. The storage peer cannot decrypt anything — the storage/content-access separation is preserved. |
| Guardian shard data leaked from archive | Guardian shards are wrapped with the guardian's X25519 key (from the guardian ceremony). Even if the archive is decrypted, the shard itself is opaque without the guardian's device key. |

### 7.3 What the archive does NOT contain

| Excluded | Why |
|---|---|
| Bearer tokens (local API auth) | Platform secrets, not identity state. Regenerated on each machine. |
| Mesh peer cache | Machine-specific network state. Discovered fresh via Beacon. |
| Systemd unit files | Platform configuration, not identity state. |
| `core.json` (Keep configuration) | Machine-specific (ports, paths). The user reconfigures on the new machine. |
| `RUST_BACKTRACE` and debug flags | Operational settings, not identity state. |
| Plaintext key material | Keys are always wrapped by the passphrase-derived key. |

---

## 8. The honest-state surface

### 8.1 Export — success

```
Export complete.
  Identity:     maxwell.macksie.com
  Archive:      /home/maxwell/export.macksie
  Size:         47.3 MiB
  Objects:      42 private vault, 3 public vault, 87 kin events,
                156 continuity events, 5 checkpoints, 2 tombstones,
                5 guardian shards
  Signature:    ✓ valid (Ed25519, identity signing key)
  Warnings:     2 in-flight messages queued (included in archive)

  If you are migrating to a new machine, stop the Keep on this
  machine to avoid a split-brain.
```

### 8.2 Export — partial failure

```
Export completed with warnings.
  Identity:     maxwell.macksie.com
  Archive:      /home/maxwell/export.macksie
  Size:         46.1 MiB
  Objects:      40 of 42 private vault objects exported
                3 public vault, 87 kin events, 156 continuity events
  Failed:       2 vault objects could not be read:
                  - vault_files/abc123 (I/O error: permission denied)
                  - vault_files/def456 (I/O error: file not found)
  Signature:    ✓ valid (covers exported objects only)

  The archive is valid but incomplete. The 2 failed objects are
  NOT in the archive. Check disk permissions and re-run.
```

Exit code: 1.

### 8.3 Export — guardian shard warning

```
Export complete.
  ...
  Guardian:     3 of 5 guardian shards exported
                (shards for carol.macksie.com and dave.macksie.com
                 are pending — their nodes were offline)

  The archive contains the shards that were locally available.
  Missing guardian shards do not affect restore — your VMK backup
  in the archive is sufficient for decryption.
```

### 8.4 Verify — success

```
Archive verified.
  Identity:     maxwell.macksie.com
  Exported:     2026-08-02T14:30:00Z
  Format:       v1
  Signature:    ✓ valid
  Objects:      98/98 hashes match
  Integrity:    ✓ no tampering detected
```

### 8.5 Verify — failure

```
Archive verification FAILED.
  Identity:     maxwell.macksie.com
  Signature:    ✗ INVALID (signature does not match manifest)

  Do NOT import this archive. It may have been tampered with.
```

Or:

```
Archive verification FAILED.
  Identity:     maxwell.macksie.com
  Signature:    ✓ valid
  Objects:      97/98 hashes match
  Mismatch:     vault/550e8400-e29b.mvo
                expected: a1b2c3d4...
                actual:   f5e6d7c8...

  The archive signature is valid but one or more objects have
  been modified since export. Do NOT import without investigation.
```

### 8.6 Import — success

```
Import complete.
  Identity:     maxwell.macksie.com
  State dir:    ~/.config/macksie/
  Objects:      42 private vault, 3 public vault, 87 kin events,
                156 continuity events, 5 checkpoints, 2 tombstones,
                5 guardian shards
  Continuity:   Merkle roots match export-time checkpoint ✓

  Start the Keep to resume operation:
    systemctl --user start macksie-core

  A recovery event will be issued to your peers on first boot.
```

### 8.7 Import — wrong passphrase

```
Import FAILED.
  Decryption failed for keys/signing_key.enc:
    AES-256-GCM authentication tag mismatch.

  The passphrase is wrong, or the archive is corrupt.
  No data was written to the state directory.
```

Exit code: 6.

### 8.8 Import — rollback with orphans

```
Import (rollback) complete.
  Identity:     maxwell.macksie.com
  Restored to:  export-T1.macksie (exported 2026-07-30T12:00:00Z)
  Pre-import backup: ~/.local/share/macksie/backups/pre-import-20260802.tar.zst

  Orphaned objects (existed before rollback, not in T1 archive):
    12 Kin events
    3 Vault objects
    8 continuity events
  Orphan record: ~/.local/share/macksie/orphans/20260802T143000Z/

  ⚠ Peers may still hold data you created after the T1 export.
    This rollback affects only your local node.
```

---

## 9. The test suite

All tests are integration tests that exercise the full export →
verify → import pipeline. They run against a temporary state
directory with synthetic identity data.

### 9.1 Named tests

| # | Test name | Description |
|---|---|---|
| 1 | `export_import_roundtrip_preserves_identity` | Export a populated state directory, import into a fresh directory, verify the identity record, signing key, and device record are byte-identical. |
| 2 | `export_import_roundtrip_preserves_vault` | Export with private and public Vault objects, import, verify every object's bytes and metadata match the original. |
| 3 | `export_import_roundtrip_preserves_kin_ledger` | Export with grants, revocations, and relationships, import, verify the Kin ledger authorizes the same requests and denies the same requests as the original. |
| 4 | `export_import_roundtrip_preserves_continuity` | Export with events, manifests, tombstones, and checkpoints, import, verify the Merkle roots match and no tombstoned resource is resurrected. |
| 5 | `verify_detects_single_byte_tamper` | Export, flip one byte in a Vault object inside the archive, run `verify`, expect exit code 2 and a message naming the tampered object. |
| 6 | `verify_detects_manifest_signature_tamper` | Export, flip one byte in `manifest.sig`, run `verify`, expect exit code 1 and "signature INVALID". |
| 7 | `import_wrong_passphrase_fails_cleanly` | Export with passphrase "correct-horse", import with passphrase "wrong-horse", expect exit code 6 and no data written to the state directory. |
| 8 | `export_partial_failure_is_verifiable` | Simulate a Vault object I/O error mid-export (make one file unreadable), verify the resulting partial archive still passes `verify` (hashes match for exported objects, warnings listed in manifest). |
| 9 | `rollback_preserves_t1_state_and_orphans_t2` | Export at T1, create new Kin events and Vault objects, export at T2, import T1 with `--target overwrite`, verify T1 state is restored and T2-only data appears in the orphan directory. |
| 10 | `import_rejects_unsupported_format_version` | Construct a manifest with `format_version: 999`, run `import`, expect exit code 5 and a message telling the user to upgrade. |
| 11 | `export_excludes_platform_secrets` | Export, inspect the archive contents, verify that bearer tokens, mesh peer cache, `core.json`, and systemd unit files are absent. |
| 12 | `import_sets_correct_file_permissions` | Import into a fresh directory, verify all key files are 0600, all directories are 0700, and the vault index is 0600. |
| 13 | `export_preserves_guardian_shards` | Export with 5 guardian shards (3 accepted, 2 pending), import, verify all 5 shard records are present with their original status. |
| 14 | `import_fresh_refuses_nonempty_directory` | Run `import --target fresh` against a state directory that already contains data, expect exit code 7. |
| 15 | `verify_without_passphrase_succeeds` | Run `verify` on a valid archive without providing any passphrase, expect exit code 0 (verify does not decrypt). |
| 16 | `export_quiesces_keep_during_snapshot` | Start a mock Keep that accepts a pause signal, run export, verify the Keep received the pause signal and resumed after export completed. |
| 17 | `forward_compatible_unknown_classification_preserved` | Construct an archive with `format_version: 1` containing an object with `classification: "future-ward"`, import with a v1.0 importer, verify the object is preserved in `unknown/` and listed in the post-import output. |
| 18 | `storage_peer_cannot_decrypt_from_archive` | Export, give the archive to a test harness that has only `backup.fragment.store` capability, verify it cannot extract any plaintext from the archive (the passphrase is required, and the Vault objects are already encrypted). |

### 9.2 Test infrastructure

All tests use:
- `tempfile::tempdir()` for isolated state directories.
- A synthetic Ed25519 signing key generated at test start.
- A fixed passphrase from an environment variable
  (`MACKSIE_TEST_PASSPHRASE`).
- The real `export`, `verify`, and `import` code paths (no mocks
  of the crypto layer).

---

## 10. Interoperability with existing systems

### 10.1 Replicator (core/src/replicator.rs)

The export format interoperates with the existing replication
pipeline as follows:

- Vault objects in the archive are the **owner's sealed copies**
  (ciphertext + nonce + tag in the `MACKVO1` format from H-06).
  They are NOT the opaque fragments distributed to storage peers.
- The object keys and nonces are in the vault key index
  (`vault_keys.json.enc`), wrapped by the VMK.
- A storage peer receiving an export fragment (if someone were to
  re-distribute from the archive) still cannot decrypt: the
  fragments in the archive are the full ciphertext, not the
  erasure-coded shards. The erasure coding happens at replication
  time, not at export time.

### 10.2 Continuity ledger (core/src/continuity.rs)

- The export includes the full continuity ledger: all accepted
  events, resource manifests, tombstones, and checkpoints.
- The checkpoint's Merkle roots are included and verified on
  import. If the restored ledger's computed roots do not match
  the checkpoint's roots, the import warns (but does not fail —
  the mismatch may be legitimate if the checkpoint was taken at a
  different point than the export).
- Tombstones are preserved. A tombstoned resource stays tombstoned
  after import — no resurrection.

### 10.3 Guardian ceremony (docs/GUARDIAN_CEREMONY_DESIGN.md)

- The export includes the guardian shard records (shard index,
  threshold, total, guardian identity, wrapped shard bytes,
  receipts).
- On import, the guardian shard records are restored. The
  guardians themselves are not notified of the import (no Kin
  message is sent).
- If the user has a paper backup of the VMK, the export is
  redundant for recovery purposes — but still valuable for
  migration.

### 10.4 Killer demo (docs/THE_KILLER_DEMO.md)

The export tooling does not conflict with the killer demo:

- The CLI is a separate subcommand, not visible in the Kingdom UI.
- The export does not modify any Ward data.
- The export does not touch the Kingdom fork, the Manor assets, or
  any in-world surface.
- The 15-beat demo walk does not trigger or require the export
  tooling.

---

## 11. Acceptance criteria

- [ ] `macksie-core export` produces a valid `.macksie` archive from
      a populated state directory.
- [ ] `macksie-core verify` confirms signature and hashes without
      the passphrase.
- [ ] `macksie-core import` restores a fresh state directory that
      produces identical authorization decisions.
- [ ] Tampering with any object in the archive is detected by
      `verify`.
- [ ] A wrong passphrase produces a clean failure with no partial
      writes.
- [ ] A partial export (some objects failed) is still verifiable
      and importable (for the objects that succeeded).
- [ ] Rollback to a previous export preserves the rolled-back state
      and creates an orphan record for the superseded data.
- [ ] The archive contains no platform secrets (bearer tokens,
      mesh cache, core.json).
- [ ] File permissions after import are 0600 for keys and 0700 for
      directories.
- [ ] All 18 tests in §9 pass.
- [ ] Storage / content access / recovery separation is preserved:
      a storage peer with the archive cannot decrypt.
- [ ] `scripts/prime-directive.sh 10` still passes after this
      tooling lands.
- [ ] No unsafe code added. No TODO comments.
- [ ] The killer demo still works.

---

## 12. Open questions for Maxwell

1. **Passphrase strength enforcement**: should the CLI reject
   passphrases shorter than N characters, or trust the user?
   Recommendation: warn at <12 characters, reject at <8.

2. **Archive compression**: zstd level 3 is the default. Should
   there be a `--compress-level` flag for users who want smaller
   archives at the cost of export speed?

3. **Export scheduling**: should the Keep support a scheduled
   automatic export (e.g., weekly), or is manual-only the right v1.0
   posture?

4. **Orphan recovery UX**: the orphan record in §6.2 says "manually
   review and re-import." Should v1.1 include a
   `macksie-core import-object` tool that lets the user selectively
   re-import orphaned objects?

5. **Paper backup interop**: if the user has a paper backup of the
   VMK, should the export include a machine-readable representation
   of the VMK (encrypted with the passphrase) so the paper backup
   is not the only recovery path?

---

## 13. What is deliberately NOT built

- **Incremental export.** Every export is a full snapshot. Delta
  exports are a v1.1 optimization.
- **Cloud upload.** The archive is a local file. Uploading to S3,
  B2, or Nextcloud is the user's choice and responsibility.
- **Cross-identity merge.** You cannot merge two identities'
  archives into one. One archive = one identity.
- **Live migration.** The Keep pauses during export. Zero-downtime
  migration is out of scope for v1.0.
- **Automatic rollback.** The user must explicitly invoke the
  import command with the old archive. The Keep does not
  auto-detect corruption and roll back.
- **Archive encryption without passphrase.** There is no
  key-file-only mode. The passphrase is the sole protector of the
  archive's sensitive content. This keeps the threat model simple.
