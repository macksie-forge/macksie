# Melee Ward Game Integration Engineering Plan

**Date:** 2026-08-02
**Status:** Draft for review
**Depends on:** H-05 (stages D–G), H-06 (encrypted Vault), H-10 (auth hardening)

---

## 1. Vision

The Melee Ward is Macksie's gaming layer. Today it handles session
announcements for RetroArch netplay. This plan extends Melee into a
full game integration framework where:

- **Identity is portable.** Your game identity is your Macksie
  identity — Ed25519 signed, device-aware, revocable.
- **Tournaments are verifiable.** Match results are signed events.
  No central leaderboard can be tampered with.
- **State persists.** Game saves, replays, and leaderboards live in
  the Vault (encrypted, replicated across your devices).
- **Friends play together.** Grants control who can join your game
  sessions. Revocation instantly cuts off access.
- **Lightning carries value.** Tournament entry fees, prize pools,
  developer tips, server funding — all via Treasury.

---

## 2. Games

### Priority 1: Luanti (Minetest) — The Anchor

**Why:** Open source, Lua mod API, client-server, block-world
permission model maps directly to Kin grants, mesh-friendly, the
best proof-of-concept for "two Keeps sharing a world."

**Integration depth:** Deep — full mod that speaks Kin over HTTP.

### Priority 2: OpenRA — The Tournament Platform

**Why:** Deterministic lockstep, C# traits, Lua triggers, match
replays as signed events, built for competitive play.

**Integration depth:** Moderate — Lua scripting layer that signs
match results into Kin.

### Priority 3: DCSS — The Identity Proving Ground

**Why:** Single-player, but death/character persistence is a perfect
Continuity ledger use case. Online scoring (CAO server) can be
verified via Kin signatures.

**Integration depth:** Light — Lua hook that signs characters and
scores.

### Priority 4: 0 A.D. — The Complex RTS

**Why:** JavaScript modding, rlinterface HTTP API, deterministic
simulation, large community.

**Integration depth:** Moderate — JS component that reports game
events to Kin.

---

## 3. New Kin Capabilities

Add to `core/src/kin.rs` `Capability` enum:

```rust
// Melee Ward capabilities
MeleeSessionCreate,      // melee.session.create
MeleeSessionJoin,        // melee.session.join
MeleeReplayStore,        // melee.replay.store
MeleeReplayRead,         // melee.replay.read
MeleeLeaderboardRead,    // melee.leaderboard.read
MeleeTournamentCreate,   // melee.tournament.create
MeleeTournamentJoin,     // melee.tournament.join
MeleeTournamentResult,   // melee.tournament.result
MeleeWorldGrant,         // melee.world.grant (Luanti-specific)
MeleeWorldRead,          // melee.world.read (Luanti-specific)
```

These follow the same pattern as existing capabilities — narrow,
resource-scoped, revocable.

---

## 4. New Kin Event Types

Add to `core/src/kin.rs` event model:

```rust
// Melee event payloads (signed, append-only)
MeleeSessionAnnounced {
    session_id: String,
    game: String,           // "luanti", "openra", "dcss", "0ad"
    host_identity: String,
    host_device_id: String,
    address: String,        // IP:port or .onion
    game_version: String,
    announced_at_unix: u64,
}

MeleeSessionJoined {
    session_id: String,
    player_identity: String,
    player_device_id: String,
    joined_at_unix: u64,
}

MeleeMatchResult {
    session_id: String,
    game: String,
    players: Vec<PlayerResult>,  // identity + score/outcome
    replay_hash: Option<String>, // BLAKE3 of replay file
    signed_at_unix: u64,
}

MeleeTournamentCreated {
    tournament_id: String,
    game: String,
    creator_identity: String,
    entry_fee_sats: Option<u64>,
    max_players: u32,
    created_at_unix: u64,
}

MeleeTournamentResult {
    tournament_id: String,
    game: String,
    rankings: Vec<PlayerResult>,
    prize_distribution: Option<Vec<PrizeEntry>>,
    signed_at_unix: u64,
}
```

Each event type gets a `proof_bytes()` method following the existing
deterministic length-framed pattern (e.g.
`MACKSIE-MELEE-SESSION-ANNOUNCED` prefix).

---

## 5. Phase 1: Luanti Integration (Melee × Manor × Vault)

### 5.1 The Macksie Luanti Mod

A Lua mod (`macksie_melee`) that runs server-side in Luanti and
communicates with the local Keep via HTTP (127.0.0.1:7331).

```
mods/macksie_melee/
  init.lua              — mod entry point
  kin_client.lua        — HTTP client for Keep API
  session.lua           — session announce/join logic
  permissions.lua       — Kin grant checking for world access
  replay.lua            — sign and store match replays
  mod.conf              — mod metadata
```

### 5.2 Capabilities Mapping

| Luanti Action | Kin Capability | Resource Scope |
|---------------|----------------|----------------|
| Player joins server | `MeleeSessionJoin` | session_id |
| Block place/break (protected area) | `MeleeWorldGrant` | world_id + region |
| Server listing | `MeleeSessionCreate` | session_id |
| Replay save | `MeleeReplayStore` | replay_hash |
| Shared world access | `MeleeWorldRead` | world_id |

