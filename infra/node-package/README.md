# Macksie Node — Canonical Bare-Metal Linux Package

**Status:** WORKING AND TESTED
**Canonical unit:** `infra/node-package/macksie-core.service`

This is the single canonical way to deploy a Macksie Node as a bare-metal
Linux systemd service. It is suitable for:

- Maxwell on MegaDesk
- Scarlett on the always-on home server
- Trinity on the laptop
- Future official Macksie Node hardware

## Quick Start

```bash
# Build
cargo build --release -p macksie-core

# Dry-run install (test without changes)
sudo ./infra/node-package/install-node.sh \
    --binary core/target/release/macksie-core \
    --dry-run

# Alternate-root install (test in temp directory)
sudo ./infra/node-package/install-node.sh \
    --binary core/target/release/macksie-core \
    --root /tmp/test-node

# Production install
sudo ./infra/node-package/install-node.sh \
    --binary core/target/release/macksie-core
```

## Verify

```bash
# Verify an alternate-root installation
./infra/node-package/verify-package.sh --root /tmp/test-node

# Verify a live installation
sudo ./infra/node-package/verify-package.sh
```

## Claim (Bootstrap)

After installation, the node runs in an unclaimed state with no identity or
keys. Claiming generates a starter identity and transitions the node to the
claimed service.

```bash
# Claim — generates identity, keys, device, config, and auth token
sudo macksie-node claim
```

The claim process uses a dedicated **bootstrap service** (`macksie-node-bootstrap.service`)
that runs `macksie-core` with the same systemd hardening as the claimed service
(same user, filesystem isolation, MemoryDenyWriteExecute, capability drop, etc.).

Bootstrap flow:
1. Stops the unclaimed health server (frees port 7331)
2. Starts `macksie-node-bootstrap.service` — generates identity, keys, device,
   config, and auth token
3. Verifies all required state files exist and are valid JSON
4. Verifies the health endpoint responds
5. Stops the bootstrap service
6. Creates the `claimed` marker only after all verifications pass
7. Starts the real `macksie-core.service`

A failed or interrupted claim never leaves a false `claimed` marker. Re-running
`macksie-node claim` on an already-claimed node is safe and idempotent.

## Operations

```bash
# Status
sudo macksie-node status

# Health check
curl -s http://127.0.0.1:7331/health | jq

# Logs
sudo macksie-node logs

# Start / Stop / Restart
sudo macksie-node start
sudo macksie-node stop
sudo macksie-node restart
```

## Upgrade

```bash
# Build new binary
cargo build --release -p macksie-core

# Upgrade (preserves state, identity, and keys)
sudo ./infra/node-package/install-node.sh \
    --binary core/target/release/macksie-core \
    --upgrade
```

## Uninstall

```bash
# Remove software only (preserves identity and state)
sudo ./infra/node-package/uninstall-node.sh

# Complete purge (requires typed confirmation)
sudo ./infra/node-package/uninstall-node.sh --purge

# Preview without changes
sudo ./infra/node-package/uninstall-node.sh --dry-run
```

## Backup Manifest

The following paths contain identity and persistent state:

| Path | Contents | Required |
|------|----------|----------|
| `/var/lib/macksie-node/.config/macksie/identity.json` | Kin identity | Yes |
| `/var/lib/macksie-node/.config/macksie/keys.json` | Device signing + exchange keys | Yes |
| `/var/lib/macksie-node/.config/macksie/device.json` | Device record | Yes |
| `/var/lib/macksie-node/.config/macksie/core.json` | Configuration | Yes |
| `/var/lib/macksie-node/.config/macksie/auth-token` | Bearer token | Yes |
| `/var/lib/macksie-node/.config/macksie/vault_keys.json` | Vault encryption keys | Yes |
| `/var/lib/macksie-node/.config/macksie/outbox/` | Pending outbound events | Recommended |
| `/var/lib/macksie-node/.config/macksie/messages/` | Local message store | Recommended |
| `/var/lib/macksie-node/.config/macksie/kin/` | Kin relationship state | Recommended |
| `/var/lib/macksie-node/.config/macksie/files/` | File metadata (not content) | Optional |
| `/var/lib/macksie-node/.config/macksie/plaza/` | Plaza posts | Optional |

Do NOT back up:
- `/var/lib/macksie-node/.config/macksie/macksie-core.sock` — runtime socket
- `/var/lib/macksie-node/.config/macksie/mesh_peers.json` — ephemeral peer cache
- `/var/log/macksie-node/` — logs (use journald)
- `/var/lib/macksie-node/claimed` — marker file (recreated by claim)

## Canonical Layout

```
/usr/local/bin/macksie-core             Binary
/usr/local/bin/macksie-node             Management CLI
/usr/local/lib/macksie-node/            Support scripts
  unclaimed-server                      Unclaimed health server

/etc/systemd/system/
  macksie-core.service                  Claimed node service
  macksie-node-unclaimed.service        Unclaimed node service
  macksie-node-bootstrap.service        Bootstrap (identity generation, on-demand)

/var/lib/macksie-node/                  HOME for service user
  .config/macksie/                      State directory
    identity.json                       Kin identity
    keys.json                           Device keys
    device.json                         Device record
    core.json                           Configuration
    auth-token                          Bearer token
    vault_keys.json                     Vault encryption keys
    outbox/                             Pending events
    messages/                           Local messages
    ...                                 Module state subdirectories
  claimed                               Marker file (present when claimed)

/var/log/macksie-node/                  Log directory (systemd journal)
```

## Service User

- Name: `macksie-node`
- Shell: `/usr/sbin/nologin`
- No interactive login
- No home directory outside state dir
- Owns `/var/lib/macksie-node` and `/var/log/macksie-node`

## Systemd Hardening

The canonical service includes:

- `ProtectSystem=strict` — root filesystem read-only
- `ProtectHome=true` — no access to /home
- `CapabilityBoundingSet=` — no Linux capabilities
- `SystemCallFilter=@system-service` — restricted syscalls
- `NoNewPrivileges=true` — no privilege escalation
- `PrivateTmp=true` — isolated /tmp
- `PrivateDevices=true` — no device access
- `RestrictAddressFamilies=AF_UNIX AF_INET AF_INET6` — limited sockets
- `UMask=0077` — private files
- `ProtectKernelTunables/Modules/Logs=true` — no kernel access
- `ProtectClock=true` — no clock modification
- `ProtectHostname=true` — no hostname changes
- `RestrictNamespaces=true` — no namespace creation
- `MemoryDenyWriteExecute=true` — W^X enforcement
- `SystemCallArchitectures=native` — no foreign architectures

## Network Exposure

### Unclaimed State

| Port | Address | Purpose |
|------|---------|---------|
| 7331 | 127.0.0.1 | Health endpoint (NODE_UNCLAIMED) |

No public listeners. No external binding.

### Claimed State

| Port | Address | Protocol | Purpose | Auth |
|------|---------|----------|---------|------|
| 7331 | 127.0.0.1 | TCP | Local API | Bearer token (health exempt) |
| 7332 | 0.0.0.0 | TCP | LAN API | TLS + bearer token |
| 47331 | 0.0.0.0 | UDP | Mesh announcements | Signed |
| 47332 | 0.0.0.0 | UDP | Mesh relay | Signed |

Port 7332 and mesh ports require TLS certificates to be configured before
they will bind. An unclaimed or freshly claimed node does not expose these
unless explicitly configured.
