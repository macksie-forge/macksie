# THE KILLER DEMO

**Author:** Maxwell
**Recorded by:** Qwen
**Date:** 2026-08-02
**Status:** Canonical — the one demo that sells the whole vision

This document supersedes every other roadmap, build plan, and
priority list when there is a conflict. If something does not
serve the killer demo, it waits.

---

## The one sentence

A user-owned digital world you can walk around inside.

That is the sentence nobody has heard before. It invites curiosity
without claiming the internet is already replaced. It is the thing
a YouTuber puts on a thumbnail:

> **"This guy turned an open-source RPG into the personal internet of the future."**

Or:

> **"Wait... this game IS his social network?"**

That is what gets attention.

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

No menus. No app switching. No separate logins.

That is memorable.

---

## What makes people go "holy shit"

Not dragons. Not graphics. Not combat.

The moment is:

> **"Wait... this isn't just an RPG."**

It is your entire digital life represented as a world.

---

## The reframing

Do not make "a game."

Do not say "we're making another MMORPG."

Do not market it as "your digital home."

Say: **"we're replacing the desktop with a world."**

That is a completely different idea.

---

## Veloren is the Trojan horse

The Kingdom fork of Veloren is not the product. It is the Trojan
horse that delivers the product. The thing inside the horse is the
killer demo above. If the demo works, the whole Macksie universe
walks out of the horse and people understand it in ten minutes of
walking around.

The six-game anthology (`macksie-games/VISION.md`) still holds. But
the order of operations changed. Kingdom is not one of six — it is
the one that makes the other five legible.

---

## The narrowed build priority

Everything bends toward the killer demo.

### Priority 1 — the killer demo

Kingdom + Manor + the nine in-world Ward surfaces (Plaza, Harp,
Herald, Faire, Vault, Chronicle, Portrait, Kingdom Kart, friend
adding). Every surface must be reachable by walking to it. Every
surface must reveal itself as the matching Macksie module when
entered.

Even if five of the nine are placeholder rooms, each placeholder
must be a beautiful room with the sigil, the name, and the
one-sentence pitch — so the demo still has the "holy shit" beat
when the player walks into each one.

### Priority 2 — the landing page

The landing page mirrors the demo. The hero is not a screenshot of
the app; it is a ten-second loop of the killer demo. The nine-ward
preview section shows the same nine doors in the same order. The
"help us build" CTA points at the first GitHub issue for the first
placeholder that is not yet beautiful.

### Priority 3 — the nine-door Home app

The Tauri app (the letter to Claude from earlier today) remains
scoped as a complementary surface. The Home app is the 2D menu
version of the Kingdom world — same nine doors, same three real
wards, same six placeholders. The killer demo lives in Kingdom;
the Home app is what you open when you want to click directly to a
door without walking to it.

### Priority 4 — everything else

The rest of the v1.0 finish-line plan
(`docs/V1_FINISH_LINE_ENGINEERING_PLAN.md`) waits. It is still the
roadmap for H-03 through H-12, M-01 through M-09. None of it is
cancelled. None of it ships before the killer demo.

---

## The acceptance test

The killer demo is done when a stranger can:

1. Download Macksie on a fresh Linux box.
2. Click Kingdom.
3. Spawn in Plaza.
4. Walk the fifteen beats above without a single menu, modal, or
   "coming soon" screen that breaks the illusion.
5. At beat 15, think "wait, this isn't just an RPG" out loud.

A 10-minute video of that walk, unedited, is the demo reel.

---

## The one thing to hold onto

The killer demo is the conversion event for everything that comes
after. The GitHub, the contributors, the YouTubers, the press,
the funding conversations — they all come from a stranger
downloading Macksie and spending ten minutes simply exploring
their Manor, walking through Plaza, and discovering how the
modules connect.

Build the demo. Ship the demo. Everything else follows.
