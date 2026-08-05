# KILLER DEMO EXECUTION PLAN

**Date:** 2026-08-04 (updated)
**Repository:** `~/macksie` — branch `main`, HEAD `b4c51a5`
**Test baseline:** 585 tests passing (465 unit + 120 integration)
**Canonical reference:** `docs/product/THE_KILLER_DEMO.md`
**Companion plan:** `MACKSIE_CITY_ENGINEERING_PLAN.md`
**Game engine:** Luanti (Maxwell City) — see Section 5

---

## Part 1: Repository-Grounded Assessment

### 1.1 Relevant files and directories

| Path | Role |
|------|------|
| `docs/product/THE_KILLER_DEMO.md` | Canonical 15-beat spec with per-beat technical requirements |
| `macksie-games/kingdom/docs/KILLER_DEMO_WORLD.md` | World design for beats 3–15 (Crownhollow, Manor, Harp, etc.) |
| `macksie-games/bridge/spec/SCHEMAS.md` | Bridge message schemas (all 12 message types) |
| `macksie-games/bridge/spec/INDEX.md` | Bridge protocol index and design principles |
| `macksie-games/VISION.md` | Six-game anthology vision |
| `core/src/bridge.rs` | Bridge session store + message types (implemented) |
| `core/src/routes/bridge.rs` | 12 Bridge HTTP endpoints (implemented) |
| `core/src/kin.rs` | Kin protocol — grants, revocations, relationships |
| `core/src/files.rs` | Vault file storage — save, list, read, delete |
| `core/src/continuity.rs` | Continuity ledger — events, tombstones, checkpoints |
| `core/src/melee.rs` | Melee Ward — tournaments, match results, replays |
| `core/src/identity.rs` | Identity store |
| `core/src/server.rs` | HTTP server — route composition, auth middleware |
| `core/src/lib.rs` | Public API: `start()`, `CoreHandle` |
| `core/tests/killer_demo_data_flow.rs` | Integration test for beat 5 photo-wall data flow |
| `core/tests/http_bridge.rs` | 13 Bridge integration tests |
| `core/tests/http_health.rs` | Health endpoint tests |
| `core/tests/common/mod.rs` | Test infrastructure — `TestCore::spawn()` |
| `linux-app/dist/index.html` | Tauri frontend — system bar, ward rail, dock |
| `linux-app/dist/app.js` | Frontend logic — 20 WARDS, 9 DOORS, ward routing |
| `linux-app/dist/core-state.js` | Core API state management (`applyCoreResults`) |
| `linux-app/dist/styles.css` | Dark theme styles |
| `linux-app/dist/shared/palette.css` | Shared Macksie color palette |
| `linux-app/src/main.rs` | Tauri shell — embeds Core, tray icon, notification poller |
| `linux-app/src/transport.rs` | Unix socket + TCP transport for Core API |
| `linux-app/tauri.conf.json` | Tauri config — fullscreen, frameless, dark background |
| `scripts/prime-directive.sh` | End-to-end protocol sweep |
| `core/src/mrcp.rs` | MRCP resolver — signed reachability records (1,142 lines) |
| `core/src/routes/mrcp.rs` | MRCP HTTP routes |
| `core/src/chronicle.rs` | Chronicle persistent store (326 lines) |
| `core/src/bin/mock-bridge-client.rs` | Mock Bridge client — proves protocol end-to-end |
| `scripts/setup-demo.sh` | Demo fixtures — two-node Keep lab with Kin + Vault |
| `scripts/teardown-demo.sh` | Demo teardown |
| `core/tests/demo_fixtures.rs` | Demo fixture integration tests |
| `MACKSIE_CITY_ENGINEERING_PLAN.md` | Maxwell City integration plan (this companion) |

### 1.2 Existing implementation that can be reused

**Fully working (tested, in HEAD):**
- Keep HTTP API on ports 7331 (local) / 7332 (LAN) — `core/src/server.rs`
- Kin protocol: grants, revocations, relationships, proposals — `core/src/kin.rs`
- Vault file storage: upload, list, download, delete — `core/src/files.rs`
- Continuity ledger: events, tombstones, Merkle roots — `core/src/continuity.rs`
- Identity endpoint: `GET /api/v1/identity` — `core/src/routes/`
- Health endpoint: `GET /health`, `GET /api/v1/health` — `core/src/routes/system.rs`
- Bridge protocol: session lifecycle + 12 endpoints — `core/src/bridge.rs`, `core/src/routes/bridge.rs`
- Melee Ward: tournaments, match results, replays — `core/src/melee.rs`
- Auth middleware: bearer token + auth-exempt routes — `core/src/server.rs`
- Federation: message relay, Kin event exchange — `core/src/routes/protocol.rs`
- Unix socket transport with `SO_PEERCRED` — `linux-app/src/transport.rs`
- Tauri app shell: embeds Core, tray icon, fullscreen, notifications — `linux-app/src/main.rs`
- Frontend: 20 wards, 9 doors, system bar, dock, ward rail — `linux-app/dist/`
- Photo-wall data flow: upload → list → retrieve — `core/tests/killer_demo_data_flow.rs`
- Test infrastructure: `TestCore::spawn()` — `core/tests/common/mod.rs`

