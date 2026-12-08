# 19 · Bank

## 1. What it is
A public, watch-only page for the shared Bitcoin pot: anyone can check it, and no one can quietly change it.

## 2. How it works
- Core: `core/src/bank.rs`, `routes/bank.rs` (`/api/v1/bank`, `/accrual`, `/info`, `/address`). Website: `bank.js`, `public/bank.html`, `test/bank.test.js`; desktop/phone faces `tests/bank-phone.test.js`.
- **Watch-only:** the Core holds one public `bc1q…` address (from config) and no keys; a breach could not move a sat. A task polls mempool.space, with blockstream.info as fallback; the USD price comes from the primary only.
- "Never zero, never a guess": last good reading is cached (`bank-cache.json`) with its true timestamp; a never-read bank shows no figures at all.
- `bank-accrual.json` is an append-only daily closing row. Triggers latch: `multisig_due` (>= $10,000 or 0.25 BTC) and `split_due` (>= $1,000,000).
- **Address is empty** until the founder sets it; every tip line and the QR read that one value and say so (status doc, vision brief).
- `split.rs` divides the pot on paper by a points ledger and pays nobody; its table is stamped `settlement_status: "counsel_pending"`.

## 3. How it looks
- Porch: `bank.html`. Desktop: the clone files the Bank under space 19 "The Ledger" (`#/ward/treasury`), as 'the Bank is its public face'. Canonical #19 is Bank, so this is the stale naming.

## 4. How it connects
- Harp tips, Melee tips, Fair settlements (recorded only), the Split books, and Treasury value blocks (`routes/treasury.rs`, creator metadata only).

## 5. Honest state
Built, but **unlit**: no address set, no donations taken, Lightning not connected, split pays nothing. Honest on every face. Not a defect.

## 6. Gaps + smallest next step
- Gap: founder's wallet address; legal review (counsel) for a pot that divides money by points.
- Smallest step: founder sets the one address value, then verify the QR and the polling against the live chain.

## Law check
**Flag:** "The platform never charges / takes no cut." The Split books divide the pot among three 'doors' with eras and a reserve (`split.rs`). Whatever share goes to the founder or platform conflicts with the law unless it is explicit voluntary tipping. The header leaves the legal shape open, so keep it unlit until the percentages are reviewed against that law.
