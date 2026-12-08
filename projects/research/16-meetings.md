# 16 · Meetings

## 1. What it is
Calls and rooms of many people; a meeting is never recorded.

## 2. How it works
- Core: `core/src/meetings.rs`, `routes/meetings.rs` (`/api/v1/meetings`, `/{id}/posts|join|hand|host|leave|move`, and `/api/v1/lives/*` for public "lives").
- A meeting is **a room with a door, never a link**. State in `meetings.json` (0600): name, members, stage (max 9), ordered hand queue, floor voices, and a thread of posts capped at the last 500.
- Media: **LiveKit** is a dumb media pipe the Core commands. The Core mints HS256 access-token JWTs for named members of named rooms and talks to the SFU through a hand-written Twirp client. Hearth rooms are sealed by default with a 32-byte E2EE key spoken only in a member's join answer.
- Relay placement exists in shape but **creating one refuses plainly** (slice M2 not built).
- **No recording code or road exists** and the header says that is by design ("law is absence, not a setting").
- Lives: `website4/lives.js`, `test/lives.test.js`.

## 3. How it looks
- Desktop: `#/meetings` ("the rooms, their words, and the lives"). Porch: the homepage tile says calls and rooms, never recorded; I did not find a dedicated meetings page, only lives.
- Not opened per-screen.

## 4. How it connects
- Talk (calls signalling is separate and lighter), Rooms (text-only many-voice), Table (marks reused), Work/Workbench (meetings tied to work not verified).

## 5. Honest state
Built partial. Needs a LiveKit server (config), which I could not confirm is running. Relay rooms unbuilt. I could not test audio/video.

## 6. Gaps + smallest next step
- Gap: relay rooms; proof that LiveKit is deployed on the founder's machines.
- Smallest step: add a plain 'media server is / is not reachable' line to the Meetings screen.

## Law check
Never recorded; E2EE key handling is the sensitive part and should get a security review.