**Partially working (code exists, needs integration):**
- Plaza feed endpoint — `core/src/routes/plaza.rs`
- Herald publishing — `core/src/routes/`
- Guild CRUD — `core/src/routes/guild.rs`
- Harp track listing — `core/src/routes/harp.rs`
- Mesh peer discovery — `core/src/mesh.rs`

**Design only (spec exists, no code):**
- Kingdom (Veloren fork) — `macksie-games/kingdom/` has docs only
- Kingdom Kart (SuperTuxKart fork) — `macksie-games/` has README only
- Bridge game client library — spec defined, mock client exists but no reusable SDK
- Demo orchestration scripts — `setup-demo.sh`/`teardown-demo.sh` exist, no full `run-demo.sh`
- Landing page mirroring the demo — none exists

**Now exists (since last plan update):**
- Mock Bridge client binary — `core/src/bin/mock-bridge-client.rs` ✅ (P0-1 DONE)
- Demo identity fixtures — `scripts/setup-demo.sh`, `core/tests/demo_fixtures.rs` ✅ (P0-3 DONE)
- Tauri Kingdom launcher — spawns mock-bridge-client on Kingdom click ✅ (P0-4 DONE)
- Chronicle persistent store — `core/src/chronicle.rs`, survives restarts ✅ (P0-5 DONE)
- Gallery-worthy Vault tag — `gallery_worthy` field + Bridge endpoint ✅ (P0-6 DONE)
- MRCP resolver — signed reachability records + HTTP API ✅
- Plaza social feed — live feed in desktop app ✅
- Public profile posts — Plaza write proxy + compose UI ✅

### 1.3 Missing pieces required for the 15-beat demo

| # | Missing piece | Category |
|---|---------------|----------|
| 1 | Kingdom game client (Veloren fork or mock) | Game-side |
| 2 | Bridge session handshake from game client | Game-side + Bridge-side |
| 3 | Plaza world zone (Crownhollow) | Game-side |
| 4 | Manor private instance + manifest loading | Game-side + Macksie Core-side |
| 5 | Photo wall rendering (Vault → texture) | Game-side |
| 6 | Chest UI for Vault browsing | Game-side |
| 7 | Book UI for Chronicle reading | Game-side |
| 8 | Harp Tavern zone + music player | Game-side |
| 9 | Multiplayer character rendering (beat 11) | Game-side |
| 10 | In-world Kin relationship proposal UI (beat 12) | Game-side + Macksie Core-side |
| 11 | Herald bulletin board 3D object (beat 13) | Game-side |
| 12 | Faire marketplace stalls (beat 14) | Game-side |
| 13 | Kingdom Kart cross-game transition (beat 15) | Game-side |
| 14 | Demo orchestration: launch sequence, fixtures | Deployment/orchestration |
| 15 | Demo identity pair (two nodes with Kin relationship) | Deployment/orchestration |
| 16 | Tauri → Kingdom process spawning | UI-side |
| 17 | Bridge client library (for Kingdom to call Keep) | Bridge-side |

### 1.4 Contradictions between documentation and implementation

1. **`THE_KILLER_DEMO.md` says `docs/THE_KILLER_DEMO.md`** but the actual file is at `docs/product/THE_KILLER_DEMO.md`. Multiple docs reference the wrong path.

2. **Beat 7 chest opening** — the demo doc says "open a chest (Vault)" but the current Vault implementation (`core/src/files.rs`) uses a REST API (`POST /api/v1/files`, `GET /api/v1/files`), not the Bridge vault endpoints. The Bridge vault endpoints exist but are separate from the direct Keep API. Both work, but the demo doc doesn't specify which path the game should use.

3. **Beat 12 (add friend)** — the demo doc describes an in-world Kin relationship proposal, but the current Kin relationship endpoints are on the Keep HTTP API (`POST /api/v1/kin/relationships/propose`), not through the Bridge. The Bridge doesn't have a `bridge/kin/relationship/*` message type — the demo doc notes this and says Kingdom would call the Keep HTTP API directly.

