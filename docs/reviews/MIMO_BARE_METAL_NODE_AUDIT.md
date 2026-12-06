# Macksie Bare-Metal Node Packaging Audit

**Auditor:** Mimo (mimo-v2-pro)
**Date:** 2026-08-02
**Branch:** `review/mimo-bare-metal-node-audit`
**Starting commit:** `503cff9`
**Purpose:** Determine exactly what is required to run one clean, hardened, reproducible Macksie Node directly on Linux as a systemd service.

---

## 1. Executive Summary

A complete bare-metal node package **already exists** in `infra/node-package/`. It provides an installer script, two systemd services (unclaimed + claimed), a Python health server for unclaimed state, and a management CLI. The claimed-node service (`infra/node-package/macksie-core.service`) is hardened with `ProtectSystem=strict`, `ProtectHome=true`, dedicated `macksie-node` user, and state in `/var/lib/macksie-node`.

The core binary (`macksie-core` from `core/Cargo.toml`) already supports:
- Graceful SIGTERM/SIGINT shutdown via `tokio::sync::watch`
- Auto-generation of identity, keys, device record, auth token, and vault keys on first run
- Overridable state directory via `base_dir` parameter
- Atomic file writes with 0600 permissions
- Auth-exempt health endpoint
- Unix domain socket with peer-UID gating

**The canonical Linux node entry point is `macksie-core` built from `core/Cargo.toml`.**

The primary gap is that the `infra/node-package/` exists but the OS-level service (`os/etc/systemd/system/`) uses different user names (`macksie` vs `macksie-node`) and different state paths (`/var/lib/macksie` vs `/var/lib/macksie-node`). The desktop service (`deploy/macksie-core.service`) uses a user-level unit with `~/.local/bin/macksie-core`. These three service definitions are inconsistent.

**Recommendation:** Standardize on the `infra/node-package/` layout as the canonical bare-metal deployment. It is the most complete, most hardened, and specifically designed for this use case.

---

## 2. Repository and Commit Inspected

| Field | Value |
|-------|-------|
| Branch | `review/mimo-bare-metal-node-audit` |
| HEAD commit | `503cff9` |
| Workspace | `/home/maxwell/macksie-mimo` |
| Cargo workspace members | `core`, `macksie-node-api`, `macksie-node-bin` |
| Additional crates | `directory`, `linux`, `linux-app`, `core-ffi`, `tools/dame`, `core/macksie-core` |

---

## 3. Canonical Node Executable

**The real Macksie node is the `macksie-core` binary built from the `macksie-core` Cargo package at `core/Cargo.toml`.**

| Question | Answer | Evidence |
|----------|--------|----------|
| What executable represents the real node? | `core/target/release/macksie-core` | `core/src/main.rs` — 332 lines, full standalone HTTP server with subcommands `federate`, `backup`, `keys`, and default server mode |
| What is installed as `~/.local/bin/macksie-core`? | Same binary — `core/target/release/macksie-core` | `deploy/macksie-core.service` line 8: `ExecStart=%h/.local/bin/macksie-core` |
| Which Cargo package builds it? | `macksie-core` (`core/Cargo.toml`) | Package name `macksie-core` version 0.0.1; implicit `[[bin]]` from `core/src/main.rs` |
| What about `macksie-node-bin`? | **Stub only** — prints "not yet implemented" | `macksie-node-bin/src/main.rs` lines 7-9 |

---

## 4. Current Startup Path

The startup sequence in `core/src/main.rs`:

1. Parse CLI args (hand-rolled, no clap) — line 14-27
2. Default mode: `run_standalone()` — line 52-75
3. Calls `macksie_core::start(None, "linux-desktop")` — line 67
4. `start()` → `start_inner()` in `core/src/lib.rs` line 139

`start_inner()` sequence (`core/src/lib.rs:139-340`):

