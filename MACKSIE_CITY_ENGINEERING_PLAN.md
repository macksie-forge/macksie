# Maxwell City Engineering Plan

**Date:** 2026-08-04
**Repository:** `~/macksie` — branch `main`, HEAD `b4c51a5`
**Test baseline:** 585 tests passing (465 unit + 120 integration)
**Core source:** 34,230 lines across 78 Rust files
**Canonical reference:** `docs/product/THE_KILLER_DEMO.md`
**Companion plan:** `KILLER_DEMO_EXECUTION_PLAN.md`

---

## 1. Product Vision

Maxwell City is the first playable Macksie world — a handcrafted
Luanti city hosted through Maxwell's Macksie node and connected to
Macksie Core through the Bridge protocol.

It is not a separate game. It is a spatial, social, playable
interface to the Macksie ecosystem.

The long-term idea: **Second Life on your own Macksie node.** Each
Macksie node may host its owner's world. Macksie identity, Kin
permissions, Bridge sessions, MRCP resolution, Chronicle, Vault,
Melee, and the other Wards provide the backend. Luanti provides
the walkable world and interactive visual layer.

A new user enters Maxwell City and can:

- View Maxwell's public identity
- See approved photos and media from his Vault
- Browse parts of Chronicle
- Visit social spaces
- Enter Guild halls
- Launch games and emulator sessions safely
- See node and network information
- Interact with Macksie modules through buildings and objects
- Travel through portals to worlds hosted by other Macksie nodes

The governing principle: every important location must correspond to
a real owner-controlled Macksie capability. The city is the playable
face of the Macksie protocol.

---

## 2. Relationship to the Killer Demo

The killer demo (`docs/product/THE_KILLER_DEMO.md`) is a 15-beat
unedited walk through the Macksie ecosystem. Maxwell City is the
concrete implementation of the game-world portion of that walk.

The original demo plan called for a Veloren fork ("Kingdom"). After
architectural review, Luanti was chosen as the initial world engine
because:

1. **Lighter dependency.** Luanti is ~20 MB vs Veloren's multi-GB
   build. Faster iteration for the demo.
2. **Voxel-native.** The city is handcrafted, not procedurally
   generated. Luanti excels at hand-built environments.
3. **Lua modding.** Luanti's Lua mod API is well-documented,
   sandboxed, and does not require a Rust/C++ compilation step for
   world content changes.
4. **Android support.** Luanti has a working Android client,
   supporting the demo's cross-platform story.
5. **Already in the six-game vision.** `macksie-games/VISION.md`
   already allocates Luanti for Macksie Forge. Maxwell City extends
   this allocation.

The original Kingdom (Veloren) path remains valid for the future
rich RPG experience. Maxwell City is the pragmatic first step.

**Beat mapping:**

| Beat | Location | In Maxwell City? | Uses Bridge? |
|------|----------|-----------------|--------------|
| 1 | Open Macksie | No — Tauri app | No |
| 2 | Click Kingdom | Yes — launches Luanti | Yes — session |
| 3 | Spawn in Plaza | Yes — Arrival Plaza | Yes — portrait, beacon |
| 4 | Walk to Manor | Yes — Maxwell Manor | Yes — vault/load |
| 5 | Photos on walls | Yes — Vault Gallery | Yes — vault/gallery |
| 6 | Walk upstairs | Yes — Manor interior | No |
| 7 | Open chest (Vault) | Yes — Vault Gallery | Yes — vault/load |
| 8 | Open book (Chronicle) | Yes — Chronicle Museum | Yes — chronicle |
| 9 | Music room (Harp) | Deferred | — |
| 10 | Walk outside | Yes — Plaza exterior | No |
| 11 | Meet another player | Deferred (multiplayer) | Yes — portrait |
| 12 | Add friend | Deferred (Kin in-world) | Yes — kin API |
| 13 | Bulletin board | Deferred | — |
| 14 | Marketplace | Deferred | — |
| 15 | Kingdom Kart | Yes — Melee Arcade gate | Yes — session grant |

**Beats 1–5 form the first vertical slice** and map directly to the
first six Maxwell City locations (see Section 21).

---

## 3. Relationship to Kingdom

The six-game anthology (`macksie-games/VISION.md`) defines:

| Game | Engine | Role |
|------|--------|------|
| Kingdom | Veloren | Social RPG, the center |
| Kingdom Kart | SuperTuxKart | Arcade racing |
| Forge | Luanti | Voxel creation workshop |
| Roads | Rigs of Rods | Vehicle simulation |
| Flight | FlightGear | Aviation |
| Legends | OpenMW | Story RPG |

Maxwell City does not replace Kingdom. It serves as:

1. **The first playable proof** that the Bridge protocol, Vault
   media delivery, Chronicle persistence, and identity
   authentication work end-to-end in a game world.
2. **The rapid-prototype environment** where the killer demo can be
   walked before Kingdom's Veloren fork exists.
3. **A permanent complementary world** — the city persists even
   after Kingdom ships, as the lightweight social/meeting space.

When Kingdom ships, the same Bridge session, identity, and
permission model applies. A player in Maxwell City could portal to
Kingdom. A Kingdom player could portal back to the city. The Bridge
protocol is the unifying layer.

The existing `macksie-games/kingdom/docs/KILLER_DEMO_WORLD.md`
(Crownhollow design) remains the canonical world design for the
Kingdom Veloren implementation. Maxwell City draws from the same
aesthetic but uses Luanti's voxel-native approach.

---

## 4. Relationship to the Nine-Door Macksie Home

The Tauri desktop app (`linux-app/`) is the nine-door Home — the 2D
menu version of the Macksie world. It exposes all 20 Wards in a
sidebar rail with 9 "front of house" doors.

Maxwell City is the **spatial, 3D version** of the same concept.
The Home app and the City are complementary surfaces to the same
node:

- **Home app:** click a ward in the sidebar → see a 2D interface.
- **City:** walk to a building → enter a 3D space that reads the
  same data.

