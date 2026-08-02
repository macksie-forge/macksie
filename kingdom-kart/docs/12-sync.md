# Doctrine 12 — Open-world synchronization is interest-zoned

A city with 100 players does not send 100 full-state streams to
every client. It sends what matters, at the rate it matters, and
nothing else.

## Interest zones and update rates

The server divides the world into concentric interest zones around
each player:

| Zone | Radius | Content | Update rate |
|------|--------|---------|-------------|
| **Immediate** | 0–50 m | Player's own vehicle, nearby players, collisions, items | 60 Hz |
| **Near** | 50–150 m | Other players, traffic, interactive objects | 20 Hz |
| **Far** | 150–500 m | Distant players, ambient traffic, decorations | 5 Hz |
| **Distant** | 500 m–district edge | Other players as dots on minimap, event summaries | 1 Hz |
| **Other districts** | — | Player count, active events, convoy alerts | On change |

Each player's interest zones are independent. Two players in the
same area both receive high-frequency updates for each other, but
neither receives high-frequency updates for someone across the
district.

### Adaptive rates

The server adjusts rates based on load:

- **Low load** (< 20 players in district): Immediate at 60 Hz,
  Near at 30 Hz, Far at 10 Hz.
- **Medium load** (20–50 players): Standard rates as above.
- **High load** (50–100 players): Immediate at 30 Hz, Near at
  15 Hz, Far at 3 Hz, Far radius reduced to 300 m.

The server never drops below 20 Hz for Immediate zone — that is
the minimum for playable vehicle control.

## Handoff between zones

As a player moves, their interest zones shift:

1. A player at position A has their zones centered on A.
2. The player drives toward position B.
3. The server detects the player crossing a zone boundary (every
   ~50 m of movement).
4. Objects entering the Immediate zone are promoted to 60 Hz.
5. Objects leaving the Far zone are demoted to 1 Hz.
6. Objects leaving the district entirely are removed from the
   update stream.

Promotion and demotion are smooth:

- A newly-nearby player does not "pop in." The server sends an
  initial state snapshot at promotion, and the client interpolates
  from the last known distant position.
- A newly-distant player does not "pop out." The client fades the
  representation over 1–2 seconds.

## Client interpolation vs. server simulation

### What the server simulates (authoritative)

- All vehicle physics (position, velocity, rotation, collision).
- All race logic (checkpoints, laps, finish order).
- All item effects (hits, pickups, timers).
- All NPC traffic and pedestrian paths.
- All district events (concerts, convoy tags, weather changes).

### What the client interpolates (visual only)

- **Smooth movement.** Between server ticks, the client
  interpolates positions for other players and NPCs. At 20 Hz, the
  client fills 3 frames between each server update.
- **Camera and rendering.** The client chooses camera angle, LOD,
  particle effects, lighting. None of these affect game state.
- **Audio spatialization.** The client mixes audio based on its
  local view of the world.
- **UI overlays.** Minimap, speedometer, HUD elements. The data
  comes from the server; the presentation is client-side.
- **Prediction for the local player.** The client predicts the
  player's own vehicle movement between server ticks for responsive
  controls. When the server's authoritative update arrives, the
  client corrects if necessary (rubber-banding is minimized by
  keeping the prediction model close to the server's physics).

### What the client never decides

See doctrine 11. The client's interpolation is purely cosmetic. It
does not affect collision detection, race results, or any
ownership-relevant state.

## Scaling: 100 players in one district

The goal is 100 concurrent players in a single district without one
machine simulating everything for everyone.

### Server-side architecture

```
┌─────────────────────────────────────────────┐
│              District Server                 │
│                                              │
│  ┌──────────┐  ┌──────────┐  ┌──────────┐  │
│  │ Zone A   │  │ Zone B   │  │ Zone C   │  │
│  │ (spatial │  │ (spatial │  │ (spatial │  │
│  │  chunk)  │  │  chunk)  │  │  chunk)  │  │
│  └────┬─────┘  └────┬─────┘  └────┬─────┘  │
│       │              │              │        │
│       └──────────────┼──────────────┘        │
│                      │                       │
│              ┌───────┴───────┐               │
│              │  Event Bus    │               │
│              │  (cross-zone  │               │
│              │   events)     │               │
│              └───────────────┘               │
└─────────────────────────────────────────────┘
```

- The district is divided into spatial chunks (e.g., 200 m × 200 m
  grid cells).
- Each chunk runs its own physics simulation for entities within it.
- Cross-chunk interactions (a vehicle crossing a chunk boundary, an
  item thrown across chunks) go through the event bus.
- Player interest zones span multiple chunks, but the server only
  assembles the update stream for each player from the chunks in
  their interest zones.

### Bandwidth budget

| Players | Immediate (60 Hz) | Near (20 Hz) | Far (5 Hz) | Total per client |
|---------|-------------------|--------------|------------|------------------|
| 10      | ~5 KB/s           | ~8 KB/s      | ~3 KB/s    | ~16 KB/s         |
| 50      | ~15 KB/s          | ~30 KB/s     | ~10 KB/s   | ~55 KB/s         |
| 100     | ~25 KB/s          | ~50 KB/s     | ~15 KB/s   | ~90 KB/s         |

Assuming ~150 bytes per entity per update. Voice audio is separate
(~25 KB/s per active speaker).

### Server CPU budget

- Physics simulation: O(n) per chunk where n is entities in chunk.
- Interest-zone assembly: O(p × k) where p is players and k is
  entities in their interest zones.
- At 100 players and ~50 entities per interest zone: ~5,000
  entity-lookups per tick. Manageable on modern hardware.

## NPC traffic and pedestrians

- Managed by the server like any other entity.
- Follow predefined paths with simple AI (lane-following,
  intersection rules, yielding to players).
- Updated at Near rate when in a player's Near zone, Far rate
  otherwise.
- Do not participate in races or collisions with consequences
  (hitting a pedestrian slows you down but does not injure them).

## Open questions

- Whether spatial chunks should be uniform grid or quadtree
  (adaptive to player density).
- Whether the client should receive a full world-state snapshot on
  initial connection or progressively load zones as they become
  visible.
