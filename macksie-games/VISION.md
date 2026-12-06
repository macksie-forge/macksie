# MACKSIE GAMES

## A connected anthology of six open worlds

**Author:** Maxwell
**Recorded by:** Qwen
**Date:** 2026-08-02
**Status:** Canonical vision — the umbrella over the six game projects
**Relation to Macksie:** Each game is a separate open-source codebase
connected to the Macksie protocol through a shared Macksie Bridge.
The protocol is what makes them feel like one universe.

---

## The one-sentence pitch

Macksie is not pretending that six games use one engine. It gives six
open worlds one owner-controlled identity, one community, one creative
economy, and one personal history.

A child experiences it as one world. A server operator experiences it
as independently hostable software. A creator experiences it as a
place where their work and audience can follow them between games.

---

## The six games

| # | Game               | Built from       | Role in the ecosystem                              |
|---|--------------------|------------------|---------------------------------------------------|
| 1 | **Macksie Kingdom** | Veloren          | The living medieval-fantasy social RPG. The center. |
| 2 | **Kingdom Kart**    | SuperTuxKart     | Arcade racing. Playful, immediately fun.           |
| 3 | **Macksie Forge**   | Luanti (Minetest)| Voxel creation workshop. Build, publish, share.    |
| 4 | **Macksie Roads**   | Rigs of Rods     | Realistic vehicle simulation. Convoys, delivery.   |
| 5 | **Macksie Flight**  | FlightGear       | Aviation. Airline operations, rescue, airshows.    |
| 6 | **Macksie Legends** | OpenMW           | Story-heavy RPG. Single-player or small co-op.     |

Each game is a separate project in this directory:

```
macksie-games/
├── README.md              ← you are here
├── VISION.md              ← canonical vision (this file)
├── bridge/                ← the shared Macksie Bridge specification
│   ├── spec/              ← protocol adapters, schemas, examples
│   └── reference/         ← reference implementation
├── kingdom/               ← Macksie Kingdom (Veloren fork)
├── kart/                  ← Kingdom Kart (SuperTuxKart fork)
├── forge/                 ← Macksie Forge (Luanti fork)
├── roads/                 ← Macksie Roads (Rigs of Rods fork)
├── flight/                ← Macksie Flight (FlightGear fork)
└── legends/               ← Macksie Legends (OpenMW-based, original assets)
```

The earlier `kingdom-kart/` directory is preserved as the design
archive for Kingdom Kart specifically; it now lives under
`macksie-games/kart/` by symlink or content copy as the build grows.

---

## The shared Macksie game layer

Every game connects to the same protocol services through its
Macksie Bridge:

```
Kin                 identity, signatures, device trust
Portrait            avatar and public character profile
Guild               friends, teams, parties, communities
Chronicle           achievements, records, history
Vault               local saves, worlds, assets, backups
Forge               creation tools and publishing
Beacon              server and world discovery
Sentinel            moderation, blocking, server trust
Treasury            Lightning permissions and payments
Sanctuary           family controls and private protections
Melee               launches games, races, competitions
```

The player logs into Macksie once:

```
maxwell@macksie.com
```

Each game receives a **narrow, temporary Kin grant**. It can verify
that you are Maxwell and load approved game information, but it
never receives your master identity key or unrelated private data.

---

## 1. Macksie Kingdom — built from Veloren

The center of the ecosystem. A character-based social RPG.

Veloren already supplies the hard foundation: third-person
characters, multiplayer servers, procedural terrain, towns and
dungeons, combat, inventory and equipment, crafting, creatures,
exploration, and a Rust codebase under GPLv3.

We would replace its branding, world lore, launcher, account flow,
public server directory, official assets where necessary, and much of
its progression design. Because it is GPLv3, the modified distributed
game code remains under the applicable GPL terms.

### What it becomes

The player begins inside their **Manor**, their persistent personal
home. Outside is a living medieval-fantasy world containing:

- Plaza towns
- Guild castles
- Faire markets
- Forge workshops
- Harp taverns and concert halls
- Melee arenas
- Portals to other experiences
- Player-hosted settlements
- Private family kingdoms
- Public community worlds

The player's Macksie Portrait supplies their display identity;
Kingdom maintains a separate fantasy appearance. Maxwell might appear
as a knight, builder, musician, merchant, explorer, or wizard
without changing his underlying Kin identity.

### How servers work

Every community may run its own Kingdom server:

