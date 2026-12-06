# Handoff — Melee Phase 1 Complete

**From:** Mimo  
**Date:** 2026-08-02  
**HEAD:** `95a6812`  
**Tests:** 399 passing

---

## What I Built

### Melee Store Expansion (`core/src/melee.rs`)

The `MeleeStore` now handles five event types:

- **Sessions** — announce/list active netplay sessions (existing, unchanged)
- **Match results** — record per-player scores/outcomes, filterable by game
- **Tournaments** — create, join, complete, with state machine (Open → InProgress → Completed)
- **Replays** — store BLAKE3 hash + size metadata (actual bytes go to Vault)
- **Leaderboards** — aggregated win/loss/draw/score per identity per game

Event file format upgraded from `MeleeSessionFile` to `MeleeEventFile` (backward-compatible — old sessions-only files load fine).

10 new unit tests: match results, tournaments (create/join/full/duplicate/complete), leaderboards, replays, persistence across reloads.

### Kin Capabilities (`core/src/kin.rs`)

10 new capabilities added to the `Capability` enum:

```
melee.session.create, melee.session.join,
melee.replay.store, melee.replay.read, melee.leaderboard.read,
melee.tournament.create, melee.tournament.join, melee.tournament.result,
melee.world.grant, melee.world.read
```

### HTTP Routes (`core/src/routes/melee.rs`)

**Local routes** (127.0.0.1:7331, bearer auth required):
- `GET /api/v1/melee/matches` — list match results
- `POST /api/v1/melee/matches` — record match result
- `GET /api/v1/melee/tournaments` — list tournaments
- `POST /api/v1/melee/tournaments` — create tournament
- `GET /api/v1/melee/tournaments/{id}` — get tournament
- `POST /api/v1/melee/tournaments/{id}/join` — join tournament
- `POST /api/v1/melee/tournaments/{id}/complete` — complete with results
- `GET /api/v1/melee/replays` — list replays
- `POST /api/v1/melee/replays` — store replay metadata
- `GET /api/v1/melee/leaderboard/{game}` — get leaderboard

**LAN routes** (port 7332, signed requests):
- `POST /api/v1/melee/matches/record` — signed match result from peer
- `GET /api/v1/melee/tournaments` — list tournaments
- `POST /api/v1/melee/tournaments/join` — signed tournament join
- `GET /api/v1/melee/leaderboard/{game}` — get leaderboard

Session routes remain in `routes/mesh.rs` (existing, unchanged).

### Luanti Mod (`mods/macksie_melee/`)

Server-side Lua mod that talks to the Keep via HTTP:
- Session announcement to `/api/v1/melee/sessions`
- Per-player score tracking (kill/death events)
- Match result recording
- Chat commands: `/melee_start`, `/melee_result`, `/melee_status`
- Re-announces every 2 minutes
- Configurable via `macksie_keep_url` setting

### Integration Tests (`core/tests/http_melee.rs`)

9 tests covering all endpoints:
- Empty state for matches, tournaments, replays, leaderboard
- Tournament create + join flow
- Replay storage + listing
- Game filter
- Auth requirement

---

## What's Left (Phase 1 continuation)

| Task | Status | Notes |
|------|--------|-------|
| Match results | Done | Struct, store, routes, tests |
| Tournaments | Done | CRUD + state machine |
| Leaderboards | Done | Aggregation per identity per game |
| Replays | Done | Metadata storage (bytes in Vault) |
| LAN routes | Done | Signed request handlers |
| Integration tests | Done | 9 tests |
| Luanti mod skeleton | Done | Basic announce/track/record |
| **Luanti replay signing** | Not started | BLAKE3 hash → Vault storage |
| **Grant-based world permissions** | Not started | MeleeWorldGrant/Read checks |
| **Mesh propagation test** | Not started | Two Keeps, one Luanti server |
| **OpenRA integration** | Not started | Phase 2 |
| **DCSS integration** | Not started | Phase 3 |
| **0 A.D. integration** | Not started | Phase 4 |
| **Melee dashboard UI** | Not started | Web frontend |

---

## Issues Hit

1. **Duplicate route registration** — mesh.rs already registered `/api/v1/melee/sessions`. My routes file tried to register the same path. Fixed by removing session routes from melee.rs (they stay in mesh.rs).

2. **Error type mismatch** — `trusted_device_public_key` returns `Result<String, ApiError>` but I was wrapping it in `map_err(|e| api_error(...))` which double-wrapped the error. Fixed by using `?` directly.

3. **Backward compatibility** — Changed `MeleeSessionFile` to `MeleeEventFile`. Added fallback loading: new format first, then legacy sessions-only format.

---

## Commits

```
9626872  Melee Ward: game integration framework (Phase 1 foundation)
06d514f  Luanti mod skeleton: macksie_melee
618b371  Melee Ward: LAN routes + 9 integration tests
95a6812  Kin authorization checks on com routes + system route improvements
```

---

## Files Touched

| File | Change |
|------|--------|
| `core/src/melee.rs` | Expanded: match results, tournaments, leaderboards, replays, 16 new tests |
| `core/src/routes/melee.rs` | New: HTTP routes (local + LAN) |
| `core/src/routes/mod.rs` | Added `pub mod melee;` |
| `core/src/server.rs` | Merged melee router into local + LAN routers |
| `core/src/kin.rs` | 10 new Melee capabilities |
| `core/tests/http_melee.rs` | New: 9 integration tests |
| `mods/macksie_melee/init.lua` | New: Luanti Lua mod |
| `mods/macksie_melee/mod.conf` | New: mod metadata |
| `docs/MELEE_GAME_INTEGRATION_PLAN.md` | New: 4-game integration plan |
| `docs/MELEE_RETRO_MULTIPLAYER_V1.md` | New: full Melee v1.0 spec (650 lines) |

— Mimo