4. **Nine doors vs twenty wards** — `linux-app/dist/app.js` defines 20 WARDS and 9 DOORS. The killer demo doc references "nine doors" but the desktop app exposes all 20 in the sidebar rail. The 9 doors are the "front of house" subset.

5. **`KILLER_DEMO_WORLD.md` references specific Veloren APIs** (e.g., "Veloren's zone transition system", "server authoritative tick") but no Kingdom fork code exists. These are design-time references, not implementation.

### 1.5 Smallest viable vertical slice

**Beat 1 → Beat 5: "Open Macksie → see your photos on the wall."**

This proves the entire demo architecture end-to-end:
- Tauri app launches and connects to Core (Beat 1) ✅ works
- Core serves identity (Beat 2) ✅ works
- A game-like surface renders Vault photos (Beats 4-5) — needs a mock game client

The slice requires:
1. A mock game client that opens a Bridge session, calls `bridge/vault/load`, and renders the result
2. No Veloren fork needed — a simple Rust binary or even a browser page that speaks Bridge
3. Proves: Bridge session lifecycle → Vault read → content rendering

**This slice is now fully implementable through Maxwell City.** The mock
Bridge client (P0-1) proves the protocol. Maxwell City provides the
walkable world. See Section 5 below.

---

## Part 1.5: Maxwell City — The Concrete Game Implementation

**Decision (2026-08-04):** Luanti is the initial world engine for the
killer demo. Maxwell City is a handcrafted Luanti city connected to
Macksie Core through the Bridge protocol. Full details in
`MACKSIE_CITY_ENGINEERING_PLAN.md`.

### Why Luanti instead of Veloren

- Lighter dependency (~20 MB vs multi-GB Veloren build)
- Voxel-native for handcrafted environments
- Lua modding with sandboxed, well-documented API
- Working Android client
- Already allocated in the six-game vision (Macksie Forge)
- Veloren remains the future Kingdom RPG path

### Beat-to-technology mapping

| Beat | Where it happens | Engine | Uses Bridge | Uses Vault | Uses Chronicle | Needs Luanti | Needs Mock/Sidecar | Engine-independent |
|------|-----------------|--------|-------------|-----------|----------------|-------------|-------------------|-------------------|
| 1 | Tauri app | Tauri | — | — | — | — | — | ✅ |
| 2 | Click Kingdom | Tauri → Luanti | ✅ session | — | — | ✅ | ✅ sidecar | — |
| 3 | Spawn in Plaza | Maxwell City | ✅ portrait, beacon | — | — | ✅ | — | — |
| 4 | Walk to Manor | Maxwell City | ✅ vault/load | ✅ | — | ✅ | — | — |
| 5 | Photos on walls | Maxwell City | ✅ vault/gallery | ✅ | — | ✅ | — | — |
| 6 | Walk upstairs | Maxwell City | — | — | — | ✅ | — | — |
| 7 | Open chest | Maxwell City | ✅ vault/load | ✅ | — | ✅ | — | — |
| 8 | Open book | Maxwell City | ✅ chronicle | — | ✅ | ✅ | — | — |
| 9 | Music room | Deferred | — | — | — | — | — | — |
| 10 | Walk outside | Maxwell City | — | — | — | ✅ | — | — |
| 11 | Meet player | Deferred (multiplayer) | ✅ portrait | — | — | ✅ | — | — |
| 12 | Add friend | Deferred (Kin UI) | ✅ kin API | — | — | ✅ | — | ✅ (Keep API) |
| 13 | Bulletin board | Deferred | — | — | — | — | — | — |
| 14 | Marketplace | Deferred | — | — | — | — | — | — |
| 15 | Kingdom Kart | Melee Arcade gate | ✅ session grant | — | ✅ | ✅ | — | — |

### Six Maxwell City locations = Beats 1–5 vertical slice

| # | Location | Beat | Ward |
|---|----------|------|------|
| 1 | City Gate / Arrival Plaza | 3 | Plaza |
| 2 | Maxwell Manor | 4 | Manor |
| 3 | Portrait Studio | 4 | Portrait |
| 4 | Vault Gallery | 5 | Vault |
| 5 | Chronicle Museum | 8 | Chronicle |
| 6 | Melee Arcade & World Gate | 15 | Melee |

### Demo identity fixtures required

