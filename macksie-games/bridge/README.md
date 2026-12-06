# THE MACKSIE BRIDGE

The thin adapter layer that connects each of the six Macksie games
to the Macksie protocol.

Each game gets a Bridge containing:

- Kin authentication adapter
- Beacon server-directory adapter
- Portrait adapter
- Guild and party adapter
- Chronicle event publisher
- Vault save adapter
- Treasury payment adapter
- Sanctuary policy adapter
- Sentinel reporting adapter

## What the Bridge does

Translates native game concepts into Macksie protocol objects:

```
Veloren party       → Macksie Guild temporary party
STK race result     → Chronicle competitive event
Luanti world file   → Forge creation package
Rigs vehicle        → licensed vehicle object
FlightGear route    → Chronicle travel event
OpenMW quest        → private Chronicle achievement
```

## What the Bridge does not do

- Simulate
- Render
- Decide
- Hold authoritative state

Game logic stays in the game. The Bridge is an I/O boundary, not
a system.

## This directory

```
bridge/
├── README.md        ← you are here
├── spec/            ← wire formats, schemas, examples
└── reference/       ← reference implementation (Rust)
```

## Status

Spec started. Reference implementation not yet written.

## Build order

The Bridge specification must be stable before Roads, Flight, and
Legends are started. Kingdom, Kingdom Kart, and Forge can begin
their forks in parallel with the spec being written, but they
cannot ship without a locked Bridge version to target.

## Hard constraints

- The Bridge is a thin adapter.
- Each game's Bridge implementation is in that game's directory,
  not here. This directory is the spec and the reference only.
- The Bridge has no game-specific code. If a line of Bridge code
  mentions "kart" or "castle" or "aircraft", it is in the wrong
  place.
- The Bridge is the same version across all six games at any
  given time. A game that targets Bridge v1 cannot talk to a
  game that targets Bridge v2 without a translator, and
  translators do not exist by design.
