# Address Registry — Central Address Authority

**Status: DESIGN ONLY** — No registry code exists yet. This document specifies
the design for the minimal authoritative registry of valid personal addresses
at `*.macksie.com`.

---

## Purpose

The address registry is a phonebook, not a landlord. It maps human-readable
names (`maxwell.macksie.com`) to live node endpoints so that Macksie nodes,
the ingress layer, and the Directory can route messages and verify identity.

The registry:
- Records which addresses are valid and which nodes are authorized to serve them.
- Stores only the minimum metadata needed for routing and verification.
- Never stores, serves, or controls personal content.
- Never generates identity keys — keys are created locally on the user's device.

---

## What the Registry May Retain

Each registry entry contains only the fields required for address resolution,
node verification, and honest state reporting:

| Field | Type | Purpose |
|-------|------|---------|
| `canonical_name` | string | The person's display name (e.g., "Maxwell") |
| `hostname` | string | The personal domain (e.g., `maxwell.macksie.com`) |
| `identity_public_key_fingerprint` | string | SHA-256 fingerprint of the Ed25519 identity public key |
| `node_public_key_fingerprint` | string | SHA-256 fingerprint of the Ed25519 node signing key |
| `signed_hostname_authorization` | blob | Ed25519-signed grant binding identity to hostname |
| `registration_state` | enum | Current lifecycle state (see below) |
| `revocation_state` | enum/null | Revocation status, if applicable |
| `protocol_version` | string | Kin protocol version the node speaks |
| `connector_state` | enum | How the node is reachable (tunnel, relay, direct) |
| `registered_at` | timestamp | When the address was first registered |
| `last_verified_at` | timestamp | Last successful health/authorization check |
| `routing_region` | string/null | Optional geographic routing hint (e.g., "us-central") |
| `session_id` | string/null | Temporary session identifier for in-progress operations |

---

## What the Registry Must NOT Retain

The registry is a routing table. It must never become a profile store,
surveillance database, or content cache:

| Forbidden Data | Why |
|----------------|-----|
| Profile HTML or JSON | Profile content is served by the live node, never cached centrally |
| Photos or avatars | Personal media stays on the node |
| Messages | Message content is E2EE between nodes; the registry is not a participant |
| Vault content | Encrypted files stay on the node or in Commons fragments |
| Private keys | Keys are generated locally and never transmitted to the registry |
| Recovery secrets | Recovery shares are distributed to guardians, not the registry |
| Static profile fallbacks | When a node is offline, nothing is shown — no cached copy |
| Private relationship data | Kin relationships are stored on the nodes, not the registry |
| Activity history | The registry records state changes, not user actions |
| Protected-account status | Sanctuary policy is node-local; never exposed to the registry |
| Home IP addresses | Node reachability goes through tunnels or relays |
| Bearer tokens | Authentication tokens are not stored in the registry |

---

## Registration States

Each address progresses through a defined lifecycle:

| State | Meaning |
|-------|---------|
| `RESERVED` | Name is claimed but no node is registered yet. Short TTL — expires if not activated. |
| `ACTIVE_ONLINE` | Node is registered, verified, and currently reachable. |
| `ACTIVE_OFFLINE` | Node is registered and verified but currently unreachable. Returns 503. |
| `SUSPENDED` | Administrative suspension. Neutral unavailable response. Cause not revealed publicly. |
| `RETIRED` | Address voluntarily retired by the owner. Not available for re-registration without explicit re-activation. |
| `REVOKED` | Authorization revoked (compromise, policy violation). Address returns neutral unavailable. |

### State Transitions

```
RESERVED → ACTIVE_ONLINE     (node registers and verifies)
ACTIVE_ONLINE → ACTIVE_OFFLINE  (node becomes unreachable, after grace period)
ACTIVE_OFFLINE → ACTIVE_ONLINE  (node reconnects)
ACTIVE_* → SUSPENDED         (administrative action)
ACTIVE_* → REVOKED           (authorization revoked)
ACTIVE_* → RETIRED           (owner request)
SUSPENDED → ACTIVE_ONLINE    (suspension lifted, re-verification required)
REVOKED → RESERVED           (re-registration after revocation, fresh identity required)
```

