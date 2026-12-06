# Macksie v1.0 Finish-Line Engineering Plan

**Review date:** 2026-08-01  
**Reviewed snapshot:** `2abe5b1` (`main`, clean working tree, 86 commits ahead of `origin/main`)  
**v1.0 surfaces:** Linux desktop application and Android  
**Primary goal:** Launch a usable, private Macksie network  
**Security posture:** Maximum user privacy  
**Out of scope for v1.0:** Bootable Macksie OS image, Dame integration, all 18 Wards at full maturity

---

## 1. Executive decision

Macksie is closer to a credible private-network alpha than the Ward status labels suggest. The Keep already has substantial protocol, authorization, continuity, replication, federation, mesh, file, messaging, and testing foundations. The desktop application and Android application both reuse the Rust Core rather than reimplementing Kin independently. That is the correct foundation.

The project is **not ready for v1.0 yet** because the remaining work is concentrated at the most important boundaries:

1. authorization of COM key discovery;
2. local-token bootstrap and localhost trust;
3. identity and protected-account metadata exposed during discovery;
4. Android private-key storage and cleartext-network policy;
5. the unfinished identity-neutral Keep/node separation;
6. private Vault bytes stored without application-layer encryption;
7. incomplete production integration and real-device testing;
8. no CI or signed release pipeline.

The finish line should therefore be pursued in this order:

> **Protect the current work → close privacy/security gaps → establish the identity-neutral boundary → make one shared protocol contract work on desktop and Android → prove it on Maxwell, Scarlett, and Trinity → promote exactly eight Wards → cut a signed release.**

Do not spend the critical path on the OS image, Portal, Easter eggs, or thirteen simultaneous Ward launches.

### Planning range

A realistic planning range is **12–18 focused engineering weeks** with one integration owner and parallel agents working in isolated worktrees. This is an engineering range, not a promise. Identity-neutral extraction and real cross-surface testing dominate the uncertainty.

### Lightning assumption

Maxwell did not answer the final Lightning scope question. This plan therefore treats Lightning as a **conditional release feature**:

- the usable private network is the v1.0 gate;
- a minimal noncustodial Treasury rail may enter v1.0 only after the network release candidate is stable;
- otherwise Treasury moves to v1.1 without delaying v1.0.

No wallet seed, Lightning key, or Bitcoin key may be derived from Macksie identity keys.

---

## 2. Review basis and confidence

### Reviewed directly

The supplied bundle included current source and documentation from the repository, including:

- `core/src/`, `core/tests/`
- `core-ffi/src/`
- `android/app/src/`
- `linux-app/`
- `directory/src/`
- protocol and architecture documentation
- `scripts/prime-directive.sh`
- Git status, log, tracked-file list, and manifest

The JavaScript and shell entry points passed local syntax checks with `node --check` and `bash -n`.

### Not independently executed in this environment

This review environment does not contain Cargo or the Android build toolchain. I therefore did **not** independently rerun:

- `cargo fmt`
- `cargo clippy`
- `cargo test`
- Tauri packaging
- Gradle builds or Android instrumentation
- the prime-directive sweep

The reported 318 passing tests, zero Clippy warnings, and 27/27 prime-directive result are treated as supplied project evidence, not as tests rerun by this review.

### Security files omitted by the safe bundle

The bundle intentionally excluded filenames containing secret/token terms. These tracked files were therefore not reviewed:

- `core/src/platform_secret.rs`
- `android/app/src/main/java/com/macksie/home/AndroidKeySecretStore.kt`
- `android/app/src/main/java/com/macksie/home/MacksieTokens.kt`

The key-envelope v3 architecture appears in the retained code and documentation, but the actual platform-store implementations require a separate local security review before release.

---

## 3. Verified code-review findings

## 3.1 Strong foundations to preserve

- Kin has typed v1 capabilities and fail-closed authorization semantics.
- Grants and revocations are signed and persisted.
- Continuity and opaque-fragment replication are implemented as separate subsystems.
- The local HTTP API is bearer protected and now rate-limits failed authentication.
- The LAN listener has per-source rate limits. This means the briefing item saying the LAN listener has no rate limit is stale.
- Non-loopback LAN configuration is validated against TLS configuration.
- Pairing uses a short-lived one-time code, signed proof, expiration, and failure lockout.
- Federation and remote Vault requests use signed request structures.
- The desktop application uses a narrow Tauri command to proxy `/api/v1/*` calls with the local token.
- Android embeds the Rust Core through UniFFI, which is the right direction for one protocol implementation across surfaces.
- Revocation language correctly states that future access can be denied but previously received plaintext cannot be erased.
- The project has strong state-directory permission helpers and extensive tests.

These should be refactored, not replaced.

## 3.2 HIGH: COM key discovery cannot currently satisfy its own specification

`core/src/routes/com.rs` exposes:

- `GET /api/v1/com/key/{identity}` without a Kin authorization check;
- `GET /api/v1/com/key`, which lists every stored key publication.

The COM specification says lookup requires `com.key.read`, but `core/src/kin.rs` defines exactly nine v1 capabilities and does not contain `com.key.read`. Because unknown capabilities fail closed, simply adding a handler check is not sufficient. The protocol registry, migration behavior, caller authentication, tests, and both clients must be updated together.

This is the first code change on the critical path.

## 3.3 HIGH: the local bearer token is exposed by an unauthenticated page

The local router exempts the dashboard root from bearer authentication. The dashboard response injects the bearer token into JavaScript as `window.MACKSIE_AUTH_TOKEN`.

That protects against neither:

- another local OS user or process connecting directly to `127.0.0.1:7331`;
- a malicious process that reads the unauthenticated response;
- a process that binds the expected port before the desktop application starts.

Host validation, CSP, and DNS-rebinding defenses remain useful, but they do not make localhost a trustworthy principal. The desktop application already has a safer Rust-side token path, so the browser-token bootstrap should be removed.

## 3.4 HIGH: discovery reveals more identity metadata than maximum privacy permits

