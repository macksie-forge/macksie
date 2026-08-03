# Treasury: a real Bitcoin wallet across the Linux and Android apps

**Written by:** Claude, 2026-08-01. Design proposal — not yet implemented.

Scope: Macksie OS is now a separate project. This document is about two
apps — Linux desktop and Android — being fully functional, syncing
correctly, and holding Bitcoin.

---

## Starting position

There is **no Bitcoin code in the repository today.** `value.rs` (466 lines,
8 tests) has a `PaymentRail::Lightning` variant, but its own doc comment is
explicit:

> Core only validates split arithmetic, signatures, and bounds. It never
> custodies funds and never talks to a payment rail directly.

That was the right call then and it is a good foundation now: `value.rs`
handles *who is owed what*, which is a separate problem from *holding coins*.
Keep that separation.

What sync does today is narrower than you may think: **messages and
trusted-device lists only.** Not files, not wallet state, not Ward data.
"Sync exactly how we want" is most of the work here, and it is a prerequisite
for the wallet, not a companion to it.

---

## Three hard rules

### 1. The wallet seed is never derived from the identity key

This is already in the charter's never-list, and it is right. Identity keys
get used constantly, exported for backup, and live on every device. Money
keys should be boring, rarely touched, and independently recoverable.

Compromising your identity must not cost you your coins. Losing your coins
must not cost you your identity.

### 2. On-chain before Lightning

Lightning is the stated ambition and it should stay the ambition. It is also
the wrong thing to build first, for reasons that are about money, not effort:

- A Lightning node must be **online to defend its channels**. A phone in
  doze is not that.
- **Losing channel state loses funds.** Not "inconveniences you" — loses
  them. Static channel backups reduce this to "you can usually force-close",
  which is not the same as safe.
- Channel state fights with multi-device sync at a fundamental level. Two
  devices sharing Lightning state can and will publish a revoked state and
  be penalised.

On-chain has none of these properties. Losing a device with an on-chain
wallet costs nothing if you have the seed.

**Build on-chain. Prove it for months. Then revisit Lightning as its own
project, probably running on an always-on machine rather than the phone.**

### 3. Testnet, then signet, then small amounts, then a review

Nothing here touches mainnet with meaningful money until an independent
security review has happened. This is the one area of Macksie where a bug is
not a bug report — it is somebody's savings, and eventually it will be
somebody who is not you.

---

## Proposed architecture

### Library: BDK (Bitcoin Dev Kit)

Rust, descriptor-based, maintained, and designed for exactly this. It gives
address derivation, UTXO tracking, coin selection, PSBT construction and
signing without hand-rolling consensus-adjacent code.

**Do not hand-roll any of this.** The list of projects that lost money
writing their own wallet logic is long and includes people much better funded
than us.

### The multi-device problem, and the answer

The dangerous naive design is: same wallet, same UTXO set, two devices both
signing. They will build conflicting transactions from the same coins,
producing stuck or replaced payments and a very bad afternoon.

Two safe answers. The recommended one uses what Macksie already has:

**One signer, watch-only everywhere else.**

- The **phone holds the seed** and is the only thing that signs. It is your
  always-on device and it already has hardware-backed key storage —
  `AndroidKeySecretStore.kt` exists for precisely this class of secret.
- The **Linux app is watch-only.** It holds the *public* descriptor, so it
  can show balance, history, and generate receive addresses, but it cannot
  spend.
- When the desktop wants to spend, it builds an unsigned **PSBT** and sends
  it to the phone as a signing request. You approve it on the phone. The
  signed transaction comes back and is broadcast.

That flow is not a workaround. It is a hardware-wallet security model, and
Macksie already has the transport for it: **a signing request is a Kin
event** between two devices of one identity, signed and delivered over the
existing sync path.

The alternative — separate BIP32 accounts per device, so their UTXO sets
never overlap — avoids the conflict but splits your balance across devices
and doubles the backup burden. Worse mental model, not recommended.

### Where the seed actually lives

- **Android:** encrypted with a key held in the Android Keystore, so the
  seed is unusable if the file is copied off the device.
- **At rest generally:** `key_derivation.rs` already implements Argon2id with
  chosen parameters, and `platform_secret.rs` already abstracts
  host-protected secrets. Reuse both. Do not introduce a second crypto path.
- **Backup:** a standard BIP39 seed phrase the user writes down on paper.
  Not in Vault, not in Sanctuary, not synced, not in any backup this project
  controls. If Macksie can restore your Bitcoin without you, so can anyone
  who compromises Macksie.

This is a place where the project's usual instinct — back everything up,
make it recoverable — is exactly wrong.

### Chain data

A full node is out of scope for a phone. Use Esplora or Electrum servers,
with the server configurable and defaulting to something reputable, and be
honest in the UI that this reveals your addresses to whoever runs it.
Long-term, someone running their own Electrum server on megadesk is the
sovereign answer, and it fits the project's whole thesis.

---

## How this maps onto the Wards

- **Treasury** — the wallet itself: balance, receive, send, history. The
  concept board for Treasury already shows exactly this, including the
  send/receive/scan actions.
- **`value.rs`** stays what it is: signed attribution of who is owed what.
  When a payment happens, a `ValueEvent` records the claim. Treasury does the
  moving; value.rs does the accounting. Keep them apart.
- **Patronage and Faire** become possible once Treasury can pay, which is
  why those three sit together as `COMING SOON`.

---

## Honest sequencing

1. **Fix sync first.** Today it moves messages and device lists. A wallet
   whose history does not reliably reach the desktop is worse than no wallet
   on the desktop. This is the real prerequisite.
2. Add BDK behind a `treasury.rs` module, testnet only, watch-only.
3. Receive addresses and balance on both apps. No spending yet.
4. Seed generation and encrypted storage on Android.
5. PSBT signing flow over the existing device-sync transport.
6. Signet, then mainnet with an amount you would shrug at losing.
7. Independent security review before anything else.

Steps 1 to 3 are ordinary engineering. Step 4 onward is the part where
mistakes cost money, and it should move slowly on purpose.

---

## What I need from Maxwell

Two decisions that change the build:

1. **Which device holds the keys?** Recommendation: the phone, with the
   desktop watch-only. The alternative is desktop-as-signer, which is more
   convenient and less safe.
2. **How much money is this eventually for?** A wallet holding £50 of
   spending money and a wallet holding real savings are different products
   with different review requirements. Say which you mean, because it changes
   how paranoid step 7 has to be.
