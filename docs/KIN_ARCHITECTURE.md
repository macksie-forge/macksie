# Kin: the Macksie protocol and living Core

Status: foundational architecture

## Declaration

Kin is the Macksie protocol.

Kin is how independently owned identities and devices recognize trust, grant
narrow authority, exchange signed events, preserve encrypted data, reconcile
after disconnection, repair redundancy, revoke future access, and keep a
person's internet alive without making one company its permanent owner.

Macksie is the unified human experience. Kin is its living backend.

The executable currently called **Macksie Core** remains the small trusted
engine that runs Kin on a device. Over time its protocol-facing identity may
be described as **Kin Core**, while `macksie-core` can remain a compatible
binary and service name until an intentional migration is designed.

This naming does not authorize an immediate destructive rename. Stable APIs,
state paths, services, Android bindings, node deployments, and third-party
integrations need compatibility aliases and a migration plan.

## The essential distinction

Kin is everywhere, but Kin does not contain everything.

Kin contains the shared primitives:

- owned identity and trusted devices;
- exact capabilities and revocation;
- canonical signed events;
- causal history and tombstones;
- encrypted manifests and key epochs;
- peer discovery and authenticated sessions;
- offline reconciliation and conflict evidence;
- storage leases, possession proofs, redundancy, and repair;
- module registration, health, and resource budgets;
- notifications that describe real state;
- export, continuity, and recovery authorization.

Modules contain product behavior:

- Com understands conversations and message presentation.
- Pic understands albums, originals, derivatives, and captions.
- Files understands directories, versions, and document operations.
- Hearth understands household tasks and shared schedules.
- Harp understands music and creator records.
- Plaza understands forums and public discussion.
- External personal tools retain their own behavior and authority boundaries.

Modules ask Kin to authenticate, authorize, record, synchronize, repair, and
notify. Kin does not need to understand every feature's interface or store
every feature's payload in one database.

## Kin's five promises

### 1. Ownership

Each identity controls its keys, canonical events, data, relationships, and
exit path. A domain, relay, directory, hosted node, or application adapter can
help but cannot silently become the owner.

### 2. Continuity

A person's network remains useful on one device, improves across trusted
devices, survives temporary disconnection, and repairs from authorized
encrypted redundancy when peers return.

### 3. Least authority

Trust is never a master key. Every action requires an exact capability,
resource, direction, device scope, validity interval, and current revocation
state.

### 4. Verifiability

Peers verify signatures, hashes, causal references, key epochs, manifests,
leases, and proofs locally. Consensus among storage peers cannot redefine
identity ownership or undo a signed deletion.

### 5. Honest state

Kin reports what is known:

```text
local
waiting for peer
synced
redundancy degraded
repair queued
revocation pending offline delivery
revoked for future access
conflict needs review
restore drill passed / failed
```

It never turns “uploaded once” into “safe forever.”

## Protocol stack

```text
Macksie experience
  Home · Profile · Com · Pic · Files · Hearth · Harp · Plaza · …

Module contracts
  schemas · permissions · events · views · import/export adapters

Kin protocol
  identity · capability · event · sync · relay · continuity · recovery

Transports and storage
  LAN · hotspot · Beacon v3 signed relay ports · Directory v2 TLS pins / v3 root-signed device delegation · TLS/QUIC · removable media · trusted nodes

Owned hardware
  phone · computer · home node · friend's voluntary node · managed option
```

The lower layer never receives more meaning or authority than it needs.

Daily device-key authority and rotation follow
`KIN_DEVICE_DELEGATION_V1.md`: an operator-provisioned identity root signs a
bounded delegation, while the root private key remains offline. A new device
ID is never authority by itself.

## Universal Kin envelope

Every module event eventually shares a small canonical envelope:

```text
protocol version
event ID and type
issuer identity and device
jurisdiction or resource
causal parent event IDs
logical sequence
key epoch
created time and optional expiry
encrypted or public payload commitment
signature
```

Module payloads are versioned independently. Unknown event types can be stored
and forwarded within an authorized envelope without Core pretending to
understand them.

## Universal Kin capability

Every meaningful cross-boundary action uses:

```text
issuer
audience
capability
resource
device scope
not-before and expiry
constraints
parent authority when delegation is supported
signature
```

Examples (not exhaustive — the code registry in `core/src/kin.rs:28-38`
is authoritative; as of 2026-08-01 it lists 9 v1 capabilities including
`com.message.send`, `com.message.receive`, `presence.read`,
`pic.album.read`, `pic.album.contribute`, `files.resource.read`,
`backup.fragment.store`, `backup.restore.assist`, and
`recovery.guardian.participate`; the forward-looking names below are
illustrative of future module integrations, not current authority):

