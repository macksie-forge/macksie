# 01 · Talk

## 1. What it is
Private one-to-one messages between members: text, voice notes, and calls.

## 2. How it works
- Core: `core/src/messages.rs` (store), `core/src/routes/messages.rs` (`/api/v1/talk`, `/api/v1/talk/media`), `core/src/routes/calls.rs` (`/api/v1/talk/call`, `/call/respond`, `/call/signal`, `/call/ice` — WebRTC-style signalling).
- Data: `talk-messages.json` in the Core state dir (mode 0600), a mutex-guarded in-memory copy rewritten whole on each send. Voice notes live in a media store beside it.
- The sender is never named in a request; the route takes it from the accounts session. `since` cursor for polling.
- **Vanishing**: a sender can set a fuse (1 hour / 1 day / 1 week). When it ends the record and any recording are deleted, with no tombstone. A message reported to the Table is snapshotted into the case first. Refused for family (kid) accounts.
- Append-only otherwise: no edit, no sender-side delete, no read receipts, no groups (stated as deliberate in the module header).
- Wake: a new message sends a content-free knock (`talk:<id>`) to a self-hosted ntfy (`core/src/wake.rs`). See app 26.
- Sync: same-identity multi-device sync of messages is in `core/src/sync.rs` (45 s interval). Federation relay to other identities: `core/src/federation.rs`, `routes/com.rs`.
- Gates: member session token; Talk paths are exempt from the node bearer token and check the session in every handler.

## 3. How it looks
- Desktop: `#/talk` (`linux-app/dist/app.js`, `faces.js` space 1). There is a smoke page `tests/talk-grid-smoke.html`.
- Porch: the homepage tile says "Members only: Talk lives in the app", so it is not a door (`public/index.html` lines ~620-621). That matches the brief.
- Design system: I read the shared tokens (`dist/shared/palette.css`: paper #FAFAF7, ink #1D2521, accent #5E2B97). I did not open the Talk screen's own styling. Android not checked.

## 4. How it connects
- Feeds: Table/Centre (reported words become cases), Meet (the 'photo mosaic until N messages' threshold counts Talk messages — `core/src/meet_photo.rs`), Wake (knock), Meet proposals (delivered as a message kind in the pair's thread).
- Fed by: Contacts, accounts/Kin (who may talk).
- Meetings (16) is the live-call neighbour.

## 5. Honest state
Built and live on the Core and desktop, per `docs/IMPLEMENTATION_STATUS.md` (updated 2026-12-06). **Stale-doc flag:** the module header still describes a "two-person test world" and says live calls are "NOT here", but `routes/calls.rs` exists, so the header is out of date. I did not exercise calls. Group chat is not built.

## 6. Gaps + smallest next step
- Gap: group conversations (Rooms covers many-voice talk, but not private groups).
- Gap: the 'vanish after first view' fuse is unbuilt (needs read receipts).
- Smallest step: update the module header so it matches the calls road, then decide whether groups belong in Talk or Rooms.

## Law check
No ads, tracking or ranking found. The wake carries no content.
