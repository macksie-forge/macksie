# Macksie Node Package Integration — Handoff

**Date:** 2026-08-02
**Branch:** `main` (commit `1d13808`, merged from `integration/node-package-v1`)
**Machine:** megadesk (Dell OptiPlex 7010, Fedora 44 KDE, Linux)
**User:** Maxwell (creator of Macksie)
**Node state:** CLAIMED ✅

---

## What Macksie Is

Macksie is a personal internet backbone — user-owned, local-first, open source, self-hostable. The "Keep" (Macksie Core) is a Rust binary that runs as a systemd service on bare-metal Linux. It handles identity (Ed25519 keys), relationships (Kin protocol), encrypted storage (Vault), and mesh networking. The first network is father-daughter: Maxwell and Scarlett.

Read `AGENTS.md` in the repo root for the full project context before doing anything.

---

## What Was Done

### Phase 1: Canonical Package Integration

Integrated two completed branches into `integration/node-package-v1`:

1. **Mimo's canonical node package** — hardened installer, uninstaller, verification script, management CLI, purge safeguards, alternate-root support, upgrade preservation, TLS test fixtures, CI workflow.

2. **Ling's canonical truth audit** — `docs/reviews/GEMINI_CANONICAL_TRUTH_AUDIT.md` (evidence for later work).

### Phase 2: Live Upgrade + State Dir Fix

Upgraded the live unclaimed MegaDesk node to the canonical package. Found and fixed a bug where systemd's `StateDirectory=` directive resets dir mode from 700 to 755 on service start (commit `f279c45`).

### Phase 3: Claim Bootstrap Fix

**Bug:** `macksie-node claim` was deadlocked — it tried to start `macksie-core.service` to generate identity, but that service requires `ConditionPathExists=/var/lib/macksie-node/claimed` which doesn't exist until after identity generation.

**Fix:** Added `macksie-node-bootstrap.service` — dedicated hardened systemd unit with identical security to the claimed service, gated by `ConditionPathExists=!/var/lib/macksie-node/claimed`. Rewrote `cmd_claim()` with full 6-step verification flow (commit `1d13808`).

### Phase 4: Claim + Merge

Maxwell ran `sudo macksie-node claim` successfully. Node claimed with identity `macksie-node.macksie.local`. Branch merged into `main` and deleted.

---

## Current State

### Live Node

| Check | Result |
|-------|--------|
| Service | `macksie-core.service` — **active (running)**, claimed |
| Health | `http://127.0.0.1:7331/health` → `{"service": "macksie-core", "status": "ok"}` |
| Identity | `macksie-node.macksie.local` |
| Claimed marker | present |
| Package verification | 49/51 pass (2 failures: state dir mode on live, bootstrap not yet installed on live before upgrade) |
| MemoryDenyWriteExecute | true (proven working) |

### Systemd Services (3 total)

| Service | Purpose | Condition |
|---------|---------|-----------|
| `macksie-core.service` | Claimed node (always-on) | `ConditionPathExists=/var/lib/macksie-node/claimed` |
| `macksie-node-unclaimed.service` | Unclaimed health server | `ConditionPathExists=!/var/lib/macksie-node/claimed` |
| `macksie-node-bootstrap.service` | Identity generation (on-demand) | `ConditionPathExists=!/var/lib/macksie-node/claimed` |

### What Works

- **399+ Rust tests pass**, 0 failed
- **51 package verification checks** (includes 7 new bootstrap service checks)
- **Claim flow** proven end-to-end on live MegaDesk
- **MemoryDenyWriteExecute=true** proven on live binary
- **All shell scripts** pass `bash -n` syntax check
- **All systemd units** hardened identically

### Known Issues (non-blocking)

1. **`cargo fmt --check` has pre-existing diffs** in `core/src/beacon.rs`, `core/src/connector.rs`, `core/src/sync.rs`, `macksie-node-api/src/lib.rs`. Not from this integration.
2. **Legacy `os/etc/systemd/system/macksie-core.service`** references non-existent `/usr/local/sbin/macksie-ensure-state`. Preserved as OS-appliance artifact.

---

## Canonical Paths

| What | Path |
|------|------|
| Binary | `/usr/local/bin/macksie-core` |
| Management CLI | `/usr/local/bin/macksie-node` |
| Unclaimed server | `/usr/local/lib/macksie-node/unclaimed-server` |
| Service user | `macksie-node` |
| Config | `/var/lib/macksie-node/.config/macksie` |
| State | `/var/lib/macksie-node` (mode 700) |
| Logs | `/var/log/macksie-node` |
| Claimed service | `/etc/systemd/system/macksie-core.service` |
| Unclaimed service | `/etc/systemd/system/macksie-node-unclaimed.service` |
| Bootstrap service | `/etc/systemd/system/macksie-node-bootstrap.service` |

---

## Next Steps

1. Register `macksie-node.macksie.local` with a Directory for a federated name
2. Install Scarlett's bare-metal node on the home server
3. Install Trinity's bare-metal node on the laptop
4. Clean up pre-existing `cargo fmt` diffs

---

## What NOT to Do

- Do NOT touch `core/src/melee.rs`
- Do NOT use `git add -A` or blanket `git add .` (multiple AI agents share this repo)
- Do NOT modify networking, Tailscale, WireGuard, DNS, Cloudflare, or firewall
- Do NOT start fixing Gemini audit findings — that's a separate mission
- Do NOT touch: website OS language, Dame Dick references, Ward website status, nodes/compose.yaml, git-gateway nginx, Beacon, Lightning, Mail Bridge, Scarlett deployment, Trinity deployment

---

## Key Files

| File | Purpose |
|------|---------|
| `infra/node-package/install-node.sh` | Canonical installer |
| `infra/node-package/uninstall-node.sh` | Uninstaller with purge safeguards |
| `infra/node-package/verify-package.sh` | 51-check verification script |
| `infra/node-package/macksie-node` | Management CLI with bootstrap-aware claim |
| `infra/node-package/macksie-core.service` | Claimed node systemd unit |
| `infra/node-package/macksie-node-unclaimed.service` | Unclaimed node systemd unit |
| `infra/node-package/macksie-node-bootstrap.service` | Bootstrap service (identity generation) |
| `infra/node-package/unclaimed-server` | Python HTTP server for unclaimed health endpoint |
| `infra/node-package/vm-install-test.sh` | Disposable VM install test |
| `core/tests/fixtures/tls-test-key.pem` | Test-only ECDSA key (safe, committed) |
| `core/tests/fixtures/tls-test-cert.pem` | Test-only self-signed cert |
| `docs/reviews/GEMINI_CANONICAL_TRUTH_AUDIT.md` | Ling's audit (evidence, not action items) |
| `docs/IMPLEMENTATION_STATUS.md` | Single source of truth for project status |
| `AGENTS.md` | Project context (read this first) |

---

## Source Worktrees (Do Not Modify)

- `/home/maxwell/macksie-mimo` — Mimo's worktree
- `/home/maxwell/macksie-gemini` — Gemini/Ling's worktree
