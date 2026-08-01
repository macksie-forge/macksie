# Project 4 — Android Companion App

**Window:** coder-4 · **Wave:** 1 · **Depends on:** P1 (CI job only)
**Status:** IN PROGRESS (embedded Core scaffolded; UI flows open)

## Mission

A full Android app (`com.macksie.home`) that behaves identically to the Linux
desktop app and Macksie OS: same identity, same Kin grants, same honest sync
state. Embedded Core runs in-process via `core-ffi` (uniffi); the app works
offline and syncs when it can. Optionally selectable as a HOME launcher.

## Where to look

- `android/` — Compose app. Already present: `MainActivity.kt` (launcher +
  HOME intent-filter), `IptvActivity.kt`, `MacksieClient.kt`, `MacksieCoreForegroundService.kt`, `NearbyDiscovery.kt`,
  `uniffi/macksie_core_ffi/...kt` bindings, `jniLibs` .so for arm64-v8a +
  x86_64, `PairingInstrumentedTest.kt`, `androidTest` harness.
- `core-ffi/` — `start_core(base_dir, device_type)` / stop; `build-android.sh`
  rebuilds .so + bindings after any `core/` change.
- API surface: the Core HTTP API on 127.0.0.1:7331 (see
  `docs/DEVELOPER.md` once P1 lands; currently `core/src/server.rs` routes).
- Vision: `docs/MACKSIE_ONE_APP_OS_V1.md` (Companion section, Proof 1).

## File ownership

**Yours:** `android/` entirely. `core-ffi/` only to re-run `build-android.sh`
(no code edits without coder-1's OK).
**Not yours:** `core/` logic, `linux-app/`, `os/`, `web/`.

## The five steps

1. **Embedded Core online.** Wire `start_core` into
   `MacksieCoreForegroundService` (already declared in the manifest, type
   `dataSync`). Home/dashboard screen: identity, devices, Wards grid, honest
   per-person sync state. Fallback: connect to a remote node URL.
2. **Pairing + Kin management.** QR + code pairing to a node; approve/accept
   relationship; list devices; plain-language permission sentences; requests
   awaiting decision; review access / end relationship as distinct actions.
   (Kin API from P2: `/api/v1/kin/relationships...`.)
3. **Portrait albums.** Kin-gated album read; encrypted photo upload/stream
   through Pic + Vault routes; grant receipt; contribute where granted.
4. **Com messaging.** Encrypted chat with offline outbox, delivery status,
   push notifications (POST_NOTIFICATIONS is already declared) for pending
   requests and revocations.
5. **Launcher mode + packaging.** HOME-app configuration screen; capability
   screen ("what this host can do"); `PairingInstrumentedTest.kt` green on an
   emulator; APK built in CI and a signed release build.

## Acceptance

A paired phone can accept a relationship, read the granted album, chat, and
shows "waiting for Scarlett" / "revoked for future access" honestly while
offline. APK installable from the emulator without a remote Core. `assembleDebug`
green in CI.

## Hand to the swarm

P10 will run your APK against the OS node and desktop node. Keep the honest
sync-state labels identical to P2's API contract. Note any Android-specific
protocol gaps (e.g., battery/background limits) in the brief log for P10.
