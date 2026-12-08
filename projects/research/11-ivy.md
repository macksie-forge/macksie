# 11 · Ivy

## 1. What it is
The video house: short, middle and long films you can watch, share, and keep your own channels in.

## 2. How it works
- Core: `core/src/ivy.rs`, `routes/ivy.rs` (public videos and stream, private videos, cover, publish, place, comments, mark, like, feeds latest/following, creators, follows). IPTV: `core/src/iptv.rs`, `/iptv` and `/api/v1/iptv/catalog`; desktop `ivy.js` + `tests/ivy.test.js`.
- Private by default; **publish is an explicit act** (LAN surface), after a rights/permission attestation. Limits (plan doc): 64 MiB per file, 500 videos / 4 GiB library. Adult-labelled and unlabelled videos are hidden by default; labels are self-reported and not verification.
- **Two feeds only: Latest and Following**, both newest-first. The header says there is no ranking, no personalisation, no engagement weighting anywhere in the file.
- A "like" is a Rise mark from the Table's Ten Marks; a clip with enough net Sink leaves the feeds. A demoted member's new clip is born held until a seated Table member places or refuses it.
- Uploads are stripped at the door: cover frames lose EXIF; videos lose capture time, GPS and camera/encoder names (`library::strip_video_bytes`), and an unstrippable video is refused.
- Gap stated in the header: no generic follow machinery exists, so follows are Ivy's own edges.

## 3. How it looks
- Desktop: `#/ward/ivy` "films, and your own channels". Porch: `public/ivy.html`; the homepage says no channels are provided, bring your own playlist or provider login.

## 4. How it connects
- Table (13) for moderation and marks; Centre (33) shares the adult gate; Library (9) strip code is reused; Lantern's link ranking mirrors IPTV opening.

## 5. Honest state
Built partial. Upload/library/player exist; the plan doc lists transcoding, captions, quotas, community moderation, formal rights handling and cross-node delivery as open. Federation is waiting on the founder.

## 6. Gaps + smallest next step
- Gap: transcoding and captions; storage cost control.
- Smallest step: captions upload (a sidecar file served beside the stream).

## Law check
Passes: no algorithm, chronological feeds, metadata stripped. Watch: video hosting costs vs 'platform never charges'.
