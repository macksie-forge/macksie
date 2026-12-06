# Macksie Core security model

Status: active hardening; not yet approved for hostile-network deployment  
Last reviewed: 2026-08-01

This document describes controls present in the repository. It is not a claim
that a locally running or deployed node is secure unless the matching release
checks have been executed on that exact build and configuration.

## Protected assets

- identity and device signing keys;
- content-exchange private keys;
- Kin relationships, grants, revocations, and continuity records;
- private messages and Vault content;
- local bearer tokens and recovery material.

Storage, content access, restoration, and recovery are distinct permissions.
Possessing a backup fragment does not grant a content key. Revocation denies
future access and cannot erase plaintext already received.

## Trust boundaries

### Local API — `127.0.0.1:7331`

The dashboard HTML and health probes are public to the local machine. Every
other route requires the bearer token stored in the Core state directory.
Tokens are generated randomly, stored at `0600`, compared exactly, rotatable,
and invalidated without a grace period. Production HTML does not embed the
long-lived token. Before exemptions are evaluated, the listener
rejects every `Host` except a literal loopback address or `localhost`, closing
the DNS-rebinding path to that token. Token-bearing HTML is `no-store`. Each
HTML response receives a fresh CSP nonce; only nonce-bearing scripts and styles
execute, framing and base-tag rewriting are denied, and MIME sniffing and
referrer propagation are disabled. LAN HTML uses a separate handler and never
receives the local token bootstrap.

The IPTV page is authenticated and receives a separate, random, 30-minute
HttpOnly/SameSite cookie scoped only to the catalog POST route. It does not
authorize other Core APIs. Provider credentials are submitted for the catalog
request and are not persisted by Core; the browser remembers only the server
and username. A chosen stream URL necessarily includes provider credentials
for playback and is handed to the browser or Android player only after the
user selects a stream. Provider CORS and stream-format restrictions can still
prevent browser playback.

An exact allowlist of federation inbox routes remains token-exempt because
their objects carry independent signatures verified against Directory
identities. There is no prefix exemption: outbound federation and any future
route require the bearer token unless deliberately reviewed and added.
Exemption is not authority: malformed, unknown, stale, replayed, or wrongly
addressed objects must still fail closed in their owning module.

### LAN API — configured port, normally `7332`

There is no shared LAN bearer secret. A route is exposed only when it has one
of these narrower authorization mechanisms:

- signed trusted-device request with freshness and replay checks;
- signed Core-to-Core object resolved against the Directory;
- signed mesh/protocol envelope;
- short-lived pairing ceremony with attempt lockout;
- deliberately public read-only state.

Plaza is read-only on LAN. Anonymous callers cannot ask the owner's Core to
create or sign topics, posts, comments, or troll signals. Public remote Plaza
submission requires a future signed-object protocol and is not approximated
with an unsigned HTTP write.

Observed mesh peers, sibling addresses, capability discovery results, and the
optional IPTV provider adapter are local-only. The LAN listener exposes signed
Beacon announcements and protocol envelopes, not an enumerable relationship
or topology graph. IPTV resolution is pinned to the complete public-address
set that passed private/loopback filtering, and redirects are disabled before
owner-supplied provider credentials are sent.

Every LAN request is also subject to a bounded, per-source fixed-window
limiter derived from the accepted socket address rather than a spoofable HTTP
header. Pairing and Vault uploads have tighter budgets than signed federation
traffic. An unavailable source address or a full source table fails closed;
limited responses include `429` and `Retry-After`.

When `lan_tls_certificate_path` and `lan_tls_private_key_path` are configured,
the LAN listener is served directly by rustls, advertises `https://`, derives
the leaf certificate's SHA-256 fingerprint, and publishes that fingerprint in
the device-signed Directory v2 registration. Partial TLS configuration,
certificate/key parse failures, HTTPS/public-address mismatches, and
TLS-without-LAN configurations fail startup. Plaintext LAN mode is restricted
to loopback; a non-loopback listener without TLS fails startup.

