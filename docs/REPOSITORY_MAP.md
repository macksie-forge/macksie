# Macksie Repository Map

**Last updated:** 2026-08-02 (cleanup pass)  
**Branch:** `cleanup/repository-checkup`

This document classifies every top-level directory and important file
in the Macksie repository. It is the single source of truth for
repository organization.

## Status Categories

| Status | Meaning |
|--------|---------|
| ACTIVE PRODUCTION | Deployed and serving real users |
| ACTIVE PROTOTYPE | Working code, not yet production-deployed |
| SHARED LIBRARY | Shared code used by multiple projects |
| TEST OR LAB | Test infrastructure or lab environment |
| MACHINE-LOCAL | Runtime state, not version-controlled |
| HISTORICAL ARCHIVE | Preserved for reference, not active |
| OBSOLETE | No longer used, candidate for removal |
| OUT OF V1.0 SCOPE | Exists but not part of the v1.0 release |

---

## Rust Workspace (Cargo)

The root `Cargo.toml` defines a workspace with three members:

| Crate | Path | Purpose | Status |
|-------|------|---------|--------|
| `macksie-core` | `core/` | Core protocol, server, all Wards | ACTIVE PRODUCTION |
| `macksie-node-api` | `macksie-node-api/` | Boundary traits and types | SHARED LIBRARY |
| `macksie-node-bin` | `macksie-node-bin/` | Node binary entry point | ACTIVE PROTOTYPE |

### Non-workspace Rust crates

| Crate | Path | Purpose | Status |
|-------|------|---------|--------|
| `macksie-client` | `linux/` | Linux CLI client | ACTIVE PROTOTYPE |

**Note:** `linux/` is NOT a workspace member. It builds independently.
Consider adding it to the workspace or documenting why it's separate.

---

## Top-Level Directories

### `core/` — Macksie Core (Rust)
- **Status:** ACTIVE PRODUCTION
- **Language:** Rust
- **Entry point:** `core/src/main.rs`
- **Build:** `cargo build` (from workspace root)
- **Test:** `cargo test` (from workspace root)
- **Deployed:** Yes — runs as `macksie-core` systemd service
- **v1.0:** Yes — this is the heart of Macksie
- **Contents:** Protocol engine, HTTP server, all Ward implementations,
  Kin protocol, Vault encryption, Beacon types, connector abstractions
- **Maintainer:** Qwen (lead engineer)

### `macksie-node-api/` — Boundary Traits
- **Status:** SHARED LIBRARY
- **Language:** Rust
- **Build:** `cargo build -p macksie-node-api`
- **Test:** `cargo test -p macksie-node-api` (20 tests)
- **v1.0:** Yes
- **Contents:** IdentitySigner, AuthorizationQuery, ContentStore,
  EventDelivery, NodeConnector traits + Beacon/Sentinel types

### `macksie-node-bin/` — Node Binary
- **Status:** ACTIVE PROTOTYPE
- **Language:** Rust
- **v1.0:** Yes
- **Contents:** Binary entry point that assembles Core with real stores

### `core-ffi/` — FFI Bridge
- **Status:** ACTIVE PROTOTYPE
- **Language:** Rust (UniFFI)
- **Build:** `cargo build -p macksie-core-ffi` (not in workspace)
- **v1.0:** Yes — required for Android
- **Contents:** UniFFI bindings for Kotlin/Android consumption

### `android/` — Android Application
- **Status:** ACTIVE PROTOTYPE
- **Language:** Kotlin + Gradle
- **Build:** `./gradlew assembleDebug` (from `android/`)
- **v1.0:** Yes
- **Contents:** Android app with embedded Rust core via FFI,
  Keystore integration, network security config
- **Maintainer:** Needs assignment

### `linux-app/` — Linux Desktop Application (Tauri)
- **Status:** ACTIVE PROTOTYPE
- **Language:** Rust + React (Tauri)
- **Build:** `cargo tauri build` (from `linux-app/`)
- **v1.0:** Yes
- **Contents:** Tauri shell, React frontend, Core proxy

### `frontend/` — React Frontend
- **Status:** ACTIVE PROTOTYPE
- **Language:** TypeScript + React (Vite)
- **Build:** `npm run build` (from `frontend/`)
- **Test:** `npm test` (from `frontend/`)
- **v1.0:** Partial — used for development, not production-deployed
- **Contents:** React SPA with Ward pages, profile views
- **Note:** The production website is `web/macksie-com/` (Cloudflare Pages).
  This frontend was previously deployed to macksie-server via
  `deploy-homepage.sh` (now retired).

### `web/` — Web Properties
- **Status:** Mixed (see subdirectories)
- **Contents:**
  - `web/macksie-com/` — **ACTIVE PRODUCTION** marketing site
    deployed at macksie.com via Cloudflare Pages
  - `web/shared/` — **SHARED LIBRARY** canonical Ward data (`wards-data.js`)
  - `web/assets/` — Shared web assets (favicon, icons)
  - `web/_archive/` — **HISTORICAL ARCHIVE** retired profile sites
    and old homepage

### `directory/` — Directory Service
- **Status:** ACTIVE PROTOTYPE
- **Language:** Rust
- **Build:** `cargo build` (from `directory/`)
- **Deployed:** Yes — runs on macksie-server
- **v1.0:** Yes
- **Contents:** Identity directory with Docker deployment

### `docs/` — Documentation
- **Status:** ACTIVE
- **Contents:**
  - `docs/IMPLEMENTATION_STATUS.md` — **Canonical** implementation status
  - `docs/V1_FINISH_LINE_ENGINEERING_PLAN.md` — **Canonical** engineering plan
  - `docs/REPOSITORY_MAP.md` — This file
  - `docs/architecture/` — Architecture documents
  - `docs/security/` — Security documents
  - `docs/operations/` — Operational guides
  - `docs/archive/` — Historical documents, agent handoffs, old designs

