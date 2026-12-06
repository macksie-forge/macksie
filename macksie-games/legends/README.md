# MACKSIE LEGENDS

The story-heavy RPG. Built on [OpenMW](https://github.com/OpenMW/openmw),
with major caveats.

See [`../VISION.md`](../VISION.md) §6 for the canonical vision.

## Status

Skeleton. No code forked yet.

## Important caveats

OpenMW is an open-source open-world RPG engine under GPLv3, but it
is designed to run Morrowind data, and users must own Morrowind to
use those original assets. Macksie Legends will use **entirely
original or properly licensed Macksie assets** — not Bethesda's
world, names, music, textures, or characters.

A multiplayer offshoot, [TES3MP](https://github.com/TES3MP/TES3MP),
exists, but it is a separate project and should be evaluated
carefully before becoming a foundation.

## Multiplayer approach

Legends is initially:

- Single-player
- Family co-op
- Small trusted-party servers

It is not positioned as the backbone of the public Macksie MMO.
Veloren is better suited to that role.

## What ships first

- Fork OpenMW under an internal name.
- Build the Macksie Bridge adapter (`../bridge/`).
- Prove a private Chronicle achievement can record a quest
  completion without leaking the player's choices.
- Prove a Forge creator can publish a Legends campaign that other
  players can install and play.

## What this directory will contain

```
legends/
├── README.md
├── docs/           ← world design, quest format
├── src/            ← forked OpenMW source
├── assets/         ← original Macksie world and content
└── bridge/         ← Macksie Bridge adapter for Legends
```

## Hard constraints

- GPL compliance on the forked engine.
- Original or properly licensed assets only.
- Private story choices remain private unless the player chooses
  to publish them.
- Chronicle records completed campaigns without leaking their
  content.