```text
com.message.send / conversation
pic.album.read / album
files.resource.read / object
backup.fragment.store / opaque lease
relay.envelope.carry / expiring envelope
hearth.task.update / household board
plaza.room.moderate / room
automation.job.execute / bounded optional integration
```

Storage, content access, restoration, and recovery remain separate.

## Universal Kin synchronization

Synchronization is event reconciliation, not blind file copying:

1. authenticate peer and device status;
2. exchange compact signed checkpoints;
3. compare Merkle subtrees or event summaries;
4. request missing authorized events;
5. verify signatures and causal references;
6. apply revocations, tombstones, and key epochs first;
7. retain concurrent valid branches;
8. merge only with a module-defined deterministic rule;
9. quarantine equivocation;
10. repair currently valid encrypted redundancy;
11. produce a new checkpoint.

An old device can heal the network. It cannot resurrect deletion, revocation,
obsolete authority, or old keys.

## Universal Kin continuity

Kin can place encrypted, erasure-coded fragments on voluntary devices through
The Commons. A Kin relationship may help a person choose peers, but storage
nodes receive opaque leases—not relationship graphs or content keys.

Every node enforces its own:

- disk quota;
- bandwidth quota;
- battery and idle policy;
- metered-network policy;
- lease duration;
- proof schedule;
- instant pause and revocation.

Kin continuously measures durability across independent failure domains and
repairs within the owner's limits.

## Service integration map

### Home

Kin provides device health, synchronization, pending grants, degraded backup,
revocation delivery, and module status.

### Profile and Wall

Kin signs canonical publishing events and visibility grants. Public publishing
is explicit and portable; private audience graphs remain private.

### Friends and Kin

Kin is the relationship source of truth. Human labels do not grant authority;
capabilities do.

### Com

Kin authorizes contact and membership, carries encrypted envelopes, tracks
delivery, and advances key epochs. A reviewed secure-messaging protocol
provides content confidentiality.

### Pic and Files

Kin authorizes exact resources, records versions and tombstones, synchronizes
encrypted manifests, and repairs fragments. Modules retain format behavior.

### Hearth and Care

Kin provides household and care-circle membership without exposing unrelated
messages, location, health information, or recovery roles.

### Harp, Ivy, Publish, Shop, and Pay

Kin signs creator identity, canonical releases, licenses, contributor records,
and bounded module authority. Payment keys remain separate from Kin identity.

### Plaza and Troll Rooms

Kin verifies room-scoped pseudonymous authority without publishing the
account-to-Troll link. Moderation and voting remain jurisdiction-scoped.

### Software and Workshop

Kin validates module manifests, permissions, resource budgets, health events,
and revocation. Heavy services remain attached modules.

### Optional external automation

Kin may authorize a separately installed tool through an ordinary, exact,
revocable capability. No personal assistant is part of Core, receives implicit
authority, coordinates protocol security, or holds a privileged protocol role.

### Beacon, Relay, and SOS

Kin authenticates expiring capability manifests and delivery envelopes across
whatever transport is available. Discovery never substitutes for trust.

## What Kin must never become

- a public social graph;
- a central identity provider required for self-hosting;
- a master family key;
- a universal surveillance or reputation database;
- a reason to put every feature inside one process;
- a blockchain containing personal content or metadata;
- proof-of-work or a token required to communicate;
- a storage botnet or involuntary resource-sharing system;
- an excuse to derive Bitcoin keys from identity keys;
- a promise that revocation can erase plaintext already received.

## Migration path

### Phase 1: common language

- adopt Kin names for relationships, capabilities, continuity, and sync;
- publish protocol documents and fixed test vectors;
- keep existing service names and wire compatibility.

### Phase 2: exact authorization

- integrate the reviewed `core/src/kin.rs` candidate;
- verify Ed25519 grants and revocations;
- persist owner-private Kin events;
- gate one private Pic album.

### Phase 3: two-person continuity

- Maxwell and Scarlett accept a relationship independently;
- synchronize one grant and one encrypted test object;
- go offline and reconnect;
- revoke future access;
- verify both nodes converge without resurrecting old state.

### Phase 4: private cloud

- place opaque fragments on explicitly authorized Kin nodes;
- prove possession and repair after losing a copy;
- enforce local quotas and show measurable durability;
- perform and record a restore drill.

### Phase 5: modules

- move Com, Files, Hearth, and other module boundaries onto Kin envelopes;
- preserve adapters and compatibility;
- reject wildcard or accidental inherited authority.

### Phase 6: public rooms

- add room-scoped Troll keys, charters, moderation, and voting;
- prove the public room cannot discover protected Kin graphs.

## First definition of “Kin works”

Kin works when Maxwell can share one encrypted private test album with
Scarlett, both independently owned devices can synchronize its signed grant
and ciphertext, an unrelated identity and storage-only node cannot decrypt it,
either valid device can repair the other after an outage, and a later
revocation prevents future access without falsely claiming to erase an earlier
download.
