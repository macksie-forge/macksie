# Macksie Implementation Status

**Last updated:** 2026-10-25 (privacy, desktop integration, and Patronage completion pass)
**Branch:** `main`

**Ward scope note (2026-10-18):** Product boundaries follow
`docs/ALL_WARDS_COMPLETION_PLAN.md`. This is a partial source audit; deploy
state and end-to-end behavior have not been re-verified. Ward status is about
the selected Ward purpose, so adjacent Core capabilities do not make an
unfinished Ward LIVE (for example, Sanctuary account policy is not the
Sanctuary kindness feed; Com messaging is not Herald publishing).

This document is the single source of truth for what Macksie actually does.
Every component is marked with one of these exact categories:

| Status | Meaning |
|--------|---------|
| **WORKING AND TESTED** | Code is deployed, exercised in production or realistic tests, and verified by a human |
| **WORKING LOCALLY** | Code runs on a developer machine but has not been integration-tested or deployed |
| **PROTOTYPE** | A substantial feature path exists, but it is incomplete or lacks verified integration/release evidence |
| **INTERFACE ONLY** | Trait or type definitions exist; no functional implementation |
| **STUB** | Function signatures exist but return errors or placeholder values |
| **DESIGN ONLY** | Architecture documents or specs exist; no code |
| **BLOCKED** | Cannot proceed until a dependency or credential is available |

---

## Macksie Core (Rust)

### Identity and Keys

| Component | Status | Evidence |
|-----------|--------|----------|
| Ed25519 identity key generation | **WORKING AND TESTED** | `core/src/crypto.rs`, 6+ tests |
| Device key envelope v3 (encrypted at rest) | **WORKING LOCALLY** | `core/src/crypto.rs`, loads from `~/.config/macksie/keys.json` |
| Key passphrase from env/platform secret | **WORKING LOCALLY** | `core/src/platform_secret.rs` |
| Identity struct (name, display name, node name) | **WORKING AND TESTED** | `core/src/identity.rs` |

### Kin Protocol

| Component | Status | Evidence |
|-----------|--------|----------|
| Grant creation and signing | **WORKING AND TESTED** | `core/src/kin.rs`, tested via HTTP routes |
| Revocation creation and signing | **WORKING AND TESTED** | `core/src/kin.rs` |
| Authorization decisions (allow/deny) | **WORKING AND TESTED** | `core/src/kin.rs`, `core/src/authorization_query.rs` |
| Relationship proposals, responses, endings | **WORKING AND TESTED** | `core/src/routes/kin.rs` |
| Kin grant types (10 capabilities) | **WORKING AND TESTED** | Enum in `core/src/kin.rs` |
| Revocation status endpoint | **PROTOTYPE** | `core/src/routes/kin.rs` — compiles, has tests, but no integration with real outbox delivery tracking |

### Continuity and Replication

| Component | Status | Evidence |
|-----------|--------|----------|
| Continuity ledger (events, tombstones, checkpoints) | **WORKING AND TESTED** | `core/src/continuity.rs` |
| Merkle root computation | **WORKING AND TESTED** | `core/src/continuity.rs` |
| Fragment replication (compress → encrypt → XOR erasure) | **PROTOTYPE** | `core/src/replicator.rs` — unit tested, no real peer distribution |
| Continuity drill (10-step proof) | **WORKING AND TESTED** | `core/src/continuity.rs` tests |

### Encrypted Vault (H-06)

| Component | Status | Evidence |
|-----------|--------|----------|
| Per-object AES-256-GCM encryption | **WORKING AND TESTED** | `core/src/vault_crypto.rs`, 11 tests |
| Content encryption key (CEK) generation | **WORKING AND TESTED** | `core/src/vault_crypto.rs` |
| CEK wrapping with VMK | **WORKING AND TESTED** | `core/src/vault_crypto.rs` |
| CEK wrapping with X25519 ECDH (per-recipient) | **WORKING AND TESTED** | `core/src/vault_crypto.rs` |
| VaultKeyIndex (persist VMK + wrapped CEKs) | **WORKING LOCALLY** | `core/src/vault_key_index.rs`, 7 tests |
| FileStore transparent encrypt/decrypt | **WORKING LOCALLY** | `core/src/files.rs`, production-wired in `lib.rs` |
| Plaintext migration on first boot | **WORKING LOCALLY** | `core/src/files.rs` `migrate_to_encrypted()` |
| Recovery guardians (Shamir k-of-n) | **DESIGN ONLY** | Documented in `docs/ENCRYPTED_VAULT_DESIGN.md`, no code |

