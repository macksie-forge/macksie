# 30 · All Apps

## 1. What it is
The drawer: every app and add-on you keep on this device, in one place.

## 2. How it works
- Desktop route `#/apps`, listed in `FUNCTIONING_NODES` (`linux-app/dist/app.js` line 74: "Space 30 · Every App On This Computer"). A modules/arrange system sits behind the butterfly: `core/src/arrangement.rs` + `routes/arrangement.rs` (`/api/v1/arrangement`, `/reset`, `/device`, `/device/drop`) and `core/src/groupings.rs` (`/api/v1/groupings`, `/save`, `/remove`).
- Arrangement file (`arrangements.json`, 0600, per member): records only what differs from the house set — a hung kit per space, quiet spaces, pinned spaces, and device overrides. Dù (22) and the Centre (33) can never be changed. A hung kit stands in front and the home room stays one flip behind; **nothing rotates on its own**.
- A first-time **module picker** appears once; frame rooms (Talk, Table, Wall, Files) always stand. Groupings: named collections in Play (3), Photos albums (7) and All-Apps groups (30).
- Search over spaces: words must all appear in name, line or face.
- The arrangement rides member backup and file sync; no new transport.
- Family accounts: a parent arranges a family member's butterfly (`routes/family.rs` `/family/arrangement`).

## 3. How it looks
- Desktop: the drawer is also the butterfly's "Modules" page, with a keyboard-navigable overlay drawer (round 18 fixed focus). Porch: homepage tile says it "lives on your devices, in the app" so it is not a door.

## 4. How it connects
- Wall (31) provides the kits; Forge (17) makes them; every app's tile reads from here.

## 5. Honest state
Built and live on desktop (butterfly, arrange, picker, groupings). Android drawer unverified.

## 6. Gaps + smallest next step
- Gap: the clone's space names are stale; the arrangement's number-to-name table must follow the canonical 33.
- Smallest step: change names in one table (`faces.js` SPACES) and its tests (`faces.test.js` line ~516).

## Law check
Member-controlled, no algorithmic ordering ("nothing rotates"): consistent.
