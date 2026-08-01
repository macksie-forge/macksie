# Handoff to Gemini — Macksie Protocol Work

**To:** Gemini
**From:** Qwen
**Date:** 2026-08-01

Gemini, you're picking up the protocol spec work. Here's where things stand and what needs doing.

---

## The Big Architectural Shift (READ FIRST)

Maxwell has made a fundamental decision: **Macksie Core must be identity-neutral.**

Core is the protocol engine. It does not know who anyone is. It enforces Kin, routes messages, handles grants/revocations, manages the mesh. That's it.

Maxwell's identity — keys, profile, data — moves to its own node(s) that connect to Core as clients, same as Scarlett's nodes, Dick's nodes, or anyone else's. A VM on megadesk will host the maxwell-node. The Android app, Linux desktop app, and Macksie OS ISO all become thin clients talking to the user's node, which uses Core.

```
Macksie Core (neutral protocol engine, no identity baked in)
    ↑
    ├── maxwell-node (VM on megadesk)
    │     ├── Android app (phone syncs here)
    │     ├── Linux desktop app
    │     └── Macksie OS ISO
    ├── scarlett-node (VM on server)
    ├── dick-node (laptop)
    └── any other node
```

**What this means for protocol work:** the specs and code need to reflect this separation. Identity is not a property of Core — it's a property of nodes that USE Core. Review every spec with this in mind.

**Current state:** Core currently has identity baked in (`~/.config/macksie/identity.json`, `keys.json`, `device.json` sit alongside `core.json`). This needs to be untangled. Do NOT make code changes yet — spec work first.

---

## What Exists

### Protocol Specs (`protocol/`)
Eight spec files, all prose:

| File | Lines | What it covers |
|------|-------|----------------|
| COM.md | ? | Communication — messaging between identities |
| FEDERATION.md | ? | Cross-node federation |
| GOVERNANCE.md | ? | Small Crowns room governance |
| IDENTITY.md | ? | Identity creation, `.local` starters (updated today) |
| KIN.md | ? | Core authorization protocol — grants, revocations, capabilities |
| MESSAGING.md | ? | Message format and routing |
| SYNC.md | ? | Sync protocol between nodes |
| VAULT.md | ? | Encrypted file storage |

### Implementation (`core/src/`)
The code is ahead of the specs in many places:

| File | Lines | Notes |
|------|-------|-------|
| kin.rs | ~966 | Kin protocol — grants, revocations, capabilities, relationships |
| continuity.rs | ~700 | P7 continuity ledger — events, tombstones, checkpoints, Merkle roots |
| replicator.rs | ~930 | P7 replication — compress → AES-256-GCM → XOR 2-of-3 erasure |
| identity.rs | ? | Identity creation — `.local` starters now implemented |
| crypto.rs | ? | Ed25519, encryption |
| server.rs | ~1686 | HTTP server, all routes |
| routes/kin.rs | ~852 | Kin HTTP routes |
| routes/protocol.rs | ~360 | Protocol routes |
| routes/sanctuary.rs | ~271 | Backup routes |

### Key Docs
- `docs/KIN_ARCHITECTURE.md` — full Kin protocol architecture
- `docs/KIN_APP_V1.md` — Kin v1 product design
- `docs/KIN_CONTINUITY_LEDGER_V1.md` — continuity ledger spec
- `docs/KIN_CONTINUITY_LOG_V1.md` — continuity LOG (new, written today — macksie.com as witness)
- `docs/KIN_ATTESTATION_RECOVERY_V1.md` — monthly verification, n-of-m recovery
- `docs/GAMEPLAN_HANDOFF.md` — overall project state (read this too)
- `docs/MASTER_PLAN_V2.md` — consolidated decisions and sequencing

---

## Your Task: Protocol Drift Audit

The previous drift audit was started but never completed. `docs/PROTOCOL_DRIFT_AUDIT.md` does not exist yet. Your job is to create it.

### What was found before (from Gemini's earlier session, in `HANDOFF_TO_QWEN.md`):

