# 07 · Photos

## 1. What it is
Your photographs, kept by you, shared only with people you choose.

## 2. How it works
- Core: `core/src/library.rs` (the shelves), `core/src/pic.rs` + `routes/pic.rs` (signed albums, `/api/v1/pic/albums/*`, including `read-kin` for grants), `routes/library.rs` (`/api/v1/library/photos`, `/albums`, `/label`, `/publish`, `/unpublish`, `/plaza`), `core/src/photoscreen.rs`.
- The node's pictures, files and music are three plain folders served **only to the node's owner**. Anyone else sees a picture only by the owner's exact signed grant (Kin). Files arriving by sync appear on a minute rescan.
- Albums and labels live in `library-keepings.json` (0600), not in the synced folders.
- Publishing to the Plaza wall: the chosen picture's bytes pass an EXIF/XMP/text-chunk strip; only the stripped copy is served. The original is never modified or served by the wall roads.
- "House's first look" (`photoscreen.rs`): a weak on-node check that can only **flag** a possible person or printed text for the Round Table; clearing is always human.
- Versions: `/library/versions/{id}/restore|forget`.

## 3. How it looks
- Desktop: the clone's space 7 "Photos" routes to `#/ward/portrait` (the Portrait face carries Photos, the Library shelves and Files browse together). Albums are a stack space (grouping kind "Photos album").
- Porch: `public/photos.html` is the public shelf only. The homepage says a member's own photos are not public.

## 4. How it connects
- Feeds: Plaza wall (12), Teddy Quest shelves (`routes/teddy.rs`), Meet (profile photo, mosaicked until the Talk threshold).
- Fed by: Files sync (32) and the desktop picture root. Library (9) shares the Portrait face.

## 5. Honest state
Built and live on the owner's node. The public shelf depends on the Round Table clearing photos. I did not view any photo or run the screen.

## 6. Gaps + smallest next step
- Gap: Photos and Library share one face (`#/ward/portrait`), which blurs two canonical apps.
- Gap: the 'photos on every screen in the house' goal (vision brief) needs a TV client; I found none.
- Smallest step: give Photos its own route and heading so the tile and the screen agree.

## Law check
No child or family photos on public pages is the vision-brief rule; the public shelf is gated by human review, which supports it.