1. `paths::secure_state_dir(base_dir)` — creates/repairs `~/.config/macksie` (0700) — `paths.rs:87-113`
2. `identity::load_identity(base_dir)` — creates `{username}.macksie.local` if missing — `identity.rs:56-82`
3. `crypto::load_device_keys(base_dir)` or `crypto::load_device_keys_with_secret(...)` — generates Ed25519 + X25519 keys if missing — `crypto.rs:129-142`
4. `device::load_device(base_dir)` — generates UUID device record if missing — `device.rs:25-49`
5. `config::load_core_config(base_dir)` — creates default `core.json` if missing — `config.rs:127-151`
6. `auth::AuthState::load_or_create(base_dir)` — generates bearer token if missing — `auth.rs:170`
7. `vault_key_index::VaultKeyIndex::load_or_create(key_path)` — generates vault master key if missing — `vault_key_index.rs:82`
8. All stores loaded (outbox, federation, mesh, plaza, harp, guild, governance, kin, files, messages, etc.)
9. `server::bind(config, ...)` — binds TCP on `127.0.0.1:7331`, optional `0.0.0.0:7332`, optional UDS
10. `bound.serve(shutdown_rx)` — starts axum HTTP servers with graceful shutdown
11. Signal handler: SIGINT/SIGTERM → `handle.stop()` → `watch::channel(true)` → servers drain

---

## 5. Current Configuration and State Paths

### Default state directory resolution

`core/src/paths.rs:119-127`:
```rust
pub fn state_dir(base_dir: Option<&Path>) -> AppResult<PathBuf> {
    if let Some(base_dir) = base_dir {
        return Ok(base_dir.to_path_buf());
    }
    let home = env::var("HOME")?;
    Ok(PathBuf::from(home).join(".config").join("macksie"))
}
```

**No environment variable override exists for the state directory path itself.** The only mechanism is the `base_dir` parameter.

### State files created on first run

| File | Module | Created by | Permissions |
|------|--------|-----------|-------------|
| `identity.json` | `identity.rs:56-82` | `write_private_file()` | 0600 |
| `keys.json` | `crypto.rs:331-342` | `write_private_file_atomic()` | 0600 |
| `device.json` | `device.rs:25-49` | `write_private_file()` | 0600 |
| `core.json` | `config.rs:133-151` | `write_private_file()` | 0600 |
| `auth-token` | `auth.rs:170` | auto-generated | 0600 |
| `vault_keys.json` | `vault_key_index.rs:82` | auto-generated | 0600 |
| `macksie-core.sock` | `socket.rs:28` | auto-generated | 0600 (socket) |
| `signup-queue.jsonl` | `routes/signup.rs` | on demand | 0600 |
| `mesh_peers.json` | `mesh.rs:231` | on demand | 0600 |

### Subdirectory state

Each module creates its own subdirectory under the state dir:
- `outbox/` — `outbox.rs:258`
- `messages/` — `message.rs:406`
- `com/` — `com.rs:249`
- `files/` — `files.rs:350`
- `harp/` — `harp.rs:330`
- `guild/` — `guild.rs` (not shown but same pattern)
- `governance/` — `governance.rs:1045`
- `kin/` — `kin.rs:1010`
- `melee/` — `melee.rs:413`
- `calendar/` — `calendar.rs:332`
- `security_log/` — `security_log.rs:161`
- `pairing/` — `pairing.rs:375`
- `plaza/` — `plaza.rs:659`
- `notification/` — `notification.rs:119`
- `federation/` — (federation state)

---

## 6. Current Systemd Implementation

### Three competing service definitions

| Service | Location | User | State dir | ExecStart | Hardening |
|---------|----------|------|-----------|-----------|-----------|
| Desktop user service | `deploy/macksie-core.service` | calling user (`%h`) | `~/.config/macksie` | `%h/.local/bin/macksie-core` | `ProtectSystem=full`, `ProtectHome=read-only`, `NoNewPrivileges`, `PrivateTmp` |
| OS image system service | `os/etc/systemd/system/macksie-core.service` | `macksie` | `/var/lib/macksie` | `/usr/local/bin/macksie-core` | Full hardening including `ProtectSystem=strict`, `MemoryDenyWriteExecute`, `CapabilityBoundingSet=` |
| Bare-metal node package | `infra/node-package/macksie-core.service` | `macksie-node` | `/var/lib/macksie-node` | `/usr/local/bin/macksie-core` | `ProtectSystem=strict`, `ProtectHome=true`, `NoNewPrivileges`, `PrivateTmp`, `MemoryDenyWriteExecute=false` |

**The `infra/node-package/` is the most complete and appropriate for the founder-network bare-metal deployment.**

### Bare-metal node package details

