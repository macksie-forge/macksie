# 13 · Table

## 1. What it is
The Round Table: members who choose to sit judge reported words, and every decision is written in a public list.

## 2. How it works
- Core: `core/src/table.rs`, `routes/table.rs` (`/api/v1/table`, `/seat`, `/flag`, `/vote`, `/mark`, `/appeal`, `/appeal/vote`, `/conduct`, `/knock`, `/statement`, `/carry`, `/hunt/record`, `/hunt/checklist`). Governance routes `routes/governance.rs` and `core/src/governance.rs`.
- A flag opens a case with the words **snapshotted** into it. Sitting is voluntary. Only seated members vote, never on their own words, one verdict each. A case decides the moment one verdict (keep/remove) holds a majority of eligible voters (seated at that moment, minus the author). A tie stays open.
- Execution is automatic: remove marks the message removed (record kept); keep closes it.
- The ledger of cases and verdicts is **public** to all members.
- Ten Marks: the flag grew a language (Rise/Sink etc.). Ivy, Rooms and Meetings reuse the marks; Ivy collapses on net Sink.
- Appeals, conduct and a "Hunt" record exist as roads. The Hunt is described as "in embryo".
- Local listener only, session-checked (no LAN router).

## 3. How it looks
- Desktop: the clone's space 13 "The Table" opens `#/ward/court` (proposals, voting, appeals). Porch: `public/keepers.html` "THE ROUND TABLE", tests `tableface.test.js`; homepage describes reports and held posts read there with a public decision list.
- The Centre (33) is where cast words land.

## 4. How it connects
- Fed by: Talk, Rooms, Ivy, Plaza, Photos (first-look flags), Meetings.
- Feeds: Centre (Dark Side room), Benevolence (mint suspension), the porch's public ledger.

## 5. Honest state
Built and live in the Core; porch face exists. Covered by `centre.test.js` and `tableface.test.js` as names. I did not read vote-counting code beyond the header, so the majority rule is as described, not independently checked.

## 6. Gaps + smallest next step
- Gap: how a small world with few seated members behaves (a case can stall). Role separation and staffing are open in the plan doc.
- Smallest step: show 'seated: N, needed: M' on every open case in plain words.

## Law check
Fits "no kings": votes by seated members, no founder in the loop. The founder is still the root of everything operationally.
