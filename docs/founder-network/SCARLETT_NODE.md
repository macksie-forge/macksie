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
| **VM name** | macksie-scarlett |
| **Host** | Always-on home server |
| **Role** | Protected personal node · Founder node |
| **Availability** | Expected online (always-on host) |
| **Autostart** | Yes — VM starts with host |

Scarlett's node is a protected personal node. It runs the same Macksie Core
binary as every other node, but with additional publishing defaults and a
guardian authority model.

---

## Resource Allocation

| Resource | Allocation |
|----------|------------|
| vCPU | 2 |
| RAM | 2–4 GB (adjustable) |
| System disk | 30–50 GB (qcow2, at `/home/maxwell/vms/images/macksie-scarlett.qcow2`) |
| Network | Bridged or NAT with port forwarding for LAN (7332) and local (7331) |

---

## Operations

All operations follow the same pattern as Maxwell's node (see
[MAXWELL_NODE.md](MAXWELL_NODE.md)). Replace `macksie-maxwell` with
`macksie-scarlett` in all `virsh` and `ssh` commands.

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
| **VM maintenance** | Start, stop, reboot, resize, snapshot the VM |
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

5. **Node administration** — The right to manage the VM (start, stop, update,
   backup). Administration does not imply any data-level authority.

No single party holds all five. Maxwell holds node-admin, backups, recovery,
and publishing approval. Scarlett holds storage, content access, and her
identity keys.

---

## Protected-Account Privacy

Scarlett's protected-account status is **private account policy**. It is never
exposed through:

- Public profile HTML or metadata
- Address-registry responses
- Offline status pages or error messages
- Kin protocol messages visible to unrelated identities
- Health check endpoints

External observers see only a personal node — they cannot determine why defaults
are conservative or who holds guardian authority.

---

## Backup and Restore

Same three-layer backup approach as Maxwell's node (see
[MAXWELL_NODE.md](MAXWELL_NODE.md)), with these differences:

- **Encrypted data** is encrypted with a key Scarlett controls. Maxwell can
  store the backup but cannot decrypt it.
- **Identity/config export** decryption key is held by Scarlett or in a sealed
  recovery kit.
- **Restore**: Maxwell can restore the VM and system disk (node-administration
  authority), but steps requiring decryption need Scarlett's keys. Maxwell
  cannot complete a full restore alone.
- **Backup metadata** (timestamps, sizes, checksums) is visible to Maxwell for
  operational purposes. Backup content is not.

---

## Revoke / Migrate / Remove

Same protocol as Maxwell's node, with the constraint that Scarlett's encrypted
data and identity keys must be transferred by Scarlett (or with Scarlett's
keys). Maxwell can manage VM-level operations but cannot access data during
transit. Complete removal also revokes all guardian authorities associated
with this node.

---

## Autostart Configuration

Same as Maxwell's node — VM autostarts with host, Macksie Core starts via
systemd inside the VM.

---

## Design Notes

- The old test VM `macksie-scarlett-test` is preserved until proven.
- Guardian authority is enforced by the Kin protocol — no code path allows
  Maxwell to exceed his granted authorities.
- Protected publishing defaults are node-local config, not part of the
  identity record, and not visible to other nodes.

---

*Last updated: 2026-08-02 · Status: DESIGN ONLY*