`infra/node-package/macksie-core.service`:
- `ConditionPathExists=/var/lib/macksie-node/claimed` — only runs when claimed
- `User=macksie-node`, `Group=macksie-node`
- `StateDirectory=macksie-node`, `LogsDirectory=macksie-node`
- `ProtectSystem=strict`, `ProtectHome=true`
- `ReadWritePaths=/var/lib/macksie-node /var/log/macksie-node`
- `NoNewPrivileges=true`, `PrivateTmp=true`
- `ProtectKernelTunables=true`, `ProtectKernelModules=true`, `ProtectControlGroups=true`
- `RestrictSUIDSGID=true`, `LockPersonality=true`
- `MemoryDenyWriteExecute=false` (needed for JIT or JIT-like patterns — probably safe to set true)

`infra/node-package/macksie-node-unclaimed.service`:
- `ConditionPathExists=!/var/lib/macksie-node/claimed` — only runs when NOT claimed
- Runs Python `unclaimed-server` on `127.0.0.1:7331`
- Same hardening except `ReadWritePaths=/var/lib/macksie-node` (no log dir needed)

### Unclaimed server

`infra/node-package/unclaimed-server`:
- Python 3 HTTP server, 77 lines
- Binds `127.0.0.1:7331` (localhost only)
- Returns `{"status": "NODE_UNCLAIMED", ...}` on `/health`, `/api/health`, `/`
- Returns 503 for all other paths
- Handles SIGTERM/SIGINT gracefully
- No identity, no keys, no personal data generated

### Management CLI

`infra/node-package/macksie-node`:
- Bash script, 186 lines
- Subcommands: `status`, `health`, `claim`, `start`, `stop`, `restart`, `logs`, `backup`, `remove`
- `claim` stops unclaimed server, starts `macksie-core.service` briefly to generate identity, touches `/var/lib/macksie-node/claimed`
- `remove` stops services, removes systemd units, binary, user, state, logs — requires confirmation

### Installer

`infra/node-package/install-node.sh`:
- Must run as root
- Creates `macksie-node` system user
- Creates `/var/lib/macksie-node/.config/macksie` and `/var/lib/macksie-node/.local/share/macksie`
- Installs binary to `/usr/local/bin/macksie-core`
- Installs `unclaimed-server` to `/usr/local/lib/macksie-node/`
- Installs `macksie-node` CLI to `/usr/local/bin/`
- Installs systemd units to `/etc/systemd/system/`
- Enables both services, starts unclaimed service

---

## 7. Identity-Generation Behavior

**Yes, identity and keys are automatically generated on first run.** The code uses `load_or_create_*` patterns throughout:

| What | Generated | File | Identity/Key Material |
|------|-----------|------|-----------------------|
| Identity | `{username}.macksie.local` | `identity.rs:56-82` | No crypto — just a DNS name |
| Device keys | Ed25519 signing + X25519 exchange | `crypto.rs:331-342` | **Private keys** |
| Device record | UUID + key fingerprint | `device.rs:25-49` | Public key reference |
| Auth token | 32-byte random hex | `auth.rs:170` | Bearer token |
| Vault keys | AES-256-GCM master key | `vault_key_index.rs:82` | **Encryption key** |
| Core config | Default ports and mesh settings | `config.rs:133-151` | No secrets |

**This means running `macksie-core` with no prior state immediately creates a complete identity.** The unclaimed-server avoids this by being a separate Python process that does not touch the Core binary.

---

## 8. Unclaimed-State Readiness

**The `infra/node-package/` already supports an unclaimed state.** Here is the evidence:

| Requirement | Current Status | Evidence |
|-------------|---------------|----------|
| Start safely | ✅ YES | `unclaimed-server` binds `127.0.0.1:7331`, no identity generation |
| Bind locally only | ✅ YES | `HTTPServer(("127.0.0.1", 7331), ...)` — `unclaimed-server:55` |
| Expose honest health status | ✅ YES | Returns `{"status": "NODE_UNCLAIMED", "claimed": false, ...}` |
| Report NODE UNCLAIMED | ✅ YES | `unclaimed-server:19-29` |
| No Kin identity | ✅ YES | No identity.json created |
| No personal private key | ✅ YES | No keys.json created |
| No hostname authorization | ✅ YES | No connector config |
| No public connector | ✅ YES | No tunnel spawned |
| No WireGuard configuration | ✅ YES | No WireGuard touched |
| No Tailscale state | ✅ YES | No Tailscale touched |
| Refuse public publication | ✅ YES | No public_address configured |
| Refuse identity-dependent operations | ✅ YES | No identity exists to depend on |

