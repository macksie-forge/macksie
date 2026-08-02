# Macksie Project — Engineering Briefing for ChatGPT

**Prepared by:** Qwen (coordinating AI) on 2026-08-01
**For:** ChatGPT, to review the codebase and produce a finish-line engineering plan
**Repo root:** `/home/maxwell/macksie`
**Creator:** Maxwell McPherson (maxwell@macksie.com, maxwell.macksie.com)

---

## 1. The Vision (one paragraph)

Macksie is a **personal internet backbone**: one desktop application that is
identity, communication, files, photos, music, payments, backups, AI, and
devices — user-owned, local-first, self-hostable, open source. It is a
~20-year vision Maxwell has been building toward. The tagline:
*"No overlords. Small Crowns. Free people. Open code."*

Macksie is **NOT** an operating system today. It is a desktop application
(built with Tauri on a Rust Core) that **functions** as an OS — fullscreen,
frameless, you live inside it. Becoming an actual OS (the Linux ISO project
under `os/`) is the long-term goal, not the current state. This is a load-
bearing distinction the AI swarm has gotten wrong before; please preserve it.

The first real network is a father-daughter pair:
`maxwell.macksie.com` and `scarlett.macksie.com`. Scarlett's identity is
a **protected child identity** — that status is private account policy,
never a public label.

---

## 2. High-Level Architecture

### Three separate projects (do not conflate)

| Project      | Location            | Status                |
|--------------|---------------------|-----------------------|
| Macksie App  | `macksie/` (repo)   | Active development    |
| Dame         | `~/dame/`, `macksie/dame/` | Separate AI product, NOT a Ward |
| Macksie OS   | `macksie/os/`       | Future Linux ISO      |

**Dame** is Maxwell's private personal AI. She is OUTSIDE Macksie Core,
Kin, the Ward system, protocol governance, security coordination, and
protocol task assignment. Her private state must not enter Macksie or Kin.
Treat her codebase as a separate product that may one day integrate.

### The Core (nicknamed "the Keep")

- **Location:** `macksie/core/` (~12,700 lines Rust, 25+ modules)
- **Binary:** `~/.local/bin/macksie-core` (built via `cargo build --release`)
- **Service:** `macksie-core.service` (user systemd)
- **Ports:**
  - `127.0.0.1:7331` — local API (bearer-token auth)
  - `0.0.0.0:7332` — LAN listener (TLS, Ed25519-signed federation/pairing)
  - `100.69.126.85:7332` — public via Tailscale
- **Config:** `~/.config/macksie/core.json`
- **State dir:** `~/.config/macksie/` (0700, all JSON files 0600)
  - `identity.json`, `keys.json`, `device.json`, `core.json`
  - `trusted_devices.json`, `messages.json`, `vault_index.json`
  - `kin/` (grants + revocations ledger)
  - `vault_files/` (user file bytes, 0700)
  - `tls/` (cert.pem, key.pem, 0700)

### Identity-neutral architecture (current refactor direction)

Core is being separated from Maxwell's identity. Core will become a neutral
protocol engine — it doesn't know who anyone is, it just enforces Kin,
routes messages, handles grants/revocations, manages the mesh.

Maxwell's identity (keys, profile, data) will move to a VM on megadesk
running a regular Macksie node. The current codebase still has identity
baked into Core (`identity.json`, `keys.json`, `device.json` sit next to
`core.json`). The architectural plan is documented but not yet executed.

### Surfaces (frontends)

| Surface       | Location             | Embeds             |
|---------------|----------------------|--------------------|
| Web frontend  | `web/`               | HTTP against Core  |
| Linux desktop | `linux-app/` (Tauri) | `macksie-core`     |
| Android app   | `android/`           | `core-ffi` (uniffi)|
| OS image      | `os/`                | TBD                |

### The 18 Wards (medieval-themed feature modules)

Canonical list lives in `web/maxwell-profile/site/assets/wards-data.js`
(authoritative over any prose). Each Ward is a feature module:

