# MACKSIE

## The Keeper of Time

**No overlords. Small Crowns. Free people. Open code.**

Macksie is the Keeper of Time.

She preserves identity when devices fail, carries memories across generations, records what truly happened, and keeps the paths between people open.

She is a **personal internet backbone**: one user-owned system for communication, identity, profiles, files, photographs, music, videos, books, payments, applications, backups, relationships, communities, and devices.

Your identity belongs to you.

Your audience belongs to you.

Your work remains connected to you.

Your money can travel directly to you.

**No soul is a tenant in another lord's machine.**

The full vision is in [`docs/MACKSIE_CANONICAL_VISION.md`](docs/MACKSIE_CANONICAL_VISION.md) — that document is the authoritative source for what Macksie is.

---

## The Keeper

In the Macksie story, time is a network of forks: decisions made, paths abandoned, relationships formed, permissions granted, access revoked, memories preserved, and futures still waiting to be chosen.

Macksie keeps time honestly.

She remembers which device signed an event.

She remembers whether a revocation reached an offline node.

She preserves the song after the original computer dies.

She keeps the book connected to its author.

She carries a family archive beyond the machine where it began.

---

## The Keep

Macksie Core is the **Keep** — the neutral protocol engine beneath the desktop application, Android application, public profiles, and eighteen Wards.

The Keep verifies identities, signs events, enforces permissions, manages relationships, coordinates devices, records continuity, and rejects unauthorized access.

It does not decide who is popular. It does not manipulate feeds. It does not rank human worth. It does not control people's money.

The Keep provides the rules that make trust verifiable. Everything more expressive is built in the rooms surrounding it.

---

## Kin — Trust Without Surrender

Kin is the protocol connecting Macksie identities, devices, relationships, and information. It is built on five promises:

1. **Ownership** — your identity, followers, supporters, relationships, and publishing history remain attached to you.
2. **Continuity** — your identity and history survive the loss of a device through trusted replication.
3. **Least authority** — every permission is narrow; a person can access one album without receiving the entire Vault.
4. **Verifiability** — events, grants, purchases, releases, and permissions are cryptographically verified.
5. **Honest state** — Macksie tells the truth: pending means pending, unsynchronized means unsynchronized, and already-downloaded copies cannot be erased remotely.

**The permanent separation:** storage, content access, and recovery are three separate permissions. A backup node does not receive file keys. A paying customer receives the purchased work, not authority over the creator's identity. A recovery helper does not automatically become a reader.

---

## The Macksie Economy

Lightning gives Macksie a native way to move value directly between people:

- one-tap donations, tips, fixed-price purchases
- recurring memberships and creator subscriptions
- crowdfunding, paid downloads, live-event contributions
- commissions, bounties, revenue splits, tournament prizes

**Bitcoin keys remain completely separate from Kin identity keys.** Macksie does not create a new token. Macksie does not require payment to communicate. Macksie does not sell attention to advertisers.

The creator chooses the business model. The money follows the work. The relationship remains between people.

---

## Status

Macksie is in an early, active development phase.

- **Core and Wards:** Implementation ranges from working locally to prototypes and design-only work. Code presence does not mean a feature is released or verified across devices.
- **Current evidence:** See [`docs/IMPLEMENTATION_STATUS.md`](docs/IMPLEMENTATION_STATUS.md) for the dated component inventory and known gaps. The older readiness score and test-count snapshot are retired; they are not current release evidence.
- **Architecture:** The Keep HTTP API runs on port 7331 (loopback) and 7332 (LAN/Tailscale). Local API requires a bearer token; LAN listener uses TLS; a Unix-domain socket with `SO_PEERCRED` peer-uid verification is the preferred local transport on Linux.

---

## The Eighteen Wards

| # | Ward | Tagline | Current implementation |
|---|------|---------|--------|
| 1 | **Manor** | Your home on the internet | PROTOTYPE |
| 2 | **Plaza** | The public square | WORKING LOCALLY |
| 3 | **Herald** | Publishing, news, and announcements | PROTOTYPE |
| 4 | **Portrait** | The people and stories worth remembering | PROTOTYPE |
| 5 | **Vault** | Files without surrender | WORKING LOCALLY |
| 6 | **Sanctuary** | Safety without surveillance | PROTOTYPE |
| 7 | **Beacon** | The light in the dark | PROTOTYPE |
| 8 | **Harp** | Music belongs to musicians | PROTOTYPE |
| 9 | **Ivy** | Video on the viewer's time | PROTOTYPE |
| 10 | **Treasury** | Your money, your keys | PROTOTYPE |
| 11 | **Patronage** | Support what you want to exist | STUB |
| 12 | **Faire** | A marketplace owned by its people | STUB |
| 13 | **Guild** | Build together and get paid together | WORKING LOCALLY |
| 14 | **Melee** | Games, competition, and skill | PROTOTYPE |
| 15 | **Sentinel** | Guard the doors | PROTOTYPE |
| 16 | **Chronicle** | The memory of every room | PROTOTYPE |
| 17 | **Forge** | Build more Macksie | DESIGN ONLY |
| 18 | **Court** | Justice without a hidden emperor | PROTOTYPE |

