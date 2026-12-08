# 21 · Fair

## 1. What it is
A market where members sell spare disk space and machine time to other members, in the open.

## 2. How it works
- Core: `core/src/market.rs`, `routes/market.rs` (`/api/v1/market/storage/contracts`, `/storage/challenge`, `/compute/jobs`, `/jobs/mine`, `/jobs/{id}/fail`); `core/src/compute.rs`; `core/src/member_backup.rs` (held envelopes); `macksie-jobrunner` binary.
- Slice S1 is the **storage market**: a standing offer, a contract, sealed envelopes under `held-market/<contract>`, a standing proof-of-storage record, and a monthly settlement **recorded, never moved** into the Ledger face.
- Prices are free-form text written by the seller ("sellers price freely", founder, 2026-11-29). No money moves; the Rail is unlit.
- The free inviter backup copy (`held-backups/`, gift quota) and market holding (`held-market/`, contract quota) never touch.
- Family accounts are refused at every road: the Fair is absent in the family version.

## 3. How it looks
- Desktop: `#/fair` ("the storage and compute market, and your own part in it"). Porch: homepage says it is for members in the app, so not a door. (Note: the clone calls it "The Fair"; the brief says Fair.)

## 4. How it connects
- Backup (daily automatic backups to chosen holders), Workbench Ledger (settlement record), Bank/Rail (unlit), Files.

## 5. Honest state
Built partial: storage side S1 in Core with a desktop face. The compute side has job routes; I did not read how far they go. No payments.

## 6. Gaps + smallest next step
- Gap: compute market depth; real settlement.
- Smallest step: write what the compute routes actually do into a one-page note and test one job end to end on two nodes.

## Law check
Platform takes no cut in the read code. The sellers set their own prices, which the law allows. Check that any future fee is member-to-member only.
