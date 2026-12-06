# Systemd Service Consolidation

**Date:** 2026-08-02
**Branch:** `infra/mimo-canonical-node-package`

## Summary

Three competing systemd service definitions existed across `deploy/`, `os/`, and
`infra/`. This document records the consolidation decision and migration path.

## Canonical Unit

**`infra/node-package/macksie-core.service`** is the single canonical bare-metal
Linux node service definition.

- Service user: `macksie-node` (system user, /usr/sbin/nologin)
- Configuration: `/var/lib/macksie-node/.config/macksie/`
- State: `/var/lib/macksie-node/`
- Binary: `/usr/local/bin/macksie-core`
- Hardening: Full (ProtectSystem=strict, ProtectHome=true, CapabilityBoundingSet=,
  SystemCallFilter=@system-service, etc.)

## Retired Units

### `deploy/macksie-core.service` — OBSOLETE

| Field | Value |
|-------|-------|
| Classification | OBSOLETE |
| User | calling user (%) |
| State | `~/.config/macksie` |
| Binary | `%h/.local/bin/macksie-core` |
| Hardening | Partial (ProtectSystem=full, ProtectHome=read-only) |
| Unique behavior | User-level unit for desktop development |
| Replacement | `infra/node-package/macksie-core.service` |
| Action | Retained for reference. Added clear OBSOLETE header. |

The desktop user-level service was useful for development but lacks the isolation,
dedicated user, and hardened boundaries required for a production bare-metal node.
Its unique behavior (user-level systemd, development convenience) is intentionally
discarded — development use should use `cargo run` or a local override.

### `os/etc/systemd/system/macksie-core.service` — OBSOLETE (bare-metal)

| Field | Value |
|-------|-------|
| Classification | OBSOLETE for bare-metal deployments |
| User | `macksie` |
| State | `/var/lib/macksie` |
| Binary | `/usr/local/bin/macksie-core` (with OTA slot override) |
| Hardening | Full (comparable to canonical) |
| Unique retained behavior | OTA slot-based `ExecStart` via drop-in, `macksie-credentials.service` dependency, `macksie-ensure-state` ExecStartPre |
| Replacement | `infra/node-package/macksie-core.service` |
| Action | Retained for Macksie OS image builds. Added clear OBSOLETE header for bare-metal. |

The OS-image service is designed for the Macksie OS appliance image, which uses a
different provisioning model (OTA updates, credential service, slot-based binary
replacement). These behaviors are intentionally not carried into the bare-metal
node package. If an OS image is ever built using the bare-metal installer, the
OS-specific units should be adapted to use the `macksie-node` user and paths.

### Other OS-specific units (not competing, retained as-is)

| Unit | Classification | Notes |
|------|---------------|-------|
| `macksie-update.service` | OS-image only | OTA update application — not needed for bare-metal |
| `macksie-recovery.service` | OS-image only | Recovery console — not needed for bare-metal |
| `macksie-firstboot.service` | OS-image only | First-boot wizard — not needed for bare-metal |
| `macksie-credentials.service` | OS-image only | Credential provisioning — not needed for bare-metal |

These are part of the Macksie OS appliance image and have no equivalent in the
bare-metal node package. They are not competing definitions.

## Migration Path

For any system currently using `deploy/macksie-core.service` or
`os/etc/systemd/system/macksie-core.service` for bare-metal deployment:

1. Stop the old service: `sudo systemctl stop macksie-core`
2. Disable the old service: `sudo systemctl disable macksie-core`
3. Install the canonical package: `sudo ./infra/node-package/install-node.sh --binary /path/to/macksie-core --upgrade`
4. Migrate state if needed: copy `~/.config/macksie/` contents to
   `/var/lib/macksie-node/.config/macksie/` and fix ownership:
   `sudo chown -R macksie-node:macksie-node /var/lib/macksie-node`
5. Remove the old service file: `sudo rm /etc/systemd/system/macksie-core.service`
6. Reload systemd: `sudo systemctl daemon-reload`

**Important:** State migration is only needed when changing the base directory.
The `base_dir` parameter or `HOME` environment variable determines where
macksie-core looks for state. The canonical package sets `HOME=/var/lib/macksie-node`.

## What Was Preserved

- The OS-image OTA update mechanism is preserved unchanged in `os/`
- The desktop development workflow is preserved (use `cargo run` directly)
- The canonical `infra/node-package/` is the only unit used for bare-metal

## What Was Intentionally Discarded

- Desktop user-level convenience (use `cargo run` or `systemd --user` locally)
- OTA slot-based binary replacement (bare-metal uses direct binary replacement)
- `macksie-credentials.service` dependency (bare-metal manages credentials locally)
- `macksie-ensure-state` ExecStartPre (bare-metal installer handles state setup)
