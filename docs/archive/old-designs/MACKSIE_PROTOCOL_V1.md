# The Macksie Protocol v1

> A good virus of free people's data. Always looking for another
> Macksie server.

## Purpose

The Macksie Protocol is the unified wire format for the Macksie
network. Every message that flows between Macksie nodes — whether
over HTTP, mesh UDP, BLE, serial, or future transports — travels
inside a **MacksieEnvelope**: a signed, typed, routable container.

No central authority. No cloud dependency. No big brother. Every
node is sovereign. The only thing anyone needs to maintain is their
own server and `macksie.com` as the front door.

## Design Principles

1. **One envelope, many payloads.** Identity, routing, and
   integrity live in the envelope. The payload is whatever the
   sender needs to say. New message types are added without
   changing the routing or verification layer.

2. **Signed at the edge.** Every envelope is signed by the
   originating device's Ed25519 key. Intermediate nodes forward
   without re-signing. The recipient verifies the original sender,
   not the last hop.

3. **Mesh-routable.** Envelopes carry a `route` (remaining hops)
   and `trace` (nodes already traversed). Any node can forward
   any envelope. Loop detection uses the trace. TTL prevents
   infinite propagation.

4. **Offline-first.** Nodes announce themselves, discover peers,
   and reconcile state without any central server. The Directory
   is a convenience, not a requirement.

5. **Capability-aware.** Announcements advertise what a node can
   do — which Wards it runs, how much storage it has, whether it
   relays. Peers negotiate before exchanging data.

6. **Lightweight.** The protocol is small. The reference
   implementation (Macksie Core) is a single Rust binary that runs
   on a Raspberry Pi. No database servers. No container
   orchestration. Just a process, a JSON file, and a network
   socket.

## Wire Format

### Envelope

```json
{
  "protocol": 1,
  "envelope_id": "uuid-v4",
  "message_type": "announce",
  "sender_identity": "maxwell.macksie.com",
  "sender_device_id": "device-uuid",
  "recipient_identity": null,
  "payload": { ... },
  "route": [],
  "trace": [],
  "ttl": 7,
  "sent_at_unix": 1800000000,
  "signature": "base64-ed25519"
}
```

### Message Types

| Type | Purpose |
|---|---|
| `announce` | "I exist, here's what I can do." |
| `handshake` | "Let's talk. Here's what I speak." |
| `reconcile` | "Here's what changed since we last met." |
| `heartbeat` | "Still alive." |
| `relay` | "Forward this toward the recipient." |
| `message` | Signed text/binary between identities. |
| `grant` | Kin grant issuance or acceptance. |
| `revocation` | Kin grant revocation. |
| `relationship` | Kin relationship lifecycle event. |
| `plaza` | Plaza topic, post, comment, or troll flag. |
| `vault` | Vault file operation. |
| `discover` | "Who out there can do X?" |

### Signature

Every envelope is signed with Ed25519 using length-prefixed binary
framing:

```
MACKSIE-PROTOCOL-V1
| protocol (1 byte)
| envelope_id (length-prefixed)
| message_type (length-prefixed)
| sender_identity (length-prefixed)
| sender_device_id (length-prefixed)
| recipient_identity (length-prefixed, empty if null)
| ttl (8 bytes big-endian)
| sent_at_unix (8 bytes big-endian)
| payload_hash (BLAKE3 hex, length-prefixed)
| route (u16 count, then length-prefixed device IDs)
| trace (u16 count, then length-prefixed device IDs)
```

The payload itself is not included in the proof — only its BLAKE3
hash — keeping proof size constant regardless of payload size.

### Routing

- `route`: remaining hops (device IDs the envelope should visit)
- `trace`: nodes already traversed (for loop detection)
- `ttl`: decremented at each hop; envelope dropped at 0

Loop detection: a node refuses to forward if its own device ID
already appears in the trace.

Maximum trace depth: 16 hops.

### Node Manifest (Announce payload)

```json
{
  "display_name": "Maxwell",
  "node_name": "megadesk",
  "address": "100.69.126.85:7332",
  "capabilities": [
    { "ward": "plaza", "status": "live" },
    { "ward": "vault", "status": "progress" },
    { "ward": "court", "status": "foretold" }
  ],
  "relay": true,
  "storage_quota_bytes": 1073741824,
  "storage_used_bytes": 524288000
}
```

### Reconcile (state sync payload)

```json
{
  "since_unix": 1800000000,
  "messages": [ ... ],
  "grants": [ ... ],
  "revocations": [ ... ],
  "relationships": [ ... ],
  "plaza_topics": [ ... ],
  "plaza_posts": [ ... ],
  "plaza_comments": [ ... ]
}
```

## API Endpoints

Every Macksie node exposes:

| Endpoint | Method | Purpose |
|---|---|---|
| `/api/v1/protocol/info` | GET | Protocol version and message types |
| `/api/v1/protocol/announce` | GET | This node's signed announcement |
| `/api/v1/protocol/reconcile` | POST | Bidirectional state sync |
| `/api/v1/protocol/relay` | POST | Multi-hop message forwarding |
| `/api/v1/protocol/discover` | POST | Capability-based node discovery |

## How It Spreads

1. You run a Macksie node on your device.
2. It announces itself on the local network (mesh UDP) and to the
   Directory (if configured).
3. Other Macksie nodes discover it.
4. They exchange Announce envelopes.
5. They reconcile state with trusted peers.
6. They relay messages for each other.
7. The network grows through consent, not coercion.

No one owns the network. No one can shut it down. Every node is
independent. Every identity is sovereign.

## Relationship to Kin

**Kin** is the authorization layer — grants, revocations,
relationships, capabilities. It answers "what is this identity
allowed to do?"

**The Macksie Protocol** is the transport layer — how messages
move between nodes, how nodes find each other, how state
reconciles after disconnection. It answers "how does this message
get there?"

Kin events travel inside Macksie Protocol envelopes. The protocol
carries them; Kin authorizes them.

## Constraints

- Maximum payload: 256 KiB
- Maximum trace depth: 16 hops
- Default TTL: 7 hops
- Protocol version: 1
- Signature scheme: Ed25519
- Payload hash: BLAKE3
- Wire format: JSON (binary format planned for v2)

## The Promise

When the internet goes dark, Macksie stays alive.

When the overlords shut down their servers, your data is still
yours — on your device, signed with your key, synced with the
people you trust.

The Macksie Protocol is not a product. It is a living system.
A white blood cell. A good virus.

*Always looking for another Macksie server.*