Before trust is established, LAN pairing information includes:

- identity;
- display name;
- device ID and name;
- device type;
- public key.

Mesh announcements include stable identity and device/key material. A passive observer on the same network can correlate a person and device over time.

For Scarlett, the public label “protected child” is not emitted, which is correct, but the stable named identity is still discoverable. Maximum privacy requires protected-account policy to force non-discoverability without publishing a “child” bit or another distinguishable marker.

## 3.5 HIGH: Android maintains a second exportable private key in SharedPreferences

`DeviceIdentity` in `MacksieClient.kt` generates a software Ed25519 key and stores its Base64 PKCS#8 private key in ordinary app `SharedPreferences`. This is separate from the embedded Core’s key-envelope protection.

For v1.0, there should not be two independent device-signing stacks with different protection levels. Remote signed requests should be produced by one protected device-key authority, preferably through the Rust Core/FFI boundary or a non-exportable Android Keystore key.

## 3.6 HIGH: Android permits global cleartext traffic

The manifest sets `android:usesCleartextTraffic="true"`, and the client accepts arbitrary `http://` or `https://` Core URLs. Loopback HTTP for the embedded Core is reasonable; non-loopback HTTP is not acceptable under the selected privacy posture.

Remote nodes must use TLS with explicit certificate or public-key pinning established during pairing.

## 3.7 HIGH: private Vault bytes are plaintext at the application layer

`FileStore::save` writes file bytes directly to `vault_files/<uuid>` with mode `0600`. Filesystem permissions are good, but this still leaves content readable to any process or administrator that can read the user’s storage or an unencrypted disk image.

For “maximum user privacy,” v1.0 must either:

1. require and verify full-disk/encrypted-volume protection as a documented deployment prerequisite; or
2. encrypt private Vault objects with per-object keys at the application layer.

The second option better matches the Kin design and existing replicator primitives. Public objects must remain logically separate from private ciphertext.

## 3.8 HIGH: the Keep remains identity-bearing and feature-heavy

Current `AppState` owns identity, device keys, pairing, messages, files, governance, Guild, Harp, Plaza, Portrait, notifications, moderation, and more. This conflicts with the stated identity-neutral direction and risks drifting toward the forbidden one-process monolith.

A big-bang rewrite would be dangerous. The correct path is a strangler extraction:

- define a versioned boundary;
- introduce an identity-node runtime that owns identity keys and personal content;
- move one domain at a time behind that boundary;
- retain compatibility adapters until desktop and Android have migrated.

## 3.9 MEDIUM: revocation truth is partly held in desktop localStorage

The desktop UI stores locally observed revocation state in `localStorage`. This is useful as a temporary UI cache, but it cannot be authoritative across devices, reinstallations, or repaired state.

The Keep/node API must expose authoritative grant status, revocation references, sync state, and uncertainty. The UI may cache it, but must never invent certainty.

## 3.10 MEDIUM: desktop process reuse trusts a listening port too early

The desktop application may reuse an existing process if TCP port 7331 accepts a connection. It should verify service identity, protocol version, and possession of the expected local credential before trusting that process.

A Unix-domain socket with peer credentials would be stronger on Linux. A minimum fix is an authenticated challenge bound to the expected token and instance ID.

## 3.11 MEDIUM: documentation has already drifted from code

Examples:

- LAN rate limiting now exists despite the open-issue list saying it does not.
- key-envelope v3 work appears to supersede the blanket “plaintext keys.json” description, although the omitted platform files still need review;
- the identity-neutral design is documented but not executed;
- Ward labels mix backend existence, UI maturity, and release readiness.

A generated capability/route/readiness inventory should replace manually repeated status prose.

## 3.12 Operational risk: current history is 86 commits ahead of origin

This is not a code defect, but it is an immediate project-continuity risk. Before substantial refactoring, push to a private remote or create a verified offline mirror and signed bundle.

---

## 4. Definition of Macksie v1.0

Macksie v1.0 is shippable when all of the following are true:

1. A packaged Linux desktop application and a signed Android APK use the same versioned Kin implementation.
2. Maxwell, Scarlett, and Trinity each run independent identities/nodes.
3. Relationships, grants, E2EE messages, photos, files, continuity, revocation, and offline repair work across those nodes.
4. Protected-child policy remains private and does not create a network-visible child flag or discovery fingerprint.
5. Storage authority, content access, and recovery authority are independently granted and independently testable.
6. No known HIGH-severity privacy or security gap remains.
7. Eight Wards meet the LIVE definition below.
8. CI gates every change and release artifacts are signed, checksummed, and rollback-capable.
9. The Keep no longer owns Maxwell-specific identity or content state as an architectural assumption.
10. Honest-state behavior is visible: offline, pending, stale, failed, and revoked are never represented as synced or certain.

### LIVE Ward definition

A Ward is LIVE only when it has:

- a non-placeholder desktop experience;
- an appropriate Android experience or a clearly intentional mobile subset;
- a real backend/API;
- Kin authorization where private or relationship-scoped;
- offline and error states;
- privacy review;
- end-to-end tests;
- export/backup behavior;
- user documentation.

A backend module existing in Rust is not enough to call a Ward LIVE.

---

## 5. Dependency graph

```mermaid
graph TD
    H00[H-00 Preserve history and freeze v1 contract]
    H01[H-01 Repair COM key authorization]
    H02[H-02 Replace localhost token bootstrap]
    H03[H-03 Private discovery and pairing]
    H04[H-04 Android key and transport hardening]
    H05[H-05 Identity-neutral Keep/node boundary]
    H06[H-06 Encrypted Vault and permission separation]
    H07[H-07 Authoritative revocation and honest sync]
    H08[H-08 Desktop production integration]
    H09[H-09 Android production integration]
    H10[H-10 CI, artifacts, supply-chain gates]
    H11[H-11 Three-person real-network deployment]
    H12[H-12 Eight-Ward release candidate]
    R10[V1.0 release]

    H00 --> H01
    H00 --> H02
    H00 --> H03
    H00 --> H04
    H00 --> H05
    H00 --> H10

    H01 --> H05
    H02 --> H08
    H02 --> H09
    H03 --> H08
    H03 --> H09
    H04 --> H09

    H05 --> H06
    H05 --> H07
    H05 --> H08
    H05 --> H09

    H06 --> H11
    H07 --> H11
    H08 --> H11
    H09 --> H11
    H10 --> H11

    H11 --> H12
    H12 --> R10
```