### `scripts/` — Build and Deploy Scripts
- **Status:** Mixed
- **Contents:**
  - `scripts/prime-directive.sh` — **ACTIVE** acceptance test sweep
  - `scripts/check-ward-data.sh` — **ACTIVE** Ward data validation
  - `scripts/check-ward-parity.mjs` — **ACTIVE** Ward parity check
  - `scripts/deploy-directory.sh` — **ACTIVE** directory deployment
  - `scripts/deploy-forgejo.sh` — **ACTIVE** Forgejo deployment
  - `scripts/deploy-nodes.sh` — **ACTIVE** node deployment
  - `scripts/_retired/` — **RETIRED** obsolete deployment scripts

### `deploy/` — Deployment Configurations
- **Status:** ACTIVE
- **Contents:**
  - `deploy/forgejo/` — Forgejo deployment config
  - `deploy/git-gateway/` — Git gateway config
  - `deploy/macksie-core.service` — systemd unit for Core
  - `deploy/systemd/` — systemd units
  - `deploy/_retired-homepage/` — **RETIRED** old homepage nginx config

### `kingdom-kart/` — Kingdom Kart Game
- **Status:** ACTIVE PROTOTYPE
- **Language:** Multiple (Godot bridge, art, docs)
- **v1.0:** Post-1.0 (games are not blocking v1.0)
- **Contents:** Game bridge spec, concept art, world definitions

### `macksie-games/` — Games Bridge
- **Status:** ACTIVE PROTOTYPE
- **v1.0:** Post-1.0
- **Contents:** Bridge specifications for six games
  (Kingdom, Kart, Forge, Roads, Flight, Legends), vision document

### `protocol/` — Protocol Specifications
- **Status:** ACTIVE
- **Contents:** Protocol design documents (COM, Federation,
  Governance, Identity, Kin, Messaging, Sync, Vault)

### `art/` — Concept Art
- **Status:** ACTIVE
- **Contents:** Macksie concept art and visual assets

### `seed/` — Seed Data
- **Status:** MACHINE-LOCAL
- **Contents:** Fictional seed data for development (plaza posts, profiles)
- **Note:** In .gitignore — never committed

### `tools/` — Development Tools
- **Status:** ACTIVE PROTOTYPE
- **Contents:**
  - `tools/dame/` — Dame CLI tool (Rust)

### `mods/` — Game Mods
- **Status:** ACTIVE PROTOTYPE
- **Contents:**
  - `mods/macksie_melee/` — Luanti/Minetest mod for Melee

### `nodes/` — Node Configurations
- **Status:** ACTIVE PROTOTYPE
- **Contents:** Docker Compose for node deployment

### `plugins/` — Plugin Registry
- **Status:** PROTOTYPE
- **Contents:** `plugins.json` — Dame plugin registry

---

## Out of V1.0 Scope

### `dame/` — Dame AI Assistant
- **Status:** OUT OF V1.0 SCOPE
- **Language:** Python
- **Note:** Dame is a separate product. Not part of Macksie v1.0.

### `os/` — Macksie OS
- **Status:** OUT OF V1.0 SCOPE
- **Contents:** ISO build scripts, kickstart configs
- **Note:** Macksie OS is a separate project. Not part of v1.0.

---

## Root Files

| File | Purpose | Status |
|------|---------|--------|
| `Cargo.toml` | Workspace manifest | ACTIVE |
| `Cargo.lock` | Dependency lock (committed for reproducible builds) | ACTIVE |
| `rust-toolchain.toml` | Rust toolchain pin | ACTIVE |
| `README.md` | Repository introduction | ACTIVE |
| `CONTRIBUTING.md` | Contribution guidelines | ACTIVE |
| `CODE_OF_CONDUCT.md` | Community standards | ACTIVE |
| `.gitignore` | Git ignore rules | ACTIVE |
| `mesh_peers.json` | Runtime peer cache (gitignored) | MACHINE-LOCAL |

---

## Build and Test Commands

```bash
# Full workspace build
cargo build

# Full workspace test (486 tests)
cargo test

# Specific crate test
cargo test -p macksie-core
cargo test -p macksie-node-api

# Clippy (no warnings allowed)
cargo clippy -- -D warnings

# Format check
cargo fmt --check

# Frontend build
cd frontend && npm run build

# Ward data validation
bash scripts/check-ward-data.sh
node scripts/check-ward-parity.mjs
```

---

## What Was Removed (2026-08-02 cleanup)

| What | Where it went | Why |
|------|--------------|-----|
| `web/maxwell-profile/` | `web/_archive/` | Static profile violates node-only rule |
| `web/scarlett-profile/` | `web/_archive/` | Static profile violates node-only rule |
| `web/macksie-home/` | `web/_archive/` | Duplicate of web/macksie-com/ |
| `.macksie/` | Untracked (gitignored) | Machine-local runtime state |
| `PROJECT_ROADMAP.md` | `docs/archive/old-roadmaps/` | Superseded by V1 engineering plan |
| `experiments/` | `docs/archive/experiments/` | Historical agent experiments |
| 5 deploy scripts | `scripts/_retired/` | Obsolete deployment targets |
| `deploy/homepage/` | `deploy/_retired-homepage/` | Old homepage nginx config |
| node_modules/ | Untracked (gitignored) | 1497 files, ~350MB |
| Compiled .so files | Untracked (gitignored) | Build artifacts |

---

## Rollback

```bash
git checkout backup-before-repository-cleanup
```
