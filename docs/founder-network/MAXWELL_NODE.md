# Maxwell — Personal Node Operations Guide

> **Status:** An unclaimed node is already installed and running on MegaDesk as a
> bare-metal systemd service. This document describes the operational guide for
> Maxwell's claimed node.

---

## Overview

| Field | Value |
|-------|-------|
| **Identity** | Maxwell |
| **Domain** | maxwell.macksie.com |
| **Host** | MegaDesk (Dell OptiPlex 7010, Fedora 44 KDE, 16 GB RAM) |
| **Deployment** | Bare-metal systemd service |
| **Service account** | `macksie-node` |
| **State directory** | `/var/lib/macksie-node` |
| **Binary** | `/usr/local/bin/macksie-core` |
| **Service** | `macksie-core.service` (system-level) |
| **Role** | Primary personal node · Founder reference implementation · Daily-use test node |
| **Availability** | Online while MegaDesk is powered on |
| **Autostart** | Yes — service starts with host |

Maxwell's node is the first founder node and the reference implementation for all
personal-node operations. It runs Macksie Core as a bare-metal systemd service
on MegaDesk, installed via `infra/node-package/install-node.sh`. An unclaimed
node is already installed and running — the next step is to claim it with
Maxwell's identity.

All three founder nodes use the same bare-metal systemd deployment model. The
node package at `infra/node-package/` provides the install script, systemd
service units (claimed and unclaimed), and the `macksie-node` management CLI.

---

## Resource Allocation

Macksie Core is a lightweight Rust binary that shares MegaDesk's resources.
No dedicated VM or virtualization overhead is required.

| Resource | Notes |
|----------|-------|
| CPU | Shares host CPU (Intel i5-3570K, 4 cores) |
| RAM | Lightweight — typically under 100 MB |
| Storage | State at `/var/lib/macksie-node`; Vault data may grow over time |
| Network | Loopback (7331) and LAN (7332) on host interfaces |

---

## Operations

All operations are performed directly on MegaDesk via `systemctl` and the
`macksie-node` CLI.

```bash
# Service lifecycle
sudo systemctl start macksie-core
sudo systemctl stop macksie-core
sudo systemctl restart macksie-core
sudo systemctl status macksie-core

# Logs
journalctl -u macksie-core -f
journalctl -u macksie-core --since "1 hour ago"

# Management CLI
macksie-node status
macksie-node health
```

---

## Health Checks

### Public health check

Verify that `maxwell.macksie.com` is reachable and serving the expected response
through the Macksie ingress layer:

```
GET https://maxwell.macksie.com/healthz
```

This confirms: DNS resolves, TLS terminates, ingress routes to the live node,
and Macksie Core responds.

### Private health check

Performed over the private Beacon network (WireGuard) or locally:

```bash
# Local API on MegaDesk
curl -s http://127.0.0.1:7331/healthz

# Through private network from another node
ssh megadesk "curl -s http://127.0.0.1:7331/healthz"
```

The local API (`127.0.0.1:7331`) is never exposed to the public internet.

---

## Backup

Three independent backup layers:

1. **State directory backup** — restic/rsync of `/var/lib/macksie-node` (binary config, Kin state, continuity ledger).
2. **Encrypted data** — Vault files and user data, encrypted at rest.
3. **Identity and config export** — `/var/lib/macksie-node/` config files (keys.json, identity.json,
   device.json, core.json) as an encrypted archive.

Backups stored on MegaDesk and optionally on macksie-server (192.168.1.10).

```bash
# Example restic backup
restic -r /mnt/backup/macksie-maxwell backup /var/lib/macksie-node

# Example rsync to remote
rsync -az --delete /var/lib/macksie-node/ maxwell@macksie-server:/backup/maxwell-node/
```

---

## Restore

### From backup

1. Stop the service: `sudo systemctl stop macksie-core`.
2. Restore `/var/lib/macksie-node` from restic/rsync backup.
3. Restore encrypted data (requires backup decryption key).
4. Start Macksie Core; verify identity continuity via the Kin protocol.

### From scratch

1. Run `infra/node-package/install-node.sh` on MegaDesk (or the replacement host).
2. Import identity/config from encrypted archive into `/var/lib/macksie-node`.
3. Enable and start the service: `sudo systemctl enable --now macksie-core`.
4. The node reconnects to the Kin network and syncs state from peer nodes
   (continuity ledger, replication fragments).

---

## Revoke

If Maxwell's node is compromised or the hardware is lost:

1. From another authorized device (Scarlett's node, or a recovery device), issue
   a Kin revocation event targeting Maxwell's node authorization.
2. The revocation propagates to all connected nodes.
3. The compromised node can no longer participate in the Kin network.
4. Rotate any shared secrets (WireGuard keys, backup encryption keys).

Revocation is a protocol-level operation — it does not require physical access
to the compromised node.

---

## Migrate

To move Maxwell's node to replacement hardware:

1. Export identity/config from `/var/lib/macksie-node` and back up encrypted data.
2. Run `infra/node-package/install-node.sh` on the replacement host.
3. Import identity/config into the new node's `/var/lib/macksie-node`.
4. Update the node's device record in the Kin protocol (new device fingerprint).
5. Verify identity continuity — the Kin ledger must confirm the same identity
   on the new device without resurrection.
6. Remove the old node: `sudo systemctl disable --now macksie-core` and
   `sudo userdel -r macksie-node`.

---

## Complete Removal

To permanently remove Maxwell's node:

1. Revoke the node's Kin authorization from another device.
2. Destroy the VM: `virsh destroy macksie-maxwell && virsh undefine macksie-maxwell`.
3. Delete the disk image: `rm /home/maxwell/vms/images/macksie-maxwell.qcow2`.
4. Remove config: `rm -rf ~/.config/macksie/` (inside the VM, already gone).
5. Remove DNS records for `maxwell.macksie.com` if desired.
6. Remove WireGuard peer entries from other nodes.
7. Delete backups (after confirming no other node depends on them).

---

## Autostart Configuration

The VM starts automatically when MegaDesk boots:

```bash
virsh autostart macksie-maxwell
```

Inside the VM, Macksie Core starts via systemd (`macksie-core.service`),
enabled with `sudo systemctl enable macksie-core`. The service waits for
`network-online.target` before starting.

---

## Design Notes

- Maxwell's node is the reference implementation. Once proven, Scarlett's and
  Trinity's nodes follow the same protocol patterns with their respective
  bare-metal deployment customizations.
- The old test VM `macksie-scarlett-test` is preserved until founder nodes are
  fully operational.
- Maxwell's VM is the only founder node using virtualization. Scarlett and
  Trinity deploy directly to their permanent hosts as bare-metal services.

---

*Last updated: 2026-08-02 · Status: DESIGN ONLY*
