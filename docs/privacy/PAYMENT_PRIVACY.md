# Payment Privacy

> Purchases on Macksie are private by default. Public payment signals require
> explicit, per-action user choice. The protocol never exposes wallet
> balances, purchase history, or consumption patterns.

**Status: DESIGN ONLY** — Treasury is not implemented; these defaults describe
the design target.

---

## 1. Private by Default

The following information is **never exposed publicly** without the user's
explicit, per-action consent:

| Private by default | Visible to |
|-------------------|-----------|
| Purchase amount | Buyer + creator only |
| Buyer identity | Creator only (for entitlement issuance) |
| Wallet provider | Node operator only |
| Wallet balance | Node operator only |
| Payment history | Node operator only |
| Entitlement inventory | Owner only |
| Personal consumption patterns | Owner only |
| Supporter relationships | Creator + supporter only |
| Streaming value amounts | Sender + recipient only |
| Boost/tip amounts | Sender + recipient only |

**The default is silence.** When Trinity buys a photograph from Maxwell, no
third party can observe the transaction, the amount, or the fact that a
purchase occurred.

---

## 2. Optional Public Signals

A user may **explicitly choose** to make certain payment-related signals
public. Each choice is independent and per-action (not a global setting):

| Public signal | Requires | Scope |
|--------------|---------|-------|
| Supporter badge | Buyer's explicit opt-in | Herald profile |
| Public message on payment | Buyer's explicit opt-in | Attached to the specific object |
| Public collectible ownership | Owner's explicit opt-in | Faire listing / Herald profile |
| Public edition number | Owner's explicit opt-in | Faire listing / Herald profile |
| Public marketplace listing | Owner's explicit opt-in | Faire marketplace |

**No public signal is automatic.** A buyer who pays for content does not
automatically become a visible supporter. A collector who owns a Relic does
not automatically appear in a public provenance chain.

Each opt-in is revocable: the user may withdraw the public signal at any
time without affecting the underlying entitlement or ownership.

---

## 3. Protected Child Accounts

Scarlett's protected status must remain private. This imposes additional
constraints on payment privacy:

### Purchasing Defaults

- All purchases by a protected child account require guardian approval
  (default threshold: zero — no autonomous purchases)
- Purchase amounts are visible only to the guardian and the creator
- No public payment signals are available for protected child accounts,
  even with explicit opt-in (guardian authority overrides)

### Selling Defaults

- Protected child accounts cannot sell content without guardian
  authorization on each listing
- Revenue from sales is visible only to the guardian
- No public seller profile without guardian approval

### Guardian Authority

Guardian authority is **separate from unrestricted content authority:**

- A guardian can approve purchases but cannot access the child's private
  content without content authority
- A guardian can set spending limits but cannot redirect the child's
  entitlements to their own identity
- Guardian actions are recorded in Chronicle with the same integrity
  guarantees as all other events

---

## 4. Chronicle Privacy Levels

Payment events recorded in Chronicle inherit the same privacy model as
all other Kin events:

| Privacy level | Description | Payment events |
|--------------|-------------|---------------|
| **Private** | Visible only on the originating node | Default for all payment events |
| **Relationship** | Visible to parties in the specific Kin relationship | Creator sees buyer's payment; buyer sees creator's entitlement |
| **Group** | Visible to members of a specific Kin group | Not used for payment events by default |
| **Public** | Visible to anyone who queries the node | Only when user explicitly opts in |

**Payment events default to Private.** They never default to Relationship
or Public, even though the creator obviously knows a payment occurred — the
Chronicle event's privacy level controls what other nodes can discover
through replication or queries.

---

## 5. Node-Offline Behavior

When a creator's node goes offline:

### Existing Buyers

- **Content remains accessible.** Buyers who already received content
  through Vault retain it on their own nodes. Offline status of the
  creator's node does not affect local Vault storage.
- **Entitlements remain verifiable.** The buyer's entitlement is a signed
  Kin event — verifiable offline using the creator's public key. No
  round-trip to the creator's node is required for verification.
- **Re-download pauses.** If the buyer needs to re-download content from
  the creator's Vault (e.g. after a local device failure), this pauses
  until the creator's node is back online.

### New Buyers

- **New purchases pause.** Treasury cannot generate invoices, Kin cannot
  issue entitlements, and Vault cannot deliver content while the creator's
  node is offline.
- **No queued transactions.** Payments are not accepted while the node is
  offline. Buyers see an honest status: "Creator's node is currently
  unavailable. Try again later."

### Tips While Offline

- **Tips may be receivable** through a separate Lightning payment endpoint
  (e.g. a Lightning address that resolves to a watch-only wallet)
- **This endpoint cannot serve profile or private content.** It accepts
  inbound payments only — it cannot respond to Herald queries, deliver
  Vault content, or expose any node state
- **Entitlements are not issued** for tips received while offline. The
  tip is recorded when the node comes back online and the creator can
  acknowledge it

---

## 6. Information Leakage Awareness

Even with strong defaults, some information may leak through side channels:

| Potential leak | Mitigation |
|---------------|-----------|
| Lightning node channel graph | Use unannounced channels or routing through privacy-focused LSPs |
| Payment timing correlation | Batch settlements; add jitter to payment confirmation timing |
| Herald profile activity | "Last active" timestamps are optional and off by default |
| Faire listing metadata | Listings reveal object metadata but not buyer identity |

These are operational concerns for node operators, not protocol-level
guarantees. The protocol provides the defaults and the opt-in controls;
operational privacy depends on deployment choices.

---

## 7. Summary

| Principle | Implementation |
|-----------|---------------|
| Private by default | All payment data is node-local unless explicitly shared |
| Opt-in public signals | Per-action, revocable, never automatic |
| Child protection | Guardian authority, conservative defaults, no public signals |
| Honest offline status | No fake "available" when the node is down |
| No surveillance | No analytics, no tracking, no behavioral advertising |

---

*See also: [`UNIVERSAL_VALUE_LAYER.md`](../product/UNIVERSAL_VALUE_LAYER.md),
[`VALUE_LAYER_THREAT_MODEL.md`](../security/VALUE_LAYER_THREAT_MODEL.md),
[`PAYMENT_AND_ENTITLEMENT_BOUNDARY.md`](../architecture/PAYMENT_AND_ENTITLEMENT_BOUNDARY.md)*
