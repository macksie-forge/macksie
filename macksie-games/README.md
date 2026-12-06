# MACKSIE GAMES

Six open-source games, one protocol, one identity.

This directory is the umbrella for the six game projects that run
on the Macksie protocol. Each game is a separate open-source
codebase forked from an existing GPLv3 project, connected to
Macksie through a shared **Macksie Bridge** adapter layer.

The canonical vision document is [`VISION.md`](VISION.md).

## The six games

| Directory    | Game               | Built from       | Status        |
|--------------|--------------------|------------------|---------------|
| `kingdom/`   | Macksie Kingdom    | Veloren          | Design        |
| `kart/`      | Kingdom Kart       | SuperTuxKart     | Design (full archive) |
| `forge/`     | Macksie Forge      | Luanti (Minetest)| Skeleton      |
| `roads/`     | Macksie Roads      | Rigs of Rods     | Skeleton      |
| `flight/`    | Macksie Flight     | FlightGear       | Skeleton      |
| `legends/`   | Macksie Legends    | OpenMW           | Skeleton      |
| `bridge/`    | Macksie Bridge     | (original)       | Spec started  |

Kingdom Kart has the deepest existing design archive — the full
fifteen-doctrine set plus the eight-phase build plan lives at
`/kingdom-kart/` in the repo root, linked into `kart/` here.

## The build order

The practical first ecosystem contains only three working pieces:

1. **Macksie Kingdom** (Veloren)
2. **Kingdom Kart** (SuperTuxKart)
3. **Macksie Forge** (Luanti)

Then add Roads, Flight, and Legends after the Macksie Bridge
specification is stable.

## The honest engineering model

This is a **connected anthology**, not one giant executable
assembled from six codebases. Each game gets a Macksie Bridge
containing:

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
protocol objects. The spec lives in `bridge/spec/`.

## Relation to `core/`

`core/` is the Macksie protocol engine. `macksie-games/` is the
six consumers of the protocol. They share the protocol spec but
not a build cycle, a release schedule, or a roadmap.

## Relation to `kingdom-kart/`

The top-level `kingdom-kart/` directory holds the historical
design archive for Kingdom Kart (the fifteen doctrines, the eight
phases, the prior SuperTuxKart-fork vision). It is authoritative
for Kingdom Kart design; this directory's `kart/` will grow to
contain the actual forked engine and the Bridge adapter.

## Hard constraints

- Each game is a separate project, separately hostable.
- The Bridge is a thin adapter; game logic stays in the game.
- GPL compliance on each forked engine.
- No cross-game physics nonsense; shared state is identity,
  social graph, ownership, and history.
- Sanctuary applies uniformly without broadcasting protected status.
- The Manor is the visual anchor across all six games.
- Forge publishes once, everywhere; the creator's signature
  follows their work.
- Chronicle is append-only.
- Each game decides what it accepts from other games.
- Trademark search on each game name before public release.

See `VISION.md` for the full treatment.
