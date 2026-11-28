# Project 5 — Linux Desktop App

**Window:** coder-5 · **Wave:** 1 · **Depends on:** P1
**Status:** IN PROGRESS — functional shell and `.deb` proven; runtime interop remains

## Mission

A Tauri 2 desktop app (`linux-app/`) that embeds `macksie-core` and behaves
identically to the Android app and Macksie OS. It reuses a running
`macksie-core.service` when present, else starts its own embedded Core. Ships
as deb + AppImage.

## Where to look

- `linux-app/` — Tauri 2 shell, authenticated localhost bridge, embedded-Core
  reuse, tray/notifications, exact 18-Ward personal-computing home, Home/Modules/Macksie/
  Messages/Profile destinations, and deb/AppImage targets.
- `frontend/` — React Ward screens. `npm --prefix frontend run build:desktop`
  bundles them into `linux-app/dist/ui/`; the established desktop shell routes
  implemented Ward entries to `/ui/index.html#/<ward>`. The regular web build
  still produces `frontend/dist/`. Tauri build/dev hooks run the desktop build;
  install frontend dependencies first.
- API surface: Rust `core_request` and `core_binary_request` commands. Both
  prefer the verified owner-only Unix socket and keep bearer tokens outside
  JavaScript. PUT/DELETE, encoded IDs, query parameters, and binary media are
  supported. TCP remains explicit development opt-in only.
- Vision: `docs/MACKSIE_ONE_APP_OS_V1.md` (modern desktop section).

## File ownership

**Yours:** `linux-app/` entirely. Reuse `frontend/` only by copying UI code
in (never edit `frontend/` if coder-9 owns it — check the brief log).
**Not yours:** `core/` logic, `android/`, `os/`, `web/` static sites.

## The five steps

1. **Full Tauri UI.** Manor is the desktop home and launcher: identity,
   devices, Wards grid, personal apps, and honest sync state per person.
   Replace the bare `dist/index.html` with a real UI
   (navigate to a bundled SPA, not a redirect-only window).
2. **Kin management.** Relationships, requests, grants with plain-language
   permission sentences, device trust list, review/end relationship — same
   surfaces as P4, same API contract.
3. **Portrait + Vault + Com panels.** Offline-first; outbox status; album
   read/contribute; encrypted messaging; file list/download.
4. **Tray + notifications.** Background Core control, incoming-request and
   revocation alerts, quit stops the embedded Core cleanly (already wired).
5. **Packaging + test.** deb + AppImage in CI; auto-update channel; an
   end-to-end test against a second node (desktop ↔ scarlett VM) proving
   protocol behavior identical to the Android surface.

## Acceptance

deb + AppImage artifacts build in CI. Desktop and Android produce identical
Kin behavior on the same acceptance steps. Honest-state labels match P2's
contract. A second node (VM) syncs with the desktop app with no config
beyond pairing.

## Hand to the swarm

P10 uses your deb/AppImage against the OS node and Android. Note any desktop-
specific integration gaps in the brief log.

## Current evidence — 2026-08-01

- Desktop tests and strict clippy pass.
- The webview never receives the local bearer token; a Tauri command validates
  literal `/api/v1/*` paths and attaches owner-only local credentials.
- Embedded startup provisions Linux Secret Service protection before creating
  device keys and refuses an unprotected identity key.
- The bundled shell exposes all 18 canonical Wards and the permanent five
  destinations with desktop rail and phone dock reflow.
- A current `.deb` built locally. AppImage reached its final bundling step but
  this sandbox cannot resolve Tauri's standard AppRun download; CI now builds
  and uploads both formats on a networked runner.
- Still required: retained CI AppImage evidence, 1440×1000 and 390×844 visual
  comparison screenshots, and the desktop↔second-node runtime drill.
