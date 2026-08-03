# Owner-Hosted Public Profile Architecture

This document describes the Macksie owner-hosted public profile system — the
architecture that serves personal Macksie profiles (e.g. `maxwell.macksie.com`)
directly from the identity owner's node.

## Verified Milestone

> On August 2, 2026, Maxwell's claimed Macksie node successfully restored
> `maxwell.macksie.com` automatically after a full reboot. The
> `macksie-core.service` started automatically. The public profile returned
> online without manual intervention. The profile is served by Maxwell's own
> node. There is no cloud-hosted profile mirror or fallback. This is the
> intended Macksie ownership model.

## The Core Hosting Rule

> A personal Macksie profile is served only by its owner's Macksie node.

- `maxwell.macksie.com` is unavailable when Maxwell's node is offline.
- It automatically returns when the node comes back online.
- There is no cloud profile mirror, no static fallback, and no central
  infrastructure that owns personal profiles.
- The central `macksie.com` site may remain online for public information,
  discovery, and node connection instructions — it never hosts personal profiles.
- The node may run inside a virtual machine or directly on physical hardware.
  In either case, it remains the owner's node.

## Architecture

### Request Path

```
Browser
  ↓ HTTPS
Cloudflare Edge (CDN)
  ↓ Cloudflare Tunnel (encrypted)
cloudflared (on node host)
  ↓ HTTP 127.0.0.1:8080
Public Profile Server (Python)
  ↓ queries 127.0.0.1:7331/health
Macksie Core (Rust, the Keep)
```

### Components

| Component | File | Port | Role |
|-----------|------|------|------|
| Macksie Core | `core/src/` | 7331 (local), 7332 (LAN) | Protocol engine, identity, health |
| Public Profile Server | `infra/node-package/public-profile-server` | 8080 (localhost only) | Serves profile HTML + health endpoints |
| Cloudflare Tunnel | `infra/node-package/cloudflare/` | 443 (public) | Routes `*.macksie.com` to localhost:8080 |

### Systemd Services

| Service | File | Starts When |
|---------|------|-------------|
| `macksie-core.service` | `infra/node-package/macksie-core.service` | Node is claimed |
| `macksie-node-unclaimed.service` | `infra/node-package/macksie-node-unclaimed.service` | Node is unclaimed |
| `macksie-node-public-profile.service` | `infra/node-package/macksie-node-public-profile.service` | Node is claimed |
| `cloudflared-macksie.service` | `infra/node-package/cloudflare/cloudflared-macksie.service` | Tunnel config exists |

All services:
- Run as the dedicated `macksie-node` system user (never root)
- Have filesystem isolation (`ProtectSystem=strict`, `ProtectHome=true`)
- Have full security hardening (no new privileges, no capabilities, restricted syscalls)
- Restart on failure with a 5-second delay
- Respect `StartLimitBurst=5` within a 300-second window
- Depend on `network-online.target` for reliable startup after reboot

## Central vs. Personal Nodes

| Aspect | Central (`macksie.com`) | Personal (`*.macksie.com`) |
|--------|------------------------|---------------------------|
| Hosting | Cloud infrastructure | Owner's physical node |
| Availability | High (cloud) | Honest (only when node is online) |
| Content | Project info, discovery | Owner's profile, Wards, identity |
| Ownership | Macksie project | Individual identity owner |
| Fallback | N/A | None — intentional |

## Profile Server Configuration

The public profile server is configured via environment variables. This allows
the same server to serve any identity's profile without code changes.

| Variable | Purpose | Example |
|----------|---------|---------|
| `MACKSIE_HOSTNAME` | Public hostname | `maxwell.macksie.com` |
| `MACKSIE_DISPLAY_NAME` | Display name on profile | `Maxwell` |
| `MACKSIE_HANDLE` | Social handle | `@macksie1984` |
| `MACKSIE_PROFILE_DIR` | Path to HTML template directory | `/usr/local/lib/macksie-node/public-profile` |
| `MACKSIE_STATE_DIR` | Node state directory | `/var/lib/macksie-node` |
| `MACKSIE_IDENTITY_FILE` | Path to identity.json | `/var/lib/macksie-node/.config/macksie/identity.json` |
| `MACKSIE_PROFILE_PORT` | Listen port (default: 8080) | `8080` |
| `MACKSIE_CORE_HEALTH_URL` | Core health endpoint URL | `http://127.0.0.1:7331/health` |

Per-node identity overrides can be placed in `/var/lib/macksie-node/profile.env`
(loaded by the systemd service via `EnvironmentFile=-`).

## Health Check Endpoints

### `/healthz` — Liveness Probe

Confirms the HTTP process is running. Always returns 200.

```bash
curl -s http://127.0.0.1:8080/healthz | python3 -m json.tool
```

Response:
```json
{
  "status": "ok",
  "service": "macksie-public-profile",
  "uptime_seconds": 3600
}
```

### `/readyz` — Readiness Probe

Confirms the node can serve its profile. Returns 200 when ready, 503 when not.

Checks:
1. Node has been claimed (identity initialized)
2. Identity file is loadable
3. Core health endpoint responds
4. Profile template is loaded

```bash
curl -s http://127.0.0.1:8080/readyz | python3 -m json.tool
```

Response (ready):
```json
{
  "status": "ready",
  "checks": {
    "node_claimed": true,
    "identity_loadable": true,
    "core_reachable": true,
    "template_loaded": true
  }
}
```