```
Crown Kingdom
Scarlett's Realm
Beacon Woods
Forge Mountains
Harbor Isles
```

Servers decide their own rules, age settings, allowed modifications,
difficulty, and capacity. Beacon publishes signed server descriptions
so players can verify who operates each world.

Characters have two classes of data:

**Portable Macksie data**

- Identity
- Friends
- Guild membership
- Purchased cosmetics
- Creator licenses
- Global achievements
- Block lists

**Server-owned world data**

- Local quest progress
- Position
- Server economy
- Local inventory
- Property inside that world
- Server-specific powers

That prevents one dishonest server from creating an invincible sword
and claiming every other server must accept it.

See `kingdom/docs/` for the full design.

---

## 2. Kingdom Kart — built from SuperTuxKart

The playful arcade racing experience.

SuperTuxKart already provides an open-source arcade racing client,
and its separate `stk-addons` project provides an asset-sharing and
distribution backend. We operate our own account integration, server
directory, content registry, tracks, characters, vehicles, branding,
and matchmaking.

### How it fits into Kingdom

Inside Macksie Kingdom, the player walks to their Manor garage or a
city race gate and selects "Enter Kingdom Kart". The kart game
launches with:

- The same Maxwell identity
- The same party
- The same Guild
- Matching character colors and crest
- Chronicle racing history
- Treasury permissions
- Sanctuary restrictions

The Veloren-style character does not literally become a
SuperTuxKart model. Macksie maps the identity into a compatible
racing avatar.

### What transfers back

After the race, Kingdom Kart signs a result:

```
Event: Royal Circuit
Placement: 1st
Track version: 4
Server: Forge Racing
Participants: 8
Result signature: ...
```

Chronicle records it. Back in the Manor, a trophy appears on the
shelf. Ivy can publish a short replay. Guild can announce the victory.

The full design archive is at `kart/` (historical: `kingdom-kart/`).

---

## 3. Macksie Forge — built from Luanti

The building and invention dimension.

Luanti, formerly Minetest, is an open-source voxel game platform
designed for creating games and modifications, with desktop and
Android support and both solo and multiplayer play.

### What players do

- Build houses and castles
- Design districts
- Create puzzle worlds
- Construct amusement parks
- Script interactive objects
- Build survival adventures
- Make educational worlds
- Prototype Kingdom locations
- Create structures for their Manor

A child could build a giant dragon castle on a tablet, publish it
from Forge, and invite approved friends to explore it.

### Connection to Kingdom

A structure built in Forge can be exported as a signed Macksie
package:

```
Creator: maxwell@macksie.com
Object: Guild Hall
Version: 3
License: free redistribution
Required pack: Kingdom Architecture 1
Content hash: ...
```

Kingdom does not directly load arbitrary Luanti code. A safe
conversion pipeline translates approved geometry, textures, and
metadata into Kingdom-compatible assets:

- Trusted geometry and art can transfer.
- Unreviewed scripts cannot silently execute in another game.
- Servers approve packages before installation.
- Sentinel scans content and tracks its origin.

### Macksie function

Forge becomes more than a game. It becomes Macksie's shared
creative workshop. A player can create something once and publish
versions for Kingdom, Kingdom Kart, Manor, Plaza, a private family
world.

---

## 4. Macksie Roads — built from Rigs of Rods

The realistic vehicle world, separate from the playful arcade
physics of Kingdom Kart.

Rigs of Rods is an open-source vehicle simulator centered on
soft-body physics, vehicle deformation, large environments, and
server-based multiplayer. Its current project is licensed under
GPLv3-or-later.

### What players do

- Drive cars and trucks
- Operate buses
- Tow damaged vehicles
- Deliver cargo
- Run construction equipment
- Explore rural roads
- Attend vehicle meets
- Operate emergency vehicles
- Build transport Guilds

### Connection to Kingdom

Kingdom contains stables, roads and fantasy travel. At a large city
gate, harbor, or modern portal, the player can enter Macksie Roads.

Identity and social party come with the player, but equipment is
translated:

```
Kingdom horse badge
        ↓
Macksie identity link
        ↓
Roads vehicle collection
```

A sword does not become a truck. The shared element is ownership and
identity, not nonsensical cross-game physics.

### Persistent businesses

Guilds could run:

- Delivery companies
- Bus systems
- Tow services
- Construction crews
- Taxi companies
- Community road events