### Messaging

| Component | Status | Evidence |
|-----------|--------|----------|
| Message store (local JSON) | **WORKING AND TESTED** | `core/src/message.rs` |
| Signed message send/receive | **WORKING LOCALLY** | `core/src/routes/com.rs` |
| Federation message delivery | **WORKING LOCALLY** | `core/src/routes/com.rs`, `core/src/federation.rs` |
| E2EE key exchange | **WORKING LOCALLY** | `core/src/routes/com.rs`, `core/src/com.rs` |

### Mesh Networking

| Component | Status | Evidence |
|-----------|--------|----------|
| LAN peer discovery (UDP broadcast) | **WORKING LOCALLY** | `core/src/mesh.rs` |
| Mesh relay (UDP forwarding) | **WORKING LOCALLY** | `core/src/mesh.rs`, `core/src/routes/mesh.rs` |
| Mesh peer table persistence | **WORKING LOCALLY** | `core/src/mesh.rs` |
| NAT traversal | **NOT IMPLEMENTED** | No code exists |

### Federation and Sync

| Component | Status | Evidence |
|-----------|--------|----------|
| Federation client (HTTP to remote nodes) | **WORKING LOCALLY** | `core/src/federation.rs` |
| Outbox (persistent retry queue) | **WORKING AND TESTED** | `core/src/outbox.rs` |
| Sibling device sync | **WORKING LOCALLY** | `core/src/sync.rs` |
| Directory registration | **WORKING LOCALLY** | `core/src/lib.rs` |
| Revocation sync propagation | **PROTOTYPE** | `core/src/sync.rs` — H-07 WIP, compiles but not integration-tested |

### HTTP Server

| Component | Status | Evidence |
|-----------|--------|----------|
| Local API (127.0.0.1:7331) | **WORKING AND TESTED** | `core/src/server.rs`, HTTP integration tests |
| LAN API (0.0.0.0:7332) | **WORKING LOCALLY** | `core/src/server.rs` |
| Bearer token authentication | **WORKING AND TESTED** | `core/src/auth.rs` |
| Rate limiting | **WORKING AND TESTED** | `core/src/rate_limit.rs` |
| Unix domain socket (Linux) | **WORKING LOCALLY** | `core/src/socket.rs` |
| TLS for LAN | **WORKING LOCALLY** | `core/src/tls.rs` |

### Wards

