# Private Networking — Beacon Three-Node Prototype

> **Status: DESIGN ONLY** — WireGuard is not installed on any host yet. Nothing
> described here is built. This document describes the intended design for the
> initial private connectivity layer between the three founder nodes.

---

## Purpose

The founder network needs private connectivity between Maxwell, Scarlett, and
Trinity's nodes for three reasons:

1. **Remote administration** — Maxwell must be able to reach Scarlett's and
   Trinity's nodes for maintenance without going through the public internet.
2. **Kin protocol traffic** — Signed events, replication fragments, and
   continuity ledger sync flow between nodes over a private channel.
3. **Acceptance testing** — The Beacon three-node prototype must prove that
   private connectivity works without depending on a third-party overlay
   (Tailscale) for the acceptance test.

This is labeled honestly as the **Beacon three-node prototype** — it is not
the complete Beacon Ward. It is the minimum viable private mesh for three
founder nodes.

---

## WireGuard as Initial Data Plane

WireGuard is the initial transport for private node-to-node traffic. Each node
runs a WireGuard interface with its own private key. Private keys are never
shared between nodes.

### Why WireGuard

- Simple, audited, kernel-integrated (Linux 5.6+).
- Each peer has an independent keypair — no shared secrets.
- Works through NAT via UDP hole-punching.
- Minimal configuration surface.
- Available on all target platforms (Fedora, Debian).

### What WireGuard is NOT

WireGuard is not the Beacon Ward (which includes mesh discovery, relay, and
authorization). It is a point-to-point tunnel. Identity verification is the
Kin protocol's job, layered on top.

---

## Capabilities

The Beacon three-node prototype must support:

| Capability | Description |
|------------|-------------|
| **Maxwell remote access** | Maxwell can SSH to Scarlett's and Trinity's nodes over the private network |
| **Maxwell↔Scarlett sharing** | Explicit, authorized data sharing between Maxwell and Scarlett's nodes |
| **Trinity disappearing** | Trinity's laptop going offline does not affect Maxwell or Scarlett |
| **Trinity reconnecting** | Trinity can rejoin the private network after absence without re-keying |
| **Stable private addressing** | Each node has a stable private IP that does not change with network conditions |
| **Private node names** | Nodes are addressable by name within the private network (not just IP) |
| **Device revocation** | A compromised device can be removed from the private network |
| **Node revocation** | A compromised node can be removed from the Kin network |
| **Replacement authorization** | A new device or node can be authorized to replace a revoked one |

---

## Tailscale as Emergency Access

Tailscale remains available as a fallback until the WireGuard/Beacon layer
survives all of the following scenarios:

| Scenario | Tailscale provides |
|----------|-------------------|
| Service restart | Remote access to restart Macksie Core |
| VM reboot | Remote access to reboot the VM |
| Host reboot | Remote access after the host comes back |
| Internet interruption | Reconnection after ISP outage |
| Remote reconnection | Access from outside the local network |
| Device revocation | Removing a device from Tailscale network |
| Config error recovery | Access when WireGuard config is broken |

Tailscale is **not** the acceptance-test path. The Beacon three-node prototype
must work independently of Tailscale before it is considered proven.

### Transition plan

1. Phase 1: Tailscale only (current state — all remote access via Tailscale).
2. Phase 2: WireGuard deployed alongside Tailscale. Both paths available.
3. Phase 3: WireGuard/Beacon proven across all failure scenarios.
4. Phase 4: Tailscale demoted to emergency-only. Removed from normal operations.

---

## Public vs. Private Routing

The public personal-node domain (e.g., `maxwell.macksie.com`) and the private
Beacon network are separate:

- **Public domain** — Served through the Macksie ingress layer. Routes to the
  live node only when the node is online and authorized. See
  [PUBLIC_ROUTING.md](PUBLIC_ROUTING.md).

- **Private network** — Direct node-to-node connectivity over WireGuard.
  Used for administration, Kin protocol traffic, and replication.

**SSH is never exposed through the public profile domain.** Administrative
access is available only through the private Beacon network or Tailscale
fallback.

---

## Conceptual WireGuard Topology

```
┌─────────────────┐         ┌─────────────────┐
│  macksie-maxwell │◄──────►│ macksie-scarlett│
│  10.100.0.1      │        │  10.100.0.2     │
│  MegaDesk        │        │  Home server    │
└────────┬────────┘         └─────────────────┘
         │
         │
         ▼
┌─────────────────┐
│  macksie-trinity │
│  10.100.0.3      │
│  Laptop          │
└─────────────────┘
```

### Address plan

| Node | WireGuard IP | Hostname |
|------|-------------|----------|
| Maxwell | 10.100.0.1 | maxwell-node |
| Scarlett | 10.100.0.2 | scarlett-node |
| Trinity | 10.100.0.3 | trinity-node |

### Key management

- Each node generates its own WireGuard keypair locally.
- Public keys are exchanged out-of-band (or via the Kin protocol once proven).
- Private keys never leave the node.
- Key rotation: each node can rotate its own keypair and distribute the new
  public key to peers.

### Trinity's intermittent connectivity

Trinity's WireGuard endpoint may change frequently (different Wi-Fi networks,
cellular, tethering). WireGuard's roaming-friendly design handles this — the
endpoint is updated when Trinity sends traffic from a new address.

When Trinity is offline, the other two nodes simply cannot reach 10.100.0.3.
This is expected and does not affect Maxwell↔Scarlett connectivity.

---

## Device and Node Revocation

### Device revocation (WireGuard level)

Remove the device's public key from all peers' WireGuard configurations. The
device can no longer participate in the private network.

### Node revocation (Kin level)

Issue a Kin revocation event targeting the node's authorization. The node can
no longer participate in the Kin protocol, even if it retains WireGuard access.

Both levels of revocation are independent. A device can be removed from the
private network without revoking its Kin authorization (e.g., hardware
replacement), and a node can be revoked from Kin without removing WireGuard
access (e.g., suspected compromise — cut Kin access first, then clean up
networking).

---

## What This Is Not

This is not the complete Beacon Ward (a three-node WireGuard mesh, not full
mesh-discovery/relay/authorization). It is not a replacement for Kin (WireGuard
provides transport; Kin provides identity and trust). It is not a VPN for
general internet access — it is a private channel between three specific nodes.

---

## Acceptance Criteria

The Beacon three-node prototype is proven when:

1. Maxwell can SSH to Scarlett's node over WireGuard (not Tailscale).
2. Maxwell can SSH to Trinity's node over WireGuard (when Trinity is online).
3. Maxwell↔Scarlett Kin events flow over WireGuard.
4. Trinity goes offline and Maxwell↔Scarlett continue uninterrupted.
5. Trinity comes back online and reconnects without manual intervention.
6. A device can be revoked and re-added with fresh authorization.

---

*Last updated: 2026-08-02 · Status: DESIGN ONLY — WireGuard not installed on any host yet*