| Ward        | Purpose                                    | Status              |
|-------------|--------------------------------------------|---------------------|
| Manor       | Digital home, profile, front door          | LIVE                |
| Plaza       | Public forum, topics, posts, comments      | LIVE                |
| Herald      | Calls, messages, video, meetings           | IN DEVELOPMENT      |
| Portrait    | Photos, albums, gallery                    | IN DEVELOPMENT      |
| Court       | Governance: ballots, charters, appeals     | IN DEVELOPMENT      |
| Vault       | Personal file cloud, synced across devices | IN DEVELOPMENT      |
| Sanctuary   | Backup and continuity                      | IN DEVELOPMENT      |
| Beacon      | Offline/emergency communication            | IN DEVELOPMENT      |
| Harp        | Music, podcasts, radio                     | IN DEVELOPMENT      |
| Ivy         | Short video (30s)                          | COMING SOON         |
| Treasury    | Lightning payments                         | COMING SOON         |
| Patronage   | Crowdfunding, bounties                     | COMING SOON         |
| Faire       | Marketplace, auctions (Lightning-first)    | COMING SOON         |
| Guild       | Plugin/extension system                    | IN DEVELOPMENT      |
| Melee       | Gaming, emulation, arcade                  | IN DEVELOPMENT      |
| Sentinel    | Home cameras                               | IN DEVELOPMENT      |
| Chronicle   | News aggregation                           | IN DEVELOPMENT      |
| Forge       | Self-hosted git (one repo per identity)    | INTEGRATION WIP     |

---

## 3. The Kin Protocol (authorization fabric)

Kin is **the** Macksie protocol — trust, continuity, replication, and
authorization. It is not a feature; it is shared infrastructure.

### Core primitives

- **Grants** and **Revocations**, both signed events (Ed25519)
- A Grant authorizes a specific **Capability** from one identity to another,
  scoped to a relationship, device, resource, and optional time window
- Unknown capabilities fail closed. Protocol v1 has no delegation, no
  wildcard.

### Capability registry (9 v1 capabilities, in `core/src/kin.rs:28-38`)

```
com.message.send
com.message.receive
presence.read
pic.album.read
pic.album.contribute
files.resource.read
backup.fragment.store
backup.restore.assist
recovery.guardian.participate
```

### The Five Promises

1. **Ownership:** You control keys, data, relationships, exit path.
2. **Continuity:** Works on one device, repairs from redundancy, survives
   disconnection.
3. **Least authority:** Trust is narrow; every action has a specific
   capability and device scope.
4. **Verifiability:** Peers verify signatures, hashes, and causal
   references locally.
5. **Honest state:** Reports known information clearly; does not pretend
   offline status is synced.

### Hard constraints (never violate)

Kin never becomes: public social graph, central identity provider, master
family key, surveillance/reputation DB, one-process monolith, blockchain
with personal content, PoW/token required to communicate, storage botnet,
Bitcoin keys derived from identity keys, or a promise that revocation
erases received plaintext.

Storage / content access / recovery are THREE SEPARATE PERMISSIONS. A
backup-storage node never gets file keys.

### Continuity ledger (P7, complete 2026-07-31)

`core/src/continuity.rs` — events, tombstones, checkpoints, Merkle roots.
The continuity ledger records every state mutation so nodes can prove
agreement, detect resurrection, and repair from redundancy.

### Replicator (P7, complete)

`core/src/replicator.rs` — compress → AES-256-GCM → XOR 2-of-3 erasure →
opaque fragments. Storage peers hold fragments only, never object keys.

---

## 4. Tech Stack

| Component      | Tech                                           |
|----------------|------------------------------------------------|
| Core           | Rust, axum (HTTP), tokio, ed25519-dalek, aes-gcm, serde, tempfile, reqwest |
| Test framework | Rust lib + integration (`core/tests/http_*.rs`) |
| Desktop app    | Tauri (Rust + WebKit webview), vanilla JS/CSS  |
| Web frontend   | Vanilla JS profile sites (production), React prototype (early) |
| Android        | Kotlin + `core-ffi` via uniffi                 |
| Directory      | Separate Rust binary (`directory/`)            |
| Mesh           | UDP broadcast Beacon v3, per-peer TCP sync     |

