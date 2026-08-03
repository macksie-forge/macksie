# Universal Value Layer

> Every Macksie object may state who created it, what is public, what requires
> payment, and what rights the buyer receives — all in a signed, verifiable
> manifest that travels with the content through every Ward.

**Status: DESIGN ONLY** — this document describes the product vision. The only
implemented primitive is `ValueBlock` / `ValueEvent` in `core/src/value.rs`
(PROTOTYPE: signed split manifests and payment-claim records with Ed25519
verification; no real Lightning payment has been made).

---

## 1. Core Principle

Macksie treats value the same way it treats identity: **the creator decides,
the protocol enforces, and no intermediary takes custody without the user's
explicit consent.**

Every piece of content on a Macksie node — a photograph in Portrait, a track
in Harp, a video in Ivy, a mod in Forge, a ROM hack in Melee — may carry a
signed manifest that answers four questions:

1. **Who made this?** (Kin identity, Ed25519 signature)
2. **What is public?** (preview, description, metadata — freely available)
3. **What is protected?** (full-resolution file, source, master — behind Vault)
4. **What does the buyer receive?** (entitlement, not copyright transfer)

Monetization is **never mandatory**. A creator may publish entirely free
content, free content with a voluntary support mechanism, or paid content with
precise buyer rights. The protocol supports the full spectrum and biases
toward the creator's choice.

---

## 2. Creator Choice

Macksie does not impose a business model on its users. The creator selects a
value mode (or none) per object. The six supported modes are:

| Mode | Description |
|------|-------------|
| **FREE** | No payment expected. Content is fully accessible. |
| **FREE WITH SUPPORT** | Content is free; buyers may voluntarily send value (tips, boosts). |
| **PAY WHAT YOU VALUE** | Buyer chooses the amount (above a creator-set minimum, which may be zero). |
| **FIXED-PRICE UNLOCK** | Buyer pays a stated price to receive the protected content. |
| **MEMBERSHIP** | Recurring or time-limited access to a collection or channel. |
| **LICENSE** | Buyer receives specific usage rights (commercial, derivative, etc.). |

A seventh mode, **COLLECT**, enables optional edition numbering, scarcity,
and provenance through the Relics layer (see `docs/architecture/RELICS.md`).
Collect is an overlay on the other modes — a fixed-price unlock may
simultaneously produce a numbered edition.

---

## 3. The Universal Macksie Object

Rather than building a monolithic type that covers every Ward's content, the
Universal Macksie Object is a **signed, versioned manifest with a small core
and optional extension sections.**

**Core fields** (always present):
- `object_id` — unique identifier
- `protocol_version` — manifest format version
- `creator_identity` — Kin identity of the creator
- `creator_signature` — Ed25519 signature over the canonical manifest
- `content_hash` — hash of the protected content bytes
- `value_mode` — one of the six modes above (or none)

**Extension sections** (present when applicable):
- `public_preview` — reference to freely accessible preview content
- `protected_content` — reference to Vault-protected original
- `publication_policy` — who may see this, under what conditions
- `recipients` — payment split manifest (see `CREATOR_SPLITS.md`)
- `entitlement_policy` — what rights the buyer receives
- `license` — specific usage license, if any
- `edition` — Relic/edition metadata, if any

The core is small enough to serialize canonically for signature verification.
Extensions are versioned independently so a Ward can add fields without
breaking older manifests.

See `docs/architecture/MACKSIE_OBJECTS.md` for the full field specification.

---

## 4. Lightning as the Primary Value Transport

Lightning is the first-class payment rail for Macksie. It is:

- **Fast** — sub-second settlement for typical payments
- **Low-fee** — viable for micro-payments (individual tracks, tips, boosts)
- **Self-sovereign** — no bank account, no KYC requirement for receiving
- **Programmable** — invoices, preimages, and HTLCs map cleanly to entitlement flows

However, **not every Macksie node must run a full Lightning node.** The
Treasury adapter abstraction (see `PAYMENT_AND_ENTITLEMENT_BOUNDARY.md`)
supports multiple deployment models:

- **Self-hosted** — node operator runs their own Lightning node
- **Noncustodial wallet** — node connects to an external noncustodial wallet
- **External service** — node uses a third-party payment processor
- **Receive-only** — node accepts inbound payments but cannot send
- **Watch-only** — node monitors a wallet for inbound payments
- **No payment** — node operates without any payment capability

The protocol records the payment rail and reference on each `ValueEvent` but
does not require any specific implementation. Future adapters may support
on-chain Bitcoin, fiat rails, or barter — Lightning comes first.