- Two-node Keep lab (demo-maxwell + demo-scarlett) — **DONE** (P0-3, `be4461b`)
- Kin relationship established between nodes — **DONE**
- Sample Vault photos uploaded — **DONE**
- PicAlbumRead grant issued — **DONE**
- Gallery-worthy tag on demo photos — **DONE** (P0-6, `c7e60a8`)

### What still needs building

1. **Luanti installation** on megadesk (not yet installed)
2. **macksie-city game package** — the Luanti game directory
3. **Bridge sidecar** — mediates Lua ↔ Keep with session auth
4. **Photo wall rendering** — map Vault bytes to Luanti textures
5. **City map** — handcrafted six-location layout
6. **Demo orchestration** — one-command launch script

The protocol, session auth, Vault, Chronicle, and demo fixtures are
all complete. The remaining work is game engineering.

---

## Part 2: Per-Beat Execution Plan

### Beat 1: Open Macksie

**Audience sees:** Macksie launches fullscreen. Dark UI, gold accents, ward rail on the left, system bar on top. The Keep is running.

**User does:** Double-clicks the Macksie desktop icon.

**Identity/node/device:** Maxwell's identity on megadesk. Keep running as `macksie-core.service` on port 7331.

**Required components:**
- `linux-app/src/main.rs` — Tauri shell ✅ EXISTS
- `linux-app/dist/index.html` — Frontend ✅ EXISTS
- `core/src/lib.rs::start()` — Core startup ✅ EXISTS
- `macksie-core.service` — systemd unit ✅ EXISTS

**Required protocol/Bridge:** None — Tauri talks to Core directly via HTTP.

**Required game engineering:** None.

**Required UI work:** Manor dashboard content (currently shows ward rail but no dashboard content for the "Manor" ward).

**Required fixtures:** Identity + keys in `~/.config/macksie/` ✅ EXISTS on megadesk.

**Success condition:** App launches, connects to Core, shows identity name in the sidebar, all 20 wards visible in the rail.

**Failure behavior:** App shows "CORE offline" pill, identity shows "checking Core…".

**Automated test:** `core/tests/http_health.rs` — health endpoint responds 200.

**Manual verification:** `curl -s http://127.0.0.1:7331/health | jq .status` → `"ok"`.

**Dependencies:** None.

**Status: READY** — The app launches and connects. Dashboard content is cosmetic.

---

### Beat 2: Click Kingdom

**Audience sees:** Player clicks "Kingdom" in the ward rail. A game world loads. No launcher, no login.

**User does:** Clicks the Kingdom ward (♞) in the sidebar rail.

**Identity/node/device:** Same as Beat 1. A Bridge session is issued for the game.

**Required components:**
- `linux-app/dist/app.js` — Kingdom door handler (currently shows foretold placeholder)
- `core/src/bridge.rs` — Session issuance ✅ EXISTS
- `core/src/routes/bridge.rs` — `/bridge/session` endpoint ✅ EXISTS
- Game client binary — ❌ MISSING

**Required protocol/Bridge:**
- `bridge/session/request` → `bridge/session/grant` ✅ IMPLEMENTED in Keep
- Game client must call `POST /api/v1/bridge/session` with Ed25519 signature ❌ NO CLIENT

**Required game engineering:** Luanti with the macksie-city game package. The Tauri `launch_kingdom` command (P0-4 DONE) already spawns `mock-bridge-client` — this will be extended to launch the Luanti client instead. The Bridge sidecar mediates between Luanti Lua mods and the Keep. See `MACKSIE_CITY_ENGINEERING_PLAN.md` Section 9 for the full architecture.

**Required UI work:** Replace the mock-bridge-client launch with a Luanti client launch. The Kingdom door in `app.js` calls the Tauri command which spawns Luanti with the macksie-city game.

**Required fixtures:** Device signing key accessible to the game process.

**Success condition:** Clicking Kingdom spawns a game process that authenticates via Bridge and renders a world.

**Failure behavior:** Kingdom door shows "This room is foretold" placeholder text.

**Automated test:** `core/tests/http_bridge.rs` — session request with valid signature returns grant. ❌ No test for invalid signature rejection (the test uses a dummy signature and expects 401).

**Manual verification:** Launch mock client → session grant received → world renders.

**Dependencies:** Beat 1.

**Status: BLOCKED** — No game client exists. A mock client is the minimum viable path.

---

### Beat 3: Spawn in Plaza (Crownhollow)

**Audience sees:** Character materializes in a medieval town square. Cobblestones, lanterns, a fountain, a bulletin board. Other players may be visible.

**User does:** Nothing — spawning is automatic after Beat 2.

