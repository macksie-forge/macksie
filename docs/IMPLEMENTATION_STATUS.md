# Macksie Implementation Status

**Last updated:** 2026-08-02 (stabilization pass)  
**Branch:** `stabilize/repository-truth`

This document is the single source of truth for what Macksie actually does.
Every component is marked with one of these exact categories:

| Status | Meaning |
|--------|---------|
| **WORKING AND TESTED** | Code is deployed, exercised in production or realistic tests, and verified by a human |
| **WORKING LOCALLY** | Code runs on a developer machine but has not been integration-tested or deployed |
| **PROTOTYPE** | Code compiles, has unit tests, but does not perform real-world operations |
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
| Herald (publishing) | **STUB** | No functional implementation |
| Portrait (public profile) | **STUB** | No functional implementation |
| Vault (encrypted storage) | **WORKING LOCALLY** | `core/src/files.rs` with H-06 encryption |
| Sanctuary (protected accounts) | **WORKING LOCALLY** | `core/src/sanctuary.rs`, 13 unit tests + HTTP tests (Mimo) |
| Beacon (mesh discovery) | **PROTOTYPE** | `core/src/mesh.rs` — LAN discovery works, full Beacon network does not |
| Harp (music) | **WORKING LOCALLY** | `core/src/harp.rs`, `core/src/routes/harp.rs` |
| Ivy (short video) | **STUB** | No functional implementation |
| Treasury (Lightning) | **DESIGN ONLY** | No code |
| Patronage (crowdfunding) | **STUB** | No functional implementation |
| Faire (marketplace) | **STUB** | No functional implementation |
| Guild (groups) | **WORKING LOCALLY** | `core/src/guild.rs`, `core/src/routes/guild.rs` |
| Melee (gaming) | **PROTOTYPE** | `core/src/melee.rs`, sessions + match results + tournaments (Mimo), LAN routes |
| Sentinel (security) | **STUB** | No functional implementation |
| Chronicle (timeline) | **PROTOTYPE** | Continuity ledger exists, no Chronicle UI or API |
| Forge (self-hosted git) | **DESIGN ONLY** | No code |
| Court (governance) | **PROTOTYPE** | `core/src/governance.rs` — basic proposals/voting |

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

## Sentinel (Internet Privacy Exit)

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
| Core proxy (Tauri commands → Core API) | **WORKING LOCALLY** | `linux-app/src-tauri/` |
| React frontend | **PROTOTYPE** | `linux-app/src/` — basic UI, not feature-complete |
| Packaging (deb, AppImage) | **WORKING LOCALLY** | CI workflow exists |

## Android Application

| Component | Status | Evidence |
|-----------|--------|----------|
| UniFFI bridge | **WORKING LOCALLY** | `core-ffi/`, `android/app/src/main/jniLibs/` |
| Kotlin MacksieClient | **WORKING LOCALLY** | `android/app/src/main/java/` |
| Android Keystore integration | **WORKING LOCALLY** | `AndroidKeySecretStore.kt` |
| Network Security Config | **WORKING LOCALLY** | `android/app/src/main/res/xml/network_security_config.xml` |
| Full Android UI | **PROTOTYPE** | Basic activity, not feature-complete |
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

---

## Test Counts (verified 2026-08-02)

| Suite | Count | Status |
|-------|-------|--------|
| macksie-core lib | ~393 | PASSING |
| macksie-core integration (HTTP) | ~75 | PASSING |
| macksie-node-api | 20 | PASSING |
| **Total** | **~488** | **ALL PASSING** |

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

## Next Real Milestone

The next acceptance test that matters is NOT another type definition or unit test.
It is:

1. Two Linux nodes (VMs on megadesk)
2. Valid signed enrollment with Ed25519 verification
3. Real WireGuard interface created on both nodes
4. One private service request succeeds through the WireGuard tunnel
5. Revoking one node immediately removes its access
6. A replacement device requires a fresh signed authorization
7. Rebooting a node restores valid state safely

Until this proof passes, Beacon is a **PROTOTYPE** and should be described as such.
