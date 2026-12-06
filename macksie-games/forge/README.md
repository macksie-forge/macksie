# MACKSIE FORGE

The building and invention dimension. Built from
[Luanti](https://www.luanti.org/en/) (formerly Minetest).

See [`../VISION.md`](../VISION.md) §3 for the canonical vision.

## Status

Skeleton. No code forked yet.

## What ships first

- Fork Luanti under an internal name.
- Build the Macksie Bridge adapter (`../bridge/`).
- Prove a signed Forge package (geometry + textures + metadata)
  can be exported and verified by another server.
- Prove a child can build something on a tablet, publish it, and
  invite approved friends to explore it.

## What this directory will contain

```
forge/
├── README.md
├── docs/           ← package format, conversion pipeline
├── src/            ← forked Luanti source
├── assets/         ← Macksie-native game packs
└── bridge/         ← Macksie Bridge adapter for Forge
```

## Hard constraints

- GPL compliance on the forked engine.
- Trusted geometry and art can transfer between games; unreviewed
  scripts cannot silently execute in another game.
- Servers approve packages before installation.
- Sentinel scans content and tracks its origin.
- A creator publishes once and their signature follows their work
  across Kingdom, Kingdom Kart, Manor, Plaza, and family worlds.
