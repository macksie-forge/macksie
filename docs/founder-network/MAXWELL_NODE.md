# Maxwell — Personal Node Operations Guide

> **Status: DESIGN ONLY** — Nothing described here is built yet. All commands, paths,
> and behaviors are conceptual. This document will be updated as the founder network
> is implemented.

---

## Overview

| Field | Value |
|-------|-------|
| **Identity** | Maxwell |
| **Domain** | maxwell.macksie.com |
| **VM name** | macksie-maxwell |
| **Host** | MegaDesk (Dell OptiPlex 7010, Fedora 44 KDE, 16 GB RAM) |
| **Role** | Primary personal node · Founder reference implementation · Daily-use test node |
| **Availability** | Online while MegaDesk is powered on |
| **Autostart** | Yes — VM starts with host |

Maxwell's node is the first founder node and the reference implementation for all
personal-node operations. It runs Macksie Core as a systemd service inside a
Debian 12 VM managed by KVM/libvirt on MegaDesk.

**Note:** Maxwell is the only founder node using virtualization. This is a
deployment choice enabled by MegaDesk's KVM/libvirt support — not a protocol
requirement. Scarlett's and Trinity's nodes run as bare-metal systemd services
on their respective hosts.

---

## Resource Allocation

| Resource | Allocation |
|----------|------------|
| vCPU | 2 |
| RAM | 2–4 GB (adjustable) |
| System disk | 30–50 GB (qcow2, at `/home/maxwell/vms/images/macksie-maxwell.qcow2`) |
| Network | Bridged or NAT with port forwarding for LAN (7332) and local (7331) |

Resources are modest because Macksie Core is a lightweight Rust binary. The system
disk holds the OS, Macksie Core binary, and configuration state. Encrypted user
data (Vault) may grow and should be monitored.

---

## Operations

All operations are performed from the host (MegaDesk) via `virsh` or from inside
the VM via `systemctl`.

```bash
# VM lifecycle
virsh start macksie-maxwell
virsh shutdown macksie-maxwell
virsh reboot macksie-maxwell
virsh domstate macksie-maxwell

# Service lifecycle (inside VM or via SSH)
ssh macksie-maxwell "sudo systemctl restart macksie-core"
ssh macksie-maxwell "systemctl status macksie-core"
ssh macksie-maxwell "journalctl -u macksie-core -f"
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

Performed over the private Beacon network (WireGuard) or SSH:

```bash
# Through private network
ssh maxwell-node "curl -s http://127.0.0.1:7331/healthz"

# Local API from inside the VM
curl -s http://127.0.0.1:7331/healthz
```

The local API (`127.0.0.1:7331`) is never exposed to the public internet.

---

## Backup

Three independent backup layers:

1. **System disk snapshot** — qcow2 external snapshot (OS + binary + config).
2. **Encrypted data disk** — Vault files and user data, encrypted at rest.
3. **Identity and config export** — `~/.config/macksie/` (keys.json, identity.json,
   device.json, core.json) as an encrypted archive.

Backups stored on MegaDesk and optionally on macksie-server (192.168.1.10).

---

## Restore

### From backup

1. Create a new VM or reuse the existing one.
2. Restore the system disk snapshot.
3. Restore the encrypted data disk (requires backup decryption key).
4. Restore identity/config files to `~/.config/macksie/`.
5. Start Macksie Core; verify identity continuity via the Kin protocol.

### From scratch

1. Provision a fresh Debian 12 VM with the standard Macksie node image.
2. Install Macksie Core binary.
3. Import identity/config from encrypted archive.
4. Start Macksie Core; the node reconnects to the Kin network and syncs state
   from peer nodes (continuity ledger, replication fragments).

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

1. Take a system disk snapshot and export identity/config.
2. Provision the new VM on the replacement host.
3. Restore from snapshot and config.
4. Update the node's device record in the Kin protocol (new device fingerprint).
5. Verify identity continuity — the Kin ledger must confirm the same identity
   on the new device without resurrection.
6. Decommission the old VM.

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
