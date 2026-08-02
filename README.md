# Macksie

A personal internet backbone: one app for identity, communication, files, photos, music, payments, backups, AI, and devices — user-owned, local-first, and self-hostable.

## The Idea

Macksie is not a platform or a cloud service. It is a personal network running on your own hardware. You own your identity, your keys, and your data. It provides the foundation for your digital life, designed to work on one device, improve across your trusted devices, and survive disconnection.

In a world of centralized platforms and algorithmic feeds, Macksie is a return to a more direct, user-centric internet. It is the infrastructure of digital sovereignty, putting you in charge of who you connect with, what you share, and how your data is backed up.

## Status

Macksie is in an early, active development phase.

- **Core Protocol:** Functional. The Rust codebase is ~12,700 lines with 318 unit tests and zero `unsafe` code.
- **Wards:** Most Wards are placeholders. Only a few are live.
- **Readiness:** The system readiness sweep (`scripts/prime-directive.sh`) reports 27 passed, 0 failed, 0 gaps, 1 skipped (cross-surface runtime interop).
- **Architecture:** The core HTTP API runs on port 7331 (loopback) and 7332 (LAN/Tailscale). Local API requires a bearer token; LAN listener uses TLS.

## The Five Promises of Kin

Kin is the Macksie protocol.
1. **Ownership:** You control your keys, data, relationships, and exit path.
2. **Continuity:** Works on one device, repairs from redundancy, survives disconnection.
3. **Least authority:** Trust is narrow; every action has a specific capability and device scope.
4. **Verifiability:** Peers verify signatures, hashes, and causal references locally.
5. **Honest state:** Reports known information clearly; does not pretend offline status is synced.

## The 18 Wards

| Name | Purpose | Status |
| :--- | :--- | :--- |
| Manor | Your digital home and front door. | LIVE |
| Plaza | The public forum — no platform, no algorithm. | LIVE |
| Herald | Calls, messages, video and meetings, unified. | IN DEVELOPMENT |
| Portrait | Photos, albums, and a gallery worth keeping. | IN DEVELOPMENT |
| Court | Signed proposals, voting, results, and appeals. | IN DEVELOPMENT |
| Vault | Your own cloud, synced across your own devices. | IN DEVELOPMENT |
| Sanctuary | Backup and continuity, so nothing is ever truly lost. | IN DEVELOPMENT |
| Beacon | Offline and emergency communication, when all else fails. | IN DEVELOPMENT |
| Harp | Music, podcasts and radio, owned by the makers. | IN DEVELOPMENT |
| Ivy | Short moving pictures, thirty seconds at a time. | COMING SOON |
| Treasury | Noncustodial Lightning payments, threaded through all. | COMING SOON |
| Patronage | Crowdfunding and bounties, person to person. | COMING SOON |
| Faire | Commerce, marketplace and auctions, Lightning-first. | COMING SOON |
| Guild | The plugin and extension system for the whole platform. | IN DEVELOPMENT |
| Melee | Gaming, emulation and the arcade of old. | IN DEVELOPMENT |
| Sentinel | Home cameras, watching over your place. | IN DEVELOPMENT |
| Chronicle | News, aggregated and ranked by the community. | IN DEVELOPMENT |
| Forge | Self-hosted git, one repo per identity. | INTEGRATION IN DEVELOPMENT |

## Architecture

Macksie is a desktop application built on a lightweight Rust Core binary.
It functions as an OS — fullscreen, frameless — but is not yet an actual
operating system; the Linux ISO project under `os/` is a separate future
goal, not the current state. State is stored in `~/.config/macksie/` with
strict file permissions (0600 on secrets).

- **Rust Core (the Keep):** Identity-neutral protocol engine. Enforces
  Kin authorization, routes messages, handles grants and revocations,
  manages the mesh. It does not know who anyone is — any identity can
  run Core. Maxwell's own identity (keys, profile, data) lives on a
  regular Macksie node (a VM on megadesk), not inside Core.
- **Dame:** Separate private AI product living in `~/dame/`. Not a
  Ward, not part of Macksie Core, not part of Kin. Her private state
  must not enter Macksie or Kin.
- **Surfaces:** Macksie provides several interfaces — a web frontend,
  an Android app, a Linux desktop client (Tauri), and a future OS image
  for dedicated hardware. Maturity varies; consult the repository for
  the latest status.


## Getting Started

To build and test the core protocol from the repository root:

```bash
cd core && cargo fmt --all -- --check
cd core && cargo clippy --all-targets -- -D warnings
cd core && cargo test --all-targets
cd core && cargo build --release
```

## Documentation

See [docs/README.md](docs/README.md) for a complete index of the project's documentation. Key documents include:

- [MACKSIE_CONTEXT.md](docs/MACKSIE_CONTEXT.md)
- [MACKSIE_CHARTER.md](docs/MACKSIE_CHARTER.md)
- [KIN_ARCHITECTURE.md](docs/KIN_ARCHITECTURE.md)
- [SPEC_UPDATE_SUMMARY.md](docs/SPEC_UPDATE_SUMMARY.md) — reconciled protocol specs
- [CONTRIBUTING.md](CONTRIBUTING.md)

## Contributing

Please see [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) before submitting any work.

License: not yet chosen.

*No overlords. Small Crowns. Free people. Open code.*