### Recommended execution waves

| Wave | Work | Parallelism |
|---|---|---|
| 0 | H-00, security review setup | One integration owner |
| 1 | H-01, H-02, H-03, H-04, CI skeleton | Parallel isolated worktrees |
| 2 | H-05 identity-neutral seam | One architecture owner, reviewed by security lane |
| 3 | H-06, H-07, desktop and Android adaptation | Parallel after interface freeze |
| 4 | H-08, H-09, complete CI and packaging | Parallel with shared E2E contract |
| 5 | H-11 real network, H-12 Ward promotion | Serialized release-candidate stabilization |

---

# 6. HIGH priority tasks — release blockers

## H-00 — Preserve the repository and freeze the v1 contract

**Effort:** S  
**Dependencies:** none

### Work

- Push the 86 local commits to a private remote or produce two verified offline mirrors.
- Tag the reviewed baseline, for example `v1-plan-baseline-20260801`.
- Record a route/capability/schema inventory generated from current source.
- Freeze v1 protocol rules before changing COM capability semantics.
- Give each agent a separate Git worktree and branch.
- Keep the existing rule: stage named files only; never `git add -A`.

### Acceptance criteria

- `git status` is clean on the integration branch.
- `git rev-parse HEAD` exists in at least two independent backups.
- Restoring the repository from one backup reproduces the same manifest hash.
- A checked-in v1 decision record states:
  - desktop application + Android are release surfaces;
  - OS image and Dame are out of scope;
  - protected-child status is private;
  - storage/content/recovery permissions remain separate;
  - no identity-derived Bitcoin keys;
  - no public Kin graph.

### Risk and mitigation

- **Risk:** parallel agents overwrite or accidentally stage each other’s work.  
  **Mitigation:** one worktree per task, small commits, integration owner, CI before merge.

---

## H-01 — Repair COM key authorization and capability drift

**Effort:** M  
**Dependencies:** H-00

### Work

1. Decide whether `com.key.read` is a v1 Kin capability.
2. Recommended decision: add a narrowly scoped `ComKeyRead` capability.
3. Define its resource scope:
   - exact identity;
   - exact device or relationship;
   - optional key epoch;
   - no wildcard in v1.
4. Add caller authentication that binds the request to a verified local device/identity rather than trusting body or path claims.
5. Gate `GET /api/v1/com/key/{identity}`.
6. Remove `GET /api/v1/com/key` or restrict it to the caller’s own publications and explicit administrative diagnostics.
7. Update desktop and Android clients.
8. Add migration behavior for ledgers created before the new capability.

### Acceptance criteria

- An authenticated caller without an accepted, active grant receives `403` without learning whether a target key exists.
- A caller with the exact capability and matching scope receives the current signed key publication.
- Expired, revoked, wrong-device, wrong-resource, and unknown-capability requests fail closed.
- Listing all identities’ key publications is impossible through the normal API.
- Response timing and status do not provide a practical identity-enumeration oracle.
- Unit, HTTP integration, cross-node, revocation, and migration tests pass.
- Protocol and implementation contain the same canonical capability list.

### Risk and mitigation

- **Risk:** key discovery becomes circular: a message grant is needed before the recipient key can be found.  
  **Mitigation:** relationship acceptance should carry or authorize the initial signed key publication; later rotations use `com.key.read` and key epochs.

---

## H-02 — Replace unauthenticated localhost token bootstrap

**Effort:** M  
**Dependencies:** H-00

### Work

- Stop embedding the bearer token in unauthenticated dashboard HTML.
- Make the Tauri command/IPC path the desktop application’s only normal API path.
- Prefer a Unix-domain socket with mode `0600` and peer-credential checks for Linux.
- If TCP loopback remains temporarily, require an authenticated instance challenge and bind it to the token file and expected process instance.
- Remove direct `connect-src http://127.0.0.1:7331` from CSP once no longer needed.
- Make standalone browser dashboard access an explicit opt-in development mode with a one-time session bootstrap, not the production default.

### Acceptance criteria

- An unauthenticated `GET /` response contains no token, credential, or reusable bootstrap secret.
- A different local Unix user cannot authenticate to the Keep.
- A malicious process binding port 7331 first is rejected by the desktop application.
- Token rotation invalidates old sessions and clients recover through a controlled rebootstrap.
- Browser-origin, DNS-rebinding, Host-header, CSRF, and direct-socket regression tests pass.

### Risk and mitigation

- **Risk:** removing the token from the page breaks the development dashboard.  
  **Mitigation:** provide a separate `macksie-core --dev-dashboard` flow with a short-lived one-time launch token.

---

## H-03 — Make discovery, mesh, and pairing private by default

**Effort:** L  
**Dependencies:** H-00

### Work

- Replace stable identity broadcasts with rotating, unlinkable discovery identifiers.
- Make pairing information generic until a local user explicitly starts a short pairing session.
- Reveal named identity and device metadata only after the joining device proves possession of the pairing secret and verifies the host fingerprint.
- Bind pairing to:
  - one session;
  - one intended node/device class where possible;
  - a TLS certificate/public-key fingerprint;
  - a short expiration and replay cache.
- Add a local policy engine:
  - protected accounts are never publicly discoverable;
  - no network-visible `child`, guardian, age, or protection flag;
  - adult users may explicitly opt into named LAN discovery.
- Keep Troll owner linkage entirely outside discovery and public payloads.

### Acceptance criteria

