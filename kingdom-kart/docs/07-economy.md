# Doctrine 7 — Lightning is the game economy, not a fake currency

No Kingdom Coins. No Royal Kart Gems. No $19.99 packages of 2,300
shiny things. Lightning is the economy.

## Payment types

| Type | Direction | Example |
|------|-----------|---------|
| Tips | Player → Creator | Tipping a musician whose track plays on city radio |
| Entry fees | Player → Race organizer | Paying to enter a tournament at Royal Circuit |
| Creator sales | Player → Creator | Buying a vehicle skin from Faire Market |
| Server rent | Operator → Hosting | An operator paying their cloud bill (out-of-band) |
| Musician payouts | Server → Musician | Streaming royalties from Harp plays in a district |
| Race prizes | Organizer → Winner | A Guild-funded prize pool for a championship |
| Guild sponsorship | Member → Guild | Recurring contributions to a Guild's treasury |
| Commissions | Player → Creator | Paying for a custom track or vehicle design |
| District decoration | Operator → Creator | A district operator purchasing public art |
| Patronage | Player → Creator | Recurring support through Patronage Ward |

All payments are Lightning. All are non-custodial. Macksie never
holds funds — it carries the invoice and the signed ownership
transfer.

## Lightning invoice → Kin ownership transfer

The flow for a purchase (e.g., buying a vehicle skin):

```
Player A                      Faire              Player B (creator)
   │                            │                        │
   │── "buy obj-7a3f" ─────────▶│                        │
   │                            │── fetch object record ─▶│
   │                            │◀─ price: 5000 sats ────│
   │                            │                        │
   │◀─ Lightning invoice ───────│                        │
   │    (5000 sats, memo:       │                        │
   │     "kk/purchase/obj-7a3f")│                        │
   │                            │                        │
   │── pay invoice ──────────────────────────────────────▶│
   │                            │                        │
   │                            │◀─ payment confirmed ───│
   │                            │                        │
   │                            │── transfer event ──────▶│
   │                            │   (signed by B)        │
   │◀── transfer accept ────────│                        │
   │    (signed by A)           │                        │
   │                            │                        │
   │                            │── record in Chronicle ──│
```

The Lightning invoice carries a structured memo:

```json
{
  "type": "kk/purchase",
  "object_id": "obj-7a3f...",
  "from": "maxwell@macksie.com",
  "to": "forge-builder@macksie.com",
  "amount_sats": 5000
}
```

The transfer is not valid until both the payment is confirmed and
both parties have signed. If the payment fails or times out, no
transfer occurs.

## Automatic revenue splits

Creators define splits at publication time:

```json
{
  "type": "kk/revenue-split",
  "object_id": "obj-7a3f...",
  "splits": [
    { "identity": "forge-builder@macksie.com", "share": 7000 },
    { "identity": "texture-artist@macksie.com", "share": 2000 },
    { "identity": "guild-tools@macksie.com", "share": 1000 }
  ],
  "sig": "ed25519-by-creator"
}
```

Shares are in basis points (10000 = 100%). When a payment arrives,
the Treasury Ward splits it according to the signed split record.
Each recipient receives their share as a separate Lightning payment.

Splits are immutable once signed. To change splits, the creator
publishes a new split record for future sales. Past sales are not
retroactively re-split.

## Family controls via Treasury permissions

Sanctuary (the family controls Ward) can set Treasury permissions
for protected-child identities:

- **Spending limit.** Maximum sats per transaction or per day.
- **Approved sellers.** The child can only purchase from identities
  the parent has approved.
- **No purchasing.** Treasury permission `spend:denied` blocks all
  outgoing payments. The child can still receive gifts.
- **Approval required.** Purchases above a threshold require a
  co-signature from the parent's Keep.

These controls are enforced by the child's own Keep, not by the
game server. The server sees only "payment approved" or "payment
denied" — it does not see the reason.

## What money cannot buy

- **Competitive advantage.** No purchasable vehicle stat boost, no
  faster engine, no better tires for sale. Cosmetic differences
  only. Achievement comes from skill and time.
- **Access to private servers.** A Private Kingdom server chooses
  who enters. Money does not override the operator's decision.
- **Identity.** You cannot buy another player's identity, reputation,
  or relationships.
- **Revocation immunity.** Paying for an object does not protect it
  from revocation if the content is fraudulent.
- **Server operator authority.** You cannot buy moderation power on
  someone else's server.
- **Protected-child status bypass.** No amount of money removes
  family controls. The parent's Keep enforces them locally.

## Achievement points (separate from money)

Achievement points are non-transferable, non-purchasable markers of
accomplishment:

- First race completed.
- 100 races won.
- Track creator with 50 hosted tracks.
- Guild founder.

They appear on the player's Portrait. They cannot be bought, sold,
traded, or transferred. They are not Lightning. They are not money.

## Lightning integration requirements

The Treasury Ward must:

- Generate BOLT-11 Lightning invoices with structured memos.
- Listen for payment confirmations from the player's Lightning node.
- Map payment confirmations to Kin ownership transfer events.
- Handle payment timeouts (invoice expires before payment arrives).
- Handle partial payments (reject and refund if possible).
- Store transaction records in Chronicle for dispute resolution.

The game server never holds funds. It observes payment events and
triggers ownership transfers. The Lightning node (running on the
player's Keep or a delegated node) handles all money movement.

## Open questions

- Whether the Treasury split should happen on-chain (multiple
  invoices) or off-chain (single payment, internal accounting,
  batched payouts).
- Whether servers should be allowed to charge a connection fee
  (small Lightning payment to enter a district) or whether all
  access must be free.
- Whether race entry fees should be held in escrow by the server
  or by a neutral third-party Kin identity until results are signed.
