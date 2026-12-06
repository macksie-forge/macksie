# Beacon Private Network Architecture

**Status:** architecture proposal for the v1 Beacon workstream  
**Scope:** private device networking for Kin-authorized Macksie nodes  
**Out of scope:** internet privacy exits (Sentinel), public profile publishing (Public Node Connector), and application-level content authorization

Beacon is the encrypted, user-owned network that lets approved devices reach one another and explicitly approved private services. It replaces the private-network role currently supplied by Tailscale. Beacon is a transport and naming layer; it is not a social graph, a directory of public people, a content store, or a VPN exit policy.

## Design invariants

1. A Beacon membership grant is necessary for network reachability but never grants Vault, message, picture, recovery, or profile authority.
2. Every device has its own WireGuard key and signed device-network authorization. Identity keys authorize or revoke device keys; they are not placed on the wire.
3. The Directory distributes signed control data and never carries user traffic. Relays forward already-encrypted WireGuard packets and cannot decrypt them.
4. Direct paths are preferred. Discovery and relay are availability helpers, not additional trust roots.
5. Routes are deny-by-default. A subnet route is an explicit, scoped grant; Beacon never advertises an entire LAN automatically.
6. Private names resolve only for authorized Beacon members. They are not public DNS records and must not be used as an access-control substitute.
7. Stopping Beacon cannot publish or unpublish a public profile. Stopping Sentinel cannot alter Beacon membership.
8. Revocation is fail-closed for new sessions and reaches peers and relays as soon as delivery permits. Existing application data already received cannot be remotely erased.

## Component model

| Component | Runs where | Responsibility | Trust boundary | Must not do |
|---|---|---|---|---|
| **BeaconAgent** | Every enrolled Linux/Android/device node | Owns the local WireGuard interface, peer keys, routes, connection state, health, and local policy enforcement | Holds that device's network private key; trusts signed grants and authenticated peer handshakes | Issue identity grants, inspect application payloads, or choose internet exits |
| **BeaconDirectory** | User-owned home node or an explicitly operated service | Authenticates Kin-authorized enrollment, allocates private addresses, publishes signed peer maps, records revocation epochs | Sees device metadata and endpoints, but no WireGuard payload; operators cannot silently mint authority | Forward packets, read content, or grant Vault/profile access |
| **BeaconDiscovery** | Directory-adjacent service and/or peer agents | Exchanges candidate endpoints, observes NAT behavior, coordinates authenticated direct attempts (STUN-like) | Sees network metadata only; candidates are hints and are authenticated again end-to-end | Become a trust oracle, terminate WireGuard, or retain unnecessary history |
| **BeaconRelay** | One or more bounded relay nodes | Forwards encrypted WireGuard datagrams when a direct path fails; applies quotas and liveness limits | Can observe timing, sizes, and source metadata; cannot decrypt packets or alter authenticated payloads | Re-encrypt, inspect, persist, or route arbitrary non-Beacon traffic |
| **BeaconNames** | Agent-local resolver, optionally Directory-backed | Resolves private names such as `node.maxwell` and `phone.scarlett` to authorized Beacon addresses | Returns signed, scope-limited records to enrolled agents | Publish names publicly, infer identity for outsiders, or bypass capability checks |
| **BeaconBridge** | Explicitly approved node acting as a router | Advertises and forwards selected private subnets (for example a home lab segment) | Each prefix, direction, and gateway is signed and revocable | Auto-advertise a LAN, widen access, or provide an internet exit |

### Boundaries and control plane

The control plane is Kin authorization plus signed Directory records. The data
plane is WireGuard between agents, directly or through a relay. Names and
routes are policy inputs to an agent; neither changes the cryptographic peer
identity. Sentinel and Public Node Connector consume separate permissions and
separate processes.

