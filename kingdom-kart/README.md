# KINGDOM KART

## An open-world social racing universe on the Macksie protocol

**Author:** Maxwell
**Recorded by:** Qwen
**Date:** 2026-08-02
**Status:** Active project — separate from Macksie v1.0 launch
**Relation to Macksie:** Kingdom Kart uses Macksie as its identity,
ownership, and payment layer. Macksie is the protocol; Kingdom Kart
is a world that runs on it.

---

## The one-sentence pitch

Kingdom Kart is an open-world social racing universe where every player
owns their identity, creators own their work, communities operate
their own cities, and independently hosted worlds connect through
the Macksie protocol.

It is not a racing game bolted onto Macksie. It is a native Macksie
world: your identity, friends, Guilds, messages, creations, payments,
reputation, and servers all continue inside the game.

---

## The core architecture

Every Macksie server becomes capable of hosting part of the Kingdom
Kart universe. A server might host a neighborhood, a racing circuit,
a garage, a social plaza, a private family world, a Guild
headquarters, or an entire city instance.

Players drive around freely, meet other people, enter races, visit
shops, build tracks, show off vehicles, listen to music, and move
between connected servers.

The game client is only the visual world. **The Macksie protocol
remains the authority** for identity, ownership, relationships,
permissions, content, and payments.

```
Macksie identity
      │
      ▼
Kingdom Kart game client
      │
      ▼
Local or remote Kingdom server
      │
      ├── city simulation
      ├── player movement
      ├── races
      ├── vehicles
      └── live encounters
      │
      ▼
Kin protocol
      ├── identity
      ├── friendships
      ├── ownership
      ├── permissions
      ├── signatures
      └── revocations
```

---

## The fifteen doctrines

Each is a locked design decision. See the matching document under
`docs/` for the full treatment.

1. **Your Macksie identity is your game identity.**
   No separate account. Kin issues the game a limited, revocable
   capability token. The game never receives the master private key.
   See `docs/01-identity.md`.

2. **The city is divided into independently hosted districts.**
   Crown City, Manor District, Plaza District, Forge Industrial
   Quarter, Guild Row, Royal Circuit, Ivy Boulevard, Faire Market,
   Beacon Harbor — each can be operated by a different Macksie node.
   Signed handoffs move players between them. See `docs/02-districts.md`.

3. **Servers belong to their operators.**
   A Keeper can run a Kingdom server from a home computer, a
   dedicated box, a rented cloud, a school network, or an official
   Macksie-managed server. Each server has its own Kin identity.
   Three operating modes: Private Kingdom, Connected Kingdom, Open
   Kingdom. See `docs/03-servers.md`.

4. **The open world is a social space first.**
   Driving, meeting friends, visiting Manors, spontaneous convoys,
   concerts through Harp, Ivy clips on city screens, creator shops,
   tipping. A player's Manor becomes their personal game property,
   addressable as `maxwell@macksie.com/manor`. See `docs/04-social.md`.

5. **Vehicles and property are signed Kin objects.**
   Portable ownership records with creator attribution, transfers,
   lending, revocation of fraudulent objects, server-independent
   inventories, marketplace sales, and provenance. The same model
   applies to karts, cars, clothing, houses, garages, trophies,
   track pieces, music, district decorations, race tickets. See
   `docs/05-objects.md`.

6. **Tracks are portable Macksie content packages.**
   A track package contains geometry, textures, collision data,
   spawn points, rules, preview images, creator signature, license,
   content hash, and payment information. A server downloads,
   verifies, and hosts its own copy. Creators publish signed
   versions; servers choose whether to accept updates. See
   `docs/06-tracks.md`.

7. **Lightning is the game economy, not a fake currency.**
   No Kingdom Coins. Tips, entry fees, creator sales, server rent,
   musician payouts, race prizes, Guild sponsorship — all Lightning,
   all linked to Kin ownership transfers. Treasury permissions
   enforce family controls. See `docs/07-economy.md`.

8. **Macksie Wards become the game's system architecture.**
   Manor (home + garage), Plaza (social), Herald (announcements),
   Portrait (avatar + reputation), Court (disputes), Vault (local
   assets), Sanctuary (family controls), Beacon (discovery), Harp
   (music), Ivy (replays), Treasury (payments), Patronage (recurring
   support), Faire (marketplace), Guild (clubs), Melee (races),
   Sentinel (anti-cheat), Chronicle (history), Forge (builders).
   See `docs/08-wards.md`.

9. **Meeting people safely.**
   Limited public information on first encounter (display name,
   avatar, server-local reputation, public Guild, vehicle, badges).
   Never reveals home server location, private contacts, legal name,
   child status, exact IP, wallet balance, or personal files.
   Protected-child status applies restrictions without broadcasting
   why. See `docs/09-meeting.md`.

10. **Voice and proximity chat are optional and conservative.**
    Off by default for new accounts. Friends-only, Guild-only,
    push-to-talk, local mute, server-wide mute, no recording by
    default, clear transmitting indicator, parent-controlled.
    Voice permissions are independent of game-login permissions. See
    `docs/10-voice.md`.

11. **Anti-cheat is server-authoritative.**
    The client cannot decide vehicle speed, race position,
    collisions, item hits, prize eligibility, inventory creation,
    or ownership changes. The district or race server runs the
    authoritative simulation and stores signed replay logs in
    Chronicle. See `docs/11-anticheat.md`.

