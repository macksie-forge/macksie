# MACKSIE ROADS

The realistic vehicle world. Built from
[Rigs of Rods](https://github.com/RigsOfRods/rigs-of-rods).

See [`../VISION.md`](../VISION.md) §4 for the canonical vision.

## Status

Skeleton. No code forked yet.

## What ships first

- Fork Rigs of Rods under an internal name.
- Build the Macksie Bridge adapter (`../bridge/`).
- Prove a Kingdom horse-badge can translate into a licensed
  vehicle object in Roads.
- Prove a Guild can have a castle in Kingdom and a depot in Roads
  that both point to the same Guild object.

## What this directory will contain

```
roads/
├── README.md
├── docs/           ← vehicle types, Guild businesses
├── src/            ← forked Rigs of Rods source
├── assets/         ← original Macksie vehicles
└── bridge/         ← Macksie Bridge adapter for Roads
```

## Hard constraints

- GPLv3-or-later compliance on the forked engine.
- A sword does not become a truck. Shared state is ownership and
  identity, not cross-game physics.
- Chronicle records delivery runs, convoy participation, vehicle
  restoration, and community rescue events.