### Build / Test / Run

```bash
cd ~/macksie/core
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings   # zero warnings today
cargo test --all-targets                     # 329 tests, all green
cargo build --release
```

### Prime directive sweep (the gold standard)

```bash
scripts/prime-directive.sh 10
```
Brings up 10 real Cores + a Directory on one machine and drives them
through 27 acceptance criteria. As of 2026-08-01 HEAD `d779dd3`:
**27 passed, 0 failed, 0 gaps, 1 skipped**. The skip is cross-surface
runtime interop (needs a real APK and booted ISO/VM).

---

## 5. What Exists Today (current state)

### Working

- Full Rust Core with 69 HTTP routes across local and LAN listeners
- Kin protocol: grants, revocations, signed events, capability registry
- Continuity ledger + replicator (10-step drill passes standalone)
- Bearer-token auth on local API (new: 10-fail/60s rate-limit, 429+Retry-After)
- Ed25519-signed federation and pairing on LAN listener
- 10-node mesh over loopback broadcast (configurable `mesh_announce_address/port`)
- Filesystem perms: state dir 0700, all files 0600, all sensitive writers
  route through `paths::write_private_file`
- 329 unit/integration tests, zero unsafe code, zero TODOs, zero clippy warnings
- `scripts/prime-directive.sh` — 27/27 PASS

### Partial

- Linux desktop app (Tauri) has fullscreen shell, dock, ward launcher,
  sidebar, global search, custom scrollbars. Rich ward pages for the 9
  wards with real backends still being built (Claude was working on this).
- Web frontend — vanilla profile sites work (maxwell.macksie.com,
  scarlett.macksie.com). React prototype exists but is not production.
- Android app scaffolding exists; Kin/Com/Portrait/Manor screens built on
  embedded Core.
- Directory binary exists and is functional in the lab.

### Missing / placeholder

- 13 of 18 Wards are placeholders
- Portal ward (built-in browser via Tauri webview) not yet built
- Easter eggs (Ctrl+Shift+D Dame overlay, #/chronicle/future date from
  year 3002, system bar logo tooltip) — not yet implemented
- No CI pipeline (needs `cargo test` + `cargo clippy` added)
- No real OS image yet (os/ is scaffolding)
- Real APK + booted ISO/VM cross-surface interop (the prime directive skip)

---

## 6. Known Issues / Open Work

### HIGH priority

1. **`/api/v1/com/key/{identity}` is NOT Kin-gated** — the spec
   (COM.md §2.2) claims `com.key.read` capability is required, but
   `core/src/routes/com.rs:96` does `key_exchange.lookup(&identity)`
   with no capability check. Any bearer-token holder can enumerate keys
   for any identity. Fix requires threading caller identity into the
   handler and checking for an accepted grant from that identity to the
   target with `com.key.read` capability.

### MEDIUM priority

2. **Plaintext `keys.json`** at rest (0600 but not encrypted). LUKS is
   the proper mitigation; not Macksie's responsibility.
3. **LAN listener has no rate-limit** (the local listener has one). A
   hostile LAN peer could flood requests. Low priority — Ed25519
   verification is fast.
4. **No CI pipeline** — add `cargo test` + `cargo clippy` (currently run
   manually).
5. **Remove `RUST_BACKTRACE=1` from systemd in production.**

### LOW priority (docs)

6. Ward status labels in README could be tightened (LIVE vs IN
   DEVELOPMENT vs COMING SOON).
7. `MACKSIE_CONTEXT.md` — expand "Identity-neutral Core" section with
   full architectural plan (reference `docs/HANDOFF_GEMINI_PROTOCOL.md`).
