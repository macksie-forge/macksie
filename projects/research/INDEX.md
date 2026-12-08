# App research index — 33 apps

Started 2026-12-07. Research and write-ups only; no code changed, nothing deployed, no member data touched.

## How this was gathered (read this first)
- The Bash tool failed all session with "Disk quota exceeded" (EDQUOT on /tmp/claude-1000). I could not run `hostname`, git, or any shell command, so **I cannot confirm this machine is bigtop**. I used only file Read/Glob/Grep/Write.
- Sources: `~/claude-desktop18-core` (Rust Core + desktop app, round 18) and `~/claude-website4-entrance` (the public website). **No Android tree exists on this machine** (`app-android*` not found), so every Android claim is from docs only and marked unverified.
- **Stale names:** both clones use older space names (Play, Know, The Ledger, The Strings; "The Gifts", "Files" etc.). Canonical names (Melee, Lantern, Bank, Harp) have not landed in either clone. `faces.js` SPACES (line ~2054) and `public/index.html` SPACE_NAMES (~585) are the tables to change. Each file notes its own mismatch.
- Design reference conflict: the brief says the desktop is the look's reference; `claude-website4-entrance/DESIGN.md` says the website is the reference and the apps copy it. Both share the same tokens (paper #FAFAF7, ink #1D2521, accent #5E2B97), so they agree in practice.

## Checklist
| # | App | Status | One-line honest state |
|---|-----|--------|-----------------------|
| 1 | Talk | done | Built and live; module header is stale about calls |
| 2 | Mail | done | Built; per-member key set by founder CLI; letters live on mail.macksie.com |
| 3 | Melee | done | Built partial; shelf/saves/results exist; clones still say "Play" |
| 4 | Lantern | done | Built partial; proxy+search real, no Tor; clones carry #4 as "Know" |
| 5 | Gifts | done | Built partial; Benevolence in Core, Patronage takes no money |
| 6 | Invite | done | Built and live; invite-only, founder-seeded |
| 7 | Photos | done | Built and live; shares one face with Library |
| 8 | Herald | done | Built partial; local publishing + reader, no public host or newsletter delivery |
| 9 | Library | done | Public shelf live on porch; no own desktop screen (shares Photos face) |
| 10 | Rooms | done | Built partial; Core + desktop face; porch honestly says not public |
| 11 | Ivy | done | Built partial; chronological feeds, upload/player; transcoding/captions open |
| 12 | Plaza | done | Built and live; flag: "King/Queen" wording in plaza.rs |
| 13 | Table | done | Built and live; public ledger; small-world stalls unverified |
| 14 | Commons | done | Built partial; place tree + directory roads real, figures unverified |
| 15 | Shops | done | Built partial; orders are asks, no payment path by design |
| 16 | Meetings | done | Built partial; needs LiveKit (not confirmed running); relay rooms unbuilt |
| 17 | Forge | done | Built partial; git hosting real, extension trust pipeline missing |
| 18 | Workbench | done | Built partial; work/papers/houses/invoices in Core; blurs with #19 in clone |
| 19 | Bank | done | Built but unlit (no address); flag: Split books vs "no cut" law |
| 20 | Harp | done | Built partial; metadata/queue/discovery; WMA unplayable; clones say "The Strings" |
| 21 | Fair | done | Built partial; storage market S1, settlements recorded not paid |
| 22 | Dù | done | Post only: reserved, protected hexagon; companion itself unbuilt |
| 23 | Field | done | Core built (stones/rendezvous/bloom); phone face unverified; no desktop face |
| 24 | Watchpost | done | Unbuilt, verified: zero Core code; honest placeholder only |
| 25 | Beacon | done | Prototype, on founder hold; relayed_links hardcoded 0; tile wording != code |
| 26 | Wake | done | Core half built (content-free ntfy knock); phone half unverified |
| 27 | Sentry | done | Camera unbuilt; location sharing exists under another label; name clash with Wall page |
| 28 | Road | done | Core pack server built; phone face unverified; anonymous traffic probes need a switch |
| 29 | Meet | done | Built partial; ladder rungs 1-4 + server-side pixelation; troll road vs member bond unclear |
| 30 | All Apps | done | Built and live on desktop (arrange, picker, groupings) |
| 31 | Wall | done | Built partial; chained publish log; no kit signing; two "walls" confuse |
| 32 | Files | done | Built partial; read-only sync/backup face, needs Syncthing; no own file browser |
| 33 | Centre | done | Built and live; recovery/export screens not found |

## Cross-cutting findings (for the founder)
1. **Canonical rename not landed in either clone:** Play→Melee (3), Know→Lantern (4), The Ledger→Bank (19), The Strings→Harp (20). One table in each clone: `faces.js` SPACES, `public/index.html` SPACE_NAMES, plus the tests that pin them (`faces.test.js` ~516, `api.test.js` ~142-154). Open question: where do Know's discussion boards go once #4 is Lantern?
2. **"No kings" wording:** `plaza.rs` calls topic founders "King/Queen" (app 12).
3. **"Platform takes no cut":** the Split books (`split.rs`, app 19) divide the pot among three doors by era with a reserve; legal shape is "counsel pending". Keep unlit until reviewed against the law.
4. **Name collisions:** Sentry (camera vs location sharing, apps 27/31); Wall (Kit Wall vs Plaza picture wall, app 31); Beacon (tile text vs WireGuard code, app 25); Sentinel (safety reports) vs Sentry.
5. **Unverified surfaces:** Android (no tree here), live behaviour of everything (nothing was run), and the Mail/Meetings/Wake dependencies on external servers (mail.macksie.com, LiveKit, ntfy).
6. **Workflow blocker:** the Bash tool is out of disk quota. The round-18 report shows the earlier runs used `CLAUDE_CODE_TMPDIR=/home/maxwell/claude-tmp`; the session needs that set (or space freed) to run commands. I deleted nothing.

All 33 files written. Status: COMPLETE (research from source reads only; see "How this was gathered").
