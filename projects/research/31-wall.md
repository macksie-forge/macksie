# 31 · Wall

## 1. What it is
The public shelf of add-ons (kits) for Macksie: look at a kit's plain-words label, then hang it in your app.

## 2. How it works
- Core: `core/src/wall.rs`, `routes/wall.rs` (`/api/v1/wall`, `/wall/install`, `/wall/remove`). `wall.json` (0600) holds `kits`, an append-only hash-chained `publish_log` (re-publishing never silently replaces: each entry hash chains the one before; the store exposes an `index_hash`), and per-member `installed` lists. A member with no record holds everything that stands; taking one off is recorded.
- Publishing is `forge publish`'s act: it validates the LABEL (what the kit does, asks, where it talks, what it keeps), checks claimed permissions against the app's real manifest, and fingerprints the source. This is the "signed-index discipline" in the small.
- Desktop route `#/wall` ("your kit shelf: take a kit down, give it back"). The picker and arrangement use `kitDirectory()` in `faces.js`.

## 3. How it looks
- Porch: `public/wall.html` ("THE WALL"), five-language strings, kits with a "Where it stands" status line. The homepage says adding a kit happens in the app, for members.

## 4. How it connects
- Forge (17) publishes; All Apps (30) hangs; Sentry's location kit is on the shelf (naming clash, see app 27).
- The brief's example "Photos → Wall/Plaza" refers to the Plaza picture wall, which is separate from this Kit Wall; I found no Photos → Kit Wall data flow.

## 5. Honest state
Built partial: shelf, labels, install/remove, chained log. Kit signing and sandboxing are not there (Forge doc: extension trust pipeline missing). I did not count the kits on the shelf.

## 6. Gaps + smallest next step
- Gap: the two meanings of "wall" (kit wall vs Plaza picture wall) will confuse members.
- Smallest step: give the Plaza picture wall a plain name that is not "Wall".

## Law check
No ads, no ranking. The log makes quiet edits visible, which supports the no-kings law.
