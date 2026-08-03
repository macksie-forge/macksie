# Scarlett — Personal Node Operations Guide

> **Status: DESIGN ONLY** — Nothing described here is built yet. All commands, paths,
> and behaviors are conceptual. This document will be updated as the founder network
> is implemented.

---

## Overview

| Field | Value |
|-------|-------|
| **Identity** | Scarlett |
| **Domain** | scarlett.macksie.com |
| **Deployment** | Isolated bare-metal systemd service on macksie-server (Ubuntu 26.04) |
| **Service account** | `macksie-scarlett` (dedicated Linux user) |
| **Home directory** | `/home/macksie-scarlett/` |
| **Config path** | `/home/macksie-scarlett/.config/macksie/` |
| **State path** | `/home/macksie-scarlett/.local/share/macksie/` |
| **Binary** | `/home/macksie-scarlett/.local/bin/macksie-core` or `/usr/local/bin/macksie-core` |
| **Service** | `macksie-core.service` (system system service) |
| **Host** | Always-on home server (macksie-server, 192.168.1.10) |
| **Role** | Protected personal node · Founder node |
| **Availability** | Expected online (always-on host) |
| **Autostart** | Yes — systemd `WantedBy=multi-user.target` |

Scarlett's node is a protected personal node. It runs the same Macksie Core
binary as every other node, but with additional publishing defaults and a
guardian authority model.

Node isolation is achieved through a dedicated service account with its own
home directory, config path, state directory, keys, backup set, and network
authorization — not through virtualization.

---

## Resource Allocation

Scarlett's node shares the home server's resources with other services (Docker,
etc.). Macksie Core is a lightweight Rust binary:

| Resource | Available on Host | Notes |
|----------|-------------------|-------|
| CPU | AMD A4-5000, 4 cores | Shared with host services |
| RAM | ~5.2 GB available | Shared with Docker and host OS |
| Storage | 71 GB root + 1.8 TB `/storage` + 433 GB `/mnt/backup` | Config on root, data on `/storage` or dedicated path |
| Network | Direct LAN access | Host networking (no VM bridge needed) |

---

## Operations

Operations use `systemctl` on the home server, not `virsh`. Scarlett's node
runs as a system-level systemd service under the `macksie-scarlett` service account.

```bash
# Service lifecycle (from macksie-server)
ssh macksie-server "sudo systemctl start macksie-core"    # start (if service is system-wide)
ssh macksie-server "sudo systemctl stop macksie-core"     # stop
ssh macksie-server "sudo systemctl restart macksie-core"  # restart
ssh macksie-server "systemctl status macksie-core"        # status
ssh macksie-server "journalctl -u macksie-core -f"        # logs

# Direct access as Scarlett's service account
ssh macksie-server "sudo -u macksie-scarlett bash"
```

---

## Health Checks

### Public

```
GET https://scarlett.macksie.com/healthz
```

### Private

```bash
ssh scarlett-node "curl -s http://127.0.0.1:7331/healthz"
```

The public health endpoint returns only operational status — never protected-account
status, publishing defaults, or guardian authority details.

---

## Protected Publishing Defaults

Scarlett's node enforces conservative publishing defaults by configuration, not
by identity type. These defaults apply to all content originating from this node:

| Default | Behavior |
|---------|----------|
| **Search indexing** | Disabled — content not indexed by public search engines |
| **Stranger messaging** | Blocked — unknown identities cannot initiate contact |
| **Location disclosure** | Blocked — no public location, school, or device info |
| **Auto photo publication** | Disabled — photos are never auto-published |
| **Public publishing** | Requires explicit approval before any content goes public |

These defaults are enforced locally by the node — they are internal policy,
not identity flags that other nodes can read.

---

## Guardian Authority Model

Maxwell holds narrow, auditable guardian authorities granted via signed Kin
events, revocable by Scarlett at any time.

### What Maxwell CAN do

