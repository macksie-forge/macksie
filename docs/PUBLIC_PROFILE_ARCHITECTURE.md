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
- Project-owned Ward addresses such as `herald.macksie.com` and
  `vault.macksie.com` host public product previews from the central site. They
  are not personal profiles and must be registered as explicit hostnames; do
  not route them through an identity owner's profile service.
- The node may run inside a virtual machine or directly on physical hardware.
  In either case, it remains the owner's node.

## Two Views at the Owner's Address

**Product requirement recorded 2026-10-18:** Visiting `name.macksie.com` without
an owner session shows that person's intentionally public profile. The owner
signs in at the same address and gets the private home for drafts, personal
albums, relationships, orders, and controls. Sign-in does not change the page
seen by other visitors.

This is a requirement, not an implementation claim. The profile API/service
must enforce it before serving private bytes:

1. Resolve the request to the hostname owner and verify that owner's session.
   A visitor signed into their own unrelated Macksie identity is still an
   outside visitor at this hostname.
2. Without a valid owner session, return only records explicitly marked
   public. Do not include private data in HTML, JSON boot payloads, preload
   data, search snippets, or client-side state.
3. With a valid owner session, serve the owner's private view from the owner's
   node. Treat logout, session expiry, and revocation as immediate returns to
   the public view.
4. If Kin sharing is enabled, a trusted person receives only the exact
   separately authorized resource. A Kin relationship alone never unlocks
   the owner's whole private view.
5. Set `Cache-Control: private, no-store` and `Vary: Cookie` on authenticated
   responses; configure the edge to bypass cache for every personal hostname
   and authenticated request. Do not rely on `Vary` alone if the proxy can
   ignore it. Purge old cached profile pages before enabling private sessions.
6. Enforce authorization server-side on every API, media, download, order, and
   preview route. Hiding a button or DOM panel is not access control.

The public profile can display creator-owned offers: free items, tips,
pay-what-you-want, fixed-price goods, memberships, and commissions. Payment
status must be verified by the configured rail before any paid item is
unlocked. See `docs/MACKSIE_VALUE_EXCHANGE_PLAN.md`; payment UI shown on the
main site is only a preview until those flows exist.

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
| Cloudflare Tunnel | `infra/node-package/cloudflare/` | 443 (public) | Routes the owner's explicitly configured identity hostname to localhost:8080 |
| Ward previews | `web/macksie-com/wards/` | Cloudflare Pages | Serves project-owned public previews from explicit Ward hostnames |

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

## Project and Personal Addresses

| Aspect | Central (`macksie.com`) | Ward (`herald.macksie.com`) | Personal (`name.macksie.com`) |
|--------|------------------------|----------------------------|-------------------------------|
| Hosting | Cloudflare Pages | Cloudflare Pages | Owner's physical node |
| Availability | High (cloud) | High (cloud) | Honest (only when node is online) |
| Content | Project info and discovery | Public Ward product preview | Owner's public profile and identity |
| Ownership | Macksie project | Macksie project | Individual identity owner |
| Routing | Exact project domain | Explicit Ward hostname list | Owner-specific route; never wildcard-hosted by the project site |
| Fallback | N/A | Central static preview | None — intentional |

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