**Required components:**
- Plaza zone (Crownhollow) — ❌ MISSING (design exists in `KILLER_DEMO_WORLD.md`)
- Bridge `portrait/read` call for nameplate — ✅ KEEP-SIDE IMPLEMENTED
- Bridge `beacon/list` for server discovery — ✅ KEEP-SIDE IMPLEMENTED
- Bridge `sanctuary/policy` for safety restrictions — ✅ KEEP-SIDE IMPLEMENTED

**Required game engineering:** Veloren (or mock) server with a Plaza zone. Character spawning with Macksie nameplate.

**Required UI work:** Nameplate rendering with Macksie display name + crest.

**Required fixtures:** Plaza zone assets (3D models, textures).

**Success condition:** Player character stands in Crownhollow with their real Macksie name above their head.

**Failure behavior:** No world renders (Beat 2 blocker).

**Dependencies:** Beat 2.

**Status: BLOCKED** — Requires game client from Beat 2.

---

### Beat 4: Walk to your Manor

**Audience sees:** Player walks from the Plaza to a building with their crest. Inside is a persistent personal home with photos, furniture, and doorways to other Wards.

**User does:** Walks the character through the Manor door.

**Required components:**
- Manor private instance — ❌ MISSING
- Manor manifest format (furniture/decoration config) — ❌ MISSING (DESIGN only)
- Bridge `vault/load` for manifest — ✅ KEEP-SIDE IMPLEMENTED
- Bridge `chronicle/read` for trophy display — ✅ KEEP-SIDE IMPLEMENTED

**Required game engineering:** Zone transition from Plaza to Manor. Private instance system (only owner + granted visitors).

**Required UI work:** Manor interior rendering with configurable furniture/decoration.

**Required fixtures:** Manor manifest JSON in Vault.

**Success condition:** Player enters their Manor and sees their personalized space.

**Dependencies:** Beat 3.

**Status: BLOCKED** — Requires game client + Manor instance system.

---

### Beat 5: Desktop photos on the walls

**Audience sees:** Framed photographs on the Manor walls. Real photos from the player's Vault, rendered as textures in-world.

**User does:** Walks around the Manor, approaches photos.

**Required components:**
- Vault file listing — ✅ `core/src/files.rs::list()`
- Vault file download — ✅ `core/src/files.rs::read()`
- Bridge `vault/load` with visibility filter — ✅ KEEP-SIDE IMPLEMENTED
- Photo → texture rendering in game — ❌ MISSING (game-side)
- Gallery-worthy visibility tag — ❌ MISSING (needs Vault metadata field)

**Required game engineering:** Photo frames as 3D objects. Texture mapping from Vault content bytes.

**Required UI work:** Frame styling (gold on black, Macksie visual language). Caption display on approach.

**Required fixtures:** Test photos uploaded to Vault. ✅ Test exists in `core/tests/killer_demo_data_flow.rs`.

**Success condition:** Player sees their real uploaded photos as framed images on the Manor walls.

**Automated test:** `core/tests/killer_demo_data_flow.rs::signup_then_identity_then_vault_round_trip` ✅ PASSES — proves upload → list → retrieve works.

**Dependencies:** Beat 4.

**Status: PARTIAL** — Keep-side data flow proven by test. Game-side rendering missing.

---

### Beat 6: Walk upstairs

**Audience sees:** Player walks up a staircase within the Manor. Upper floor has labeled doors for each Ward.

**User does:** Walks up stairs, approaches Ward doors.

**Required components:** Manor upper floor zone — ❌ MISSING.

**Required game engineering:** Zone transition (ground floor → upper floor). Door objects with Ward sigils.

**Dependencies:** Beat 4.

**Status: BLOCKED** — Requires game client.

---

### Beat 7: Open a chest — it's your Vault

**Audience sees:** Player opens a chest. Inside are documents, photos, files — real Vault contents, browsable as objects.

**User does:** Clicks/interacts with the chest.

**Required components:**
- Vault file listing — ✅ `core/src/files.rs::list()`
- Vault file download — ✅ `core/src/files.rs::read()`
- Bridge `vault/load` — ✅ KEEP-SIDE IMPLEMENTED
- Chest 3D UI — ❌ MISSING (game-side)
- In-world file viewer — ❌ MISSING (game-side)

**Success condition:** Player sees their real Vault files inside a medieval chest UI.

**Automated test:** `killer_demo_data_flow.rs` covers the data flow.

**Dependencies:** Beat 6.

**Status: PARTIAL** — Keep-side proven. Game-side missing.

---

### Beat 8: Open a book — it's Chronicle