Directory-resolved outbound delivery constructs a per-peer rustls client from
the identity-signed fingerprint. HTTPS without a pin, HTTP with a pin, a leaf
certificate mismatch, and handshake-signature failure all fail closed, with
no plaintext retry. This covers Com federation and queued Kin relationship,
grant, and revocation delivery. Beacon v2 binds the same fingerprint into its
signed local announcement and reconstructs an HTTPS peer; legacy Beacon v1
HTTP peers are refused unless they resolve to loopback.

### Filesystem

Core establishes its state directory at `0700`, repairs direct child files to
`0600`, and uses the shared private writer for identity, device, config, mesh
cache, encrypted backup export, and restore paths. Cryptographic stores also
open their files explicitly at `0600`. The production service uses `UMask=0077`.

### Process service

The deployable user service removes production backtraces and enables
`NoNewPrivileges`, `PrivateTmp`, protected system/home views, kernel-control
protections, restricted address families, and an explicit writable state
directory. The OS image runs a stricter dedicated-user unit.

## Current cryptographic controls

- Ed25519 signatures bind Kin, federation, mesh, governance, and protocol
  evidence to exact canonical fields.
- X25519-derived message encryption keeps Com plaintext out of Core-to-Core
  transport and recipient storage.
- E2EE content type is covered by the federation signature, preventing
  ciphertext from being relabeled as ordinary displayable text.
- Kin Glass receipts bind authorization input, outcome, evidence, evaluator,
  time, and permanent limitations into a signed portable explanation.
- Continuity fragments are compressed before encryption; storage fragments
  do not contain their content key.
- New identity backups use bounded Argon2id and AES-256-GCM with protocol,
  identity, and creation time bound as authenticated data. Legacy v1 backups
  remain importable, but new exports never use their older KDF. Backup
  passwords come from hidden terminal input or a process secret provider,
  never command-line arguments.
- Device keys use a v3 AES-256-GCM payload envelope with separate platform and
  recovery wrapping slots. Linux desktop uses Secret Service; Android uses a
  non-exportable Android Keystore key; Macksie OS receives a unique per-install
  random secret through a systemd credential. Supplying a host credential
  migrates legacy plaintext atomically without rotating signing or exchange
  identity. Replacement-device restore must use the independent recovery slot
  to rebind the platform wrapper before startup can claim success.
- Directory registration v2 binds an HTTPS address, normalized SHA-256 TLS
  certificate fingerprint, and monotonic registration time into the device's
  Ed25519 signature. New v1 registrations, signed-state rollback, conflicting
  equal-time updates, noncanonical identities, and stale endpoints fail
  closed. Durable state is written owner-only by fsync plus atomic rename.
- A production Directory accepts a first registration only when the identity's
  public Ed25519 key was provisioned by the operator. Identity-wide key
  continuity prevents a hostile new device ID from taking over the name.
  Startup revalidates every persisted record against that same trust file and
  refuses foreign keys, unprovisioned identities, duplicate device records,
  malformed endpoints, and missing protocol-v2 pins.
  Disposable isolated labs may explicitly opt into TOFU. Independent device
  keys require a future signed delegation and revocation protocol; they are
  not inferred from device IDs.
- Sibling endpoint discovery is a fresh identity-signed POST by a currently
  registered device. Device/address topology is not available through a
  public GET, and live entries expire after 15 minutes without renewal.
- Beacon v3 signs each node's independently configurable UDP relay port and
  optional TLS pin. Discovery uses a reusable shared broadcast socket, so
  multiple Cores can coexist on one host without sharing a relay listener.
  Legacy Beacon v1/v2 announcements remain verifiable with their fixed relay
  default.

## Open findings

