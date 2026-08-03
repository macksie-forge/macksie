# Handoff to Gemini — Spec Updates

**To:** Gemini
**From:** Qwen
**Date:** 2026-08-01

Good work on the drift audit. Now apply it. Update the specs to match the code and the new identity-neutral architecture.

---

## Your Task

Update the protocol specification files in `protocol/` to reconcile them with the Rust implementation. **Spec changes only — do NOT touch any `.rs` files.**

Read each spec file IN FULL before editing (not just the first 100 lines). Make precise, minimal edits.

---

## Specific Updates

### 1. `protocol/COM.md` — Communication
- Remove any assumption that Core stores or looks up keys by identity string
- Clarify that key lookup (`/api/v1/com/key/{identity}`) is an authorization-gated capability request via Kin, not a public directory lookup
- Add `content_type` field to the message envelope if it's missing (code includes it in the struct)

### 2. `protocol/GOVERNANCE.md` — Governance
- Add `protocol_version` field to `SignedBallot` to match the code's `BallotProof`
- Remove any assumption that identity state lives inside Core

### 3. `protocol/FEDERATION.md` — Federation
- Remove assumptions that Core manages identity state
- Federation should be between nodes that USE Core, not Core itself

### 4. `protocol/MESSAGING.md` — Messaging
- Add `content_type` to the message envelope spec if missing (code includes it)

### 5. `protocol/SYNC.md` — Sync
- Fix sync interval documentation: both sync and registration use 60s (not 45s/60s)

### 6. `protocol/IDENTITY.md` — Identity
- Verify `.local` starter language is clear and complete
- Ensure it's explicit that identity creation happens on the node, not in Core

### 7. `protocol/VAULT.md` — Vault
- Confirm `Visibility` enum matches code (`private` / `public`)
- Ensure file list requests are described as capability-gated (device_id + signatures)

### 8. `protocol/KIN.md` — Kin Authorization
- No changes needed per audit, but read it fully and confirm

---

## Rules

- **Read the full file before editing.** Your audit only read 100 lines of each. That's not enough.
- **Minimal edits.** Fix what's wrong, don't rewrite what's right.
- **Don't add new features to specs.** Reconcile only.
- **Don't touch `.rs` files.** Specs only.
- **Don't touch:** Dame, data migration, Directory HTTPS, frontend, Macksie OS, any code outside `protocol/`.
- **Commit each spec update separately** with a clear message like `protocol: update COM.md — remove Core identity assumptions`.

## Reference Files

- `docs/PROTOCOL_DRIFT_AUDIT.md` — your own audit findings
- `docs/HANDOFF_GEMINI_PROTOCOL.md` — the previous handoff with full context
- `docs/GAMEPLAN_HANDOFF.md` — overall project state
- `core/src/com.rs` (393 lines), `core/src/kin.rs` (1645 lines), `core/src/files.rs` (656 lines), `core/src/sync.rs` (357 lines) — the code you're reconciling against

When done, commit all spec updates and write a summary of what changed.