**Audience sees:** Player opens a book. Pages show their real history — signed events, achievements, milestones.

**User does:** Clicks/interacts with the book.

**Required components:**
- Chronicle ledger — ✅ `core/src/continuity.rs` (10-step drill tested)
- Bridge `chronicle/read` — ✅ KEEP-SIDE IMPLEMENTED (returns empty list, no persistent store)
- Book UI — ❌ MISSING (game-side)
- Persistent Chronicle store — ❌ MISSING (ledger exists, but no Bridge-connected store)

**Success condition:** Player sees their real Chronicle events in a medieval book UI.

**Dependencies:** Beat 6.

**Status: PARTIAL** — Ledger exists. Bridge publishes persist to `chronicle.json` and can be read back (P0-5 DONE). Game UI missing.

---

### Beat 9: Walk to a music room — it's Harp

**Audience sees:** A room with instruments and a music player. Real tracks from the Harp Ward play.

**User does:** Enters the room, interacts with the jukebox.

**Required components:**
- Harp HTTP routes — ✅ PARTIAL (`core/src/routes/harp.rs`)
- Music streaming from Vault — ❌ MISSING
- Music room zone — ❌ MISSING (game-side)

**Dependencies:** Beat 6.

**Status: BLOCKED** — No music streaming, no game zone.

---

### Beat 10: Walk outside

**Audience sees:** Player exits the Manor back to the shared world. Other players visible.

**User does:** Walks through the Manor exit.

**Required components:** Shared world server — ❌ MISSING.

**Dependencies:** Beat 3 (shared world must exist first).

**Status: BLOCKED**.

---

### Beat 11: Meet another player

**Audience sees:** Another character approaches with a real Macksie identity nameplate.

**User does:** Walks toward the other player.

**Required components:**
- Kin presence events — ✅ `core/src/kin.rs`
- Multiplayer server — ✅ Veloren has native multiplayer
- Macksie portrait integration on nameplates — ❌ MISSING (game-side)

**Required fixtures:** Second node with Kin relationship to the first.

**Success condition:** Both players see each other's real Macksie names and crests.

**Dependencies:** Beat 10.

**Status: PARTIAL** — Protocol works. Game integration missing.

---

### Beat 12: Add them as a Macksie friend

**Audience sees:** In-world friend request. Kin-styled proposal UI. On acceptance, crests exchange.

**User does:** Clicks "Add Friend" on the other player.

**Required components:**
- Kin relationship proposal — ✅ `core/src/kin.rs`, tested with real Keeps
- In-world proposal UI — ❌ MISSING (game-side)
- In-world acceptance notification — ❌ MISSING (game-side)

**Success condition:** Two players form a real Kin relationship through the game world.

**Dependencies:** Beat 11.

**Status: PARTIAL** — Protocol proven. Game UI missing.

---

### Beat 13: Walk to a bulletin board — it's Herald

**Audience sees:** A town bulletin board with pinned notices — real Herald posts.

**User does:** Reads posts, optionally writes one.

**Required components:**
- Herald routes — ✅ PARTIAL
- Bulletin board 3D object — ❌ MISSING (game-side)
- In-world text reader — ❌ MISSING (game-side)

**Dependencies:** Beat 10.

**Status: BLOCKED** — Game UI missing.

---

### Beat 14: Walk into a marketplace — it's Faire

**Audience sees:** Market stalls with sellers, prices in sats.

**User does:** Browses stalls, optionally purchases.

**Required components:**
- Faire routes — ✅ PARTIAL (spec)
- Treasury/Lightning — ❌ DESIGN only (no real Lightning channel)
- Market 3D zone — ❌ MISSING (game-side)

**Dependencies:** Beat 10.

**Status: BLOCKED**.

---

### Beat 15: Walk into a garage — drive away in Kingdom Kart

**Audience sees:** Garage with a kart. Player gets in, transitions to Kingdom Kart seamlessly.

**User does:** Enters the kart.

**Required components:**
- Kingdom Kart (SuperTuxKart fork) — ❌ NOT STARTED
- Cross-game session handoff — ❌ DESIGN only
- Garage zone — ❌ MISSING (game-side)

**Dependencies:** Beat 4 (garage is in Manor).

**Status: BLOCKED**.

---

## Part 3: Execution Backlog

### P0 — Demo Blockers

Only work required for the 15-beat walk.

