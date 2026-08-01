# Macksie Master Plan v1 — Ten Projects, Ten Coder Windows

**Status:** ratified 2026-07-31
**Goal:** A fully functioning, fully featured Android app, Linux desktop app, and
Macksie OS (Linux ISO) that behave identically and sync through the Macksie
Protocol via Macksie Core.
**Core invariant:** Android app, Linux app, and Linux ISO all embed or connect
to the *same* `macksie-core` library. There is exactly one protocol, one
identity, one honest state. The shells differ; the Core does not.

**Each project also has a self-contained coder-window brief in
`docs/projects/` (01–10).** A new AI session picks up its numbered brief
cold, works only in its owned paths, and logs its status at the bottom of the
brief so the rest of the swarm and Project 10 always know the live state.

## Ground truth (as of 2026-07-31)

- `core/` — Rust, 30 modules, ~19k lines, **197 tests green**, zero unsafe.
  Kin grants/revocations/relationships/outbox implemented. ~62+ routes.
- `android/` — Compose app; embedded Core via `core-ffi` (uniffi) already
  compiled into `jniLibs` (arm64-v8a, x86_64); `MainActivity.kt` already
  registers as a selectable HOME launcher; foreground-service Core exists.
- `linux-app/` — Tauri 2 desktop shell with embedded Core + reuse-of-running-
  service logic; deb + AppImage targets configured.
- `linux/` — standalone CLI client (`macksie-client`) for pairing/messaging.
- `directory/` — Rust rendezvous service (deployable), exists but not yet
  wired end-to-end into federation.
- `web/` + `frontend/` — production vanilla profile sites (maxwell, scarlett,
  macksie-home) + React prototype. `wards-data.js` is the canonical Ward list.
- `dame/` + `tools/dame/` — AI coordinator (Python) + Dame CLI (Rust).
- Infra: megadesk (Fedora 44) runs `macksie-core.service` on 7331/7332.
  Remote `macksie-server` (192.168.1.10, Ubuntu) runs Forgejo, nginx-proxy-
  manager, live profile sites, Tailscale. Two test VMs
  (`macksie-scarlett-test`, `macksie-dick-test`) are currently shut off.
- Git: local `~/macksie` is ahead of `origin` (`maxwell@192.168.1.10:
  git/macksie.git`) by 1 commit, with uncommitted Kin federation work.
- Known gaps: no CI, no auth on local API, no TLS, plaintext keys, config dir
  755, scarlett.macksie.com not public, Forgejo has no outbound mail, no
  continuity ledger in Rust (only a Python `replicator.py` in `dame/`), no
  beacon/discovery beyond UDP mesh, no key recovery/export path.

## How the ten windows work together