Both read from the same Keep. Both authenticate through the same
Bridge (Home uses local HTTP API directly; City uses Bridge sessions).
Both show the same identity, the same Vault, the same Chronicle.

The Kingdom door in the Home app (`linux-app/dist/app.js`) launches
the Luanti client (or the mock bridge client for pre-city testing).

---

## 5. Player Experience

### First-time player

1. Install Macksie (or receive an invitation link).
2. Launch the desktop app. See the Manor dashboard.
3. Click "Kingdom" (the city door).
4. Luanti opens. The Arrival Plaza loads.
5. A status panel shows "Connecting to Macksie..."
6. The Bridge session authenticates. "Welcome, Maxwell."
7. Walk around the six-location city.
8. Enter the Vault Gallery — see real photos on the walls.
9. Enter the Chronicle Museum — see your real history.
10. Approach the World Gate — see another node's portal.

### Returning player

- The city remembers: Chronicle events persist across sessions.
- New Vault photos appear on the gallery walls.
- Guild and Melee activity is reflected in the relevant buildings.

### Visitor (non-owner)

- A visitor with Kin relationship sees approved public content.
- A stranger sees only the public Plaza and public-facing information.
- Sanctuary, private Vault areas, and recovery secrets are never
  exposed to visitors regardless of their in-world location.

---

## 6. Owner-Node Hosting Model

```
Maxwell's Macksie node (megadesk)
  ├── Macksie Core (the Keep) — ports 7331 (local), 7332 (LAN)
  ├── Luanti server — macksie-city game, port 30000
  ├── Macksie City Bridge sidecar — localhost only
  └── Tauri desktop app — connects to Keep + launches Luanti
```

The owner's node hosts the city. The Luanti server runs as a local
process, either launched by the Tauri app or as a standalone
service. The Bridge sidecar mediates between Luanti mods and the
Keep.

**Resource model:**
- Luanti server: ~200 MB RAM for a small handcrafted city.
- Bridge sidecar: <10 MB — thin HTTP proxy.
- Macksie Core: already running (~50 MB).
- Total: ~260 MB additional over the running Keep.

**Megadesk specs:** Dell OptiPlex 7010, Fedora 44 KDE, sufficient
for this workload.

---

## 7. Cross-Node World Model

```
Maxwell's node    → Maxwell City (the first world)
Scarlett's node   → Scarlett's world (future)
Guild node        → shared Guild world (future)
Dedicated node    → event world, tournament world (future)
```

World ownership:

- Each world has a canonical owner (a Macksie identity).
- Each world may have one or more authorized host nodes.
- World hosting authority is explicit — not every Kin friend can
  host, modify, or replicate a world.
- World state, public media, and owner data are separately
  permissioned.

Cross-node travel uses MRCP (Section 17) for resolution and Kin for
authorization.

---

## 8. Luanti Architecture

### Engine selection

**Luanti 5.9+** (the renamed Minetest). Chosen over Dreambuilder
for the permanent implementation because:

- Dreambuilder is a game (a Luanti game package), not an engine.
- Dreambuilder's survival mechanics, mobs, and world generation
  are unnecessary overhead for a handcrafted city.
- A curated custom Luanti game gives full control over which mods,
  nodes, and assets are included.
- Dreambuilder may be used in Stage 1 (construction laboratory)
  for rapid building, but its dependency tree is not committed to
  the Macksie repository without a full audit.

### Game package structure

```
macksie-city/                     (Luanti game directory)
├── game.conf                     (game metadata)
├── modpack.conf
├── mods/
│   ├── macksie_core/             (identity, session, status)
│   │   ├── init.lua
│   │   ├── bridge_client.lua     (HTTP calls to sidecar)
│   │   ├── session.lua           (session state management)
│   │   ├── status_hud.lua        (connection status panel)
│   │   └── identity.lua          (player nameplate from Bridge)
│   ├── macksie_city/             (city map and buildings)
│   │   ├── init.lua
│   │   ├── arrival_plaza.lua     (location 1)
│   │   ├── manor.lua             (location 2)
│   │   ├── portrait_studio.lua   (location 3)
│   │   ├── vault_gallery.lua     (location 4)
│   │   ├── chronicle_museum.lua  (location 5)
│   │   └── melee_arcade.lua      (location 6)
│   ├── macksie_media/            (photo wall rendering)
│   │   ├── init.lua
│   │   ├── photo_frame.lua       (entity + texture mapping)
│   │   └── media_display.lua     (generic media renderer)
│   └── macksie_portal/           (world gate + MRCP)
│       ├── init.lua
│       ├── portal_entity.lua     (portal rendering + interaction)
│       └── world_descriptor.lua  (signed world metadata)
├── textures/                     (license-cleared placeholder textures)
├── models/                       (city building models, .obj or .b3d)
├── sounds/                       (ambient sounds, CC0 or CC-BY)
├── schematics/                   (pre-built structure schematics)
└── LICENSE.md                    (asset attribution and license terms)
```

### Lua mod constraints

Luanti mods run in a sandboxed Lua environment. The mods:

- **Cannot** access the filesystem directly.
- **Cannot** execute arbitrary processes.
- **Cannot** hold Macksie private keys.
- **Can** make HTTP requests to `localhost` (the Bridge sidecar).
- **Can** render entities, textures, and HUD elements.
- **Can** register nodes, items, and chat commands.

This sandboxing is a **feature** — it enforces the security
boundary between the game world and the Macksie backend.

---

## 9. Macksie Bridge Architecture

### Architecture diagram

```
Luanti client (player's machine)
  │
  │ Lua mods (sandboxed)
  │ HTTP requests to localhost:7340
  ▼
Macksie City Bridge sidecar (localhost:7340)
  │
  │ Signed Bridge session (Ed25519)
  │ POST /api/v1/bridge/*
  ▼
Macksie Core / Keep (localhost:7331)
  │
  ├── Kin           (relationships, grants, revocations)
  ├── Portrait      (public identity)
  ├── Vault         (files, gallery-worthy photos)
  ├── Chronicle     (persistent signed events)
  ├── Guild         (membership, presence)
  ├── Melee         (tournaments, replays)
  ├── Treasury      (payment requests — confirmation required)
  ├── Beacon        (node discovery)
  ├── Sanctuary     (policy, safety restrictions)
  ├── Sentinel      (abuse reports)
  └── MRCP          (cross-node resolution)
```

