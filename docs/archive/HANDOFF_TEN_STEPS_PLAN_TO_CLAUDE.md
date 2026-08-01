# Ten-Step Plan — The Protocol on Three Surfaces, All Interoperating

*Handoff to Claude, from Maxwell, 2026-07-31. This is the plan the ten
instances must satisfy: Android APK, Linux desktop app, and Linux ISO —
each one runs a full Macksie node, and ten of them running at once all
work together.*

## State right now (working tree reviewed 2026-08-01)

**Last retained normal-host evidence:** `scripts/prime-directive.sh` with
3 real Cores + Directory reported **26 passed, 0 failed, 0 gaps, 2 skipped.**
The current working tree replaces the mesh skip with Beacon v3 reusable
discovery sockets and signed per-node relay ports. Its updated sweep must run
on a normal network-enabled host before claiming newer totals.

- The historical two skips were mesh and cross-surface runtime. Mesh now has
  an implemented test path; cross-surface runtime still needs a real APK and
  ISO to build and run (P4/P5/P6).

**What is established since the ten-step plan was written:**
- P1 core foundation (route split, util, HTTP tests) — committed.
- P2 Kin works: relationships, grants, revocation, offline delivery with
  honest `pending`/`delivered`, `/api/v1/kin/revocations` — committed.
- P7 continuity ledger: `core/src/continuity.rs` + `core/src/replicator.rs`
  + 10-step three-peer drill (`cargo test`, `macksie-continuity-demo`,
  and wired into sweep criterion 5) — committed as dd21fc2.
- More than 250 runnable Core logic tests pass. Zero unsafe code.

**The next normal-host run should execute `scripts/prime-directive.sh` and
retain the Beacon v3 evidence, then continue the cross-surface matrix in
Steps 3–10.** Docs that must be read before touching code: the Key Docs
table in `/home/maxwell/AGENTS.md`, `docs/MACKSIE_CONTEXT.md`,
`docs/KIN_CONTINUITY_LEDGER_V1.md`.

---

## The goal, in one sentence

One protocol (`Kin`, per `docs/MACKSIE_PROTOCOL_V1.md`) implemented as a
portable Rust core that is embedded identically into an Android APK, a
Linux desktop app, and a Linux OS image — so that ten independent nodes
(pair, trust, grant, sync, revoke, and recover) with no central server
and no typed IP addresses.

## Acceptance test for "ten instances work together"

Bring up ten nodes across all three surfaces (APK, desktop app, OS node),
one identity family. Prove:

1. Every node discovers every other node on the LAN with zero manual IP
   entry (Beacon/mesh, P8) and via the Directory on the internet (P9).
2. Any two nodes can establish an independent relationship (propose →
   accept → verify Ed25519), and an unrelated identity is rejected.
3. Grants flow node→node (album read, etc.), survive a peer going offline
   mid-delivery, and reconverge on reconnect with honest `pending` vs
   `delivered` status.
4. Revocation issued from any node is refused by every node going forward,
   and the UI never claims a downloaded copy can be erased remotely.
5. The continuity drill (P7) runs across three of the ten: fragment →
   replicate → take one offline → mutate → restore → prove repair, no
   resurrection, identical Merkle roots.
6. One identity, three surfaces, identical behavior — no surface needs
   anything the other nine don't.

---

## Step 1 — Core Foundation (P1) · **COMPLETE**

**Status now:** The foundation is complete. The larger current milestone is
still an intentionally uncommitted working tree awaiting review; do not commit,
push, deploy, or announce it without Maxwell's explicit approval.

**What's done (verified locally, `cargo test --all-targets` = 207 passing):**
- `server.rs` (~3,800 lines) split into `core/src/routes/` (`kin`, `com`,
  `pic`, `plaza`, `governance`, `sanctuary`, `mesh`, `protocol`, `system`);
  `server.rs` is now a pure routing shell (~330 lines).
- Shared plumbing in `core/src/util.rs`: `ApiError`/`ApiResult`/
  `api_error`/`now_unix`/`unix_now_or`/`trusted_device_public_key`/`VERSION`.
- HTTP integration tests: `core/tests/http_health.rs`, `core/tests/http_com.rs`
  (boot real Core on a `tempfile` state dir + ephemeral port).
- `docs/DEVELOPER.md` (build/test/run, route-module contract); `VERSION`
  reported by `/api/v1/health` and the startup banner.
- CI workflow exists (fmt, clippy, test, release, FFI, Linux CLI, Android
  `assembleDebug`). Pending: confirm the Android job actually runs.

