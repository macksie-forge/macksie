# THE BANK — deploy recipe (NOT deployed; the merge-master owns live)

*Built 2026-11-28 in this copy, against canonical base eb38d0e.
Suite in this copy: **88/88** (`node --test --test-concurrency=1 …`;
at default concurrency this VM's CPU starvation flakes unrelated
files — pre-existing, environmental; serial is the true read).*

## What ships

| File | Change |
|---|---|
| `bank.js` | NEW — watch-only poller + cache + `/api/v1/bank` view (TREASURY-WALLET.md §§4–6) |
| `public/bank.html` | NEW — the /bank room: unlit stone by default; figures render as content, chrome stays signs |
| `public/vendor/qrcode.min.js` | NEW — qrcode-generator 1.4.4 (MIT, Kazuhiko Arase), fetched from jsDelivr; the deposit path uses no outside QR service (§6) |
| `server.js` | 4 hunks: require `bank.js`; engine from env + `createHandlers`; route `GET /api/v1/bank`; `GAME_PAGES` += `/bank.html`, `/vendor/qrcode.min.js`; `CLEAN_PATHS` += `/bank` |
| `public/commons.html` | 1 hunk: the ● door joins the Commons nav (§6 placement: door page + commons) |
| `package.json` | test script += `test/bank.test.js` |
| `test/bank.test.js` | NEW — 10 tests: unlit stone, fixture figures, failover, malformed-reading refusal, price-stale, last-good retention, unreadable-never-zero, served room, wordless face |

## Merge notes (canonical has moved since the base)

Canonical gained the Knight's Library after this copy's base
(`library.js`, `/library.html`, `/api/v1/library`). The bank hunks do
not overlap it **except** two shared lines — merge, don't replace:
- the require block (library at line 16; bank joins after `rss.js`);
- `GAME_PAGES` / `CLEAN_PATHS` (keep `/library.html` + `/library`,
  add the bank entries alongside).

In this copy's git: one commit on top of eb38d0e —
`git cherry-pick` it onto current canonical and resolve those two
lines, or apply the files and hand-merge the two lines.

## Deploy steps

1. Land the merge on canonical; run the full suite serially
   (expect 88 + the library tests, all green).
2. Backup: copy the live OVH tree to
   `public-pre-bank-2026-11-28.bak/` (dated, beside the others).
3. Ship the seven files above to OVH; restart `macksie-entrance`.
4. Verify from outside: `GET /bank` → 200 (unlit stone);
   `GET /api/v1/bank` → `{"ok":true,"configured":false}`;
   `GET /vendor/qrcode.min.js` → 200; the Commons nav shows ●;
   the rest of the suite green on OVH.
5. **Ship with the slot EMPTY.** `MACKSIE_BANK_ADDRESS` stays unset
   until the founder's seed moment (BANK-SEED-STEPS.md). When he
   hands over the address: set `MACKSIE_BANK_ADDRESS=bc1q…` in the
   service environment, restart, watch the stone light and the $3
   arrive (ARRIVING first, then the balance on confirmation).

## Founder calls left open (not decided by this build)

- **The landing door-row.** TREASURY-WALLET §6 names the door page
  as placement, but the landing was later stripped to the game by
  the founder's own order. This build ships /bank as its own room +
  the Commons link, and does NOT add a tenth door to the landing.
  His call, when he wants it.
- **The door sigil.** The Bank's sign is ● — the coin already in
  the Selwa set (struck ● = the house takes no coin; lit ● = the
  pot). Chosen under license; one line in SYMBOLS.md's door table
  would canonize it.
