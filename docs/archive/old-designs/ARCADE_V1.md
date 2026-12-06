# Macksie Arcade

**Status:** design recorded 2026-08-01. Supersedes the "Arcade betting"
notes in the older vision documents.

Arcade is the gaming layer: open-source games connected to Macksie identity,
friends, parties, voice, self-hosted servers, tournaments, achievements and
parental controls.

The goal is **not** to fork games or rewrite engines. It is to make existing
open-source games feel like native parts of one coherent system.

```
Macksie identity
      ↓
Arcade profile, friends, parties, presence
      ↓
Game room and match configuration
      ↓
Game adapter
      ↓
Native game client or dedicated server
      ↓
Result, replay and activity reporting
```

---

## Wagering: explicitly not being built

Earlier vision notes described a betting feature, and `core/src/melee.rs`
still referenced it. **That direction is withdrawn.**

Real-money wagering is recorded only as a distant concept, reconsiderable
only with a lawful jurisdiction, a licensed provider, age verification,
geofencing, responsible-gaming controls and legal review.

**Do not build** concealed betting, wager escrow, automated settlement, or
anything designed to evade enforcement. A payment must never become a bet
merely by occurring near a match: no automatic payouts to winners, no locked
player funds, no pooled entry fees, no payouts calculated from results.

Bitcoin still has a place in Arcade — voluntary tips to players and map
makers, donations to server operators, community funding for server costs,
support for game developers. All of it kept structurally separate from match
outcomes.

---

## What already exists

Inspected before designing anything:

| Component | Where | State |
|---|---|---|
| Session announcements | `core/src/melee.rs` (259 lines) | working, tested |
| `MeleeSession`, `announce()`, `list_active()` | same | working |
| Signed request verification with replay protection | `accept_signed_request` | working |
| HTTP routes | `routes/mesh.rs` — `/api/v1/melee/sessions`, `/announce`, `/list` | live |
| Persistence | `melee_sessions.json` in the state dir | working |
| Ward entry | `wards-data.js` — Melee, `IN DEVELOPMENT` | canonical |

`melee.rs` deliberately never hosts netplay traffic and never touches ROMs.
It announces "I am hosting session X at address Y" so an identity's own
devices can find it. **That is a real, working foundation for rooms and
presence** — Arcade extends it rather than replacing it.

### The three gaps

1. Sessions are visible to **an identity's own devices only**. Arcade needs
   invitations to *other people*, which is a Kin relationship problem.
2. There is **no adapter layer** — nothing knows how to launch a game.
3. There is **no server lifecycle** — nothing starts or stops a dedicated
   server on a node.

---

## Module organization

**Arcade** is the platform. **Melee** is the competitive action section
inside it — shooters and direct player-versus-player.

Future sections: Racing · Strategy · Quest · Table · Retro · Workshop ·
Arena.

Naming must not delay the adapter system. `wards-data.js` stays canonical:
Melee is the Ward; Arcade is the layer it belongs to.

---

## Adapter architecture

```
arcade/
├── core/     identity · presence · parties · rooms · invitations
│             server_manager · results · replays · parental_controls
├── adapters/ xonotic · freedoom · openarena · redeclipse · unvanquished
└── ui/
```

Each adapter exposes:

```
detect_installation()   report_version()      install_or_update()
verify_files()          list_maps()           list_modes()
create_server_config()  launch_dedicated_server()
launch_client()         join_server()         query_server_status()
collect_match_result()  stop_server()         open_logs()
```

Capabilities are declared, never assumed:

```
supports_dedicated_server   supports_bots        supports_lan_discovery
supports_replays            supports_mods        supports_spectators
supports_match_result_api   supports_mobile_client
```

**Arcade must never present a capability a game does not have.** This is the
honest-state rule applied to games.

---

## Games, in integration order

1. **Xonotic** — flagship Melee integration. Dedicated servers, bots, custom
   maps, several modes, LAN and internet play.
2. **Freedoom** with a Doom-compatible source port — retro, low-powered
   hardware, co-op and deathmatch. **Engine licensing and asset licensing are
   separate concerns** and must be reviewed separately.
3. **OpenArena** — lightweight, easy to host automatically, good for older
   machines and low-resource nodes.
4. **Red Eclipse** — after the framework is stable. Review engine, map,
   texture and sound licensing independently before bundling anything.
5. **Unvanquished** — last. Asymmetric teams and base building make match
   orchestration materially harder than Xonotic.

---

## Macksie-native layer

**Identity** — one identity across Arcade. A public profile may show games
played, friends, hosted servers, achievements, tournament results, published
maps and presence. **All of it configurable; play activity can be private.**

**Invitations** carry a *signed room description*, not a raw IP:

```
Maxwell invited you to a private Xonotic match.
Mode: Duel · Map: Stormkeep · Score limit: 20
Server: Maxwell's Core · Players: 1 of 2
[ Join Match ]
```

**Parties** are persistent and game-independent — text, voice, ready status,
selected game and server, transferable between games, surviving a client
crash.

**Self-hosted servers.** Before offering a node, Arcade checks: game server
installed, memory and CPU available, network reachable, ports free, current
load, version compatibility, and **whether the node owner permits hosting**.
Prefer isolated processes; do not require Docker specifically — Podman and
native services are equally valid.

**LAN and offline.** Arcade stays useful with no internet: local discovery,
direct LAN rooms, cached profiles, local invitations. During an outage it
must distinguish previously-trusted local devices, known identities with
cached keys, and unknown local guests — three different trust levels, stated
honestly.

**Match results.** The dedicated server is the authority, never a player's
client. A record may carry match id, game id and version, server node id,
room configuration hash, participant identity keys, times, final score,
result source, server signature, replay hash, log hash.

Do not gate the first release on perfect cross-game score parsing. Start with
room creation, participants, server lifecycle and completed/abandoned. Add
score parsing per adapter.

**Replays** stay on the hosting node, hashed, requestable by participants,
retention-limited, **never public by default**.

**Achievements** are participation and community based — Hosted First Match,
Completed First LAN Match, Played With Five Friends, Published a Map. Skill
ratings come later, per game, once results are dependable. **Achievements
must never become NFTs, speculative assets, or transferable instruments.**

---

## Security boundaries

Treat every game server, mod, map and piece of community content as
potentially hostile:

- process isolation, restricted filesystem access, resource limits
- validated launch arguments, **no shell interpolation of user-controlled
  values**
- signed or hashed package metadata, safe archive extraction
- explicit permissions, server log limits, clean stop
- **never auto-expose home-network ports without showing the user exactly
  what is happening**

Adapter execution and mod installation need review before Arcade runs any
downloaded community code.

## Parental controls, from the start

Approved games and friends, public-server restrictions, voice and text
permissions, play schedules, content settings, spending restrictions,
installation approval, private family rooms.

A parent-managed child account cannot enable financial features, public voice
chat, or unrestricted downloads without permission. This connects directly to
Scarlett as a protected child node — and the charter rule that protected-child
status is private policy, never a public label.

---

## Installation

Never install silently.

```
Xonotic
Not installed
Download size: approximately [detected]
Server support: Yes · LAN support: Yes · Controller support: Yes
[ Install ]
```

Explain the source, show the licence, verify integrity, install to a
game-specific directory, preserve user content, support updates, allow clean
removal. **Do not redistribute game assets until redistribution is verified
as permitted.**

---

## Android

Do not assume desktop games run natively. The Android app first provides
friends and presence, invitations, room management, server controls, chat and
voice, spectating where supported, controller configuration, and remote
launch or streaming from the user's own computer. Native ports are evaluated
individually.

---

## Development order

1. Generic Arcade game manifest.
2. Adapter capabilities and lifecycle interfaces.
3. Game detection and launch, no multiplayer automation.
4. Presence, rooms, invitations — **extends `melee.rs`**.
5. Xonotic dedicated-server adapter.
6. One-button private match.
7. Server health, logs, clean shutdown.
8. LAN discovery and offline rooms.
9. Party text and voice.
10. Basic signed match records.
11. Freedoom — a structurally different adapter, proving reusability.
12. OpenArena.
13. Maps, mods, Workshop permissions.
14. Parental controls.
15. Tournaments and Guild events.
16. Red Eclipse, then Unvanquished.
17. Racing, strategy, board games, RetroArch — evaluated separately.

---

## First milestone

> From Arcade, create a private Xonotic room, choose a trusted node to host
> it, invite a Macksie friend, launch the dedicated server and clients
> automatically, and return to Arcade with a basic signed match record.

### Smallest non-throwaway step toward it

**The game manifest and adapter capability types, plus extending
`MeleeSession` into a room that a Kin friend can be invited to.**

Concretely, in `core/src/arcade.rs`:

- `GameManifest` — id, display name, source URL, licence, download size,
  declared capabilities.
- `AdapterCapabilities` — the flags above, as a type, so the UI is forced to
  ask rather than assume.
- `Room` — a `MeleeSession` plus mode, map, score limit, player count, and an
  invitee list of **Kin identities** rather than only this identity's own
  devices.

That is additive, keeps `melee.rs` working, needs no game installed to test,
and every later step builds on it. Nothing is thrown away.

It is also correctly ordered **behind** the current blockers: inviting
another person requires Kin across machines, which requires the Directory on
HTTPS.