**Before release:** review and divide the working tree into coherent commits,
then confirm CI end-to-end, including Android and Linux packaging. Those are
release actions and require Maxwell's approval.

**Hands off:** everything else.

---

## Step 2 — Kin Works (P2) · **COMPLETE · COMMITTED**

**Status now:** all 7 Kin steps work across real Cores and are verified by
`scripts/prime-directive.sh` criteria 2–4: propose → independent accept →
Active on both nodes; grants flow and survive an offline peer; stranger
rejected (HTTP 409, no grant recorded); offline revocation converges on
reconnect; grant rows are kept append-only (no remote-erasure overclaim);
`/api/v1/kin/revocations` lists future-access denials. Kin integration
tests live in `core/src/routes/kin.rs` (31 tests) and the sweep criteria.

---

## Step 3 — Android Companion App (P4) · **LOCAL BUILD WORKING**

Embedded Core via `core-ffi` (uniffi) runs in-process in
`MacksieCoreForegroundService`; app works offline, syncs when it can.

**Five steps:** embedded Core online (dashboard: identity/devices/Wards/
honest sync) → pairing + Kin management (QR/code, approve/accept, plain-
language permission sentences) → Portrait albums (Kin-gated read, encrypted
photo upload/stream) → Com messaging (encrypted chat, offline outbox,
delivery status, notifications) → launcher mode + packaging
(`PairingInstrumentedTest.kt` green, APK in CI, signed release).

**Acceptance:** a paired phone accepts a relationship, reads the granted
album, chats, and shows "waiting for Scarlett" / "revoked for future
access" honestly while offline — with no remote Core.

---

## Step 4 — Linux Desktop App (P5) · **LOCAL DEB WORKING**

Tauri 2 app embedding `macksie-core`; reuses a running
`macksie-core.service` when present, else starts its own embedded Core.
Ships as deb + AppImage.

**Five steps:** full Tauri UI (Manor dashboard, honest sync state) → Kin
management (same surfaces + API contract as P4) → Portrait/Vault/Com
panels (offline-first, outbox status) → tray + notifications (quit stops
embedded Core cleanly — already wired) → packaging + end-to-end test vs a
second node (desktop ↔ scarlett VM).

**Acceptance:** deb + AppImage build in CI; desktop and Android produce
identical Kin behavior; a second node syncs with no config beyond pairing.

---

## Step 5 — Macksie OS / Linux ISO (P6) · **HARDENED TREE; VM GATE OPEN**

Slim hardened Fedora that boots into the Macksie dashboard and runs
`macksie-core` as the always-on system service. Reproducible x86-64 ISO +
QEMU image.

**Five steps:** minimal hardened image + first-boot wizard (identity create/
import, key backup) → Core as the OS service (adopt P3's hardened unit,
firewall opens only 7332) → launcher session (owner provisions identity,
pairs a device, announces over Beacon) → update + recovery (signed OTA,
rollback, encrypted identity export/import, honest redundancy) → VM
acceptance suite (boot → provision → pair → message → album sync).

**Acceptance:** a clean VM boots straight into Macksie, pairs with a
desktop node, syncs Kin events, survives update + rollback; protocol-level
indistinguishable from any other Core node.

---

## Step 6 — Directory, Federation & Public Infra (P9) · **LOCAL LOGIC VALIDATED**

`directory/` Rust rendezvous service exists but isn't wired end-to-end.
Remote `macksie-server` (192.168.1.10) already runs nginx-proxy-manager,
Forgejo, Tailscale; test VMs `macksie-scarlett-test` / `macksie-dick-test`
(libvirt) exist but are off.

**Five steps:** live Directory rendezvous (signed announcements, no Kin
graph, rate-limited, DDoS-tolerant) → federation hardening (relay com/kin/
beacon with quotas + backoff, integration across maxwell/scarlett/dick VMs)
→ public surface (scarlett.macksie.com with real cert, Forgejo mail) →
deploy matrix + monitoring → public repo + docs, no secrets.

---

## Step 7 — Core Security Hardening (P3) · **IMPLEMENTED; REVIEW OPEN**

**Implemented in the current tree:** local bearer authentication and rotation,
LAN authentication and rate limits, TLS and certificate pinning, encrypted key
envelope v3 with platform secret providers, filesystem permission repair, and
hardened service units. Independent security review and normal-host
bypass/replay validation remain release gates.