---

## 5. One Identity, Every Surface

A Macksie user has **one human-readable identity** (e.g. `maxwell.macksie.com`)
that works across every protocol adapter:

- **Kin** — relationship and authorization fabric
- **Herald** — public profile and publishing
- **Mail Bridge** — email-compatible communication
- **Treasury** — payment sending and receiving
- **Personal domain** — DNS-resolved, user-owned address

When Trinity sends 5,000 sats to Maxwell for a photograph, the `ValueEvent`
records `payer_identity: "trinity.macksie.com"` and the `ValueBlock` records
`creator_identity: "maxwell.macksie.com"`. The same identities appear in Kin
grants, Chronicle events, and Herald profiles. No separate payment handle,
no wallet address aliasing, no platform-specific username.

---

## 6. Payment-to-Entitlement Flow

The canonical flow for a paid unlock:

```
 1. PUBLISH     Creator signs manifest with value_mode, publishes preview
 2. PREVIEW     Buyer discovers object via Herald, Plaza, or direct link
 3. REQUEST     Buyer requests unlock; node generates Lightning invoice
 4. INVOICE     Buyer receives BOLT-11 invoice with amount + description
 5. PAY         Buyer pays invoice through their Lightning wallet
 6. VERIFY      Creator's node confirms payment (preimage / webhook / watch)
 7. ENTITLE     Creator issues signed Kin entitlement to buyer
 8. DELIVER     Creator decrypts and delivers protected content via Vault
 9. STORE       Buyer stores content in their own Vault (optional)
10. RECORD      Chronicle records payment receipt + entitlement issuance
```

Steps 3–6 are the Treasury's responsibility. Steps 7–10 involve Kin, Vault,
and Chronicle. **No single component owns the full flow** — this is deliberate.
See `PAYMENT_AND_ENTITLEMENT_BOUNDARY.md` for the separation of concerns.

---

## 7. Creator Splits

Many creative works have multiple contributors. The existing `ValueBlock`
primitive in `core/src/value.rs` supports up to 16 collaborators with
percentage-based splits, validated at signing time:

```rust
// Current code: core/src/value.rs
pub struct Collaborator {
    pub identity: String,
    pub split_percent: f64,
}
```

The creator's implicit share is the remainder after collaborator allocations.
Splits are validated to sum to ≤100%, no duplicate collaborators are allowed,
and the creator cannot appear in their own collaborator list.

**Split arithmetic works. Payment routing does not yet exist.** A Treasury
adapter must eventually route each collaborator's share — preferably via
direct Lightning payment rather than holding funds in a Macksie-controlled
wallet. See `docs/architecture/CREATOR_SPLITS.md`.

---

## 8. Streaming Value and Boosts

Beyond discrete purchases, Macksie supports streaming value:

- **Boosts** — one-time voluntary payments attached to content (like a tip)
- **Streaming sats** — per-play micro-payments for Harp tracks or Ivy videos
- **Batched settlement** — small payments accumulate and settle periodically
  to avoid fee overhead on sub-satoshi amounts

User-configurable limits protect the buyer:
- Maximum boost amount per transaction
- Daily/weekly spending cap
- Per-creator spending cap

**Streaming value is private by default.** The creator sees that a payment
arrived; no public leaderboard, no visible wallet balance, no social
pressure to tip publicly.

---

## 9. Privacy

Purchases on Macksie are **private by default**:

- Purchase amount is visible only to buyer and creator
- Buyer identity is visible only to the creator (for entitlement issuance)
- Wallet provider, balance, and payment history are never exposed
- Entitlement inventory is private to the buyer
- Personal consumption patterns are never analyzed or advertised

**Optional public signals** require explicit, per-action user choice:
- "I supported this creator" badge
- Public message attached to a payment
- Public collectible ownership display
- Public edition number reveal

A buyer who pays for content does **not** automatically become a public
supporter. The default is silence.

---

## 10. Business Model

Macksie does not take a percentage of every transaction by default. The
protocol is open source and self-hostable — anyone can run a node without
paying Macksie.

**Optional revenue models** for sustainability:

- **Convenience fees** — optional hosted infrastructure for users who don't
  want to self-host (analogous to running your own email vs. using a provider)
- **Marketplace fees** — Faire may charge listing or transaction fees when
  operating as a curated marketplace (not when self-hosted)
- **Infrastructure services** — optional paid services: directory hosting,
  mesh relay nodes, backup storage

Macksie **never**:
- Custodies user funds
- Takes a mandatory cut of peer-to-peer payments
- Requires payment to communicate
- Sells attention to advertisers

