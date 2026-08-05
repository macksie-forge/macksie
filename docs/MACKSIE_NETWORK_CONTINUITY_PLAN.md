# Macksie Resolution and Continuity Protocol (MRCP)

**Status:** Foundation types implemented — data model, canonical encoding, signing, and verification.
**Next task:** Persistent local MRCP resolver and record cache.

---

## Purpose

MRCP defines the cryptographic records that let Macksie nodes:

1. **Resolve human-readable handles** to permanent identities
2. **Advertise reachability** — how to connect to a node
3. **Reserve relay slots** — a relay's commitment to forward traffic

These records are signed, versioned, and verifiable by any participant.
They contain routing metadata only — never profile content.

---

## Design Principles

### Handles are aliases, not identities

A handle like `@maxwell` is a human-friendly pointer to a permanent
identity (`macksie-id-v1:abc123...`). The identity is derived from the
public key and never changes for that key. Handles can be reassigned,
expired, or moved — the identity persists.

### Key epochs and verification

Each handle binding carries a `key_epoch` field. When a user rotates
their signing key, they produce a new identity ID and a new handle
binding with `previous_binding_hash` pointing to the old binding's
record hash. Verifiers can chain bindings to confirm continuity.

**Key rotation creates a new identity ID.** This is by design — the
ID binds to a specific key, not a person. The handle binding chain
proves the same human controls both keys.

### What fields are signed

Every signed record's `proof_bytes()` includes all fields except the
signature itself. The signing payload is a length-framed binary format
with a domain-separating prefix (e.g., `MACKSIE-MRCP-HANDLE-BINDING`).
This ensures:
- Field order does not alter signed bytes
- Optional values have one canonical representation
- Signature bytes never recursively enter the signing payload

### Expiration

All records carry `expires_at_unix`. Verification rejects expired
records. Maximum lifetimes are enforced:
- Handle bindings: no maximum (set by issuer)
- Reachability records: 7 days
- Relay reservations: 24 hours

### Sequence comparison (reachability)

Reachability records carry a monotonically increasing `sequence` number.
Comparison rules:
- Higher sequence supersedes lower
- Equal sequence with same hash = same record (idempotent)
- Equal sequence with different hash = conflict (fail closed)
- Lower sequence = replay (rejected)

### Why records contain routing metadata, not profile data

MRCP records tell you **how to reach** a node, not **what the node
contains**. Profile data, photos, messages, and files live behind
Kin grants — they require explicit authorization from the identity
owner. MRCP never grants content access.

### Why relays do not gain content authority

A relay reservation proves a relay agreed to forward traffic for a
node. It does not grant the relay any access to the node's data.
The relay sees encrypted fragments at best, and routing metadata at
minimum. Storage never becomes access.

---

## Implementation Paths

| Type | File | Test module |
|------|------|-------------|
| `MacksieIdentityId` | `core/src/mrcp.rs` | `mrcp::tests::identity_id_*` |
| `HandleBindingV1` | `core/src/mrcp.rs` | `mrcp::tests::handle_binding_*` |
| `ReachabilityRecordV1` | `core/src/mrcp.rs` | `mrcp::tests::reachability_*` |
| `RelayReservationV1` | `core/src/mrcp.rs` | `mrcp::tests::relay_reservation_*` |

### Canonical encoding

All types use length-framed binary encoding with domain-separating
prefixes. The `frame()` helper prepends a 4-byte big-endian length
to each field value. Optional fields frame empty bytes when `None`.
Vectors frame a count followed by each element.

### Hashing

blake3, output as hex string. Every signed record exposes
`record_hash()` — the blake3 hash of its `proof_bytes()`. This is
used for previous-record chaining, caching, and conflict detection.

---

## Next Implementation Task

**Persistent local MRCP resolver and record cache.**

This should:
1. Store verified handle bindings, reachability records, and relay
   reservations in a local JSON file (`mrcp-cache.json`)
2. Resolve handles to identity IDs
3. Look up reachability for a given identity
4. Apply sequence comparison on inbound reachability records
5. Expire stale records
6. Chain handle bindings via `previous_binding_hash`

This is a local-only component — no network I/O, no relay server.
It provides the lookup layer that future directory, relay, and
desktop implementations will query.