### Bridge sidecar design

The sidecar is a thin HTTP server written in Rust (or a simple
Python/Node.js server for prototyping) that:

1. Listens on `127.0.0.1:7340` (localhost only).
2. Accepts requests from Luanti Lua mods.
3. Holds the Bridge session token (never exposed to Lua).
4. Forwards requests to the Keep with proper Bridge envelope
   wrapping and Ed25519 session authentication.
5. Returns results to the Lua mod in a simplified JSON format.
6. Enforces capability checks before forwarding.

**Why a sidecar instead of direct Lua-to-Keep calls?**

- The Lua sandbox cannot hold private keys or bearer tokens.
- The sidecar holds the session secret and signs requests.
- The sidecar can enforce rate limiting, capability checks, and
  audit logging.
- The sidecar can be reused across different game engines
  (Luanti today, Veloren tomorrow).

### Reuse of existing Bridge code

The Bridge protocol is already implemented in:

| Component | File | Lines | Status |
|-----------|------|-------|--------|
| Session store | `core/src/bridge.rs` | 705 | Implemented, tested |
| 12 HTTP endpoints | `core/src/routes/bridge.rs` | ~400 | Implemented, tested |
| Session request/grant types | `core/src/bridge.rs` | — | Implemented |
| Mock Bridge client | `core/src/bin/mock-bridge-client.rs` | ~430 | Working |
| Bridge spec | `macksie-games/bridge/spec/` | ~1800 | Written |

The sidecar extracts the client-side logic from
`mock-bridge-client.rs` and wraps it in a persistent HTTP server.
No protocol changes are required.

### Capabilities for Maxwell City

The existing Bridge capabilities are sufficient for the first
vertical slice:

| Capability | Used by | City location |
|------------|---------|---------------|
| `portrait.read` | Portrait Studio | Location 3 |
| `vault.load` | Vault Gallery | Location 4 |
| `chronicle.publish` | Chronicle Museum | Location 5 |
| `chronicle.read` | Chronicle Museum | Location 5 |
| `beacon.list` | Arrival Plaza | Location 1 |
| `sanctuary.policy` | All locations | Safety check |
| `guild.read` | Guild Hall (deferred) | — |
| `sentinel.report` | Sentinel (deferred) | — |

The gallery-worthy Vault endpoint (`POST /api/v1/bridge/vault/gallery`)
is already implemented (P0-6, committed at `c7e60a8`).

No new capability strings are required for the first vertical slice.

---

## 10. Security Boundaries

### Twelve hard security requirements

1. **No private Macksie keys in Lua.** The Lua environment never
   receives, stores, or transmits Ed25519 private keys. All signing
   happens in the sidecar.

2. **No unrestricted bearer token in Lua.** The Keep's local
   bearer token (when implemented) is not passed to Luanti. The
   sidecar uses Bridge session auth, which is narrowly scoped.

3. **No direct unrestricted filesystem access from Luanti mods.**
   Luanti's sandbox already prevents this. The sidecar adds no
   filesystem access.

4. **No arbitrary process execution from a multiplayer mod.**
   Luanti mods cannot spawn processes. The sidecar does not expose
   a process-launch API. External application launches go through
   the Keep's allowlisted application catalog (Section 12).

5. **No direct wallet access.** Treasury operations require explicit
   user confirmation through the Keep. The Lua mod can only
   *request* a payment — it cannot execute one.

6. **No direct Vault path access.** The Lua mod receives only
   approved gallery metadata and content. It never sees Vault
   directory structure, file paths, or non-gallery files.

7. **No client-supplied authoritative identity.** The Bridge
   session derives the authenticated actor from the Keep-signed
   session grant. A Luanti client cannot claim to be a different
   identity.

8. **No bypass of Bridge session verification.** Every sidecar
   request is checked against the active session. Expired or
   revoked sessions are rejected.

9. **No bypass of Kin grants or revocations.** The Keep enforces
   Kin authorization on every Bridge call. If a grant is revoked,
   the next Bridge call fails.

10. **No fallback to fake production data without clearly labeling
    demo fixtures.** When demo fixtures are used, the status panel
    shows "DEMO DATA" in the HUD. Production data shows "LIVE".

11. **No implicit profile replication.** Entering Maxwell City does
    not copy the visitor's profile data to Maxwell's node. Only
    explicitly granted data is exchanged.

12. **No assumption that visiting a world grants access to the
    owner's node.** A visitor in Maxwell City has no more access
    than their Kin grants allow. The city is a UI layer, not an
    access escalation.

---

## 11. Ward-to-Location Mapping

### Implemented in first vertical slice (6 locations)

| Ward | City Location | Primary Bridge Capability |
|------|---------------|--------------------------|
| **Plaza** | Arrival Plaza / City Gate | `beacon.list`, `sanctuary.policy` |
| **Manor** | Maxwell Manor | `vault.load` (manifest) |
| **Portrait** | Portrait Studio | `portrait.read` |
| **Vault** | Vault Gallery | `vault.load`, vault gallery endpoint |
| **Chronicle** | Chronicle Museum | `chronicle.publish`, `chronicle.read` |
| **Melee** | Melee Arcade & World Gate | session grant for external apps |

### Planned for second slice

| Ward | City Location | Notes |
|------|---------------|-------|
| **Harp** | Music Hall | Streaming from Vault media |
| **Guild** | Guild Hall | `guild.read`, presence |
| **Beacon** | Beacon Tower | `beacon.list`, node status |
| **Sentinel** | Security Center | `sentinel.report`, session audit |
| **Sanctuary** | Recovery Chamber | Owner-only, `sanctuary.policy` |