```mermaid
flowchart LR
  I[Kin identity + device authorization] --> D[BeaconDirectory]
  D -->|signed grants, peer map, revocations| A1[BeaconAgent: Maxwell desktop]
  D -->|signed grants, peer map, revocations| A2[BeaconAgent: Maxwell phone]
  D -->|signed grants, peer map, revocations| A3[BeaconAgent: Scarlett phone]
  A1 <-->|WireGuard data plane| A2
  A1 <-->|WireGuard data plane| A3
  A1 --> N[BeaconNames resolver]
  A1 --> B[BeaconBridge: explicit subnet only]
  A1 -. discovery candidates .-> X[BeaconDiscovery]
  X -. direct attempt .-> A2
  A1 -. encrypted fallback .-> R[BeaconRelay]
  R -. encrypted fallback .-> A2
  S[Sentinel]:::separate
  P[Public Node Connector]:::separate
  classDef separate fill:#222,color:#fff,stroke:#d4a72c;
```

## Device enrollment

Enrollment is a Kin-authorized relationship, not possession of a Directory
URL. A new device creates its Beacon key locally and proves control of its
authorized device identity. The Directory returns a signed, short-lived
network authorization and a peer map. Agents verify the issuer, scope,
validity, address, and revocation epoch before installing a peer.

```mermaid
sequenceDiagram
  participant M as Maxwell identity/device
  participant A as New BeaconAgent
  participant D as BeaconDirectory
  participant O as Existing authorized node
  M->>A: Create device key + enrollment request
  A->>D: Request + Kin signature + device attestation
  D->>O: Ask for configured approval (if required)
  O-->>D: Signed join_private_network grant
  D-->>A: Signed address, peer scope, expiry, revocation epoch
  A->>A: Verify grant; install WireGuard interface
  A->>D: ACK with current authorization hash
  D-->>A: Signed peer map + discovery/relay endpoints
  A->>O: WireGuard handshake (direct or candidate path)
  O-->>A: Authenticated session; least-authority routes only
```

Enrollment must be idempotent: retrying the same request does not create a
second identity or silently broaden permissions. Approval, expiry, and
revocation events are auditable signed Kin events. Scarlett's protected-device
policy is enforced by her authorized adult relationship; Beacon itself does
not expose that policy as a public label.

## Direct connection state machine

Agents maintain a bounded state machine and back off after failure. A relay is
selected only after direct candidates fail or policy explicitly requires it.

```mermaid
stateDiagram-v2
  [*] --> Unenrolled
  Unenrolled --> Enrolling: signed request
  Enrolling --> Ready: grant verified
  Enrolling --> Unenrolled: denied/expired
  Ready --> Discovering: peer needed
  Discovering --> DirectHandshaking: candidates received
  DirectHandshaking --> Direct: WireGuard handshake verified
  DirectHandshaking --> RelayConnecting: timeout / NAT failure
  RelayConnecting --> Relayed: relay auth + peer handshake verified
  Direct --> Degraded: heartbeat missed
  Relayed --> Degraded: heartbeat missed
  Degraded --> Discovering: exponential backoff
  Direct --> Revoked: revocation observed
  Relayed --> Revoked: revocation observed
  Ready --> Revoked: authorization expires/revoked
  Revoked --> Unenrolled: keys/routes removed
```

The agent never treats an IP address, DNS answer, or relay session ID as peer
identity. WireGuard cryptographic identity and the currently valid signed
authorization are both required.

## Relay fallback path

The relay receives an authenticated registration and then opaque datagrams.
It forwards only between currently registered, mutually authorized session
handles. It does not become a third peer and cannot make an unauthorized node
reachable.

```mermaid
sequenceDiagram
  participant A as Maxwell BeaconAgent
  participant X as BeaconDiscovery
  participant R as BeaconRelay
  participant B as Scarlett BeaconAgent
  A->>X: Publish short-lived endpoint candidates
  B->>X: Publish short-lived endpoint candidates
  X-->>A: B candidates
  X-->>B: A candidates
  A->>B: Direct WireGuard attempt
  B-->>A: No response / timeout
  A->>R: REGISTER + signed authorization
  R-->>A: AUTH_CHALLENGE
  A->>R: AUTH_RESPONSE + session parameters
  R-->>A: REGISTERED(session, limits, expiry)
  B->>R: REGISTER + signed authorization
  R-->>B: REGISTERED(session)
  A->>R: PACKET_FORWARD(opaque WireGuard datagram)
  R->>B: PACKET_FORWARD(opaque WireGuard datagram)
  B->>R: PACKET_FORWARD(opaque response)
  R->>A: PACKET_FORWARD(opaque response)
```

