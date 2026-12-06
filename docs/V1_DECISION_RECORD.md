# Macksie v1 Decision Record

**Frozen at baseline:** `v1-plan-baseline-20260801` (commit `2abe5b1`)
**Authoritative plan:** `docs/V1_FINISH_LINE_ENGINEERING_PLAN.md`
**Ratified:** 2026-08-01 by Maxwell

---

## Scope

### In v1.0

- Linux desktop application (Tauri, embedding the Rust Core)
- Android application (Kotlin, embedding the Rust Core via UniFFI)
- Kin protocol v1 (typed capabilities, fail-closed, no delegation, no wildcard)
- Eight LIVE Wards: Manor, Herald, Portrait, Vault, Sanctuary, Beacon, Plaza, Harp
- Six Preview/Beta Wards: Court, Guild, Melee, Sentinel, Chronicle, Forge
- Cross-node relationships, grants, E2EE messages, photos, files, continuity,
  revocation, offline repair across Maxwell + Scarlett + Trinity

### Out of v1.0

- Bootable Macksie OS image (separate future project)
- Dame integration (separate private AI product, not a Ward)
- The four remaining placeholder Wards: Ivy, Patronage, Faire, full Treasury
- Portal (sandboxed browser)
- Easter eggs (year-3002 Chronicle, Dame overlay, system-bar tooltip)
- Advanced theming beyond accessibility baseline
- Lightning integration (conditional — enters v1.0 only after network RC is
  stable, otherwise v1.1)

---

## Release surfaces

- **Surface 1:** Packaged Linux desktop application (AppImage + `.deb`)
- **Surface 2:** Signed Android APK

The Keep runs inside both surfaces as an embedded binary. It is the same
Rust code in both cases. Kin is a single implementation, not two.

---

## Hard constraints (never violate in v1 or later)

1. Kin never becomes: public social graph, central identity provider,
   master family key, surveillance/reputation DB, one-process monolith,
   blockchain with personal content, PoW/token required to communicate,
   storage botnet, or a promise that revocation erases received plaintext.
2. Storage authority / content access / recovery authority are THREE
   SEPARATE permissions. A backup-storage node never gets file keys.
3. Protected-child status is private account policy, never a public label.
   No network-visible child/protection flag, no discovery fingerprint.
4. Troll mode = pseudonymous; owner link never public.
5. Compression before encryption; no cross-identity convergent encryption.
6. No Bitcoin or Lightning key derived from Macksie identity keys.
7. Dame is OUTSIDE Macksie Core, Kin, the Ward system, protocol
   governance, security coordination, and protocol task assignment. Her
   private state must not enter Macksie or Kin.
8. Macksie is a **desktop application** that functions as an OS, NOT an
   actual OS. The `os/` project is a separate future goal. Always say
   "desktop application" not "desktop OS".
9. No identity is required to run the Keep. The Keep is identity-neutral;
   identity lives on nodes that USE the Keep.
10. Revocation denies future access; it cannot erase already-received
    plaintext. UI and documentation must state this honestly.

---

## Protocol decisions (Kin v1)

### Capability registry (10 capabilities, frozen)

```
com.message.send
com.message.receive
com.key.read
presence.read
pic.album.read
pic.album.contribute
files.resource.read
backup.fragment.store
backup.restore.assist
recovery.guardian.participate
```

### Registry invariants

- Unknown capabilities fail closed.
- No delegation in v1.
- No wildcard in v1.
- Capability strings are exact match only.
- Every capability has an explicit resource scope (identity/album/file/conversation).

### Wire format invariants

- Ed25519 signatures on grants, revocations, and signed requests.
- Deterministic length-framed proof bytes.
- Sorted keys on map-like fields.
- Protocol version `1` on every signed structure.

### COM decisions

- E2EE envelope: `content_type` lives on the message envelope (StoredMessage),
  NOT inside `EncryptedPayload`. Router triage without decryption.
- `/api/v1/com/key/{identity}` must be capability-gated (H-01).
- `/api/v1/com/key` (list all) must be restricted or removed (H-01).

### Sync decisions

- `SYNC_INTERVAL = 45s` (matches §2 Architecture; §5.1 was corrected to match).

### Federation decisions

- Terminology is "Core" throughout (not "Node"). §5.4 corrected to match.

---

## Identity-neutral architecture

### Target state

- **Keep:** transport, Kin verification, continuity, replication
  coordination, mesh/federation routing, health, honest sync state.
  Boots successfully with no `identity.json`, no personal signing key,
  no profile, no messages, no Vault.
