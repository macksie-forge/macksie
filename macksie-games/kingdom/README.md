# MACKSIE KINGDOM

The center of the ecosystem. A character-based social RPG built
from [Veloren](https://gitlab.com/veloren/veloren).

See [`../VISION.md`](../VISION.md) §1 for the canonical vision.

## Status

Design. No code forked yet.

## What ships first

- Fork Veloren under an internal name.
- Replace branding, launcher, account flow, server directory.
- Build the Macksie Bridge adapter (`../bridge/`).
- Prove a single player can log in with `maxwell@macksie.com` and
  appear inside their Manor.

## What this directory will contain

```
kingdom/
├── README.md
├── docs/           ← world design, lore, progression
├── src/            ← forked Veloren source
├── assets/         ← original Macksie assets
└── bridge/         ← Macksie Bridge adapter for Kingdom
```

## Hard constraints

- GPL compliance on the forked engine.
- The Manor is the visual anchor; every player starts there.
- Server-owned world data stays server-owned; portable Macksie data
  travels with the player.
- Sanctuary applies uniformly.
- No central server requirement.
