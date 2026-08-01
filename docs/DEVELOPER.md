# Macksie Core — Developer Guide

This is the canonical "how to build, test, run, and extend Core" document.
Every window that touches HTTP routes **must** follow the route-module
contract in [Route modules](#route-modules) so no two windows ever edit the
same registration file.

## Layout

- `core/` — the Rust crate (`macksie-core`). All protocol, stores, and HTTP
  routes live here.
- `core/src/server.rs` — **routing shell only** (~330 lines): owns
  `AppState`, binds listeners, composes the route modules. No handlers.
- `core/src/routes/` — one file per API area; see [Route modules](#route-modules).
- `core/src/util.rs` — shared plumbing: `ApiError`/`ApiResult`/`api_error`,
  `now_unix`/`unix_now_or`, `trusted_device_public_key`, `VERSION`.
- `core/tests/http_*.rs` — HTTP integration tests that boot Core against a
  `tempfile` state dir (never your real state).
- `core/src/kin.rs`, `core/src/outbox.rs` — Kin ledger and delivery; change
  only with an explicit Kin-milestone task.
- `web/` frontends, `linux-app/`, `android/`, `os/`, `directory/`, `dame/` —
  other projects; do not edit from Core windows.

## Build

```sh
cargo build --release            # in core/
```

Produces the standalone binary; the service on this machine runs it from
`~/.local/bin/macksie-core`.

## Test

```sh
cargo test --all-targets         # unit + HTTP integration tests, tempfile state
cargo fmt --all -- --check       # CI enforces formatting
cargo clippy --all-targets -- -D warnings   # CI enforces zero warnings
```

CI (`.github/workflows/ci.yml`) runs fmt, clippy, test, and a release build
for `core/`, plus FFI tests, Linux client tests, and an Android
`assembleDebug`. Keep all of them green locally before pushing.

## Run

```sh
# Ephemeral foreground Core, state in ~/.config/macksie:
cargo run --release

# As a user service (this machine):
systemctl --user status macksie-core
systemctl --user restart macksie-core
```

HTTP listeners: private dashboard on `127.0.0.1:7331`, phone gateway (LAN,
when enabled) on `0.0.0.0:7332`. Both are configurable in `core.json`.

## State layout

`~/.config/macksie/` (or the `base_dir` an embedding host passes to
`macksie_core::start`). All stores are created on first boot:

| File / dir | Contents |
|---|---|
| `identity.json` | identity, node name, display name |
| `device.json` | device id, name, type |
| `keys.json` | device Ed25519 keys (keep at 0600) |
| `core.json` | listen ports, LAN, mesh, directory federation |
| `kin/` | Kin ledger, grants, revocations, relationships |
| `vault_files/` | file blobs (index in `vault-index.json`) |
| `*` | pairing, messages, governance, plaza, notifications, calendar, outbox, mesh tables… |

## VM test nodes

Two Debian 12 VMs are the standard multi-node Kin test targets:

```sh
virsh -c qemu:///system list --all        # macksie-scarlett-test, macksie-dick-test
virsh -c qemu:///system start macksie-scarlett-test
virsh -c qemu:///system reboot macksie-scarlett-test
```

VM assets live in `~/macksie-vms/`. Helper scripts are in `~/macksie-tools/`
(`mhealth`, `mnode`, `mserver`, `mgit`, `mfindrepo`). Note `mserver` uses the
`macksie` host alias, which no longer resolves — use `macksie-server`
(`192.168.1.10`) instead.

## Route modules

`core/src/routes/mod.rs` is the registration contract. Every route module:

1. Is declared in `core/src/routes/mod.rs`: `pub mod <name>;`.
2. Owns `pub fn router(state: Arc<AppState>) -> Router` registering its
   *local* (127.0.0.1) routes, ending with `.with_state(state)`.
3. Owns `pub fn lan_router(state: Arc<AppState>) -> Router` **only** for the
   deliberately-safe subset of its routes exposed on the LAN listener. No
   LAN route without a deliberate decision.
4. Uses the shared helpers
   `crate::server::util::{api_error, ApiResult, now_unix}` instead of
   inventing new error/clock shapes.

`server.rs` composes the two trees by merging every module's `router` and
`lan_router`. **Adding a module = declare it in `routes/mod.rs` + one merge
line in `build_local_router` (and `build_lan_router` only if it has LAN
routes).**

Behavior must never change between the pre-split monolith and this
composition — a pure route split. Run `cargo test --all-targets` before and
after.
