# Core/Surface Audit Report

## continuity.rs (386 lines)

**Reachable over HTTP today:** No.
**Used internally by:** `core/src/replicator.rs`, `core/src/bin/macksie-continuity-demo.rs`.
**Tests:** 6

### Public API

| Function or type | Signature | What it does |
|---|---|---|
| `EventType` | `pub enum` | Ledger event types. |
| `ErasureParameters` | `pub struct` | Erasure coding parameters. |
| `Event` | `pub struct` | Continuity ledger event. |
| `ResourceManifest` | `pub struct` | Resource manifest metadata. |
| `Tombstone` | `pub struct` | Event tombstone record. |
| `Checkpoint` | `pub struct` | Ledger checkpoint record. |
| `merkle_root` | `pub fn(items: &[String]) -> String` | Computes Merkle root. |
| `ContinuityLedger` | `pub struct` | The ledger implementation. |
| `three_peer_drill` | `pub fn() -> Result<...>` | Three-peer ledger demo. |

### Assessment
This module is a core part of the Kin protocol infrastructure. It is an internal helper for synchronizing state across peers. It should not be exposed directly via HTTP routes; it is used by other internal modules like the replicator.

---

## security_log.rs (147 lines)

**Reachable over HTTP today:** No.
**Used internally by:** Not explicitly referenced in the grep results for internal calls, but it's part of the core infrastructure.
**Tests:** 10

### Public API

| Function or type | Signature | What it does |
|---|---|---|
| `Severity` | `pub enum` | Log entry severity. |
| `NewSecurityEvent` | `pub struct` | New security event. |
| `SecurityEvent` | `pub struct` | Recorded security event. |
| `LedgerError` | `pub enum` | Ledger error type. |
| `VerificationIssue` | `pub struct` | Verification failure issue. |
| `VerificationReport` | `pub struct` | Security verification report. |
| `SecurityLedger` | `pub struct` | Security log ledger. |

### Assessment
This is the internal audit system. It is correctly internal and should never have direct HTTP routes.

---

## backup.rs (140 lines)

**Reachable over HTTP today:** No.
**Used internally by:** `core/src/main.rs`.
**Tests:** 7

### Public API

| Function or type | Signature | What it does |
|---|---|---|
| `IdentityBackup` | `pub struct` | Identity backup structure. |
| `BackupBundle` | `pub struct` | Backup bundle container. |
| `export_backup` | `pub fn(...)` | Exports identity backup. |
| `import_backup_file` | `pub fn(...)` | Imports identity backup. |
| `restore_from_backup` | `pub fn(...)` | Restores from backup. |

### Assessment
This is the backend for user backups. It should absolutely have HTTP routes (e.g., `/api/v1/sanctuary/backup/...`) to allow the Macksie frontend or desktop app to trigger backups/restores, but those routes are not yet implemented.

---

## compress.rs (321 lines)

**Reachable over HTTP today:** No.
**Used internally by:** Not explicitly referenced in internal calls.
**Tests:** 7

### Public API

| Function or type | Signature | What it does |
|---|---|---|
| `BloomFilter` | `pub struct` | Bloom filter implementation. |
| `ContentStore` | `pub struct` | Content storage wrapper. |
| `Delta` | `pub struct` | Delta data structure. |
| `DeltaItem` | `pub struct` | Single delta item. |
| `encode_compact` | `pub fn(...)` | Compact encoding. |
| `decode_compact` | `pub fn(...)` | Compact decoding. |

### Assessment
Internal infrastructure for content compression and delta tracking. Exposing this directly via HTTP would be a security risk.

---

## compute.rs (195 lines)

**Reachable over HTTP today:** No.
**Used internally by:** Not explicitly referenced in internal calls.
**Tests:** 4

### Public API

| Function or type | Signature | What it does |
|---|---|---|
| `ComputeAudience` | `pub enum` | Target compute audience. |
| `ComputeLimits` | `pub struct` | Resource limits for compute. |
| `ComputeOffer` | `pub struct` | Compute resource offer. |
| `ComputeJobRequest` | `pub struct` | Compute job request. |

### Assessment
This seems to be the backend for the AI/compute routing. It should absolutely have HTTP routes for job submission/management, but they are not implemented.

---

## harp.rs (191 lines)

**Reachable over HTTP today:** No.
**Used internally by:** Not explicitly referenced in internal calls.
**Tests:** 4

### Public API

| Function or type | Signature | What it does |
|---|---|---|
| `TrackKind` | `pub enum` | Track type. |
| `SignedTrack` | `pub struct` | Signed music track. |
| `Queue` | `pub struct` | Media queue. |
| `HarpStore` | `pub struct` | Music storage store. |

### Assessment
This is the backend for the Harp Ward (music/media). It needs HTTP routes to function, but they do not exist.

---

## value.rs (200 lines)

