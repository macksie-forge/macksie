# Arcade world client and Realm adapter — the boundary

**Status:** architecture, 2026-08-01. Companion to `docs/ARCADE_V1.md`.

> Macksie Arcade is not a menu of games. It is an online world where
> open-source games become connected places.

This document defines one thing: **where the 3D world stops and the game
integration starts.** Getting that line right is what makes the vision
buildable incrementally instead of as one enormous leap.

---

## The rule

**The Realm adapter layer is headless and knows nothing about the world
client.**

The world is a *client* of the adapter layer, exactly like the CLI is, and
exactly like the tests are. Not the other way around.

```
     world client (Godot)  ─┐
     Linux app / Tauri     ─┼─▶  Arcade service (headless)  ─▶  Realm adapters
     Android app           ─┤         rooms, parties,            xonotic
     CLI, tests            ─┘         presence, results          supertuxkart
                                      server orchestration       freedoom
```

### Why this matters more than it sounds

If the adapter layer depends on the world, then nothing works until a 3D
engine works. Every test needs a renderer. LAN play needs a GPU. The Android
app cannot host. A headless server cannot run a match.

With the boundary the right way round:

- **Everything is testable with no graphics at all.** Manifests, room state,
  process lifecycle and command construction are unit-testable today.
- **A node with no GPU can host Realms.** Which is the whole point of
  self-hosted servers.
- **The world client is replaceable.** Godot is a reasonable first choice and
  should not become a permanent dependency.
- **The Linux and Android apps get Arcade features without a 3D world** —
  friends, invitations, server controls, results.

The world is the best interface to Arcade. It must never be the only one.

---

## What lives on each side

### Arcade service — headless, in Core

| Concern | Notes |
|---|---|
| Game manifest | id, engine, paths, licence metadata, integrity hashes, capabilities |
| Realm adapters | detect, install, verify, launch, join, observe, collect, stop |
| Rooms | mode, map, limits, participants, invitations — extends `melee.rs` |
| Parties | persistent, game-independent, survives a crash |
| Presence | who is where, subject to privacy settings |
| Server orchestration | node selection, capacity, ports, permissions |
| Session credentials | short-lived Realm keys derived from the identity |
| Match records | signed by the hosting server |
| Parental controls | enforced here, not in the UI |

### World client — Godot, replaceable

| Concern | Notes |
|---|---|
| The 3D hub | Plaza, Melee arena, Guild hall, Faire, Workshop, Chronicle, Manor, Beacon |
| Avatars and movement | Macksie avatar only; Realm characters stay native |
| Portals | a portal is a *view* of a room the service owns |
| Proximity voice zones | zone membership is world state, voice is a service |
| Scoreboards and activity | rendering of data the service already has |

**A portal contains no game logic.** It renders a room and asks the service
to join it. Delete the world client and every one of those actions still
works from a command line.

---

## Session identity — do not leak the real key

Game engines and public servers must never see the permanent identity key.

```
Macksie identity : maxwell@macksie.com          (never leaves Core)
Realm session    : short-lived key, per match, signed by the identity
Display name     : Maxwell                       (bound into the session)
```

A server verifies that the session belongs to a valid identity, that the
player was invited to the room, that the identity is not revoked, and that
the display name was not substituted by another client — **without ever
holding anything reusable.**

This mirrors the rule already in the charter for Bitcoin keys: money keys are
not identity keys. Game session keys are not identity keys either. Same
reasoning, same separation.

---

## Worlds are plural

**No central Macksie-owned world server.** Personal, family, Guild,
community, public Plaza, LAN, friend-hosted — a user moves between them
keeping identity, friends and property.

A public world is never the authority over a user's identity. It is a place
they visit. This is the same shape as the Directory: coordination without
ownership.

---

## Upstream-first, and licensing

Never a permanent abandoned fork. In order: use the official game unchanged;
add an adapter around it; submit integration hooks upstream; maintain small
patches; fork only if the experience is otherwise impossible.

For every game, review **source licence and asset licence separately** —
music, textures, models, maps, logos and trademarks each independently. An
open-source engine does not make its bundled assets redistributable, and
that distinction is precisely why the game research task exists.

## Community content is hostile until proven otherwise

Archive traversal, executable payloads, malicious scripts, oversized files,
dependency confusion, shell injection, unrestricted filesystem access.

**No shell interpolation of user-controlled values, ever.** Launch arguments
are constructed as argument vectors, never as strings passed to a shell. This
is testable without a game installed and belongs in the first tests written.

---

## Honest sequencing

The vision is large. This is the order that avoids a throwaway prototype:

1. **Game manifest and adapter capability types.** Headless, testable,
   already proposed in `ARCADE_V1.md`. Needs no game and no 3D.
2. **Xonotic adapter** — detect, launch client, launch dedicated server,
   observe process, stop cleanly. Still headless; drive it from a CLI.
3. **Rooms extended from `melee.rs`** so a Kin friend can be invited.
   *Blocked on the Directory serving HTTPS publicly.*
4. **A match record**, signed by the hosting server.
5. **Only now, the world client.** A small Godot hub with one working portal
   into the Melee arena.
6. SuperTuxKart, to prove the adapter layer generalises past shooters.
7. Freedoom, Unvanquished, Workshop, Guild servers, LAN worlds.

Steps 1 to 4 produce a genuinely useful Arcade with no 3D world at all — you
could create a match and invite a friend from the Linux app. Step 5 makes it
a place instead of a menu.

**The vertical slice in the brief is step 5.** Everything before it is the
part that makes step 5 a week of work rather than a year.

---

## What already exists

`core/src/melee.rs` — signed session announcement, replay protection,
persistence, live routes. It is the seed of rooms and presence, and its doc
comment already named "Macksie Arcade". Arcade extends it.

Three gaps, unchanged from `ARCADE_V1.md`: sessions reach only an identity's
own devices, there is no adapter layer, there is no server lifecycle.

---

## The one thing to hold onto

If a decision would make the 3D world necessary for something to work —
hosting, testing, LAN play, inviting a friend, recording a result — **it is
the wrong decision.**

The world should be the most enjoyable way to use Arcade, and never the only
way.
