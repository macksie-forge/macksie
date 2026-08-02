# Doctrine 14 — One universe does not mean one operator

Macksie defines the shared protocol and object formats. Server
operators choose everything else. This is a real open network, not
a centrally controlled MMO.

## The shared protocol

The following wire formats are defined at the protocol level and
must be implemented by every compliant Kingdom server:

### Identity and session

| Format | Purpose |
|--------|---------|
| `kk/session` | Player session token (doctrine 1) |
| `kk/server` | Server identity record (doctrine 3) |
| `kk/server-description` | Server metadata (doctrine 3) |

### World and travel

| Format | Purpose |
|--------|---------|
| `kk/district-handoff` | Player handoff between districts (doctrine 2) |
| `kk/city-config` | City structure and connections (doctrine 13) |
| `kk/city-handoff` | Player handoff between cities (doctrine 13) |

### Objects and ownership

| Format | Purpose |
|--------|---------|
| `kk/object` | In-game object record (doctrine 5) |
| `kk/transfer` | Ownership transfer (doctrine 5) |
| `kk/transfer-accept` | Transfer acceptance (doctrine 5) |
| `kk/lend` | Temporary lending (doctrine 5) |
| `kk/revocation` | Object revocation (doctrine 5) |

### Content

| Format | Purpose |
|--------|---------|
| `kk/track` | Track package metadata (doctrine 6) |
| `kk/revenue-split` | Creator revenue split (doctrine 7) |

### Competition and integrity

| Format | Purpose |
|--------|---------|
| `kk/race-result` | Signed race standings (doctrine 11) |
| `kk/ownership-event` | Server-attested ownership change (doctrine 11) |
| `kk/replay-log` | Race replay data (doctrine 11) |

### Social

| Format | Purpose |
|--------|---------|
| `kk/friend-request` | Signed friendship request (doctrine 9) |
| `kk/report` | Player report (doctrine 9) |
| `kk/reputation` | Server-local reputation record (doctrine 9) |

### Economy

| Format | Purpose |
|--------|---------|
| `kk/purchase` | Lightning purchase memo (doctrine 7) |
| `kk/prize` | Race prize payout record (doctrine 7) |

All formats are JSON with Ed25519 signatures. Canonical
serialization follows RFC 8785 (JSON Canonicalization Scheme).

## What server operators choose freely

| Choice | Range |
|--------|-------|
| Who may enter | Any identity, trusted identities only, invitation only |
| Which content is permitted | All licensed, curated list, own content only |
| Whether Lightning is enabled | On, off, specific Wards only |
| Which game modes exist | All, racing only, social only, custom |
| Which other servers to trust | All with valid Kin ID, specific list, none |
| Moderation rules | Any policy consistent with Kin's hard constraints |
| Server capacity | Any number up to hardware limits |
| District layout | Canonical nine, custom layout, single district |
| NPC behavior | Full traffic, sparse, none |
| Voice chat | Enabled, disabled, specific channels only |
| Physics parameters | Canonical, modified (must disclose modifications) |
| Content rating | Any self-declared rating |

## Compatibility rules between versions

### Protocol versioning

The protocol version is an integer: `v1`, `v2`, etc.

- A `v1` server accepts `v1` clients and `v1` handoffs.
- A `v2` server must accept `v1` clients for the transition period
  (minimum 90 days after `v2` publication).
- A `v1` client cannot connect to a `v2`-only server. The server
  returns a `protocol-version-required` error with the minimum
  supported version.

### Object versioning

Object format versions are independent of protocol versions:

- `kk/object` v1 is always valid on any server.
- New object fields added in v2 are optional — a v1 server ignores
  them.
- Required fields never change between object versions. New required
  fields require a protocol version bump.

### Wire compatibility

- New optional fields may be added to any format without a version
  bump. Servers that do not understand the field ignore it.
- Removing or renaming a field requires a version bump.
- Changing a field's semantics (same name, different meaning)
  requires a version bump and a new field name.

## How the protocol evolves without breaking existing worlds

### The proposal process

1. A protocol change is proposed as a signed Kin document in the
   `kingdom-kart/protocol` repository.
2. The proposal includes: the change, the rationale, backward
   compatibility analysis, and migration path.
3. Server operators review and signal support (signed "support"
   events).
4. When a quorum of operators (defined per-change, typically 60% of
   known Open Kingdom servers) signals support, the change is
   accepted.
5. The change is published with an effective date (minimum 90 days
   after acceptance).

### Migration

- Servers that do not update by the effective date continue
  operating on the old protocol version.
- They cannot communicate with servers that require the new version
  for new features.
- Basic interoperability (identity verification, handoffs, object
  verification) remains available across versions.

### Breaking changes

Breaking changes (removing a format, changing a signature scheme)
require:

- A new protocol version.
- A minimum 180-day transition period.
- A migration tool published in the protocol repository.
- Documentation of what breaks for servers that do not update.

Breaking changes are discouraged. The protocol should grow by
addition, not replacement.

## What is not in the protocol

The protocol does not define:

- Rendering, graphics, or visual style.
- Physics engine implementation (only the input/output format).
- UI layout or user experience.
- Server infrastructure (cloud, bare metal, container orchestration).
- Moderation policy (only the report and judgment format).
- Pricing or fee structures (only the Lightning transaction format).
- Music or audio format (only the attribution and value-block
  schema).

Two Kingdom Kart clients built by different teams can look
completely different, play completely differently, and target
different platforms — as long as they speak the same protocol to
the server.

## Open questions

- Whether the protocol repository should be governed by a formal
  standards body (an IETF-style working group) or remain under
  Macksie project stewardship with operator consensus.
- Whether protocol compliance should be testable through an
  automated test suite (a "protocol conformance test") that servers
  can run to self-certify.
