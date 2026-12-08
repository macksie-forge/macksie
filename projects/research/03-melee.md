# 03 · Melee

## 1. What it is
The games room: arcade games, fighting and kart racing, played on your own machines or in the browser, with friends.

## 2. How it works
- Core: `core/src/melee.rs` (session announcements, signed match results, tournaments, leaderboards), `core/src/routes/melee.rs` (`/api/v1/melee/leaderboard/{game}`, `/melee/tournaments`). Public name in the module header: "Macksie Arcade".
- Core never hosts or relays netplay traffic and never touches ROMs. A trusted device announces a session (listed for 1 hour unless refreshed), reports signed results, manages tournaments.
- **Withdrawn direction:** the header says real-money wagering is not being built (`docs/ARCADE_V1.md`, not read). Bitcoin appears only as voluntary tips, kept separate from outcomes.
- Desktop shelf API (`core/src/routes/play.rs`, `core/src/play.rs`): `/api/v1/play/systems`, `/play/table`, `/play/launch`, `/play/uploads`, `/play/tray`, `/play/kart`. Entries are "ready" or "dim" with the Core's own reason; the desktop never upgrades a dim entry (`linux-app/dist/play.js`).
- Saves: `core/src/saves.rs`, `routes/saves.rs`. Newest progress wins; the replaced save is kept as a restorable backup. Mario Kart 8 (Cemu) is the first wired game; Pretendo online play is prepared but needs the member's own Wii U files.
- Browser play: `public/melee.html` on the porch plus `linux-app/dist/ui/melee-runtime.html` in the desktop.

## 3. How it looks
- Desktop: the clone's space 3 is called "Play" (`faces.js`) and routes to `#/games`. The brief's canonical name is Melee. The shelf is a "Big Picture" controller-friendly mode (`bigpicture.css`, `focus-engine.js`).
- Porch: `melee.html` is byte-locked and keeps its dark game look. The homepage tile says kart, fighting and adventure games play in the browser.
- The dark game surface differs from the paper/purple system on purpose.

## 4. How it connects
- Saves sync across the member's machines (Files/sync, app 32). Groupings (`routes/groupings.rs`) give "Play collections" on space 3.
- The Field (23) and the Kingdom Kart/Teddy Quest side games share the same shelf.

## 5. Honest state
Built partial. Shelf, launch, saves, tournaments and leaderboards exist in code. **Stale-name flag:** the desktop and website clones both still say "Play", so the canonical rename to Melee has not landed in either clone (check against a newer snapshot). Netplay is announced, not relayed. I did not run any game.

## 6. Gaps + smallest next step
- Gap: rename to Melee in `faces.js` SPACES, `index.html` SPACE_NAMES and the tests that pin them.
- Gap: the 'no ROM downloads' rule needs one plain sentence on the shelf.
- Smallest step: the rename (names plus the tests that assert them), then re-verify.

## Law check
No wagering, no paid entry. Tips only.
