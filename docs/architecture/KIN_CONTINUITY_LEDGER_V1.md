# Kin continuity ledger v1

Status: protocol design and prototype target

## Purpose

The Kin continuity ledger lets Macksie devices conserve storage, verify their
history, synchronize after long offline periods, and repair missing encrypted
data from trusted peers.

It borrows useful ideas from Bitcoin and blockchains:

- signed append-only events;
- hashes that make silent edits detectable;
- Merkle roots for efficient set verification;
- independent local validation;
- deterministic conflict rules;
- no requirement to trust one central database.

It deliberately does not copy:

- a global public ledger;
- proof-of-work;
- cryptocurrency mining;
- universal broadcast of private metadata;
- permanent publication of personal files;
- “longest chain wins” for a person's identity or relationships.

Every person owns a private ledger replicated only to devices and Kin peers
with an explicit capability.

## Safety invariant

An old device returning online may contribute a valid encrypted object or
historical event that healthy peers are missing. It may not:

- resurrect a deleted object;
- restore access revoked while it was offline;
- re-authorize a revoked device;
- replace newer content merely because it has an older complete copy;
- reintroduce expired keys;
- override a signed tombstone or key epoch;
- become canonical because it has the longest or largest history.

Freshness is determined by signed authority and causal history, not wall-clock
time alone and not whichever peer speaks first.

## Layers

### 1. Canonical event

Every meaningful change is a signed event with deterministic proof bytes:

```text
protocol version
event ID
event type
issuer identity and device
resource ID
causal parent event IDs
key epoch
logical sequence
created time
expiry
payload hash
signature
```

The event ID is derived from the canonical event bytes or is a random ID bound
inside the signature. The protocol must choose one rule and publish test
vectors.

Events form a directed acyclic graph rather than one global chain. Independent
offline changes can have the same parent. Reconciliation retains both until a
module-specific deterministic merge or explicit signed resolution event.

### 2. Resource manifest

A manifest describes one encrypted resource version without exposing private
content to a storage-only node:

```text
resource ID
version event ID
ciphertext object ID
ciphertext length
chunking algorithm and version
compression algorithm and version
encryption suite and key epoch
erasure coding parameters
ordered fragment commitments
previous version event ID
retention class
```

Names, MIME types, album labels, relationships, and plaintext hashes belong in
encrypted metadata, not the storage manifest.

### 3. Tombstone

Deletion is a signed event, not absence.

```text
tombstone ID
resource ID
deleted version boundary
issuer authority
deletion epoch
retention / undo expiry
signature
```

Peers retain the minimum tombstone proof needed to prevent resurrection even
after ciphertext fragments are removed. Undo creates a new authorized event;
it does not erase the tombstone.

### 4. Checkpoint

Each device periodically builds a Merkle root over its accepted event set and
current resource heads:

```text
checkpoint ID
identity
device
accepted-event root
resource-head root
tombstone root
revoked-device root
key epoch
previous checkpoint
signature
```

Checkpoints accelerate comparison. They do not replace underlying events and
are not accepted merely because more peers repeat them.

## Compression and conservation

Compression happens before encryption. Encrypted data should appear random and
normally cannot be compressed effectively.

Recommended pipeline:

```text
plaintext
  -> normalize only when the application permits it
  -> compress with a versioned, bounded codec
  -> encrypt with a fresh per-object key
  -> content-defined or fixed-size chunk ciphertext
  -> erasure-code ciphertext chunks
  -> distribute opaque fragments
```

Rules:

- never recompress original photos, music, or video when that would destroy
  quality; use format-aware optional derivatives while retaining the original;
- compress text, JSON, logs, documents, and other suitable data with strict
  output and decompression limits;
- reject decompression bombs using declared maximum output size and ratio;
- include codec name, version, dictionary ID, and original length in encrypted
  metadata;
- verify authenticated encryption before decompression;
- stream large objects instead of requiring whole-file memory;
- keep thumbnails, transcodes, and caches reproducible and disposable;
- use erasure coding for durability, not as encryption.

### Deduplication boundary

Global plaintext convergent encryption is forbidden. It leaks whether another
person possesses known content.

Safe starting options:

- deduplicate only within one owner's private key domain;
- calculate deduplication identifiers as keyed hashes;
- keep those identifiers out of storage-only manifests;
- let two users store identical files independently unless they knowingly
  share one resource and key domain;
- deduplicate encrypted fragments only when they already belong to the same
  authorized object/version.

Conservation is valuable, but privacy wins when the two conflict.

## Reconciliation

When an old device returns:

1. Authenticate the identity, device, and current revocation status.
2. Exchange compact checkpoint summaries.
3. Compare Merkle subtrees to find missing event IDs.
4. Exchange and verify missing signed events.
5. Apply tombstones, device revocations, grant revocations, and key-epoch
   advances before considering payload restoration.
6. Identify valid current resource heads.
7. Compare verified fragment availability against durability policy.
8. Accept useful opaque fragments only if their commitments match a current or
   retained authorized manifest.
9. Repair missing redundancy onto currently authorized nodes.
10. Quarantine conflicts and equivocation; never silently pick by arrival
    order.
11. Issue a new signed checkpoint after reconciliation.

