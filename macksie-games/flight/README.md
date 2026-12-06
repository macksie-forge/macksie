# MACKSIE FLIGHT

The aviation world. Built from
[FlightGear](https://www.flightgear.org/about/).

See [`../VISION.md`](../VISION.md) §5 for the canonical vision.

## Status

Skeleton. No code forked yet.

## What ships first

- Fork FlightGear under an internal name.
- Build the Macksie Bridge adapter (`../bridge/`).
- Prove a signed arrival token (`Maxwell completed Crown City →
  Beacon Harbor`) can offer the destination's Kingdom, Roads, or
  Plaza server.
- Prove a Guild airline can operate across multiple servers with
  shared membership.

## What this directory will contain

```
flight/
├── README.md
├── docs/           ← airlines, airshows, rescue operations
├── src/            ← forked FlightGear source
├── assets/         ← original Macksie aircraft and scenery
└── bridge/         ← Macksie Bridge adapter for Flight
```

## Hard constraints

- GPL compliance on the forked engine.
- Travel is thematic at first, not literally seamless. Signed
  arrival tokens, not shared physics.
- Chronicle records flight routes and achievements.