- A passive packet capture before pairing cannot recover or correlate named identities, display names, stable device IDs, or long-term public keys.
- Scanning pairing endpoints outside an active session reveals no named identity.
- Starting pairing produces a short-lived, single-use offer tied to the intended host fingerprint.
- Scarlett’s node is indistinguishable from any other non-discoverable private node; no child/protected bit appears anywhere on the wire, in Directory, logs, or UI exports.
- Maxwell may opt into named discovery without changing protocol behavior for Scarlett.
- Replay, downgrade, wrong-fingerprint, and relay/MITM tests fail closed.

### Risk and mitigation

- **Risk:** private discovery makes onboarding harder.  
  **Mitigation:** use QR codes containing address, ephemeral pairing ID, certificate fingerprint, and expiration; retain manual code entry as fallback.

---

## H-04 — Unify and harden Android device keys and transport

**Effort:** L  
**Dependencies:** H-00; coordinates with H-02 and H-03

### Work

- Remove the exportable pairing private key from ordinary `SharedPreferences`.
- Choose one device-signing authority:
  - preferred: Core device key accessed through narrow FFI signing calls; or
  - Android Keystore non-exportable signing key with a protocol-defined public-key format.
- Review the omitted `AndroidKeySecretStore.kt`, `MacksieTokens.kt`, and `platform_secret.rs` locally.
- Add migration:
  - detect legacy key;
  - establish a new protected key/device;
  - require re-pairing or signed key rotation;
  - securely delete legacy material where the filesystem permits.
- Replace global cleartext permission with a Network Security Config:
  - permit HTTP only to loopback for embedded Core;
  - require HTTPS for LAN/Tailscale/public addresses;
  - pin the certificate or transport key learned during pairing.
- Remove duplicate business logic from Kotlin as Core/FFI support becomes available.

### Acceptance criteria

- No reusable private signing key appears in SharedPreferences, logs, crash reports, backups, or exported app data.
- Remote non-loopback `http://` connections are rejected before transmitting identity or token material.
- A changed/untrusted TLS certificate requires explicit re-verification and cannot be silently accepted.
- Legacy installs migrate without losing identity data; device trust is re-established explicitly.
- Android process restart, device reboot, app upgrade, and key invalidation paths are tested.
- Security tests run on at least one physical Android device and one emulator.

### Risk and mitigation

- **Risk:** Android Keystore support varies by device.  
  **Mitigation:** support hardware-backed and software-backed Keystore, report the protection class honestly, and fail closed if no protected wrapping facility exists.

---

## H-05 — Execute the identity-neutral Keep/node refactor

**Effort:** XL  
**Dependencies:** H-00 and protocol decisions from H-01/H-03

### Target architecture

- **Keep:** transport, Kin verification, continuity, replication coordination, mesh/federation routing, health, and honest synchronization state.
- **Identity node:** identity keys, profile, relationships as personal state, content keys, messages, files, Ward data, and private policy.
- **Desktop/Android host:** presentation and platform integration; may run both processes locally, but they remain separate security/authority components.

### Staged work

1. Define versioned Rust traits and local API boundaries for identity signing, content storage, authorization queries, and event delivery.
2. Introduce a `macksie-node` runtime/crate that owns an identity state directory.
3. Move identity/key signing first.
4. Move profile and relationship-owned data.
5. Move messages/files/Ward stores in controlled increments.
6. Leave compatibility adapters in the existing Core routes during migration.
7. Make the Keep boot successfully with no named identity loaded.
8. Move Maxwell’s identity to a normal node VM only after export/restore and rollback drills pass.

### Acceptance criteria

- The Keep starts with no `identity.json`, personal signing key, profile, message database, or Vault content.
- Two identities can use one Keep transport without sharing identity authority or content keys.
- Compromise of the Keep alone cannot sign as Maxwell, Scarlett, or Trinity and cannot decrypt private Vault objects.
- Each identity node has an independent state root and export/restore path.
- Existing v1 API callers continue through a compatibility adapter during migration.
- The hard constraint against a one-process monolith is reflected in process and authority boundaries, not just module names.
- Maxwell’s identity can move to a clean VM and roll back to the prior node without ledger resurrection or identity fork.

### Risk and mitigation

- **Risk:** a big-bang extraction destabilizes all working routes.  
  **Mitigation:** strangler pattern, contract tests, one domain per commit series, compatibility adapter, and dual-run comparison before cutover.

---

## H-06 — Encrypt private Vault objects and prove permission separation

**Effort:** L  
**Dependencies:** H-05 boundary; may prototype earlier

### Work

- Give every private object a random content-encryption key.
- Encrypt bytes with an authenticated cipher before writing to Vault storage.
- Store only ciphertext, nonce, algorithm/version, and integrity metadata in the storage layer.
- Wrap content keys only for identities/devices holding the exact content-read grant.
- Keep backup fragment storage entirely separate from key envelopes.
- Keep recovery guardian participation separate from both storage and content access.
- Define rotation and revocation semantics honestly: rotation protects future ciphertext; it cannot erase plaintext already received.
- Migrate existing private files through a resumable, crash-safe process.

### Acceptance criteria

Three independent negative tests must pass:

1. A node with `backup.fragment.store` can store and return fragments but cannot identify filenames, decrypt content, or obtain object keys.
2. A holder of `files.resource.read` can decrypt only the exact authorized resource and gains no restore or guardian authority.
3. A holder of `recovery.guardian.participate` can participate in recovery but cannot read file content or impersonate the owner alone.

Additional criteria:

- Copying the Vault directory to another machine yields no readable private file bytes.
- Tampering is detected before plaintext is returned.
- Interrupted migration resumes safely and retains a verified rollback copy.
- Public objects are explicitly marked and never accidentally promoted from private ciphertext.
- File export produces user-readable data only after local authorization.

### Risk and mitigation

- **Risk:** losing object keys makes files unrecoverable.  
  **Mitigation:** versioned key envelopes, explicit recovery slots, tested export, and restore drills before deleting legacy plaintext.