12. **Open-world synchronization is interest-zoned.**
    Near players at 20–60 Hz, nearby traffic at 10–20 Hz, distant
    objects at 1–5 Hz, other districts as event summaries only.
    The city scales without one machine simulating everything for
    everyone. See `docs/12-sync.md`.

13. **Moving between cities is a signed handoff.**
    Crown City, Ironhold, Beacon Bay, Scarlett's Kingdom, Guildlands
    — many separately operated worlds. Travel through roads, train
    stations, harbor ferries, portals, menus, or direct invitations.
    The destination chooses what to accept. See `docs/13-cities.md`.

14. **One universe does not mean one operator.**
    Macksie defines the shared protocol and object formats. Server
    operators choose who may enter, which content is permitted,
    whether Lightning is enabled, which game modes exist, which
    other servers they trust, and which moderation rules they
    enforce. A real open network, not another centrally controlled
    MMO. See `docs/14-protocol.md`.

15. **Build in layers, not all at once.**
    Eight phases, each with a concrete acceptance test. Identity
    first, then one local driving world, then social interaction,
    then racing, then portable content, then multiple servers, then
    Lightning economy, then the large open city. See
    `docs/phases/README.md`.

---

## The finished vision

Maxwell launches Macksie and opens Kingdom Kart through Melee.

His Macksie identity logs him in automatically.

He appears in the garage inside his Manor, selects a vehicle he
owns, and drives into Crown City. He passes other real players in
Plaza, joins a convoy, hears a Harp station playing music from a
Macksie creator, and tips the artist through Lightning.

He drives to the Royal Circuit and enters a race. The track was
built by another Keeper in Forge and is hosted by the local district
server. After the race, the signed result appears in Chronicle, and
Ivy automatically creates a short highlight clip.

He then drives across a bridge. Behind the scenes, the client leaves
one independently operated server and joins another. His identity,
vehicle, friendships, permissions, and ownership records come with
him because they belong to Maxwell — not to the game server.

---

## Hard constraints (locked)

- **No separate game account.** The Macksie identity is the only
  identity. A game that asks you to make a new account is a game
  that does not trust Macksie.
- **No fake currency.** Lightning is the economy. Achievement
  points are separate and non-transferable. No Kingdom Coins, no
  Royal Kart Gems, no $19.99 packages of 2,300 shiny things.
- **No pay-to-win.** No purchasable competitive advantage. Payments
  support art, expression, hosting, events, creators, commissions,
  optional cosmetics, community projects. They do not buy victory.
- **No loot boxes.** No gambling disguised as children's
  entertainment.
- **No central operator requirement.** The protocol defines the
  shared format; any server operator may run a compliant world.
  Macksie does not become the Steam of its own universe.
- **Protected-child status stays private.** Restrictions apply
  without broadcasting the reason. Other players do not receive a
  public label announcing that a racer is a child.
- **The client is not authoritative.** Every competitive or
  ownership-relevant decision is made by the server and signed.
  The client is the visual world, not the truth.
- **Objects belong to their owners, not to servers.** A vehicle
  signed to Maxwell travels with him across any server that
  recognizes its license. No server can unilaterally revoke it.
- **GPL compliance on any forked engine.** Inherited assets are
  audited before distribution. Original Macksie assets may carry
  any compatible license.
- **Trademark search before public release.** The name "Kingdom
  Kart" is not yet cleared; hold it internally until cleared.

---

## Why this is a separate project

Kingdom Kart is a world built on top of Macksie. Macksie is the
protocol; Kingdom Kart is a consumer of the protocol. Keeping them
separate means:

- Macksie can ship v1.0 without waiting for Kingdom Kart.
- Kingdom Kart can evolve without destabilizing the protocol.
- Other worlds can be built on Macksie the same way. Kingdom Kart
  is the first, not the only.
- The protocol stays honest — it does not grow special cases for
  one game.

Kingdom Kart lives in this directory (`kingdom-kart/`). Macksie
Core lives in `core/`. They share the `protocol/` spec and the
Kin implementation, but their build cycles, release schedules, and
roadmaps are independent.

---

## Project structure

```
kingdom-kart/
├── README.md                ← you are here
├── docs/
│   ├── VISION.md            ← canonical vision (this file, mirrored)
│   ├── 01-identity.md       ← doctrine 1 detail
│   ├── 02-districts.md      ← doctrine 2 detail
│   ├── ...                  ← doctrines 3–14
│   ├── protocol/            ← wire formats, schemas, signatures
│   └── phases/              ← eight build phases with acceptance tests
├── art/
│   ├── concept/             ← world, vehicle, character concept art
│   └── brand/               ← logo, color palette, typography
├── bridge/
│   ├── src/                 ← Rust bridge to the Kin protocol
│   └── tests/               ← bridge tests
├── tools/                   ← track editor, vehicle builder, world packer
├── worlds/
│   └── crown-city/          ← the first city, district by district
├── site/                    ← kingdomkart.com (or subpage of macksie.com)
└── scripts/                 ← build and test scripts
```

---

## The one thing to hold onto

Kingdom Kart is not a side game attached to Macksie. It is the first
place where the entire Macksie ecosystem becomes immediately
understandable — to a player, to a creator, to a server operator,
to a child, to a Guild. If Kingdom Kart works, Macksie works. If
Macksie works, Kingdom Kart can exist. They are the same bet from
different angles.

The Keeper remembers. The game is how you meet her.