| Ward | Status | Evidence |
|------|--------|----------|
| Manor (dashboard/launcher) | **PROTOTYPE** | Routes exist, basic state reporting |
| Plaza (public forum) | **WORKING LOCALLY** | `core/src/plaza.rs`, `core/src/routes/plaza.rs` |
| Herald (publishing, newsletters, RSS) | **PROTOTYPE** | `core/src/herald.rs`, `core/src/routes/herald.rs`, `frontend/src/pages/HeraldPage.jsx` — owner-only signed drafts, publish/unpublish, LAN published records, RSS export, JSON export, and in-app reader for four fixed BBC/Guardian starter feeds through a bounded Core proxy; custom feed subscriptions, public hosting, delivery, payments, moderation, and federation are not connected |
| Portrait (private/shared photos, biographies, memorials) | **PROTOTYPE** | `frontend/src/pages/PortraitPage.jsx`, `core/src/routes/pic.rs`, `core/src/pic.rs`: public Vault gallery uploads, private albums with exact Kin grants, and locally persisted owner profile; profile audience preference does not publish or share the biography |
| Vault (encrypted storage) | **WORKING LOCALLY** | `core/src/files.rs` with H-06 encryption |
| Sanctuary (kindness feed) | **PROTOTYPE** | `frontend/src/pages/SanctuaryPage.jsx`, `core/src/routes/sanctuary.rs`, `core/src/sanctuary.rs` — owner-authenticated local view over signed Plaza posts, with separately persisted topic/author/literal-phrase filters; source posts are not altered; tone detection, sync, reporting/moderation, and release verification remain open |
| Plaza language/adult labels and personal feed filters | **PROTOTYPE** | Plaza protocol v2 signs author-selected language and adult-content labels; Plaza shows a reveal warning; Sanctuary can hide labeled adult posts and restrict a private feed to selected language tags. Labels are self-reported, not age or rights checks; public adult distribution and payments remain gated |
| Beacon (mesh discovery) | **PROTOTYPE** | `core/src/mesh.rs` — LAN discovery works, full Beacon network does not |
| Harp (music and podcasts) | **PROTOTYPE** | `core/src/harp.rs`, `core/src/routes/harp.rs`, `frontend/src/pages/HarpPage.jsx` — local signed-track catalog/queue, private Vault audio playback, Podcast Index show/episode discovery and browser player, published value-recipient metadata, and optional attachment to a matching Treasury value block; Podcast Index credentials must be configured on Core; public creator feeds, value payments, and feed rights/reporting operations are not connected |
| Ivy (video) | **PROTOTYPE** | `core/src/ivy.rs`, `core/src/routes/ivy.rs`, `frontend/src/pages/IvyPage.jsx` — signed v2 video metadata, local upload/playback, 64 MiB per-file, 500-video/4 GiB library, format/duration limits, private-by-default visibility, signed adult label, and explicit LAN publication requiring rights/permission attestation; unknown/adult-labeled items are hidden in the local UI by default; legacy v1 videos without attestation remain locally accessible but are excluded from LAN publishing; attestations and labels do not verify ownership, consent, or age; transcoding, captions, community moderation, formal rights/takedown operations, configurable quota controls, federation, and release proof remain open |
| Treasury (Lightning and value terms) | **PROTOTYPE** | `core/src/value.rs`, `core/src/routes/treasury.rs`, `frontend/src/pages/TreasuryPage.jsx` — signed v2 creator/collaborator manifests, private/public visibility, persistent local catalog, LAN read surface for explicitly public blocks; embedded key is self-asserted and not identity-certified; no Lightning wallet connection, invoice/payment execution, settlement verification, receipts, cards, or refund flow |
| Patronage (crowdfunding) | **PROTOTYPE** | Signed, persisted campaign drafts, editing, LAN publication, pause/close, signed updates, and owner export are connected through Core routes and the desktop React surface. Store/lifecycle/privacy regression tests pass. Payments, organizer verification, federation, and GUI release proof remain open. |
| Faire (marketplace) | **STUB** | No functional implementation |
| Guild (groups) | **WORKING LOCALLY** | `core/src/guild.rs`, `core/src/routes/guild.rs` |
| Melee (gaming) | **PROTOTYPE** | `core/src/melee.rs`, sessions + match results + tournaments (Mimo), LAN routes |
| Sentinel (reports and safety review) | **PROTOTYPE** | `core/src/sentinel.rs`, `core/src/routes/sentinel.rs`, `frontend/src/pages/SentinelPage.jsx`, and Bridge report intake — owner-local private report inbox with signed receipt/decision records; no cross-node enforcement, reporter notifications, access review, or release proof. Court accepts appeals against governance notices and records a device-signed local review; keys are self-asserted, moderation authority is not separated by role, and decisions are not propagated across nodes |
| Chronicle (private, exportable timelines) | **PROTOTYPE** | `frontend/src/pages/ChroniclePage.jsx`, `core/src/routes/chronicle.rs`, `core/src/chronicle.rs` — owner-only signed memories, timeline, JSON export, deletion tombstones; cross-device sync, import/restore, independent signature verification, and release proof remain open |
| Forge (extension, app, and theme ecosystem) | **DESIGN ONLY** | `frontend/src/pages/ForgePage.jsx` is a truthful catalog preview of the built-in Wards; separate Git hosting is linked distinctly; no extension manifest API, package signing, capability enforcement, sandbox, install/update/rollback, or user-submitted catalog exists |
| Court (governance) | **PROTOTYPE** | `core/src/governance.rs`, `core/src/routes/governance.rs`, `frontend/src/pages/CourtPage.jsx` — local signed proposals/ballots and appeals restricted to notices for the current identity; new appeal filing and review signatures carry self-asserted device keys and are checked on Core load, while legacy appeal records remain readable without signature verification. Review identity is taken from the Core rather than the request. Key certification, role-separated reviewers, voting eligibility/quorum, a complete secret ballot protocol, and cross-node verification/propagation remain open |

