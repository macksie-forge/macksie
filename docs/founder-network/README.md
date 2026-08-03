# Founder Network — Overview

**Status: PROTOTYPE** — The canonical bare-metal node package is complete and
tested. No founder nodes are provisioned yet. All founder-specific configuration
(Maxwell's identity, Scarlett's identity, Trinity's identity) remains DESIGN ONLY.

---

## Purpose

The founder network is the first real Macksie deployment: three independent
personal nodes, each running Macksie Core, communicating over the Kin protocol.
It proves that the system works for real people on real hardware before anyone
else joins.

The three founders are:

| Name | Address | Domain | Deployment | Physical Host | Role |
|------|---------|--------|------------|---------------|------|
| Maxwell | `maxwell @macksie.com` | `maxwell.macksie.com` | Bare-metal systemd service | MegaDesk (Dell OptiPlex 7010, Fedora 44 KDE, 16 GB RAM) | Creator, primary reference node |
| Scarlett | `scarlett @macksie.com` | `scarlett.macksie.com` | Bare-metal systemd service | Home server (macksie-server, Ubuntu 26.04, AMD A4-5000) | Protected child identity, independent node |
| Trinity | `trinity @macksie.com` | `trinity.macksie.com` | Bare-metal systemd user service | Laptop (Fedora 44 XFCE, Celeron N4120) | Ordinary adult identity, low-resource node |

Each founder runs their own personal node. Each node is an independent
Macksie Core instance with its own identity, keys, and state. No node depends
on another node's hardware, filesystem, or private keys. The required node
boundaries are independent keys, storage, and identity, not virtual hardware.

**Node package:** A reusable install package lives at `infra/node-package/`. It
includes `install-node.sh` (the primary deployment script), two systemd service
units (claimed and unclaimed), and a management CLI (`macksie-node`). This
package is used for all three founders' bare-metal deployments.

---

## Build Phases

### Phase 1 — Audit and Node Package (complete)

- Audit all three physical hosts for deployment readiness.
- Build the identity-free node package at `infra/node-package/` (install script, systemd services, management CLI).
- Document the address registry and offline-page specifications.

**Status:** Host audit complete. Node package built. Registry designs written.

### Phase 2 — Maxwell's Bare-Metal Node on MegaDesk ✅

- Install Maxwell's node as a bare-metal systemd service on MegaDesk using `infra/node-package/install-node.sh`.
- Unclaimed node is already installed and running.
- Service account: `macksie-node`. State dir: `/var/lib/macksie-node`. Service: `macksie-core.service` (system-level).
- Claim the node with Maxwell's identity, keys, and node enrollment.
- Validate: Core starts, health checks pass, local API responds.

### Phase 3 — Scarlett's Bare-Metal Node on Home Server

- Provision Scarlett's node on the home server as a bare-metal systemd service using `infra/node-package/install-node.sh`.
- Create dedicated service account (`macksie-scarlett`), install binary, enable systemd service.
- Independent identity generation — no shared state with Maxwell's node.
- Validate: Kin relationship established, grants exchanged, E2EE messages flow.

### Phase 4 — Trinity's Bare-Metal Node on Laptop

- Formalize Trinity's existing bare-metal Macksie Core installation using the node package.
- Independent identity generation (if not already done).
- Validate: Trinity joins the network without inferring Scarlett's protected status.

### Phase 5 — Mail, Recovery, and Full Validation

- Native Macksie messages between all three nodes.
- Mail bridge prototype (SMTP interop, secondary priority).
- Recovery drill: export one identity, restore to clean replacement hardware, prove continuity.
- Run the 25 acceptance tests (see below).

---

## Sibling Documents

| Document | Purpose | Status |
|----------|---------|--------|
| [HOST_AUDIT.md](HOST_AUDIT.md) | Deployment readiness of all three physical hosts | Complete |
| [VM_TEMPLATE.md](VM_TEMPLATE.md) | Optional VM testing for install package, migration, and recovery | Design Only |
| [ADDRESS_REGISTRY.md](ADDRESS_REGISTRY.md) | Central address registry design | Design Only |
| [NODE_OFFLINE_PAGE.md](NODE_OFFLINE_PAGE.md) | Node offline and address-not-found page specification | Design Only |
| [MAXWELL_NODE.md](MAXWELL_NODE.md) | Maxwell's personal node operations guide | Design Only |

### Identity and Addressing

| Document | Purpose |
|----------|---------|
| [IDENTITY_AND_ADDRESSING.md](../identity/IDENTITY_AND_ADDRESSING.md) | Kin identity creation, personal domains, address registration |
| [RECOVERY_MODEL.md](../identity/RECOVERY_MODEL.md) | Recovery kit design, Shamir k-of-n, guardian roles |

### Communication

| Document | Purpose |
|----------|---------|
| [MACKSIE_NATIVE_MESSAGES.md](../communication/MACKSIE_NATIVE_MESSAGES.md) | Native E2EE message protocol between Macksie nodes |
| [MAIL_BRIDGE.md](../communication/MAIL_BRIDGE.md) | SMTP mail bridge design (secondary priority) |

---

## Acceptance Tests

The founder network is not complete until it passes the following 25 mandatory
acceptance tests. These derive from the V1 Finish Line Engineering Plan
(`docs/V1_FINISH_LINE_ENGINEERING_PLAN.md`), primarily H-11 (the three-person
network drill) and the surrounding H-series acceptance criteria.

### Node Provisioning and Identity

1. **Install each node from release artifacts** — no hand-edited JSON, no
   manual binary placement.
2. **Create/import identities without editing JSON by hand** — first-boot
   enrollment generates identity, keys, and node authorization automatically.
3. **Discover and pair through privacy-preserving flows** — no plaintext
   identity broadcast before pairing completes.
4. **The Keep starts with no identity loaded** — the protocol engine boots
   without `identity.json`, personal signing key, or Vault content.

### Relationships and Grants

5. **Maxwell and Scarlett establish only intended grants** — relationship
   acceptance carries the exact authorized capabilities, nothing more.
6. **Trinity joins independently** — Trinity's node cannot infer Scarlett's
   protected status from any observable signal.
7. **Protected-child policy remains private** — no child/protected flag appears
   on the wire, in Directory, in logs, or in UI exports.
8. **Storage, content access, and recovery remain separate permissions** — a
   node authorized to store fragments cannot read content or initiate recovery.

### Communication

9. **Exchange E2EE messages** — at least one text message between each pair.
10. **Exchange one photo** — upload on one node, download on another, integrity
    verified.
11. **Exchange one Vault file** — encrypted file transfer with grant-based
    access control.

### Resilience

12. **Disconnect each node in turn** — queue changes while offline, reconnect,
    and converge without data loss or ledger conflict.
13. **Revoke a grant** — prove future access is denied on every surface after
    revocation propagates.
14. **Corrupt or remove one replica** — repair from continuity/replication
    without resurrection of tombstoned objects.
15. **Restore from backup cannot resurrect tombstoned grants** — continuity
    ledger prevents resurrection after restore or peer repair.

### Migration and Export

16. **Export and restore one identity node to a clean environment** — identity
    continuity verified through the Kin protocol, no ledger fork.
17. **Maxwell's identity can move to a clean environment and roll back** — without
    ledger resurrection or identity fork.

### Security

18. **Capture network traffic** — verify no plaintext content, child flag,
    Troll-owner link, bearer token, or storage key appears.
19. **Compromise of the Keep alone cannot sign as any founder** — the protocol
    engine holds no identity authority.
20. **No reusable private signing key appears in logs, crash reports, or
    exported data** — keys remain encrypted at rest.
21. **Unauthenticated LAN requests cannot enumerate identities or resources** —
    error responses reveal nothing about the node's contents.

### Addressing and Ingress

22. **Registered and online node proxies to live node** — the ingress layer
    verifies crypto, verifies authorization, and never serves a central copy.
23. **Registered and offline node returns 503 with no cached content** — no
    profile, no identity, no metadata leakage.
24. **Never-registered address returns 404** — generic response, no
    information about valid addresses.

### Durability

25. **Run for seven consecutive daily-driver days** — no data loss, no manual
    database intervention, no silent state corruption.

---

## Existing Infrastructure

**Unclaimed node on MegaDesk:** An unclaimed Macksie node is already installed
and running as a bare-metal systemd service on MegaDesk (service account:
`macksie-node`, state dir: `/var/lib/macksie-node`). This node is ready to be
claimed with Maxwell's identity during Phase 2.

Two legacy test VMs also exist on MegaDesk and are preserved for optional
testing (install package validation, migration drills, recovery testing):

| VM | Disk | Purpose |
|----|------|---------|
| `macksie-scarlett-test` | `scarlett-node.qcow2` | Early Scarlett test node (Debian 12) |
| `macksie-dick-test` | `dick-node.qcow2` | Early test node, replaced by Trinity (Debian 12) |

These VMs are shut off, have autostart disabled, and are on Tailscale (offline).
They are not used for founder node deployment — VMs are optional testing
environments only.

---

## Constraints

These derive from the Macksie Charter and are non-negotiable:

- Identity is created locally. The registry records public keys; it never
  generates them.
- Private keys never travel unencrypted.
- The registry is a phonebook, not a landlord.
- Offline means offline — no cached pages, no archived profiles, no metadata
  leakage.
- Protected-child status is private account policy, never a public label.
- No identity is a tenant. The user owns their identity, keys, and data.

---

*Last updated: 2026-08-02 · Status: PROTOTYPE*
