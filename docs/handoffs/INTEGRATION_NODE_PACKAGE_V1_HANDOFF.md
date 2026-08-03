# Macksie Node Package Integration — Handoff

**Date:** 2026-08-02
**Branch:** `integration/node-package-v1`
**Final commit:** `7f8b477`
**Machine:** megadesk (Dell OptiPlex 7010, Fedora 44 KDE, Linux)
**User:** Maxwell (creator of Macksie)

---

## What Macksie Is

Macksie is a personal internet backbone — user-owned, local-first, open source, self-hostable. The "Keep" (Macksie Core) is a Rust binary that runs as a systemd service on bare-metal Linux. It handles identity (Ed25519 keys), relationships (Kin protocol), encrypted storage (Vault), and mesh networking. The first network is father-daughter: Maxwell and Scarlett.

Read `AGENTS.md` in the repo root for the full project context before doing anything.

---

## What Just Happened

Integrated two completed branches into `integration/node-package-v1`:

1. **Mimo's canonical node package** (`infra/mimo-canonical-node-package`, commit `58c6167`) — merged via `--no-ff`. Contains the hardened installer, uninstaller, verification script, management CLI, purge safeguards, alternate-root support, upgrade preservation, TLS test fixtures, and CI workflow.

2. **Ling's canonical truth audit** (commit `5273da7`) — cherry-picked. Adds `docs/reviews/GEMINI_CANONICAL_TRUTH_AUDIT.md`. This is evidence for later work — do NOT start fixing audit findings.

### Commits on This Branch

```
7f8b477 docs: complete canonical truth audit          ← cherry-pick from Ling
268b1ee merge: canonicalize Linux node package        ← merge of Mimo's branch
```

### Merge Conflict (Resolved)

One conflict in `docs/IMPLEMENTATION_STATUS.md` (Founder Network table). Resolution combined Qwen's verified bare-metal status (unclaimed node installed, VM test, hardened systemd) with Mimo's canonical installer features (dry-run, alternate-root, upgrade preservation, purge safeguards).

---

## Current State

### What Works

- **506 Rust tests pass**, 0 failed, 0 ignored
- **4 shell scripts** pass `bash -n` syntax check
- **1 Python script** (`unclaimed-server`) passes `py_compile`
- **3 canonical systemd units** pass `systemd-analyze verify`
- **Installer dry-run** works correctly (shows all canonical paths)
- **Uninstaller dry-run** works correctly (state preservation confirmed)
- **Purge safeguard** works correctly (requires typed "PURGE" confirmation)
- **TLS test fixtures** are safe (test-only ECDSA P-256, CN=localhost, no production use)
- **Git is clean** — no runtime artifacts in repo

### What Needs Attention

1. **45/49 package verification checks pass against live installation.** The 4 failures are because the LIVE installed service is stale (missing `CapabilityBoundingSet=`, `RestrictAddressFamilies=`, `UMask=0077`, state dir not mode 700). The canonical repo files have all these settings. Fix: upgrade the live installation.

2. **MemoryDenyWriteExecute** — canonical package sets `=true`, live service has `=false`. Binary is pure AOT Rust with zero unsafe code and no JIT, so `=true` should be safe. Not empirically proven yet.

3. **`cargo fmt --check` has pre-existing diffs** in `core/src/beacon.rs`, `core/src/connector.rs`, `core/src/sync.rs`, `macksie-node-api/src/lib.rs`. These are NOT from this integration — they existed before. Not blocking but should be cleaned up.

4. **Legacy `os/etc/systemd/system/macksie-core.service`** references `/usr/local/sbin/macksie-ensure-state` which doesn't exist. Preserved intentionally as OS-appliance artifact. Do not delete — it's marked obsolete.

---

## Canonical Paths

| What | Path |
|------|------|
| Binary | `/usr/local/bin/macksie-core` |
| Management CLI | `/usr/local/bin/macksie-node` |
| Service user | `macksie-node` |
| Config | `/var/lib/macksie-node/.config/macksie` |
| State | `/var/lib/macksie-node` |
| Logs | `/var/log/macksie-node` |
| Claimed service | `/etc/systemd/system/macksie-core.service` |
| Unclaimed service | `/etc/systemd/system/macksie-node-unclaimed.service` |

---

## Next Step: Upgrade Live Installation

```bash
sudo bash infra/node-package/install-node.sh \
  --binary target/release/macksie-core \
  --upgrade
```

Then verify:
```bash
sudo systemctl status macksie-node-unclaimed.service
curl http://127.0.0.1:7331/health
sudo bash infra/node-package/verify-package.sh
```

This should bring all 49 verification checks to PASS and prove MemoryDenyWriteExecute=true works on the live binary.

---

## What NOT to Do

- Do NOT run `macksie-node claim` (Maxwell's identity is not created yet)
- Do NOT modify core/src/melee.rs
- Do NOT touch the live MegaDesk node's identity, keys, or configuration
- Do NOT change networking, Tailscale, WireGuard, DNS, Cloudflare, or firewall
- Do NOT reboot MegaDesk
- Do NOT use `git add -A` or blanket `git add .` (multiple AI agents share this repo)
- Do NOT merge this branch into main
- Do NOT start fixing Gemini audit findings — that's a separate mission
- Do NOT touch: website OS language, Dame Dick references, Ward website status, nodes/compose.yaml, git-gateway nginx, Beacon, Lightning, Mail Bridge, Scarlett deployment, Trinity deployment

---

## Key Files

| File | Purpose |
|------|---------|
| `infra/node-package/install-node.sh` | Canonical installer |
| `infra/node-package/uninstall-node.sh` | Uninstaller with purge safeguards |
| `infra/node-package/verify-package.sh` | 49-check verification script |
| `infra/node-package/macksie-node` | Management CLI |
| `infra/node-package/macksie-core.service` | Claimed node systemd unit |
| `infra/node-package/macksie-node-unclaimed.service` | Unclaimed node systemd unit |
| `infra/node-package/unclaimed-server` | Python HTTP server for unclaimed health endpoint |
| `infra/node-package/vm-install-test.sh` | Qwen's disposable VM test |
| `core/tests/fixtures/tls-test-key.pem` | Test-only ECDSA key (safe, committed) |
| `core/tests/fixtures/tls-test-cert.pem` | Test-only self-signed cert |
| `docs/reviews/GEMINI_CANONICAL_TRUTH_AUDIT.md` | Ling's audit (evidence, not action items) |
| `docs/IMPLEMENTATION_STATUS.md` | Single source of truth for project status |
| `docs/founder-network/README.md` | Founder network overview |
| `AGENTS.md` | Project context (read this first) |

---

## Source Worktrees (Do Not Modify)

- `/home/maxwell/macksie-mimo` — Mimo's worktree
- `/home/maxwell/macksie-gemini` — Gemini/Ling's worktree