Each **coder window** is one long-lived agent session (Codex, Claude, Qwen,
Kwen, Dame's relay, etc.) that owns one project end-to-end. Rules:

1. **File ownership is enforced.** Each project lists exactly which paths it
   may write. Shared files (`core/src/server.rs`, `core/src/lib.rs`) are only
   touched by the window that owns them at each gate.
2. **Waves, not chaos.** Windows launch in the waves below. A window that is
   unblocked works immediately; a blocked window prepares fixtures/docs instead
   of stepping on another window's files.
3. **Tests are the merge contract.** Every project ends with its acceptance
   tests green on `main`. CI (Project 1) enforces this.
4. **Honest state everywhere.** No surface shows "safe"/"synced" unless the
   outbox/delivery-status says so. This is a hard product constraint.
5. **Five promises never bend.** Ownership, Continuity, Least authority,
   Verifiability, Honest state. Storage/access/recovery never collapse.

### Launch waves

```
Wave 1 (start now, parallel):
  P1 Foundation+CI · P2 Kin Works · P4 Android · P5 Linux Desktop ·
  P6 Macksie OS · P9 Directory & Infra
Wave 2 (needs P1's route split + P2's kin surface):
  P3 Security Hardening · P8 Beacon & Mesh
Wave 3 (needs P2 grants + P3 auth):
  P7 Continuity Ledger
Wave 4 (needs everything):
  P10 Full-Stack Interop + Release
```

`server.rs` split (owned by P1) lands before P3 touches routes; until then P2's
kin routes stay in the section P2 owns. All route *registration* after the
split goes through one function per project so windows never edit the same
line range.

---

## Project 1 — Codebase Recovery, CI & Shared Plumbing

**Window:** `coder-1` · **Wave 1** · **Depends on:** nothing
**Owns:** `.github/`, `scripts/ci*`, `core/src/util.rs` (new), `core/src/paths.rs`,
`core/src/server.rs` (route splitting only), `Makefile`/`justfile`, `docs/DEVELOPER.md`
**Must not touch:** `kin.rs` logic, `outbox.rs`, auth behavior, any feature logic.

1. **Commit the in-progress Kin federation work.** Clean history: outbox.rs,
   kin federation routes, delivery status, test fixes. One commit, documented.
2. **CI green on every push/PR.** `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (lib + bin), plus a fast `cargo build --release`. Also lint the Android (Gradle assemble) and Linux app (cargo) as jobs so no window breaks another shell.
3. **Extract shared plumbing.** `now_unix()`, response envelope, health/error
   shapes, `state_dir()` into `core/src/util.rs`. De-duplicate across
   `server.rs`, `kin.rs`, `mesh.rs`, `sync.rs`. No behavior change.
4. **Split `server.rs` (~3,800 lines) into route modules** with unchanged
   behavior: `routes/kin.rs`, `routes/com.rs`, `routes/pic.rs`,
   `routes/plaza.rs`, `routes/governance.rs`, `routes/sanctuary.rs`, etc. Each
   project registers its routes via one call so windows never collide. Add
   HTTP integration tests that boot Core against a `tempfile` state dir.
5. **Definition of Done + developer docs.** Write `docs/DEVELOPER.md` (build,
   test, run, VM scripts, state layout) and the merge checklist every window
   must satisfy before requesting a merge. Publish the version constant.

**Acceptance:** CI green on `main`; `server.rs` reduced to routing; all
existing tests still pass; new HTTP integration tests exist; every other window
can boot a local Core with one command.

---

## Project 2 — Kin Works Milestone

**Window:** `coder-2` · **Wave 1** · **Depends on:** P1 (test harness only)
**Owns:** `core/src/kin.rs`, `core/src/outbox.rs`, kin logic in
`core/src/federation.rs`, kin route section (until P1 split), `core/tests/kin_*.rs`, `scripts/kin-demo.sh`
**Must not touch:** auth/token code, non-kin routes, other Wards.

The 7-step proof, end to end, on real processes:

1. **Relationship lifecycle over federation.** Propose → independent accept →
   decline → end. Both sides verify Ed25519 signatures over length-framed
   proof bytes; state is append-only. Integration test: two real Cores
   (maxwell ↔ scarlett).
2. **Grant + deliver `pic.album.read`.** Maxwell issues a signed grant to
   Scarlett; the outbox delivers it; Scarlett's node persists it and Pic
   authorizes reads. Test proves an unrelated identity is denied
   (`NoMatchingGrant`).
3. **Offline path + honest delivery status.** Queue in outbox while peer is
   offline → mutate local state → peer reconnects → pull pending events →
   `delivery-status` reports `pending` vs `delivered`. UI contract:
   "waiting for Scarlett" is never shown as "synced".
4. **Revocation + epoch.** Maxwell revokes; both nodes refuse future access;
   resource/group encryption advances epoch for future content; UI states that
   previously downloaded plaintext cannot be erased remotely.
5. **Scripted demo + integration suite.** `scripts/kin-demo.sh` drives two
   real Core processes through all 7 steps printing honest state each step.
   Fold every step into `cargo test` so the milestone is provable forever.

**Acceptance:** all 7 Kin steps pass in the scripted demo *and* the test
suite; revocation offline-reconnect convergence proven; honest-state labels
exposed via API for the UI.

---

## Project 3 — Core Security Hardening

**Window:** `coder-3` · **Wave 2** · **Depends on:** P1, P2
**Owns:** `core/src/auth.rs` (new), `core/src/config.rs`, `core/src/main.rs`,
route registration for auth middleware, config/state file layout,
`docs/SECURITY.md`
**Must not touch:** kin semantics, outbox semantics, feature logic.

1. **Local API auth.** Bearer token generated on first run (stored 0600 in
   `core.json`), required for writes on 127.0.0.1:7331, rotatable via CLI.
   Fail closed.
2. **LAN/Tailscale middleware.** Anonymous reads allowed where safe; all
   writes require token or signed device proof. Rate limits, no unauthenticated
   pairing/approve/message/federation writes on 7332.
3. **TLS for node interop.** rustls; self-signed + fingerprint pinning for LAN
   peers, optional real certs for internet peers. Encrypt `keys.json` at rest
   (OS keyring where available, password-protected age elsewhere).
4. **Filesystem + service hardening.** `chmod 700 ~/.config/macksie`, `600` on
   every JSON, remove `core.json.bak-*`, drop `RUST_BACKTRACE=1` from the
   systemd unit, add `ProtectSystem`/`PrivateTmp`/`NoNewPrivileges`.
5. **Audit + tests.** Auth bypass attempts, token rotation, tampered state,
   replay, permission-bucket collapse (storage vs access vs recovery). Write
   `docs/SECURITY.md` threat model. Flag anything unresolved.

**Acceptance:** no unauthenticated write reaches any route on either listener;
`keys.json` unreadable without the passphrase/keyring; audit report lists zero
HIGH findings.

---

## Project 4 — Android Companion App

**Window:** `coder-4` · **Wave 1** · **Depends on:** P1 (CI jobs)
**Owns:** `android/` entirely.
**Must not touch:** `core/`, `core-ffi/` (only re-run `build-android.sh`).

1. **Embedded Core online.** Wire `start_core` (uniffi) into
   `MacksieCoreForegroundService`; app works offline against its own Core;
   fallback to a remote node URL. HOME/dashboard screen with honest sync
   states per person.
2. **Pairing + Kin management.** QR + code pairing to a node, approve/accept
   relationship, list devices, plain-language permission sentences, requests
   awaiting decision, review/end relationship.
3. **Portrait albums.** Kin-gated album read; encrypted photo upload/stream
   through Pic + Vault routes; grant receipt; contribute where granted.
4. **Com messaging.** Encrypted chat with offline outbox, delivery status,
   push notifications for pending requests/revocations.
5. **Launcher mode + packaging.** HOME-app configuration screen, capability
   screen ("what this host can do"), `PairingInstrumentedTest.kt` green on an
   emulator, APK built in CI (gradle assemble) and signed release build.

**Acceptance:** a paired phone can accept a relationship, read the granted
album, chat, and shows `waiting for Scarlett` / `revoked for future access`
honestly while offline; APK installable from the emulator without a remote Core.

---

## Project 5 — Linux Desktop App

**Window:** `coder-5` · **Wave 1** · **Depends on:** P1
**Owns:** `linux-app/` entirely (Tauri 2).
**Must not touch:** `core/` logic; `web/` static sites.

1. **Full Tauri UI.** Manor dashboard (identity, devices, Wards grid) with
   honest sync state; embedded-Core-or-reuse-running-service already scaffolded
   — complete it (navigate to a bundled UI, not a redirect-only window).
2. **Kin management.** Same surfaces as P4: relationships, requests, grants,
   plain-language permission sentences, device trust, review/end.
3. **Portrait + Vault + Com panels.** Offline-first; outbox status;
   album read/contribute; encrypted messaging; file list/download.
4. **Tray + notifications.** Background Core control, incoming request and
   revocation alerts, quit stops embedded Core cleanly.
5. **Packaging + test.** deb + AppImage in CI; auto-update channel; end-to-end
   against a second node (desktop ↔ scarlett VM) proving identical protocol
   behavior to the Android surface.

**Acceptance:** desktop and Android produce byte-identical Kin behavior on the
same tests; deb + AppImage artifacts built; honest-state labels match P2's
API contract.

---

## Project 6 — Macksie OS (Linux ISO)

**Window:** `coder-6` · **Wave 1** · **Depends on:** P1
**Owns:** `os/` (new tree), OS kickstart/scripts, `deploy/` OS bits.
**Must not touch:** core feature logic, Android, desktop app UI.

1. **Minimal hardened image.** Kickstart a slim Fedora base (no GUI bloat):
   kernel hardening, no default user passwords, `macksie-core` RPM/package
   installed, first-boot provisioning wizard (identity create/import + key
   backup). Build a bootable x86-64 ISO + a QEMU/VM image in CI.
2. **Core as the OS service.** Hardened `macksie-core.service`; network setup
   (WiFi/ethernet + Tailscale), firewall opening only 7332; storage layout for
   `~/.config/macksie`.
3. **Launcher session.** A light session boots into the Macksie dashboard
   (web surface served by local Core). Owner provisions identity, device
   pairing, and announces the node over Beacon/mesh (P8).
4. **Update + recovery.** Signed OTA updates with rollback; recovery screen;
   encrypted identity export/import; honest redundancy reporting. Escapes into
   system recovery are explicit.
5. **VM acceptance suite.** Automate boot, first-boot provisioning, pairing,
   message, album sync between the OS node and a desktop node; produce the ISO
   artifact for P10.

**Acceptance:** a clean VM boots straight into Macksie, pairs with a desktop
node, syncs Kin events, survives an update + rollback, and the ISO artifact is
reproducible.

---

## Project 7 — Continuity Ledger

**Window:** `coder-7` · **Wave 3** · **Depends on:** P2 grants, P3 auth
**Owns:** `core/src/continuity.rs` (new), `core/src/replicator.rs` (new Rust —
the existing `replicator.py` is a Python sketch), `core/src/backup.rs`,
`core/src/compress.rs`, `core/tests/continuity_*.rs`, `docs/KIN_CONTINUITY_LEDGER_V1.md` (update)
**Must not touch:** kin authorization semantics, Wards.

1. **Ledger core.** Canonical Event → Resource Manifest → Tombstone →
   Checkpoint over signed append-only events; deterministic conflict rules;
   Merkle root computation; local persistence.
2. **Fragment + replicate.** Compress → encrypt (fresh per-object key) →
   erasure-code → distribute opaque fragments to 2 peers under signed
   `backup.fragment.store` leases; possession proofs without revealing object;
   storage node never receives the file key (prove it in a test).
3. **Three-peer drill.** Replicate → take one peer offline → mutate + delete a
   resource → degrade redundancy → return the peer → prove valid current
   resource repairs and redundancy restores.
4. **No-resurrection + no-rogue-state proofs.** Deleted resource does not
   resurrect; revoked device cannot publish new state; healthy peers converge
   on identical Merkle roots.
5. **Recovery plane.** Simulated guardian threshold (2-of-3) authorizing
   device/root rotation; cooling-off notification; old authorization revoked;
   recovery retrieves only authorized objects.

**Acceptance:** the full 10-step continuity drill (see
`docs/KIN_CONTINUITY_LEDGER_V1.md`) passes as `cargo test` *and* as a scripted
run across 3 real Core processes.

---

## Project 8 — Beacon Discovery & Mesh

**Window:** `coder-8` · **Wave 2** · **Depends on:** P1
**Owns:** `core/src/mesh.rs`, `core/src/beacon.rs` (new), discovery in
`directory/` (rendezvous side), `docs/` beacon section.
**Must not touch:** Kin grants/revocations, outbox, security token logic.

1. **Beacon v1 manifest.** Small signed, expiring capability manifest:
   rotating unlinkable discovery id, public identity hint only if owner
   permits, supported transports, endpoint candidates, expiry + nonce, proof.
   Rate-limited.
2. **Discovery stack.** Already-paired direct address → mDNS/DNS-SD → BLE
   (later) → Wi-Fi Aware (later) → bounded UDP → Directory over internet → QR/
   base32 invitation. Graceful degradation at every rung.
3. **Handshake.** Capability negotiation between nodes on first connect
   (Dame's plan step 2); protocol-version negotiation; endpoint update.
4. **Relay over mesh UDP.** Finish wiring the relay handler into `mesh.rs`
   (envelopes over UDP, not just HTTP); connection recovery; quarantine of
   equivocating peers.
5. **Multi-transport tests.** LAN discovery, Tailscale rendezvous, offline
   reconnect, Beacon rotation privacy check, invitation via QR code.

**Acceptance:** a fresh node is discoverable on the LAN by two independent
methods and pairs without typing an IP; Beacon identity rotates and expires;
mesh relay delivers an envelope while HTTP is down.

---

## Project 9 — Directory, Federation & Public Infrastructure

**Window:** `coder-9` · **Wave 1** · **Depends on:** P1 (only to run locally)
**Owns:** `directory/`, `deploy/`, web deploy scripts, DNS/cert config on
`macksie-server`, Forgejo config.
**Must not touch:** core authorization logic; only consumes Core HTTP API.

1. **Directory rendezvous.** Rust directory service live: signed announcements,
   identity hints + endpoint candidates, no Kin graph, no message content,
   rate-limited, DDoS-tolerant. Deployed via `scripts/deploy-directory.sh`.
2. **Federation hardening.** Relay envelopes (com, kin, beacon) with quotas,
   spam bounds, backoff; delay-tolerant delivery; tests across the three real
   nodes (maxwell / scarlett / dick).
3. **Public surface.** `scarlett.macksie.com` routed through nginx-proxy-manager
   with a real cert; DNS records; Forgejo outbound mail for signup/recovery/
   2FA on `git.macksie.com`.
4. **Deploy matrix + monitoring.** Automate maxwell-profile, scarlett-profile,
   macksie-home, directory deploys; health checks; log access; alert on outage.
5. **Public repo + docs.** Mirror `maxwell/macksie` on `git.macksie.com`;
   license, contribution guide, public project docs; secrets checked out of the
   repo before this window closes.

**Acceptance:** a fresh identity can find and reach another identity through
the Directory without a shared server; scarlett.macksie.com is public with a
valid cert; Forgejo mail works; no secrets remain in the repo.

---

## Project 10 — Full-Stack Interop + Release

**Window:** `coder-10` · **Wave 4** · **Depends on:** everything
**Owns:** `tests/interop/`, `scripts/release-*`, `docs/RELEASE.md`, governance
polish, final packaging.
**Must not touch:** feature code except release/packaging glue.

1. **Interop lab.** Matrix: Macksie OS node + desktop node + Android emulator
   + (when available) a real phone, all on one identity; Kin grants flow in
   every direction.
2. **Acceptance sweep.** The 7 Kin steps and the continuity drill executed
   across all three surfaces; honest-state UI verified on each (Android, Linux
   app, OS dashboard).
3. **Battlefield tests.** Airplane-mode phone; unplugged OS node; revocation
   during offline; reconnect convergence; no resurrection; identical Merkle
   roots after repair.
4. **Release packaging.** ISO + APK + deb + AppImage signed and versioned;
   changelog; charter amendment + governance finalized; UX polish on all
   surfaces; `wards-data.js` canonical Ward count reconciled across sites.
5. **Launch gate.** Security audit sign-off (P3), CI green, secrets checklist,
   backup/restore drill passed, public announcement draft. Hand to Maxwell for
   the public launch.

**Acceptance:** one identity, three surfaces, identical behavior; every
artifact builds reproducibly from `main`; launch gate checklist all green.

---

## Definition of Done (every window)

- Tests green on `main` via CI (P1).
- No `TODO`/`FIXME` left in code you touched unless it has an owner + issue.
- Honest-state labels match the P2 API contract everywhere a UI appears.
- No secrets, no `.env`, no keys, no DB dumps committed.
- File ownership respected; `git log --oneline -- <path>` checked before
  rebuilding anything that looks broken.
- Commit message style matches repo history.

## Non-negotiables (re-read before each window)

- Kin never becomes: public social graph, central identity provider, master
  family key, surveillance DB, blockchain with personal content, PoW/token
  required to communicate, storage botnet, Bitcoin keys derived from identity
  keys, or a promise that revocation erases received plaintext.
- Storage, content access, and recovery are three separate permissions.
- Protected-child status is private account policy, never a public label.
- Troll mode is pseudonymous; owner link never public.
- Compression before encryption; no cross-identity convergent encryption.