---

## H-07 — Make revocation, synchronization, and uncertainty authoritative

**Effort:** M  
**Dependencies:** H-05

### Work

- Add an authoritative grant-status endpoint that returns:
  - active/revoked/expired/unknown;
  - relevant revocation reference;
  - last verified checkpoint;
  - sync freshness and pending state.
- Remove desktop `localStorage` as the source of truth for revocations.
- Use the same status contract in Android.
- Surface partitions and stale state explicitly.
- Ensure continuity tombstones prevent resurrection after restore or peer repair.

### Acceptance criteria

- Reinstalling either client reproduces grant state from signed ledger data, not browser/app cache.
- Revoked future actions fail after all relevant peers receive the revocation.
- An offline peer reports “not yet verified” rather than “active” when it lacks current state.
- Restoring an old backup cannot resurrect a tombstoned grant or object.
- The UI retains the warning that received plaintext cannot be remotely erased.

### Risk and mitigation

- **Risk:** users see confusing states during partitions.  
  **Mitigation:** use a small canonical vocabulary: Local, Pending, Verified, Stale, Offline, Rejected, Revoked.

---

## H-08 — Finish the Linux desktop application as a production host

**Effort:** L  
**Dependencies:** H-02, H-03, H-05, H-07

### Work

- Adapt the Tauri host to the identity-node/Keep boundary.
- Authenticate any pre-existing local service before reuse.
- Remove direct browser access to the token and unnecessary localhost CSP access.
- Add first-run flow:
  - create/import identity node;
  - configure protected platform key storage;
  - show recovery choices without conflating authorities;
  - pair another device through QR/fingerprint verification.
- Implement safe upgrade, migration, health diagnostics, export, and rollback.
- Make the desktop application usable windowed as well as fullscreen.
- Keep concept-art styling without hiding security state.

### Acceptance criteria

- Fresh install to first signed relationship completes without terminal commands.
- Packaged AppImage and `.deb` launch on a clean supported Fedora/Debian-family VM.
- A fake process on the expected local port is rejected.
- The application survives Keep/node restart and displays honest recovery state.
- No token or private key appears in the webview DOM, DevTools, URL, or logs.
- Upgrade from the current `0.0.1` state preserves data and supports rollback.

### Risk and mitigation

- **Risk:** fullscreen polish consumes time needed for reliability.  
  **Mitigation:** freeze the visual shell after accessibility/responsiveness pass; route remaining polish to LOW priority.

---

## H-09 — Finish Android as a real independent Macksie surface

**Effort:** XL  
**Dependencies:** H-02, H-03, H-04, H-05, H-07

### Work

- Make embedded Core/node mode the normal private mode.
- Define remote-node mode explicitly rather than silently mixing local-only and remote-capable repository methods.
- Add background constraints, reconnection, battery-aware sync, and notification behavior.
- Implement QR pairing, certificate pinning, grant/revocation UI, file/photo transfer, offline queue, and recovery flow.
- Decide whether HOME/launcher capability is experimental; do not let it block or destabilize the v1 app.
- Build a real instrumentation suite rather than relying on two pairing tests.

### Acceptance criteria

A signed release-candidate APK must pass on a physical phone:

- fresh identity/node start;
- pair with desktop and independent node;
- relationship accept/reject;
- grant exact capabilities;
- E2EE send/receive;
- photo and file upload/download with integrity verification;
- offline send, reconnect, and delivery;
- revocation enforcement;
- process kill/restart and device reboot;
- key recovery and failed-recovery negative cases;
- TLS pin mismatch rejection;
- upgrade from prior app data.

The app must clearly label features unavailable in remote mode instead of silently showing stale local data.

### Risk and mitigation

- **Risk:** embedded service behavior is killed by Android background policy.  
  **Mitigation:** foreground data-sync service only when needed, WorkManager for deferred work, explicit battery guidance, and tests on the older Motorola target.

---

## H-10 — Add CI, release artifacts, and supply-chain controls

**Effort:** L  
**Dependencies:** starts after H-00; evolves throughout

### Required CI lanes

### Core lane — every push/PR

- `cargo fmt --all -- --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test --all-targets`
- deny accidental `unsafe`, TODO/FIXME in release code, and generated route/capability drift
- three-node prime-directive smoke

### Desktop lane

- Rust format, Clippy, and tests
- JavaScript syntax/unit tests
- Tauri build for AppImage and `.deb`
- packaged-launch smoke test in a clean Linux VM/container with display support

### Android lane

- build Core FFI for `arm64-v8a` and `x86_64`
- regenerate UniFFI bindings and fail on unexpected diff
- Gradle lint, JVM tests, `assembleDebug`
- emulator instrumentation on at least one current API and one minimum-supported API
- retain APK artifact

### Nightly/weekly lane

- ten-node prime-directive sweep
- real desktop-package + emulator APK interop
- dependency advisories and license policy
- fuzz/property tests for parsers, signed requests, continuity, and migrations
- backup/restore and corruption drills

### Release lane

- signed tag
- reproducible build metadata
- SBOM
- checksums and signatures
- signed APK and Linux artifacts
- migration test matrix
- staged update channel and rollback artifact

### Acceptance criteria

- Main cannot receive a release commit unless required lanes pass.
- CI contains no production key, identity, wallet seed, or runtime state.
- A release manifest binds source commit, protocol version, artifact hashes, SBOM, and migration version.
- A clean machine verifies artifact signatures before install.
- The project can reproduce or explain every binary dependency.

### Risk and mitigation

- **Risk:** Android/Rust matrix makes CI slow and expensive.  
  **Mitigation:** fast per-commit lanes, cached toolchains, and full device/network drills nightly or on release candidates.

---

## H-11 — Prove the real three-person network

**Effort:** L  
**Dependencies:** H-01 through H-10

### Topology

- **Maxwell:** flagship desktop application plus Android device.
- **Scarlett:** independent protected identity node on the Debian VM; private policy, no public protection label.
- **Trinity:** independent adult identity on the low-powered Fedora laptop.