### Deferred to future slices

| Ward | City Location | Notes |
|------|---------------|-------|
| **Herald** | Town Bulletin Board | Publishing, reading posts |
| **Faire** | Marketplace District | Listings, purchases |
| **Treasury** | Payment District | Lightning payments, confirmations |
| **Patronage** | Creator Support | Subscriptions, tips |
| **Ivy** | Video Theater | Media feeds, streams |
| **Court** | Relationship Chamber | Kin proposals, grants, revocations |
| **Forge** | Creator Workshop | Module management, world extensions |

### Detailed location descriptions

**Arrival Plaza (Plaza Ward)**
The player enters Maxwell City. The plaza identifies the world,
checks for a Macksie identity, establishes a Bridge session, and
shows clear failure states when Core or Bridge is unavailable.
The plaza never silently creates an unrelated Luanti identity as
the authoritative Macksie identity.

**Maxwell Manor (Manor Ward)**
The first owner space. Displays Maxwell's approved public Portrait
information, shows node-hosted ownership, and demonstrates that this
is Maxwell's world — not a central cloud profile.

**Portrait Studio (Portrait Ward)**
Reads public profile information through Bridge. Displays avatar
or approved profile media, shows identity verification state, and
proves that Luanti is reading from the Macksie backend.

**Vault Gallery (Vault Ward)**
Requests only the approved demo gallery through the Bridge
gallery-worthy endpoint. Receives gallery metadata, renders
approved photographs on walls, and handles missing, revoked, or
offline media safely. This location completes the Beat 1–5
vertical slice.

**Chronicle Museum (Chronicle Ward)**
Records an approved world visit or achievement through the Bridge
chronicle/publish endpoint. Persists through the canonical
Chronicle path, displays after restart, and preserves capability
and revocation behavior.

**Melee Arcade & World Gate (Melee Ward)**
Contains one safe external application launch request or one
native Luanti minigame, plus one inactive or demo portal
representing another Macksie world. The portal uses real identity
and resolution concepts even if cross-node travel is initially
simulated.

---

## 12. Emulator and External-Application Launching

### Architecture

```
Player activates arcade cabinet in Luanti
        │
        ▼
Luanti mod sends application_id to sidecar
        │
        ▼
Macksie City Bridge sidecar
        │
        ▼
Core validates:
  - player identity (from session)
  - session validity
  - capability (melee.session_request)
  - local ownership or availability
  - device state
  - application allowlist
  - user confirmation (via Tauri app)
        │
        ▼
Macksie desktop launcher starts the application
```

### Application descriptor format

```json
{
  "application_id": "gamecube-double-dash",
  "display_name": "Double Dash",
  "platform": "gamecube",
  "launch_available": true,
  "supported_modes": [
    "local",
    "peer-session",
    "remote-play-host"
  ]
}
```

### Security constraints

The descriptor must **not** reveal:
- ROM paths
- Private filenames
- Unrestricted executable paths
- Credentials
- Private Vault locations

Macksie does **not** distribute copyrighted ROMs. A visitor may:
- Launch their own locally available copy
- Join an authorized multiplayer session
- Join remote play
- View that the cabinet exists
- Receive instructions that their own copy is required

### Allowlist

The Keep maintains an allowlist of launchable applications.
No arbitrary command execution. The Tauri app presents a
confirmation dialog before launching any external process.

---

## 13. Identity and Authentication

### Identity flow

```
Player launches Luanti
  │
  ▼
Luanti mod calls sidecar: GET /status
  │
  ▼
Sidecar checks:
  - Is there an active Bridge session?
  - If no: initiate session handshake
  │
  ▼
Session handshake:
  1. Sidecar loads device key from ~/.config/macksie/keys.json
  2. Sidecar signs SessionRequest with device key
  3. POST /api/v1/bridge/session → Keep verifies
  4. Keep returns SessionGrant with keep_signature
  5. Sidecar stores session_id
  │
  ▼
Luanti mod receives: identity name, session status
  │
  ▼
Player nameplate shows real Macksie display name
```

### Authentication reuse

The existing Bridge session protocol (implemented in
`core/src/bridge.rs`, tested in `core/tests/http_bridge.rs`,
proven by `core/src/bin/mock-bridge-client.rs`) is reused without
modification. The sidecar wraps the same Ed25519-signed
SessionRequest that the mock client uses.

### Demo identity fixtures

Already implemented (P0-3, committed at `be4461b`):

- `scripts/setup-demo.sh` — spawns two Keeps (demo-maxwell,
  demo-scarlett) with TLS, establishes Kin relationship, uploads
  sample Vault photos, issues PicAlbumRead grant.
- `scripts/teardown-demo.sh` — cleans up.
- `core/tests/demo_fixtures.rs` — 2 integration tests (full
  lifecycle + stranger rejection).

---

## 14. Vault Media Delivery

### Gallery-worthy photos

Already implemented (P0-6, committed at `c7e60a8`):

- `gallery_worthy: bool` field on `StoredFile` in `core/src/files.rs`
- `list_gallery_worthy()` returns only tagged files
- Bridge route: `POST /api/v1/bridge/vault/gallery`

### Photo wall rendering in Luanti

The `macksie_media` mod:

1. Calls the sidecar for the gallery-worthy file list.
2. For each photo, receives metadata (file_id, dimensions, caption).
3. Downloads the photo content through the sidecar (the Keep
   decrypts per-object if H-06 encryption is active).
4. Maps the photo bytes to a Luanti entity texture.
5. Renders the photo on a frame entity in the Vault Gallery.

### Photo frame entity

```
Entity: macksie_media:photo_frame
Properties:
  - visual = "cube" or "upright_sprite"
  - textures = [dynamic photo texture]
  - collisionbox = frame dimensions
  - on_activate = load photo from Bridge
  - on_rightclick = show caption overlay
```

### Offline and revoked handling

- If the Bridge session is inactive: frames show "Connecting..."
- If a photo is revoked or deleted: the frame shows "Media
  unavailable" with the frame still present.
