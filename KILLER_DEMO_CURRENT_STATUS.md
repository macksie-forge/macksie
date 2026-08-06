# Killer Demo — Current Status (Reconciled from Code)

**Date:** 2026-08-06
**HEAD:** `581059c` (main)
**Tests:** 585 passing

---

## P0 Item Reconciliation

| Item | Status | Evidence |
|------|--------|----------|
| P0-1: Mock Bridge game client | **DONE** | `core/src/bin/mock-bridge-client.rs` — loads device keys, signs session request, exercises all 12 Bridge endpoints. Commit `48ab2e1`. |
| P0-2: Real Ed25519 Bridge session handshake | **DONE** | `core/src/bridge.rs` — `BridgeSessionStore` with Ed25519 verification. `core/src/routes/bridge.rs:session_request` verifies device signature. 13 integration tests in `core/tests/http_bridge.rs`. |
| P0-3: Demo identity fixtures | **PARTIAL** | `scripts/setup-demo.sh` boots two Keeps, establishes Kin, uploads photos. **Problem: uses Scarlett identity. Mission requires Maxwell + Trinity/adult visitor only.** |
| P0-4: Kingdom launcher | **DONE** | `linux-app/dist/app.js` Kingdom door launches mock-bridge-client. Commit `8113cde`. |
| P0-5: Chronicle persistence behind Bridge | **DONE** | `core/src/chronicle.rs` (326 lines) — persists to `chronicle.json`, survives reload. Bridge `chronicle/publish` route writes to store with Keep-signed events. Publisher identity comes from authenticated session. 6 unit tests. |
| P0-6: Gallery-worthy Vault filtering | **DONE** | `core/src/files.rs` — `gallery_worthy` field, `save_gallery()`, `list_gallery_worthy()`. Bridge endpoint `vault/gallery`. 6 unit tests. Commit `c7e60a8`. |
| Maxwell City Luanti world | **PARTIAL** | `macksie_city/` has game.conf, launch.sh, 4 modpacks (macksie_core, macksie_city, macksie_media, macksie_portal). 6 location files exist. **Missing: Manor has no actual photo wall or frame placement. Photo frame entity exists but doesn't render dynamic textures. Buildings are schematic, not visually polished.** |
| Python Bridge sidecar | **DONE** | `city-bridge/sidecar.py` — Flask server on :7340. Loads Ed25519 keys, opens signed Bridge session, proxies Lua requests, auto-reopens expired sessions. |
| Browser fallback (Tauri/WebKit) | **DONE** | `linux-app/dist/` servable via `python3 -m http.server`. CSP and path fixes committed. Verified working. |

---

## What Needs Work for the Vertical Slice

### 1. Demo fixtures (P0-3) — must be reworked
- Current `setup-demo.sh` uses Scarlett. Must replace with Trinity or a fictional adult visitor.
- Must seed gallery_worthy photos (current script uploads via `/api/v1/files` without the gallery flag).
- Must be idempotent, deterministic, isolated.
- Must produce at least 3 photos: 2 gallery-worthy + 1 private (proving the filter).

### 2. Chronicle persistence test (P0-5) — needs one more test
- The 5-step drill test is MISSING as a single integration test:
  1. session creation
  2. authenticated Chronicle publication
  3. process/store reopen
  4. event retrieval
  5. unauthorized session denial
- Individual pieces exist (persistence_across_reload test, Bridge tests) but not combined.

### 3. Photo-wall Bridge flow — NEW
- The sidecar proxies `vault/load` and `vault/gallery` but has no specialized photo-wall endpoint.
- The Luanti photo_frame entity doesn't render dynamic textures (logs only).
- Need: sidecar endpoint that returns normalized photo-wall records (file_id, title, creator, date, gallery_worthy).
- Need: contract tests for approved/private/expired/missing-capability/offline scenarios.

### 4. Manor room in Maxwell City — NEW
- `manor.lua` has a desk marker node, not a photo wall.
- No photo frames are placed in the Manor.
- Need: 3 wall-frame locations, 2 populated from Bridge, 1 empty with honest state.
- Need: interaction prompt, photo metadata display, Chronicle event on interaction.

### 5. One-command demo scripts — NEW
- `setup-demo.sh` / `teardown-demo.sh` exist but don't start sidecar or Luanti.
- Need: `scripts/demo/start-killer-slice.sh` and `scripts/demo/stop-killer-slice.sh`.

---

## Architecture for the Slice

```
┌─────────────────┐     ┌─────────────────┐     ┌─────────────────┐
│ Luanti          │     │ Bridge Sidecar   │     │ Macksie Core    │
│ (Maxwell City)  │────▶│ (Flask :7340)    │────▶│ (Keep :7331)    │
│                 │     │ Ed25519 signing   │     │ Bridge sessions │
│ macksie_core    │     │ Session mgmt     │     │ Chronicle store │
│ macksie_media   │     │ Photo-wall API   │     │ Vault/gallery   │
│ macksie_city    │     │ Auto-reconnect   │     │ Identity/Kin    │
└─────────────────┘     └─────────────────┘     └─────────────────┘
                                                         │
┌─────────────────┐                                      │
│ Browser         │──────────────────────────────────────┘
│ (Macksie Home)  │  direct Keep API for dashboard
│ localhost:3000  │
└─────────────────┘
```
