# Ignored Integration Tests

**Last updated:** 2026-08-02
**Branch:** `infra/mimo-canonical-node-package`

## Status

| Before | After | Change |
|--------|-------|--------|
| 5 ignored | 0 ignored | -5 (all restored) |

## Previously Ignored Tests (Now Restored)

### `core/src/tls.rs` — 4 tests (RESTORED)

All four TLS unit tests were previously ignored because the required fixture
files (`core/tests/fixtures/tls-test-cert.pem` and `tls-test-key.pem`) did
not exist in the repository. This was a missing test asset, not a source defect.

**Fix:** Generated self-signed ECDSA test fixtures using OpenSSL and committed
them to `core/tests/fixtures/`. The fixtures are non-secret test material.

| Test | What it verifies | Requires live service? | Restored? |
|------|-----------------|----------------------|-----------|
| `loads_matching_material_and_derives_stable_lowercase_fingerprint` | TLS cert loading and SHA-256 fingerprint derivation | No | Yes |
| `invalid_private_key_fails_closed` | Rejects certificate where private key is wrong file | No | Yes |
| `peer_client_requires_consistent_scheme_and_signed_pin` | Pinned HTTP client scheme/pin validation | No | Yes |
| `certificate_verifier_accepts_only_the_exact_leaf_fingerprint` | Certificate verifier accepts exact fingerprint only | No | Yes |

### `core/tests/http_health.rs` — 1 test (RESTORED)

This integration test starts a TestCore with TLS LAN listener and verifies
HTTPS serves correctly while plaintext is rejected.

| Test | What it verifies | Requires live service? | Restored? |
|------|-----------------|----------------------|-----------|
| `tls_lan_listener_serves_https_and_rejects_plaintext` | TLS LAN listener responds to HTTPS, rejects HTTP | TestCore (in-process) | Yes |

## How CI Should Execute These Tests

All five restored tests are deterministic and require no external resources:

```bash
# Run all tests including previously-ignored TLS tests
cargo test --all-targets

# Run only TLS unit tests
cargo test --lib tls::tests

# Run the TLS integration test
cargo test --test http_health tls_lan
```

No special environment variables, certificates, or live services are needed.
The test fixtures are committed to the repository.

## Design Principle

Tests should never be ignored to conceal a source defect. If a test is
flaky, it should be fixed or have a clear tracking issue. If a test requires
a fixture, the fixture should be committed. If a test requires a live service,
it should be clearly documented as an integration test that needs external
infrastructure.