- If Vault is offline: all frames show the offline indicator.
- No cached copies persist beyond the session unless explicitly
  downloaded by the owner through the Vault Ward.

---

## 15. Chronicle Integration

### Persistent Chronicle events

Already implemented (P0-5, committed at `ffbb344`):

- `ChronicleStore` in `core/src/chronicle.rs` (326 lines)
- Persists events to `chronicle.json` in the state directory
- Events survive Core restarts
- Publisher identity comes from the authenticated session

### Chronicle Museum behavior

1. Player enters the Chronicle Museum.
2. The mod calls the sidecar: `POST /chronicle/publish` with
   event_type "world_visit" and title "Visited Chronicle Museum".
3. The Keep signs the event and persists it.
4. The mod calls: `GET /chronicle/read` to retrieve recent events.
5. Events render as pages in a book entity or inscriptions on
   museum walls.
6. After Core restart, the events are still present.

### Event types for city use

| event_type | When | Visibility |
|------------|------|------------|
| `world_visit` | Player enters a location | Public |
| `achievement` | Player completes a milestone | Public |
| `game_session` | Player launches a game from Melee | Friends |
| `photo_viewed` | Player views a Vault photo | Private |

---

## 16. Guild and Melee Integration

### Guild (second slice)

The Guild Hall reads Guild state through `bridge/guild/read`.
Displays:
- Membership list with Macksie nameplates
- Guild presence (who's online)
- Shared projects
- Approved Vault objects shared with the Guild

### Melee (first slice — arcade)

The Melee Arcade contains:
- One native Luanti minigame (simple, no external dependency)
- One arcade cabinet representing an external game launch
- Tournament brackets displayed on wall panels (read from
  `core/src/melee.rs` through Bridge)

Melee module status: 983 lines in `core/src/melee.rs`, fully
implemented with tournaments, match results, replays, leaderboards,
and H-07 grant revocation.

---

## 17. MRCP and Portal Resolution

### MRCP overview

Already implemented (commits `fd30eb0`, `d794a19`, `b4c51a5`):

- `core/src/mrcp.rs` — 1,142 lines
- Signed identity-binding, reachability, and relay-reservation
  records
- Persistent local resolver and record cache
- Wired into Keep HTTP API

### Portal resolution flow

```
Player approaches World Gate portal
  │
  ▼
Luanti mod reads portal descriptor (signed world metadata)
  │
  ▼
Portal descriptor contains:
  - world_owner_identity (Macksie identity)
  - world_name
  - world_service_descriptor (signed by owner's Keep)
  │
  ▼
Sidecar calls MRCP resolver:
  1. Resolve readable world handle → permanent identity
  2. Verify signed world service descriptor
  3. Check current node reachability
  4. Determine direct or relay connection path
  │
  ▼
If reachable: portal shows "ONLINE — <world name>"
If unreachable: portal shows "OFFLINE — <world name>"
  │
  ▼
Player activates portal → Bridge session grant for destination
```

### First implementation

The World Gate contains one portal with a demo descriptor pointing
to a second simulated Macksie node. The portal shows real
resolution state even if the destination is not yet running.

---

## 18. World Persistence and Backups

### Data ownership

| Data | Stored in | Reason |
|------|-----------|--------|
| Block placement, buildings, geometry | Luanti world save | Engine-native |
| NPC positions, decorative state | Luanti world save | Engine-native |
| Signed visits, achievements, milestones | Chronicle (`chronicle.json`) | Macksie-canonical |
| Photos, music, videos, documents | Vault | Macksie-canonical |
| Player identity, profile, relationships | Kin + Identity | Macksie-canonical |
| Guild membership, presence | Guild store | Macksie-canonical |
| Tournament results, replays | Melee store | Macksie-canonical |

The Luanti database is **never** the canonical source for Macksie
identities, permissions, or history. It stores only engine-native
world geometry.

### Backups

- Luanti world save: backed up as part of the standard Macksie
  backup strategy (`BACKUP_STRATEGY.md`).
- Chronicle, Vault, Kin: already backed up by the Keep's
  continuity ledger and replication system.
- World schematics: version-controlled in the repository.

---

## 19. Android and Desktop Behavior

### Desktop (primary)

- Tauri app launches the Luanti client as a child process.
- Luanti connects to the local Bridge sidecar.
- Full keyboard/mouse interaction.
- The `launch_kingdom` Tauri command (P0-4, committed at
  `8113cde`) already spawns `mock-bridge-client`. This is extended
  to launch the Luanti client instead.

### Android (secondary)

- Luanti has a working Android client.
- The Android Macksie app launches the embedded Luanti engine.
- Touch controls for navigation.
- Same Bridge sidecar architecture (sidecar runs on the Android
  device, connects to the local or remote Keep).
- Performance target: 30 FPS on mid-range Android for the small
  six-location city.

### Performance budgets

| Metric | Desktop | Android |
|--------|---------|---------|
| City load time | <5 seconds | <10 seconds |
| Frame rate | 60 FPS | 30 FPS |
| Memory (Luanti) | <200 MB | <300 MB |
| Memory (sidecar) | <10 MB | <15 MB |
| Bridge latency | <50 ms | <200 ms |

---

## 20. Asset and License Policy

### Policy

Every asset in the `macksie-city` game package must have:

- **Source:** where it came from (URL, author, repository).
- **Version:** specific version or commit.
- **License:** compatible with Macksie's open-source license.
- **Attribution:** proper credit.
- **Modification notes:** what was changed from the original.
- **Upgrade policy:** how updates are tracked.

### Acceptable licenses

- CC0 (public domain)
- CC-BY (attribution)
- CC-BY-SA (share-alike, compatible with GPLv2/LGPL)
- MIT, Apache 2.0, BSD (for code)
- GPLv2/LGPL (Luanti's own license)
- Proprietary assets created by Macksie contributors

### Unacceptable

- Non-commercial-only (NC) — incompatible with Macksie's economy.
- No-derivatives (ND) — incompatible with modification.
- Unlicensed or "all rights reserved" without explicit permission.
- Content from other games without clear licensing.

### First-implementation assets

For the skeleton: Luanti's built-in `default` nodes and textures,
or CC0 placeholder textures. No downloaded game assets committed
without license review.

### Dreambuilder audit

If any Dreambuilder mods are imported:
1. Each mod is individually audited for license compatibility.
2. Dependency chain is traced (mod A depends on mod B — is B
   compatible?).
3. No bundled Dreambuilder world data, only individual mods.
4. Attribution is recorded in `LICENSE.md`.

---

## 21. Six-Location Vertical Slice

### Location 1: City Gate / Arrival Plaza

**Required behavior:**
- Identify the world ("Maxwell City — a Macksie world")
- Show whether the player has a Macksie identity
- Establish or request a Bridge session
- Show a clear failure state when Core or Bridge is unavailable
- Never silently create an unrelated Luanti identity as the
  authoritative Macksie identity

**Bridge calls:** `beacon.list`, `sanctuary.policy`, session
handshake.

**Visual:** Open cobblestone plaza with a central fountain,
surrounding buildings, warm lighting. A status obelisk shows
connection state.

### Location 2: Maxwell Manor

**Required behavior:**
- Display Maxwell's approved public Portrait information
- Show node-hosted ownership
- Demonstrate that this is Maxwell's world, not a central cloud
  profile

**Bridge calls:** `portrait.read`.

**Visual:** A stately building with the Macksie crest. Inside: a
dashboard-style room showing identity, node status, and device
information.

### Location 3: Portrait Studio

**Required behavior:**
- Read public profile information through Bridge
- Display avatar or approved profile media
- Show identity verification state
- Prove that Luanti is reading from the Macksie backend

**Bridge calls:** `portrait.read` (detailed).

**Visual:** A studio with mirrors and portrait frames. The central
frame shows the player's real Macksie profile.

### Location 4: Vault Gallery

**Required behavior:**
- Request only the approved demo gallery
- Receive gallery metadata through Bridge
- Render approved photographs on walls
- Avoid exposing arbitrary Vault contents
- Handle missing, revoked, or offline media safely

**Bridge calls:** `vault.load` (gallery endpoint).

**Visual:** A gallery with gold frames on dark walls. Each frame
holds a real photo from the owner's Vault. Approaching a frame
shows the caption.

**This location completes the Beat 1–5 vertical slice.**

### Location 5: Chronicle Museum

**Required behavior:**
- Record an approved world visit or achievement
- Persist it through the canonical Chronicle path
- Display it after restart
- Preserve capability and revocation behavior

**Bridge calls:** `chronicle.publish`, `chronicle.read`.

**Visual:** A museum with timeline walls. Each event is an
inscription. New visits create new inscriptions in real-time.

### Location 6: Melee Arcade & World Gate

**Required behavior (first version):**
- One safe external application launch request OR one native Luanti
  minigame
- One inactive or demo portal representing another Macksie world
- Portal uses real identity and resolution concepts even if
  cross-node travel is initially simulated

**Bridge calls:** session grant for external apps, MRCP resolution
for portal.

**Visual:** An arcade building with game cabinets and a glowing
portal arch at the far wall.

---

## 22. Dependency-Ordered Backlog

### CITY-001 — Repository and engine integration audit
**Status:** DONE (this document).
**What:** Identify existing Kingdom files, game integration code,
Bridge client work, Luanti-related files, launcher code, demo
fixtures, Vault gallery behavior, Chronicle behavior, Melee
behavior.
**Result:** All existing work catalogued. Luanti not installed on
megadesk. Six-game anthology vision confirmed. Bridge protocol
fully implemented. P0-1 through P0-6 complete.

### CITY-002 — Minimal Luanti development package
**Status:** NOT STARTED.
**What:** Create or document a reproducible local Luanti setup.
**Requirements:**
- Pinned engine version (Luanti 5.9+)
- Clean development world
- Startup script
- No secrets
- No copyrighted assets
- Documented Android and desktop expectations
**Depends on:** Nothing.
**Files:** `macksie-city/` (new directory), `scripts/setup-luanti.sh`

### CITY-003 — Macksie City mod skeleton
**Status:** NOT STARTED.
**What:** Create the game/mod structure.
**Requirements:**
- Loads successfully in Luanti
- Displays city identity
- Creates six location markers or placeholders
- Has no backend access yet
- Contains license metadata
**Depends on:** CITY-002.
**Files:** `macksie-city/game.conf`, `macksie-city/mods/`

### CITY-004 — Bridge client architecture
**Status:** NOT STARTED.
**What:** Build the sidecar that mediates between Luanti and the
Keep.
**Decision:** Extract reusable client-side logic from
`mock-bridge-client.rs` into a persistent HTTP server (the
sidecar). Do not rewrite cryptographic behavior in Lua.
**Requirements:**
- Listens on localhost:7340
- Holds Bridge session token
- Signs requests with Ed25519 device key
- Forwards to Keep with proper envelope
- Returns simplified JSON to Lua
**Depends on:** CITY-002.
**Files:** `city-bridge/` (new Rust binary or Python prototype)

### CITY-005 — Arrival session handshake
**Status:** NOT STARTED.
**What:** Prove real Ed25519 Bridge session from Luanti through
the sidecar to the Keep.
**Requirements:**
- Luanti mod calls sidecar for session status
- Sidecar performs Ed25519-signed session request
- Keep returns valid grant
- Luanti HUD shows authenticated identity name
- Failure state shown when Bridge/Core unavailable
**Depends on:** CITY-003, CITY-004.
**Files:** `macksie-city/mods/macksie_core/`

### CITY-006 — Portrait Studio
**Status:** NOT STARTED.
**What:** Read and render approved public Portrait data in a
Luanti building.
**Depends on:** CITY-005.
**Files:** `macksie-city/mods/macksie_city/portrait_studio.lua`

### CITY-007 — Vault Gallery
**Status:** NOT STARTED.
**What:** Read and render gallery-tagged Vault photos on walls.
**This completes the Beat 1–5 vertical slice.**
**Depends on:** CITY-005.
**Files:** `macksie-city/mods/macksie_media/`,
`macksie-city/mods/macksie_city/vault_gallery.lua`

### CITY-008 — Chronicle Museum
**Status:** NOT STARTED.
**What:** Append and read a persistent Chronicle world event.
**Depends on:** CITY-005.
**Files:** `macksie-city/mods/macksie_city/chronicle_museum.lua`

### CITY-009 — Safe application launch request
**Status:** NOT STARTED.
**What:** Implement one allowlisted external application launch
flow from an arcade cabinet. No arbitrary commands.
**Depends on:** CITY-005.
**Files:** `macksie-city/mods/macksie_city/melee_arcade.lua`

### CITY-010 — World Gate descriptor
**Status:** NOT STARTED.
**What:** Represent a second Macksie-hosted world using a signed
identity and service descriptor. Actual cross-node travel deferred.
**Depends on:** CITY-005.
**Files:** `macksie-city/mods/macksie_portal/`

### CITY-011 — Curated Maxwell City map
**Status:** NOT STARTED.
**What:** Replace placeholders with a polished six-location city.
Handcrafted buildings, roads, lighting, ambient sound.
**Depends on:** CITY-003 through CITY-010 (all mechanics working
with placeholders first).
**Files:** `macksie-city/schematics/`, `macksie-city/textures/`

### CITY-012 — Demo orchestration
**Status:** NOT STARTED.
**What:** Create one command or script that launches Core, required
fixtures, Bridge sidecar, Luanti server, Luanti client
instructions, and demo health checks.
**Depends on:** CITY-002 through CITY-011.
**Files:** `scripts/run-city-demo.sh`

### Dependency graph

```
CITY-001 (audit) ← DONE
  │
  ▼
CITY-002 (Luanti setup)
  │
  ├── CITY-003 (mod skeleton)
  │     │
  │     ▼
  └── CITY-004 (Bridge sidecar)
        │
        ▼
      CITY-005 (session handshake)
        │
        ├── CITY-006 (Portrait) ────┐
        ├── CITY-007 (Vault) ───────┤ Beat 1-5
        ├── CITY-008 (Chronicle) ───┤ vertical
        ├── CITY-009 (App launch) ──┤ slice
        └── CITY-010 (World Gate) ──┘
              │
              ▼
            CITY-011 (polished map)
              │
              ▼
            CITY-012 (demo orchestration)
```

---

## 23. Testing Strategy

### Automated tests (Rust, existing infrastructure)

| Test | What it proves | Where |
|------|---------------|-------|
| Bridge session handshake | Ed25519 auth works | `core/tests/http_bridge.rs` |
| Chronicle persistence | Events survive restart | `core/tests/http_bridge.rs` |
| Gallery-worthy Vault | Only tagged files returned | `core/tests/http_bridge.rs` |
| Demo fixtures lifecycle | Two-node Kin + Vault | `core/tests/demo_fixtures.rs` |
| MRCP resolution | Signed records resolve | `core/tests/http_mrcp.rs` |
| Full suite (585 tests) | No regressions | `cargo test` |

### Luanti-specific tests

Luanti provides `minetest.register_on_mods_loaded` for initialization
tests and `luacheck` for Lua linting.

| Test | What it proves | How |
|------|---------------|-----|
| Mod loads without error | Package integrity | `luanti --gameid macksie_city --run` |
| Six locations register | All markers present | Lua `assert` in `on_mods_loaded` |
| Status HUD renders | Connection panel visible | Manual smoke test |
| Bridge-disconnected state | Graceful failure | Stop sidecar, observe HUD |
| Malformed config | Clear error | Provide invalid sidecar URL |
| No external process launch | Sandbox intact | Code review + luacheck |
| No Core secrets required | No keys in Lua | Grep for key patterns |

### Manual smoke test

Documented in `macksie-city/SMOKE_TEST.md`:

1. Start the Keep (`cargo run --release` or systemd).
2. Start the sidecar.
3. Start the Luanti server with macksie-city game.
4. Connect the Luanti client.
5. Walk to each of the six locations.
6. Verify the status panel shows correct state.
7. Stop the sidecar — verify "Bridge disconnected" appears.
8. Restart the sidecar — verify reconnection.

---

## 24. Deployment Strategy

### Local development

```bash
# 1. Build Core
cd ~/macksie/core && cargo build --release

# 2. Start the Keep
cargo run --release
# or: systemctl --user start macksie-core

# 3. Start the Bridge sidecar
cd ~/macksie/city-bridge && cargo run --release
# or: python3 city-bridge/sidecar.py

# 4. Start the Luanti server
luanti --server --gameid macksie_city --worldname maxwell-city

# 5. Connect the Luanti client
luanti --go --address localhost --port 30000
```

### Demo orchestration (CITY-012)

```bash
./scripts/run-city-demo.sh
```

This script:
1. Starts a throwaway Keep with demo fixtures.
2. Starts the Bridge sidecar.
3. Starts the Luanti server.
4. Prints connection instructions.
5. Runs health checks.
6. On Ctrl+C: tears down everything.

### Production (future)

- Luanti server runs as a systemd service alongside macksie-core.
- Bridge sidecar runs as a systemd service.
- Tauri app manages launch and monitoring.
- Android: embedded Luanti engine + sidecar in the APK.

---

## 25. Explicitly Deferred Features

| Feature | Reason |
|---------|--------|
| Veloren (Kingdom) fork | Separate effort; Luanti is faster for demo |
| Multiplayer in Maxwell City | Requires Luanti server networking + Kin presence integration |
| In-world Kin relationship proposals | Complex UI; demo shows Kin working through mock client |
| Herald bulletin board | Content system not yet built |
| Faire marketplace stalls | Treasury/Lightning not yet connected |
| Harp music streaming | Media streaming architecture not yet designed |
| Full 18-Ward city | Six locations prove the architecture; expand later |
| Cross-node world travel | MRCP exists but full travel UX is complex |
| Dreambuilder dependency | Audit required before importing any mods |
| Macksie OS (bootable ISO) | Separate project, out of v1.0 scope |
| Dame AI integration | Separate project, out of v1.0 scope |
| Kingdom Kart integration | Post-demo; requires SuperTuxKart fork |
| Android Luanti embedding | Post-desktop demo; Luanti Android client exists but embedding is separate work |

---

## 26. Acceptance Criteria

### First vertical slice (Beats 1–5)

The killer demo vertical slice is complete when:

1. **Beat 1:** Macksie desktop app launches, connects to Core,
   shows identity. ✅ Already works.
2. **Beat 2:** Clicking "Kingdom" launches Luanti with Maxwell
   City. The Luanti client connects to the Bridge sidecar.
3. **Beat 3:** The player spawns in the Arrival Plaza. The HUD
   shows "Maxwell City — Connected" and the player's real Macksie
   name.
4. **Beat 4:** Walking to Maxwell Manor displays the owner's
   Portrait information, proving this is a node-hosted world.
5. **Beat 5:** The Vault Gallery renders real photos from the
   owner's Vault on the walls, using only gallery-worthy filtered
   results through the Bridge.

**Automated acceptance test:**
```bash
# Run the full test suite
cd ~/macksie/core && cargo test
# Expected: all tests pass, zero failures

# Run the Bridge integration tests specifically
cargo test --test http_bridge
# Expected: session handshake, chronicle, vault gallery all pass

# Run the demo fixtures
bash scripts/setup-demo.sh
cargo test --test demo_fixtures
bash scripts/teardown-demo.sh
# Expected: 2 tests pass
```

**Manual acceptance test:**
```
1. Start Core, sidecar, Luanti server, Luanti client
2. Walk through all six locations
3. At the Vault Gallery: see at least one real photo on the wall
4. At the Chronicle Museum: see a new event appear after entering
5. Stop the sidecar: see "Bridge disconnected" in the HUD
6. Restart the sidecar: see reconnection
7. No secrets, no fake claims, no silent failures
```

### Full 15-beat demo

The full killer demo is complete when all 15 beats can be walked
in an unedited video. This requires additional work beyond the
first vertical slice (Beats 9–15 involve Harp, Herald, Faire, and
Kingdom Kart — all deferred).

---

## Appendix A: Repository State at Plan Creation

| Metric | Value |
|--------|-------|
| Branch | `main` |
| HEAD | `b4c51a5` |
| Working tree | Clean |
| Core source lines | 34,230 |
| Core source files | 78 |
| Tests passing | 585 |
| Bridge endpoints | 12 |
| Bridge session store | `core/src/bridge.rs` (705 lines) |
| Chronicle store | `core/src/chronicle.rs` (326 lines) |
| MRCP resolver | `core/src/mrcp.rs` (1,142 lines) |
| Melee module | `core/src/melee.rs` (983 lines) |
| Mock Bridge client | `core/src/bin/mock-bridge-client.rs` (~430 lines) |
| Demo fixtures | `scripts/setup-demo.sh`, `core/tests/demo_fixtures.rs` |
| Game anthology | `macksie-games/` (6 games, docs only) |
| Bridge spec | `macksie-games/bridge/spec/` (1,793 lines) |
| Tauri app | `linux-app/` (Tauri + Rust backend) |
| Luanti installed | No — needs installation |

## Appendix B: P0 Task Status (Reconciled)

| ID | Task | Status | Relation to Maxwell City |
|----|------|--------|--------------------------|
| P0-1 | Mock Bridge game client | **DONE** (`48ab2e1`) | Foundation for sidecar |
| P0-2 | Real Ed25519 session test | **DONE** (in test suite) | Proves crypto for CITY-005 |
| P0-3 | Demo identity fixtures | **DONE** (`be4461b`) | Supplies CITY-005 fixtures |
| P0-4 | Tauri Kingdom launcher | **DONE** (`8113cde`) | Launches Luanti for CITY-002 |
| P0-5 | Chronicle persistent store | **DONE** (`ffbb344`) | Supports CITY-008 |
| P0-6 | Gallery-worthy Vault tag | **DONE** (`c7e60a8`) | Supports CITY-007 |

**All P0 demo blockers are resolved.** The remaining work is game
engineering — which is exactly what Maxwell City addresses.

## Appendix C: Commits Since Last Checkpoint (e13ea03 → b4c51a5)

```
b4c51a5 feat(bridge): wire MRCP resolver into Keep HTTP API
82336e2 fix(linux-app): add unsafe-inline to script-src CSP for Tauri IPC
cc256e0 fix(linux-app): prepend /api/v1 to Tauri core_request paths
d794a19 feat(protocol): add persistent local MRCP resolver and record cache
fd30eb0 feat(protocol): add signed MRCP resolution records
cbd4e8f fix: wait for Core health + auth token before launching app
f2e72e7 feat: laptop startup/shutdown scripts for full Macksie stack
ee68d87 feat: add post creation to public profile (Plaza write proxy + compose UI)
00b16dc feat(linux-app): Plaza social feed in desktop app
9e44698 feat(profile): live Plaza feed and Chronicle timeline on public profile
44365f6 docs: all P0 demo blockers DONE
be4461b feat: demo identity fixtures — two-node Keep lab with Kin and Vault
848e153 docs: mark P0-4 and P0-6 as DONE in execution plan
0574b5f chore: update Cargo.lock after agent builds
c7e60a8 feat(bridge): add gallery_worthy Vault tag for demo photo wall
8113cde feat(linux-app): Kingdom door launches mock-bridge-client
a4d5596 docs: update execution plan — P0-1 marked DONE
48ab2e1 feat: add mock-bridge-client binary — proves Bridge protocol end-to-end
ffbb344 feat(bridge): persist Chronicle events to ChronicleStore
```

---

*No overlords. Small Crowns. Free people. Open code.*
