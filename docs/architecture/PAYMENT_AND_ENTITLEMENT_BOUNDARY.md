# Payment and Entitlement Boundary

> Lightning payment proves value moved. Kin entitlement proves what the payer
> received. These are separate proofs, handled by separate components, and
> neither implies the other.

**Status: DESIGN ONLY** — Treasury is `WardStatus::Foretold`; the boundary
described here is not yet implemented.

---

## 1. The Critical Separation

A common mistake in payment systems is to infer rights from payment. Macksie
explicitly refuses this:

- **Payment does not prove copyright.** Paying 5,000 sats for a photograph
  does not transfer copyright. The buyer receives what the entitlement says
  they receive — nothing more.
- **Payment does not prove identity ownership.** A payer is not the creator.
  The Kin identity on the `ValueEvent` is the payer, not the content owner.
- **Payment does not prove permanent access.** A time-limited entitlement
  may expire regardless of whether the payment was made.
- **Payment does not prove transfer rights.** The buyer cannot resell unless
  the entitlement explicitly allows it.

The boundary is enforced by component separation:

```
 ┌───────────┐     ┌─────────┐     ┌───────┐     ┌───────────┐
 │ Treasury  │ ──→ │  Kin    │ ──→ │ Vault │ ──→ │ Chronicle │
 │ (payment) │     │(entitle)│     │(deliver)│    │  (record) │
 └───────────┘     └─────────┘     └───────┘     └───────────┘
```

Each component has a **defined responsibility** and **explicit limits**.

---

## 2. Treasury — Payment Handling

Treasury handles everything related to moving value:

| Treasury owns | Treasury does NOT own |
|---------------|----------------------|
| Lightning invoice generation | Copyright |
| Wallet integration (self-hosted, noncustodial, external) | Identity |
| Payment verification (preimage, webhook, watch) | Content permissions |
| Receipt issuance | Entitlement terms |
| Split calculation and routing | Vault access |
| Refund processing | Relationship state |
| Provider adapter abstraction | Chronicle entries |

### Provider Adapter Abstraction

Treasury supports multiple deployment models through a provider adapter trait:

| Adapter | Capabilities |
|---------|-------------|
| **Self-hosted** | Full send + receive, operator controls the Lightning node |
| **Noncustodial wallet** | Connects to external wallet (e.g. Phoenix, Breez) |
| **External service** | Third-party payment processor (e.g. BTCPay Server) |
| **Receive-only** | Can accept payments, cannot send |
| **Watch-only** | Monitors a wallet for inbound payments |
| **No payment** | Node operates without payment capability |

The adapter is selected at node configuration time. Core validates that the
chosen adapter can fulfill the required operation before attempting it.

---

## 3. Kin — Authorization and Entitlement

Kin handles everything related to identity and permissions:

| Kin owns | Kin does NOT own |
|----------|-----------------|
| Creator identity verification | Money movement |
| Ed25519 signatures on content | Invoice generation |
| Relationship management | Wallet management |
| Entitlement issuance | Payment verification |
| Permission grants | Lightning routing |
| Revocation | Refund processing |
| Delegated authority | Split routing |

### Entitlement Fields

When a buyer pays and Treasury confirms, Kin issues an entitlement:

| Field | Type | Purpose |
|-------|------|---------|
| `object_id` | String | Which Macksie Object this entitlement covers |
| `buyer_identity` | String | Kin identity of the buyer |
| `granted_rights` | Vec<Right> | Specific rights (OWN_COPY, VIEW, TIME_LIMITED, etc.) |
| `issue_time_unix` | u64 | When the entitlement was issued |
| `expiration_unix` | Option<u64> | When the entitlement expires (None = perpetual) |
| `transfer_rules` | Option<TransferRules> | Whether/how the entitlement may be transferred |
| `revocation_rules` | Option<RevocationRules> | Conditions under which the creator may revoke |
| `content_hash` | String | SHA-256 of the content this entitlement covers |
| `creator_signature` | String | Ed25519 signature by the creator |
| `payment_receipt_ref` | Option<String> | Reference to the Treasury receipt (None for free) |

The entitlement is a **signed Kin event** recorded in Chronicle. It is
verifiable offline using the creator's public key.

---

## 4. Vault — Encrypted Content Storage

Vault handles everything related to protected content:

| Vault owns | Vault does NOT own |
|------------|-------------------|
| Original content storage | Payment processing |
| AES-256-GCM encryption | Entitlement decisions |
| Encrypted package delivery | Buyer identity |
| Buyer copy storage | Copyright |
| Wrapped content keys | Relationship state |
| Receipt archive | Marketplace listings |

### Three Separate Authorities

Vault enforces three distinct authorities that must never be collapsed:

1. **Storage authority** — who may store encrypted fragments (backup nodes)
2. **Content authority** — who may decrypt and read the content
3. **Recovery authority** — who may reconstruct the content from fragments

A backup node with storage authority cannot read the content. A buyer with
content authority cannot recover from fragments without recovery authority.
This separation is enforced cryptographically, not by policy.

---

## 5. Chronicle — Event Recording

Chronicle records the lifecycle events that span all three components:

| Event type | Trigger | Components involved |
|------------|---------|-------------------|
| Content creation | Creator signs Macksie Object | Kin + Vault |
| Publication | Creator publishes preview | Herald + Vault |
| Payment received | Treasury confirms payment | Treasury |
| Entitlement issued | Kin signs entitlement | Kin |
| Content delivered | Vault delivers to buyer | Vault |
| License granted | Kin records license | Kin |
| Transfer | Kin transfers entitlement | Kin |
| Revocation | Kin revokes entitlement | Kin |

**Chronicle does NOT become a public ledger of every private purchase.**
Payment events are recorded at the creator's and buyer's nodes with the
same privacy defaults as all other Kin events (see
`docs/privacy/PAYMENT_PRIVACY.md`).

---

## 6. Why the Boundary Matters

Collapsing these boundaries creates specific failure modes:

| If we collapse... | The failure mode is... |
|-------------------|----------------------|
| Treasury + Kin | Payment provider can forge entitlements |
| Kin + Vault | Identity system becomes a content DRM system |
| Treasury + Vault | Payment system gains access to encrypted content |
| All three | Single point of failure controls money, identity, and content |

The separation ensures that compromising any single component does not
compromise the others. A payment provider cannot publish as the creator.
A storage node cannot read the content. An identity key cannot move money.

---

## 7. Cross-Component Coordination

The payment-to-entitlement flow requires coordination without coupling:

1. Treasury confirms payment → emits `PaymentConfirmed` event
2. Kin listens for `PaymentConfirmed` → issues entitlement → emits `EntitlementIssued`
3. Vault listens for `EntitlementIssued` → delivers content → emits `ContentDelivered`
4. Chronicle records all three events in order

Each component reacts to events from the previous component. No component
calls another component's internal API directly. This event-driven boundary
allows each component to be tested, reviewed, and replaced independently.

---

*See also: [`UNIVERSAL_VALUE_LAYER.md`](../product/UNIVERSAL_VALUE_LAYER.md),
[`CREATOR_SPLITS.md`](CREATOR_SPLITS.md),
[`../security/VALUE_LAYER_THREAT_MODEL.md`](../security/VALUE_LAYER_THREAT_MODEL.md)*