---

## 11. Engineering Roadmap

### Phase 0: Architecture (current)
- Document the Universal Value Layer design ← **you are here**
- Define Macksie Object manifest format
- Define payment/entitlement boundary
- Define threat model and privacy defaults

### Phase 1: Support Any Object
- Implement `ValueBlock` reference on Portrait, Ivy, Forge (not just Harp)
- Allow any Ward object to carry a `value_block_id`
- Add "support" button to Herald profiles
- Status: **NOT IMPLEMENTED**

### Phase 2: One Real Paid Unlock
- Implement Treasury adapter for one Lightning wallet integration
- Complete the 10-step payment-to-entitlement flow
- First reference transaction: Trinity buys one Portrait image from Maxwell
- Status: **NOT IMPLEMENTED** (depends on Track A Phase 4 — Trinity's node)

### Phase 3: Creator Splits
- Route collaborator shares via direct Lightning payments
- Split manifest UI and verification
- Status: **NOT IMPLEMENTED** (ValueBlock arithmetic works; routing does not)

### Phase 4: Memberships and Licenses
- Recurring payment support (Patronage Ward integration)
- License grant and verification
- Time-limited access with honest expiration display
- Status: **NOT IMPLEMENTED**

### Phase 5: Relics
- Optional collectible/edition layer
- Keepsakes, Editions, Tradable Relics
- See `docs/architecture/RELICS.md`
- Status: **DESIGN ONLY**

### Phase 6: Optional Public Anchoring
- Blockchain minting adapter (optional, not required)
- Public provenance anchoring for Relics
- Never required for native ownership or provenance
- Status: **DESIGN ONLY**

---

## 12. First Reference Transaction

The canonical test case that proves the value layer works end-to-end:

> **Trinity buys one full-resolution Portrait image from Maxwell for a stated
> price, receives the image, and both nodes agree the transaction completed.**

### Acceptance Criteria

1. Maxwell publishes a Portrait image with `value_mode: FIXED_PRICE` and a
   public preview (thumbnail).
2. Trinity's node discovers the image through Herald or direct link.
3. Trinity requests an unlock; Maxwell's node generates a Lightning invoice.
4. Trinity pays the invoice.
5. Maxwell's node confirms payment via preimage.
6. Maxwell's node issues a signed Kin entitlement to Trinity.
7. Maxwell's node delivers the full-resolution image through Vault.
8. Trinity's Vault stores the image with the entitlement reference.
9. Chronicle records the payment receipt on Maxwell's node.
10. Chronicle records the entitlement issuance on both nodes.
11. Trinity can verify the entitlement signature offline.
12. Maxwell's `ValueBlock` records the payment with correct split (100% creator).
13. Neither node exposes the transaction to third parties.
14. If Trinity goes offline after receiving the image, the image remains in her Vault.
15. If Maxwell revokes the entitlement later, Trinity retains the already-delivered
    content but cannot re-download from Maxwell's node.

This transaction requires: Kin working across nodes (done), Portrait Ward with
Vault integration (in progress), Treasury adapter (not started), and Trinity's
node (not yet provisioned).

---

## 13. Sibling Documents

| Document | Purpose |
|----------|---------|
| [`docs/architecture/MACKSIE_OBJECTS.md`](../architecture/MACKSIE_OBJECTS.md) | Macksie Object manifest format |
| [`docs/architecture/PAYMENT_AND_ENTITLEMENT_BOUNDARY.md`](../architecture/PAYMENT_AND_ENTITLEMENT_BOUNDARY.md) | Payment vs. entitlement separation |
| [`docs/architecture/CREATOR_SPLITS.md`](../architecture/CREATOR_SPLITS.md) | Multi-recipient payment splits |
| [`docs/architecture/RELICS.md`](../architecture/RELICS.md) | Collectible and edition layer |
| [`docs/security/VALUE_LAYER_THREAT_MODEL.md`](../security/VALUE_LAYER_THREAT_MODEL.md) | Security considerations |
| [`docs/privacy/PAYMENT_PRIVACY.md`](../privacy/PAYMENT_PRIVACY.md) | Payment privacy defaults |
| [`docs/engineering/ENGINEERING_PLAN.md`](../engineering/ENGINEERING_PLAN.md) | Engineering plan and milestones |
| `core/src/value.rs` | ValueBlock and ValueEvent implementation |
| `docs/HARP_TREASURY_V1.md` | Original Harp/Treasury design |

---

*No overlords. Small Crowds. Free people. Open code.*
