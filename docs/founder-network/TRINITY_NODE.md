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
| **VM name** | macksie-trinity |
| **Host** | Laptop |
| **Role** | Independent personal node · Founder node |
| **Availability** | Intermittent — follows normal laptop usage |
| **Autostart** | May autostart when laptop is suitable; respects normal laptop behavior |

Trinity's node is an ordinary independent adult identity. It runs on a laptop
that will sleep, disconnect, travel, and go offline. The Kin protocol and the
founder network must handle this gracefully: Trinity's absence must never
affect Maxwell or Scarlett.

---

## Resource Allocation

| Resource | Allocation |
|----------|------------|
| vCPU | 2 |
| RAM | 2–4 GB (adjustable) |
| System disk | 30–50 GB (qcow2, at `/home/maxwell/vms/images/macksie-trinity.qcow2`) |
| Network | NAT with port forwarding for LAN (7332) and local (7331) |

Note: Trinity's VM runs on a laptop. Resources may be constrained by the host's
battery state, thermal limits, and concurrent workloads.

---

## Operations

Same base operations as Maxwell's node (see [MAXWELL_NODE.md](MAXWELL_NODE.md)).
Replace `macksie-maxwell` with `macksie-trinity` in all `virsh` and `ssh` commands.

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
| **Laptop sleep / lid close** | VM paused, events queued locally, dispatched on wake |
| **Travel (hours or days offline)** | Signed events accumulate locally, sync on reconnect |
| **Network disconnect** | Wi-Fi dropout handled the same way — queue and retry |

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

1. The VM resumes (if it was paused by sleep).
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
has changed (e.g., VM was restored on different hardware), the node must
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

Same three-layer backup approach as other founder nodes (see
[MAXWELL_NODE.md](MAXWELL_NODE.md)), with the caveat that system disk
snapshots can only be taken when the laptop is on. Backups should be pushed
to a remote location (MegaDesk or macksie-server) when online, so they
survive laptop loss.

**After laptop loss:** provision a new VM on replacement hardware, import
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

The VM may autostart when the laptop boots, but this should respect normal
laptop usage patterns:

```bash
virsh autostart macksie-trinity
```

Consider deferring autostart until the laptop is on AC power and has network
connectivity, to avoid draining battery or starting on a metered connection.

Macksie Core starts via systemd inside the VM. The service should be configured
to start only after network-online.target is reached.

---

## Design Notes

- Trinity's node is the intermittent-connectivity test case for the founder
  network. If the network cannot handle Trinity disappearing and reappearing,
  the network is not ready.
- The old test VM `macksie-dick-test` is preserved until founder VMs are
  fully operational.
- Trinity is an ordinary independent adult identity — no guardian authorities,
  no protected defaults, no special publishing restrictions.

---

*Last updated: 2026-08-02 · Status: DESIGN ONLY*