### 5.3 Session Lifecycle

```
1. Player A starts a Luanti server with macksie_melee mod
2. Mod calls POST /api/v1/melee/sessions/announce
   → Keep signs MeleeSessionAnnounced event
   → Event queued in outbox for federation/mesh delivery
3. Player B sees the session (via Herald message or Melee dashboard)
4. Player B's mod calls POST /api/v1/melee/sessions/join
   → Keep checks MeleeSessionJoin grant (does A have a grant for B?)
   → If granted, signs MeleeSessionJoined event
   → Luanti server accepts the connection
5. During play, mod periodically re-announces (keeps session alive)
6. On disconnect, mod signs session end
```

### 5.4 World Permissions via Kin Grants

```
1. Player A owns a shared world (server)
2. A issues grant: MeleeWorldRead → B, resource=world_id, ttl=7 days
3. B's mod checks the grant before allowing block modifications
4. A revokes → B can still read but not write
5. Revocation propagates via mesh even if B is offline
```

### 5.5 Replay Signing

```
1. Match ends, mod serializes replay to bytes
2. Mod computes BLAKE3 hash of replay
3. Mod calls POST /api/v1/melee/replays/store
   → Keep encrypts replay (AES-256-GCM per-object key)
   → Stores in Vault
   → Signs MeleeMatchResult event with replay_hash
4. Other players can verify the replay hash against the signed event
```

### 5.6 Implementation Tasks

| Task | Est. | Depends |
|------|------|---------|
| Define Melee event types in `core/src/melee.rs` | 2d | — |
| Add Melee capabilities to `kin.rs` | 1d | — |
| Create `core/src/routes/melee.rs` (announce, join, replay, leaderboard) | 5d | event types |
| Add Melee HTTP endpoints to local + LAN routers | 2d | routes |
| Write Macksie Luanti mod (`macksie_melee`) | 5d | endpoints |
| Session lifecycle tests (announce → join → leave) | 2d | mod |
| Grant-based world permission tests | 2d | mod |
| Replay signing + Vault storage tests | 2d | mod |
| Mesh propagation test (two Keeps, one Luanti server) | 3d | all |
| **Phase 1 total** | **~24d** | |

---

## 6. Phase 2: OpenRA Tournament Integration

### 6.1 Lua Script Layer

An OpenRA Lua script (`macksie_tournament.lua`) that hooks into
match events and reports results to the Keep.

```lua
-- hooks into OpenRA Trigger system
Trigger.OnKilled(function(actor, attacker)
    -- track kills per player
end)

Trigger.OnPlayerWon(function(player)
    -- report match result to Keep
    local result = build_result(player)
    http_post("http://127.0.0.1:7331/api/v1/melee/matches/result", result)
end)
```

### 6.2 Tournament Bracket in Melee Ward

```
1. Creator issues MeleeTournamentCreate event
2. Players join via MeleeTournamentJoin (requires creator's grant)
3. Each match result is a signed MeleeMatchResult event
4. After all matches, creator signs MeleeTournamentResult with rankings
5. Prize distribution (if entry fees) via Lightning/Treasury
```

### 6.3 Implementation Tasks

| Task | Est. | Depends |
|------|------|---------|
| OpenRA Lua script for match event capture | 3d | Phase 1 endpoints |
| Tournament bracket state machine in `melee.rs` | 5d | event types |
| Tournament HTTP routes (create, join, report, finalize) | 3d | bracket |
| Signed leaderboard (Merkle tree of match results) | 3d | results |
| Lightning integration for prize pools | 2d | Treasury |
| OpenRA mod packaging + documentation | 2d | all |
| **Phase 2 total** | **~18d** | |

---

## 7. Phase 3: DCSS Character Signing

### 7.1 Lua Hook

DCSS's `c_persist` table survives death. A Lua hook signs the
character summary at key moments:

```lua
-- at character death or online scoring submission
function macksie_sign_character()
    local summary = {
        name = you.name(),
        species = you.species(),
        background = you.background(),
        xl = you.experience_level(),
        score = you.score(),
        place = you.place(),
        turns = you.turns(),
        runes = you.runes(),
        death_message = you.death_message(),
    }
    -- POST to Keep: sign and store as Vault object
end
```

### 7.2 Verifiable Scoring

```
1. Player's DCSS mod signs character at death
2. Signed event stored in Vault + optionally announced to leaderboard
3. Other players can verify: "this score was produced by this identity
   at this time, and the character data hasn't been tampered with"
4. Community leaderboard aggregates signed scores (trust the signature,
   not the server)
```

### 7.3 Implementation Tasks

| Task | Est. | Depends |
|------|------|---------|
| DCSS Lua hook for character signing | 2d | Phase 1 endpoints |
| Character summary event type in `melee.rs` | 1d | — |
| Verifiable leaderboard (signed score aggregation) | 3d | event type |
| DCSS mod packaging | 1d | all |
| **Phase 3 total** | **~7d** | |