**Reachable over HTTP today:** No.
**Used internally by:** Referenced in `core/src/harp.rs`.
**Tests:** 8

### Public API

| Function or type | Signature | What it does |
|---|---|---|
| `Collaborator` | `pub struct` | Content collaborator. |
| `ValueBlock` | `pub struct` | Value split block. |
| `ValueEvent` | `pub struct` | Value payment event. |
| `PaymentRail` | `pub enum` | Supported payment rails. |

### Assessment
Backend for Treasury payments and value splits. Needs HTTP routes but none exist.

---

## replicator.rs (332 lines)

**Reachable over HTTP today:** No.
**Used internally by:** `core/src/continuity.rs`.
**Tests:** 5

### Public API

| Function or type | Signature | What it does |
|---|---|---|
| `OpaqueFragment` | `pub struct` | Encrypted data fragment. |
| `SealedObject` | `pub struct` | Sealed content object. |
| `compress` | `pub fn(...)` | Object compression. |
| `decompress` | `pub fn(...)` | Object decompression. |
| `erasure_encode_2_of_3`| `pub fn(...)` | Erasure coding. |
| `erasure_decode_2_of_3`| `pub fn(...)` | Erasure decoding. |
| `seal_object` | `pub fn(...)` | Seals an object. |
| `reconstruct_object` | `pub fn(...)` | Reconstructs an object. |
| `possession_proof` | `pub fn(...)` | Generates proof of possession. |
| `blake3_hex` | `pub fn(...)` | Generates blake3 hash. |

### Assessment
Core internal infrastructure for object replication, erasure coding, and integrity. Should *not* be exposed via HTTP directly; it's used by other modules that handle authorization.

---

## platform_secret.rs (46 lines)

**Reachable over HTTP today:** No.
**Used internally by:** `core/src/crypto.rs`.
**Tests:** 3

### Public API
*(No complex public structures; uses utility functions)*

### Assessment
Internal helper for secret management (provisioning/lookup). Correctly internal.

---

## resource.rs (107 lines)

**Reachable over HTTP today:** No.
**Used internally by:** Not explicitly referenced in internal calls.
**Tests:** 3

### Public API

| Function or type | Signature | What it does |
|---|---|---|
| `EvidenceState` | `pub enum` | Evidence state enum. |
| `MacksieResourceRef` | `pub struct` | Resource reference. |

### Assessment
Core type definition for resources in the Macksie system. Correctly internal.

---

## key_derivation.rs (107 lines)

**Reachable over HTTP today:** No.
**Used internally by:** `core/src/backup.rs`, `core/src/crypto.rs`.
**Tests:** 2

### Public API
*(No complex public structures; uses constants and helper functions)*

### Assessment
Core cryptography helper for key derivation (Argon2id). Should never be exposed directly via HTTP.

---

## Ward → backend map

| Ward | Canonical status | Core module | HTTP routes today | Gap |
|---|---|---|---|---|
| Manor | LIVE | N/A | Multiple | N/A |
| Plaza | LIVE | N/A | Multiple | N/A |
| Herald | IN DEVELOPMENT | N/A | None | Backend exists but is not routed |
| Portrait | IN DEVELOPMENT | N/A | Multiple | Integration incomplete |
| Court | IN DEVELOPMENT | N/A | Multiple | Integration incomplete |
| Vault | IN DEVELOPMENT | `compress.rs` | None | Backend exists, no routes |
| Sanctuary | IN DEVELOPMENT | `backup.rs` | `/api/v1/files`, `/api/v1/sanctuary/status` | Routes exist, functionality incomplete |
| Beacon | IN DEVELOPMENT | N/A | None | Backend missing |
| Harp | IN DEVELOPMENT | `harp.rs` | None | Backend exists, no routes |
| Ivy | COMING SOON | N/A | None | Backend missing |
| Treasury | COMING SOON | `value.rs` | None | Backend exists, no routes |
| Patronage | COMING SOON | N/A | None | Backend missing |
| Faire | COMING SOON | N/A | None | Backend missing |
| Guild | IN DEVELOPMENT | N/A | `/api/v1/guilds` | Backend missing |
| Melee | IN DEVELOPMENT | N/A | `/api/v1/melee` | Backend missing |
| Sentinel | IN DEVELOPMENT | `security_log.rs`| None | Backend missing |
| Chronicle | IN DEVELOPMENT | `continuity.rs` | None | Backend missing |
| Forge | INTEGRATION IN DEVELOPMENT | N/A | None | Integration missing |

---

## Ward checker parity

`scripts/check-ward-parity.mjs` and `scripts/check-ward-data.sh` (my script) are redundant. `check-ward-parity.mjs` appears to verify the structure and presence of the data, while `check-ward-data.sh` enforces strict field-level consistency between the canonical source and the frontend projection. `check-ward-data.sh` should be the one to survive, as it serves as a strict guard against the exact drift that necessitated this whole task.
