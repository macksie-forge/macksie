# Contributing to Macksie

No overlords. Small Crowns. Free people. Open code.

Macksie is built on user ownership and honest state. If you are here, you understand the mission. We prioritize robust, verifiable, local-first infrastructure over feature-rich cloud platforms.

## Engineering Standards

These rules are non-negotiable:

- **Honest state:** Never show "safe" when it isn't. If sync is pending, say it. If a revocation hasn't reached a peer, be clear about it.
- **Zero unsafe:** The core protocol must remain free of `unsafe` blocks.
- **Authorization logic:** Kin authorization logic is load-bearing. Any change must be accompanied by comprehensive tests covering negative paths, replay protection, and constrained access.
- **Secrets:** Never hardcode credentials, keys, or tokens. Any secret file created must be restricted to 0600 permissions.
- **Canonical Wards:** `web/maxwell-profile/site/assets/wards-data.js` is the sole source of truth for Macksie's Ward list. Prose in documentation does not override the code.

## Development

The project is structured as a workspace. Most development happens in `core/` for the protocol logic and associated subdirectories for specific clients or integrations.

### Build and Test

Before submitting a change, run the full verification suite for the relevant workspace component:

```bash
# Core protocol (from repo root)
cd core && cargo fmt --all -- --check
cd core && cargo clippy --all-targets -- -D warnings
cd core && cargo test --all-targets
cd core && cargo build --release
```

Specific project subdirectories (e.g., `linux-app`, `android`) have equivalent commands.

### Commit Style

We maintain a disciplined, concise commit history. Use a prefix followed by a short, lowercase description:

- `docs:` for documentation updates
- `fix:` for bug fixes
- `feat:` for new capabilities
- `core:` for protocol or library changes
- `CI:` for automation and build pipelines

Example: `docs: reconcile Ward count against wards-data.js`

## Security Issues

If you find a security vulnerability, do not open a public issue. Contact the maintainer privately as described in [docs/SECURITY.md](docs/SECURITY.md).
