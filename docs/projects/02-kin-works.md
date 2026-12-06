# Project 2 — Kin Works Milestone

**Window:** coder-2 · **Wave:** 1 · **Depends on:** P1 (test harness only)
**Status:** IN PROGRESS (outbox + federation delivery + delivery-status committed; end-to-end steps 1–5 open)

## Mission

Prove the seven-step "Kin Works" slice against **real Core processes**, not
just unit tests: relationship accept → album grant → offline sync/reconnect →
unrelated identity rejected → revocation → both nodes agree → honest state UI
contract. When this lands, the protocol is real.

## Where to look

- `docs/KIN_APP_V1.md` (product + milestone), `docs/KIN_ARCHITECTURE.md`,
  `docs/KIN_PROTOCOL_V1.md` sections, `core/src/kin.rs`, `core/src/outbox.rs`,
  `core/src/federation.rs` (Kin delivery), Kin routes in
  `core/src/server.rs` (until P1 split lands).
- Already committed before you start: `outbox.rs` (persistent queue with
  `pending`/`delivered` status), federation delivery for proposals/responses/
  endings, `/api/v1/federation/kin/{proposals,responses,endings,pull}`,
  `/api/v1/kin/delivery-status`.

## File ownership

**Yours:** `core/src/kin.rs`, `core/src/outbox.rs`, Kin logic in
`core/src/federation.rs`, the Kin route section (move it into
`core/src/routes/kin.rs` when P1's split lands), `core/tests/kin_*.rs`,
`scripts/kin-demo.sh`, any `docs/` updates on Kin state.
**Not yours:** auth/token code, non-Kin routes, Wards, `directory/`.

## The five steps

1. **Relationship lifecycle over federation.** Propose → independent accept →
   decline → end between two real Cores (maxwell ↔ scarlett). Both sides
   verify Ed25519 over length-framed proof bytes. Append-only state.
   Integration test: two processes, `tempfile` state dirs.
2. **Grant + deliver `pic.album.read`.** Maxwell issues a signed grant to
   Scarlett; outbox delivers it; Scarlett's Core persists it and Pic
   authorizes album reads. Prove an unrelated identity is denied
   (`Decision::Denied`). Endpoint: `/api/v1/pic/albums/...` behind Kin.
3. **Offline path + honest delivery status.** Queue while peer offline →
   mutate local state → peer reconnects → pull pending events →
   `delivery-status` reports `pending` vs `delivered`. The outbox already
   does this — wire the demo and the HTTP test to prove it.
4. **Revocation + epoch.** Revoke; both nodes refuse future access; advance
   resource/group key epoch for future content; UI contract states prior
   downloads cannot be erased remotely. Endpoint:
   `/api/v1/kin/grants/{id}/revoke` + revocation delivery.
5. **Scripted demo + integration suite.** `scripts/kin-demo.sh` drives two
   real Cores through all 7 steps, printing honest state each step. Fold
   every step into `cargo test` (`core/tests/kin_works.rs`).

## Acceptance

All 7 Kin steps pass in the scripted demo **and** the test suite. A revocation
issued while the peer is offline converges on reconnect. Honest-state labels
are exposed via API (`delivery-status`) so P4/P5/P6 UIs can render
"waiting for Scarlett" vs "synced to 2 trusted devices."

## Hand to the swarm

P3 needs your route surface to secure. P7 needs your grant semantics for
`backup.fragment.store`/`backup.restore.assist`. P10 will run your demo across
all three surfaces. Publish the exact JSON shapes you use in
`docs/DEVELOPER.md`.