The returning device can restore data when it possesses the only surviving
valid ciphertext fragments. If it only possesses a version superseded by a
newer signed head, that version remains history according to retention policy
and does not overwrite the current resource.

## Authority rules

Different events require different authorities:

- resource creation/update: current owner or delegated editor;
- deletion: current owner or explicit resource policy;
- relationship grant/revocation: grant issuer and declared policy;
- device revocation: identity root or recovery-authorized rotation;
- recovery: declared threshold policy;
- storage lease: donating node plus authorized requester;
- checkpoint: the device describing its own accepted state;
- conflict resolution: resource owner or charter-defined authority.

A storage majority cannot redefine ownership. A malicious set of peers cannot
vote to restore a deleted file, re-add a revoked device, or change the owner's
keys.

## Encryption and key epochs

Each object uses a fresh random data-encryption key. The key is wrapped only to
identities/devices with content-access grants.

Membership or access changes advance the relevant key epoch:

- future versions use the new epoch;
- revoked devices do not receive new wrapped keys;
- stored ciphertext and fragments remain opaque;
- historical access depends on the declared history policy;
- old keys are deleted when retention and recovery policy allow;
- backup storage participants never hold content keys.

The ledger records key-epoch identifiers and transitions, never secret key
material.

## Durability state

Macksie reports evidence rather than promising “always backed up”:

```text
current manifest verified
5 fragments assigned across 3 failure domains
4 fragments recently proven
3 required for recovery
survives 1 current node loss
one repair queued
oldest possession proof: 18 minutes
last full restore drill: date and result
```

The owner sets:

- target and minimum redundancy;
- geographic/failure-domain preferences;
- proof interval;
- repair bandwidth;
- metered-network and battery rules;
- retention and deletion grace periods;
- local-only, Kin, Commons, and optional managed participation.

## Conflict examples

### Old file versus tombstone

Scarlett's offline device has ciphertext version 3. Maxwell's active device has
a signed tombstone deleting through version 4. Version 3 is not restored.

### Two offline edits

Two authorized devices edit the same document from version 5. Both events are
valid children of version 5. The document module merges them if its format
supports a deterministic merge; otherwise Kin shows a conflict and preserves
both until a signed resolution.

### Lost active copy

Current version 8 is missing from active nodes. An old but still authorized
device returns with fragments matching the signed version-8 manifest. Peers
verify commitments and repair redundancy. The returning device does not become
owner or learn where other fragments reside.

### Revoked device returns

A revoked device may offer opaque fragments whose commitments match valid
manifests, according to local quarantine policy, but none of its new events,
grants, checkpoints, or key requests are trusted. Safer v1 behavior is to
refuse all interaction and recover its physical storage through an explicit
owner-controlled salvage flow.

## First prototype

Build a three-peer deterministic simulator:

1. Create, compress, encrypt symbolically, and fragment one test object.
2. Replicate signed manifests and events to two peers.
3. Take one peer offline.
4. Update one resource and delete another.
5. Remove enough active fragments to degrade redundancy.
6. Return the old peer.
7. Prove the valid current resource repairs.
8. Prove the deleted resource does not resurrect.
9. Prove a revoked device cannot publish new state.
10. Produce identical accepted-event and resource-head Merkle roots on healthy
    peers.

Use generated test-only identities and synthetic content. Production
cryptography, erasure coding, and compression libraries require separate
review before integration.

## Implementation notes (v1 prototype, P7)

Status: first-prototype deterministic simulator implemented in Rust.

- Ledger core: `core/src/continuity.rs`. Signed `Event`, `ResourceManifest`,
  `Tombstone`, and `Checkpoint` records; each record derives its ID from its
  own canonical proof bytes, then signs proof-bytes-bound-to-ID, so
  verification recomputes the ID, compares, then verifies the signature.
- Deterministic conflict rules: accepted events form a set, not a chain;
  resource heads are chosen by (logical sequence desc, event ID desc), never
  by arrival order; tombstones beat any newer event at or inside the deleted
  boundary (no resurrection); re-applying already-accepted events is
  idempotent, so reconciliation can replay full history after a deletion;
  device revocation is itself a signed `Revoke` event that propagates.
- Merkle roots: `merkle_root()` over sorted items (BLAKE3 leaves, pairwise
  combining) so two peers that applied the same set in any order compute the
  same root. Checkpoints carry accepted-event, resource-head, tombstone, and
  revoked-device roots.
- Replication: `core/src/replicator.rs`. Pipeline is compress (`rle-v1`,
  bounded) -> AES-256-GCM with a fresh per-object key -> XOR 2-of-3 erasure
  code -> opaque fragments. Storage peers receive manifests and fragments
  only; the per-object key never leaves the owner. Possession is provable via
  BLAKE3 commitments that match the manifest.
- Drill: `core/src/continuity.rs::three_peer_drill()` (10 steps), run as
  `cargo test continuity` and by `core/src/bin/macksie-continuity-demo.rs`,
  which `scripts/prime-directive.sh` criterion 5 executes.
- Deliberately deferred (need reviewed production libraries): real erasure
  coding beyond 2-of-3 XOR, real compression codecs, key wrapping to
  content-access grants, disk persistence of the ledger, and the HTTP surface
  for 3 real Core processes to exchange records.