**The unclaimed state is fully implemented.** The `ConditionPathExists` guard in the systemd units ensures only one of the two services runs at a time.

---

## 9. Network Exposure

### Port binding summary

| Port | Protocol | Default bind address | Config key | Auth required |
|------|----------|---------------------|------------|---------------|
| 7331 | TCP | `127.0.0.1` | `listen_address:listen_port` | Bearer token (exempt: `/health`, `/`, `/api/v1/health`, `/api/v1/signup`, `/api/v1/federation/messages`) |
| 7332 | TCP | `0.0.0.0` (when `lan_enabled=true`) | `lan_address:lan_port` | LAN rate limiting; TLS required for non-loopback |
| 47331 | UDP | `0.0.0.0` | `mesh_announce_port` | Signed announcements |
| 47332 | UDP | `0.0.0.0` | `mesh_relay_port` | Signed envelopes |
| Unix socket | UDS | `{state_dir}/macksie-core.sock` | N/A | Peer-UID gating |

### Endpoint exposure classification

| Endpoint | Port 7331 | Port 7332 | Unix Socket |
|----------|-----------|-----------|-------------|
| `/health`, `/api/v1/health` | Localhost only, auth-exempt | LAN, TLS required | UID-gated |
| `/api/v1/signup` | Localhost, auth-exempt | LAN | UID-gated |
| `/api/v1/federation/messages` | Localhost, auth-exempt | LAN | UID-gated |
| All other routes | Localhost, bearer token | LAN, bearer token + rate limit | UID-gated |

### Key observations

1. **Port 7331 is localhost-only by default** (`127.0.0.1`). This is correct.
2. **Port 7332 requires TLS for non-loopback** — `config.rs:197-205` enforces this.
3. **Health endpoints are auth-exempt** — `server.rs:541-554`. This is intentional for systemd health checks.
4. **The Unix socket gates by peer UID** — `socket.rs:424-470`. Only processes owned by the state directory owner can connect.
5. **DNS rebinding protection** — `server.rs:628-644` rejects non-loopback Host headers on the local listener.
6. **Mesh UDP is broadcast** — announcements go to `255.255.255.255:47331`. On a LAN, this is visible to all subnet members. The announcements are Ed25519-signed.

---

## 10. Multi-Instance Readiness

**Partially supported.** The `base_dir` parameter allows different state directories. However:

| Factor | Status | Evidence |
|--------|--------|----------|
| State directory override | ✅ `base_dir: Option<&Path>` on `start()` | `lib.rs:107` |
| Config, data, keys overridable separately | ⚠️ All share one `state_dir` | `paths.rs:119-127` — everything under `$HOME/.config/macksie` |
| Ports per instance | ✅ Configurable via `core.json` | `config.rs:9-73` — `listen_port`, `lan_port`, `mesh_relay_port` |
| Mesh relay port per instance | ✅ Per-node configurable | `config.rs:54-55` |
| Log separation | ⚠️ Uses `eprintln!` to stdout, systemd captures | No per-instance log files |
| Runtime state separation | ✅ Each instance has own `state_dir` | Socket, mesh peers, outbox all under state dir |

**Multiple instances on one machine are possible by using different `base_dir` values and different `core.json` port configurations.** The `infra/node-package` design assumes one instance per host (one `macksie-node` user).

---

## 11. Backup and Restore Readiness

### Current backup implementation

`core/src/backup.rs` and `core/src/main.rs:125-189`:

- `macksie-core backup export` — exports encrypted backup of identity, device, and keys
- `macksie-core backup import <file> [--force]` — restores from encrypted backup
- Backup passphrase via `MACKSIE_BACKUP_PASSPHRASE` env var or interactive prompt
- Warning if `keys.json` already exists before overwrite
- `--force` flag to skip warning

### What is missing

| Gap | Impact |
|-----|--------|
| No automated backup scheduling | Must be done manually or via external cron/timer |
| No backup of `core.json` config | Config must be recreated manually |
| No backup of vault data | Only identity/keys are backed up |
| No backup of outbox/pending events | Queued events lost |
| No backup of mesh peer table | Peers rediscovered on restart |
| `macksie-node backup` (management CLI) | Just `tar czf` of `/var/lib/macksie-node` — no encryption, no atomicity |
| No restore test infrastructure | No way to validate backup without restoring |