Relay buffering is bounded per session and globally. Congestion causes packet
drop and a visible degraded state, never unbounded disk queues. Relay quotas,
session expiry, and connection limits are defined in
`BEACON_RELAY_PROTOCOL.md`.

## Revocation propagation

Revocation originates from the identity/device authority and is represented by
a monotonically increasing epoch (or a signed tombstone). Agents reject new
handshakes immediately when they have the tombstone and remove the peer,
routes, names, and relay sessions. Offline peers converge on reconnect; the
UI reports pending delivery honestly.

```mermaid
flowchart TD
  K[Kin authority: revoke device or grant] --> D[BeaconDirectory]
  D -->|signed tombstone, epoch+1| A[Maxwell Agent]
  D -->|signed tombstone, epoch+1| B[Scarlett Agent]
  D -->|revoke session handle| R[BeaconRelay]
  A -->|remove peer/routes/names| AX[Local enforcement]
  B -->|remove peer/routes/names| BX[Local enforcement]
  R -->|drop packets + close session| RX[Relay enforcement]
  B -. offline .-> Q[Pending until reconnect]
  Q --> B
  AX --> Z[Future access denied]
  BX --> Z
  RX --> Z
```

Revoking Beacon reachability does not revoke an independent Vault content key,
recovery grant, or public-profile publication unless those capabilities are
separately revoked. Conversely, revoking content access does not have to tear
down an otherwise valid Beacon session.

## Maxwell and Scarlett topology

This is the first proof network, not a required centralized topology. Maxwell
owns the Directory in this example; either identity can operate an authorized
relay or bridge when separately granted.

```mermaid
graph TB
  subgraph Maxwell[Maxwell's authorized Beacon network]
    MD[desktop.maxwell\nBeaconAgent + Directory]
    MP[phone.maxwell\nBeaconAgent]
    MV[vault.maxwell\nprivate service]
    MB[approved home subnet\nBeaconBridge]
  end
  subgraph Scarlett[Scarlett's authorized devices]
    SP[phone.scarlett\nBeaconAgent]
  end
  MD <-->|direct WireGuard| MP
  MD <-->|direct or relay| SP
  MD -->|explicit route grant| MB
  MD -->|separate reach_vault_service grant| MV
  MP -. private name .-> MD
  SP -. private name .-> MD
  S[Sentinel internet exit\nseparate permission]
  C[Public Node Connector\npublic profile only]
  MD -. independent .-> S
  MD -. independent .-> C
```

The topology does not imply that Scarlett can reach `vault.maxwell`: that
requires a separate content/service grant, key epoch, and application
authorization. Likewise, access to `phone.scarlett` is limited to the exact
relationship and routes Maxwell and Scarlett approved.

## Records and verification

The minimum signed network authorization contains identity ID, device key ID,
Beacon public key, network ID, private address scope, explicit permissions,
issuer, issue/expiry times, and a signature. Peer-map records additionally
carry a map version, revocation epoch, endpoint candidates, relay limits, and
the issuer signature. Agents reject malformed, expired, out-of-scope, or
unknown-issuer records and retain the last known-good map for offline operation
with an explicit stale indicator.

Private names are signed records mapping a name, owner device key, address,
service port, and expiry to a network ID. Name resolution is not authorization:
the receiving service still checks Kin capabilities and application keys.

## Failure and migration posture

Beacon is introduced alongside Tailscale until two-node Linux enrollment,
direct connectivity, relay fallback, and revocation have passed repeatable
tests. Keep a documented rollback path and an out-of-band administration path
until the cutover is proven. A Directory outage may prevent new enrollment and
fresh peer maps, but it must not destroy valid local keys or make a currently
healthy direct session depend on a central heartbeat. A relay outage should
degrade to direct/disconnected states only.