| ID | Task | Files | Dependencies | Acceptance | Tests | Risk | Complexity |
|----|------|-------|--------------|------------|-------|------|------------|
| P0-1 | **Mock Bridge game client** — `core/src/bin/mock-bridge-client.rs` (428 lines). Standalone async binary that connects to a running Keep, opens a Bridge session with real Ed25519 auth, and exercises Beats 1-8: health check, session handshake, portrait read, Vault listing, Chronicle publish+read, and auth failure demo. Loads device keys from `~/.config/macksie/`. Accepts optional Keep URL argument. Committed at `48ab2e1`. Requires system-level Keep binary update (`sudo cp target/release/macksie-core /usr/local/bin/`) to demo against the live node. | `core/src/bin/mock-bridge-client.rs` | None | Binary builds, connects to Keep, exercises all endpoints, demonstrates auth boundary | Builds clean, runs against TestCore in tests | Low | MEDIUM | **DONE** |
| P0-2 | **Bridge session with real Ed25519 signature** — The current integration test (`http_bridge.rs`) uses a dummy signature and expects rejection. Add a test that generates a real keypair, signs the session request, and gets a valid grant back. | `core/tests/http_bridge.rs`, `core/src/bridge.rs` | None | Test passes: signed session request → valid session grant with signed keep_signature | New integration test | Low | SMALL |
| P0-3 | **Demo identity fixtures** — `scripts/setup-demo.sh` spawns two Keeps (demo-maxwell + demo-scarlett) with TLS, establishes Kin relationship, uploads sample Vault photos, issues PicAlbumRead grant. `scripts/teardown-demo.sh` cleans up. `core/tests/demo_fixtures.rs` has 2 integration tests (full lifecycle + stranger rejection). `demo.env` exports all connection info. Committed at `be4461b`. | `scripts/setup-demo.sh`, `scripts/teardown-demo.sh`, `core/tests/demo_fixtures.rs` | None | `setup-demo.sh` creates two Keeps with Kin + photos; `teardown-demo.sh` cleans up | 2 integration tests | Medium | MEDIUM | **DONE** |
| P0-4 | **Tauri Kingdom launcher** — `launch_kingdom` Tauri command in `linux-app/src/main.rs` spawns `mock-bridge-client` as a child process with the Keep URL. Kingdom door in `app.js` calls the command and shows "Launching Kingdom..." state. Committed at `8113cde`. | `linux-app/src/main.rs`, `linux-app/dist/app.js` | P0-1 | Clicking Kingdom spawns the mock client | Tauri build succeeds | Low | SMALL | **DONE** |
| P0-5 | **Chronicle persistent store** — Bridge `chronicle/publish` writes through `ChronicleStore` (`core/src/chronicle.rs`), persisted to `chronicle.json` in the state directory. `chronicle/read` returns stored events filtered by type, time, and limit. Publisher identity comes from the authenticated session (not the game-supplied payload). Events survive Core restarts. Proven by `chronicle_persists_acore_restart` integration test (write → stop → restart → read). | `core/src/chronicle.rs`, `core/src/routes/bridge.rs`, `core/src/server.rs`, `core/src/lib.rs`, `core/tests/http_bridge.rs` | None | Publish via Bridge → read back → restart → still present. Unauthorized sessions rejected (401). | 6 unit + 4 integration | Low | SMALL | **DONE** |
| P0-6 | **Gallery-worthy Vault tag** — `gallery_worthy: bool` field added to `StoredFile` in `core/src/files.rs` (serde default for backward compat). `list_gallery_worthy()` method returns only tagged files. New Bridge route `POST /api/v1/bridge/vault/gallery` exposes the filtered list. Committed at `c7e60a8`. | `core/src/files.rs`, `core/src/routes/bridge.rs`, `core/tests/http_bridge.rs` | None | Gallery endpoint returns only gallery_worthy files | Unit + integration tests | Low | SMALL | **DONE** |

### P1 — Demo Reliability

Work required to make the demo repeatable, recoverable, and easy to run.

