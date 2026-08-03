# Offline transfer — Macksie Notes

**Status:** design proposal, 2026-08-01. Extends the Pocket layer of
`TREASURY_POCKET_SPEC_V2.md`.

The scenario: camping, no cell service, and you owe your friend for the
firewood. It has to work, and when everyone gets home it has to settle by
itself with no way for anyone to cheat.

---

## The constraint nobody can engineer around

**You cannot settle a Bitcoin transaction without reaching the network.** Not
with clever signing, not with mesh networking, not with Lightning. Settlement
is what the network *is*.

So every real offline payment system does the same thing: **it moves value
that was already locked up while you had a connection.** This is not a
limitation we invented. It is why you take cash out before you go somewhere
without a bank.

That turns out to fit Macksie perfectly, because Pocket is already described
as behaving like cash. **You take out notes before the trip.**

---

## Macksie Notes

A Note is a pre-funded on-chain output whose spending script has two paths:

```
Note output script:
    spend now      by the note holder's key
    OR
    reclaim after  T (e.g. 30 days)   by your own key
```

That timelock is the whole trick. **Until T expires, you cannot touch it.**
Not "should not" — *cannot*, enforced by every node on the network. So handing
someone the ability to spend a Note is genuinely handing over the value.

You mint Notes at home, on wifi, in denominations, like getting cash from an
ATM:

```
BEFORE YOU GO

Pocket           218,400 sats
Notes to mint    5 × 10,000     50,000
                 3 × 50,000    150,000
                 ─────────────────────
                 Reclaim if unspent after 30 days
                 Network fee                ~2,100 sats

[ Mint notes ]
```

---

## Two kinds of Note, and the honest difference

### Sealed Notes — fraud is impossible

Minted **to a specific friend's key**, before you leave. You already know
their key: they are a Kin relationship, so their identity is already
established and their wallet key already exchanged.

```
    spend now      by bob.macksie.com's key
    OR
    reclaim after  30 days by me
```

Offline, you hand Bob the note reference over Beacon mesh. He stores it.
When he gets service he sweeps it.

**There is no attack.** You cannot spend it — the timelock forbids it. You
cannot give the same Note to two people — only Bob's key opens it. You cannot
fake it — Bob checks the chain when he is back and either the output is there
or it never was, and the offer was signed by your identity either way.

The cost: you decide who you are camping with before you leave. Which you do
anyway.

### Bearer Notes — fraud is possible but attributable

Minted to fresh keys you hold, assignable to *anyone* you meet. You hand over
the note key itself.

This is more flexible and slightly weaker: you still know that key, so you
could race the recipient to spend it once you are both online.

Macksie makes that expensive rather than pretending it cannot happen:

- Every handoff is a **signed Kin event** — a receipt, on both nodes, naming
  the Note, the amount, the recipient and the moment.
- If the Note later gets swept by the issuer, the recipient holds
  cryptographic proof of exactly who did it.
- The UI says so plainly at handoff: *"Bearer note. Ben could still spend
  this before you get service. You will have signed proof if he does."*

**Sealed by default. Bearer offered when you have not pre-assigned anyone.**

---

## The transport already exists

Beacon Ward is signed UDP announcement and relay over the local network, and
it works today with no Directory and no internet — the readiness sweep proves
ten nodes discovering each other with zero manual addressing.

So around a campfire the phones already find each other. A Note handoff is a
Kin event over the mesh. Where there is no shared wifi, a QR code carries the
same payload between two screens.

---

## Coming home — "it ledgers itself"

Nothing needs a button.

1. A node regains connectivity.
2. It sweeps every Note assigned to it into its Pocket, automatically.
3. It broadcasts the signed receipts it holds.
4. Both sides reconcile: the receipt says *transferred*, the chain says
   *settled*, and Chronicle records both with their timestamps.
5. Unclaimed Notes past T return to the issuer with no action needed.

The honest states are the ones the project already uses:

```
Firewood — 10,000 sats to bob.macksie.com

  handed over    Sat 14:20   signed receipt        ✔
  settled        Sun 09:41   confirmed on-chain    ✔
```

and before that:

```
  handed over    Sat 14:20   signed receipt        ✔
  settled        —           no connection yet     · pending
```

**Never show "paid" while it means "promised".** A Sealed Note is guaranteed
and can say so. A pending broadcast cannot.

---

## What this deliberately is not

- **Not Lightning.** Lightning needs both ends online. It is the right rail
  for everyday Pocket spending with signal, and useless around a campfire.
- **Not an IOU or a ledger of debts.** Nobody owes anybody. The value moved.
- **Not ecash.** A Chaumian mint (Cashu-style) would give unlimited offline
  transfers with no pre-funding, but somebody has to be the mint, and a mint
  holds funds. That breaks boundary 1: *Macksie owns no user funds.* Worth
  revisiting only as a group's own explicitly-trusted node, never as a
  default.

## Honest limits

- **You must mint before you leave.** No connection, no new Notes.
- **Denominations are fixed.** No change-making offline unless the other
  person also holds Notes. Mint a spread, like cash.
- **Every sweep is an on-chain transaction with a fee.** Notes suit
  meaningful amounts, not splitting a coffee. Batch sweeps at home help.
- **A lost note key is lost value** until the timelock returns it to you.
  That is the cash metaphor working correctly, and Pocket already warns that
  losing a node can lose its balance.

---

## Implementation order

Slots into the wallet plan after on-chain send and receive:

1. Note script construction and the reclaim path (Miniscript keeps this
   auditable rather than hand-rolled).
2. Minting with denominations, and a batch-funding transaction.
3. Sealed Notes against Kin-known keys.
4. Handoff as a signed Kin event over Beacon, plus the QR fallback.
5. Auto-sweep and reconciliation on reconnect.
6. Bearer Notes with receipts, and the plain-language warning.
7. Expiry and automatic reclaim.

Steps 1 and 2 touch money and belong in the same review as the rest of
Treasury.

---

Sources consulted for prior art on offline and timelocked Bitcoin transfer:

- [nLockTime timelocks — Blockstream](https://help.blockstream.com/hc/en-us/articles/900005763063-How-do-nLockTime-timelocks-work)
- [Time-Locked Bitcoin Transactions](https://medium.com/coinmonks/time-locked-bitcoin-transactions-4f4e70523fb2)
- [Bitcoin timelock overview](https://www.nadcab.com/blog/bitcoin-timelock)
- [Instant off-line blockchain transactions (patent)](https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/12086798)
- [Offline mobile payment authorization with irreversibility assurance (patent)](https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/11481766)
- [Lockbox — BitcoinForHumans](https://github.com/humansinstitute/BitcoinForHumans/blob/master/lockbox/Lockbox.md)