---

## Personal Node Connector (H-05, H-08)

| Component | Status | Evidence |
|-----------|--------|----------|
| IdentitySigner trait | **WORKING AND TESTED** | `core/src/identity_signer.rs` |
| AuthorizationQuery trait | **WORKING AND TESTED** | `core/src/authorization_query.rs` |
| ContentStore trait | **WORKING AND TESTED** | `core/src/content_store.rs` |
| EventDelivery trait | **WORKING AND TESTED** | `core/src/event_delivery.rs` |
| NodeConnector trait | **INTERFACE ONLY** | `macksie-node-api/src/lib.rs` — trait defined, no real implementation |
| CloudflareTunnelConnector | **STUB** | `core/src/connector.rs` — records session state but does NOT spawn `cloudflared`, does NOT create a real tunnel |
| MacksieRelayConnector | **STUB** | `core/src/connector.rs` — records session state but does NOT connect to any relay |
| Hostname authorization verification | **PROTOTYPE** | `core/src/connector.rs` — checks expiration, permissions, domain pattern, but does NOT verify Ed25519 signatures |
| Signed node proof | **NOT IMPLEMENTED** | `core/src/personal_node.rs` `/.well-known/macksie-node` returns JSON but includes no cryptographic proof |
| Personal-node HTTP service | **PROTOTYPE** | `core/src/personal_node.rs` — serves HTML and JSON, but is not connected to any real connector or tunnel |
| Cloudflare Pages deployment | **WORKING AND TESTED** | `web/macksie-com/` deployed at macksie.com via wrangler |
| Cloudflare DNS management | **WORKING AND TESTED** | API calls verified, maxwell/scarlett/trinity records deleted |

**Honest summary:** The connector types compile and have mock tests. No real tunnel has been created. No real hostname has been served through a connector. The personal-node HTTP service serves a page but is not reachable from the internet.

---

## Beacon Private Network

| Component | Status | Evidence |
|-----------|--------|----------|
| BeaconPermission (10 permissions) | **INTERFACE ONLY** | `macksie-node-api/src/lib.rs` — enum defined |
| BeaconDeviceAuthorization | **INTERFACE ONLY** | Type defined, no signature verification |
| BeaconAddress (fd00:macksie::) | **PROTOTYPE** | `core/src/beacon.rs` — assigns addresses from in-memory pool, but `fd00:macksie::` is NOT a valid RFC 4193 ULA prefix. Needs a real randomly-generated /48 ULA. |
| BeaconAddressAssigner | **PROTOTYPE** | `core/src/beacon.rs` — in-memory HashMap, max 253 IPv4 addresses, no persistence |
| BeaconDirectory | **PROTOTYPE** | `core/src/beacon.rs` — in-memory, no persistence, no real enrollment protocol |
| WireGuardManager | **STUB** | `core/src/beacon.rs` — all methods return errors ("requires root privileges"), no actual `wg` command execution |
| WireGuard data plane | **NOT IMPLEMENTED** | No WireGuard interface has ever been created |
| Direct peer connection | **NOT IMPLEMENTED** | No code for UDP hole punching or direct WireGuard sessions |
| NAT traversal | **DESIGN ONLY** | No code |
| Beacon relay | **DESIGN ONLY** | No code |
| Private DNS (BeaconNames) | **DESIGN ONLY** | No code |
| Beacon Bridge (subnet routes) | **PROTOTYPE** | Route approval/revocation in `core/src/beacon.rs`, no actual route installation |
| Tailscale audit | **DESIGN ONLY** | `docs/operations/TAILSCALE_MIGRATION_AUDIT.md` referenced but not created |

**Honest summary:** Beacon has types and an in-memory directory prototype. No WireGuard interface has been created. No device has been enrolled. No encrypted packet has been sent through Beacon. The next real milestone is: create a WireGuard interface on Linux, enroll two test nodes, send one packet, revoke one node.

---

## Privacy Exit (Separate Future Service)