This topology must not rely on family-only shortcuts. Scarlett's protection is account policy; Trinity proves arbitrary adult relationships.

### Acceptance criteria

Run a written, recorded acceptance drill:

1. Install each node from release artifacts.
2. Create/import identities without editing JSON by hand.
3. Discover/pair through privacy-preserving flows.
4. Maxwell and Scarlett establish only intended grants.
5. Trinity joins independently and cannot infer Scarlett's protected status.
6. Exchange E2EE messages, one photo, and one Vault file.
7. Disconnect each node in turn; queue changes; reconnect and converge.
8. Revoke a grant; prove future access is denied on every surface.
9. Corrupt or remove one replica; repair from continuity/replication without resurrection.
10. Export and restore one identity node to a clean VM.
11. Capture network traffic and verify no plaintext content, child flag, Troll-owner link, bearer token, or storage key appears.
12. Run for seven consecutive daily-driver days with no data-loss or manual-database intervention.

### Risk and mitigation

- **Risk:** Tailscale masks ordinary-network problems.  
  **Mitigation:** test LAN, Tailscale, internet interruption, and complete offline/reconnect separately; do not make Tailscale protocol-mandatory.

---

## H-12 — Promote exactly eight Wards and cut a release candidate

**Effort:** XL, but bounded by strict Ward definitions  
**Dependencies:** H-11

### Recommended v1 LIVE Wards

| Order | Ward | v1 purpose |
|---:|---|---|
| 1 | Manor | identity home, node status, trusted people/devices, entry point |
| 2 | Herald | E2EE direct messaging and device communication |
| 3 | Portrait | private/shared photos and albums |
| 4 | Vault | encrypted personal files and exact grants |
| 5 | Sanctuary | backup, continuity, restore, and honest recovery status |
| 6 | Beacon | private nearby/offline discovery and emergency/degraded-network state |
| 7 | Plaza | small-network posts/comments with explicit visibility and blocking |
| 8 | Harp | owned music/podcast playback and publication metadata |

### Preview/Beta in v1

- Court
- Guild
- Melee
- Sentinel
- Chronicle
- Forge

Preview Wards must be clearly labeled and must not make security or durability promises they do not meet.

### Post-v1 by default

- Ivy
- Patronage
- Faire
- full Treasury
- Portal
- OS image

### Acceptance criteria

- All eight LIVE Wards satisfy the LIVE definition in section 4.
- No generic placeholder remains inside a LIVE Ward.
- A Ward readiness matrix is generated and checked into release documentation.
- Preview Wards are isolated so failure cannot weaken Keep/Kin security.
- Release notes accurately separate LIVE, Preview, and future work.

### Risk and mitigation

- **Risk:** “eight LIVE Wards” becomes eight shallow demos.  
  **Mitigation:** promote by acceptance evidence, not by status label; reduce scope within a Ward rather than calling a placeholder LIVE.

---

# 7. MEDIUM priority tasks — required hardening and operational maturity

## M-01 — Apply and test systemd sandboxing

Add the proposed sandbox directives only after compatibility tests. Include `UMask=0077`; consider `ProtectProc=invisible`, restricted address families, and explicit read/write paths. Remove production `RUST_BACKTRACE=1`; support an opt-in diagnostic mode instead.

**Acceptance:** service starts on Fedora and Debian targets, can access only required state and sockets, and fails closed when attempting writes elsewhere.

## M-02 — Perform hostile-LAN route and metadata audit

Build a route inventory with authentication mode, rate class, data classification, maximum body size, replay behavior, and privacy response. Test every LAN route as an untrusted peer.

**Acceptance:** no route relies on “home LAN is trusted”; limits are bounded by IP and global resource ceilings; unauthenticated errors do not enumerate identities or resources.

## M-03 — Add durable export, migration, and rollback tooling

Create one versioned export format for identity-node state, signed metadata, encrypted objects, ledger/checkpoints, and human-readable manifest. Do not export platform secrets blindly.

**Acceptance:** clean-machine restore verifies hashes/signatures, preserves revocations/tombstones, and can be rolled back before destructive migration.

## M-04 — Establish Trinity's low-resource performance budget

Initial release targets:

- Keep idle RSS: target ≤ 75 MiB
- identity node idle RSS: target ≤ 100 MiB
- full desktop application idle RSS: target ≤ 300 MiB on the 4 GB laptop
- idle sustained CPU: target < 5%
- cold usable startup: target ≤ 8 seconds on the Celeron/eMMC laptop
- installed desktop footprint: target ≤ 600 MiB excluding user media

These are starting gates and should be measured, not guessed.

**Acceptance:** a repeatable benchmark report from Trinity's laptop meets targets or documents an approved exception with a remediation task.

## M-05 — Make network and synchronization state observable without surveillance

Use structured local logs with redaction, bounded retention, no content, no public social graph, and no Troll-owner mapping. Expose a local diagnostic bundle that the user explicitly exports.

**Acceptance:** a support bundle contains versions, health, queue counts, and redacted errors but no bearer tokens, private keys, plaintext content, child flag, contact graph, or wallet secret.

## M-06 — Reconcile documentation with generated code inventories

Generate:

- route list;
- capability list;
- Ward readiness matrix;
- state-file permission inventory;
- protocol/schema versions;
- current test counts.

**Acceptance:** CI fails when canonical source and generated documentation drift.

## M-07 — Directory privacy and availability hardening

Directory entries must contain only opt-in public metadata and signed transport references. Directory outage must not prevent existing trusted peers from communicating through cached/known routes.

**Acceptance:** private identities do not appear; stale entries expire; poisoned entries fail signature/fingerprint checks; existing relationships work during directory outage.

## M-08 — Update and release safety

Add signed update metadata, staged channels, migration preflight, automatic local backup before migration, and one-click rollback where practical.

**Acceptance:** interrupted update leaves either old or new valid state, never a half-migrated identity.

