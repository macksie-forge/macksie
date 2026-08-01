# Project 1 — Codebase Recovery, CI & Shared Plumbing

**Window:** coder-1 · **Wave:** 1 · **Depends on:** nothing
**Status:** COMPLETE (all substeps committed; CI green)

## Mission

Make `main` the stable trunk every other window builds on: clean history,
green CI (fmt + clippy + test + release build + Android assemble), shared
utilities, and a `server.rs` split so no two windows ever edit the same route
file.

## Where to look

- This repo: `core/` is the Rust crate; `docs/MASTER_PLAN_V1.md` is the plan.
- Already done before you start: outbox + Kin federation work was committed,
  and `.github/workflows/ci.yml` exists (core fmt/clippy/test/release, FFI
  test, Linux CLI test, Android assemble). Verify it's still green locally.

## File ownership

**Yours:** `.github/`, `core/src/util.rs` (new), `core/src/paths.rs`,
`core/src/server.rs` (route splitting ONLY), `Makefile`/`justfile`,
`docs/DEVELOPER.md`, `scripts/ci*`
**Not yours:** `core/src/kin.rs` logic, `core/src/outbox.rs`, auth behavior,
any Ward feature logic, `android/` beyond CI jobs, `linux-app/`, `os/`,
`directory/`, `dame/`.

## The five steps

1. **Clean history.** (Done.) In-progress Kin federation work committed as one
   documented commit. `testing.txt` junk excluded.
2. **CI green.** (Done — workflow exists.) Jobs: core fmt/clippy/test/release
   build; FFI test; Linux client test; Android `assembleDebug` with APK
   artifact. Confirm the Android job actually runs before merging P4.
3. **Shared plumbing.** (Done.) Extract `now_unix()`, response envelope,
   error/health shapes, `state_dir()` into `core/src/util.rs`; de-duplicate
   across `server.rs`, `kin.rs`, `mesh.rs`, `sync.rs`. No behavior change.
4. **Split `server.rs` (~3,800 lines) into route modules.** New
   `core/src/routes/` directory: `kin.rs`, `com.rs`, `pic.rs`, `plaza.rs`,
   `governance.rs`, `sanctuary.rs`, `mesh.rs`, `protocol.rs`, `system.rs`.
   Each exposes `pub fn router(state: Arc<AppState>) -> Router` and the top
   level composes them. Behavior identical. Add HTTP integration tests that
   boot Core against a `tempfile` state dir (`core/tests/http_*.rs`).
5. **Definition of Done + developer docs.** `docs/DEVELOPER.md`: build, test,
   run, VM scripts, state layout, route registration pattern every window must
   follow. Publish a version constant read from Cargo.

## Acceptance

CI green on `main`; `server.rs` reduced to pure routing; all 197+ tests pass;
new HTTP integration tests exist; any window can boot a local Core with one
command; `docs/DEVELOPER.md` explains the route-module contract that Projects
2, 3, 7, and 8 will follow.

## Hand to the swarm

Leave `docs/DEVELOPER.md` as the canonical merge contract. Tell coder-2 (Kin)
and coder-3 (security) which route module file they own so they never collide.

## Log

- **2026-07-31** — substep 4 done: `server.rs` (~3,800 lines) split into
  `core/src/routes/` (`kin`, `com`, `pic`, `plaza`, `governance`, `sanctuary`,
  `mesh`, `protocol`, `system`); `server.rs` is now a pure routing shell
  (~330 lines) owning `AppState` + router composition. Behavior identical;
  all 197 unit tests green. `core/src/util.rs` gained the shared
  `ApiError`/`ApiResult`/`api_error`/`now_unix`/`unix_now_or`/
  `trusted_device_public_key`/`VERSION` helpers (substep 3 finalized).
- **2026-07-31** — substep 4 HTTP integration tests added: `core/tests/http_health.rs`
  and `core/tests/http_com.rs` boot Core via `macksie_core::start` on a
  `tempfile` state dir + ephemeral loopback port (10 tests, no real state
  touched).
- **2026-07-31** — substep 5 done: `docs/DEVELOPER.md` written; `VERSION`
  constant published from Cargo and reported by `/api/v1/health` and the
  startup banner. CI toolchain hygiene: rustfmt reflow across `core/src` and
  clippy lint fixes (behavior-identical) so `fmt --check` and
  `clippy -- -D warnings` pass under current stable.
- **2026-07-31** — final verification: `cargo test --all-targets` = 207
  passing (197 unit + 10 HTTP integration), fmt clean, clippy clean.
