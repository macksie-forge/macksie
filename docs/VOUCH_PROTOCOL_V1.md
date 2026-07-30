# The Vouch Protocol: Web-of-Trust Admission and Node Capacity (V1)

Macksie has no central account authority, no email/phone verification service,
and no company deciding who is real. Trust has to come from people who already
trust each other. The Vouch Protocol is that mechanism: a signed, revocable
attestation that one Macksie identity extends real-world trust to another.

> No cloud storage. Macksie users are the cloud storage. You only need a
> couple of trusted people, and the network stays alive through them.

Vouch is distinct from [Pairing](pairing-v1.md). Pairing connects a *new
device* to a person's *own existing identity* (same person, same key
authority). Vouch connects *two different identities* — Maxwell vouching for
Scarlett, or for a friend's node — and is the primitive that lets Macksie's
network grow without a central gatekeeper while still resisting Sybil attacks
and fake nodes.

## What a Vouch is

A Vouch is a signed event, following Core's existing signed-event shape:

- voucher identity ID and signature
- vouched identity ID (or a pseudonymous Troll ID — see below)
- scope: what the vouch is claimed to support (general standing, Kinship
  guardian eligibility, Commons participation, room-level trust), since a
  single vouch should not silently unlock every privilege in the system
- issued time, optional expiry, and revocation status
- optional note (private between the two parties; never required to be
  public)

Vouches are directional and accumulate into a web of trust, not a flat count.
A new identity vouched for only by other brand-new, unvouched identities
should count for far less than one vouch from a long-standing, well-connected
identity. The exact scoring is an implementation detail to tune later; the
principle is fixed now: **trust weight comes from the graph, not from raw
vouch counts**, so a ring of fake accounts vouching for each other cannot
manufacture standing.

Revocation matters as much as issuance. A voucher can withdraw a vouch at any
time; the event is signed and timestamped so downstream trust decisions can
recompute without asking the voucher to explain why.

## Where Vouch plugs into existing doctrine

Vouch is not a new parallel trust system — it is the missing admission control
for mechanisms Macksie already describes:

- **Kinship recovery guardians.** A guardian holds real recovery authority
  over someone's identity. Naming a guardian who is effectively a stranger
  defeats the point. Guardian nomination should require (or at minimum
  strongly prefer) an existing vouch relationship between the account owner
  and the guardian.
- **The Commons storage donors.** Commons already protects file contents from
  donor nodes through local encryption and erasure coding, so a donor never
  needs to be trusted with plaintext. What it does not yet have is Sybil
  resistance: nothing currently stops one attacker from registering thousands
  of fake donor nodes to either capture enough fragments to reconstruct data
  or simply waste real donors' quota. Requiring at least one vouch to join a
  Commons pool raises the cost of that attack without any central
  registration.
- **Troll Room graduated trust.** `docs/MODERATION_GOVERNANCE_V1.md` already
  calls for new Trolls to speak under conservative limits before earning
  governance weight. Vouch formalizes the fast path: an established room
  member can vouch for a pseudonymous Troll ID directly — never for the named
  account behind it — accelerating graduated trust without ever breaking Troll
  anonymity.
- **New node onboarding**, including the concrete case below. The trivial,
  default case is an account owner vouching for their own additional device or
  node — no cross-person trust decision needed. Vouching for someone else's
  separate identity (a friend's node, a family member's node) is what extends
  the trust graph outward.

This also gives `docs/MODERATION_GOVERNANCE_V1.md`'s anti-Sybil section a
concrete mechanism to point at instead of an open "proof-of-personhood
experiments" placeholder.

## Node capacity manifests: honest, constrained nodes

Not every node is a phone or a desktop with plenty of storage and bandwidth.
The concrete first case: an Android TV box with a large USB stick attached,
sitting on a home network, acting as a Macksie node that helps keep a family's
data alive without being a full personal device for anyone.

Every node — full or constrained — publishes a signed **capacity manifest**,
extending the disk/bandwidth/battery/metered-network/idle-time limits The
Commons already defines for storage donors to *all* sync behavior, not just
Commons fragments:

- declared storage quota (e.g. "up to 500 GB on this USB stick")
- bandwidth budget (e.g. "Wi-Fi only, cap at N GB/month")
- role class: full Macksie OS node, ordinary Companion, or the new
  **Relay/Backup node** — a minimal-mode Core that accepts encrypted,
  erasure-coded fragments up to its declared quota and serves Beacon/discovery
  duties, without running the full social/profile experience

Sync must respect the declared budget: prefer small critical data (identity,
messages, recovery metadata) over bulk media on constrained links, defer large
transfers to Wi-Fi or off-peak windows, and never silently consume a metered
connection's allowance. A constrained node's honest promise is "I will keep
what fits, when I can afford to," not "I will mirror everything, always."

Family members can share storage this way by default once vouched into each
other's trust graph; close friends can offer a smaller, explicitly bounded
slice of storage the same way. Both are the same mechanism at different trust
and quota levels — there is no separate "friend tier" product, just a smaller
declared quota and possibly a narrower vouch scope.

## First proof

The first real proof of this protocol should be small and concrete, not a
general-purpose trust engine:

1. Maxwell's desktop and Maxwell's Android TV box (Android + external USB
   storage) both run Macksie nodes under the same identity — this needs no
   vouch, only Pairing, and is the reference case for the Relay/Backup role
   class and capacity manifest.
2. Maxwell vouches for one other real identity (for example Scarlett's).
   That vouch is sufficient to let a node under her identity join a small
   Commons pool with a small declared quota.
3. Demonstrate erasure-coded backup of one real object across at least one
   node per identity, removal of one copy, and recovery from the rest —
   the existing Commons proof plan in `docs/MACKSIE_CONTEXT.md`, now gated by
   a real vouch instead of an open trust assumption.
4. Demonstrate that revoking the vouch stops future admission without
   retroactively deleting data the revoked party already legitimately holds
   fragments of — revocation controls future trust, not a remote wipe.

Do not build the full weighted trust-graph scoring, guardian enforcement, or
cross-room vouch portability in this first proof. Land the signed vouch event,
the capacity manifest, and the two concrete node roles (Relay/Backup and full
node) first, exactly as Macksie's other subsystems have shipped a small
vertical slice before generalizing.