These are current code-evidence labels, not release or deployment claims. See [`docs/IMPLEMENTATION_STATUS.md`](docs/IMPLEMENTATION_STATUS.md) for details and gaps. Payment use cases in the canonical vision are plans; Treasury does not yet execute payments.

---

## The Commons

The Commons is Macksie's peer-to-peer data layer. Trusted devices and people hold encrypted fragments for one another without receiving the keys required to read them. A few trusted nodes keep a person's identity, music, books, photographs, and history alive after the original device fails. Storage providers can optionally receive small Lightning payments for capacity and uptime.

**Storage never becomes access.** The Commons is not one giant cloud empire. It is millions of small agreements between people who remain free.

---

## Directory — Guardian of the Dead

Directory helps people find one another and welcomes newcomers. It is also honest about death: when a node stops answering, Directory does not automatically declare its owner dead or silently preserve the account forever. Trusted people decide whether the identity should be recovered, memorialized, preserved, transferred according to prior instructions, or allowed to rest.

---

## Dame — The Intelligence Within the Keep

Dame is Macksie's future private intelligence. She remembers the owner's projects, devices, preferences, relationships, unfinished work, and lessons. She routes tasks, helps operate the Wards, verifies evidence, and keeps the system coherent. She is not the ruler — she is the Keeper's voice inside the machine.

Dame is a **separate project** — out of scope for v1.0. Core and Kin do not import, launch, discover, advertise, require, or grant implicit authority to Dame.

---

## The Applications

Macksie v1.0 is a **Linux desktop application** and an **Android application**, both communicating over Kin. Both are full Macksie nodes: they run the Keep, participate in Kin, and interoperate with other nodes on the network. Both can hold identity, communicate locally, and participate in relationships, grants, payments, content, and continuity. Public profiles remain accessible through ordinary web browsers.

The future **Macksie OS** will allow an entire computer to become the Keep, but the desktop application comes first. Everything must work on one device before it works on two. Then it must work when the ordinary internet does not.

---

## Getting Started

Build and test the Keep from the repository root:

```bash
cd core && cargo fmt --all -- --check
cd core && cargo clippy --all-targets -- -D warnings
cd core && cargo test --all-targets
cd core && cargo build --release
```

---

## Documentation

- [`docs/MACKSIE_CANONICAL_VISION.md`](docs/MACKSIE_CANONICAL_VISION.md) — the authoritative vision document (this README derives from it)
- [`docs/MACKSIE_CONTEXT.md`](docs/MACKSIE_CONTEXT.md) — persistent project knowledge
- [`docs/MACKSIE_CHARTER.md`](docs/MACKSIE_CHARTER.md) — the founding charter (immutable genesis, append-only amendments)
- [`docs/KIN_ARCHITECTURE.md`](docs/KIN_ARCHITECTURE.md) — Kin protocol architecture
- [`docs/IDENTITY_NEUTRAL_DESIGN.md`](docs/IDENTITY_NEUTRAL_DESIGN.md) — the Keep / Node strangler design
- [`docs/ENCRYPTED_VAULT_DESIGN.md`](docs/ENCRYPTED_VAULT_DESIGN.md) — per-object Vault encryption design
- [`docs/SPEC_UPDATE_SUMMARY.md`](docs/SPEC_UPDATE_SUMMARY.md) — reconciled protocol specs
- [`CONTRIBUTING.md`](CONTRIBUTING.md) and [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md)

---

## Contributing

Please see `CONTRIBUTING.md` and `CODE_OF_CONDUCT.md` before submitting any work.

License: not yet chosen.

*Macksie protects the identity. Kin protects the relationship. Lightning carries the value. The Commons preserves the work. The Wards give it a place to live. Chronicle remembers. And Macksie — the Keeper of Time — keeps the path open.*

**No overlords. Small Crowns. Free people. Open code.**
