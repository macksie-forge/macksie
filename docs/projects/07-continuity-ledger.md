# Project 7 — Continuity Ledger

**Window:** coder-7 · **Wave:** 3 · **Depends on:** P2 (grant semantics), P3 (key/recovery handling)
**Status:** PENDING

## Mission

Implement the private, per-person continuity ledger in Rust: signed append-only
events, encrypted fragmented replication to trusted peers, Merkle-root
verification, tombstones that never resurrect, and a guardian-threshold
recovery plane. The spec is `docs/KIN_CONTINUITY_LEDGER_V1.md`; the
three-peer drill at the bottom is the acceptance test.

## Where to look

- `docs/KIN_CONTINUITY_LEDGER_V1.md` (spec + 10-step drill), `docs/KIN_APP_V1.md`
  ("Kin private cloud", "Revocation", "Continuous safety"), `docs/MACKSIE_ONE_APP_OS_V1.md`
  ("Kinship Cloud" data/recovery planes), `core/src/backup.rs`,
  `core/src/compress.rs` (existing engines), `core/src/kin.rs` capabilities
  `BackupFragmentStore` / `BackupRestoreAssist` / `RecoveryGuardianParticipate`.
- Note: `dame/replicator.py` is a Python sketch, not the ledger — build the
  real one in Rust under `core/`.

## File ownership

**Yours:** `core/src/continuity.rs` (new), `core/src/replicator.rs` (new),
`core/src/backup.rs`, `core/src/compress.rs`, `core/tests/continuity_*.rs`,
`docs/KIN_CONTINUITY_LEDGER_V1.md` (update with implementation notes).
**Not yours:** Kin authorization semantics, outbox, Wards, auth/token code.

## The five steps

1. **Ledger core.** Canonical Event → Resource Manifest → Tombstone →
   Checkpoint over signed append-only events; deterministic conflict rules;
   Merkle root computation; local persistence with bounded retention.
2. **Fragment + replicate.** Compress → encrypt (fresh per-object key) →
   erasure-code → distribute opaque fragments to 2 peers under signed
   `backup.fragment.store` leases; possession proofs without revealing the
   object. **Test that a storage node never receives the file key.** Storage,
   content access, and recovery stay three separate permissions.
3. **Three-peer drill.** Replicate → take one peer offline → update one
   resource and delete another → degrade redundancy → return the peer →
   prove the valid current resource repairs and redundancy restores.
4. **No-resurrection + no-rogue-state.** Deleted resource does not resurrect;
   a revoked device cannot publish new state; healthy peers converge on
   identical Merkle roots.
5. **Recovery plane.** Simulated guardian threshold (2-of-3) authorizing
   device/root rotation; cooling-off notification; old authorization revoked;
   the new device retrieves encrypted manifests and reconstructs only
   authorized objects.

## Acceptance

The full 10-step drill passes as `cargo test` **and** as a scripted run across
3 real Core processes (`scripts/continuity-demo.sh`). Storage hosts demonstrably
never hold keys. P3's security tests and P2's Kin tests still pass.

## Hand to the swarm

P10 runs your drill across Android + desktop + OS node. P3 needs your
guardian-authorization flow for the recovery plane. P6's "backup/restore of
identity" surface consumes your export/import + redundancy reporting.