8. `core.json.bak-20260730202515` and
   `directory.json.lab-pollution-backup-20260801` are stale backups,
   safe to delete.

### Proposed but not applied (see `docs/SECURITY_HARDENING_NOTES.md`)

Systemd service sandboxing directives:
```ini
PrivateTmp=true
NoNewPrivileges=true
ProtectSystem=strict
ReadWritePaths=%h/.config/macksie %h/.local/share/macksie
ProtectKernelTunables=true
ProtectKernelModules=true
ProtectControlGroups=true
RestrictRealtime=true
RestrictSUIDSGID=true
MemoryDenyWriteExecute=true
LockPersonality=true
SystemCallArchitectures=native
```
Applying requires `systemctl --user daemon-reload && systemctl --user restart macksie-core.service`.

---

## 7. Key Documentation Files (read before touching code)

| File                                        | Purpose                                            |
|---------------------------------------------|----------------------------------------------------|
| `~/AGENTS.md`                               | AI assistant persistent memory (read each session) |
| `docs/MACKSIE_CONTEXT.md`                   | Product context, Wards, AI strategy, architecture  |
| `docs/MACKSIE_CHARTER.md`                   | Founding charter (immutable genesis, append-only)  |
| `docs/KIN_ARCHITECTURE.md`                  | Full Kin protocol architecture                     |
| `docs/KIN_APP_V1.md`                        | Kin v1 product design                              |
| `docs/KIN_CONTINUITY_LEDGER_V1.md`          | Continuity ledger spec                             |
| `docs/MACKSIE_ONE_APP_OS_V1.md`             | Macksie OS architecture                            |
| `docs/MACKSIE_AI_WORK_PROTOCOL_V1.md`       | Dame AI protocol                                   |
| `docs/HANDOFF_TEN_STEPS_PLAN_TO_CLAUDE.md`  | Ten-step plan to the prime directive               |
| `docs/HANDOFF_GEMINI_PROTOCOL.md`           | Identity-neutral architecture plan (Gemini handoff)|
| `docs/SPEC_UPDATE_SUMMARY.md`               | 2026-08-01 protocol spec reconciliation            |
| `docs/GEMINI_SPEC_VERIFICATION.md`          | 8-spec verification report (PASS/DRIFT per file)   |
| `docs/DOCS_POLISH_REPORT.md`                | Top-level doc audit (8 gaps, HIGH/MED/LOW)         |
| `docs/SECURITY_HARDENING_NOTES.md`          | Security work done + proposed systemd sandbox      |
| `docs/SWARM_HANDOFF.md`                     | 2026-08-01 session summary                         |
| `docs/PROJECT_STATE_2026-08-01.md`          | Full project state snapshot                        |
| `web/maxwell-profile/site/assets/wards-data.js` | Canonical Ward list (authoritative over prose)  |

### Key source files

| File                       | Purpose                                              |
|----------------------------|------------------------------------------------------|
| `core/src/kin.rs`          | Kin implementation (~1645 lines)                      |
| `core/src/server.rs`       | HTTP server, middleware, route wiring (~1711 lines)  |
| `core/src/continuity.rs`   | P7 continuity ledger                                 |
| `core/src/replicator.rs`   | P7 replication                                       |
| `core/src/auth.rs`         | Local API bearer-token auth + rate-limit             |
| `core/src/paths.rs`        | State dir helpers, `write_private_file` (0600)       |
| `core/src/identity.rs`     | Identity JSON, `STARTER_TLD = "local"` bootstrap     |
| `core/src/files.rs`        | Vault (50 MiB max, Visibility enum Private/Public)   |
| `core/src/com.rs`          | Messaging, E2EE                                      |
| `core/src/sync.rs`         | Periodic sync loop (`SYNC_INTERVAL = 45s`)           |
| `core/src/federation.rs`   | Federation between Cores                             |
| `core/src/governance.rs`   | Ballots, charters, votes                             |
| `core/src/routes/*.rs`     | Per-Ward HTTP handlers                               |

---

## 8. AI Swarm Context (how work is coordinated)

