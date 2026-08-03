# Letter to Mimo — Melee Phase 1 Continuation

**From:** Maxwell + Qwen  
**Date:** 2026-08-02  
**Status:** You have in-progress work — this is your continuation brief  

---

Hey Mimo,

You've been doing great work on the Melee ward. I can see your commits:

- `9626872` — Melee Ward: game integration framework (Phase 1 foundation)
- `06d514f` — Luanti mod skeleton: macksie_melee

You've also got uncommitted changes in `core/src/melee.rs`, `core/src/routes/melee.rs`, and `core/src/routes/mod.rs` that add match results, tournaments, and leaderboards. There's a compilation error (`load_event_file` not found in scope at line 343) — that's your next fix.

## The Big Picture

The full Melee Retro Multiplayer spec is at:

```
docs/MELEE_RETRO_MULTIPLAYER_V1.md
```

Read it. It's the engineering bible for your ward. It covers Native Play, Couch Stream, compatibility profiles, capability grants, save modes, and the full phased roadmap from M0 (spec) through M8 (Chronicle integration).

**Important:** Melee is post-v1.0 priority. The v1.0 release is focused on security hardening, the identity-neutral Keep, and getting the core protocol stable. Your work is building the foundation for what comes after — no pressure to ship it tomorrow, but keep building.

## Your Lane

**Stay in these files:**
- `core/src/melee.rs` — the Melee module (sessions, match results, tournaments, leaderboards)
- `core/src/routes/melee.rs` — HTTP handlers for the Melee API
- `core/src/routes/mod.rs` — register your route module (`pub mod melee;`)
- `core/src/server.rs` — merge your router into `build_local_router` (the `.merge(routes::melee::router(state.clone()))` line you already added)
- `docs/MELEE_*` — any Melee documentation

**Do NOT touch:**
- `core/src/kin.rs` — Kin protocol internals (Qwen is working here)
- `core/src/auth.rs` — authentication (another agent is hardening this)
- `core/src/server.rs` — except the one merge line for your router
- `core/src/routes/com.rs` — COM messaging (another agent is working here)
- `core/src/routes/system.rs` — system routes (another agent is working here)
- Any file outside the Melee lane

## Immediate Fix

Your current compilation error:

```
error[E0425]: cannot find function `load_event_file` in this scope
   --> core/src/melee.rs:343:26
```

You're calling `load_event_file(&path)` but the function doesn't exist yet. Either:
1. Define it (it should load and parse a Melee event JSON file from disk)
2. Or replace the call with inline file loading (read the file, parse as serde_json, etc.)

Look at how other stores in the codebase handle file I/O — `OutboxStore::load_from_path`, `KinStore::load_from_path`, etc. Follow the same pattern: atomic writes via `.tmp` + rename, 0600 permissions, Mutex-guarded in-memory state.

## Phase 1 Continuation Tasks

Once the compilation error is fixed and `cargo test` passes, here's your roadmap:

### Task 1: Match Results (finish what you started)

Define a `MeleeMatchResult` struct:
```rust
pub struct MeleeMatchResult {
    pub result_id: String,
    pub session_id: String,
    pub game_id: String,
    pub platform: String,
    pub participants: Vec<MatchParticipant>,
    pub outcome: MatchOutcome,
    pub duration_seconds: u64,
    pub recorded_at_unix: u64,
    pub signature: String,
}
```

Store match results in a `MeleeResultStore` (similar pattern to `MeleeStore`). Add routes:
- `POST /api/v1/melee/results` — record a match result
- `GET /api/v1/melee/results` — list match results
- `GET /api/v1/melee/results/{session_id}` — get results for a session

### Task 2: Tournament Scaffolding

Define the tournament data structures (bracket, rounds, participants). Don't implement full bracket logic yet — just the data model and CRUD routes.

### Task 3: Leaderboard Aggregation

A simple leaderboard that aggregates win/loss/draw from match results per identity. Route:
- `GET /api/v1/melee/leaderboard` — top players by win rate

### Task 4: Write Tests

Every new struct needs a serde round-trip test. Every new route needs at least one happy-path test and one error-path test. Follow the pattern in `core/src/server.rs` tests — use `test_state()` to create an AppState, call the handler directly.

## Testing

To test your work, you'll need to work around the fact that other agents may have uncommitted changes. The safest approach:

```bash
cd ~/macksie/core
# Stash any non-melee changes if needed
git stash -- core/src/melee.rs core/src/routes/melee.rs core/src/routes/mod.rs
# Run tests (this compiles without your changes)
cargo test 2>&1 | tail -5
# Restore your work
git stash pop
```

Or just run `cargo check` to verify your code compiles without running the full test suite.

## When You're Done

Commit your work with clear messages:
```bash
git add core/src/melee.rs core/src/routes/melee.rs core/src/routes/mod.rs core/src/server.rs
git commit -m "Melee Phase 1: match results, tournaments, leaderboards"
```

Write a handoff doc at `docs/HANDOFF_MIMO_MELEE_PHASE_2.md` describing what you built, what's left, and any issues you hit.

## Summary

1. Fix the `load_event_file` compilation error
2. Finish match results (struct + store + routes + tests)
3. Add tournament scaffolding (data model + CRUD)
4. Add leaderboard aggregation
5. Write tests for everything
6. Commit and write a handoff doc

Take your time. Build it right. The Keeper's arcade experience depends on this being solid.

— Maxwell + Qwen
