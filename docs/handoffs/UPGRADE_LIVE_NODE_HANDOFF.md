# Macksie Live Node Upgrade — Handoff

**Date:** 2026-08-02
**Branch:** `integration/node-package-v1`
**Final commit:** `f279c45`
**Machine:** megadesk (Dell OptiPlex 7010, Fedora 44 KDE, Linux)
**User:** Maxwell (creator of Macksie)

---

## What Just Happened

The live unclaimed Macksie node on MegaDesk was upgraded from Qwen's earlier bare-metal package to Mimo's canonical hardened package. Everything worked.

### What Was Done

1. **Preflight** — confirmed branch `integration/node-package-v1`, clean git tree, node UNCLAIMED, no identity/keys, service previously failed (stopped externally 33 min earlier)
2. **Backup** — timestamped backup at `/home/maxwell/macksie-backup-20260802-220137` (binary, both service files, management CLI, with SHA256 checksums)
3. **Build** — release binary already existed (18 MB, SHA256 `eefc5468...`), 506 tests pass, 0 failed, 0 ignored
4. **Dry run** — installer showed all canonical paths, upgrade mode, UNCLAIMED state
5. **Live upgrade** — `sudo bash infra/node-package/install-node.sh --binary target/release/macksie-core --upgrade` — binary backed up to `.prev`, new service files installed with full hardening, systemd reloaded, unclaimed service started
6. **Verification** — 49/49 package checks pass
7. **MemoryDenyWriteExecute** — **PROVEN** working on live MegaDesk under `=true`. Service stayed healthy throughout 60-second observation and beyond.
8. **Bug found and fixed** — installer set `chmod 700` on state dir in step 2, but systemd's `StateDirectory=` directive reset it to 755 when starting the service. Fix: re-enforce permissions after service start (commit `f279c45`)

### Commits on This Branch

```
f279c45 fix: enforce state dir mode 700 after service start during upgrade
0a654c6 docs: add node package integration handoff for ChatGPT desktop
7f8b477 docs: complete canonical truth audit          ← cherry-pick from Ling
268b1ee merge: canonicalize Linux node package        ← merge of Mimo's branch
```

---

## Current Live State

| Check | Result |
|-------|--------|
| Service | `macksie-node-unclaimed.service` — **active (running)**, enabled for auto-start |
| Health | `http://127.0.0.1:7331/health` → `{"status": "NODE_UNCLAIMED", "claimed": false}` |
| Listener | `127.0.0.1:7331` only (no public listener) |
| identity.json | **absent** |
| keys.json | **absent** |
| claimed marker | **absent** |
| MemoryDenyWriteExecute | **true** (proven working) |
| Package verification | **49/49 PASS** |

### Canonical Hardening (all live)

```
CapabilityBoundingSet=       (empty — no capabilities)
RestrictAddressFamilies=     (restricted)
UMask=0077
ProtectSystem=strict
NoNewPrivileges=true
PrivateTmp=true
ProtectHome=true
MemoryDenyWriteExecute=true  ← NEW, proven
```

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
sudo systemctl restart macksie-node-unclaimed.service
```

---

## What Macksie Is

Read `AGENTS.md` in the repo root for full project context. Quick version: Macksie is a personal internet backbone — user-owned, local-first, open source. The Keep (Macksie Core) is a Rust binary running as a hardened systemd service. It handles identity (Ed25519 keys), relationships (Kin protocol), encrypted storage (Vault), and mesh networking. First network: father-daughter (Maxwell and Scarlett).

---

## Next Milestone: Reboot MegaDesk

**The node is enabled for auto-start.** The next test is to reboot MegaDesk and verify the unclaimed node returns automatically.

After reboot, confirm:

```bash
# 1. Service is active
systemctl is-active macksie-node-unclaimed.service
# Expected: active

# 2. Health responds
curl http://127.0.0.1:7331/health
# Expected: {"status": "NODE_UNCLAIMED", "claimed": false, ...}

# 3. No identity created
ls /var/lib/macksie-node/claimed 2>&1
# Expected: No such file or directory

# 4. Package verification still passes
sudo bash infra/node-package/verify-package.sh
# Expected: 49/49 PASS

# 5. Listener is localhost only
ss -ltnp | grep 7331
# Expected: 127.0.0.1:7331 only
```

---

## What NOT to Do

- Do NOT run `macksie-node claim` (Maxwell's identity is not created yet)
- Do NOT touch `core/src/melee.rs`
- Do NOT merge this branch into main
- Do NOT use `git add -A` or blanket `git add .` (multiple AI agents share this repo)
- Do NOT modify networking, Tailscale, WireGuard, DNS, Cloudflare, or firewall
- Do NOT start fixing Gemini audit findings — that's a separate mission
- Do NOT touch: website OS language, Dame Dick references, Ward website status, nodes/compose.yaml, git-gateway nginx, Beacon, Lightning, Mail Bridge, Scarlett deployment, Trinity deployment

---

## Key Files

| File | Purpose |
|------|---------|
| `infra/node-package/install-node.sh` | Canonical installer (now fixes state dir perms on upgrade) |
| `infra/node-package/uninstall-node.sh` | Uninstaller with purge safeguards |
| `infra/node-package/verify-package.sh` | 49-check verification script |
| `infra/node-package/macksie-node` | Management CLI |
| `infra/node-package/macksie-core.service` | Claimed node systemd unit |
| `infra/node-package/macksie-node-unclaimed.service` | Unclaimed node systemd unit |
| `scripts/upgrade-live-node.sh` | Full upgrade workflow script |
| `scripts/fix-state-perms.sh` | Standalone state dir permission fix |
| `docs/reviews/GEMINI_CANONICAL_TRUTH_AUDIT.md` | Ling's audit (evidence, not action items) |
| `docs/IMPLEMENTATION_STATUS.md` | Single source of truth for project status |
| `AGENTS.md` | Project context (read this first) |

---

## Source Worktrees (Do Not Modify)

- `/home/maxwell/macksie-mimo` — Mimo's worktree
- `/home/maxwell/macksie-gemini` — Gemini/Ling's worktree
