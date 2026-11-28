# Completion pass — 2026-10-25

## Repository state and scope

Main began clean at `5ab09ec`; the separate `grok/verify-h01-h02` worktree was
also clean. This pass follows the current 18-Ward completion program and keeps
Beacon's implementation hold intact. It finishes concrete disconnected work;
it does not certify all Wards or the broader network/payment roadmap as complete.

## Completed implementation

- Public profiles request visibility-filtered Ivy list/detail/stream handlers.
  Private and unattested legacy videos remain owner-only. Streams use no-store
  caching and no longer claim unsupported byte-range behavior.
- Profile credentials and Chronicle data resolve beside the configured identity
  file, supporting both node-package and direct laptop state directories.
- The desktop bundles React Ward screens under `linux-app/dist/ui/`, retaining
  the existing shell, Vault, Kin, and native game library. Build/dev hooks and
  desktop CI generate the assets. Release builds reject missing Ward assets.
- React uses Rust IPC for authenticated CRUD, queries, and binary downloads.
  Bearer tokens stay in Rust. The existing verified Unix-socket transport stays
  the default; TCP remains an explicit development option.
- Melee has a normal desktop entry, ROM-system detection, drag feedback,
  restart/fullscreen controls, and controller/save guidance. Each game runs in
  a fresh sandboxed frame. CDN/WASM permissions apply only to that frame's
  resource response; it has no same-origin access to desktop IPC. Runtime
  failures and object-URL cleanup have regression coverage. Native ROM-library
  integration remains optional and separate. Its symlink scanner now follows
  system/ROM links and launch authorization accepts only exact scanned entries.
- The previously unreferenced Patronage campaign store now participates in
  Core startup and compilation, owner CRUD/status/update/export APIs, LAN
  read-only publication, and a desktop screen. Drafts, paused/closed campaigns,
  and expired campaigns stay off LAN routes. Signatures and restart persistence
  are tested. Campaigns collect no money.
- Ward checks now use `web/shared/wards-data.js` and understand the desktop's
  five-column entries and separate Kingdom apps. Core and Android projections
  match the canonical readiness and purpose descriptions. Display labels remain
  presentation details; the semantic status is checked for parity.

## Validation evidence

- Core library: 461 passed; seven socket-binding tests explicitly excluded
  because the execution environment rejects socket creation. Total: 468 tests.
- New Core privacy and Patronage lifecycle/persistence/tamper tests pass.
- Desktop `cargo check -p macksie --offline` passes; existing Core warnings remain.
- Six desktop tests pass, including API-path validation, transport refusal,
  explicit TCP opt-in, and ROM-library symlinks. Three socket-binding tests
  were explicitly excluded under the same environment restriction.
- Node regression files cover IPC CRUD/query routing, binary-byte preservation,
  IPC error reporting, emulator message validation, initialization, runtime
  callbacks, CDN failure, and blob cleanup. Existing desktop Core-state tests pass.
- Four Python profile privacy/path tests pass without network access.
- Ward parity and Ward data checks pass.
- Frontend production build/lint, packaged GUI playback, Android device behavior,
  and live-node deployment have not been validated in this environment. npm
  installation fails with registry DNS `EAI_AGAIN`; required packages are absent
  from the local offline cache. No live service or deployment was modified.

## Build and remaining acceptance work

From the repository root, with npm registry access:

```sh
npm --prefix frontend ci
npm --prefix frontend test
npm --prefix frontend run build
npm --prefix frontend run build:desktop
npm --prefix frontend run lint
cargo test -p macksie-core
cargo test -p macksie
```

Launch the desktop and verify new Ward navigation, Herald edit/export, Ivy
private/public upload and playback, Patronage publish/pause/close/update/export,
and Melee game start/audio/controller/fullscreen/save export/close. Test profile
privacy against a real Core before upgrading a public node. Build the Android
app to validate its metadata projection.

Broader work remains in `docs/ALL_WARDS_COMPLETION_PLAN.md`: independent-node
proof, Chronicle restore/sync, scoped moderation authority, Forge extension
trust, Faire listings/checkout, payment settlement, and video processing. These
are distinct unfinished projects, not features certified by this pass.