---

## Wildcard DNS

DNS configuration: `*.macksie.com` → Macksie ingress layer.

**Important:** The wildcard DNS record means any subdomain resolves to the
ingress IP. This does NOT make every name valid. The registry is the
authoritative source of truth for which addresses are registered and active.

- A DNS lookup for `maxwell.macksie.com` returns the ingress IP.
- An HTTP request to `maxwell.macksie.com` reaches the ingress layer.
- The ingress layer queries the registry: is `maxwell.macksie.com` registered?
  - **Yes, online** → verify node crypto, proxy to live node.
  - **Yes, offline** → return 503 with the offline page.
  - **No** → return 404 with the address-not-found page.

This design means the DNS layer is simple (one wildcard record) and the
registry layer handles all authorization logic.

---

## Interface Sketch

These endpoints are conceptual. The registry will be implemented as part of
the Macksie ingress infrastructure.

### Internal API (ingress layer → registry)

```
GET  /registry/v1/lookup/{hostname}
     → Returns registration state, node fingerprint, connector info
     → Used by ingress to decide: proxy, 503, or 404

POST /registry/v1/register
     → Body: signed hostname authorization, identity fingerprint, node fingerprint
     → Validates signature, checks name availability, creates entry

POST /registry/v1/heartbeat/{hostname}
     → Updates last_verified_at, connector_state
     → Called periodically by the node or a health monitor

POST /registry/v1/revoke/{hostname}
     → Body: signed revocation event
     → Marks entry as REVOKED

POST /registry/v1/retire/{hostname}
     → Body: signed retirement request
     → Marks entry as RETIRED
```

### Public API (read-only, minimal)

```
GET  /registry/v1/public/{hostname}
     → Returns: registration_state, protocol_version
     → Does NOT return: identity key, node key, IP address, owner details
     → Used by other nodes to check if an address exists before sending
```

---

## Security

### Authentication

- All write operations require an Ed25519-signed request from the identity
  key associated with the address.
- The registry verifies the signature against the registered identity public
  key fingerprint before accepting any state change.
- Heartbeat may be signed by the node key (delegated by the identity).

### Authorization

- Only the identity that registered a hostname can update, retire, or revoke it.
- Administrative suspension requires a separate administrative key with
  narrow, audited authority.
- No bulk enumeration: the public API responds to individual lookups only.

### Privacy

- Public responses contain no private data — only state and protocol version.
- The registry does not log lookup patterns in a way that could reveal
  relationship topology or communication frequency.
- Protected-account status is never stored or exposed.

### Integrity

- The signed hostname authorization is the root of trust. Without a valid
  signature, the ingress layer will not proxy to any node.
- The registry stores the authorization blob itself, not just the fingerprint,
  so the ingress layer can re-verify without contacting the node.

---

## Relationship to Other Components

| Component | Relationship |
|-----------|-------------|
| **Ingress layer** | Queries registry for every incoming request; proxies, 503s, or 404s |
| **Directory** | May query registry to resolve identity → node for message routing |
| **Node Template** | First-boot enrollment generates the signed authorization that gets submitted to the registry |
| **Kin protocol** | Hostname authorization is a Kin-signed grant; the registry records it but does not create it |
| **Node offline page** | Rendered by the ingress layer based on registry state (503 for offline, 404 for unregistered) |

---

## Implementation Notes

- The registry will likely be a small Rust service or a module within the
  ingress layer, backed by a lightweight database (SQLite or similar).
- It must be highly available — if the registry is down, no new connections
  can be established (existing sessions may continue if the ingress caches
  recent verified state).
- The registry is NOT a single point of identity — if it goes offline,
  nodes still have their identities and can communicate over direct mesh
  (Beacon/LAN/Tailscale). The registry only affects public address resolution.

---

*Last updated: 2026-08-02 · Status: DESIGN ONLY*