| Component | Status | Evidence |
|-----------|--------|----------|
| ExitLocation, PrivacySession, PrivacyStatus types | **INTERFACE ONLY** | `macksie-node-api/src/lib.rs` |
| NetworkingMode (Home/Private/HomeAndPrivate/Disconnected) | **INTERFACE ONLY** | `macksie-node-api/src/lib.rs` |
| PrivacyExitProvider trait | **NOT IMPLEMENTED** | Not defined |
| HomeBeaconExitProvider | **DESIGN ONLY** | No code |
| MullvadWireGuardProvider | **DESIGN ONLY** | No code |
| GenericWireGuardProvider | **DESIGN ONLY** | No code |
| Kill switch | **DESIGN ONLY** | No code |
| DNS leak detection | **DESIGN ONLY** | No code |

**Honest summary:** Sentinel has type definitions only. No exit provider trait exists. No VPN connection has been made.

---

## Desktop Application (Linux)

| Component | Status | Evidence |
|-----------|--------|----------|
| Tauri shell | **WORKING LOCALLY** | `linux-app/` — builds and runs |
| Core proxy (Tauri commands → Core API) | **WORKING LOCALLY** | `linux-app/src/main.rs` + `linux-app/src/transport.rs` (`core_request` / `core_binary_request` Tauri commands) |
| React frontend | **PROTOTYPE** | `frontend/src/` (React + Vite) bundled to `linux-app/dist/` (`tauri.conf.json` `frontendDist: "dist"`) — basic UI, not feature-complete |
| Packaging (deb, AppImage) | **WORKING LOCALLY** | CI workflow exists |

## Android Application

| Component | Status | Evidence |
|-----------|--------|----------|
| UniFFI bridge | **WORKING LOCALLY** | `core-ffi/`, `android/app/src/main/jniLibs/` |
| Kotlin MacksieClient | **WORKING LOCALLY** | `android/app/src/main/java/` |
| Android Keystore integration | **WORKING LOCALLY** | `AndroidKeySecretStore.kt` |
| Network Security Config | **WORKING LOCALLY** | `android/app/src/main/res/xml/network_security_config.xml` |
| Full Android UI | **PROTOTYPE** | `android/app/src/main/java/com/macksie/home/`: Manor, Ward list, messaging/profile screens, and optional HOME intent plus app-drawer implementation; Android app build/device behavior not re-verified in this audit |
| VpnService (Beacon + Sentinel) | **NOT IMPLEMENTED** | No code |

## Website (macksie.com)

| Component | Status | Evidence |
|-----------|--------|----------|
| Cloudflare Pages deployment | **WORKING AND TESTED** | Deployed at macksie.com |
| Homepage (13 pages) | **WORKING AND TESTED** | `web/macksie-com/` |
| Design system (CSS) | **WORKING AND TESTED** | `web/macksie-com/styles.css` |
| Email signup form | **PROTOTYPE** | HTML form exists, backend endpoint not verified |
| Concept art (5 new images) | **WORKING AND TESTED** | Maxwell + Scarlett only, deployed |
| Service worker cleanup | **WORKING AND TESTED** | Unregister script in HTML |

## Infrastructure

| Component | Status | Evidence |
|-----------|--------|----------|
| Restic backups (local + cross-machine) | **WORKING AND TESTED** | systemd timers, verified |
| Git remote (macksie-server) | **WORKING AND TESTED** | Push verified |
| CI pipeline (.github/workflows/ci.yml) | **WORKING AND TESTED** | 9 jobs |
| Prime directive sweep | **WORKING AND TESTED** | `scripts/prime-directive.sh` |
| VMs (libvirt) | **WORKING LOCALLY** | `macksie-scarlett-test`, `macksie-trinity-test` |
| Docker Compose (maxwell-profile) | **WORKING LOCALLY** | `web/maxwell-profile/compose.yaml` — OBSOLETE, should be archived |
| Canonical node package | **WORKING AND TESTED** | `infra/node-package/` — installer, uninstall, verify, hardened systemd units |

---

## Test Counts (verified 2026-08-02)

| Suite | Count | Status |
|-------|-------|--------|
| macksie-core lib | ~393 | PASSING |
| macksie-core integration (HTTP) | ~75 | PASSING |
| macksie-node-api | 20 | PASSING |
| **Total** | **~488** | **ALL PASSING** |

---

## Communication