A Guild's headquarters might appear as a castle in Kingdom and as a
depot in Roads. Both representations point to the same Guild object.

### Chronicle integration

Chronicle records:

- Longest delivery
- Safest driver
- Convoy participation
- Vehicle restoration
- Community rescue
- Race or rally results

The realistic physics make Roads good for older players, while
Kingdom Kart stays accessible and immediately fun for children.

---

## 5. Macksie Flight — built from FlightGear

The aviation world.

FlightGear is an open-source flight simulator whose project source
is available under the GNU GPL. It has multiplayer support, and the
separate FGMS server software powers multiplayer networking.

### What players do

- Learn to fly
- Explore scenery
- Fly with friends
- Operate airlines
- Run rescue missions
- Practice air traffic control
- Attend airshows
- Travel between Macksie communities

### How it connects

In Kingdom, the player reaches a wizard tower, airship dock, or
Beacon portal. In Roads, the player drives to an airport. Both can
launch Macksie Flight.

The transition might show:

```
Traveling from Crown City to Beacon Harbor
Party: Maxwell, Scarlett
Destination server: Harbor Flight
```

FlightGear loads the actual simulation. Macksie provides:

- Identity
- Party membership
- Flight invitations
- Trusted-server discovery
- Chronicle flight records
- Guild airline membership
- Voice permissions
- Family restrictions

### Shared destination concept

At first, "travel" is thematic rather than literally seamless.
Completing a flight creates a signed arrival token:

```
Maxwell completed Crown City → Beacon Harbor
```

Macksie then offers to open the destination's Kingdom, Roads, or
Plaza server.

Later, those transitions could become increasingly automatic, but we
should not pretend six unrelated game engines can share one
continuous physical map without enormous redevelopment.

---

## 6. Macksie Legends — built from OpenMW (with major caveats)

The story-heavy RPG.

OpenMW is an open-source open-world RPG engine under GPLv3, but it
is designed to run Morrowind data, and users must own Morrowind to
use those original assets. Its normal engine is not itself a
ready-made original Macksie game. A multiplayer offshoot, TES3MP,
exists, but it is a separate project and should be evaluated
carefully before becoming a foundation.

### What we could build

Macksie Legends is a more traditional, story-heavy RPG:

- Detailed interiors
- Dialogue
- Books
- Factions
- Deep quests
- Handcrafted cities
- Character statistics
- Persistent story choices
- Mod-created adventures

It uses entirely original or properly licensed Macksie assets — not
Bethesda's world, names, music, textures, or characters.

### Why include both Veloren and OpenMW?

They serve different purposes:

|                  | Macksie Kingdom                | Macksie Legends                     |
|------------------|--------------------------------|-------------------------------------|
| Social shape     | Multiplayer-first              | Single-player, family co-op, small party |
| World style      | Procedural, shared             | Handcrafted, creator-authored       |
| Pace             | Bright, accessible             | Slower, deeper                      |
| Community role   | Shared community world         | Private or small-party adventures   |

A Forge creator could publish a full Legends campaign. Chronicle
records which stories Maxwell completed, but private choices remain
private unless he chooses to publish them.

### Multiplayer approach

Legends is initially:

- Single-player
- Family co-op
- Small trusted-party servers

It is not positioned as the backbone of the public Macksie MMO.
Veloren is better suited to that role.

---

## How they feel like one universe

### One identity

Every game recognizes `maxwell@macksie.com`. Each receives only the
permissions it requires.

### One social graph

A friend in Kingdom is also available for Kart invitations, Forge
building sessions, Roads convoys, Flight groups, Legends co-op. A
user can still grant access game by game.

### One Guild

The same Guild might have:

- A castle in Kingdom
- A racing team in Kingdom Kart
- A workshop in Forge
- A depot in Roads
- An airline in Flight
- A campaign hall in Legends

### One Chronicle

Chronicle becomes the history of a person's adventures:

```
Built the Beacon Castle
Won the Keeper's Cup
Completed the Harbor Convoy
Flew the Crown City route
Defeated the Dragon of Forge Mountain
Published a Legends campaign
```

### One Manor

The Manor is the visual center of the ecosystem. Inside Maxwell's
Manor:

- Kingdom trophies sit on shelves.
- Kart vehicles appear in the garage.
- Forge creations decorate rooms.
- Roads photographs hang on walls.
- Flight maps cover a planning table.
- Legends books fill the library.
- Harp music plays in the background.
- Ivy screens show recent clips.

