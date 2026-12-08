# 29 · Meet

## 1. What it is
A courting room for adults: two people climb from a blurred card to a name, one step at a time, and only when both say yes.

## 2. How it works
- Website: `claude-website4-entrance/meet.js`, `public/meet.html`, tests `meet.test.js`, `meet2.test.js`, `meetpixel.test.js`. Core: `routes/bond.rs` (`/api/v1/bond`, `/ask`, `/answer`, `/end`, `/propose`, `/propose/answer`, `/api/v1/meet/pass`), `core/src/meet_photo.rs`.
- v1 header (`meet.js`): lives on the **troll road**, troll accounts only; member entry is "designed, unbuilt". The privacy ladder: 1) anonymous mask name, three symbols, one photo; 2) an 18+ oath logged with its time; 3) a heart from both sides makes a match, and only matched pairs can write; 4) the photo unblurs only after **33 messages each way**. Not in v1: the clear picture opt-in beyond the threshold, video, the name reveal. Either side may end a thread; it seals and keeps its record.
- **Photo privacy is server-side:** the whole face is served only to its owner and to a match that cleared the threshold; everyone else gets a pixelated derivative with the detail destroyed, and if one cannot be made the road refuses (`meet_photo.rs` makes the mosaic). The count is the pair's Talk messages.
- Bond routes: the two-key courting link between member accounts, a Proposal inside it (delivered as a Talk message of the proposal kind), and a sealed pass the member carries into Meet. They act only as the signed-in member and name only the other member.

## 3. How it looks
- Porch: `meet.html` (door, public page). Desktop: no face yet ("Meet stands on the website and in the phone app"). Android: claimed by the status doc, unverified.

## 4. How it connects
- Talk (the thread and the count), Photos (the picture), Accounts (bond state), Table (reports), Centre (adult gate pattern).

## 5. Honest state
Built partial. The ladder's first rungs and the byte-level pixelation are built; upper rungs and member entry are unbuilt. Two entry roads (troll road on the website, member bond in the Core) exist, and I could not tell how they join.

## 6. Gaps + smallest next step
- Gap: how a member gets into Meet from the app; the name-reveal rung.
- Smallest step: write the one-page map of troll road vs member bond so the two stop looking like separate products.

## Law check
Strong on privacy. Watch: an adult, anonymous, photo-based room needs moderation staffing before invites widen (plan doc lists this as open).