---

## 8. Phase 4: 0 A.D. Integration

### 8.1 JS Component

0 A.D.'s `rlinterface` module provides HTTP API access. A custom
mod would:

```javascript
// simulation/components/MeleeReporter.js
MeleeReporter.prototype.OnMatchEnd = function() {
    var result = this.GetMatchResult();
    HTTPPOST("http://127.0.0.1:7331/api/v1/melee/matches/result",
             JSON.stringify(result));
};
```

### 8.2 Implementation Tasks

| Task | Est. | Depends |
|------|------|---------|
| 0 A.D. mod with MeleeReporter component | 3d | Phase 1 endpoints |
| Match result event capture + signing | 2d | mod |
| 0 A.D. mod packaging + documentation | 1d | all |
| **Phase 4 total** | **~6d** | |

---

## 9. Melee Ward Dashboard

A web UI section in the Melee Ward showing:

- **Active sessions** — games being hosted right now (by friends
  or self)
- **Leaderboards** — verifiable, signed scores across games
- **Tournaments** — brackets, entry, results, prize pools
- **Replays** — stored in Vault, downloadable, verifiable
- **Friends' activity** — who's playing what (presence via Herald)

### UI Tasks

| Task | Est. | Depends |
|------|------|---------|
| Melee dashboard page (sessions, leaderboards, tournaments) | 5d | endpoints |
| Tournament bracket UI | 3d | bracket state |
| Replay viewer/download | 2d | Vault integration |
| **UI total** | **~10d** | |

---

## 10. File Map

### New Files

```
core/src/melee.rs              — expanded: event types, tournament state
core/src/routes/melee.rs       — HTTP routes for game integration
core/src/melee/
  luanti.rs                    — Luanti-specific event handling
  openra.rs                    — OpenRA-specific event handling
  dcss.rs                      — DCSS-specific event handling
  zero_ad.rs                   — 0 A.D.-specific event handling
  tournament.rs                — tournament bracket state machine
  leaderboard.rs               — signed score aggregation
  replay.rs                    — replay storage + verification

mods/macksie_melee/            — Luanti mod
  init.lua
  kin_client.lua
  session.lua
  permissions.lua
  replay.lua
  mod.conf

openra/mods/macksie_tournament/ — OpenRA Lua script
  macksie_tournament.lua
  rules.yaml

dcss/macksie_hook/             — DCSS Lua hook
  macksie_score.lua

0ad/mods/macksie_melee/        — 0 A.D. mod
  mod.json
  simulation/components/MeleeReporter.js
```

### Modified Files

```
core/src/kin.rs                — add Melee capabilities to Capability enum
core/src/routes/mod.rs         — register melee routes
core/src/server.rs             — wire MeleeState into AppState
core/src/lib.rs                — register new modules
web/maxwell-profile/site/assets/wards-data.js — update Melee status
```

---

## 11. Total Estimate

| Phase | Games | Days |
|-------|-------|------|
| Phase 1 | Luanti (deep) | ~24 |
| Phase 2 | OpenRA (moderate) | ~18 |
| Phase 3 | DCSS (light) | ~7 |
| Phase 4 | 0 A.D. (moderate) | ~6 |
| UI | Melee dashboard | ~10 |
| **Total** | **4 games + dashboard** | **~65d** |

### Suggested Order

1. **Phase 1 first** — Luanti is the anchor. It proves the entire
   integration pattern (mod → Keep HTTP → Kin events → Vault → mesh).
   Once this works, every subsequent game is a thinner adapter.

2. **Phase 3 next** — DCSS is tiny (7d) and proves single-player
   identity signing. Good quick win after the heavy Luanti work.

3. **Phase 2** — OpenRA tournaments build on the event types and
   leaderboard infrastructure from Phases 1+3.

4. **Phase 4 last** — 0 A.D. is the most complex game engine and
   the least urgent.

5. **UI throughout** — build the Melee dashboard incrementally as
   each game comes online.

---

## 12. Open Questions

1. **Luanti mod distribution.** How do users install the
   `macksie_melee` mod? Options: bundled with Macksie, Luanti
   ContentDB, or manual install. ContentDB is the standard channel.

2. **Tournament anti-cheat.** Deterministic lockstep (OpenRA, 0 A.D.)
   means the server can verify sync hashes. For Luanti, the server
   is authoritative. DCSS is single-player so signing is
   attestation, not anti-cheat. How much anti-cheat do we want?

3. **Lightning integration timing.** Treasury (Lightning) is
   "coming soon." Tournament prize pools depend on it. Should we
   build tournament mechanics without Lightning first (free
   tournaments only)?

4. **Mesh propagation latency.** Game sessions are time-sensitive.
   Mesh relay adds latency. Should session announcements use the
   fast path (direct LAN broadcast) and only tournament results go
   through mesh?

5. **Replay retention policy.** Replays in Vault consume storage.
   Should there be a TTL or size budget? Who decides — the player
   or the server host?
