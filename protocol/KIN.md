# Kin protocol

Status: v1 authorization candidate; persisted and wired into Core's local HTTP
routes. Cross-identity federation (a grant issued by one identity's Core being
recognized by another identity's Core) is not yet wired — `federation.rs` has
no Kin integration today.

Kin is the Macksie protocol: the common trust, authorization, event,
synchronization, and continuity fabric used by Macksie modules. A relationship
provides human context. Only a signed grant provides authority. Kin is shared
infrastructure rather than one giant feature implementation.

The first Rust candidate lives at `core/src/kin.rs` and currently implements:

- exact capability and resource matching;
- optional device scope;
- validity intervals;
- issuer-only protocol-v1 revocation;
- deterministic length-framed signature proof bytes;
- protected-account contact denial for anonymous and Troll contexts;
- a hard separation between fragment storage, content reading, and recovery.

Core must verify Ed25519 signatures before accepting an event. The pure ledger
does not and must not be exposed directly as an HTTP authorization service.

## Vocabulary

```text
relationship  mutual recognition between independently owned identities
grant         signed, narrow authority from issuer to audience
invocation    a request to exercise one grant
receipt       signed result of an invocation
revocation    signed invalidation of a grant for future authorization
capability    exact action a module understands
resource      exact object or protocol scope affected
```

## Capability registry v1

```text
com.message.send
com.message.receive
com.key.read  # read a peer's current signed key-exchange publication — scoped to the target identity; relationship-accepted peers only.
presence.read
pic.album.read
pic.album.contribute
files.resource.read
backup.fragment.store
backup.restore.assist
recovery.guardian.participate
melee.session.create
melee.session.join
melee.replay.store
melee.replay.read
melee.leaderboard.read
melee.tournament.create
melee.tournament.join
melee.tournament.result
melee.world.grant
melee.world.read
```

Unknown capabilities fail closed. A future registry can add versioned
capabilities without treating a prefix as a wildcard. Protocol v1 has no
delegation and no `*` capability.

## Grant

```text
protocol_version
grant_id
relationship_id
issuer_identity
audience_identity
capability
resource_id
audience_device_id: optional
not_before_unix
expires_at_unix: optional
constraints
issued_at_unix
signature
```

All fields except `signature` are covered by deterministic proof bytes.
Map-like fields use sorted keys. Strings are length-framed, not delimiter
joined.

### Fixed grant vector v1

Implementations must reproduce this byte sequence before signature
verification. Each field is framed by a four-byte big-endian length; the
domain separator `MACKSIE-KIN-GRANT` itself is not framed.

```text
protocol_version: 1
grant_id: grant-pic.album.read
relationship_id: relationship-maxwell-scarlett
issuer_identity: maxwell.macksie.com
audience_identity: scarlett.macksie.com
capability: pic.album.read
resource_id: resource-family-album
audience_device_id: scarlett-phone
not_before_unix: 100
expires_at_unix: 1000
issued_at_unix: 100
constraints: {}
```

```text
4d41434b5349452d4b494e2d4752414e540000000101
000000146772616e742d7069632e616c62756d2e72656164
0000001d72656c6174696f6e736869702d6d617877656c6c2d736361726c657474
000000136d617877656c6c2e6d61636b7369652e636f6d
00000014736361726c6574742e6d61636b7369652e636f6d
0000000e7069632e616c62756d2e72656164
000000157265736f757263652d66616d696c792d616c62756d
0000000e736361726c6574742d70686f6e65
000000080000000000000064
0000000800000000000003e8
000000080000000000000064
0000000400000000
```

Whitespace and line breaks in the display above are not part of the vector.

## Revocation

```text
protocol_version
revocation_id
grant_id
revoked_by_identity
revoked_at_unix
signature
```

Only the issuer may revoke in v1. Delegated revocation requires a separately
specified proof chain. Revocation limits future authorization and cannot undo
an irreversible action or erase content already decrypted.

### Fixed revocation vector v1

```text
protocol_version: 1
revocation_id: revoke-family-album
grant_id: grant-pic.album.read
revoked_by_identity: maxwell.macksie.com
revoked_at_unix: 300
```

```text
4d41434b5349452d4b494e2d5245564f4b45
0000000101
000000137265766f6b652d66616d696c792d616c62756d
000000146772616e742d7069632e616c62756d2e72656164
000000136d617877656c6c2e6d61636b7369652e636f6d
00000008000000000000012c
```

The domain separator is `MACKSIE-KIN-REVOKE`; whitespace and line breaks in
the display are not part of the vector.

Offline peers may temporarily lack a revocation. Modules must show pending
revocation state, use short grants for high-risk capabilities, and advance
content-key epochs when access changes.

## Authorization

A request is allowed only when one accepted, signature-verified grant matches:

```text
audience identity
capability
resource ID
device ID when scoped
current validity interval
not revoked
module-understood constraints
```

Every check is conjunctive. A storage grant never implies file reading. Album
reading never implies contribution. Family membership never implies recovery.
Protocol v1 has no constraint evaluator: a grant containing any constraint
therefore fails closed during authorization. A future evaluator must define
each accepted key and value before such a grant can confer authority; unknown
keys must continue to fail closed.

Revocation IDs are replay-protected and a revocation timestamp cannot predate
the grant it invalidates. Once a valid revocation is learned, the grant remains
revoked even when a requester supplies an earlier operation timestamp; callers
must not regain authority by backdating an invocation.

## Protected accounts

Protected-account contact policy runs before module authorization:

- anonymous contexts are denied;
- Troll contexts are denied;
- named identities still require an approved relationship and exact grant;
- a group must satisfy its protected-contact policy for every participant;
- the protected status and private Kin graph are not published.

## Influences and boundaries

[UCAN](https://ucan.xyz/specification/) demonstrates offline-verifiable,
user-originated capability authorization. Its
[delegation format](https://ucan.xyz/delegation/) separates authority from
key transfer and binds issuer, audience, subject, command, constraints, and
validity. Its [revocation specification](https://ucan.xyz/revocation/)
explicitly notes that revocation limits future misuse but cannot undo
irreversible mutations.

Kin adopts those principles but not UCAN's full policy language, DIDs, CBOR
envelope, delegation chain, or wire compatibility in v1. Macksie should not
claim UCAN compatibility without interoperability tests and a reviewed
dependency.

[MLS Architecture](https://datatracker.ietf.org/doc/html/rfc9750) keeps
application authorization outside group key agreement. Future Com/Pic
encryption can use MLS while Kin remains responsible for who is allowed to
perform membership and resource operations.

## Integration sequence

1. Review `core/src/kin.rs` proof encoding and publish fixed vectors.
2. Add Ed25519 verification using Core's trusted identity/device keys.
3. Store append-only grants and revocations in owner-private state.
4. Add replay, freshness, and duplicate-event handling.
5. Expose a local-only inspection surface.
6. Add signed LAN invocation requests from paired devices.
7. Synchronize Kin events between same-identity devices.
8. Federate relationship proposals and grants between Maxwell and Scarlett.
9. Gate one private test album through `pic.album.read`. The first in-Core
   boundary is implemented in `core/src/pic.rs`: even album metadata requires
   an exact verified grant for `pic.album/{album_id}` and the requesting
   device.
10. Exercise offline revocation and verify future access denial on both nodes.

Do not add recovery, delegation, wildcard capabilities, public relationship
discovery, or storage placement until this sequence passes.