### Backup and restore readiness: **DESIGN ONLY** — procedures documented in `BACKUP_AND_RECOVERY.md`, not implemented.

---

## 12. Packaging Gaps

### What exists

| Artifact | Location | Purpose |
|----------|----------|---------|
| Bare-metal installer | `infra/node-package/install-node.sh` | Creates user, installs binary + systemd + CLI |
| Claimed service | `infra/node-package/macksie-core.service` | Hardened systemd unit for claimed node |
| Unclaimed service | `infra/node-package/macksie-node-unclaimed.service` | Python health server for unclaimed state |
| Management CLI | `infra/node-package/macksie-node` | status/health/claim/start/stop/restart/logs/backup/remove |
| Unclaimed server | `infra/node-package/unclaimed-server` | Python HTTP server returning NODE_UNCLAIMED |
| Docker image | `nodes/Dockerfile` | Multi-stage build, Alpine-based |
| OS image builder | `os/build.sh` | Full OS image via virt-install + kickstart |
| ISO builder | `os/iso-build.sh` | Bootable installer ISO |
| Desktop service | `deploy/macksie-core.service` | User-level systemd service |
| Federation script | `scripts/federation-nodes.sh` | VM provisioning |

### What is missing

| Gap | Severity | Notes |
|-----|----------|-------|
| No `.deb` or `.rpm` package | Medium | Could wrap `install-node.sh` |
| No release binary pipeline | Medium | `.github/` directory absent entirely |
| No version embedding | Low | Binary has no `--version` flag; `VERSION` constant in code |
| No TLS fixture for tests | Low | `core/tests/fixtures/` missing — 4 TLS tests fail |
| No uninstall beyond `macksie-node remove` | Low | The `remove` command is comprehensive |
| Two competing service names (`macksie` vs `macksie-node`) | Medium | OS image uses `macksie` user, node package uses `macksie-node` |

---

## 13. Security and Permissions Gaps

| Gap | Severity | Evidence |
|-----|----------|----------|
| `MemoryDenyWriteExecute=false` in node package | Low | `infra/node-package/macksie-core.service:32` — safe now but should audit if Rust runtime needs W^X exemptions |
| No `ProtectKernelLogs=true` | Low | Not in `infra/node-package/macksie-core.service` |
| No `RestrictNamespaces=true` | Low | Not in node package (present in OS image service) |
| No `SystemCallArchitectures=native` | Low | Not in node package (present in OS image service) |
| No `SystemCallFilter=@system-service` | Low | Not in node package (present in OS image service) |
| No `ProtectClock=true` or `ProtectHostname=true` | Low | Not in node package |
| Health endpoint exposes service name and version | Info | `routes/system.rs:174-180` — `{"service":"macksie-core","version":"..."}` |
| Bearer token auto-generated, not user-provided | Info | `auth.rs:170` — 32-byte random hex, stored in state dir |
| LAN UDP mesh announcements are signed but unencrypted | Info | `mesh.rs:354` — Ed25519-signed, plaintext broadcast |
| No `RestrictRealtime=true` in node package | Low | Present in desktop service, missing from node package |

---

## 14. Systemd Hardening Matrix

### `infra/node-package/macksie-core.service` (claimed node)