### `/health` — Legacy Health Check

The original health endpoint, retained for backward compatibility.

### Core Health

The Macksie Core also exposes its own health endpoint:

```bash
curl -s http://127.0.0.1:7331/health | python3 -m json.tool
```

## Service Startup and Recovery

### Boot Sequence

1. System boots → `network-online.target` reached
2. `macksie-core.service` starts (gated by `ConditionPathExists=claimed`)
3. `macksie-node-public-profile.service` starts (same condition, after Core)
4. `cloudflared-macksie.service` starts (after profile server, when config exists)

### Failure Recovery

- All services have `Restart=on-failure` with `RestartSec=5`
- `StartLimitBurst=5` within `StartLimitIntervalSec=300` prevents restart loops
- `WatchdogSec` is configured for systemd watchdog monitoring
- The profile server queries Core on every request — if Core is down, the
  profile page still loads but shows "NODE OFFLINE"

### Reboot Behavior

On reboot:
1. `maxwell.macksie.com` becomes unavailable (Cloudflare returns 502/521)
2. System boots, network comes online
3. `macksie-core.service` starts automatically
4. `macksie-node-public-profile.service` starts automatically
5. `cloudflared-macksie.service` reconnects the tunnel
6. `maxwell.macksie.com` returns online — typically within 60 seconds

## Log Inspection

```bash
# Core service logs
sudo journalctl -u macksie-core -n 50 --no-pager

# Profile server logs
sudo journalctl -u macksie-node-public-profile -n 50 --no-pager

# Cloudflare tunnel logs
sudo journalctl -u cloudflared-macksie -n 50 --no-pager

# All Macksie services
sudo journalctl -u 'macksie-*' -u 'cloudflared-*' -n 100 --no-pager
```

## Reboot Validation Procedure

### Before Reboot

```bash
# Record pre-reboot state
curl -s http://127.0.0.1:8080/healthz | python3 -m json.tool
curl -s http://127.0.0.1:8080/readyz | python3 -m json.tool
curl -s http://127.0.0.1:7331/health | python3 -m json.tool
sudo systemctl status macksie-core
sudo systemctl status macksie-node-public-profile
sudo systemctl status cloudflared-macksie
curl -sI https://maxwell.macksie.com/ | head -5
```

### Reboot

```bash
sudo reboot
```

### After Reboot (wait ~60 seconds)

```bash
# Verify all services recovered
curl -s http://127.0.0.1:8080/healthz | python3 -m json.tool
curl -s http://127.0.0.1:8080/readyz | python3 -m json.tool
curl -s http://127.0.0.1:7331/health | python3 -m json.tool
sudo systemctl status macksie-core
sudo systemctl status macksie-node-public-profile
sudo systemctl status cloudflared-macksie
curl -sI https://maxwell.macksie.com/ | head -5
```

### Verification Checklist

- [ ] `maxwell.macksie.com` returned 502/521 during reboot
- [ ] `maxwell.macksie.com` returns 200 after recovery
- [ ] `macksie-core.service` is active
- [ ] `macksie-node-public-profile.service` is active
- [ ] `cloudflared-macksie.service` is active
- [ ] `/healthz` returns `{"status": "ok"}`
- [ ] `/readyz` returns `{"status": "ready"}`
- [ ] No cloud mirror or static fallback was used

## Known Limitations

1. **DNS propagation**: Cloudflare tunnel reconnection depends on the tunnel
   re-registering its edge connection, which is typically fast (< 60s) but
   not guaranteed.

2. **Single point of failure**: The profile is only available when the
   physical node is online. This is intentional — honest availability over
   comforting fallbacks.

3. **Python profile server**: The current production profile server is
   Python-based. A Rust implementation exists at `core/src/personal_node.rs`
   but is not yet wired into the running binary. The Rust version generates
   profile HTML from identity data rather than serving a static template.

4. **Profile HTML is per-node**: Each node's profile template is installed
   locally. Ward content in the template reflects the owner's chosen display,
   not a real-time query of Core's Ward state.

5. **No hostname proof**: The `/.well-known/macksie-node` endpoint marks
   `hostname_proof` as `unimplemented`. Cryptographic proof that the node
   is authorized to serve a particular hostname is planned for a future
   milestone.

6. **WatchdogSec requires systemd notification**: The services declare
   `WatchdogSec` but use `Type=simple` rather than `Type=notify`. Systemd
   monitors process liveness (the process hasn't crashed) but not
   application-level readiness. Upgrading to `Type=notify` with sd_notify
   support is a future improvement.

## Next Recommended Milestone

1. **Wire `personal_node.rs` into the binary** — Replace the Python profile
   server with the Rust implementation that generates profile HTML from
   identity data. This eliminates the Python dependency and makes the
   profile a first-class part of the Keep.

2. **Implement hostname proof** — Cryptographic proof in
   `/.well-known/macksie-node` that the serving node is authorized by the
   Directory to serve a particular hostname.

3. **Support multiple subdomains** — Extend the Cloudflare tunnel ingress
   rules to route `scarlett.macksie.com` and other owner-controlled
   subdomains to their respective nodes.

4. **Upgrade to `Type=notify`** — Add sd_notify support to Macksie Core so
   systemd can track real application readiness, not just process liveness.

5. **Add profile caching with honest status** — Cache the rendered profile
   for performance but invalidate on identity changes and always reflect
   real-time Core health in the status indicator.