**Five steps:** local bearer token (0600, rotatable) → LAN/Tailscale write
middleware + rate limits → TLS (rustls, fingerprint pinning) + encrypted
`keys.json` (OS keyring / `age`) → filesystem + systemd hardening
(`ProtectSystem`/`PrivateTmp`/`NoNewPrivileges`) → audit + tests
(bypass, rotation, tamper, replay; storage vs access vs recovery never
collapse). Zero HIGH findings at the end.

---

## Step 8 — Beacon Discovery & Mesh (P8) · **IMPLEMENTED; NORMAL-HOST PROOF OPEN**

`core/src/mesh.rs` (721 lines; signed UDP broadcast discovery) works.
Envelopes must also flow over UDP when HTTP is down.

**Five steps:** Beacon v1 manifest (signed, expiring, rotating unlinkable
id — ~70% sketched in `protocol.rs`) → discovery stack (paired-address →
mDNS/DNS-SD → bounded UDP → Directory → QR) → handshake (capability +
protocol-version negotiation — "Dame's plan step 2," never finished) →
relay over mesh UDP → multi-transport tests.

**Acceptance:** a fresh node is discoverable by two independent methods and
pairs without typing an IP; envelopes deliver over the mesh while HTTP is
down; P3's auth never breaks discovery.

---

## Step 9 — Continuity Ledger (P7) · **COMPLETE · COMMITTED (dd21fc2)**

Per-person signed append-only ledger, encrypted fragmented replication,
Merkle-root verification, tombstones that never resurrect, 2-of-3 guardian
recovery. Spec: `docs/KIN_CONTINUITY_LEDGER_V1.md`.

**Done (first-prototype deterministic simulator):**
1. Ledger core in `core/src/continuity.rs` — signed `Event`/`ResourceManifest`/
   `Tombstone`/`Checkpoint`; IDs derived from own proof bytes; Ed25519 bound
   signatures; order-independent BLAKE3 Merkle roots; deterministic conflict
   rules (retained offline edits, head by sequence/ID, tombstone beats new
   events, idempotent replay, revoke-as-signed-event).
2. Fragment + replicate in `core/src/replicator.rs` — `rle-v1` compress →
   AES-256-GCM fresh per-object key → XOR 2-of-3 erasure → opaque fragments.
   Storage peers hold manifests + BLAKE3 commitments only, never the key
   (tested); storage/access/recovery stay separate.
3. Three-peer drill: `three_peer_drill()` — all 10 spec steps pass as
   `cargo test`, `core/src/bin/macksie-continuity-demo.rs`, and sweep
   criterion 5.
4. No-resurrection + no-rogue-state proven in the drill (deleted resource
   rejects new signed events; revoked device rejected on all peers).

**Remaining (productionization, deliberately deferred):** real erasure
coding beyond 2-of-3 XOR, real compression codecs, key wrapping to
content-access grants, disk persistence of the ledger, guardian threshold
recovery plane (2-of-3 rotation, cooling-off), and the HTTP surface for
3 real Core processes to exchange records.

---

## Step 10 — Full-Stack Interop + Release (P10) · **PENDING**

The integration window. Runs the whole thing as ONE protocol, then
packages and launches.

**Five steps:** interop lab (OS node + desktop + Android emulator/phone on
one identity; Kin grants flow every direction) → acceptance sweep (the 7
Kin steps + continuity drill on all three surfaces) → battlefield tests
(airplane-mode phone, unplugged OS node, revocation during offline,
reconnect convergence, no resurrection, identical Merkle roots) → release
packaging (signed ISO + APK + deb + AppImage, changelog, Ward count
reconciled — `wards-data.js` canonical) → launch gate (P3 audit sign-off,
CI green, secrets checklist, backup/restore drill, announcement draft).

---

## Dependencies & ordering

- **Wave 1 (parallel):** P1 (commit first!), P2, P4, P5, P6, P9.
- **Wave 2:** P3 (needs P1 + P2 surface), P8 (needs P1).
- **Wave 3:** P7 (needs P2 grants + P3 key handling).
- **Wave 4:** P10 (needs 1–9).

## What I want from you (Claude)

1. Sanity-check the ordering — especially whether P1 should be committed
   and CI-confirmed before anything else, and whether P3 (security) should
   pull earlier than wave 2 given the unauthenticated write routes on 7332.
2. The Kin 7-step proof is the keystone (P2). Is the route split in
   `core/src/routes/` + the two-process integration-test pattern the right
   test harness for it, or is there a better shape?
3. Ten instances all working together — is anything in this plan missing
   that ten real nodes would need (key rotation, clock skew, duplicate
   detection, NAT traversal beyond LAN)? Flag the gaps you'd refuse to
   ship without.
4. Where you'd spend effort first if you were running this swarm.