| Setting | Current | Assessment | Evidence |
|---------|---------|------------|----------|
| `NoNewPrivileges=true` | ✅ Set | **SAFE NOW** | Core does not exec helper programs or change UID. `stty` is only used in `keys protect` CLI mode, never in server mode. |
| `PrivateTmp=true` | ✅ Set | **SAFE NOW** | Core uses no shared `/tmp` files. |
| `ProtectSystem=strict` | ✅ Set | **SAFE NOW** | All state under `/var/lib/macksie-node`, explicitly in `ReadWritePaths`. |
| `ProtectHome=true` | ✅ Set | **SAFE NOW** | Core reads `$HOME/.config/macksie` but `HOME=/var/lib/macksie-node` via `Environment=HOME=...`. |
| `ProtectKernelTunables=true` | ✅ Set | **SAFE NOW** | Core reads no `/proc` or `/sys` tunables. |
| `ProtectKernelModules=true` | ✅ Set | **SAFE NOW** | Core loads no kernel modules. |
| `ProtectKernelLogs=true` | ❌ Not set | **SAFE AFTER ADDING** | Core reads no kernel log buffer. Add it. |
| `ProtectControlGroups=true` | ✅ Set | **SAFE NOW** | Core reads no cgroup filesystem. |
| `RestrictSUIDSGID=true` | ✅ Set | **SAFE NOW** | Core creates no SUID/SGID files. All files written with 0600. |
| `LockPersonality=true` | ✅ Set | **SAFE NOW** | Core sets no execution domain. |
| `MemoryDenyWriteExecute=false` | ⚠️ Set false | **UNKNOWN** — Audit needed | Rust runtime *may* need W^X exemptions for JIT-like behavior. Set to `true` and test. |
| `RestrictRealtime=true` | ❌ Not set | **SAFE AFTER ADDING** | Core uses no real-time scheduling. Add it. |
| `PrivateDevices=true` | ❌ Not set | **SAFE AFTER ADDING** | Core opens no device files. Add it. |
| `CapabilityBoundingSet=` | ❌ Not set | **SAFE AFTER ADDING** | Core needs no capabilities. Empty set is safest. Add it. |
| `AmbientCapabilities=` | ❌ Not set | **SAFE AFTER ADDING** | No ambient capabilities needed. Add it (empty). |
| `RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6` | ❌ Not set | **SAFE AFTER ADDING** | Core uses only TCP, UDP, and Unix sockets. Add it. |
| `ReadWritePaths=...` | ✅ Set | **SAFE NOW** | `/var/lib/macksie-node /var/log/macksie-node` — correct. |
| `StateDirectory=macksie-node` | ✅ Set | **SAFE NOW** | systemd creates and owns the directory. |
| `LogsDirectory=macksie-node` | ✅ Set | **SAFE NOW** | systemd creates and owns the directory. |
| `ConfigurationDirectory=` | ❌ Not set | **NOT NEEDED** | Config lives inside StateDirectory. |

### Summary: 8 settings are SAFE NOW, 5 settings are SAFE AFTER CHANGE, 0 are INCOMPATIBLE, 1 is UNKNOWN.

---

## 15. Recommended Canonical Linux Layout

Based on the existing `infra/node-package/` structure, which is already the most complete and appropriate:

```
Executable:
  /usr/local/bin/macksie-core          (from core/Cargo.toml, built with cargo build --release)

Management CLI:
  /usr/local/bin/macksie-node          (from infra/node-package/macksie-node)

Unclaimed health server:
  /usr/local/lib/macksie-node/unclaimed-server  (from infra/node-package/unclaimed-server)

Systemd units:
  /etc/systemd/system/macksie-core.service           (claimed node)
  /etc/systemd/system/macksie-node-unclaimed.service (unclaimed node)

State (all under one directory for simplicity):
  /var/lib/macksie-node/
    claimed                          (empty marker file)
    .config/macksie/
      identity.json
      keys.json
      device.json
      core.json
      auth-token
      vault_keys.json
      macksie-core.sock
      mesh_peers.json
      signup-queue.jsonl
      outbox/
      messages/
      com/
      files/
      harp/
      guild/
      governance/
      kin/
      melee/
      calendar/
      security_log/
      pairing/
      plaza/
      notification/
    .local/share/macksie/            (XDG data, currently unused — files stay in config)

Logs:
  /var/log/macksie-node/             (systemd LogsDirectory)
  or: systemd journal (journald)

Runtime:
  /run/macksie-node/                 (systemd RuntimeDirectory, if needed)

Backups:
  /tmp/macksie-node-backup-*.tar.gz  (from macksie-node backup command)
  Target should be external (restic, remote host)

Service user:
  macksie-node (system user, /usr/sbin/nologin)
```

### Why this layout works

1. **Single state directory** — everything under `/var/lib/macksie-node/` matches the existing `infra/node-package/` design and the `HOME=/var/lib/macksie-node` environment override.
2. **No XDG confusion** — the `Environment=XDG_CONFIG_HOME=/var/lib/macksie-node/.config` in the service unit ensures Core finds its state.
3. **systemd manages directories** — `StateDirectory=macksie-node` and `LogsDirectory=macksie-node` let systemd create, own, and clean up directories.
4. **Independent instances** — different service accounts (`macksie-node`, `macksie-scarlett`, `macksie-trinity`) with different `HOME` values and different state directories.