- **Identity node:** identity keys, profile, relationships (personal
  state), content keys, messages, files, Ward data, private policy.
  Independent state root. Independent export/restore path.
- **Desktop/Android host:** presentation + platform integration. May
  run both processes locally but they remain separate authority
  components.

### Strangler extraction order (H-05)

1. Define versioned Rust traits and local API boundaries.
2. Introduce `macksie-node` crate owning an identity state directory.
3. Move identity/key signing first.
4. Move profile and relationship-owned data.
5. Move messages/files/Ward stores in controlled increments.
6. Leave compatibility adapters in Core routes during migration.
7. Make the Keep boot with no named identity.
8. Move Maxwell's identity to a clean VM only after export/restore/
   rollback drills pass.

### Invariants during migration

- Existing v1 API callers continue through a compatibility adapter.
- No big-bang rewrite. One domain per commit series.
- Dual-run comparison before cutover.
- Compromise of the Keep alone cannot sign as Maxwell/Scarlett/Trinity
  or decrypt private Vault objects.

---

## Security posture (maximum user privacy)

### Local API

- Bearer token required (except dashboard page + health probes + federation ingress).
- Rate-limit: 10 failures/60s sliding window → 429 + Retry-After.
- H-02: token must NOT be embedded in unauthenticated dashboard HTML.
  Desktop application uses Tauri IPC or Unix-domain socket.
- **H-02 landed (2026-08-01).** `GET /` no longer carries a bearer token in
  any form. The desktop application authenticates through the Tauri
  `core_request` command, which reads `<state-dir>/auth-token` (0600) in
  Rust; the token never enters page JavaScript. Browser dashboard access is
  now an explicit development mode: `macksie-core --dev-dashboard` mints a
  single-use, 120-second launch token redeemed once at `GET /?dev=<token>`.
  Release builds refuse the flag (`cfg!(debug_assertions)`), so a shipped
  binary has no code path that can serve a token to a page.
- **H-02 follow-up landed (2026-08-01).** The local API is also served on
  `<state-dir>/macksie-core.sock` at mode 0600, gated on kernel-attested
  peer credentials (`SO_PEERCRED`) so only the uid owning the Keep is
  admitted; the bearer token is still required on top. The desktop
  application prefers the socket and verifies its type, mode, and owner
  before sending credentials. Loopback TCP is no longer trusted implicitly
  and requires `MACKSIE_FORCE_TCP=1`. This closes the port-binding attack:
  a process that squats `127.0.0.1:7331` receives an honest error, not the
  token.
- **Rejected:** the HMAC challenge/response originally drafted for this
  work. It proved the client held the token, not the server, so an impostor
  could answer "valid" and take the token on the next request. Channel
  identity replaced it. Linux only; other platforms keep TCP until they get
  an equivalent.

### LAN listener

- Ed25519-signed federation + pairing (no plaintext).
- TLS required for non-loopback addresses.
- Per-source rate limits exist (verified in code review).
- Hostile-LAN threat model (M-02): no route may rely on "home LAN is trusted."
- **M-02 partial (2026-08-01).** LAN listener has per-source rate limits
  (per `(source IP, class)`, no route unbounded), a 70 MiB router-wide body
  cap, and an adversarial test suite (`core/tests/lan_hostile.rs`, 8 tests).
  16 of 30 LAN routes are audited across all columns; 14 remain, and
  `POST /api/v1/protocol/relay` is an open finding — unauthenticated fan-out
  to every mesh peer. See `docs/SECURITY_HARDENING_NOTES.md`. **The audit is
  not complete and this bullet must not be read as if it were.**

### Discovery (H-03)

- Replace stable identity broadcasts with rotating, unlinkable discovery IDs.
- Pairing reveals named identity + device metadata only after the joining
  device proves possession of the pairing secret and verifies the host
  fingerprint.
- Protected accounts are never publicly discoverable.
- QR code containing address, ephemeral pairing ID, certificate fingerprint,
  expiration.

### Android (H-04)

- No exportable private key in SharedPreferences.
- One device-signing authority: Core device key via narrow FFI signing calls
  (preferred) OR Android Keystore non-exportable signing key.
- Network Security Config: HTTP only to loopback for embedded Core;
  HTTPS with cert/pin for non-loopback.
- Remove `android:usesCleartextTraffic="true"` global permission.

### Vault (H-06)

