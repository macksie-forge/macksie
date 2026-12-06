# Identity and Addressing

**Status:** DESIGN ONLY — this document defines the intended behavior; the central address registry and ingress layer do not yet exist.
**Last updated:** 2026-08-02
**Scope:** How Macksie identities, personal domains, and public addresses work.

---

## Overview

A Macksie user gets **one Kin-owned identity** with two human-readable forms:

| Form | Example | Purpose |
|------|---------|---------|
| **Communication address** | `maxwell @macksie.com` | Human-readable identity for Herald/Com messaging |
| **Personal domain** | `maxwell.macksie.com` | Public web profile served from the user's personal node |

These are **two interfaces to the same identity**, not separate accounts. Both are cryptographically bound to the same Kin keypair. Owning one means owning the other.

---

## Separation of Concerns

Each layer has a strict, narrow responsibility:

| Layer | Owns | Does NOT own |
|-------|------|--------------|
| **Kin** | Identity, keys, relationships, capabilities, grants, revocations | Data storage, content serving, message transport |
| **Personal Node (the Keep)** | User's data, approved content, Vault files, local computation | Identity creation, key generation (Kin does that) |
| **Herald / Com** | Macksie-native communication routing | Email transport, identity verification |
| **Personal Domain** | Serving the live public profile from the user's node | Storing a copy of the profile centrally |
| **Mail Daemon** (optional) | Compatibility bridge to conventional email (SMTP) | Identity, authentication |

**Key principle:** The personal node is the sole authority over the user's content. The central infrastructure never stores, caches, or serves a copy of personal content. When a node is online, traffic is proxied live. When offline, nothing is served.

---

## Account Creation Flow

A new Macksie identity is created through these steps, in order:

1. **Choose an available Macksie name.** The name must be unclaimed in the central address registry.
2. **Create Kin identity locally.** The identity object is generated on the user's device. No server sees the private key.
3. **Generate identity and device keys locally.** Ed25519 identity keypair + per-device keypair. Private keys never leave the device unencrypted.
4. **Register passkey or trusted-device auth.** WebAuthn passkey or device-bound credential for future authentication. No password is created or stored centrally.
5. **Claim matching forms.** The chosen name is registered as both `name@macksie.com` (communication address) and `name.macksie.com` (personal domain) in a single atomic operation.
6. **Create recovery kit.** Shamir k-of-n recovery shares generated locally. At minimum, one share stays on-device; others go to recovery guardians or offline storage.
7. **Optionally register additional recovery methods.** Extra guardians, hardware keys, or offline share printouts.
8. **Authorize personal node to serve personal domain.** The identity signs a hostname-authorization event binding the node's public key to the claimed `name.macksie.com` hostname.
9. **Register public hostname in the central address registry.** A minimal signed record is published so the ingress layer knows where to route traffic.
10. **Optionally provide outside email or phone.** These are **optional** — used only for out-of-band notifications if the user wants them. They are never used for authentication or identity proof.

### What signup is NOT based on

- ❌ Email + password
- ❌ Mandatory phone number
- ❌ Centrally stored mailbox credentials
- ❌ Traditional social-network account database
- ❌ OAuth from a third-party identity provider

Macksie identity is created locally, owned cryptographically, and registered minimally. The central infrastructure is a phonebook, not a landlord.

---

## Central Address Registry

The central address registry is the **minimal authoritative index** of valid Macksie personal addresses. It exists so the ingress layer can route traffic to the correct node.

### What the registry retains

| Field | Description |
|-------|-------------|
| Canonical name | The chosen Macksie name (e.g., `maxwell`) |
| Hostname | The personal domain (e.g., `maxwell.macksie.com`) |
| Identity public key | Ed25519 public key of the Kin identity |
| Node public key | Ed25519 public key of the personal node currently authorized to serve this hostname |
| Signed hostname authorization | The Kin-signed event binding the node to the hostname |
| Registration state | Current lifecycle state (see below) |
| Protocol version | Which Kin protocol version this identity speaks |
| Connector state | Ingress routing metadata (tunnel type, last-known reachability) |
| Timestamps | Created, last-seen-online, state-changed |

### What the registry does NOT retain

- Profile HTML, photos, or any user content
- Messages or communication history
- Vault files or encrypted data
- Private keys of any kind
- Recovery secrets or shares
- Private relationship data (Kin grants, relationship details)
- Protected-account status (Sanctuary policy is private to the node)
- Browsing history, analytics, or behavioral data

### Registration States

```
RESERVED → ACTIVE_ONLINE ↔ ACTIVE_OFFLINE → RETIRED
                ↓                              ↑
            SUSPENDED ─────────────────────────┘
                ↓
            REVOKED
```

| State | Meaning |
|-------|---------|
| `RESERVED` | Name claimed but node not yet authorized or online |
| `ACTIVE_ONLINE` | Node is authorized and currently reachable |
| `ACTIVE_OFFLINE` | Node is authorized but not currently reachable |
| `SUSPENDED` | Administratively suspended (e.g., policy violation under review) |
| `RETIRED` | Owner voluntarily retired the address |
| `REVOKED` | Permanently revoked (e.g., compromise confirmed) |

### Wildcard DNS and validity

The DNS zone `*.macksie.com` uses a wildcard record to route all subdomains to the ingress layer. However, **wildcard DNS does not make every name valid.** The ingress layer checks the address registry before routing:

- A DNS hit for `anything.macksie.com` reaches the ingress.
- The ingress queries the registry: is `anything` a registered, active name?
- If no, the request is rejected with a generic 404. DNS resolves; the registry does not.

---

## Public Address Behavior

When someone visits `name.macksie.com`, the ingress layer behaves as follows:

### Registered and online

1. Verify the node's cryptographic identity (node public key matches the registry's signed authorization).
2. **Proxy the request to the live node.** The response comes directly from the user's personal node.
3. **Do NOT serve a central copy.** The registry never caches or mirrors personal content.

### Registered and offline

1. Return **HTTP 503** with a generic "NODE OFFLINE" page.
2. Set `Cache-Control: no-store` to prevent caching of the offline state.
3. **Serve no personal content.** No cached profile, no stale photos, no archived data.
4. **Do not identify the owner** beyond the hostname itself.

### Never registered

1. Return **HTTP 404** with a generic "ADDRESS NOT FOUND" page.
2. The response is identical whether the name was never claimed or was retired/revoked and purged.

### Unauthorized node

1. If a node presents a key that does not match the registry's signed authorization, **never proxy**.
2. Return a generic "UNAVAILABLE" response.
3. Record the failure privately for security monitoring.
4. Do not reveal what the correct key is or who the legitimate owner is.

### Suspended or revoked

1. Return a neutral "UNAVAILABLE" page.
2. **Do not reveal the cause** — an observer cannot distinguish suspended from revoked from retired.

---

## Honest Implementation Status

| Component | Status | Notes |
|-----------|--------|-------|
| Kin identity creation (local Ed25519 keygen) | **WORKING AND TESTED** | `core/src/crypto.rs`, `core/src/identity.rs` |
| Device key envelope (encrypted at rest) | **WORKING LOCALLY** | `core/src/crypto.rs`, `keys.json` |
| Kin grant/revocation/authorization | **WORKING AND TESTED** | `core/src/kin.rs`, 69+ HTTP route tests |
| Hostname authorization signing | **PROTOTYPE** | `core/src/connector.rs` — signs and checks, but Ed25519 signature verification not wired |
| NodeConnector trait (Keep↔Node boundary) | **INTERFACE ONLY** | `macksie-node-api/src/lib.rs` |
| Cloudflare tunnel connector | **STUB** | `core/src/connector.rs` — records state, does not spawn `cloudflared` |
| Macksie relay connector | **STUB** | `core/src/connector.rs` — records state, does not connect |
| Central address registry | **DESIGN ONLY** | This document is the specification; no code exists |
| Ingress / reverse-proxy layer | **DESIGN ONLY** | No routing, no wildcard DNS, no proxy |
| Herald / Com communication | **WORKING LOCALLY** | `core/src/routes/com.rs`, signed messages, federation delivery |
| Personal domain serving | **DESIGN ONLY** | Personal node exists but does not serve a public web profile |
| Mail daemon (SMTP bridge) | **DESIGN ONLY** | Not started |
| Recovery kit (Shamir k-of-n) | **DESIGN ONLY** | Specified in `docs/ENCRYPTED_VAULT_DESIGN.md`, no code |
| Passkey / WebAuthn registration | **DESIGN ONLY** | Not started |

---

## Founder Identities

The three founder identities are the first real Macksie network. They exist to prove that Kin works across independent nodes on independent hardware.

| Name | Communication Address | Personal Domain | VM | Host Machine |
|------|----------------------|-----------------|-----|-------------|
| Maxwell | `maxwell @macksie.com` | `maxwell.macksie.com` | `macksie-maxwell` | MegaDesk (Dell OptiPlex 7010, Fedora 44 KDE) |
| Scarlett | `scarlett @macksie.com` | `scarlett.macksie.com` | `macksie-scarlett` | Home server (macksie-server, Ubuntu 26.04) |
| Trinity | `trinity @macksie.com` | `trinity.macksie.com` | `macksie-trinity` | Laptop (Fedora 44 Xfce, Celeron N4120) |

**Current state (2026-08-02):** Mixed deployment — Maxwell's node will be a VM on MegaDesk (KVM/libvirt). Scarlett's node will be a bare-metal systemd service on the home server. Trinity's node will be a bare-metal systemd user service on the laptop (Macksie Core is already running there). Virtualization is optional — the required boundaries are independent keys, storage, and identity, not virtual hardware.

The Kin milestone (complete 2026-07-31) proved that Maxwell and Scarlett can independently create identities, form a relationship, grant and revoke access, and detect continuity violations. The addressing and ingress layers described in this document are the next prerequisite for public personal domains.

---

## Design Constraints

These constraints are non-negotiable and derive from the Macksie Charter and Kin architecture:

1. **Identity is created locally.** The central registry records public keys; it never generates them.
2. **Private keys never travel unencrypted.** Device keys are encrypted at rest with platform secrets. Identity keys are protected by the user's passphrase or hardware key.
3. **The registry is a phonebook, not a landlord.** It maps names to node addresses. It does not store, serve, or control content.
4. **Offline means offline.** When a node is unreachable, nothing about the owner's content is exposed. No cached pages, no archived profiles, no metadata leakage.
5. **Storage, access, and recovery are separate permissions.** A node that stores encrypted fragments for another user (via the Commons) does not receive the keys to read them.
6. **Protected-child status is private.** Sanctuary policy is set on the node and never exposed to the registry or any external observer.
7. **No identity is a tenant.** The user's identity, keys, and data belong to the user. Macksie provides the protocol and the addressing infrastructure; it does not own the relationship between a person and their name.
