# Doctrine 2 — The city is divided into independently hosted districts

Crown City is not one server. It is a federation of district
servers, each operated by its own Keeper, connected through signed
handoffs that the player never sees.

## Crown City district map

```
                        ┌──────────────────────┐
                        │   Beacon Harbor      │
                        │   (ferry terminal)   │
                        └──────────┬───────────┘
                                   │
┌──────────────┐    ┌──────────────┴──────────────┐    ┌──────────────┐
│ Ivy Boulevard│────│       Plaza District        │────│  Guild Row   │
│ (media/replay│    │   (social hub, fountains,   │    │ (clubhouses, │
│  screens)    │    │    cafes, open plazas)      │    │  meeting)    │
└──────────────┘    └──────────────┬──────────────┘    └──────────────┘
                                   │
┌──────────────┐    ┌──────────────┴──────────────┐    ┌──────────────┐
│Manor District│────│      Royal Circuit          │────│ Faire Market │
│(personal     │    │  (racing tracks, grandstand,│    │ (shops,      │
│ garages,     │    │   spectator towers)         │    │  creator     │
│ homes)       │    │                             │    │  stalls)     │
└──────────────┘    └──────────────┬──────────────┘    └──────────────┘
                                   │
                        ┌──────────┴───────────┐
                        │  Forge Industrial    │
                        │  Quarter (builders,  │
                        │  track editor, garages│
                        └──────────────────────┘
```

Nine districts, each an independent Kingdom server. A single operator
may run all nine on one machine, or nine operators may each run one.

## Signed handoff record

When a player crosses a district boundary, the origin server produces
a handoff record:

```json
{
  "v": 1,
  "type": "kk/district-handoff",
  "player": "maxwell@macksie.com",
  "origin": {
    "district": "plaza",
    "server": "kk-plaza.macksie.com",
    "key_epoch": 3
  },
  "destination": {
    "district": "royal-circuit",
    "server": "kk-royal.macksie.com"
  },
  "state": {
    "position": [412.5, 0.0, -88.3],
    "heading": 2.14,
    "speed": 12.6,
    "vehicle_id": "obj-7a3f...",
    "convoy_ids": ["scarlett@macksie.com"]
  },
  "issued_at": 1754093100,
  "expires_at": 1754093160,
  "sig": "base64-ed25519"
}
```

### State field rules

- `position` and `heading` are in the origin's local coordinate
  space. The destination maps them to its own boundary.
- `vehicle_id` references an object the player owns. The destination
  verifies ownership through Kin, not through the handoff record.
- `convoy_ids` is advisory — the destination invites those players
  if they are nearby but does not guarantee they follow.
- The handoff expires in 60 seconds. A stale handoff is rejected;
  the player respawns at the boundary checkpoint.

## Seamless boundary crossing

The player perceives no loading screen, no login prompt, no
interruption.

1. The origin server detects the player approaching a boundary
   (within 50 m of the district edge).
2. It opens a background connection to the destination server and
   performs mutual Kin authentication (server-to-server).
3. The destination reserves a slot and returns boundary coordinates
   and an entry point.
4. At the boundary line, the origin signs the handoff record and
   sends it to the client along with the destination's address.
5. The client connects to the destination, presents the handoff
   record and its existing session token, and begins receiving
   state from the new district.
6. The origin drops the player's simulation.

Total perceived latency: one frame of interpolation if the
destination connection is already warm.

## When the destination is down

- **Detected before boundary crossing.** The origin server shows an
  in-world barrier (gate, construction fence, fog) and a UI notice:
  "Royal Circuit is currently unreachable." The player remains in
  the origin district.
- **Detected mid-handoff.** The client fails to connect to the
  destination. It reconnects to the origin. The origin respawns the
  player at the last known safe position (the boundary checkpoint).
  The UI shows: "Could not enter Royal Circuit. You are back in
  Plaza."
- **Destination comes back later.** The barrier lifts. No retry is
  automatic — the player drives toward the boundary again.

## District independence

Each district server:

- Maintains its own simulation state.
- Signs its own race results, events, and Chronicle entries.
- Chooses its own content policy (which tracks, decorations, and
  music are permitted).
- May reject handoffs from servers it does not trust.

The district map is not hardcoded. A city configuration record
(described in doctrine 13) declares which districts exist and where
their boundaries meet.

## District-to-district trust topology

Not every district trusts every other district. The city
configuration (doctrine 13) declares trust edges:

- Crown City Plaza may trust all nine districts.
- A private Manor District may trust only Plaza and Guild Row.
- Forge Industrial Quarter may reject handoffs from districts that
  do not enforce content-integrity checks on foreign objects.

The trust topology is a directed graph. A handoff from A to B
requires B to trust A. B trusting A does not imply A trusts B.

Players see the trust topology indirectly: districts they cannot
reach are shown as "unavailable" with a reason ("not connected" or
"server unreachable"). The raw trust graph is not exposed.

## Coordinate space mapping

Each district defines its own coordinate origin and scale. The
handoff record's `position` is in the origin's space. The
destination maps it:

- Districts that share a boundary agree on boundary coordinates
  during city configuration.
- The mapping may include rotation (entering from the north vs.
  the east) and scale adjustment (a compact district may use a
  different unit scale).
- The client does not need to know about the mapping — it receives
  new coordinates from the destination server and renders from
  scratch.

## Open questions

- Whether a "district group" operator mode (one process, nine
  districts) should share a single Kin server identity or require
  nine distinct identities.
- Whether boundary checkpoints should persist across server restarts
  or whether the player always respawns at the district's default
  entry point after a crash.
- Whether districts should support "overlapping" zones where two
  servers simulate the same physical space (for redundancy) or
  whether boundaries are always hard.
