# Public Hostname Routing Design

> **Status: DESIGN ONLY** — Nothing described here is built yet. All routing
> behavior, ingress logic, and DNS configuration are conceptual. This document
> will be updated as the Macksie ingress layer is implemented.

---

## The Public Node Rule

Each personal domain (e.g., `maxwell.macksie.com`) is served **only** by its
owner's connected, authorized node. There is no fallback to a central copy,
no cached profile, no static mirror. If the node is not live, the domain
reports that honestly.

This rule is non-negotiable. The Macksie ingress is a router, not a host.

---

## Online Behavior

When a request arrives for `identity.macksie.com` and the identity's node is
online and authorized:

1. **Verify node crypto** — The ingress confirms the node's current public key
   matches the identity's key record in the Kin protocol.
2. **Verify authorization** — The ingress confirms the node is authorized to
   serve this identity (not revoked, not superseded by a newer device).
3. **Proxy to live node** — The request is forwarded to the node's current
   address over the private Beacon network.

The ingress does not cache, store, or modify the response. It is a
cryptographically-verified reverse proxy.

---

## Offline Behavior

When a node is unreachable, the ingress returns an honest status response.
Behavior is per-identity:

| Identity | Offline scenario | Response |
|----------|-----------------|----------|
| Maxwell | MegaDesk powered off | 503 Service Unavailable |
| Scarlett | Home server down | 503 Service Unavailable |
| Trinity | Laptop sleeping or traveling | 503 Service Unavailable |

The 503 response includes:

- The identity's domain name.
- A statement that the node is currently unreachable.
- No cached content, no last-known profile, no stale data.

### What the ingress does NOT do when a node is offline

- Serve a cached or static copy of the profile.
- Become a content host for the offline identity.
- Store or mirror any data from the node.
- Reveal the reason for the outage (hardware failure, network issue, travel).
- Expose protected-account status (Scarlett's 503 looks identical to Maxwell's).

---

## Central Ingress Responsibilities

The Macksie ingress is a single entry point for all `*.macksie.com` traffic.
Its responsibilities are narrowly defined:

### Must do

| Responsibility | Description |
|----------------|-------------|
| **Address registration** | Accept and validate node address registrations (node → ingress: "I am maxwell, here is my current address and public key") |
| **Connector session auth** | Authenticate connector sessions — verify that a node is who it claims to be before accepting its registration |
| **Live traffic routing** | Forward incoming requests to the correct live node after crypto and authorization verification |
| **Generic status pages** | Serve honest status responses when a node is offline (503) or the ingress itself has an issue |

### Must NOT do

| Prohibited behavior | Why |
|---------------------|-----|
| Maintain static offline copies | The ingress is a router, not a host |
| Become a content host | Content lives on personal nodes, not on infrastructure |
| Serve cached profiles | Cached content becomes stale and misleading |
| Store user data | The ingress processes requests in transit; it does not persist them |
| Make routing decisions based on content | The ingress does not inspect or filter content |

---

## DNS Configuration

A wildcard DNS record routes all personal-node subdomains to the Macksie ingress:

```
*.macksie.com    A    → <ingress-ipv4>
*.macksie.com    AAAA → <ingress-ipv6>
```

This means:

- `maxwell.macksie.com` → ingress → Maxwell's node (if online).
- `scarlett.macksie.com` → ingress → Scarlett's node (if online).
- `trinity.macksie.com` → ingress → Trinity's node (if online).
- `anything.macksie.com` → ingress → 404 (if no identity registered).

New personal nodes do not require DNS changes — the wildcard covers them
automatically.

### Non-personal subdomains

The ingress distinguishes personal-node subdomains from infrastructure
subdomains (e.g., `registry.macksie.com`, `directory.macksie.com`). These
are served by their respective services, not proxied to personal nodes.

---

## Relationship to Address Registry

The address registry is the authoritative source for which identity maps to
which node address. The ingress queries the address registry to resolve routing:

```
Request: GET https://maxwell.macksie.com/profile
  ↓
Ingress queries address registry: "Where is maxwell's node?"
  ↓
Registry responds: "maxwell is at 10.100.0.1, key fingerprint abc123, authorized"
  ↓
Ingress verifies crypto + authorization
  ↓
Ingress proxies request to 10.100.0.1:7332
```

The address registry is updated by nodes themselves when they come online or
change addresses. The registry does not store content — only routing metadata
(address, key fingerprint, authorization status, last-seen timestamp).

---

## Node Registration Flow

When a node comes online, it registers with the ingress:

1. The node opens a connector session to the ingress.
2. The node presents its identity, current address, and public key.
3. The ingress verifies the key against the address registry.
4. The ingress records the node as live and begins routing traffic to it.

When a node goes offline (gracefully or not):

1. Graceful: the node closes its connector session; the ingress marks it offline.
2. Ungraceful: the ingress detects the connection drop (TCP timeout, heartbeat
   failure) and marks the node offline.

In both cases, subsequent requests for that identity receive a 503 response.

---

## TLS Termination

TLS terminates at the ingress. The connection between the ingress and the
personal node travels over the private Beacon network (WireGuard), which
provides its own encryption layer. This means:

- Public traffic: TLS (ingress) → WireGuard (private network) → node.
- The node itself does not need a public TLS certificate.
- The ingress manages Let's Encrypt (or equivalent) certificates for
  `*.macksie.com`.

---

## Security Considerations

- The ingress never holds private keys for any personal node.
- The ingress never decrypts Vault content — it proxies opaque traffic.
- The ingress cannot impersonate a node — routing requires the node's live
  cryptographic proof.
- If the ingress is compromised, it can disrupt routing (deny service) but
  cannot forge identity or access encrypted data.

---

## Design Notes

- The ingress is intentionally minimal. It routes or it reports offline.
  It does not cache, store, or transform.
- The wildcard DNS approach means adding a new personal node requires
  zero DNS configuration — just a node registration.
- The 503-offline behavior is the same for all identities. Protected-account
  status is never revealed through routing behavior.

---

*Last updated: 2026-08-02 · Status: DESIGN ONLY*
