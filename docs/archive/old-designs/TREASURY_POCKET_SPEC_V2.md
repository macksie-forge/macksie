# Pocket and Treasury — authoritative wallet specification

**Status:** authoritative. Supersedes the multi-device sections of
`TREASURY_WALLET_DESIGN_V1.md`. Recorded 2026-08-01.

> A Macksie node should carry real, self-custodied value like cash, while a
> collection of the user's nodes protects their larger balance.

---

## Two layers

### Pocket — per node

The limited balance carried by one specific node: Phone Pocket, Desktop
Pocket, Home Core Pocket, Beacon Pocket.

Convenient and fast: spending, tipping, subscriptions, local transfers,
offline-adjacent Macksie interactions. It behaves like cash.

- The node controls the keys.
- **Macksie holds no recovery key.**
- Losing the node and all valid backups may mean losing that Pocket balance.
- Compromising one node exposes that node's Pocket only — never the user's
  whole wealth.
- The user can set a maximum Pocket balance or spending allowance.
- Excess sweeps back to Treasury, automatically or on demand.

Lightning is the preferred rail for Pocket activity, but **no device is
required to run a full independent Lightning routing node.**

### Treasury — protected by several nodes

The larger balance, guarded by a quorum of nodes rather than one device or
one ordinary seed phrase. Worked example, 3-of-5:

Phone · Desktop · Home Core · Laptop · Offline Vault

Any three valid nodes authorise Treasury spending or recovery.

Treasury must provide tolerance for lost devices, protection against one
compromised device, node replacement and key rotation, clear warning when the
recovery threshold is becoming unsafe, **no Macksie-controlled reset, no
custodial recovery, and no hidden company-held signing key.**

---

## Vocabulary — no Bitcoin jargon in the interface

Present: **Pocket · Treasury · Vault · Refill · Sweep · Spending limit ·
Recovery nodes · Required approvals**

Underneath, use descriptors, PSBTs, multisignature, hardware-backed keys or
threshold signing as appropriate. The user never has to meet those words.

---

## Add Money

Macksie is a self-custody wallet, not a dollar exchange.

1. User enters a dollar or sat amount.
2. Macksie generates a Lightning invoice or on-chain address belonging to
   the chosen Pocket or Treasury.
3. Macksie shows a QR code and a copyable payment request.
4. Macksie can open a compatible external provider or wallet.
5. The user buys, or already holds, the Bitcoin and sends it directly to the
   Macksie-controlled address.
6. Macksie detects the payment and updates wallet state.

Sources: Cash App, Strike, another Bitcoin wallet, another Macksie node, an
exchange withdrawal.

**Macksie never receives the dollars, never executes the purchase, and never
temporarily holds the Bitcoin.**

## Cash Out

1. User selects an amount from a Pocket or Treasury.
2. Macksie prepares the Lightning payment or on-chain transaction.
3. User picks a supported cash-out provider.
4. Macksie opens the provider or shows the destination payment details.
5. User sends the Bitcoin to that provider.
6. Provider converts to dollars.
7. User withdraws to bank, card balance, or ATM through that provider.

```
Macksie Pocket → Lightning → Cash App or Strike → sell → bank / card / ATM
```

Providers are replaceable **Cash Gateway adapters**, never hard-coded.
Candidates: Cash App, Strike, an exchange, a Bitcoin ATM provider, a local
peer-to-peer provider, or direct Bitcoin spending.

**The wallet must work fully with no cash gateway configured at all.**

---

## Interface

```
MACKSIE POCKET
42,180 sats

[ Add Money ]   [ Cash Out ]
[ Send ]        [ Receive ]
[ Move to Treasury ]
```

```
MACKSIE TREASURY
1,240,000 sats

Protected by 5 nodes
3 approvals required
All recovery nodes healthy
```

---

## Architectural boundaries — preserve all of these

1. Macksie owns no user funds.
2. Macksie stores no master recovery key.
3. External providers handle fiat purchase and sale, identity checks, bank
   access, ATM access.
4. Ordinary Bitcoin send and receive must work with no external provider.
5. Cash Gateway integrations are modular adapters.
6. A provider outage must never block access to the underlying Bitcoin.
7. Transaction records preserve timestamps, Bitcoin amounts, fiat estimates,
   fees, transaction IDs, and cost-basis metadata.
8. Never imply the displayed dollar value is guaranteed or held as dollars.
9. Pocket loss risk is explicit, and bounded.
10. Treasury recovery health is continuously visible.
11. Node enrollment and removal must not silently weaken the threshold.
12. Lightning channel and liquidity complexity stays hidden from normal use.
13. Prefer the user's own Home Core for chain verification over blindly
    trusting third-party servers.
14. Mobile must work without downloading the chain.
15. Interoperable Bitcoin standards, never a Macksie-only money format.

---

## Implementation order

1. Pocket and Treasury domain models.
2. Separate wallet ownership from provider integrations.
3. On-chain receive and send.
4. Lightning invoice and payment.
5. Pocket limits, Treasury sweep and refill.
6. Multi-node Treasury approval and recovery status.
7. Generic Cash Gateway adapter interface.
8. Deep-link and QR integrations before provider APIs.
9. Transaction history and exportable records.
10. Lost-node replacement, signer rotation, recovery warnings.
11. **Threat-model the whole flow before enabling meaningful balances.**

---

## Two engineering notes, recorded not to argue but so nobody is surprised

**Key rotation in a multisig Treasury is not free.** Replacing a signer
changes the descriptor, which means the funds must be moved to a new address
set. That is an on-chain transaction with a fee and a confirmation wait, not
a settings change. Step 10 should budget for that, and the interface should
say "moving your Treasury" rather than implying an instant swap.

**Step 11 gates real money, not step 11's calendar slot.** The threat model
is listed last but must complete before any balance the user would miss.
Testnet, then signet, then an amount worth shrugging at.

Neither point changes the design. Both change what we tell the user while
they wait.