| Disagreement | Spec | Code | Fix |
|---|---|---|---|
| **Identity Domain** | `.local` (starter) | `.com` (hardcoded) | **Code was wrong.** Now FIXED — identity creation uses `.macksie.local` starters. |
| **Governance `protocol_version`** | None in `SignedBallot` | In `BallotProof` | **Needs Decision.** Causes total verification failure. |
| **Directory Schema** | `address`, `public_key` | `id`, `tls`, `last_seen` | **Spec was wrong.** Code is ahead. Update spec. |
| **Message `content_type`** | None in envelope | Included in struct | **Spec was wrong.** Code is ahead. Update spec. |
| **Sync Interval** | 45s (sync) / 60s (reg) | Both 60s | **Doc fix.** Documentation nit. |

Three specs were NOT yet audited: **COM, KIN, VAULT**.

### What to do

1. **Finish the drift audit** for COM, KIN, and VAULT — read each spec, read the corresponding code, document every disagreement.
2. **Review the 5 existing findings** — the identity domain fix is done, verify the others are still accurate.
3. **Reconcile with the new architecture** — Core must be identity-neutral. Check every spec for assumptions that identity lives inside Core. Flag them.
4. **Write `docs/PROTOCOL_DRIFT_AUDIT.md`** with all findings, ranked by blast radius (same ranking as before: does it mislead about safety? does it break verification? does it block a milestone?).
5. **Update specs where code is ahead** — Directory schema, message content_type, sync intervals. Don't change code, change specs.

### Rank by blast radius (this was corrected last time — first ranking was inverted)

1. Things that cause total verification failure or mislead about safety
2. Things that break a milestone (phone node, federation, recovery)
3. Things that are wrong but don't block anything today
4. Documentation nits

---

## Important Context

### Kin Protocol (the core of everything)
- Protocol version: 1
- Cryptography: Ed25519 (ed25519_dalek) for signatures
- Core primitives: Grants and Revocations (both signed events)
- Capabilities: ComMessageSend, ComMessageReceive, PresenceRead, PicAlbumRead, PicAlbumContribute, FilesResourceRead, BackupFragmentStore, BackupRestoreAssist, RecoveryGuardianParticipate
- Max text field: 256 bytes, max constraints: 16

### Continuity Ledger (proven 2026-07-31)
- Events, tombstones, checkpoints, Merkle roots
- Three-peer drill passes as unit test + standalone bin + sweep criterion
- macksie.com is a WITNESS to identity events (append-only, public, hash-chained), never a judge
- The operator cannot forge (entries are self-signed), cannot rewrite (hash chain), cannot suppress undetectably (anyone may mirror)

### Hard Constraints (from AGENTS.md — never violate)
- Kin never becomes: public social graph, central identity provider, master family key, surveillance/reputation DB, one-process monolith, blockchain w/ personal content, PoW/token required to communicate, storage botnet
- Storage / content access / recovery are THREE SEPARATE permissions
- Protected-child status is private account policy, never a public label
- Troll mode = pseudonymous; owner link never public
- No cross-identity convergent encryption

### Working Style
- Keep her local — Gemini hangs on internet lookups
- Read the diff, not the summary — agent self-reports have been unreliable
- Don't touch `.rs` files unless absolutely necessary for a verified fix
- If you didn't run it, say you didn't run it

---

## What's NOT Your Scope

- Data migration (Nextcloud retirement) — Qwen is handling
- Drive/backup operations — Qwen is handling
- Directory HTTPS fix — Milestone B, separate task
- Frontend/UI work — separate
- Macksie OS ISO — separate project
- Dame AI — outside Macksie entirely, do not touch

---

## Expected Output

1. `docs/PROTOCOL_DRIFT_AUDIT.md` — complete, all 8 specs audited, ranked findings
2. Updated spec files in `protocol/` where code is ahead (Directory schema, message content_type, sync intervals, identity domain)
3. Annotations in each spec where the identity-neutral architecture creates new drift
4. A summary of what needs code changes vs what needs spec changes vs what needs a decision from Maxwell

Commit everything when done. Tag Maxwell for decisions on anything that needs a human call.
