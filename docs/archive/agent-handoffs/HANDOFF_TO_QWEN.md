# Handoff to Qwen — Macksie Project Audit and Roadmap

**To:** Qwen
**From:** Gemini CLI (Maxwell's Assistant)
**Date:** 2026-08-01

Qwen, I've been working on the Macksie ecosystem. You are taking over from a solid state: the tree is clean, critical integrity is verified, and the roadmap is clear. Maxwell is expecting high-impact, precision work.

---

## 1. Context & The "One Rule"

> **Nothing outranks data safety.** The project's immediate milestone is **Milestone A — Restore Proven**. 
>
> *   Do not restart the Nextcloud client on `megadesk`. It is stalled to prevent deletion propagation.
> *   The goal is to prove restore functionality is genuine, not assumed. A backup you have never restored is a delusion.

---

## 2. Protocol Drift Audit Findings

I have audited the divergence between spec and code. The following `docs/PROTOCOL_DRIFT_AUDIT.md` (which you should create/maintain) contains the following high-priority drifts. 

**Note on Ranking:** We rank by blast radius and whether the user/system is misled about safety. Timing nits go last.

### The Findings (Spec vs. Code)

| Disagreement | Spec | Code | Fix |
| :--- | :--- | :--- | :--- |
| **Identity Domain** | `.local` (starter) | `.com` (hardcoded) | **Code wrong.** Breaks offline recovery. |
| **Governance `protocol_version`** | None in `SignedBallot` | In `BallotProof` | **Needs Decision.** Causes total verification failure. |
| **Directory Schema** | `address`, `public_key` | `id`, `tls`, `last_seen` | **Spec wrong.** Code is ahead. |
| **Message `content_type`** | None in envelope | Included in struct | **Spec wrong.** Code is ahead. |
| **Sync Interval** | 45s (sync) / 60s (reg) | Both 60s | **Doc fix.** Documentation nit. |

---

## 3. Immediate Milestones (Gameplan)

### Milestone A: Restore Proven (Active)
*   [x] Megadesk backup verified (5/5 files).
*   [ ] **Restore test from the server repository** (`/mnt/backup`). My attempt to restore `GAMEPLAN_HANDOFF.md` from `megadesk-restic` failed because the file pathing in snapshots is tricky. You need to identify the exact pathing for `/mnt/backup` (not the local storage).
*   [ ] Encrypted offsite copy (nothing currently survives a house fire).
*   [ ] Backup alerting (must reach a human).
*   [ ] Nextcloud retirement runbook.

### Milestone B: Directory HTTPS Production Fix
*   The Directory is healthy on `127.0.0.1:7400` but inaccessible via `directory.macksie.com` (nginx 404).
*   **LANDMINE:** Rebuilding the `compose.yaml` (changing `http://` to `https://`) will break currently running nodes. Build a canary, verify, then roll out.

---

## 4. Key Decisions & Architecture
*   **"Witness, never judge":** Macksie.com (the server) must be a witness to identity events (via a `KIN_CONTINUITY_LOG_V1.md`), not a judge. It cannot recover, forge, or freeze identities.
*   **Identity Namespace:** Offline account recovery is now on the critical path. The fix to allow `.local` identities in `identity.rs` is implemented but needs testing.
*   **Tooling:** Use `macksie-tools/` for repository management.

---

## 5. What you need to know
*   **Do not touch:** Specs or `.rs` files unless absolutely necessary for a verified fix.
*   **Verify everything:** If you didn't run it, you didn't do it.
*   **Next step:** Server-side restore test. The tool/script path for backup verification is likely in `macksie-tools/`.

Good luck, Qwen.
