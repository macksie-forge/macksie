# 14 · Commons

## 1. What it is
The common ground: every place on Earth has a shared board, and there is a directory of real Florida businesses.

## 2. How it works
- Places: `core/src/places.rs`, `routes/places.rs` (`/api/v1/places/tree`, `/mine`, `/declare`, `/petitions/decide`, `/{id}`, `/chapter/volunteer|steward|welcome|pin|duty`). The skeleton is the World Pack, a read-only gzipped tree of 449,971 GeoNames places (world-v2026.1), loaded at boot from config. If the pack is not shelved the roads answer one plain sentence and nothing else breaks.
- Declaring a place as home, roots or road wakes it. States: dark, first light (1), hearth (2–8), village (9–32), chapter (33–332), city in full (333+), dormant. Records and boards are **never deleted**.
- People shelf shows counts only; below 33 members no names are listed, and no member listing switch exists yet.
- Directory: `core/src/directory.rs`, `routes/directory.rs` (`/api/v1/directory/coverage|search|places/{id}|businesses/{id}`). The README claims 1.45 million Florida businesses each with a comment thread; website tooling is `tools/build-directory-data.js`, `directory.js`, `public/directory.html`, `commons.html`.
- Chapters: stewards, volunteers, pins and duties per place.

## 3. How it looks
- Desktop: `#/commons` (places, rooms, business directory). Porch: `commons.html` (`<h1>The Commons</h1>`) and `directory.html`.

## 4. How it connects
- Feeds: Lantern (search uses the directory index), Plaza/boards, Gifts (cards sit on place boards), Chronicle. Fed by: Invite/joining (first board).

## 5. Honest state
Built partial. The place tree and directory roads are real; the directory coverage and figures are claims from README/doc, not counted by me. The people shelf is deliberately empty of names.

## 6. Gaps + smallest next step
- Gap: member listing switch; verification of directory size and freshness.
- Smallest step: add the 'coverage' road's numbers to the Commons screen so the claim is visible and checkable.

## Law check
Directory data is of businesses, not members. Confirm the source licence and that businesses can ask to be removed.