## M-09 — Lightning privacy spike after network RC

Implement a minimal noncustodial adapter, preferably NWC or a BTCPay-compatible connection, with no custody and no identity-key derivation. Start with Harp tipping/streaming only.

**Acceptance for inclusion in v1.0:** wallet connection can be removed; payment metadata is minimized; no seed enters Macksie; send/receive failures are honest; threat review passes. Otherwise ship in v1.1.

---

# 8. LOW priority tasks — do not block v1.0

- Build Portal as a sandboxed browser only after a separate web-content threat model.
- Add the Dame overlay only as an external integration point; no private Dame state enters Kin or the Keep.
- Add year-3002 Chronicle Easter egg and system-bar tooltip.
- Remove stale backup files after a verified archive is created.
- Tighten historical Ward labels and prose.
- Expand Court, Guild, Melee, Sentinel, Chronicle, and Forge from Preview to LIVE after v1.
- Build Ivy, Patronage, Faire, and full Treasury.
- Continue the bootable Macksie OS image as a separate future project.
- Add advanced theming and concept-art polish that does not affect accessibility or privacy.

---

## 9. Required test expansion beyond the current suite

## 9.1 Authorization and protocol properties

- Property tests for every capability/resource/device/time combination.
- Unknown capability, unknown version, malformed constraint, and duplicate-event tests.
- Grant/revocation commutativity and causal-reference tests.
- COM key lookup enumeration-resistance tests.
- Tests proving no delegation or wildcard behavior enters v1 accidentally.

## 9.2 Permission-separation matrix

Create a table-driven suite where each principal receives exactly one of:

- fragment storage;
- content read;
- restore assist;
- guardian participation.

Every unauthorized cross-action must fail.

## 9.3 Privacy tests

- Packet captures for discovery, pairing, messaging, file transfer, and sync.
- Protected-account tests that search serialized payloads/logs for child/protection markers.
- Troll tests that prove named-owner linkage never enters public APIs or logs.
- Local multi-user tests against localhost/Unix socket.
- Directory opt-in and metadata-minimization tests.

## 9.4 Adversarial network tests

- hostile LAN flood by route class;
- replay and delayed replay;
- TLS downgrade and certificate substitution;
- malicious directory entry;
- split-brain and stale peer;
- clock skew;
- reordered/duplicated UDP announcements;
- partial file upload and oversized body;
- slowloris and connection exhaustion within practical limits.

## 9.5 Continuity and recovery tests

- kill process at every durable-write boundary;
- corrupt index but retain ciphertext;
- lose one and two fragments;
- restore old snapshot containing revoked state;
- key epoch rotation during offline period;
- guardian refusal/unavailability;
- wrong recovery secret and malicious guardian;
- export from desktop and restore on clean VM.

## 9.6 Cross-surface contract tests

Run the same black-box scenario against:

- native Keep/node binary;
- packaged desktop application;
- Android embedded Core on emulator;
- Android physical device.

The protocol result must match even when presentation differs.

## 9.7 UI and accessibility tests

- keyboard-only desktop operation;
- screen-reader labels and contrast;
- narrow-window and small-phone layouts;
- clear offline/pending/revoked states;
- no sensitive values in DOM, clipboard, screenshots, notifications, or logs by default.

---

## 10. Dependency and branch ownership for the AI swarm

| Lane | Primary ownership | Must not independently redefine |
|---|---|---|
| Core security | COM auth, token bootstrap, LAN/privacy, crypto storage | capability semantics without protocol review |
| Protocol/docs | capability registry, schemas, threat model, generated docs | implementation claims not backed by tests |
| Desktop | Tauri host, packaging, Ward UI | token/identity shortcuts in JavaScript |
| Android | Keystore/FFI, network policy, app lifecycle, instrumentation | duplicate Kin authorization rules in Kotlin |
| Integration | identity-neutral extraction, E2E harness, release branch | broad UI polish or unrelated Wards |

### Merge rules

- One task, one worktree, one branch.
- Rebase on integration branch before review.
- Stage named files only.
- Each security-sensitive merge requires:
  - implementation tests;
  - protocol/doc update;
  - threat-model note;
  - negative test;
  - rollback note.
- Do not call a task complete because code compiles; its acceptance criteria must pass.

---

## 11. Risk register

| Risk | Severity | Mitigation |
|---|---|---|
| Identity-neutral refactor becomes a rewrite | Critical | Strangler boundary, compatibility adapters, one domain at a time |
| Protected-child privacy leaks through discovery metadata | Critical | Rotating anonymous discovery IDs, no child flag, packet-capture gate |
| Localhost treated as trusted | High | Unix socket/peer credentials or authenticated instance challenge |
| Android key migration loses device trust | High | New-device rotation flow, explicit re-pairing, migration backup |
| Vault encryption loses keys or data | High | resumable migration, recovery slot test, rollback copy, hash verification |
| Parallel agents corrupt shared work | High | separate worktrees, narrow staging, integration owner, remote backup |
| Eight-Ward target creates shallow demos | High | evidence-based LIVE definition and readiness matrix |
| CI cannot reproduce Android/Tauri builds | Medium | pinned toolchains, cached dependencies, documented offline build inputs |
| Trinity's laptop cannot run full stack acceptably | Medium | performance budget, optional Ward loading, profile-guided optimization |
| Directory becomes a central identity provider | High | signed opt-in metadata only; identities and trust remain node-owned |
| Lightning expands custody/privacy scope | High | conditional v1 feature, noncustodial adapter, no seed/key derivation |
| Logs become surveillance data | High | local-only redacted structured logs, bounded retention, explicit export |
| Revocation UI overpromises erasure | High | canonical honest wording and tests across all surfaces |

---

# 12. v1.0 readiness checklist

## Source and governance

- [ ] Reviewed commit is pushed/mirrored in two places.
- [ ] Release branch is clean and tagged.
- [ ] All hard constraints appear in a checked-in architecture decision record.
- [ ] Dame remains a separate product and no private Dame state enters Macksie/Kin.
- [ ] The product is described as a desktop application, not a desktop OS.