| Authority | Scope |
|-----------|-------|
| **Service maintenance** | Start, stop, restart the systemd service, manage the host server |
| **Signed updates** | Install Macksie Core updates that pass signature verification |
| **Backups** | Create, store, and restore encrypted backups |
| **Recovery assistance** | Help restore the node after failure (without accessing content) |
| **Publishing approval** | Approve or deny content Scarlett requests to publish publicly |
| **Safety restrictions** | Manage the protected publishing defaults listed above |

### What Maxwell CANNOT do

| Prohibited action | Why |
|-------------------|-----|
| Read all messages | Storage and content access are separate permissions |
| Read all Vault objects | Vault encryption keys belong to Scarlett only |
| Impersonate Scarlett | Identity keys are Scarlett's alone |
| Export Scarlett's identity key | The private key never leaves the node |
| Publish as Scarlett | Publishing requires Scarlett's explicit request + approval |
| Remove audit history | Audit logs are append-only and tamper-evident |
| Grant himself new capabilities | Authority grants require Scarlett's signature |

These prohibitions are enforced by the Kin protocol — it does not define
operations that would allow them.

---

## Authority Separation

Scarlett's node separates authority into five distinct capabilities. Each is
independently grantable and revocable:

1. **Storage** — The right to hold encrypted fragments on behalf of the node.
   A storage node cannot read the fragments it holds.

2. **Content access** — The right to decrypt and read specific Vault objects.
   Granted per-object, not in bulk.

3. **Recovery** — The right to assist in restoring the node after failure.
   Recovery does not imply content access or identity control.

4. **Publishing** — The right to approve or deny content for public visibility.
   Publishing authority does not imply content access.

5. **Node administration** — The right to manage the service (start, stop, update,
   backup). Administration does not imply any data-level authority.

No single party holds all five. Maxwell holds node-admin, backups, recovery,
and publishing approval. Scarlett holds storage, content access, and her
identity keys.

---

## Protected-Account Privacy

Scarlett's protected-account status is **private account policy**, never exposed
through: public profile HTML/metadata, address-registry responses, offline pages,
error messages, Kin messages to unrelated identities, or health check endpoints.

External observers see only a personal node — they cannot determine why defaults
are conservative or who holds guardian authority.

---

## Backup and Restore

Backup uses restic/rsync for config, state, and Vault data (no qcow2 snapshots —
Scarlett's node is not a VM). Three-layer approach with these differences:

- **No VM snapshots.** Config and state are backed up directly via restic/rsync.
- **Encrypted data** is encrypted with a key Scarlett controls. Maxwell can
  store the backup but cannot decrypt it.
- **Identity/config export** decryption key is held by Scarlett or in a sealed
  recovery kit.
- **Restore**: Maxwell can reinstall the service and restore config files
  (node-administration authority), but steps requiring decryption need
  Scarlett's keys. Maxwell cannot complete a full restore alone.
- **Backup metadata** (timestamps, sizes, checksums) is visible to Maxwell for
  operational purposes. Backup content is not.

---

## Revoke / Migrate / Remove

Same protocol as Maxwell's node, with the constraint that Scarlett's encrypted
data and identity keys must be transferred by Scarlett (or with Scarlett's
keys). Maxwell can manage service-level operations but cannot access data during
transit. Complete removal also revokes all guardian authorities associated
with this node.

---

## Autostart Configuration

The systemd service starts automatically with the host:

```bash
sudo systemctl enable macksie-core
```

The service is configured with `WantedBy=multi-user.target` and waits for
`network-online.target` before starting. The home server is always-on, so
Scarlett's node is expected to be continuously available.

---

## Design Notes

- Scarlett's node runs as a bare-metal systemd service, not a VM. Node
  isolation is achieved through the dedicated service account.
- The old test VM `macksie-scarlett-test` is preserved until founder nodes are
  fully operational.
- Guardian authority is enforced by the Kin protocol — no code path allows
  Maxwell to exceed his granted authorities.
- Protected publishing defaults are node-local config, not part of the
  identity record, and not visible to other nodes.

---

*Last updated: 2026-08-02 · Status: DESIGN ONLY*