| Component | Status | Evidence |
|-----------|--------|----------|
| Macksie-native messaging (Herald/Com) | **PROTOTYPE** | `core/src/com.rs`, `core/src/routes/com.rs` — E2EE key exchange, signed messages, but no real cross-node delivery tested |
| Mail Bridge (SMTP ↔ Herald/Com) | **DESIGN ONLY** | `docs/communication/MAIL_BRIDGE.md` — architecture documented, no code |
| Communication address (`name@macksie.com`) | **DESIGN ONLY** | No SMTP or messaging infrastructure exists for @macksie.com addresses |

**Honest summary:** Com module has types and local routes. No real Macksie-to-Macksie message has been delivered between two separate nodes. Mail Bridge is a design document only.

---

## Founder Network

| Component | Status | Evidence |
|-----------|--------|----------|
| Host audit (megadesk, server, laptop) | **WORKING AND TESTED** | `docs/founder-network/HOST_AUDIT.md` — all three hosts READY for bare-metal |
| Canonical node package | **WORKING AND TESTED** | `infra/node-package/` — installer with dry-run, alternate-root, upgrade preservation, purge safeguards, hardened systemd services, management CLI, bootstrap-aware claim |
| Hardened systemd service (claimed/unclaimed/bootstrap) | **WORKING AND TESTED** | Three services with ConditionPathExists gates, dedicated unprivileged user, ProtectSystem=strict, MemoryDenyWriteExecute=true |
| Clean VM installation test | **WORKING AND TESTED** | Same package installed on clean Debian 12 VM, NODE_UNCLAIMED verified, VM destroyed |
| Maxwell node (bare-metal on MegaDesk) | **WORKING AND TESTED** | Claimed with identity `macksie-node.macksie.local`, macksie-core.service active, health endpoint responds `ok` |
| Scarlett node (bare-metal on home server) | **DESIGN ONLY** | Not provisioned |
| Trinity node (bare-metal on laptop) | **DESIGN ONLY** | Macksie Core running, not yet configured as founder node |
| Central address registry | **DESIGN ONLY** | `docs/founder-network/ADDRESS_REGISTRY.md` — spec written, no code |
| NODE OFFLINE page (503) | **DESIGN ONLY** | `docs/founder-network/NODE_OFFLINE_PAGE.md` — spec and HTML mockup, not deployed |
| ADDRESS NOT FOUND page (404) | **DESIGN ONLY** | `docs/founder-network/NODE_OFFLINE_PAGE.md` — spec and HTML mockup, not deployed |
| Public hostname routing | **DESIGN ONLY** | `docs/founder-network/PUBLIC_ROUTING.md` — spec written, no ingress layer exists |
| Beacon three-node WireGuard prototype | **DESIGN ONLY** | `docs/founder-network/PRIVATE_NETWORK.md` — spec written, WireGuard not installed on any host |
| Three-node identity separation tests | **DESIGN ONLY** | Not provisioned — requires all three nodes |
| Trinity offline/reconnection proof | **DESIGN ONLY** | Not provisioned — requires Trinity node configuration |
| Scarlett protected-account privacy | **DESIGN ONLY** | `docs/founder-network/SCARLETT_NODE.md` — policy documented, not enforced in code |
| Guardian/recovery authority separation | **DESIGN ONLY** | `docs/identity/RECOVERY_MODEL.md` — four recovery types documented, no code |
| Recovery-kit generation | **DESIGN ONLY** | Shamir k-of-n described in vault design doc, no implementation |
| Passkey authentication | **DESIGN ONLY** | Documented in identity spec, no WebAuthn code |
| Backup and restore (per-node) | **DESIGN ONLY** | `docs/founder-network/BACKUP_AND_RECOVERY.md` — procedures documented, not tested |

**Honest summary:** The bare-metal node package is working and claimed on MegaDesk with identity `macksie-node.macksie.local`. The claim bootstrap deadlock was fixed with a dedicated hardened bootstrap service. Three systemd services manage the claimed/unclaimed/bootstrap lifecycle with mutually exclusive `ConditionPathExists` gates. The same package installs cleanly on a fresh Debian 12 VM. Scarlett and Trinity nodes are not provisioned. No WireGuard tunnels exist. No address registry code exists. Bare-metal systemd service is the normal deployment; VMs are optional testing environments.

---

## Universal Value Layer

