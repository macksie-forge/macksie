# Ten-Step Plan — The Protocol on Three Surfaces, All Interoperating

*Handoff to Claude, from Maxwell, 2026-07-31. This is the plan the ten
instances must satisfy: Android APK, Linux desktop app, and Linux ISO —
each one runs a full Macksie node, and ten of them running at once all
work together.*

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

## Step 1 — Core Foundation (P1) · **COMPLETE, NOT YET COMMITTED**

**Status now:** All substeps are done and verified *in the working tree*,
but the work is **uncommitted** — 44 files modified/untracked on `main`.
This is the trunk every other window builds on, so the first action is
to commit it cleanly.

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

**Do first:**
- Commit P1 in a small set of focused commits (util → route split → tests →
  docs → rustfmt/clippy hygiene). Push to `main`.
- Confirm CI green end-to-end including the Android job.

**Hands off:** everything else.

---

## Step 2 — Kin Works (P2) · **IN PROGRESS — the current fight**

**Status now:** `outbox.rs` (persistent queue, `pending`/`delivered`) and
Kin delivery over federation are committed. End-to-end steps 1–5 are open.

**Remaining work (from `docs/projects/02-kin-works.md`):**
1. Relationship lifecycle over federation (propose → independent accept →
   decline → end) between two real Cores, Ed25519-verified, append-only.
   Integration test: two processes, `tempfile` state dirs.
2. Grant + deliver `pic.album.read`; Pic authorizes; unrelated identity
   denied (`Decision::Denied`).
3. Offline path + honest delivery status (queue while offline → mutate →
   reconnect → pull → `delivery-status` reports pending vs delivered).
4. Revocation + key epoch; both nodes refuse future access; UI contract
   states prior downloads can't be erased remotely.
5. `scripts/kin-demo.sh` drives two real Cores through all 7 steps,
   printing honest state each step; fold every step into
   `core/tests/kin_works.rs`.

**Acceptance:** all 7 Kin steps pass in the demo *and* the suite; a
revocation issued while the peer is offline converges on reconnect;
honest-state labels exposed via `/api/v1/kin/delivery-status` for the UIs.

---

## Step 3 — Android Companion App (P4) · **SCAFFOLDED**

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

## Step 4 — Linux Desktop App (P5) · **SCAFFOLDED**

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

## Step 5 — Macksie OS / Linux ISO (P6) · **TREE EXISTS**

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

## Step 6 — Directory, Federation & Public Infra (P9)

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

## Step 7 — Core Security Hardening (P3) · **PENDING**

**Known gaps to close** (from the 2026-07-30 review): no auth on
127.0.0.1:7331; LAN router exposes unauthenticated writes; no TLS;
plaintext `keys.json`; config dir 755; `core.json.bak-*` at 644;
`RUST_BACKTRACE=1` in the service.

**Five steps:** local bearer token (0600, rotatable) → LAN/Tailscale write
middleware + rate limits → TLS (rustls, fingerprint pinning) + encrypted
`keys.json` (OS keyring / `age`) → filesystem + systemd hardening
(`ProtectSystem`/`PrivateTmp`/`NoNewPrivileges`) → audit + tests
(bypass, rotation, tamper, replay; storage vs access vs recovery never
collapse). Zero HIGH findings at the end.

---

## Step 8 — Beacon Discovery & Mesh (P8) · **PENDING**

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

## Step 9 — Continuity Ledger (P7) · **PENDING** (depends on 2 + 3)

Per-person signed append-only ledger, encrypted fragmented replication,
Merkle-root verification, tombstones that never resurrect, 2-of-3 guardian
recovery. Spec: `docs/KIN_CONTINUITY_LEDGER_V1.md`.

**Five steps:** ledger core (Event/Manifest/Tombstone/Checkpoint, Merkle
roots) → fragment + replicate (fresh per-object keys; **test that a
storage node never receives the file key** — storage/access/recovery stay
three separate permissions) → three-peer drill (offline → mutate → restore
→ prove repair, identical roots) → no-resurrection + no-rogue-state →
recovery plane (2-of-3 guardian threshold, rotation, cooling-off).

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