| Severity | Finding | Required closure evidence |
| --- | --- | --- |
| HIGH | The pinned TLS implementation is complete in source, including Beacon v2 and signed certificate rotation, but its real-listener correct-pin/wrong-pin/plaintext integration test cannot execute in the current socket-restricted sandbox. | Run the existing TLS integration test on a normal host/CI and retain its evidence in the release sweep. |
| HIGH | Core now uses a v3 AES-256-GCM envelope with a random data key and independent bounded-Argon2id platform/recovery wrapping slots. Android uses non-exportable Android Keystore AES, desktop uses Secret Service, and Macksie OS uses a unique systemd credential plus mandatory recovery rebind on replacement-device import. In-process recovery and OS credential/migration tests pass, but hardware/keyring instrumentation has not run. | Run Linux Secret Service, Macksie OS VM restore, and Android Keystore/recovery instrumentation on real hosts; retain exported-backup restore-and-rebind evidence; then perform an explicitly authorized live migration. |
| MEDIUM | General private Portrait albums, exact grant/revoke UI, and an identity-signed E2EE read endpoint now exist. An in-process full data-path test proves exact private bytes, recipient-only decryption, and post-revocation denial, but the complete two-host drill has not run outside the socket-restricted sandbox. | Two real hosts prove encrypted read, wrong identity/device/album denial, revocation denial, replay denial, and the honest prior-copy warning. |
| MEDIUM | Directory's bounded limiter uses the actual socket peer and intentionally ignores spoofable forwarding headers. Behind the required loopback reverse proxy, the proxy is the peer, so public per-client limiting must exist at that edge. The current bind-mounted container also remains root pending an ownership-safe migration. | Configure and test reverse-proxy request limits with direct container access impossible; back up Directory state, migrate its volume ownership, and prove a fixed non-root runtime can persist and reload registrations. |

Because two HIGH release gates remain, P3 security hardening is **not complete** and
the public release gate must remain closed.

## Validation currently present

- local bearer bypass and rotation integration tests;
- per-response nonce CSP and hardened HTML header tests, including no-store
  token HTML, a loopback-only Host gate, and proof that LAN HTML never receives
  the local bearer bootstrap;
- Android's embedded Core obtains its loopback bearer through the in-process
  UniFFI boundary; the client attaches it only to the exact embedded URL and
  never sends it to a configured remote Core;
- owner-only token/key/state permission tests;
- encrypted device-key migration/creation tests proving stable signing and
  exchange identities, bounded Argon2id costs, atomic `0600` replacement,
  locked startup without a secret, and rejection of wrong secrets or tampered
  ciphertext;
- bounded systemd-credential loading, stable per-install OS credential/TLS
  generation, and host-credential migration tests that preserve both public
  keys;
- LAN Plaza anonymous-write regression test (requires normal loopback socket
  permission and runs in CI/host environments);
- exact local federation exemption, DNS-rebinding Host, private LAN topology,
  and local-only IPTV route regression tests;
- signature tamper, wrong-key, freshness, and replay tests across modules;
- per-source LAN limiter tests covering pairing, upload, federation, general
  budgets, independent sources, window reset, bounded-memory failure, and a
  real-listener `429`/`Retry-After` integration test for host/CI runs;
- TLS material/configuration tests plus a real-listener host/CI test proving
  HTTPS succeeds, a wrong fingerprint fails the handshake, and plaintext
  fails on the same TLS port;
- exact album/device grant separation, persistent album permission, signed
  cross-identity request tamper, recipient-key binding, recipient-only
  decryption, Core-enforced private-image selection, exact content, and
  post-revocation denial tests;
- storage/access/recovery separation tests;
- Dame/Core protocol-boundary check.

Run before a security review:

```sh
cd core
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
cd ..
bash scripts/check-dame-protocol-boundary.sh
systemd-analyze verify deploy/macksie-core.service
```

The Prime Directive readiness sweep is additional functional evidence, not a
substitute for closing the findings above.