| Component | Status | Evidence |
|-----------|--------|----------|
| ValueBlock (signed payment-split manifest) | **PROTOTYPE** | `core/src/value.rs` — 466 lines, Ed25519-signed, split validation, unit tests |
| ValueEvent (payment claim record) | **PROTOTYPE** | `core/src/value.rs` — signed, verified, unit tests |
| Universal Macksie Object manifest | **DESIGN ONLY** | `docs/architecture/MACKSIE_OBJECTS.md` — spec written, no type in code |
| Lightning provider abstraction | **DESIGN ONLY** | `docs/architecture/PAYMENT_AND_ENTITLEMENT_BOUNDARY.md` — adapter pattern documented, no code |
| Payment verification | **DESIGN ONLY** | No Lightning node connected, no invoice creation or settlement verification |
| Kin paid entitlement | **DESIGN ONLY** | Entitlement flow documented but no entitlement type exists in code |
| Encrypted paid delivery | **DESIGN ONLY** | Vault encryption works, but no paid-unlock delivery path exists |
| Portrait paid unlock (first reference transaction) | **DESIGN ONLY** | 15 acceptance criteria documented in `docs/product/UNIVERSAL_VALUE_LAYER.md`, not implemented |
| Creator splits (multi-recipient) | **PROTOTYPE** | `core/src/value.rs` ValueBlock supports up to 16 collaborators with split_percent; no Treasury to actually split payments |
| Streaming value / boosts | **DESIGN ONLY** | Described in Value Layer vision, no code |
| Patronage campaigns | **PROTOTYPE** | Local signed campaign terms, updates, export, and LAN publication; memberships and payments are not implemented |
| Relics (editions, keepsakes, tradable) | **DESIGN ONLY** | `docs/architecture/RELICS.md` — three classes documented, no code |
| Secondary sales / resale | **DESIGN ONLY** | Described in Relics doc, no code |
| Public blockchain anchoring | **DESIGN ONLY** | Optional future adapter, not planned for v1 |
| Faire marketplace | **STUB** | Ward listed as Foretold, no functional code |
| Treasury Ward | **PROTOTYPE** | Signed value blocks and local catalog are implemented; wallet and payment settlement remain unimplemented |

**Honest summary:** The value.rs module has working signed ValueBlock and ValueEvent primitives with unit tests. Everything else — Lightning integration, entitlements, paid unlock, marketplace, Relics — is design documentation only. The first real milestone is Trinity buying one Portrait image from Maxwell through a real Lightning payment.

---

## Known Security Gaps (from V1 plan)

1. **Local bearer token in dashboard HTML** — any local process can read it (H-02)
2. **LAN API unauthenticated** — no auth on 0.0.0.0:7332 for some routes
3. **No Ed25519 signature verification on hostname authorization** — connector accepts claims without proving identity
4. **Beacon addresses use invalid IPv6 prefix** — `fd00:macksie::` is not RFC 4193 compliant
5. **In-memory Beacon directory** — lost on restart, no audit trail
6. **Test allows Maxwell to claim Scarlett's hostname** — should fail
7. **Test allows revoked device to re-enroll** — should require fresh authorization
8. **No replay protection on hostname authorization** — signed claims can be reused indefinitely

---

## Next Real Milestones

### Track A — Founder Network (next physical proof)

The next acceptance test that matters is NOT another type definition or unit test.
It is:

1. Register `macksie-node.macksie.local` with a Directory for a federated name
2. Prove the node survives reboot with identity intact
3. Prove NODE OFFLINE behavior when the service is stopped
4. Install Scarlett's bare-metal node on the home server
5. Configure Trinity's bare-metal node on the laptop

The bare-metal node package is proven and MegaDesk is claimed. The next milestone is Directory registration and reboot resilience.

### Track B — Universal Value Layer (next physical proof)

The first value milestone is:

1. Maxwell publishes a signed Portrait object with a public preview
2. Trinity selects Unlock Full Resolution
3. Treasury creates a real Lightning invoice
4. Trinity pays the invoice
5. Payment settlement is verified
6. Kin grants Trinity a narrowly scoped entitlement
7. Trinity receives and decrypts the purchased image
8. Trinity retains access after Maxwell's node goes offline

Until this proof passes, the entire Value Layer beyond value.rs primitives is **DESIGN ONLY**.
