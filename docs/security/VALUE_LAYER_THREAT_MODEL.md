# Value Layer Threat Model

> Security considerations for the Universal Value Layer — payment processing,
> entitlement issuance, content delivery, and the boundaries between them.

**Status: DESIGN ONLY** — Treasury is not implemented; these threats describe
the design target, not a deployed system.

---

## 1. Threat Actors

| Actor | Motivation | Access level |
|-------|-----------|-------------|
| Fraudulent seller | Sell content they don't own | External attacker |
| Compromised creator key | Forge content and entitlements | Has creator's signing key |
| Payment provider compromise | Steal funds or forge receipts | Has Treasury adapter access |
| Buyer device loss | Attacker gains buyer's Vault and entitlements | Has buyer's device |
| Creator node loss | Content and entitlements become unavailable | Infrastructure failure |
| Replay attacker | Reuse a payment to claim duplicate entitlements | Network observer |
| Duplicate invoice attacker | Submit the same invoice to multiple creators | Malicious buyer |

---

## 2. Payment Replay

**Threat:** An attacker replays a confirmed payment (same preimage, same
invoice) to claim a second entitlement without paying again.

**Mitigation:**
- Each `ValueEvent` has a unique `event_id` (UUID)
- Treasury adapter must track which payment references have been processed
- The `payment_reference` field (Lightning preimage or invoice ID) must be
  checked for uniqueness before issuing an entitlement
- Chronicle records the `payment_reference` — duplicate detection can be
  verified across restarts

**Status:** Design target. Current `ValueEvent` has the fields; deduplication
logic is not implemented.

---

## 3. Compromised Creator Keys

**Threat:** An attacker obtains the creator's Ed25519 signing key and can
forge `ValueBlock` manifests and Kin entitlements.

**Mitigation:**
- Kin key epoch mechanism: the creator rotates their signing key and
  publishes a key-epoch event in Chronicle
- All `ValueBlock` manifests signed with the old key after the epoch
  transition are invalid
- Entitlements signed with the old key remain valid (they were legitimate
  at issuance time) unless explicitly revoked
- The creator publishes a revocation event listing compromised key epochs
- Buyers can verify entitlement freshness against the current key epoch

**Status:** Key epochs exist in Kin design. Entitlement invalidation on key
compromise is not implemented.

---

## 4. Payment Provider Trust Boundary

**Threat:** A compromised or malicious payment provider (Treasury adapter)
gains the ability to forge receipts, which would trigger false entitlement
issuance.

**Mitigation:**
- Treasury adapter **cannot** publish content as the creator (no Kin signing key)
- Treasury adapter **cannot** read Vault content (no content authority)
- Treasury adapter **cannot** recover identity (no recovery authority)
- Receipts are **signed by the Treasury adapter**, not the creator — the
  creator's node verifies the receipt signature against the adapter's known
  public key before issuing an entitlement
- Adapter compromise triggers: pause entitlement issuance, notify the
  node operator, require manual review before resuming

**Status:** Design target. No adapter exists yet.

---

## 5. Storage Provider Trust Boundary

**Threat:** A storage provider (backup node, cloud storage) gains access
to encrypted content.

**Mitigation:**
- Vault enforces three separate authorities: storage ≠ content ≠ recovery
- Storage nodes hold encrypted fragments without decryption keys
- Content is encrypted with AES-256-GCM before leaving the creator's node
- Wrapped content keys are delivered only to entitled buyers
- A storage provider cannot decrypt content even if it has every fragment

**Status:** Vault encryption is PROTOTYPE. Three-authority separation is
implemented in the Vault design.

---

## 6. Failed, Duplicate, and Expired Payments

| Scenario | Safe behavior |
|----------|--------------|
| Payment fails (timeout, insufficient funds) | No entitlement issued; no content delivered; buyer may retry |
| Payment confirmed but delivery fails | Entitlement recorded in Chronicle; buyer can re-request delivery |
| Duplicate payment (buyer pays twice by accident) | Second payment detected via `payment_reference` dedup; refund or credit issued |
| Invoice expires before payment | No entitlement; buyer must request new invoice |
| Payment confirmed after entitlement revoked | Refund issued; Chronicle records both events |

