# Harp + Treasury v1 — value-carrying content and non-custodial payment rail

Status: design only, nothing implemented yet.
Date: 2026-07-30 (night session).

Not covered by tonight's other new docs (CORE_APPS_EXPLORATION.md, VOTING_PROTOCOL_V1.md,
MODERATION_GOVERNANCE_V1.md all focus on governance/social/files). This fills the
monetization gap: Harp (audio: music/podcasts/radio) and Treasury (the one shared
Lightning payment layer other modules route through) from Maxwell's full module vision.

## Why these two together

Every other payment idea in the vision (Harp streaming sats, Patronage bounties, Faire
purchases, a public Portrait photo's tip jar) reduces to the same primitive: a piece of
signed content carries a **value block** naming who gets paid and in what split, and a
**value event** (a tip, a stream-sat trickle, a purchase) references that block and moves
through one payment rail — Treasury — instead of five modules each inventing their own.
Build the primitive once.

## Value block (attached to any content object)

```text
protocol version
content_id (the thing being valued — a Harp track, a public Vault/Portrait file, a Faire listing)
creator_identity
collaborators: [{identity, split_percent}]   // must sum to <=100 with creator taking remainder
suggested_amount_msat (optional — a per-stream-minute or per-view default)
created_at_unix
signature   // signed by creator_identity's device key, so a value block can't be forged
            // or silently rewritten by whoever re-shares the content
```

Cross-module rule already established in [[project-macksie-vision]]: "content carries its
creator wherever it's referenced." A value block is how that's literally implemented —
it's part of the signed content object, not a side table a re-sharer could edit.

**Open question, not decided:** when content is re-shared (a Harp track featured on
someone's Manor, a Portrait photo reposted), does the curator get a cut, or does 100% of
any resulting tip still go to the original value block's split? Leaning toward "original
split only, unless the curator's own explicit value block is separately attached" —
keeps forged/rewritten splits impossible, at the cost of curators not being paid for
discovery. Worth a Round Table ballot once Treasury exists (nice bootstrap case for the
now-real governance.rs primitive: "should re-sharing split payment with curators?").

## Value event (a tip or streaming-sats payment)

```text
protocol version
event_id
content_id (references a value block)
payer_identity
amount_msat
rail: "lightning"          // v1 supports exactly one rail; do not generalize early
payment_hash              // Lightning preimage/hash proving payment happened
occurred_at_unix
signature
```

Treasury's job is narrow: verify the value block's split arithmetic, verify the
Lightning payment proof, split `amount_msat` across `collaborators` + creator, and
append an immutable value-event record. **Treasury never custodies funds** — it's a
routing/accounting ledger over payments that settle directly wallet-to-wallet via
Lightning (matches the existing non-custodial framing in [[project-macksie-vision]]'s
business model section). No new custody cryptography, ever — reuse LNbits +
Podcasting 2.0 Value4Value conventions, already the plan per that memory.

## Harp-specific layer (thin, on top of the shared value primitive)

- A track/episode/station is a signed content object (title, audio ref, duration,
  value block).
- "Radio" = a channel that's just always-on: a queue of tracks with one persistent
  value block per queue owner, no per-track selection needed by the listener.
- Streaming sats = many small value events auto-generated at a listener-controlled
  rate (e.g. every 60s of playback), not one event per track — this is the
  Value4Value pattern, not a per-purchase model.
- Harp does not implement payments itself — it only produces value events at the
  listener's chosen rate and hands them to Treasury.

## What NOT to build yet (deliberately out of scope for v1)

- Any actual Bitcoin/Lightning wallet code — per [[project-macksie-vision]]'s explicit
  rule, Bitcoin keys are wholly separate from Macksie identity and online AI, and
  mainnet features need review. This doc only defines the *data model* value events
  reference; wiring a real LNbits node is a distinct, later, security-reviewed task.
- Re-share payment splitting (open question above).
- Faire/Patronage-specific UI — they're future consumers of the same value
  block/event primitive, not designed here.

## Recommended build order

1. `core/src/value.rs`: signed `ValueBlock` + `ValueEvent` structs, split-arithmetic
   validation, tests — pure data model, no payment rail, same style as
   `compute.rs`/`governance.rs` (deny-by-default, signed proofs, tests first).
2. A stub Treasury that accepts a value event with a **fake** payment proof (clearly
   labeled test-only) so Harp/Portrait tip UI can be built and demoed before a real
   Lightning node is wired in.
3. Real LNbits integration behind a flag, signet only, reviewed before mainnet —
   matches the existing Bitcoin/Kinship recovery caution already in the vision.