- Per-object random content-encryption key for every private object.
- AES-GCM authenticated cipher before writing to `vault_files/`.
- Ciphertext + nonce + algorithm/version + integrity metadata in storage.
- Content keys wrapped only for identities/devices holding the exact
  content-read grant.
- Backup fragments entirely separate from key envelopes.
- Recovery guardian participation separate from both storage and content.

---

## LIVE Ward definition

A Ward is LIVE only when it has:

1. A non-placeholder desktop experience.
2. An appropriate Android experience or a clearly intentional mobile subset.
3. A real backend/API.
4. Kin authorization where private or relationship-scoped.
5. Offline and error states.
6. Privacy review.
7. End-to-end tests.
8. Export/backup behavior.
9. User documentation.

A backend module existing in Rust is not enough to call a Ward LIVE.

---

## Release gates

1. Packaged Linux desktop app + signed Android APK use the same versioned
   Kin implementation.
2. Maxwell, Scarlett, and Trinity each run independent identities/nodes.
3. Relationships, grants, E2EE messages, photos, files, continuity,
   revocation, offline repair work across those nodes.
4. Protected-child policy remains private and does not create a
   network-visible child flag or discovery fingerprint.
5. Storage / content / recovery authorities independently granted and
   independently testable.
6. No known HIGH-severity privacy or security gap remains.
7. Eight Wards meet the LIVE definition.
8. CI gates every change; release artifacts signed, checksummed,
   rollback-capable.
9. The Keep no longer owns Maxwell-specific identity or content state
   as an architectural assumption.
10. Honest-state behavior is visible: offline, pending, stale, failed,
    revoked never represented as synced or certain.

---

## Three-person real-network topology (H-11)

| Person    | Surface                                  | Node location                    |
|-----------|------------------------------------------|----------------------------------|
| Maxwell   | Flagship desktop app + Android device    | megadesk (Dell OptiPlex 7010)    |
| Scarlett  | Independent protected identity node      | Debian VM on megadesk            |
| Trinity   | Independent adult identity node          | Celeron N4120 / 4GB / 58GB eMMC laptop |

This topology must not rely on family-only shortcuts. Scarlett's
protection is account policy; Trinity proves arbitrary adult relationships.

---

## AI swarm merge rules

- One task, one worktree, one branch.
- Rebase on integration branch before review.
- Stage named files only; never `git add -A`.
- Each security-sensitive merge requires:
  - implementation tests;
  - protocol/doc update;
  - threat-model note;
  - negative test;
  - rollback note.
- A task is not complete because code compiles; its acceptance criteria
  must pass.

---

## Inventory (generated at baseline)

### Capabilities (10 in v1 registry)

1. `ComMessageSend` — `com.message.send`
2. `ComMessageReceive` — `com.message.receive`
3. `ComKeyRead` — `com.key.read`
4. `PresenceRead` — `presence.read`
5. `PicAlbumRead` — `pic.album.read`
6. `PicAlbumContribute` — `pic.album.contribute`
7. `FilesResourceRead` — `files.resource.read`
8. `BackupFragmentStore` — `backup.fragment.store`
9. `BackupRestoreAssist` — `backup.restore.assist`
10. `RecoveryGuardianParticipate` — `recovery.guardian.participate`

### Routes (by module, as of baseline)

- `auth.rs` — token rotation, local auth
- `com.rs` — messaging, E2EE, key exchange
- `governance.rs` — ballots, charters
- `guild.rs` — plugin system
- `harp.rs` — music/podcasts
- `kin.rs` — grants, revocations, relationships
- `mesh.rs` — UDP mesh
- `pic.rs` — photos, albums
- `plaza.rs` — posts, comments
- `protocol.rs` — protocol metadata
- `sanctuary.rs` — backup, continuity
- `system.rs` — health, version

HTTP method counts (routes/*.rs only):
- GET: 13
- POST: 20
- PUT: 0
- DELETE: 0
- PATCH: 0

### Test counts (as of baseline)

- `cargo test --release`: 318 passed, 0 failed, 0 ignored
- `cargo clippy --all-targets -- -D warnings`: 0 warnings
- `cargo build --release`: clean, zero `unsafe`
- `scripts/prime-directive.sh 10`: 27 PASS, 0 FAIL, 0 GAP, 1 SKIP

---

## Change log for this record

- 2026-08-01 — initial freeze at `v1-plan-baseline-20260801`
- (to be updated as H-01..H-12 land and decisions refine)
