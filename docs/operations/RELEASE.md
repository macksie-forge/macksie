# Macksie pre-release evidence

Status: **release gate open, public launch closed**  
Evidence date: 2026-08-01

This is the integration record for the current working tree. It is not a
release announcement, deployment authorization, signature, or claim that the
Prime Directive is complete.

## Current artifacts

| Surface | Artifact | SHA-256 | Evidence |
| --- | --- | --- | --- |
| Android | `android/app/build/outputs/apk/debug/app-debug.apk` | Pending current rebuild | Native arm64-v8a/x86_64 Core is current; sandbox socket policy stopped Gradle before APK assembly |
| Linux desktop | `linux-app/target/release/bundle/deb/Macksie_0.0.1_amd64.deb` | `c77c265250f884e38cbe393c8cc90176b4ad0c1e8651148f6ad2be1e9f3b2712` | Current embedded Core, canonical Ward metadata, functional Ward search, and offline-state UI; local deb bundle green |

Build outputs under `target/` and `app/build/` are local evidence, not committed
release assets. A release pipeline must reproduce and sign them from reviewed
source.

## Green gates

- Core: 268 non-socket library tests and 2 CLI parser tests; strict clippy.
- Directory: 24 tests and strict clippy. Core and Directory share a fixed
  signed sibling-list proof vector to prevent wire-format drift.
- Android: both native ABIs checked with warnings denied; FFI tests/clippy;
  the current UI type-checks with the cached Kotlin 2.3.21 and Compose compiler.
  A previous Gradle build is green, but the current APK still requires Gradle
  on a host where its file-lock listener may open a local socket.
- Linux desktop: authenticated local API bridge test, strict clippy, release
  binary, `.deb` package, and two pure partial/offline Core-state regression
  tests. CI runs both Rust and JavaScript desktop checks.
- Frontend: production build and lint; CI now enforces exact 18-Ward count,
  order, names, taglines, and readiness parity across public web, React, and
  Android; Linux shares exact names/taglines, while Core shares protocol
  slug/readiness parity.
- Linux Modules visual evidence now exists at 1440×1000 and 390×844 for the
  honest offline state; composition findings and hashes are recorded in
  `docs/UI_VISUAL_EVIDENCE.md`.
- Macksie OS source: shell syntax; stable owner-only per-install credential;
  valid unique TLS material; systemd units verified as far as the sandbox
  allows.
- Dame boundary clean; unrelated `dame/quips.py` changes preserved.
- Repository diff whitespace check clean; no obvious private-key marker or
  hardcoded passphrase pattern found in scoped source search.

## Gates still open

1. Run the complete readiness sweep on a normal socket-enabled host and retain
   current Beacon v3/TLS evidence.
2. Rebuild the ISO/qcow2 from current source and pass the TLS-aware VM
   acceptance, signed update, rollback, backup, and recovery-rebind drill.
3. Retain the CI-built AppImage; local bundling is stopped only by the blocked
   Tauri AppRun download.
4. Capture and compare 1440×1000 desktop and 390×844 phone screenshots against
   the final non-sensitive concept references. The sandboxed browser crashes
   at forbidden socket setup before rendering.
5. Run Android Keystore instrumentation and a real phone/emulator offline
   cycle.
6. Execute the real Android + desktop + Macksie OS interop matrix: discovery,
   pairing, relationship, grant, encrypted album read, offline queue,
   revocation, reconnect convergence, no resurrection, and matching roots.
7. Complete security review, release signing/versioning, changelog/governance
   review, and explicit Maxwell approval before deployment or announcement.

## Prime Directive

The Prime Directive means the validated public launch described in
`MACKSIE_FINAL_VISION_V1.md`. `scripts/prime-directive.sh` is only a local
readiness sweep. It now says so in its banner and exits with a concise
environmental error when socket creation is prohibited.
