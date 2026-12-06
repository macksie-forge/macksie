# Doctrine 13 — Moving between cities is a signed handoff

The Kingdom Kart universe is many cities, independently operated,
connected by signed travel records. Driving from Crown City to
Ironhold is like driving between countries — your passport is your
Kin identity.

## The five starter cities

### Crown City

The original city. Nine districts (see doctrine 2). Social hub,
racing circuits, marketplace, Forge quarter. The default city for
new players. Operated by the Macksie project initially, with
districts open to independent operators.

**Character:** Bright, bustling, medieval-modern fusion. Castle
towers with neon signage. Cobblestone streets wide enough for kart
races.

### Ironhold

Industrial racing city. Built around the toughest tracks in the
universe. Fewer social spaces, more circuits, more garages. The
serious racer's destination.

**Character:** Steel, smoke, floodlights. Underground tunnels
connecting track complexes. Forge-heavy — every district has
builder workshops.

**Starter districts:** Grand Circuit, Pit Row, Forge Deep, Fuel
Depot, Spectator Ridge.

### Beacon Bay

Coastal city. Harbor, ferries, beachfront racing, open-water
tracks. The social and creative city — Harp concerts on the pier,
Ivy screenings on the boardwalk.

**Character:** Ocean blue, sunset orange, palm trees, boardwalk
neon. Boat races alongside kart races.

**Starter districts:** Harbor Wharf, Boardwalk, Coral Circuit,
Lighthouse Point, Marina Drive.

### Scarlett's Kingdom

A family-friendly city. Curated content, moderated districts,
Sanctuary-first design. Named for Maxwell's daughter — the city
that proves Macksie can be safe for children without being sterile.

**Character:** Colorful, whimsical, gentle curves. Wide roads,
clear signage, friendly NPC traffic. Every district has a
"quiet zone" for younger players.

**Starter districts:** Welcome Plaza, Rainbow Road, Castle Play,
Garden District, Starlight Speedway.

### Guildlands

The federation city. Each district is operated by a different
Guild. No single operator. Governance through Court. The experiment
in decentralized city management.

**Character:** Eclectic — each district reflects its Guild's
identity. A racing Guild's district looks nothing like a music
Guild's district.

**Starter districts:** Determined by the founding Guilds. Minimum
five districts at launch.

## Travel mechanisms

### Roads
Drive to the city border. A transition zone (bridge, tunnel,
highway on-ramp) connects to the destination city's entry point.
Signed handoff occurs at the border. The player perceives a short
driving transition, not a loading screen.

### Trains
Board a train at a station. The train ride is a brief animated
sequence (30 seconds). Handoff occurs when the train arrives at the
destination station. Multiple players can ride together.

### Ferries
Board a ferry at a harbor. Similar to trains — a brief voyage
sequence. Beacon Bay's primary intercity connection.

### Portals
Instant travel to a known destination. Portals are placed in
specific locations (Guild clubhouses, Manor front doors, event
venues). The player steps through and appears at the destination.
Handoff is immediate.

### Menus
Open the city map and select a destination. A loading screen
appears. The least immersive option, but always available as a
fallback. Used when no in-world travel path exists.

### Direct invitations
A friend sends a "come here" invitation through Herald. The player
accepts and is transported to the friend's location (if the
destination server accepts). Handoff includes the invitation as
context.

## What the destination chooses to accept

When a player arrives in a new city, the destination server:

1. **Verifies identity.** Checks the player's Kin identity and
   session token. Rejects if the server does not accept connections
   from this identity (Private Kingdom mode, ban list, capacity).
2. **Verifies objects.** Checks each vehicle and equipment the
   player brings. Rejects objects with unknown creators, invalid
   licenses, or revoked status. The player is notified which objects
   were rejected.
3. **Applies local rules.** The destination's content policy
   applies. A city that disables custom tracks does not load them.
   A city that disables voice does not offer voice channels.
4. **Assigns a spawn point.** The player appears at the appropriate
   entry point for their travel method (road entry, train station,
   harbor, portal, default spawn).

## Private servers and foreign assets

A Private Kingdom server can reject all foreign assets:

- No foreign vehicles (only operator-provided vehicles).
- No foreign clothing (only default or operator-created clothing).
- No foreign music (only operator-curated playlists).
- No foreign players (only explicitly invited identities).

This is a valid operating mode. A private family server where
everyone drives the same kart on the same tracks is a legitimate
use case.

## City configuration record

Each city publishes a configuration that describes its districts,
entry points, and connections:

```json
{
  "v": 1,
  "type": "kk/city-config",
  "city": "crown-city",
  "display_name": "Crown City",
  "districts": [
    { "id": "plaza", "server": "kk-plaza.macksie.com" },
    { "id": "manor", "server": "kk-manor.macksie.com" },
    { "id": "royal-circuit", "server": "kk-royal.macksie.com" }
  ],
  "entry_points": [
    { "type": "road", "from": "ironhold", "district": "forge" },
    { "type": "ferry", "from": "beacon-bay", "district": "beacon-harbor" },
    { "type": "portal", "from": "any", "district": "plaza" }
  ],
  "connections": [
    { "city": "ironhold", "methods": ["road", "train"] },
    { "city": "beacon-bay", "methods": ["ferry", "portal"] },
    { "city": "guildlands", "methods": ["portal", "invitation"] }
  ],
  "sig": "ed25519-by-city-operator"
}
```

## Intercity handoff record

Same structure as district handoff (doctrine 2) but with an
additional `city` field in origin and destination, and a longer
expiry (5 minutes instead of 60 seconds, to account for travel
sequences).

## Open questions

- Whether Scarlett's Kingdom should require all visitors to pass a
  Sanctuary check (ensuring no banned identities enter a child-safe
  city), or whether its moderation is purely reactive.
- Whether the Guildlands should have a central "city operator"
  identity or whether each Guild-district is fully autonomous with
  no city-level coordination.
