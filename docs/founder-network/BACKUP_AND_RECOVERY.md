# Backup and Recovery Design

> **Status: DESIGN ONLY** — Nothing described here is built yet. All backup
> procedures, recovery paths, and separation rules are conceptual. This
> document will be updated as the founder network is implemented.

---

## Principle: Independent Recoverability

Each founder node must be independently recoverable. Losing one node must not
prevent recovery of another. Losing a host must not prevent recovery of the
nodes it ran. Losing all backups of one type must not prevent recovery through
another type.

---

## Separation of Concerns

Backups are divided into five distinct layers. Each layer has different
encryption, access, and storage requirements:

| Layer | Contents | Encryption | Stored by |
|-------|----------|------------|-----------|
| **System disk** | OS, Macksie Core binary, system config | restic/rsync for all nodes; optional VM snapshots on MegaDesk | Host operator |
| **Identity and config** | keys.json, identity.json, device.json, core.json | Mandatory (identity owner's key) | Identity owner + remote |
| **Encrypted user data** | Vault files, user content | Mandatory (Vault object keys) | Identity owner + replication peers |
| **Machine-local runtime state** | Mesh peer cache, outbound event queue, local logs | None (ephemeral, not backed up) | Node only |
| **Backup metadata** | Timestamps, sizes, checksums, backup schedules | None (operational) | Host operator |

Runtime state (layer 4) is intentionally not backed up. It is rebuilt from the
Kin continuity ledger when the node reconnects.

---

## System Disk Recovery

A system disk backup captures the OS, binary, and system config at a point
in time. It does not capture:

- Vault data that was written after the backup.
- Kin events that were queued but not yet dispatched.
- The current state of the continuity ledger on peer nodes.

**All nodes (bare-metal):** restic/rsync of `/var/lib/macksie-node/` captures config, state, and Vault data.
**Scarlett and Trinity (bare-metal):** System disk recovery means reinstalling
Macksie Core on the host and restoring config from the encrypted archive.

A system disk backup is not a complete backup. The identity/config export and
encrypted data backup are independently required.

---

## Supported Operations

| Operation | Description |
|-----------|-------------|
| Restore Maxwell independently | Without requiring Scarlett or Trinity |
| Restore Scarlett independently | Without requiring Maxwell or Trinity |
| Restore Trinity after laptop loss | On replacement hardware from remote backups |
| Migrate to replacement hardware | Preserve identity across hosts |
| Preserve identity continuity | Kin ledger confirms restored identity |
| Revoke lost hardware | Old node cannot rejoin if found |
| Test recovery non-destructively | Test VM alongside the live node |
| Restore data without excess authority | Operator decrypts nothing |

---

## Recovery Types

Four distinct recovery types, each with different requirements and authorities.
Based on the recovery model defined in `docs/identity/RECOVERY_MODEL.md`.

### 1. Address Recovery

**What:** Reclaiming control of a personal domain (e.g., `maxwell.macksie.com`)
after losing access to the node that served it.

**How:** The identity owner proves ownership through the Kin protocol (key
possession, signed recovery event). The address registry updates the routing
to point at the new node.

**Does NOT grant:** Access to the old node's Vault, the old node's private
keys, or the old node's encrypted data.

### 2. Identity Recovery

**What:** Restoring a Kin identity on a new device after losing the original
device and its keys.

**How:** The identity is restored from an encrypted identity backup (the
exported keys.json and identity.json). The continuity ledger confirms the
restored identity matches the historical record.

**Does NOT grant:** Access to the old device's local state, or the ability
to impersonate the old device (the device fingerprint changes).

### 3. Content Recovery

**What:** Restoring encrypted user data (Vault contents) after data loss.

**How:** Encrypted data is restored from backup. Decryption requires the
Vault object keys, which are part of the identity/config backup. If those
keys are also lost, content recovery requires the sealed recovery kit.

**Does NOT grant:** Address or identity recovery. Content can be restored
to a local directory without rejoining the Kin network.

### 4. Node Recovery

**What:** Restoring a running Macksie Core node (the service, the binary, the
configuration) to operational state.

**How:** Reinstall node package (`install-node.sh`), restore `/var/lib/macksie-node/` from backup, claim identity, or
binary install + config import. For Scarlett and Trinity: reinstall Macksie
Core on the host + config import. The node reconnects to the Kin network and
syncs state from the continuity ledger.

**Does NOT grant:** Identity recovery (config import ≠ key possession unless
the keys are in the config backup). Node recovery without identity recovery
produces a node that can run but cannot prove who it is.

---

## Recovery Constraints

The following combinations are **never** allowed, by protocol design:

| Constraint | Why |
|------------|-----|
| Address recovery does not auto-decrypt Vault | Reclaiming a domain does not grant access to encrypted content |
| System disk recovery does not grant identity | Restoring a system disk backup does not prove identity — the Kin protocol requires key possession |
| Customer support cannot silently take identity | There is no "customer support" with override access — all recovery requires the identity owner's keys |
| Backup operator cannot read backed-up content | Encrypted backups are stored by the operator but encrypted with the identity owner's key |
| Recovery never bypasses audit | All recovery events are signed Kin events, recorded in the continuity ledger |

---

## What to Never Commit

Never commit to version control: VM images (Maxwell only), databases, backup archives, private
keys (`keys.json`, WireGuard/TLS private keys), recovery kits, tunnel credentials,
or runtime state (peer caches, event queues, logs). These are managed outside
the repository through encrypted storage or offline media. Ensure `.gitignore`
in `vms/` and `~/.config/macksie/` excludes all of the above.

---

## Backup Storage Locations

| Location | Contents | Trust model |
|----------|----------|-------------|
| MegaDesk (local) | System disk snapshots, encrypted data | Physical access required |
| macksie-server (remote) | Encrypted config exports, encrypted data | SSH access required |
| Replication peers | Encrypted Vault fragments (Kin replication) | Unreadable without object keys |
| Offline media | Sealed recovery kits, master copies | Physical access required |

No single location holds everything needed to fully restore a node.

---

## Recovery Testing

Recovery procedures must be testable without disrupting the live node:

1. **Test restore** — Restore to a separate environment (differently-named VM for
   Maxwell, separate service account for Scarlett/Trinity), verify it starts
   and identity is recognized by Kin.
2. **Identity continuity check** — Confirm the continuity ledger accepts the
   restored identity (same identity, different device fingerprint).
3. **Data integrity check** — Verify encrypted data decrypts with restored keys.
4. **Revocation test** — Revoke the test restore and verify it cannot rejoin.

Test restores should be performed at least quarterly and after any significant
change to the backup procedure.

---

## Per-Node Recovery Notes

| Node | Local backup | Remote backup | Key dependency | Loss impact on others |
|------|-------------|---------------|----------------|----------------------|
| Maxwell | restic to /mnt/macksie-storage | Config on macksie-server | Maxwell's keys | None — Scarlett and Trinity unaffected |
| Scarlett | restic/rsync on home server | Encrypted config on macksie-server | Scarlett's keys (Maxwell can't decrypt) | None — full recovery needs Scarlett + Maxwell |
| Trinity | restic/rsync on laptop (when on) | Config on macksie-server (when online) | Trinity's keys | None — stale backups are accepted risk |

---

## Design Notes

- The five-layer separation (system disk, identity, data, runtime, metadata)
  ensures that no single backup or restore operation grants more authority
  than necessary.
- The Kin continuity ledger is the source of truth for identity continuity.
  Backups restore data; the ledger confirms identity.
- All recovery events are signed Kin events. The audit trail is append-only
  and tamper-evident.

---

*Last updated: 2026-08-02 · Status: DESIGN ONLY*
