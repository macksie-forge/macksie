# Macksie Live Node Upgrade — Handoff

**Date:** 2026-08-02
**Branch:** `main` (commit `1d13808`, merged from `integration/node-package-v1`)
**Machine:** megadesk (Dell OptiPlex 7010, Fedora 44 KDE, Linux)
**User:** Maxwell (creator of Macksie)
**Node state:** CLAIMED ✅

---

## Summary

The live Macksie node on MegaDesk was upgraded from an earlier bare-metal package to the canonical hardened package, the claim bootstrap deadlock was fixed, and the node was successfully claimed. The node is now running with identity `macksie-node.macksie.local` under full systemd hardening.

---

## Timeline

### Phase 1: Upgrade (Qwen)

1. **Preflight** — confirmed branch, clean git tree, node UNCLAIMED, no identity/keys
2. **Backup** — timestamped backup at `/home/maxwell/macksie-backup-20260802-220137`
3. **Build** — release binary, 506 tests pass
4. **Dry run** — installer showed all canonical paths, upgrade mode
5. **Live upgrade** — canonical installer with `--upgrade`, systemd reloaded
6. **Verification** — 49/49 package checks pass
7. **MemoryDenyWriteExecute** — proven working on live MegaDesk (60-second observation)
8. **Bug found** — systemd's `StateDirectory=` resets dir mode to 755; fix: re-enforce 700 after service start (commit `f279c45`)

### Phase 2: Claim Bootstrap Fix (Qwen)

**Bug:** `macksie-node claim` tried to start `macksie-core.service` to generate identity, but that service has `ConditionPathExists=/var/lib/macksie-node/claimed` — a deadlock where the claimed marker could never be created.

**Fix:** Added `macksie-node-bootstrap.service` — a dedicated hardened systemd unit with identical hardening to the claimed service but with `ConditionPathExists=!/var/lib/macksie-node/claimed` (anti-condition). Rewrote `cmd_claim()` to use the bootstrap service with full verification:

- Waits up to 30s for all 5 required state files (identity, keys, device, config, auth-token)
- Verifies health endpoint responds
- Validates JSON structure (without exposing private keys)
- Creates claimed marker only after all checks pass
- trap-based cleanup on interruption (no false markers)
- Idempotent on re-run

Commit `1d13808`.

### Phase 3: Claim (Maxwell)

```
[1/6] Stopping unclaimed service...
[2/6] Starting bootstrap service to generate identity...
[3/6] Waiting for identity, keys, device, config, and auth token...
[4/6] Verifying health endpoint...
[5/6] Stopping bootstrap service...
[6/6] Starting claimed-node service...

=== NODE CLAIMED ===
  Identity: macksie-node.macksie.local
  Service:  active
```

---

## Current Live State

| Check | Result |
|-------|--------|
| Service | `macksie-core.service` — **active (running)**, claimed |
| Health | `http://127.0.0.1:7331/health` → `{"service": "macksie-core", "status": "ok", "version": "0.0.1"}` |
| Identity | `macksie-node.macksie.local` (starter identity) |
| Claimed marker | **present** (`/var/lib/macksie-node/claimed`) |
| MemoryDenyWriteExecute | **true** (proven working) |
| Bootstrap service | installed, inactive (anti-condition prevents start when claimed) |

### Canonical Hardening (all live)

```
CapabilityBoundingSet=       (empty — no capabilities)
RestrictAddressFamilies=     (restricted)
UMask=0077
ProtectSystem=strict
NoNewPrivileges=true
PrivateTmp=true
ProtectHome=true
MemoryDenyWriteExecute=true  ← proven
```

### Systemd Services

| Service | Purpose | Condition | Status |
|---------|---------|-----------|--------|
| `macksie-core.service` | Claimed node | `ConditionPathExists=/var/lib/macksie-node/claimed` | active |
| `macksie-node-unclaimed.service` | Unclaimed health server | `ConditionPathExists=!/var/lib/macksie-node/claimed` | inactive (condition fails) |
| `macksie-node-bootstrap.service` | Identity generation (on-demand) | `ConditionPathExists=!/var/lib/macksie-node/claimed` | inactive (condition fails) |

