# 27 · Sentry

## 1. What it is
Meant to be a device standing guard, such as an old phone used as a camera. The camera is not built.

## 2. How it works
- **Camera node: unbuilt.** `faces.js` n=27 note: "The camera node is not built yet, on any surface. What exists today is location sharing, in the phone app — it does not wear Sentry's name here." The homepage tile says "Sentry is still being built".
- What does exist under the Sentry name in code: **location sharing** (`core/src/location.rs`, `routes/location.rs`: `/location/share|publish|circle|me`). The Core's comments call its consent rules "the Sentry consent law" (`game.rs`, `nav.rs`, `server.rs`).
  - Off by default; turning off wipes the stored position; the Core refuses positions while off; latest fix only, no history; visible only to the member's invite circle; no public read.
- **Naming conflict:** the website Wall page (`public/wall.html`) lists "The Sentry" as "Location sharing... a finished kit in the app, free", while the homepage tile says Sentry is a camera still being built. Two different things share one name.
- Separately there is `sentinel.rs`/`routes/sentinel.rs` (safety reports, signed owner decisions), a different app despite the similar name.

## 3. How it looks
- Desktop and porch: non-door hexagon with the honest line. Phone: location UI is claimed by the status doc; unverified here.

## 4. How it connects
- The Field (23) rides its consent; the Road (28) deliberately does not touch its store; Invite circle (6) is the audience.

## 5. Honest state
**Unbuilt as Sentry (camera).** Location sharing is built under another label. Verified: no camera code in the Core.

## 6. Gaps + smallest next step
- Gap: the name collision; the camera design.
- Smallest step: decide whether location sharing is Sentry or a separate kit, and make the Wall and the tile say the same thing.

## Law check
Location design is strong. A camera node would need the same off-by-default, member-only, no-history rules, and no cloud upload.
