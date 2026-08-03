# Creator Splits

> Multiple-recipient payment splits for collaborative creative work.

**Status: PROTOTYPE** — `ValueBlock` in `core/src/value.rs` implements the
split arithmetic and signed manifest (up to 16 collaborators, validated
percentages, Ed25519 signatures). No Treasury adapter exists to actually
route payments to collaborators.

---

## 1. Existing Primitive

The `ValueBlock` type already supports the core split mechanism:

```rust
// core/src/value.rs — current implementation
pub struct Collaborator {
    pub identity: String,
    pub split_percent: f64,
}

pub struct ValueBlock {
    pub creator_identity: String,
    pub collaborators: Vec<Collaborator>,  // up to 16
    pub suggested_amount_msat: Option<u64>,
    pub signature: String,                 // Ed25519
    // ...
}
```

**Validated at signing time:**
- Collaborator percentages must sum to ≤ 100%
- No duplicate collaborators
- Creator cannot appear in the collaborator list
- Each percentage must be between 0 and 100
- Maximum 16 collaborators

**The creator's implicit share is the remainder.** If collaborators receive
30% total, the creator receives 70%. This is computed, not declared — so
the manifest can never claim to pay out more than the payment it describes.

**Split distribution** uses floor division with the remainder (including
the creator's implicit share) going to the creator, so parts always sum
exactly to the whole amount.

---

## 2. Split Manifest

A complete split manifest (as expressed through `ValueBlock` plus future
Treasury metadata) declares:

| Field | Source | Purpose |
|-------|--------|---------|
| `recipient identity` | `Collaborator.identity` | Kin identity of each recipient |
| `percentage allocation` | `Collaborator.split_percent` | Share of each payment |
| `role` | Future extension | Creator-defined role label (songwriter, performer, etc.) |
| `effective time range` | Future extension | When this split applies |
| `creator authorization` | `ValueBlock.signature` | Ed25519 signature proving creator approved |

---

## 3. Immutability After Publication

Once a `ValueBlock` is signed and published:

- **Splits must not silently change.** The signed manifest is a commitment.
- A buyer who paid under one split manifest must not have their payment
  retroactively redirected.

**Revised splits require:**
1. A new `ValueBlock` with a new `block_id` and incremented version
2. Creator authorization (new Ed25519 signature)
3. A clear effective date (payments before this date use the old manifest)
4. A Chronicle event recording the revision
5. Protection for already-issued entitlements (they reference the original
   `block_id` and are not affected by the revision)

---

## 4. Macksie Fees

If Macksie charges any fee (e.g. a marketplace fee through Faire), the fee
must be:

- **Explicit** — stated before payment, not deducted silently
- **Separate** — listed as a distinct line item, not hidden in the split
- **Optional** — self-hosted nodes pay no fees

The `ValueBlock.split()` method distributes the whole amount. Any fee must
be deducted before the split calculation, not after, so the creator sees
exactly what each participant receives.

---

## 5. Routing

**Prefer direct routing to recipients.** When a buyer pays 100,000 msat for
a track with a 70/30 split:

- 30,000 msat is routed directly to the collaborator's Lightning node
- 70,000 msat (plus any rounding remainder) goes to the creator

Macksie should **never hold customer funds** in a central wallet. Each
recipient's share is sent directly from the buyer's payment to the
recipient's node or wallet.

If direct routing is not possible (e.g. a collaborator's node is offline),
the Treasury adapter must:
1. Queue the payment with a timeout
2. Notify the creator that a split could not be delivered
3. Never silently absorb the undelivered share

---

## 6. Use Cases

| Scenario | Creator | Collaborators |
|----------|---------|--------------|
| Song with featured artist | Songwriter/performer | Featured artist (20%), producer (10%) |
| Photo series | Photographer | Model (15%), makeup artist (5%) |
| Open-source mod | Mod creator | Artist (25%), tester (10%) |
| Album | Band | Individual members, producer, illustrator |
| Server-hosted content | Creator | Server operator (10%) |

The 16-collaborator limit covers the vast majority of creative works.
Larger collaborations should be structured as nested `ValueBlock` references
(a collective identity that itself has a split manifest).

---

## 7. What's Missing

The prototype handles the **arithmetic and signing**. What remains:

- **Treasury adapter** — actually routing Lightning payments to collaborators
- **Split manifest UI** — creator interface for defining splits
- **Collaborator notification** — informing collaborators they've been added
- **Collaborator acceptance** — optional: collaborator must accept before
  the split is active
- **Tax reporting** — generating records suitable for tax compliance
- **Currency conversion** — handling splits when collaborators use different
  currencies or Lightning implementations

---

*See also: [`core/src/value.rs`](../../core/src/value.rs),
[`UNIVERSAL_VALUE_LAYER.md`](../product/UNIVERSAL_VALUE_LAYER.md),
[`PAYMENT_AND_ENTITLEMENT_BOUNDARY.md`](PAYMENT_AND_ENTITLEMENT_BOUNDARY.md)*
