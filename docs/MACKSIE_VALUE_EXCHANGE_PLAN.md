# Macksie Value Exchange

**State:** Product requirements plus a local signed-manifest prototype. Payment flows are not live.

## Current implementation

Treasury now persists signed v2 value blocks containing a content identifier,
creator identity and device key, collaborator percentage splits, an optional
suggested amount in millisatoshis, and private/public visibility. Private
blocks are served only through the authenticated local API. Explicitly public
blocks have a read-only LAN route. The Harp composer can attach a block to an
owned audio file using the stable Vault file ID.

These records describe creator terms; they do not establish the creator's
real-world identity, copyright ownership, payment address, amount paid, or
settlement. The device key embedded in v2 is self-asserted until identity-key
certification is integrated. Treasury has no wallet connection, invoice
generation, payment execution, settlement verification, card checkout, or
content unlock yet.

## Product promise

Every creator controls what they offer, what it costs, and how they receive value. A Macksie profile can be public while its owner has a private, authenticated workspace at the same address. Visitors only see what the owner chooses to publish. People the owner trusts may receive narrow permission to a specific item. Authentication and Kin permissions must be enforced by the serving node before private data leaves it; private content cannot be sent in public HTML and hidden with CSS.

Macksie must support more than fixed-price checkout:

- **Free:** no payment barrier, with an optional tip.
- **Pay what you want:** creator chooses whether zero is allowed, a suggested amount, and any minimum.
- **Fixed price:** one-time payment for a clearly described item or license.
- **Recurring support:** memberships or subscriptions with clear renewal and cancellation.
- **Tips and gifts:** one-time value attached to a person, project, or work.
- **Commissions and services:** request, quote, optional deposit, delivery, and refund/dispute terms.
- **Campaigns and bounties:** a goal, milestone, delivery, contributor attribution, and transparent release conditions.

Amounts, currencies, taxes, platform/provider fees, refund terms, delivery, and renewal dates are shown before the buyer commits. Creators can set a genuine free option. Macksie does not turn private relationships or engagement data into ad inventory.

## Payment rails

### Lightning

Use a user-connected Lightning wallet through a narrow payment capability. Nostr Wallet Connect (NIP-47) is the selected v1 adapter direction, not the wallet or custody layer. Use unique connection credentials with only the methods needed for the action, keep credentials in device secure storage, and make disconnection revoke local access. Never put the wallet URI in browser storage, the product catalog, backups, or logs. The confirmation screen states the amount, recipient, and permission. A wallet seed or identity signing key never enters the payment flow. The wallet service handles payment and settlement; Macksie never creates an internal customer balance.

NIP-47 uses encrypted request/response events over a relay. Implement NIP-44 v2 for new connections and do not silently fall back to deprecated NIP-04 encryption. Read the wallet's published capabilities and request only the required method; obtain user confirmation for each payment. A manifest split does not make one Lightning invoice atomically distributable: each recipient needs a payable invoice or compatible endpoint, and the buyer must see each recipient and amount before approving. The adapter is not implemented yet. See the [NIP-47 protocol specification](https://github.com/nostr-protocol/nips/blob/master/47.md) and [NIP-44 encryption specification](https://github.com/nostr-protocol/nips/blob/master/44.md).

### Cards

For general goods, evaluate a payment service provider's marketplace product with seller onboarding and direct seller settlement (for example, Stripe Connect direct charges). Do not charge customers on a Macksie-owned balance and later promise a payout. The seller's account owns the charge, processing obligations, refunds, and chargebacks under the selected provider model. Any Macksie service fee is separately itemized before checkout. Card availability, seller regions, tax responsibilities, and account terms must be confirmed with the provider before implementation. This generic card plan does not authorize adult-content sales: Stripe currently lists pornography and sexually explicit content as prohibited. Adult creator payments require a provider that has approved the exact model in writing; see [the creator and adult media plan](MACKSIE_CREATOR_AND_ADULT_MEDIA_PLAN.md).

### Shared order record

The order record joins the creator's identity, item/version, selected value policy, currency, payment method, provider reference, delivery state, and refund/dispute state. It never contains a Lightning wallet secret, card number, or private content key. Payment confirmation uses verified provider events, idempotency keys, and an explicit pending/paid/failed/refunded state machine. A redirect back from checkout is not proof of payment. A digital unlock happens only after a verified settlement event and remains revocable according to the license/grant terms.

## Release order

1. Publish products and free downloads with no payment dependency.
2. Add optional Lightning tips to public creator pages through a user-approved, scoped wallet connection. First prove payment status and revoke the wallet connection.
3. Add one-time Lightning pay-what-you-want and fixed-price digital goods, with receipt, retry, idempotency, refunds where supported, and an explicit license.
4. Add cards through a directly onboarded seller account and hosted/embedded provider checkout. Avoid touching card data. Prove card dispute/refund and tax reporting before opening the marketplace.
5. Add recurring memberships and campaigns only after cancellation, renewal notices, failed-payment recovery, refunds, and anti-fraud operations are ready.
6. Add multi-creator splits, bounties, or held funds only after legal/accounting review and a licensed provider supports the exact settlement model. Do not build escrow or custody ourselves.

## Current website behavior

The home page's interactive panel demonstrates free-plus-tip, pay-what-you-want, fixed price, recurring support, Lightning, and card choices. It is marked preview-only. `/store` accepts interest notes for concept goods; it is not a checkout, preorder, or sale. Keep both boundaries visible until the product is connected to real provider accounts, operational policies, and fulfilled goods.

## External operator work before paid launch

Maxwell will eventually need to choose the initial product/creator cohort, payment provider and eligible countries, wallet integration, fee policy, seller onboarding, tax handling, support contact, refund/dispute/recurring terms, and fulfillment route. Provider accounts and secrets must be provisioned outside Git. No production payment key or product is available in the workspace, so paid transactions cannot yet be enabled safely.

Adult publishing has a separate and stricter release gate covering age and
identity assurance, documented consent, reporting and appeals, jurisdiction
rules, and explicit payment-provider approval. Signed adult labels and viewer
filters are not age checks and do not enable public distribution or payment.