## Kin and authorization

- [ ] COM key lookup is capability-gated and non-enumerable.
- [ ] Canonical capability registry and protocol documents match.
- [ ] No wildcard or delegation exists in protocol v1.
- [ ] Storage, content, restore assistance, and guardian participation are independently tested.
- [ ] Revocation denies future use but never claims to erase received plaintext.
- [ ] Troll owner linkage is absent from public interfaces.

## Privacy and identity

- [ ] Keep is identity-neutral and can boot without personal identity state.
- [ ] Identity nodes own personal keys, content, and policy.
- [ ] Protected-child status is private local policy only.
- [ ] Passive discovery does not reveal stable named identities by default.
- [ ] Pairing is explicit, ephemeral, fingerprint-bound, and replay-resistant.
- [ ] Directory contains only signed, opt-in public metadata.
- [ ] Local logs and diagnostic bundles contain no secrets or private graph.

## Cryptography and storage

- [ ] Android device keys are protected by the platform store and are not in SharedPreferences.
- [ ] Platform secret implementations have received local code review.
- [ ] Private Vault content is encrypted at rest or an approved encrypted-volume prerequisite is enforced.
- [ ] Backup peers never receive content keys.
- [ ] Identity keys and Bitcoin/Lightning keys are independent.
- [ ] Key migration, rotation, recovery, and wrong-secret cases pass.

## Network security

- [ ] Non-loopback Android connections require pinned TLS.
- [ ] Local API no longer emits bearer token in unauthenticated HTML.
- [ ] Desktop validates an existing local service before reuse.
- [ ] Every LAN route has a documented auth mode, rate class, size limit, and replay policy.
- [ ] Hostile-LAN, MITM, replay, and flood tests pass.
- [ ] Tailscale is optional transport, not a protocol dependency.

## Desktop application

- [ ] AppImage and `.deb` are built and signed.
- [ ] Clean install and first-run onboarding require no terminal commands.
- [ ] Fullscreen and windowed modes work.
- [ ] No secret appears in webview DOM, URL, logs, or DevTools.
- [ ] Upgrade, migration, export, and rollback pass.
- [ ] Accessibility baseline passes.

## Android

- [ ] Signed APK builds from CI.
- [ ] Physical-device and emulator test matrices pass.
- [ ] Embedded and remote modes have explicit capabilities and honest errors.
- [ ] Background sync survives process death/reboot within Android policy.
- [ ] QR/fingerprint pairing and TLS pinning pass.
- [ ] Legacy key migration is tested.
- [ ] HOME/launcher behavior is either production-ready or clearly experimental and removable.

## Continuity and recovery

- [ ] Continuity checkpoint/tombstone tests pass under crash and stale restore.
- [ ] Opaque 2-of-3 fragment recovery passes with no storage-peer decryption.
- [ ] Clean-VM identity restore passes.
- [ ] Old snapshots cannot resurrect revoked grants/content.
- [ ] Recovery documentation clearly separates storage, content, and guardian powers.

## Real network

- [ ] Maxwell desktop and Android run release candidates.
- [ ] Scarlett runs an independent private node.
- [ ] Trinity runs an independent node on the 4 GB Celeron laptop.
- [ ] Relationship, message, photo, file, offline/reconnect, and revocation drills pass.
- [ ] Seven-day daily-driver soak completes without data loss.
- [ ] Packet capture reveals no plaintext, child flag, private graph, or secrets.
- [ ] Trinity's performance budget is met or formally accepted with remediation.

## Wards

- [ ] Manor is LIVE.
- [ ] Herald is LIVE.
- [ ] Portrait is LIVE.
- [ ] Vault is LIVE.
- [ ] Sanctuary is LIVE.
- [ ] Beacon is LIVE.
- [ ] Plaza is LIVE.
- [ ] Harp is LIVE.
- [ ] Every other Ward is accurately marked Preview or Future.
- [ ] No placeholder is marketed as LIVE.

## CI and release

- [ ] Core, desktop, and Android required CI lanes pass.
- [ ] Full nightly network drill passes.
- [ ] Desktop + Android runtime interoperability has no skip.
- [ ] SBOM, checksums, signatures, and release manifest are published.
- [ ] Migration from `0.0.1` data passes.
- [ ] Rollback artifact and procedure are verified.
- [ ] No known HIGH-severity issue remains.

---

## 13. First ten execution tickets

These are the recommended immediate tickets for the swarm:

1. **Back up and push HEAD; tag the planning baseline.**
2. **Write the v1 threat model and protocol decision for `com.key.read`.**
3. **Implement and test COM key lookup authorization; remove unrestricted key listing.**
4. **Remove bearer-token injection from unauthenticated dashboard HTML.**
5. **Design rotating anonymous discovery and fingerprint-bound QR pairing.**
6. **Replace Android SharedPreferences signing key and restrict cleartext to loopback.**
7. **Create the identity-node/Keep interface crate and boot an empty neutral Keep.**
8. **Add CI skeleton for Core, desktop, Android, and generated contract drift.**
9. **Add authoritative grant/revocation/sync-status endpoint.**
10. **Build the first packaged desktop-to-APK E2E scenario: relationship → grant → encrypted message → revoke.**

Ticket 10 is the first meaningful finish-line demonstration. It should run against actual packaged surfaces, not direct test clients.

---

## 14. Final recommendation

Do not measure progress by line count, number of modules, or number of concept screens. Measure it by one increasingly complete proof:

> Maxwell installs the desktop application, Scarlett and Trinity run independent private nodes, Maxwell’s Android device joins through a fingerprint-verified flow, narrow Kin grants authorize real actions, encrypted data survives disconnection and repair, revocation behaves honestly, and no observer learns more than each person chose to reveal.

When that proof works for eight genuinely LIVE Wards, under CI, from signed artifacts, Macksie v1.0 is ready.