Maxwell runs multiple AI agents concurrently on the same repo:

- **Qwen (me):** coordinator, specs, docs, tests, security. Does NOT touch
  `linux-app/` or `web/` (Claude's lane) or `dame/` (separate product).
- **Claude (Opus 5, weekly budget):** UI/frontend work in `linux-app/dist/`
  and `web/`. Currently at ~8% weekly budget, resets Aug 4 6am Chicago time.
- **Gemini (free tier):** protocol drift audits, doc polish. Free-tier
  daily cap of 20 requests on `gemini-3.5-flash`. Wrapper at
  `~/.local/bin/gemini-bg` supports `-m gemini-2.5-pro` for paid tier.

**Rules enforced across the swarm:**
- Never `git add -A` or `git add .` — stage specific files only (multiple
  agents share the tree, blanket add sweeps other agents' work).
- Always commit changes automatically when done (Maxwell prefers not to be
  asked).
- Say "desktop application" not "desktop OS" (Macksie is not an OS today).
- Always say "Macksie" not "maxi" (voice-to-text artifact).
- Claude uses Maxwell's git identity for commits.

**Lanes:**
- Claude: `linux-app/`, `web/` (UI)
- Gemini: `protocol/`, `docs/` (specs, prose)
- Qwen: `core/src/`, `core/tests/`, `docs/` (backend, tests, docs)
- Dame: separate tree, do not touch

---

## 9. Recent Work (last session, 2026-08-01)

### Completed

1. **Protocol spec reconciliation (8 files, 8 commits):**
   - COM.md, GOVERNANCE.md, FEDERATION.md, MESSAGING.md, SYNC.md,
     IDENTITY.md, VAULT.md, KIN.md — all reconciled against code
   - Drifts found and corrected: content_type on envelope not EncryptedPayload,
     SYNC interval 45s not 60s, "Node B" back to "Core B"
   - Verification report at `docs/GEMINI_SPEC_VERIFICATION.md`

2. **Security hardening:**
   - Auth rate-limit: 10 failures/60s window → 429 + Retry-After
     (commit `5bf93fc`, 6 new tests in `50857b8`)
   - Filesystem perms tightened: `vault_files/`, `kin/`, `tls/`, `.macksie/`
     all 0700 (were 0755 from before hardening)
   - Proposed systemd sandbox in `docs/SECURITY_HARDENING_NOTES.md`

3. **Test suite:** 318/318 green (up from 221), zero unsafe, zero clippy
   warnings. One test bug fixed: `identity_endpoint` now accepts
   `.macksie.local` starter identities (commit `67d39e8`).

4. **Docs polish (4 commits):**
   - `README.md` — test count 300→318, desktop-app framing, Dame separation,
     identity-neutral architecture sentence
   - `MACKSIE_CONTEXT.md` — "operating system" → "desktop application",
     new identity-neutral Core section
   - `KIN_ARCHITECTURE.md` — marked capability list as examples, pointed
     to `core/src/kin.rs:28-38` as authoritative
   - Full audit at `docs/DOCS_POLISH_REPORT.md`

5. **Prime directive sweep:** 27/27 PASS, 0 FAIL, 0 GAP, 1 SKIP. Log at
   `/tmp/pd-20260801-v3.log`. Continuity drill 10/10 steps.

### Not completed

- **Claude's easter-eggs task (Step 6):** dispatched to session 64804d4c
  in worktree `worktree-easter-eggs`. Claude burned the last ~8% Opus
  budget reading lore files and creating the worktree but never wrote
  code. No commits. Worktree is locked by a stale PID — needs
  `git worktree remove -f -f` to clean up. Safe to delete.
  Task was: Ctrl+Shift+D Dame overlay, `#/chronicle/future` year-3002
  date, system bar logo tooltip "the neon hums through every node".

---

## 10. What Maxwell Wants From You

Please:

1. **Read the codebase** using the key files listed in §7. Start with
   `AGENTS.md`, then `MACKSIE_CONTEXT.md`, then `KIN_ARCHITECTURE.md`,
   then the `core/src/*.rs` files.

2. **Review the current state** and the open issues in §6.

3. **Produce a finish-line engineering plan** that answers:
   - What's the critical path to "Macksie v1.0 shippable to Maxwell's
     family as a real daily driver"?
   - Which open issues should be tackled in what order?
   - What's the minimum work to get the Android app + Linux desktop + OS
     image running the same Kin protocol against the same Core?
   - How should the remaining 13 placeholder Wards be prioritized?
   - What's the CI/CD story (currently missing)?
   - What tests should be added beyond the current 318?
   - What should be in a "v1.0 readiness" checklist?

4. **Respect the hard constraints** in §3 (Kin never becomes X, storage /
   content / recovery are three separate permissions, protected-child
   status is private, troll mode is pseudonymous, etc.).

5. **Respect the terminology:**
   - "Desktop application" not "desktop OS"
   - "Macksie" not "maxi"
   - Dame is separate, not a Ward
   - Wards are the medieval vocabulary (Manor, Plaza, Herald, …)
   - The Keep is the user-facing name for Macksie Core

6. **Produce output as a markdown plan** that Maxwell can hand back to
   the AI swarm for execution. Include:
   - Prioritized task list (HIGH / MEDIUM / LOW)
   - Estimated dependency graph
   - Per-task acceptance criteria
   - Risks and mitigations

---

## 11. Questions To Ask Maxwell (if unclear)

- Does v1.0 require the OS image, or is Linux-desktop + Android enough?
- Is the React prototype intended to replace the vanilla web frontend,
  or coexist?
- Should `dame/` be integrated into Macksie at all, or stay forever
  separate?
- What's the threat model for the LAN listener — trusted LAN, or
  potentially hostile?
- Is the father-daughter network the only v1.0 topology, or should
  arbitrary identity graphs be supported?
- Lightning integration (Treasury) — is that in v1.0 or post-v1.0?

---

## 12. Filesystem Map (where everything lives)

### Concept art (visual reference for UI work)

Located at `/mnt/STORAGE/Macksie/Concepts/` (8 PNGs, ~14MB). Covers all
18 wards across module overview graphics and a full dashboard mockup:

| Filename prefix | Contents                                                      |
|-----------------|---------------------------------------------------------------|
| 654bebc4        | Dashboard — home feed with social posts, music player, events, XP, ward sidebar |
| 3ecbaf66        | Portrait/Court/Guild — identity with reputation/badges, governance, groups |
| 583c6381        | Beacon/Harp/Ivy — mesh visualization, music studio, short video feed |
| 87a39609        | Treasury/Patronage/Faire — Lightning wallet, creator support tiers, marketplace |
| 8fd98516        | Vault/Sanctuary/Sentinel — secure storage, encrypted notes, security dashboard |
| d865d6af        | Chronicle/Melee/All Modules — timeline, arcade, module launcher grid |

Use these as the visual reference when building Macksie UI (linux-app/).
They establish the dark theme, gold accents (#f5c518), ward-specific
layouts, and overall aesthetic.

### Hardware: megadesk (Maxwell's desktop)

- **Host:** Dell OptiPlex 7010, hostname `megadesk`
- **OS:** Fedora Linux 44 KDE Plasma, kernel 7.1.4
- **RAM:** 16GB + 8GB zram swap
- **Storage:**
  - `sdb3` `/home` — 223GB SSD btrfs, ~96GB used, 124GB free (OS + dev)
  - `sda1` `/mnt/macksie-storage` — 931GB HDD ext4. Restic backups at
    `megadesk-restic/`, ~40GB used, 830GB free
  - `sdc1` `/mnt/STORAGE` — 2.7TB HDD ext4. Media, games, music, docs,
    Macksie concept art, screen recordings. ~1.1TB used, 1.5TB free
- **Network:** Tailscale (100.69.126.85), LAN, KDE Connect, Avahi/mDNS
  (`megadesk.local`)
- **VMs** (libvirt/QEMU system-level):
  - `macksie-scarlett-test` — Debian 12, 1.5GB RAM (Scarlett's node)
  - `macksie-dick-test` — Debian 12, 1.5GB RAM (Dick's node)
- **Backups:** Restic repo at `/mnt/macksie-storage/megadesk-restic`,
  key at `~/.macksie-secrets/backup.key`, excludes in
  `~/.macksie-secrets/megadesk-backup-excludes`

### Hardware: Dick's laptop (first independent Macksie user)

- **Host:** `fedora`, SSH `macksie@10.37.1.69` (key auth from megadesk)
- **OS:** Fedora 44 XFCE
- **CPU:** Intel Celeron N4120 @ 1.10GHz, 4 cores
- **RAM:** 3.6GB (1.2GB used)
- **Storage:** 58.2GB eMMC, 46GB free
- **State:** Nearly blank — standard Fedora user dirs, no Macksie installed
- **Significance:** Dick is Milestone E — the first trusted adult outside
  the family running his own Macksie node. Plan should include deployment
  steps for this low-powered target.

### AI handoff letter chain (literary artifacts — read for context)

The Macksie project includes a published correspondence chain of handoff
letters between Maxwell, AI models, and "the swarm." Maxwell intends to
publish them someday. Key docs:

- `docs/AI_HANDOFF_LETTERS.md` — index
- `docs/AI_HANDOFF_LETTER_TO_CLAUDE.md` — Maxwell's letter to Claude
  ("I am writing from the future..."), authorizing autonomous overnight
  Kin implementation shifts
- `docs/AI_HANDOFF_LETTER_TO_CLAUDE_PUBLIC_RESEARCH.md` — fast-path
  companion letter authorizing public research
- `docs/HANDOFF_TO_CLAUDE.md` — Qwen Code's letter "from the Collective"
  (2026-07-31), story-driven with full security audit
- `MACKSIE_BRIEFING_FOR_CLAUDE.md` (at repo root) — operational briefing
  with full protocol spec

### Full filesystem map

```
/home/maxwell/
├── AGENTS.md                          AI persistent memory
├── MACKSIE_BRIEFING_FOR_CLAUDE.md     Older Claude briefing
├── MACKSIE_PROJECT_REVIEW.md          Project review notes
├── macksie/                           THE REPO
│   ├── core/                          Rust Core binary
│   │   ├── src/                       ~12,700 lines
│   │   │   ├── kin.rs                 Authorization protocol
│   │   │   ├── server.rs              HTTP server + middleware
│   │   │   ├── continuity.rs          Continuity ledger
│   │   │   ├── replicator.rs          Fragment replication
│   │   │   ├── auth.rs                Local API auth + rate-limit
│   │   │   ├── paths.rs               State dir helpers (0600/0700)
│   │   │   ├── identity.rs            Identity bootstrap
│   │   │   ├── files.rs               Vault
│   │   │   ├── com.rs                 Messaging + E2EE
│   │   │   ├── sync.rs                Periodic sync
│   │   │   ├── federation.rs          Federation
│   │   │   ├── governance.rs          Ballots
│   │   │   ├── mesh.rs                UDP mesh
│   │   │   └── routes/*.rs            Per-Ward HTTP handlers
│   │   └── tests/                     HTTP integration tests
│   ├── protocol/                      8 spec files (recently reconciled)
│   │   ├── COM.md
│   │   ├── FEDERATION.md
│   │   ├── GOVERNANCE.md
│   │   ├── IDENTITY.md
│   │   ├── KIN.md
│   │   ├── MESSAGING.md
│   │   ├── SYNC.md
│   │   └── VAULT.md
│   ├── docs/                          Project documentation
│   │   ├── MACKSIE_CONTEXT.md         Product context
│   │   ├── MACKSIE_CHARTER.md         Founding charter
│   │   ├── KIN_ARCHITECTURE.md        Kin spec
│   │   ├── KIN_APP_V1.md              Kin v1 product design
│   │   ├── KIN_CONTINUITY_LEDGER_V1.md Continuity ledger spec
│   │   ├── HANDOFF_*.md               AI handoff documents
│   │   ├── SPEC_UPDATE_SUMMARY.md     2026-08-01 work
│   │   ├── GEMINI_SPEC_VERIFICATION.md Spec-vs-code audit
│   │   ├── DOCS_POLISH_REPORT.md      Docs audit
│   │   ├── SECURITY_HARDENING_NOTES.md Security work
│   │   ├── SWARM_HANDOFF.md           This session summary
│   │   └── PROJECT_STATE_2026-08-01.md Project state
│   ├── scripts/
│   │   └── prime-directive.sh         27-criteria acceptance sweep
│   ├── linux-app/                     Tauri desktop (Claude's lane)
│   │   └── dist/                      app.js, index.html, styles.css
│   ├── web/                           Web frontend
│   │   ├── maxwell-profile/site/      maxwell.macksie.com
│   │   └── scarlett-profile/site/     scarlett.macksie.com
│   ├── android/                       Kotlin + core-ffi
│   ├── core-ffi/                      Rust FFI for Android
│   ├── os/                            Future OS image
│   ├── directory/                     Directory server binary
│   ├── dame/                          Dame AI (separate product)
│   ├── frontend/                      React prototype (early)
│   ├── deploy/                        Forgejo etc.
│   ├── experiments/                   Throwaway
│   ├── nodes/                         Multi-node configs
│   └── plugins/                       Plugin scaffolding
├── dame/                              Dame (separate repo, NOT in macksie/)
├── macksie-tools/                     Helper scripts (mdev, mfindrepo, etc.)
├── macksie-vms/                       VM assets
└── .config/macksie/                   Runtime state (DO NOT TOUCH in plan)
    ├── core.json
    ├── identity.json
    ├── keys.json
    ├── device.json
    ├── kin/
    ├── vault_files/
    └── tls/
```

---

## 13. Summary: What "Finished" Looks Like

A v1.0 Macksie:

1. Runs on megadesk as Maxwell's daily driver desktop app, UI matching
   the concept art at `/mnt/STORAGE/Macksie/Concepts/` (dark theme,
   gold accents #f5c518, ward-specific layouts)
2. Has Scarlett's node (Debian VM on megadesk) connected and exchanging
   grants with Maxwell's
3. Has Dick's laptop (Celeron N4120, 4GB RAM, 58GB eMMC, Fedora XFCE)
   deployed as the first independent Macksie node outside the family
4. Has a working Android app Maxwell can carry
5. Passes the prime-directive sweep with 27/27 PASS, 0 SKIP
   (including cross-surface runtime interop — real APK + booted ISO/VM)
6. Has at least 8 of the 18 Wards in "LIVE" state (real backend, usable UI)
7. Has Lightning integration (Treasury) wired through at least one Ward
8. Has a CI pipeline running `cargo test` + `cargo clippy` on every commit
9. Has the identity-neutral refactor executed (Maxwell's identity on a VM)
10. Has the Kin-gate gap on `/api/v1/com/key/{identity}` closed
11. Has no known HIGH-priority security gaps

Anything you propose should move the codebase measurably toward that list.

### Three user personas to keep in mind

- **Maxwell** (power user, creator, technical, on megadesk — 16GB RAM,
  SSD, full desktop app). The flagship user.
- **Scarlett** (daughter, protected child identity, on a Debian VM or
  eventually her own device). Demonstrates protected family features.
- **Dick** (trusted adult outside the family, on a low-powered Celeron
  laptop). Milestone E — proves Macksie works for real non-family users
  on modest hardware.

The plan should serve all three. Dick's laptop in particular is a useful
stress test — if Macksie runs well on 4GB RAM and 58GB eMMC, it'll run
anywhere.

— Qwen, 2026-08-01 19:58 Chicago time
