# 05 · Gifts

## 1. What it is
Where members offer and ask for help, time, skills or things, and earn standing for helping.

## 2. How it works
- Core: `core/src/benevolence.rs`, `routes/benevolence.rs` (boards, cards, answer/accept/withdraw, close, hearths, gifts, the Book, standing, suspensions). Campaign side: `core/src/patronage.rs`, `routes/patronage.rs`.
- Lifecycle: post an OFFER or ASK card on a place board, someone answers, the poster accepts, a Talk thread opens, then a **two-key close** (both sides). Standing is minted only at a completed close, never on posting.
- Standing is written to an append-only hash-chained `standing.jsonl`. Mint bands: helper 3/9/33 by size (Errand/Task/Day), receiver 3, a named third-key witness 3. Caps: weekly mint cap, reciprocal-pair cap, cluster discount, and the Round Table's mint suspension. The header admits Sybil resistance is **unsolved**.
- Hearths: an organisation gets no account, only a named hearth kept by one member who answers for it.
- Patronage: signed campaign terms and updates, owner-only edits, LAN reads of open campaigns. **It accepts no money** (header).
- Paid work mints no Standing (Work, app 18).

## 3. How it looks
- Desktop: the clone's space 5 is "The Gifts", routed to `#/ward/patronage` (the campaign face). The Benevolence boards face was not located by name in what I read.
- Porch: `public/gifts.html` is a public page; the homepage says offering and asking happen in the app, for members.

## 4. How it connects
- Feeds: the Book and Standing (shown with the Bank/Ledger), Talk (the thread), Table (suspensions).
- Fed by: Places/Commons boards (14) — cards live on a place board.
- Work (18) borrows its hash-chain helper.

## 5. Honest state
Built partial. Benevolence B1–B3 slices are in the Core; Patronage takes no payment. The desktop face I could confirm is the campaign page; I did not find the card board face by name.

## 6. Gaps + smallest next step
- Gap: a Benevolence board face on desktop (or confirmation it exists).
- Gap: Sybil resistance.
- Smallest step: add the Benevolence boards screen under #5 so the room matches its sentence.

## Law check
Watch item: **Standing is a score**. It is earned, not ranked or served by an algorithm, but anything that sorts people by it would break "no kings / no algorithm". Keep it a record, not a ladder.
