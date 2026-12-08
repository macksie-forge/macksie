# 20 · Harp

## 1. What it is
Music and podcasts: play your own library, follow podcasts, and let listeners tip artists.

## 2. How it works
- Core: `core/src/harp.rs` (signed track metadata and a queue), `routes/harp.rs` (`/api/v1/harp/tracks`, `/queue`, `/discover`, `/episodes`, `/downloads/{id}`, `/shows/{id}/feed.xml`), `core/src/podcast_index.rs` (Podcast Index discovery), `routes/comments.rs` (held show comments). Music files come from the library's music root (`routes/library.rs` `/library/music`).
- The `harp.rs` header says it is deliberately narrow: signed metadata and queue order only, **no audio storage or playback state**. Playback is client-side. A track can reference a Treasury value block (creator/collaborator split metadata only; no wallet, invoice or settlement path).
- Radio is an always-on queue.
- Open: 1,367 WMA tracks the apps cannot play (founder decision pending).
- The clone's header says "Audio has always been the free speech zone."

## 3. How it looks
- Desktop: the clone calls space 20 "The Strings" and routes to `#/ward/harp` ("music and podcasts", `music-smoke.html` test page). Canonical name is Harp. Porch: `public/harp.html` and `podcast.html` ("The Podcast Room", exports an OPML shelf).

## 4. How it connects
- Treasury/Bank tips (19); Library (9) (the brief's Harp → Library feed — no code found); Herald (RSS pattern); Files sync carries the music root.

## 5. Honest state
Built partial. Metadata, queue, discovery and desktop face exist; playback quality and WMA are unresolved. Public-music hosting needs rights and takedown operations (plan doc). I did not play anything.

## 6. Gaps + smallest next step
- Gap: WMA playback; rename in tables; a Harp → Library link.
- Smallest step: transcode-on-sync or a WMA decoder decision from the founder; rename "The Strings" to Harp in `faces.js` and `index.html`.

## Law check
No ads or tracking seen; tips only. Rights handling for public hosting is a risk to keep in view.
