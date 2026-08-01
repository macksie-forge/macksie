# Macksie core-app exploration

Status: design candidates for review
Date: 2026-07-29

## Product test

A core app belongs in Macksie when it strengthens a person's owned internet
without making Core a monolith. Core should provide identity, permissions,
portable signed events, synchronization, discovery, and health. A module
should provide the heavier product behavior behind a narrow adapter.

Every candidate below must pass four tests:

1. It remains useful on one device and improves when trusted peers appear.
2. Its canonical data can be exported and moved.
3. It declares what leaves the device and why.
4. It can disappear without breaking identity, communication, or recovery.

## 1. The Round Table

The Round Table is the human-readable governance surface over Macksie's signed
proposal and voting events. It is not a global government. Each family,
project, room, service, or shared resource is its own jurisdiction.

First proof:

- create a proposal with an explicit charter version;
- declare eligibility, duration, quorum, threshold, privacy, method,
  delegation, tie behavior, edit policy, and enactment time;
- cast one authenticated vote per eligible identity;
- publish a signed result;
- append enactment or appeal events without rewriting history.

Useful integrations:

- Friends: accept a trusted-contact relationship or family policy;
- Pic: approve a shared family album policy without voting on an individual's
  private media;
- The Commons: accept a storage lease or change a shared quota;
- Software: approve a module or permission increase;
- Troll Room: elect and recall room officers and hear moderation appeals;
- External tools may assist only through explicit, revocable client capabilities.

Hard boundary: voting controls shared authority. It cannot disclose private
data, weaken cryptographic ownership, force a personal relationship, override
a block, expose a protected child, or remove the network safety floor.

## 2. Kin

Kin is the private family-and-trusted-relationships app. It should make the
Maxwell-and-Scarlett network convincing before Macksie attempts broad social
discovery.

First proof:

- explicit parent, child, family, friend, and trusted-contact relationships;
- separate permissions for messaging, presence, albums, backup, and recovery;
- child accounts reject anonymous contact by default;
- every grant has an understandable scope and can be revoked;
- removal propagates as a signed revocation event, including offline peers
  when they reconnect.

Governance belongs only in shared household policy: for example, which family
node may hold an encrypted backup. It must not turn parenting or personal
relationships into popularity contests.

## 3. Pic

Pic is an original-quality local photo library with deliberate sharing.
Metadata removal and audience selection happen before publication.

First proof:

- camera backup to an owned Core;
- private-by-default albums;
- per-album grants to trusted identities;
- resumable transfer with integrity hashes;
- visible local, peer, and off-site-copy state;
- revoke future access and clearly explain that already downloaded copies
  cannot be remotely erased.

Pic stores media outside Core. Core stores content identifiers, grants,
revocations, sync state, and notifications.

## 4. Relay

Relay is the offline-first outbox shared by Com, Pic, Files, and notifications.
It chooses direct LAN, paired hotspot, an authorized store-and-forward peer,
or Directory rendezvous without confusing discovery with trust.

First proof:

- signed, expiring delivery envelopes;
- recipient and content-type capability checks;
- bounded retries with visible states;
- duplicate suppression;
- revocation and expiry handling;
- no claim of delivery until a recipient-controlled node acknowledges it.

The user-facing states should be plain: `on this device`, `waiting for peer`,
`handed to trusted relay`, `received`, and `expired`.

## 5. Commons Steward

Commons Steward is the local control panel for voluntary resource sharing.
It never enables storage or compute without the node owner's explicit limits.

First proof:

- exact disk, bandwidth, power, network, and schedule limits;
- opaque encrypted fragments that are never executed;
- signed leases and possession challenges;
- redundancy and failure-domain display;
- instant pause and revocation;
- recovery drill after one fragment holder disappears.

Round Table votes can govern a shared pool, but each node owner always retains
the right to refuse hosting and lower or remove their contribution.

## 6. Workshop

Workshop is the module and automation surface. Modules declare permissions,
events consumed, APIs provided, storage location, network destinations, and
resource budgets. An external tool can assist installation only within the
authority Maxwell grants.

First proof:

- signed module manifest;
- local permission review;
- health and progress events;
- bounded start, stop, timeout, and cancellation;
- data-export and uninstall hooks;
- no access to identity roots, private media, or unrelated module data by
  default.

This is the right home for IPTV, Forgejo, media servers, experimental models,
and other adapters. Their heavy runtimes attach to Macksie; they do not become
the trusted Core.

## Shared protocol spine

The smallest useful common event envelope should eventually include:

```text
protocol version
event ID and event type
issuer identity and device
jurisdiction or resource scope
creation and expiry time
previous-event or causal references
payload hash
signature
```

Service-specific payloads remain versioned modules. Core validates envelopes,
permissions, replay rules, and signatures; it does not interpret every product
feature.

Voting should use the same spine through distinct event types:

```text
proposal -> ballot definition -> eligibility proof -> vote or commitment
         -> signed result -> enactment / appeal / correction
```

Secret voting must not be represented by merely hashing a choice. A choice
hash is guessable when the option set is small and does not provide ballot
secrecy. Before advertising secret ballots, define encrypted commitments,
unlinkable eligibility, a reveal/tally protocol, failure handling, and an
audit story that does not publish individual choices.

## Recommended build order

1. Finish the public signed yes/no ballot as a narrow Core primitive.
2. Add a small Round Table UI and exportable event stream.
3. Use it for one harmless local decision between Maxwell's trusted devices.
4. Add peer verification and synchronization without accepting duplicate
   identity votes.
5. Build Kin relationship grants and use them for one private Pic album shared
   between Maxwell and Scarlett.
6. Only then prototype a room-scoped Troll identity and secret ballot.

The next milestone should remain deliberately small: one public ballot, two
independently owned eligible identities, offline casting, later synchronization,
deterministic tallying, and signatures verified on both nodes.