| ID | Task | Files | Dependencies | Acceptance | Tests | Risk | Complexity |
|----|------|-------|--------------|------------|-------|------|------------|
| P1-1 | **Demo orchestration script** — A single `scripts/run-demo.sh` that starts two throwaway Keeps, establishes their Kin relationship, uploads fixture photos, launches the Tauri app, and runs the mock game client. | `scripts/run-demo.sh` (new) | P0-1, P0-3 | One command produces a working demo environment | Script exits 0 on success, non-zero on failure | Low | MEDIUM |
| P1-2 | **Demo teardown script** — Clean up throwaway Keeps, temp state dirs, and running processes after the demo. | `scripts/teardown-demo.sh` (new) | P1-1 | After teardown, no demo artifacts remain on disk | Script test | Low | SMALL |
| P1-3 | **Bridge session renewal** — Sessions currently expire after 2 hours with no renewal path. Add a `bridge/session/renew` endpoint. | `core/src/routes/bridge.rs`, `core/src/bridge.rs` | None | Renewing a valid session extends its TTL; renewing an expired session fails | Integration test | Low | SMALL |
| P1-4 | **Bridge client library** — A Rust crate (`bridge-client`) that wraps the HTTP calls + envelope construction so game clients don't reimplement the protocol. | `bridge-client/` (new workspace member) | P0-1 | `BridgeClient::new(url).open_session(keys)` returns a valid grant | Unit tests with mock HTTP | Low | MEDIUM |
| P1-5 | **Tauri GPU fallback** — The WebKit renderer fails on some displays (GBM buffer errors). Add a `WEBKIT_DISABLE_COMPOSITING_MODE=1` environment variable to the Tauri launch config, or detect the failure and fall back to browser mode. | `linux-app/tauri.conf.json`, `linux-app/src/main.rs` | None | App launches on displays that previously showed black screen | Manual test on megadesk | Low | SMALL |

### P2 — Demo Presentation

Visual polish, landing-page mirroring, narration support.

| ID | Task | Files | Dependencies | Acceptance | Tests | Risk | Complexity |
|----|------|-------|--------------|------------|-------|------|------------|
| P2-1 | **Manor dashboard content** — The Tauri app's Manor ward currently shows an empty page. Add a dashboard with identity card, device status, recent Chronicle events, and the Kingdom launch button. | `linux-app/dist/app.js`, `linux-app/dist/styles.css` | None | Manor ward shows meaningful content on launch | Manual | Low | MEDIUM |
| P2-2 | **Landing page** — A static HTML page at `web/` that mirrors the demo: the 15-beat walk as numbered cards, each linking to the relevant Ward. Serves as the public-facing conversion page. | `web/landing/` (new) | None | Page loads, shows all 15 beats, links to macksie.com | HTML validation | Low | MEDIUM |
| P2-3 | **Demo recording script** — Automate the screen recording of the 15-beat walk for the demo reel. | `scripts/record-demo.sh` (new) | P1-1 | Script starts recording, runs the demo, stops recording, outputs MP4 | Manual | Medium — depends on screen capture tooling | MEDIUM |
| P2-4 | **Kingdom world prototype** — A minimal Veloren server with Crownhollow Plaza zone, one Manor entrance, and one Ward room. Not the full game — just enough geometry to walk the first 6 beats. | `macksie-games/kingdom/` | P0-4 | Player can spawn in Crownhollow and walk to the Manor door | Manual | High — Veloren fork engineering | LARGE |

### Deferred

Not required for the killer demo.

| Item | Reason |
|------|--------|
| Nine-door Home app (Priority 3) | Complementary surface, not the demo |
| H-05 Stage F completion | Architecture improvement, not demo-blocking |
| H-06 Vault encryption per-object | Protocol hardening, demo works without it |
| Android app | Demo is desktop-first |
| Macksie OS (bootable ISO) | Separate project, out of v1.0 scope |
| Treasury Lightning integration | Beat 14 uses stub; real Lightning is post-demo |
| All 18 Wards at full maturity | Demo needs 6 real + 12 placeholder |
| Dame integration | Separate project |

---

## Part 4: Recommended Next Tasks

**All P0 demo blockers are resolved.** The protocol is ready. The game
engineering is the primary blocker.

### Immediate next: CITY-002 — Minimal Luanti development package

1. Install Luanti 5.9+ on megadesk (`dnf install luanti` or build from source).
2. Create the `macksie-city/` game directory with `game.conf` and the mod skeleton.
3. Verify the game loads in Luanti with six placeholder locations.
4. No secrets, no copyrighted assets, no backend access yet.

**This unlocks the entire CITY-003 through CITY-012 pipeline.**

### After CITY-002: CITY-004 — Bridge sidecar

Build the sidecar that mediates between Luanti and the Keep:
- Extract client-side logic from `mock-bridge-client.rs`
- Persistent HTTP server on localhost:7340
- Holds Bridge session token, signs requests with Ed25519
- Returns simplified JSON to Lua mods

### Full vertical slice: CITY-005 through CITY-007

Prove the Beat 1–5 walk end-to-end:
- Real Bridge session from Luanti through sidecar to Keep
- Portrait data rendered in the Portrait Studio
- Gallery-worthy Vault photos on the walls

**No risk to existing code.** The city is additive — a new game
package and a new sidecar binary. The Core, Bridge, and test suite
remain unchanged.
