# 18 · Workbench

## 1. What it is
Your own makings and working business: work you offer or need, papers you sign, and houses (small organisations) you tend.

## 2. How it works
- Work Board: `core/src/work.rs`, `routes/work.rs` (`/api/v1/work`, `/records`, `/mine`, `/{id}/take|close|withdraw`, `/comments/held`). Posts in `work.json`; **Work Records** in an append-only hash-chained `work-records.jsonl`.
- **Paid work mints no Standing, ever.** A job closed by both parties mints a record of an act (who, what, when, both keys): a list, never a score or ranking. A test pins that the record shape has no standing field. Prices are free-form words.
- Papers: `core/src/papers.rs`, `routes/papers.rs` (`/papers`, `/agreements`, `/{id}/grant|revoke-grant|edit|sign|verify`).
- Houses: `core/src/houses.rs`, `routes/houses.rs` (`/houses/{id}/hands|room`): an owner and their hands.
- Ledger: `core/src/ledger.rs`, `routes/ledger.rs` (`/ledger`, `/invoices`, `/{id}/paid|unpaid`). Invoices are payment requests; **no money moves here**; the payer marks paid, the issuer can mark unpaid.
- Splits: `split.rs`, `routes/split.rs` — see Bank (19).

## 3. How it looks
- Desktop: `#/workbench` ("Work, Papers and Houses"). The invoices face is filed under space 19 (The Ledger) in the clone. Porch: homepage says "for members in the app", so not a door.

## 4. How it connects
- Benevolence shares the hash-chain helper but is deliberately separate; Shops orders show in the Ledger; Meetings (16) and Talk carry the conversation.

## 5. Honest state
Built partial: board, records, papers, houses, invoices exist in Core. I confirmed route names and headers, not UI screens in detail.

## 6. Gaps + smallest next step
- Gap: the Ledger face lives under #19 in the clone, so Workbench and Bank blur; payments unlit.
- Smallest step: move 'invoices' under the Workbench screen and keep #19 for the public treasury.

## Law check
Good: no score from paid work, no ranking. Money is recorded, not moved.