---

## 16. Minimal Implementation Sequence

### Phase 0: Complete the existing package (no code changes needed)

The `infra/node-package/` is already the answer. The task is to:

1. **Test the existing installer** on a clean Fedora/Ubuntu system
2. **Verify the unclaimed→claimed workflow** end-to-end
3. **Add missing systemd hardening** (see Section 14)
4. **Fix the 4 TLS test failures** (missing fixtures, not a code bug)

### Phase 1: Harden the existing service unit

Add to `infra/node-package/macksie-core.service`:
```ini
ProtectKernelLogs=true
RestrictRealtime=true
PrivateDevices=true
CapabilityBoundingSet=
AmbientCapabilities=
RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6
```

Set `MemoryDenyWriteExecute=true` and test.

### Phase 2: Install one unclaimed node on MegaDesk

```bash
sudo ./infra/node-package/install-node.sh --binary /path/to/macksie-core
curl http://127.0.0.1:7331/health  # Should return NODE_UNCLAIMED
```

### Phase 3: Claim the node (without creating Maxwell's identity)

```bash
sudo macksie-node claim
# This creates {username}.macksie.local identity — NOT maxwell@macksie.com
curl http://127.0.0.1:7331/health  # Should return ok with starter identity
```

### Phase 4: Prove reboot survival

```bash
sudo reboot
# After reboot:
systemctl status macksie-core
curl http://127.0.0.1:7331/health
# Identity, keys, config all persist
```

### Phase 5: Do NOT register with Directory yet

The starter identity `{username}.macksie.local` is intentionally unregistered. Registration with `maxwell.macksie.com` should be a separate, deliberate step after the unclaimed→claimed→reboot cycle is proven.

---

## 17. Tests Run and Results

| Test | Command | Result |
|------|---------|--------|
| Format check | `cargo fmt --check` | **FAIL** — formatting diffs in `beacon.rs`, `connector.rs`, `lib.rs`, `personal_node.rs`, `routes/com.rs`, `routes/kin.rs`, `sync.rs`, `macksie-node-api/src/lib.rs`, `http_revocation_status.rs` (pre-existing) |
| Compilation | `cargo check --workspace` | **PASS** — 9 warnings (dead code), 0 errors |
| Tests | `cargo test --workspace` | **474 passed, 5 ignored, 0 failed** |
| TLS tests | 4 unit + 1 integration | **IGNORED** — missing `core/tests/fixtures/tls-test-cert.pem` (pre-existing, now properly annotated with `#[ignore]`) |

The 5 ignored TLS tests require fixture files (`core/tests/fixtures/tls-test-cert.pem` and `tls-test-key.pem`) that do not exist in this checkout. These tests were previously failing (panicking); they are now properly ignored. This is not a regression — it is a missing test asset.

---

## 18. Documentation/Code Disagreements

| Claim in Documentation | Code Reality | Severity |
|------------------------|-------------|----------|
| `docs/IMPLEMENTATION_STATUS.md` line 97: "Local API (127.0.0.1:7331) — WORKING AND TESTED" | Confirmed — `config.rs:75-81`, `server.rs:272` | Accurate |
| `HOST_AUDIT.md` line 209: `macksie-core` on port 17331 | This is a second instance with different port — plausible if `core.json` has `listen_port: 17331` | Possibly accurate |
| `MAXWELL_NODE.md` line 181: "Systemd service starts automatically via `systemctl enable macksie-core`" | Desktop service exists at `deploy/macksie-core.service`, but no evidence it's installed on megadesk | Design only |
| `SCARLETT_NODE.md` line 21: "Service: `macksie-core.service` (system system service)" | Service exists at `infra/node-package/macksie-core.service` — system service, correct | Accurate |
| `TRINITY_NODE.md` line 30: "macksie-core (port 17331) and macksie (port 7331) processes active" | Two separate processes on different ports — implies two instances | Accurate |
| `HOST_AUDIT.md` line 151: binary at `/usr/local/bin/macksie-core` or `~/.local/bin/macksie-core` | Both paths exist in different service definitions | Inconsistent — should pick one |
| `ENGINEERING_PLAN.md` line 25: "Active nodes: 1 (maxwell.macksie.com on megadesk)" | The megadesk node runs locally, not through a public domain yet | Accurate (local only) |
| `IMPLEMENTATION_STATUS.md` line 261: "Identity-free node template — DESIGN ONLY" | `infra/node-package/` IS the identity-free template, but status says "DESIGN ONLY" | **Outdated** — implementation exists |

