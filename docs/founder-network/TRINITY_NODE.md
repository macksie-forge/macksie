# Trinity — Personal Node Operations Guide

> **Status: DESIGN ONLY** — Nothing described here is built yet. All commands, paths,
> and behaviors are conceptual. This document will be updated as the founder network
> is implemented.

---

## Overview

| Field | Value |
|-------|-------|
| **Identity** | Trinity |
| **Domain** | trinity.macksie.com |
| **Deployment** | Isolated bare-metal systemd user service on laptop (Fedora 44 XFCE) |
| **User** | `macksie` (existing laptop user) |
| **Config path** | `~/.config/macksie/` |
| **Binary** | `~/.local/bin/macksie-core` |
| **Service** | `macksie-core.service` (systemd user service) |
| **Host** | Laptop (Fedora 44 XFCE, Celeron N4120, 3.6 GB RAM) |
| **Role** | Independent personal node · Founder node |
| **Availability** | Intermittent — follows normal laptop usage |
| **Autostart** | Yes — `systemctl --user enable macksie-core` + `loginctl enable-linger macksie` |

Trinity's node is an ordinary independent adult identity. It runs on a laptop
that will sleep, disconnect, travel, and go offline. The Kin protocol and the
founder network must handle this gracefully: Trinity's absence must never
affect Maxwell or Scarlett.

**Note:** Trinity's node is already running bare-metal — `macksie-core` (port 17331)
and `macksie` (port 7331) processes are active on the laptop. The founder network
phase formalizes this into a proper systemd user service.

---

## Resource Allocation

Trinity's node shares the laptop's resources with the desktop environment.
Macksie Core is a lightweight Rust binary:

| Resource | Available on Host | Notes |
|----------|-------------------|-------|
| CPU | Celeron N4120, 4 cores | Shared with desktop environment |
| RAM | ~2.2 GB available (3.6 GB total) | Shared with XFCE desktop and other apps |
| Storage | 44 GB eMMC | Shared with host OS and user data |
| Network | WiFi (wlo1, 10.37.1.69) | Intermittent — changes with location |

Note: Resources may be constrained by the host's battery state, thermal limits,
and concurrent workloads.

---

## Operations

Operations use `systemctl --user` on the laptop, not `virsh`. Trinity's node
runs as a systemd user service under the existing `macksie` user.

```bash
# Service lifecycle (on the laptop or via SSH)
systemctl --user start macksie-core
systemctl --user stop macksie-core
systemctl --user restart macksie-core
systemctl --user status macksie-core
journalctl --user -u macksie-core -f

# Via SSH
ssh macksie@10.37.1.69 "systemctl --user restart macksie-core"
```

---

## Health Checks

### Public

```
GET https://trinity.macksie.com/healthz
```

When the laptop is asleep or offline, this returns a 503 status. The ingress
does not serve cached content — it honestly reports the node is unreachable.

### Private

```bash
ssh trinity-node "curl -s http://127.0.0.1:7331/healthz"
```

Only reachable when the laptop is on the private Beacon network and awake.

---

## Intermittent Connectivity

Trinity's node is designed for a laptop that is not always online. All of the
following are normal, expected behaviors:

| Scenario | Behavior |
|----------|----------|
| **Laptop sleep / lid close** | Systemd service stops on suspend, restarts on wake. Events queued locally, dispatched on wake. |
| **Travel (hours or days offline)** | Signed events accumulate locally, sync on reconnect |
| **Network disconnect** | Wi-Fi dropout handled the same way — queue and retry |
| **Shutdown** | Service stops cleanly, restarts on next boot via `systemctl --user enable` |

No data is lost in any of these cases. Macksie Core detects the state change,
queues pending work, and resumes when conditions allow.

---

## Offline Independence

**Trinity going offline must not affect Maxwell or Scarlett.** This is a hard
requirement of the founder network design:

- No essential coordination depends on Trinity being online.
- No recovery path requires Trinity's participation.
- No routing decision depends on Trinity's node.
- No family data is stored exclusively on Trinity's node.
- Scarlett's guardian recovery uses Maxwell's authority, not Trinity's.
- The continuity ledger continues without Trinity — her node catches up later.

If Trinity is the only node holding a particular piece of data, that data should
have been replicated to at least one other node via the Kin replication protocol.
If it wasn't, the data is unavailable until Trinity returns — and that is the
correct behavior, not a failure.

---

## Reconnection

When Trinity's laptop comes back online:

1. The systemd service starts (or restarts after suspend).
2. Macksie Core re-establishes connections to peer nodes.
3. The node presents its identity and last-known state to the Kin network.
4. Peer nodes verify the identity via the continuity ledger — no duplicate node
   creation, no identity conflict.
5. Queued events from the offline period are dispatched.
6. Events from other nodes that occurred while Trinity was offline are received
   and applied.

### Identity continuity

Reconnection does not create a new node identity. The continuity ledger
confirms that the reconnecting node is the same identity that went offline,
with the same device fingerprint and key epoch. If the device fingerprint
has changed (e.g., restored on different hardware), the node must
go through the device-change protocol before rejoining.

### No duplicate nodes

The Kin protocol prevents a second node from claiming Trinity's identity.
If a duplicate appears, the continuity ledger detects the conflict and the
newer node is rejected until the identity owner explicitly authorizes it.

---

## Delayed Synchronization

- **Outbound:** Kin events signed while offline are stored locally and
  dispatched in order on reconnect. Peers verify signatures and timestamps.
- **Inbound:** Events destined for Trinity are held by peer nodes or the
  continuity ledger. On reconnect, Trinity's node pulls and applies them.
  The ledger ensures no events are missed or duplicated.

---

## Backup and Restore

Backup uses restic/rsync for config, state, and Vault data (no qcow2 snapshots —
Trinity's node is not a VM). Backups should be pushed to a remote location
(MegaDesk or macksie-server) when online, so they survive laptop loss.

- **Config and state:** `~/.config/macksie/` backed up via restic/rsync.
- **Encrypted data:** Vault files backed up when laptop is online.
- **Remote backup target:** macksie-server or MegaDesk via SSH.

**After laptop loss:** reinstall Macksie Core on replacement hardware, import
identity/config from the remote encrypted archive, restore encrypted data,
and reconnect to the Kin network. The continuity ledger confirms identity
and syncs missed state. Revoke the old node's authorization immediately.

---

## Revoke / Migrate / Remove

Same protocol as other founder nodes. Revocation can be issued from any other
authorized device — Trinity does not need to be online. Migration requires
Trinity's participation (unlike Scarlett's node, where Maxwell can manage
the VM layer).

---

## Autostart Configuration

The systemd user service starts automatically and respects laptop usage patterns:

```bash
systemctl --user enable macksie-core
loginctl enable-linger macksie
```

`loginctl enable-linger` ensures the user service manager starts at boot even
before Trinity logs in. The service is configured with `After=network-online.target`
and `Restart=on-failure`.

**Lid close behavior:** When the laptop suspends (lid close), the systemd
service stops. When the laptop wakes, systemd restarts the service automatically.
This is the correct behavior — Trinity's node follows the laptop's power state.

---

## Design Notes

- Trinity's node runs as a bare-metal systemd user service, not a VM. The
  laptop has only 3.6 GB RAM — virtualization is not appropriate here.
- Trinity's node is already running bare-metal on the laptop. The founder
  network phase formalizes the existing installation.
- Trinity's node is the intermittent-connectivity test case for the founder
  network. If the network cannot handle Trinity disappearing and reappearing,
  the network is not ready.
- The old test VM `macksie-dick-test` is preserved until founder nodes are
  fully operational.
- Trinity is an ordinary independent adult identity — no guardian authorities,
  no protected defaults, no special publishing restrictions.

---

*Last updated: 2026-08-02 · Status: DESIGN ONLY*