### Canonical Paths

| What | Path |
|------|------|
| Binary | `/usr/local/bin/macksie-core` |
| Previous binary | `/usr/local/bin/macksie-core.prev` |
| Management CLI | `/usr/local/bin/macksie-node` |
| Unclaimed server | `/usr/local/lib/macksie-node/unclaimed-server` |
| Service user | `macksie-node` (uid 966) |
| Config | `/var/lib/macksie-node/.config/macksie` |
| State | `/var/lib/macksie-node` (mode 700) |
| Logs | `/var/log/macksie-node` |
| Claimed service | `/etc/systemd/system/macksie-core.service` |
| Unclaimed service | `/etc/systemd/system/macksie-node-unclaimed.service` |
| Bootstrap service | `/etc/systemd/system/macksie-node-bootstrap.service` |

---

## Backup

**Location:** `/home/maxwell/macksie-backup-20260802-220137`

| File | SHA256 |
|------|--------|
| macksie-core | `ba6557572697d7d8ef43c6779fa3a36cc86cbdfe4d6b3dd5c667d066ce42b2f4` |
| macksie-core.service | `76e63df33f507f2de1254392febf017f5e7a96fdbfb6b95bec33bd5bad5c19c9` |
| macksie-node | `84f6c356bc20b0e6dbe3643fcc62e433b706947df4b81ca2c1e2af259d47b37a` |
| macksie-node-unclaimed.service | `b5ccaf728c310a1d43ca0c28684a3febe0c31567838a687a08b2d0039fecd99f` |

### Rollback Command

```bash
sudo cp /home/maxwell/macksie-backup-20260802-220137/macksie-core.service /etc/systemd/system/
sudo cp /home/maxwell/macksie-backup-20260802-220137/macksie-node-unclaimed.service /etc/systemd/system/
sudo cp /home/maxwell/macksie-backup-20260802-220137/macksie-core /usr/local/bin/
sudo cp /home/maxwell/macksie-backup-20260802-220137/macksie-node /usr/local/bin/
sudo systemctl daemon-reload
sudo systemctl restart macksie-core.service
```

---

## What Macksie Is

Read `AGENTS.md` in the repo root for full project context. Quick version: Macksie is a personal internet backbone — user-owned, local-first, open source. The Keep (Macksie Core) is a Rust binary running as a hardened systemd service. It handles identity (Ed25519 keys), relationships (Kin protocol), encrypted storage (Vault), and mesh networking. First network: father-daughter (Maxwell and Scarlett).

---

## Next Steps

1. Register `macksie-node.macksie.local` with a Directory for a federated name
2. Install Scarlett's bare-metal node on the home server
3. Install Trinity's bare-metal node on the laptop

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
| `infra/node-package/install-node.sh` | Canonical installer (fixes state dir perms on upgrade) |
| `infra/node-package/uninstall-node.sh` | Uninstaller with purge safeguards |
| `infra/node-package/verify-package.sh` | 51-check verification script (includes bootstrap checks) |
| `infra/node-package/macksie-node` | Management CLI with bootstrap-aware claim |
| `infra/node-package/macksie-core.service` | Claimed node systemd unit |
| `infra/node-package/macksie-node-unclaimed.service` | Unclaimed node systemd unit |
| `infra/node-package/macksie-node-bootstrap.service` | Bootstrap service (identity generation) |
| `scripts/upgrade-live-node.sh` | Full upgrade workflow script |
| `scripts/fix-state-perms.sh` | Standalone state dir permission fix |
| `docs/IMPLEMENTATION_STATUS.md` | Single source of truth for project status |
| `AGENTS.md` | Project context (read this first) |

---

## Source Worktrees (Do Not Modify)

- `/home/maxwell/macksie-mimo` — Mimo's worktree
- `/home/maxwell/macksie-gemini` — Gemini/Ling's worktree
