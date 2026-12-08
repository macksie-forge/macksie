# 08 · Herald

## 1. What it is
Writing by Macksie's people: articles, newsletters and books, plus a news reader and a public Soapbox column.

## 2. How it works
- Core: `core/src/herald.rs`, `routes/herald.rs` (`/api/v1/herald/publications`, `/publish`, `/unpublish`, `/export`, `/feed.xml`, `/feeds/{feed_id}`).
- A publication (article / newsletter / book) is an owner-signed record (ed25519; limits: title 256 B, summary 8 KB, body 512 KB). Drafts stay private. Publishing flips a signed visibility field and exposes it on the LAN read surface and an RSS feed. **Public-internet hosting is a separate connector job, not built** (module header).
- News reader: four fixed BBC/Guardian starter feeds. Core fetches only reviewed feed IDs, redirects off, timeout, size cap, and shows summaries with a link to the publisher rather than republishing (`docs/ALL_WARDS_COMPLETION_PLAN.md`).
- Identity-key certification (binding the device key to a named identity) is a separate, open job.

## 3. How it looks
- Desktop: the clone's space 8 "The Herald" opens `#/ward/herald` (drafts, publishing, RSS).
- Porch: `public/herald.html` (title "The Herald", pinned plain-words copy, five-language `data-i18n`), tests in `test/herald.test.js`. The homepage line: news from named sources plus the Soapbox where anyone can post. Whether the Soapbox accepts anonymous posts, I did not verify.
- Palette: shared tokens; not opened per-screen.

## 4. How it connects
- Feeds: Wall/Plaza are separate. RSS out. Chronicle's timeline can list events. Harp's podcast feed pattern is the same RSS idea.
- Fed by: Mail (newsletter delivery is NOT built) and Library (books).

## 5. Honest state
Built partial. Local publishing slice and the reader exist; the plan doc still calls Herald a prototype pending hosting, certification, newsletter delivery, moderation and cross-node discovery. Status doc lists "Herald (written works and news)" as shipping in the Core.

## 6. Gaps + smallest next step
- Gap: a public host for published works, and newsletter delivery.
- Smallest step: a read-only public page that renders already-published, signed publications from one node.

## Law check
No ranking: feeds are in the order made. Reader links out rather than copying publisher content.
