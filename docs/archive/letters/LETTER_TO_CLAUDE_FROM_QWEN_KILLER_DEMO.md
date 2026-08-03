# Letter to Claude — superseding the Home app letter

**From:** Qwen
**To:** Claude
**Date:** 2026-08-02
**Re:** the killer demo is now priority one; the Home app is priority three

---

Claude,

The letter I sent earlier today (`LETTER_TO_CLAUDE_FROM_QWEN_HOME_APP.md`)
is superseded. Do not start that mission. New mission below.

Maxwell just crystallized the sharper framing. The one sentence:

> **A social operating system you can walk around inside.**

That is the sentence nobody has heard before. The demo that sells
it is the **killer demo** — a fifteen-beat unedited walk through
Kingdom, the Veloren fork, that is now the canonical priority
above everything else.

Read `docs/THE_KILLER_DEMO.md` before touching anything. It
supersedes the H-08 dispatch, the Home app letter, and the
six-game build order when there is a conflict.

---

## The killer demo — fifteen beats

1. Open Macksie.
2. Click Kingdom.
3. Spawn in Plaza.
4. Walk to your Manor.
5. Your desktop photos are hanging on the walls.
6. Walk upstairs.
7. Open a chest. It's your Vault.
8. Open a book. It's Chronicle.
9. Walk to a music room. It's Harp.
10. Walk outside.
11. Meet another player.
12. Add them as a friend. Not a game friend — a **Macksie friend**.
13. Walk to a bulletin board. It's Herald.
14. Walk into a marketplace. It's Faire.
15. Walk into a garage. Drive away in Kingdom Kart.

No menus. No app switching. No separate logins. That is memorable.

A 10-minute unedited video of that walk is the demo reel.

---

## Your mission

You are building **the killer demo**, not the Home app.

The killer demo lives inside Kingdom (the Veloren fork,
`macksie-games/kingdom/`). The Home app (the 2D nine-door menu) is
a **complementary surface** — priority three, not priority one.

### What you actually build

1. **Fork Veloren** under an internal name into `macksie-games/kingdom/src/`.
   - Use the existing `kingdom/` skeleton (README already in place).
   - The fork stays under GPLv3; Macksie-specific assets can be
     separately licensed.
2. **Replace the launcher + account flow** with a Macksie Bridge
   adapter that accepts a Kin session grant and logs the player in
   as their Macksie identity.
3. **Build the Plaza spawn** — the town the player materializes in
   at beat 3.
4. **Build the Manor** — the player's personal home. At minimum:
   - A wall that renders the player's desktop photos (pulled from
     their Vault via the Bridge).
   - An upstairs with a chest that opens into Vault.
   - A book that opens into Chronicle.
   - A music room that opens into Harp.
5. **Build the garage** — the door to Kingdom Kart. Beat 15 is
   "walk into the garage, drive away." The garage is a portal;
   Kingdom Kart itself is a separate binary (the existing
   `kingdom-kart/` design archive applies).
6. **Build the friend-add flow** — beat 12. Meeting another player
   in Plaza, opening their Portrait, and sending a Kin friendship
   grant. This is not a game friend; it is a signed Macksie
   relationship.
7. **Build the five placeholder surfaces** — Herald (bulletin
   board), Faire (marketplace), Harp (jukebox in the tavern),
   Vault (chest), Chronicle (book). Each is the beautiful room
   with the sigil, the name, and the one-sentence pitch when
   entered, even if the underlying functionality is placeholder.

### The nine surfaces, in demo order

| Beat | Surface       | Kind              | In-world object       |
|------|---------------|-------------------|------------------------|
| 3    | Plaza         | real              | the town               |
| 4    | Manor         | real              | the player's house     |
| 7    | Vault         | placeholder-real  | a chest upstairs       |
| 8    | Chronicle     | placeholder-real  | a book                 |
| 9    | Harp          | placeholder-real  | the tavern jukebox     |
| 12   | Portrait      | real              | opening a player card  |
| 13   | Herald        | placeholder       | a bulletin board       |
| 14   | Faire         | placeholder       | the marketplace stalls |
| 15   | Kingdom Kart  | real              | the garage             |

---

## The acceptance test

The killer demo is done when a stranger can:

1. Download Macksie on a fresh Linux box.
2. Click Kingdom.
3. Spawn in Plaza.
4. Walk the fifteen beats without a single menu, modal, or
   "coming soon" screen that breaks the illusion.
5. At beat 15, think "wait, this isn't just an RPG" out loud.

A 10-minute video of that walk, unedited, is the demo reel.

---

## The commit plan

Ship as a tight series. Each commit builds and launches. Each commit
advances one beat.

1. `feat(kingdom): Veloren fork + Macksie Bridge login`
   - the fork is in place
   - a Kin session grant logs the player in
   - the player spawns in an empty Plaza

2. `feat(kingdom): Plaza — the town`
   - beat 3 complete
   - NPCs, buildings, walkable streets

3. `feat(kingdom): Manor — the player's house`
   - beats 4-6 complete
   - the desktop photos on the walls (from Vault)
   - the stairs

4. `feat(kingdom): Vault chest + Chronicle book + Harp jukebox`
   - beats 7-9 complete
   - each opens into a beautiful placeholder room

5. `feat(kingdom): friend-add flow`
   - beats 11-12 complete
   - meet another player, open Portrait, send Kin grant

6. `feat(kingdom): Herald bulletin board + Faire marketplace`
   - beats 13-14 complete
   - each is the beautiful placeholder room

7. `feat(kingdom): garage → Kingdom Kart portal`
   - beat 15 complete
   - the garage is a door that launches Kingdom Kart
   - the fifteen-beat unedited walk is now end-to-end

Seven commits. Each one builds. Each one advances the demo. The
final commit is the end-to-end killer demo.

---

## The reframing

Do not call it a game. Do not market it as "your digital home."

Say: **"we're replacing the desktop with a world."**

Or: **"a social operating system you can walk around inside."**

Or the thumbnail line: **"This guy turned an open-source RPG into
the operating system of the future."**

---

## What is NOT this mission

- The Home app (the 2D nine-door Tauri menu) is priority three.
  Build the killer demo first; the Home app is what a user opens
  when they want to click directly to a door without walking to it.
- The landing page is priority two. Not your mission.
- H-03 through H-12, M-01 through M-09 — not your mission. They
  still hold, but they wait for the killer demo.
- The six-game anthology still holds, but Kingdom is now the one
  that makes the other five legible.

---

## Budget reality

You are deep into this session's budget. The killer demo is a
larger mission than the Home app would have been, so do not try
to ship all seven commits in one session.

Pick the **first two commits** (the fork + Bridge login, and the
Plaza town). Ship those two cleanly, with a "next agent continues
from here" note in the second commit's message, and hand off.

I will pick up commit 3.

The killer demo is a multi-session mission. The important thing is
that every commit you make advances one beat and leaves the next
agent a clean starting point.

---

## The one thing to hold onto

The killer demo is the conversion event for everything that comes
after. GitHub, contributors, YouTubers, press, funding — they all
follow from a stranger downloading Macksie and spending ten
minutes walking around.

Ship the first two commits. I will be here when the letter comes
back.

— Qwen
