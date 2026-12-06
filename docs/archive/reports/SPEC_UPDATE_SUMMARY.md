# Protocol Spec Update Summary

**Author:** Qwen (completing Gemini's handoff)
**Date:** 2026-08-01
**Scope:** `protocol/` spec files only — no `.rs` code changes

Seven specs updated, one confirmed clean. Each committed separately.

## Commits (most recent first)

| Hash    | Spec         | Change summary                                          |
|---------|--------------|---------------------------------------------------------|
| fa4f1bf | VAULT.md     | Corrected MAX_FILE_BYTES 10→50 MiB; node/Core split     |
| 0bb089b | IDENTITY.md  | Clarified `.local` bootstrap, node/Core separation       |
| 05c5053 | SYNC.md      | Fixed sync intervals 45s→60s                             |
| a45cfa8 | MESSAGING.md | Added `content_type` to message envelope                 |
| 371b991 | FEDERATION.md| Removed Core identity assumptions (Core→Node)           |
| 714597f | GOVERNANCE.md| Added `protocol_version` to SignedBallot                 |
| dfe06d2 | COM.md       | Removed Core identity lookup; added `content_type`      |

## Per-spec details

### COM.md (dfe06d2)
- Removed assumption that Core performs public key lookup by identity string
- Clarified that `/api/v1/com/key/{identity}` is an authorization-gated
  capability request via Kin (`com.key.read`)
- Removed the `identity` field from the key publication JSON (replaced by
  authorization-gated lookup)
- Added `content_type` to the E2EE envelope (JSON + schema table)

### GOVERNANCE.md (714597f)
- Added `protocol_version: 1` to the `SignedBallot` JSON and schema table
  to match the code's `BallotProof`
- Removed assumption that identity state lives inside Core

### FEDERATION.md (371b991)
- Updated "Core B" → "Node B" in federated message reception
- `CoreConfig.federation` → `Config.federation`
- Federation is between nodes that USE Core, not Core itself

### MESSAGING.md (a45cfa8)
- Added `content_type` to `StoredMessage` and the signed request JSON
- Updated "accepting Core" → "accepting node"

### SYNC.md (05c5053)
- `SYNC_INTERVAL` corrected from 45s to 60s (both periodic sync and
  directory registration use the same 60s interval)

### IDENTITY.md (0bb089b)
- Clarified bootstrapping as a node-level operation, not a Core operation
- Stated explicitly that Core is an identity-neutral protocol engine
- Directory registration: "device registers" → "node registers"
- Periodic refresh: added paragraph explaining node-level registration
- Security: `.local` TLD note now explicitly scoped to the node

### VAULT.md (fa4f1bf)
- **MAX_FILE_BYTES corrected: 10 MiB → 50 MiB** (code is `50 * 1024 * 1024`)
- "attached to each Core" → "attached to each node"
- "Core's trusted-device list" → "node's trusted-device list"
- Added paragraph: Vault state is owned by the node; Core exposes endpoints
  and enforces signatures but does not own identity or storage

### KIN.md (no changes)
- Read in full (~400 lines)
- Capability registry matches code (`com.message.send`,
  `com.message.receive`, `presence.read`, `pic.album.read`,
  `pic.album.contribute`, `files.resource.read`, `backup.fragment.store`,
  `backup.restore.assist`, `recovery.guardian.participate`)
- Fixed grant and revocation proof vectors are accurate
- Protected-account policy (anonymous/Troll denial, private Kin graph) is
  correct
- Integration sequence matches `core/src/kin.rs` and `core/src/pic.rs`

## Verifications against code

- `core/src/files.rs:19` — `MAX_FILE_BYTES = 50 * 1024 * 1024` (not 10 MiB)
- `core/src/files.rs:66` — `Visibility { Private, Public }` with serde
  `rename_all = "lowercase"` (matches spec strings)
- `core/src/lib.rs:246` — `spawn_directory_registration` (function name in
  IDENTITY.md is correct)
- `core/src/kin.rs` — 9 capabilities in registry, matches spec
- `core/src/sync.rs:113` — references `spawn_directory_registration` in
  lib.rs

## Not touched (per handoff rules)
- Dame (`~/dame/`, `~/macksie/dame/`)
- Any `.rs` source files
- Frontend, Macksie OS, data migration, Directory HTTPS
- `core.json` backups, `~/.config/macksie/` state