**All failure modes must fail safe:** no entitlement without confirmed
payment, no content without valid entitlement.

---

## 7. Refunds in a Push-Payment System

Lightning is a push-payment system — the payer initiates the transfer.
Refunds require the **recipient** to push value back.

**Refund representation:**
- Creator initiates a refund through Treasury (pushes sats back to buyer)
- Kin entitlement is revoked (revocation event in Chronicle)
- Vault content on buyer's node remains (Macksie cannot remotely erase
  already-delivered content — this is stated honestly to the creator)
- Chronicle records: payment received → refund issued → entitlement revoked

**The creator sees:** "Refund processed. Entitlement revoked. Note: the
buyer retains any content already delivered to their Vault."

---

## 8. Charge Disputes

For Lightning payments, chargebacks do not exist in the traditional sense.
However:

- If a buyer disputes a payment through an intermediary (exchange, custodial
  wallet), the dispute is between the buyer and their provider — Macksie
  is not a party
- Macksie nodes record the dispute in Chronicle as an external event
- The creator may choose to revoke the entitlement voluntarily
- Macksie never automatically reverses entitlements based on external disputes

---

## 9. Child Account Purchase Controls

Protected child accounts (e.g. Scarlett) require additional safeguards:

- **Purchasing:** child accounts require guardian approval for any payment
  above a configurable threshold (default: zero — all purchases require
  approval)
- **Selling:** child accounts cannot sell content without guardian
  authorization
- **Public payment signals:** child accounts cannot make public payment
  signals (supporter badges, public messages) without guardian approval
- **Spending limits:** guardian-configurable daily/weekly caps

---

## 10. Customer Support Boundaries

**Customer support must NOT silently rewrite Kin ownership or entitlement
history.** Specific prohibitions:

- Support cannot transfer a Kin identity to a different person
- Support cannot forge entitlements without the creator's signature
- Support cannot revoke entitlements without a signed revocation event
- Support cannot access Vault content without content authority
- Support cannot modify Chronicle entries (Chronicle is append-only)

If a support action is needed (e.g. account recovery after device loss),
it goes through the documented recovery authority mechanism — never through
direct database manipulation.

---

## 11. Legal and Compliance Awareness

The value layer intersects with several legal domains. Macksie does not
provide legal advice, but the design is aware of:

| Domain | Awareness |
|--------|----------|
| **Money transmission** | Operating a payment service may require licensing in some jurisdictions. Macksie's self-hosted model shifts this to the node operator. |
| **Gambling** | Relics must not implement loot boxes or random-draw mechanics with monetary value. |
| **Securities** | Relics must not create investment expectations or promise returns. |
| **Consumer protection** | Refund policies must be clearly stated before purchase. Entitlement terms must be honest. |
| **Tax** | Payment records must be suitable for tax reporting. Split manifests must accurately reflect economic reality. |
| **Sanctions** | Node operators are responsible for compliance with applicable sanctions. Macksie does not enforce sanctions at the protocol level. |

---

## 12. What the Value Layer Must Never Become

- **No speculative tokens.** Relics are not investment vehicles.
- **No investment promises.** No "buy now, sell for more later."
- **No gambling mechanics.** No loot boxes, no randomized paid draws.
- **No mandatory monetization.** Free content stays free.
- **No surveillance.** Payment data is private by default.
- **No custody.** Macksie does not hold user funds.

---

*See also: [`UNIVERSAL_VALUE_LAYER.md`](../product/UNIVERSAL_VALUE_LAYER.md),
[`PAYMENT_AND_ENTITLEMENT_BOUNDARY.md`](../architecture/PAYMENT_AND_ENTITLEMENT_BOUNDARY.md),
[`PAYMENT_PRIVACY.md`](../privacy/PAYMENT_PRIVACY.md)*