Different games render their own version of that Manor, but all
read from the same signed Manor manifest.

### One creator identity

A creator publishes through Forge and receives attribution
everywhere. The creator can offer:

- A free download
- A suggested Lightning tip
- A fixed purchase
- Patronage membership
- A server-use license

Treasury records payment authorization, while Kin records actual
ownership and license grants.

### One safety model

Sanctuary permissions apply everywhere without announcing private
protected status. A game only sees decisions like:

```
Public voice: denied
Friend voice: allowed
Direct messages: approved contacts only
Payments: guardian approval
Public servers: curated list only
User-generated scripts: denied
```

The game does not need to know why those rules exist.

---

## The Macksie Bridge

The honest engineering model is a **connected anthology**, not one
giant executable assembled from six codebases.

```
                 Macksie Protocol
                       │
       ┌───────────────┼────────────────┐
       │               │                │
    Identity        Social data      Ownership
       │               │                │
  ┌────┴────┬──────────┼───────┬────────┴─────┐
Kingdom   Kart       Forge    Roads     Flight   Legends
```

Each game gets a **Macksie Bridge** containing:

- Kin authentication adapter
- Beacon server-directory adapter
- Portrait adapter
- Guild and party adapter
- Chronicle event publisher
- Vault save adapter
- Treasury payment adapter
- Sanctuary policy adapter
- Sentinel reporting adapter

The bridge translates the native game's concepts into Macksie
protocol objects:

```
Veloren party       → Macksie Guild temporary party
STK race result     → Chronicle competitive event
Luanti world file   → Forge creation package
Rigs vehicle        → licensed vehicle object
FlightGear route    → Chronicle travel event
OpenMW quest        → private Chronicle achievement
```

The bridge specification lives in `bridge/spec/`. A reference
implementation in Rust lives in `bridge/reference/`.

---

## What I would actually build first

The practical first ecosystem contains only three working pieces:

1. **Macksie Kingdom** from Veloren
2. **Kingdom Kart** from SuperTuxKart
3. **Macksie Forge** from Luanti

Those provide:

- A character world
- A polished activity children immediately understand
- A creation platform
- Desktop and Android potential
- Multiplayer and private-server use
- A strong demonstration of shared identity

Then add Roads, Flight, and Legends after the Macksie Bridge
specification is stable.

---

## Hard constraints (locked)

These carry across all six games:

- **Each game is a separate project, separately hostable.** No game
  is required to run another. The protocol is the only shared
  dependency.
- **The Bridge is a thin adapter.** Game logic stays in the game.
  The Bridge does not simulate, render, or decide.
- **GPL compliance on each forked engine.** Inherited assets are
  audited before distribution. Original Macksie assets may carry
  any compatible license.
- **No cross-game physics nonsense.** A sword does not become a
  truck. Shared state is identity, social graph, ownership, and
  history — not physical simulation.
- **Sanctuary applies uniformly.** A protected account's
  restrictions travel with them across every game without
  broadcasting the reason.
- **The Manor is the visual anchor.** Every game renders its
  version of the Manor, reading from the same signed manifest.
- **Forge publishes once, everywhere.** A creator's signature
  follows their work across all six games.
- **Chronicle is append-only.** A race result, flight record, or
  Legends quest cannot be unilaterally erased by a server operator.
- **Each game decides what it accepts.** A Kingdom server can
  refuse content from an untrusted Forge package. A Kart server can
  refuse an unrecognized vehicle. The protocol does not force
  acceptance.
- **Trademark search on each game name before public release.**
  "Macksie Kingdom", "Kingdom Kart", "Macksie Forge", "Macksie
  Roads", "Macksie Flight", "Macksie Legends" — none are cleared
  yet.

---

## Why this is a separate directory from `core/`

`core/` is the Macksie protocol engine. `macksie-games/` is the
six consumers of the protocol. They share the protocol spec but not
a build cycle, a release schedule, or a roadmap.

A game can ship before the next protocol version. The protocol can
ship without any game being ready. They are the same bet from
different angles, run independently.

---

## The one thing to hold onto

The finished idea is powerful:

> Macksie is not pretending that six games use one engine. It gives
> six open worlds one owner-controlled identity, one community, one
> creative economy, and one personal history.

A child experiences it as one world. A server operator experiences
it as independently hostable software. A creator experiences it as a
place where their work and audience can follow them between games.

The Keeper remembers. The games are how you play inside what she
keeps.