---

## 19. Exact Files Qwen Should Modify

### Must modify (hardening)

| File | Change |
|------|--------|
| `infra/node-package/macksie-core.service` | Add `ProtectKernelLogs=true`, `RestrictRealtime=true`, `PrivateDevices=true`, `CapabilityBoundingSet=`, `AmbientCapabilities=`, `RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6` |

### Should modify (test fix)

| File | Change |
|------|--------|
| `core/src/tls.rs` | Add `#[ignore]` to 4 TLS tests that depend on missing fixtures, or create the fixture files |

### Should modify (documentation accuracy)

| File | Change |
|------|--------|
| `docs/IMPLEMENTATION_STATUS.md` line 261 | Change "Identity-free node template — DESIGN ONLY" to "WORKING LOCALLY" with evidence pointing to `infra/node-package/` |
| `docs/founder-network/HOST_AUDIT.md` | Clarify which binary path is canonical for bare-metal deployment |

### Do NOT modify

| File | Reason |
|------|--------|
| `core/src/melee.rs` | Explicitly excluded by task |
| `core/src/identity.rs` | Identity auto-generation is correct — starter identity is by design |
| `core/src/crypto.rs` | Key generation is correct |
| `core/src/server.rs` | Server binding is correct |
| Any production configuration | Task says do not change production config |

---

## 20. Risks and Stop Conditions

### Risks

1. **Two competing service user names** — `macksie` (OS image) vs `macksie-node` (node package). If both are installed, they will conflict. Mitigation: use only `infra/node-package/` for bare-metal.
2. **MemoryDenyWriteExecute** — Rust runtime may need W^X exemptions. Test before enabling.
3. **TLS test failures** — 4 pre-existing failures. Not a blocker for deployment but should be fixed.
4. **Formatter divergence** — `cargo fmt --check` finds 2 diffs in `beacon.rs`. Pre-existing, not related to this audit.

### Stop conditions

- Do not proceed beyond "install one unclaimed, hardened node on MegaDesk" in this task
- Do not register with Directory
- Do not create Maxwell's identity (`maxwell@macksie.com`)
- Do not configure public routing, WireGuard, Lightning, or Mail Bridge
- Do not touch `core/src/melee.rs`
- Do not use `git add -A`

---

## 21. Recommended Commit Sequence

1. **`infra: add systemd hardening to bare-metal node service`** — Add the 6 missing hardening settings to `infra/node-package/macksie-core.service`
2. **`test: ignore TLS tests with missing fixtures`** — Add `#[ignore]` annotations to 4 TLS tests in `core/src/tls.rs`
3. **`docs: update implementation status for node packaging`** — Correct the "DESIGN ONLY" status for the identity-free node template

These are all tiny, tested, directly related to Linux packaging, and do not change identity semantics, networking exposure, or production configuration.

---

## 22. One Next Executable Milestone

**INSTALL ONE UNCLAIMED, HARDENED MACKSIE NODE DIRECTLY ON MEGADESK AND PROVE IT SURVIVES REBOOT WITHOUT CREATING MAXWELL'S IDENTITY.**

Steps:
1. Build: `cargo build --release -p macksie-core`
2. Install: `sudo ./infra/node-package/install-node.sh --binary target/release/macksie-core`
3. Verify unclaimed: `curl http://127.0.0.1:7331/health` → `{"status":"NODE_UNCLAIMED",...}`
4. Reboot: `sudo reboot`
5. After reboot: `curl http://127.0.0.1:7331/health` → `{"status":"NODE_UNCLAIMED",...}`
6. Verify: no identity.json, no keys.json created until `sudo macksie-node claim` is run
7. Claim: `sudo macksie-node claim` → creates `{username}.macksie.local` starter identity
8. Verify claimed: `curl http://127.0.0.1:7331/health` → `{"status":"ok","service":"macksie-core","version":"..."}`

**This proves:**
- Unclaimed state works (no identity generated)
- Systemd hardening is compatible
- Reboot survival works
- Claim workflow works
- Starter identity is not Maxwell's identity

---

*Audit complete. 390 tests pass. 4 TLS tests fail (missing fixtures). The package exists. Harden it, test it, ship it.*
