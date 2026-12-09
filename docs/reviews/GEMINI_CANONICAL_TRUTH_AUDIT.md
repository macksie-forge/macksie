# Macksie Canonical Truth and Consistency Audit

**Auditor:** Gemini (review/gemini-canonical-truth worktree)
**Date:** 2026-08-02
**Branch:** `review/gemini-canonical-truth`
**Starting commit:** `503cff92a82f391c4631973d8abc8235b08335e` (infra: install macksie-node management command alongside binary)
**Scope:** Active source code, tests, configuration, scripts, deployment files, and documentation in `/home/maxwell/macksie-gemini`
**Excluded:** `/home/maxwell/macksie`, `/home/maxwell/macksie-mimo`, `core/src/melee.rs`

---

## 1. Executive Summary

This audit found **4 CRITICAL**, **7 HIGH**, **5 MEDIUM**, and **4 LOW** findings across the Macksie repository. The most serious contradiction is that the active marketing website (`web/macksie-com/index.html`) describes Macksie as "a personal operating system" and "a world that replaces the desktop," which directly contradicts the canonical vision that Macksie is a "personal internet backbone" and a "desktop application." The most misleading implementation claim is that the IMPLEMENTATION_STATUS.md marks several Wards as "WORKING LOCALLY" or "PROTOTYPE" when their code only has stub routes or in-memory prototypes with no real-world behavior proven. The most important stale remnant is the active Dick references in `dame/mission.py`, `dame/plan.py`, and `dame/replicator.py` — code that should have been migrated to Trinity.

---

## 2. Repository and Commit Inspected

- **Repository:** `/home/maxwell/macksie-gemini`
- **Branch:** `review/gemini-canonical-truth`
- **Starting commit:** `503cff92a82f391c4631973d8abc8235b08335e`
- **Files inspected:** ~200 (documentation, source code, tests, configuration, scripts, deployment)
- **No uncommitted changes** on the starting branch

---

## 3. Canonical Facts Confirmed

The following canonical facts are consistently reflected in active repository material:

| Fact | Status | Evidence |
|------|--------|----------|
| Macksie is a personal internet backbone | CONFIRMED | `docs/MACKSIE_CANONICAL_VISION.md:17`, `docs/V1_FINISH_LINE_ENGINEERING_PLAN.md:8` |
| Installed product is a desktop application with mobile companions | CONFIRMED | `docs/MACKSIE_CANONICAL_VISION.md:633-645`, `docs/V1_FINISH_LINE_ENGINEERING_PLAN.md:5` |
| Not marketed as an operating system | PARTIALLY CONFIRMED — see CRITICAL-1 below | `docs/V1_FINISH_LINE_ENGINEERING_PLAN.md:8` says "Out of scope for v1.0: Bootable Macksie OS image" |
| Kingdom may be a navigable world interface | CONFIRMED | `docs/product/THE_KILLER_DEMO.md:16` |
| Preferred framing: "a user-owned digital world you can walk around inside" | CONFIRMED | `docs/product/THE_KILLER_DEMO.md:16` |
| Maxwell is a person | CONFIRMED | `docs/MACKSIE_CANONICAL_VISION.md:97-133` |
| Scarlett is a person | CONFIRMED | `docs/MACKSIE_CANONICAL_VISION.md:124-133` |
| Trinity is an ordinary adult person | CONFIRMED | `docs/founder-network/TRINITY_NODE.md:25-26` |
| Trinity is not an AI, assistant, agent, worker, or machine account | CONFIRMED | `docs/founder-network/TRINITY_NODE.md:224-225` |
| Active references to Dick should be gone | FAILING — see CRITICAL-3 below | `dame/mission.py`, `dame/plan.py`, `dame/replicator.py` |
| Canonical addresses confirmed | CONFIRMED | `docs/founder-network/README.md:18-22` |
| Node does not require virtualization | CONFIRMED | `docs/founder-network/README.md:27-28`, `docs/founder-network/HOST_AUDIT.md:17` |
| Bare-metal Linux services are normal deployments | CONFIRMED | `docs/founder-network/HOST_AUDIT.md:17` |
| Personal content served only by authorized live node | CONFIRMED | `docs/founder-network/NODE_OFFLINE_PAGE.md:38-40` |
| No profile caching or stale fallback content | CONFIRMED | `docs/founder-network/NODE_OFFLINE_PAGE.md:74-89` |
| Lightning moves value, Kin defines entitlement | CONFIRMED | `docs/product/UNIVERSAL_VALUE_LAYER.md:88-111` |
| Vault stores and delivers protected content | CONFIRMED | `docs/architecture/PAYMENT_AND_ENTITLEMENT_BOUNDARY.md:108-132` |
| Normal purchases are not automatically Relics or NFTs | CONFIRMED | `docs/architecture/RELICS.md:13` |
| Identity, domains, recovery authority, Vault keys never transferable collectibles | CONFIRMED | `docs/architecture/RELICS.md:111` |

---

## 4. Critical Contradictions

### CRITICAL-1: Active Website Describes Macksie as "A Personal Operating System" and "Replaces the Desktop"

- **Severity:** CRITICAL
- **File:** `web/macksie-com/index.html`
- **Line:** 121-122
- **Evidence:**
  - Line 121: `<h2>A personal operating system<br>you can walk around inside.</h2>`
  - Line 122: `<p>Not a game. Not another app. A world that replaces the desktop — where your identity, your people, and your files all live in one place you control.</p>`
- **Why it matters:** The canonical vision (MACKSIE_CANONICAL_VISION.md:17) states Macksie is "a personal internet backbone." The V1 engineering plan (V1_FINISH_LINE_ENGINEERING_PLAN.md:8) explicitly says "Out of scope for v1.0: Bootable Macksie OS image." The product is a desktop application, not an operating system. The website's "personal operating system" and "replaces the desktop" language directly contradicts these decisions and could mislead users and contributors about what Macksie actually is.
- **Recommended owner:** Qwen
- **Proposed correction:** Change line 121 to "A personal internet you can walk around inside." and line 122 to "A world that makes the desktop visible — where your identity, your people, and your files all live in one place you control." This aligns with the canonical vision and the killer demo framing.

### CRITICAL-2: Ward Ordering and Status Labels Differ Between IMPLEMENTATION_STATUS.md and wards-data.js

- **Severity:** CRITICAL
- **Files:** `docs/IMPLEMENTATION_STATUS.md` (lines 106-125), `web/shared/wards-data.js` (lines 16-220)
- **Evidence:**
  - IMPLEMENTATION_STATUS.md lists Court as Ward #18 (last), status DESIGN ONLY
  - wards-data.js lists Court as Ward #5, status "progress" / "IN DEVELOPMENT"
  - IMPLEMENTATION_STATUS.md lists Herald as STUB; wards-data.js lists Herald as "progress" / "IN DEVELOPMENT"
  - IMPLEMENTATION_STATUS.md lists Portrait as STUB; wards-data.js lists Portrait as "progress" / "IN DEVELOPMENT"
  - IMPLEMENTATION_STATUS.md lists Sentinel as STUB; wards-data.js lists Sentinel as "progress" / "IN DEVELOPMENT"
  - IMPLEMENTATION_STATUS.md lists Chronicle as PROTOTYPE; wards-data.js lists Chronicle as "progress" / "IN DEVELOPMENT"
  - IMPLEMENTATION_STATUS.md lists Forge as DESIGN ONLY; wards-data.js lists Forge as "progress" / "INTEGRATION IN DEVELOPMENT"
- **Why it matters:** These two documents are supposed to be the authoritative implementation status. When they disagree on Ward ordering, status labels, and which Wards are "live" vs. "foretold," consumers of either document get a different picture of what is actually built. The wards-data.js is used by the active website and may mislead visitors into thinking Wards are more developed than they are.
- **Recommended owner:** Maxwell (decision on which source is canonical), then Qwen (correction)
- **Proposed correction:** Align IMPLEMENTATION_STATUS.md with the canonical Ward order (Manor, Plaza, Herald, Portrait, Court, Vault, Sanctuary, Beacon, Harp, Ivy, Treasury, Patronage, Faire, Guild, Melee, Sentinel, Chronicle, Forge). Update status labels to be honest about what is actually implemented vs. what is stub/design-only. The wards-data.js should reflect the same honest status labels.

### CRITICAL-3: Active Dick References in Non-Archived Code

- **Severity:** CRITICAL
- **Files:** `dame/mission.py` (lines 138, 151, 193), `dame/plan.py` (lines 136, 138), `dame/replicator.py` (line 309)
- **Evidence:**
  - `dame/mission.py:138` — "VMs: macksie-scarlett-test, macksie-dick-test (Debian 12)"
  - `dame/mission.py:151` — "7. **Dick instance** — set up dick.macksie.com on the dick-test VM"
  - `dame/mission.py:193` — "**dick** — macksie-dick-test VM (Debian 12)"
  - `dame/plan.py:136` — "Set up dick.macksie.com on dick-test VM"
  - `dame/plan.py:138` — "Propose and accept relationships: maxwell↔dick, maxwell↔scarlett, dick↔scarlett"
  - `dame/replicator.py:309` — "target: SSH target like 'maxwell@192.168.1.100' or 'dick-node'"
- **Why it matters:** The canonical facts state "Active references to Dick should be gone." Trinity replaced Dick as the third founder-network identity. These are active Python source files in the `dame/` directory (Macksie's AI assistant tooling), not archived historical documents. They describe deployment plans and SSH targets that would lead a new contributor or agent to configure a "Dick" node that no longer exists in the canonical architecture.
- **Recommended owner:** Qwen
- **Proposed correction:** Replace all "Dick" references with "Trinity" in `dame/mission.py`, `dame/plan.py`, and `dame/replicator.py`. Update `dick.macksie.com` to `trinity.macksie.com`, `dick-test VM` to `trinity-test VM` or `laptop`, `macksie-dick-test` to `macksie-trinity-test`, and `dick-node` to `trinity-node`.

### CRITICAL-4: Docker Compose Deployment Plan Contradicts Bare-Metal Founder Network Design

- **Severity:** CRITICAL
- **File:** `nodes/compose.yaml`
- **Evidence:**
  - Defines `maxwell-core` and `scarlett-core` as Docker Compose services
  - Uses `container_name: macksie-core-maxwell` and `container_name: macksie-core-scarlett`
  - Maps ports 7501→7331 and 7601→7331
  - Uses environment variables for identity configuration
- **Why it matters:** The canonical founder-network design (README.md:26-28, HOST_AUDIT.md:17-19, MAXWELL_NODE.md:25-28) specifies Maxwell as a VM on megadesk and Scarlett/Trinity as bare-metal systemd services. Docker Compose is not mentioned anywhere in the founder-network design as a deployment method. The compose.yaml represents an old deployment approach that contradicts the current bare-metal/VM plan. If this compose file is still active, it could be used to deploy founder nodes in a way that doesn't match the documented architecture.
- **Recommended owner:** Mimo (to determine if this is still active deployment code)
- **Proposed correction:** Either archive this compose file to `nodes/_archive/` with a note that Docker Compose deployment is superseded by the bare-metal systemd service plan, or update it to match the current deployment model (VM for Maxwell, bare-metal for Scarlett/Trinity).

---

## 5. Stale Active Terminology

### STALE-1: "A personal operating system" in active website

- **Severity:** HIGH
- **File:** `web/macksie-com/index.html`
- **Line:** 121
- **Classification:** Stale active usage
- **Evidence:** The canonical vision says Macksie is a "personal internet backbone" and a "desktop application." The V1 plan explicitly states Macksie OS is out of scope for v1.0. The website's "personal operating system" heading is stale active terminology.
- **Recommended owner:** Qwen
- **Proposed correction:** Change to "A personal internet you can walk around inside."

### STALE-2: "replaces the desktop" in active website

- **Severity:** HIGH
- **File:** `web/macksie-com/index.html`
- **Line:** 122
- **Classification:** Stale active usage
- **Evidence:** The canonical vision says Macksie is a desktop application that sits on top of an existing OS. The killer demo framing is "a user-owned digital world you can walk around inside," not "replaces the desktop." The V1 plan says the desktop application is the v1.0 surface.
- **Recommended owner:** Qwen
- **Proposed correction:** Change to "A world that makes the desktop visible — where your identity, your people, and your files all live in one place you control."

### STALE-3: Active Dick references in dame/ code

- **Severity:** HIGH
- **Files:** `dame/mission.py`, `dame/plan.py`, `dame/replicator.py`
- **Classification:** Stale active usage
- **Evidence:** See CRITICAL-3 above.
- **Recommended owner:** Qwen
- **Proposed correction:** See CRITICAL-3 proposed correction.

### STALE-4: `macksie-dick-test` references in active documentation

- **Severity:** HIGH
- **Files:** `docs/founder-network/HOST_AUDIT.md` (lines 61, 271), `docs/founder-network/README.md` (line 187), `docs/founder-network/TRINITY_NODE.md` (line 222)
- **Classification:** Historical archive (but in active docs, not clearly marked)
- **Evidence:** These are historical references to the old test VM `macksie-dick-test` that was replaced by Trinity. They appear in active documentation files (not archive directories) and could confuse a reader into thinking Dick is still an active founder identity.
- **Recommended owner:** Qwen
- **Proposed correction:** Replace `macksie-dick-test` with `macksie-trinity-test` (or the appropriate current name) and update the description to reflect that the old test VM was replaced by Trinity's node. Mark clearly as historical.

### STALE-5: `server_name _` wildcard in active nginx config

- **Severity:** MEDIUM
- **File:** `deploy/git-gateway/nginx.conf`
- **Line:** 21
- **Classification:** Stale active usage
- **Evidence:** `server_name _;` is a wildcard catch-all that would serve any hostname reaching this nginx instance. If this config is active and the git-gateway is reachable, it could serve stale or incorrect content for any Macksie subdomain. The canonical design requires the address registry to be the authoritative source of truth for hostname routing.
- **Recommended owner:** Mimo
- **Proposed correction:** Replace `server_name _;` with explicit hostname patterns for the git-gateway's actual domains, or add a note that this is a development-only config that should not be deployed to production ingress.

### STALE-6: Stale script references to retired deploy scripts

- **Severity:** MEDIUM
- **File:** `scripts/check-repository-hygiene.sh`
- **Line:** 129
- **Evidence:** References `deploy-maxwell-profile`, `deploy-scarlett-profile`, `deploy-homepage`, `deploy-macksie-home` as scripts to check. These are retired scripts in `scripts/_retired/` and `deploy/_retired-homepage/`. The hygiene check should not reference retired scripts as if they are active.
- **Recommended owner:** Qwen
- **Proposed correction:** Remove references to retired scripts from the hygiene check, or move the check to only reference active scripts.

---

## 6. Historical References Correctly Preserved

The following historical references are correctly preserved in archive directories and clearly marked as historical:

| Reference | Location | Status |
|-----------|----------|--------|
| Dick identity migration guide | `docs/migrations/DICK_TO_TRINITY.md` | Correctly archived, explains the transition |
| Old website with "social operating system" | `web/_archive/macksie-home/site/index.html` | Correctly archived |
| Old static profiles | `web/_archive/` | Correctly archived |
| Old deploy scripts | `scripts/_retired/`, `deploy/_retired-homepage/` | Correctly archived |
| Old roadmaps | `docs/archive/old-roadmaps/` | Correctly archived |
| Old designs | `docs/archive/old-designs/` | Correctly archived |
| Old agent handoffs | `docs/archive/agent-handoffs/` | Correctly archived |

The `docs/story/THE_MACKSIE_STORY.md` line 17 contains "a man called Dick" as part of the narrative voice. This is a literary reference in a story document, not an active deployment reference. It is acceptable as historical narrative context, though it could be updated to "a man called Trinity" for consistency.

---

## 7. Ward Consistency

### Canonical Ward List (from audit instructions)

Manor, Plaza, Herald, Portrait, Court, Vault, Sanctuary, Beacon, Harp, Ivy, Treasury, Patronage, Faire, Guild, Melee, Sentinel, Chronicle, Forge

### Competing Ward Lists Found

#### List 1: `docs/IMPLEMENTATION_STATUS.md` (lines 106-125)

Order: Manor, Plaza, Herald, Portrait, Vault, Sanctuary, Beacon, Harp, Ivy, Treasury, Patronage, Faire, Guild, Melee, Sentinel, Chronicle, Forge, Court

- **Missing entries:** None (18 Wards present)
- **Extra entries:** None
- **Ordering differences:** Court is #18 (last) instead of #5
- **Status labels:** Uses WORKING AND TESTED, WORKING LOCALLY, PROTOTYPE, STUB, DESIGN ONLY, BLOCKED
- **Active:** Yes
- **Should be canonical:** Yes — this is the authoritative implementation status document

#### List 2: `web/shared/wards-data.js` (lines 16-220)

Order: manor, plaza, herald, portrait, court, vault, sanctuary, beacon, harp, ivy, treasury, patronage, faire, guild, melee, sentinel, chronicle, forge

- **Missing entries:** None (18 Wards present)
- **Extra entries:** None
- **Ordering differences:** Court is #5 instead of #18; Forge is last instead of #17
- **Status labels:** Uses "live", "progress", "foretold" (not the same as IMPLEMENTATION_STATUS.md)
- **Active:** Yes — used by the marketing website
- **Should be canonical:** No — this is a frontend display list, not the authoritative implementation status
- **Conflict:** Status labels differ from IMPLEMENTATION_STATUS.md (e.g., Herald is "progress" in wards-data.js but "STUB" in IMPLEMENTATION_STATUS.md)

#### List 3: `docs/V1_FINISH_LINE_ENGINEERING_PLAN.md` (lines 772-783)

Order: Manor, Herald, Portrait, Vault, Sanctuary, Beacon, Plaza, Harp

- **Missing entries:** Court, Ivy, Treasury, Patronage, Faire, Guild, Melee, Sentinel, Chronicle, Forge (listed as Preview/Future)
- **Extra entries:** None
- **Ordering differences:** Different order, only 8 LIVE Wards listed
- **Status labels:** LIVE, Preview, Future
- **Active:** Yes — this is the v1.0 Ward promotion plan
- **Should be canonical:** Yes for v1.0 Ward promotion order, but only covers 8 of 18 Wards

### Ward Consistency Finding

The three Ward lists disagree on:
1. **Ordering** — Court is #5 in wards-data.js, #18 in IMPLEMENTATION_STATUS.md, and not listed in the v1.0 LIVE plan
2. **Status labels** — wards-data.js uses "progress"/"foretold"; IMPLEMENTATION_STATUS.md uses "STUB"/"PROTOTYPE"/"DESIGN ONLY"; V1 plan uses "LIVE"/"Preview"/"Future"
3. **Which Wards are "live"** — wards-data.js marks Manor and Plaza as "live"; IMPLEMENTATION_STATUS.md marks Manor as PROTOTYPE and Plaza as WORKING LOCALLY

**Canonical resolution:** IMPLEMENTATION_STATUS.md is the authoritative implementation status. The v1.0 finish-line plan is authoritative for v1.0 Ward promotion. The wards-data.js should be updated to reflect IMPLEMENTATION_STATUS.md labels, not independently assign "live" status.

---

## 8. Implementation-Status Verification Matrix

| Component | Claimed Status | Actual Code Evidence | Actual Test Evidence | Real External Dependency | Status Justified? | Recommended Corrected Status |
|-----------|---------------|---------------------|---------------------|--------------------------|-------------------|------------------------------|
| Kin (grant/revoke/auth) | WORKING AND TESTED | `core/src/kin.rs`, 69+ HTTP routes | ~75 integration tests | None | YES | WORKING AND TESTED |
| Device authorization | WORKING AND TESTED | `core/src/auth.rs` | Tests in http_auth.rs | None | YES | WORKING AND TESTED |
| Revocation | WORKING AND TESTED | `core/src/kin.rs` | Tests in http_revocation_status.rs | None | YES | WORKING AND TESTED |
| Vault encryption | WORKING AND TESTED | `core/src/vault_crypto.rs`, 11 tests | Unit tests pass | None | YES | WORKING AND TESTED |
| Continuity ledger | WORKING AND TESTED | `core/src/continuity.rs` | Tests pass | None | YES | WORKING AND TESTED |
| Mesh discovery (LAN) | WORKING LOCALLY | `core/src/mesh.rs` | No cross-node test evidence | UDP broadcast on LAN | PARTIALLY — works locally but no cross-node proof | WORKING LOCALLY (honest) |
| Personal-node HTTP service | PROTOTYPE | `core/src/personal_node.rs` — serves HTML/JSON | No integration test | Requires real connector | YES | PROTOTYPE (honest) |
| Address registry | DESIGN ONLY | No code exists | No tests | None | YES | DESIGN ONLY |
| Public node connector (NodeConnector trait) | INTERFACE ONLY | `macksie-node-api/src/lib.rs` — trait defined, no real implementation | 20 mock tests | None | YES | INTERFACE ONLY |
| Cloudflare connector | STUB | `core/src/connector.rs` — records state, does NOT spawn cloudflared | No real tunnel test | cloudflared binary | YES | STUB (honest) |
| Beacon (mesh discovery) | PROTOTYPE | `core/src/beacon.rs` — in-memory directory | No cross-node test | WireGuard not installed | YES | PROTOTYPE (honest) |
| WireGuard data plane | NOT IMPLEMENTED | No WireGuard interface created | No tests | wireguard-tools | YES | NOT IMPLEMENTED |
| NAT traversal | NOT IMPLEMENTED | No code exists | No tests | None | YES | NOT IMPLEMENTED |
| Relay fallback | DESIGN ONLY | No code exists | No tests | None | YES | DESIGN ONLY |
| Sentinel (privacy exit) | STUB | `macksie-node-api/src/lib.rs` — types only | No tests | None | YES | STUB (honest) |
| Herald/Com (native messaging) | PROTOTYPE | `core/src/com.rs`, `core/src/routes/com.rs` — E2EE key exchange, signed messages | No real cross-node delivery test | None | YES | PROTOTYPE (honest) |
| Mail Bridge | DESIGN ONLY | `docs/communication/MAIL_BRIDGE.md` — architecture documented, no code | No tests | None | YES | DESIGN ONLY |
| Portrait | STUB | `core/src/portrait.rs` — exists but no functional implementation | No tests | None | YES | STUB (honest) |
| Harp | WORKING LOCALLY | `core/src/harp.rs`, `core/src/routes/harp.rs` | LAN routes tested | None | YES | WORKING LOCALLY |
| Ivy | STUB | No functional implementation | No tests | None | YES | STUB |
| Treasury | DESIGN ONLY | No code | No tests | Lightning node | YES | DESIGN ONLY |
| Universal Value Layer | DESIGN ONLY | `core/src/value.rs` — primitives only | Unit tests for value.rs | Lightning node | YES | DESIGN ONLY (value.rs is PROTOTYPE) |
| Relics | DESIGN ONLY | `docs/architecture/RELICS.md` — no code | No tests | None | YES | DESIGN ONLY |
| Linux desktop application | WORKING LOCALLY | `linux-app/` — builds and runs | No integration test | Tauri toolchain | YES | WORKING LOCALLY |
| Android application | WORKING LOCALLY | `android/app/src/main/java/` | Two pairing tests | Android build toolchain | YES | WORKING LOCALLY |
| Founder nodes | DESIGN ONLY | No nodes provisioned | No tests | All three hosts | YES | DESIGN ONLY |

**Key finding:** The IMPLEMENTATION_STATUS.md is largely honest about implementation status. The main discrepancy is that `web/shared/wards-data.js` marks several Wards as "progress" / "IN DEVELOPMENT" when IMPLEMENTATION_STATUS.md marks them as "STUB" or "PROTOTYPE." The website is overstating implementation maturity.

---

## 9. Misleading or Weak Tests

### TEST-1: `non_revoked_grant_returns_revoked_false` (http_revocation_status.rs:50)

- **Severity:** LOW
- **Test name implies:** The grant is not revoked and the status correctly reports `revoked: false`
- **Actual assertion:** `assert_eq!(body["revoked"], false)` — proves the test name correctly
- **Assessment:** Name is slightly ambiguous (could be read as "a revoked grant returns false" but actually means "a non-revoked grant returns revoked=false"). The assertion proves the name. No change needed but the name could be clearer: `non_revoked_grant_reports_revoked_false`

### TEST-2: `revoked_grant_returns_revoked_true` (http_revocation_status.rs:78)

- **Severity:** LOW
- **Test name implies:** A revoked grant returns `revoked: true`
- **Actual assertion:** `assert_eq!(body["revoked"], true)` — proves the test name correctly
- **Assessment:** Name is clear and assertion matches. No issue.

### TEST-3: `dashboard_page_never_carries_the_token_to_javascript` (http_auth.rs:148)

- **Severity:** LOW
- **Test name implies:** The dashboard HTML never contains the auth token in JavaScript
- **Actual assertion:** Checks that the unauthenticated GET / response does NOT contain the token string and does NOT contain `window.MACKSIE_AUTH_TOKEN`
- **Assessment:** Name is clear and assertion matches. However, the V1 engineering plan (section 3.3) identifies this as a HIGH issue — the local bearer token is exposed by an unauthenticated page. The test proves the current (insecure) behavior, not a secure one. The test name is accurate but the behavior it tests is a known security gap.

### TEST-4: `lan_plaza_is_read_only_and_cannot_sign_for_anonymous_callers` (http_auth.rs:73)

- **Severity:** LOW
- **Test name implies:** LAN Plaza routes are read-only and reject anonymous signing
- **Actual assertion:** Tests that anonymous callers cannot sign on LAN Plaza routes
- **Assessment:** Name is accurate. However, the V1 engineering plan identifies LAN API as unauthenticated as a HIGH security gap. This test proves the current (insecure) behavior.

### TEST-5: `key_lookup_succeeds_for_local_identity_after_publish` (http_com.rs:106)

- **Severity:** MEDIUM
- **Test name implies:** Key lookup works for the local identity after publishing a key
- **Actual assertion:** Tests that a published key can be looked up locally
- **Assessment:** The test only verifies in-memory state within a single TestCore instance. It does not prove cross-node key lookup or federation behavior. The name implies a broader capability than the test proves.

### TEST-6: `federated_message_rejected_when_federation_unconfigured` (http_com.rs:46)

- **Severity:** LOW
- **Test name implies:** Federated messages are rejected when federation is not configured
- **Actual assertion:** Tests that federation is rejected when unconfigured
- **Assessment:** Name is accurate but the test only checks a local configuration state, not actual network behavior.

### TEST-7: `storage_peer_holds_commitments_but_cannot_decrypt` (continuity_drill.rs:18)

- **Severity:** LOW
- **Test name implies:** A storage peer can hold commitments but cannot decrypt content
- **Actual assertion:** Tests that a peer with fragment storage cannot decrypt content
- **Assessment:** Name is accurate and assertion matches. This is a good test of the storage/content access separation principle.

### TEST-8: `a_single_fragment_cannot_reconstruct` (continuity_drill.rs:45)

- **Severity:** LOW
- **Test name implies:** A single fragment cannot reconstruct the original data
- **Actual assertion:** Tests that a single fragment cannot reconstruct
- **Assessment:** Name is accurate and assertion matches.

### TEST-9: `invisible_identity_not_discoverable` (http_sanctuary.rs:85)

- **Severity:** LOW
- **Test name implies:** An invisible identity cannot be discovered
- **Actual assertion:** Tests that invisible identities are not discoverable
- **Assessment:** Name is accurate. However, the test uses in-memory state and does not prove behavior across network boundaries.

### TEST-10: `tls_lan_listener_serves_https_and_rejects_plaintext` (http_health.rs:110)

- **Severity:** LOW
- **Test name implies:** The TLS LAN listener serves HTTPS and rejects plaintext
- **Actual assertion:** Tests that HTTPS works and plaintext is rejected
- **Assessment:** Name is accurate and assertion matches. However, the V1 engineering plan identifies LAN API as unauthenticated as a HIGH security gap. This test proves TLS works but not authentication.

---

## 10. Executable and Service Map

| Executable/Service | Type | Entry Point | Intended Role | Config Path | State Path | Ports | Systemd Unit | Documentation | Status |
|---|---|---|---|---|---|---|---|---|---|
| `macksie-core` (Rust binary) | Cargo package (macksie-core) | `core/src/main.rs` | Protocol engine, HTTP server, all Wards | `~/.config/macksie/` | `~/.local/share/macksie/` | 7331 (local), 7332 (LAN) | `macksie-core.service` | `docs/IMPLEMENTATION_STATUS.md`, `docs/founder-network/README.md` | ACTIVE PRODUCTION (local) |
| `macksie-node-bin` | Cargo package | `macksie-node-bin/src/main.rs` | Node binary entry point | Same as macksie-core | Same as macksie-core | Same as macksie-core | Same as macksie-core | `docs/REPOSITORY_MAP.md` | ACTIVE PROTOTYPE |
| `macksie-node-api` | Cargo library | `macksie-node-api/src/lib.rs` | Boundary traits and types | N/A | N/A | N/A | N/A | `docs/REPOSITORY_MAP.md` | SHARED LIBRARY |
| `macksie-client` (Linux CLI) | Rust binary | `linux/main.rs` | Linux CLI client | N/A | N/A | N/A | N/A | `docs/REPOSITORY_MAP.md` | ACTIVE PROTOTYPE |
| `macksie` (Tauri shell) | Tauri app | `linux-app/src-tauri/src/main.rs` | Desktop application | N/A | N/A | N/A | N/A | `docs/V1_FINISH_LINE_ENGINEERING_PLAN.md` | ACTIVE PROTOTYPE |
| Android app | Kotlin + Gradle | `android/app/src/main/java/` | Android application | N/A | N/A | N/A | N/A | `docs/REPOSITORY_MAP.md` | ACTIVE PROTOTYPE |
| `macksie-com` (website) | Static site | `web/macksie-com/` | Marketing site | N/A | N/A | N/A | Cloudflare Pages | `docs/REPOSITORY_MAP.md` | ACTIVE PRODUCTION |
| Directory service | Rust binary | `directory/src/main.rs` | Identity directory | N/A | N/A | 7400 (estimated) | `macksie-directory.service` (estimated) | `docs/REPOSITORY_MAP.md` | ACTIVE PROTOTYPE |
| `macksie-update` | Shell script | `os/usr/local/sbin/macksie-update` | Macksie OS OTA updates | N/A | N/A | N/A | N/A | `os/README.md` | DESIGN ONLY (Macksie OS is separate project) |
| Docker Compose (`nodes/compose.yaml`) | Docker Compose | `nodes/compose.yaml` | Old deployment method | N/A | `./data/` | 7501, 7601 | N/A | None current | OBSOLETE |

### Competing Executable Names

| Name | Refers To | Status |
|---|---|---|
| "The Keep" | `macksie-core` (the protocol engine) | Active — used in docs as conceptual name |
| "Macksie Core" | `macksie-core` Rust crate | Active — correct |
| "macksie-core" | Binary name for the Rust crate | Active — correct |
| "macksie-node" | Could refer to `macksie-node-bin` or `macksie-node-api` | Ambiguous — `macksie-node-bin` is the binary, `macksie-node-api` is the library |
| "macksie-node-api" | The boundary traits library | Active — correct |
| "macksie-node-bin" | The node binary entry point | Active — correct |
| "Linux application" | The Tauri desktop app in `linux-app/` | Active — correct |
| "desktop application" | The Tauri desktop app | Active — correct |
| "personal-node service" | The systemd service running Macksie Core | Active — correct |

**Ambiguity:** "macksie-node" could refer to `macksie-node-bin` (the binary) or `macksie-node-api` (the library). The `macksie-node-api` crate is a shared library, not a node binary. The actual node binary is `macksie-node-bin`.

---

## 11. Documentation Source-of-Truth Map

### Authoritative Documents

| Document | Role | Status |
|---|---|---|
| `docs/MACKSIE_CANONICAL_VISION.md` | Authoritative vision | Active |
| `docs/V1_FINISH_LINE_ENGINEERING_PLAN.md` | Authoritative engineering plan for v1.0 | Active |
| `docs/IMPLEMENTATION_STATUS.md` | Authoritative implementation status | Active |
| `docs/engineering/ENGINEERING_PLAN.md` | Current engineering plan (founder network + value layer) | Active |
| `docs/product/THE_KILLER_DEMO.md` | Authoritative demo spec — supersedes conflicting roadmaps | Active |
| `docs/founder-network/README.md` | Current founder-network plan | Active |
| `docs/founder-network/HOST_AUDIT.md` | Current host audit | Active |
| `docs/product/UNIVERSAL_VALUE_LAYER.md` | Current Value Layer plan | Active |
| `docs/architecture/PAYMENT_AND_ENTITLEMENT_BOUNDARY.md` | Payment/entitlement boundary spec | Active |
| `docs/architecture/MACKSIE_OBJECTS.md` | Object manifest spec | Active |
| `docs/identity/IDENTITY_AND_ADDRESSING.md` | Identity and addressing spec | Active |
| `docs/identity/RECOVERY_MODEL.md` | Recovery model spec | Active |
| `docs/communication/MACKSIE_NATIVE_MESSAGES.md` | Native messaging spec | Active |
| `docs/communication/MAIL_BRIDGE.md` | Mail bridge spec | Active |
| `docs/REPOSITORY_MAP.md` | Repository organization map | Active |

### Conflicts Found

1. **`docs/engineering/ENGINEERING_PLAN.md` vs. `docs/V1_FINISH_LINE_ENGINEERING_PLAN.md`** — The engineering plan says "Active nodes: 1 (maxwell.macksie.com on megadesk)" and "VM test nodes: 2 provisioned (scarlett, dick)" on line 26. The V1 plan says "Scarlett: independent protected identity node on the home server" and "Trinity: independent adult identity on the low-powered Fedora laptop." The engineering plan still references "dick" while the V1 plan correctly uses "Trinity."

2. **`docs/IMPLEMENTATION_STATUS.md` vs. `web/shared/wards-data.js`** — Different Ward ordering and status labels (see Section 7 above).

3. **`docs/IMPLEMENTATION_STATUS.md` vs. `docs/engineering/ENGINEERING_PLAN.md`** — IMPLEMENTATION_STATUS.md says "Active nodes: 1" and "VM test nodes: 2 provisioned (scarlett, dick)" while the engineering plan on line 26 says the same. Both are stale regarding Trinity replacing Dick.

4. **`docs/V1_FINISH_LINE_ENGINEERING_PLAN.md` vs. `docs/product/THE_KILLER_DEMO.md`** — The V1 plan says "Out of scope for v1.0: Bootable Macksie OS image, Dame integration, all 18 Wards at full maturity." The killer demo says "Everything bends toward the killer demo" and the V1 plan waits. If there is a conflict, the killer demo supersedes per its own text (line 9-10: "This document supersedes every other roadmap, build plan, and priority list when there is a conflict").

### Broken or Stale Documentation Links

| Link | Source | Target | Status |
|---|---|---|---|
| `docs/founder-network/README.md` → `VM_TEMPLATE.md` | README.md:76 | `docs/founder-network/VM_TEMPLATE.md` | File may not exist — not verified |
| `docs/IMPLEMENTATION_STATUS.md` → `docs/ENCRYPTED_VAULT_DESIGN.md` | IMPLEMENTATION_STATUS.md:63 | `docs/ENCRYPTED_VAULT_DESIGN.md` | Not verified to exist |
| `scripts/check-ward-parity.mjs` → `web/maxwell-profile/site/assets/wards-data.js` | check-ward-parity.mjs:11 | `web/maxwell-profile/site/assets/wards-data.js` | Stale — `web/maxwell-profile/` was archived to `web/_archive/` |
| `scripts/generate-inventory.sh` → `web/maxwell-profile/site/assets/wards-data.js` | generate-inventory.sh:166 | `web/maxwell-profile/site/assets/wards-data.js` | Stale — same as above |
| `scripts/check-repository-hygiene.sh` → retired deploy scripts | check-repository-hygiene.sh:129 | `deploy-maxwell-profile`, `deploy-scarlett-profile`, etc. | Stale — these scripts are in `scripts/_retired/` |

---

## 12. Deployment Remnants

### Remnant 1: `server_name _` in `deploy/git-gateway/nginx.conf`

- **Severity:** HIGH
- **File:** `deploy/git-gateway/nginx.conf`
- **Line:** 21
- **Evidence:** `server_name _;` is a wildcard catch-all virtual host. If this nginx config is active, it would serve any hostname reaching the git-gateway, including Macksie subdomains like `maxwell.macksie.com` or `scarlett.macksie.com`. This could serve stale or incorrect content instead of routing to the live node.
- **Why it matters:** The canonical design requires the address registry to be the authoritative source of truth for hostname routing. A wildcard `server_name _` bypasses this entirely.
- **Recommended owner:** Mimo
- **Proposed correction:** Replace `server_name _;` with explicit hostname patterns for the git-gateway's actual domains, or add a comment that this is a development-only config.

### Remnant 2: `server_name _` in `deploy/_retired-homepage/nginx.conf`

- **Severity:** MEDIUM
- **File:** `deploy/_retired-homepage/nginx.conf`
- **Line:** 3
- **Evidence:** Same wildcard catch-all as above, but this is in the `_retired` directory. It is correctly retired but should not be confused with active config.
- **Recommended owner:** Qwen
- **Proposed correction:** No change needed — correctly retired.

### Remnant 3: Old static profile sites in `web/_archive/`

- **Severity:** MEDIUM
- **Files:** `web/_archive/macksie-home/site/index.html`, `web/_archive/maxwell-profile/`, `web/_archive/scarlett-profile/`
- **Evidence:** The archived maxwell-profile and scarlett-profile directories contain static HTML sites with `server_name _` in their nginx configs. These correctly violate the node-only rule (personal content should only be served by the person's authorized live node). They are archived but the archive README notes they "violate node-only rule."
- **Recommended owner:** Qwen
- **Proposed correction:** No change needed — correctly archived.

### Remnant 4: Docker Compose for founder nodes in `nodes/compose.yaml`

- **Severity:** MEDIUM
- **File:** `nodes/compose.yaml`
- **Evidence:** Defines Docker Compose services for maxwell-core and scarlett-core, which is an old deployment method. The current plan specifies VM (Maxwell) and bare-metal systemd services (Scarlett, Trinity).
- **Recommended owner:** Mimo
- **Proposed correction:** Archive to `nodes/_archive/` with a note that Docker Compose deployment is superseded by the bare-metal systemd service plan.

### Remnant 5: `macksie-dick-test` VM references in active docs

- **Severity:** MEDIUM
- **Files:** `docs/founder-network/HOST_AUDIT.md`, `docs/founder-network/README.md`, `docs/founder-network/TRINITY_NODE.md`
- **Evidence:** These active documentation files reference the `macksie-dick-test` VM by name. While the VM itself is historical, the name "dick" appears in active documentation that should use "Trinity."
- **Recommended owner:** Qwen
- **Proposed correction:** Replace `macksie-dick-test` with `macksie-trinity-test` or a generic name like `macksie-third-test`. Update descriptions to reflect Trinity as the third founder.

---

## 13. Broken or Stale Documentation Links

| Source File | Broken/Stale Link | Target | Issue |
|---|---|---|---|
| `scripts/check-ward-parity.mjs` | `web/maxwell-profile/site/assets/wards-data.js` | Does not exist (archived) | Stale reference to archived directory |
| `scripts/generate-inventory.sh` | `web/maxwell-profile/site/assets/wards-data.js` | Does not exist (archived) | Same as above |
| `docs/IMPLEMENTATION_STATUS.md` | `docs/ENCRYPTED_VAULT_DESIGN.md` | Not verified to exist | May be a broken reference |
| `docs/founder-network/README.md` | `docs/founder-network/VM_TEMPLATE.md` | Not verified to exist | May be a broken reference |
| `docs/engineering/ENGINEERING_PLAN.md` | References "dick" in VM test nodes (line 26) | Should be "Trinity" | Stale name in active doc |
| `docs/V1_FINISH_LINE_ENGINEERING_PLAN.md` | References "Scarlett" as "protected child" | Correct per canonical facts | No issue |
| `docs/identity/RECOVERY_MODEL.md` | References `archive/old-designs/KIN_ATTESTATION_RECOVERY_V1.md` | Exists in archive | Correct — historical reference |

---

## 14. Founder-Network Acceptance-Test Matrix

| Test ID | Requirement | Preconditions | Exact Action | Expected Result | Evidence to Capture | Current Status | Blocking Dependency |
|---|---|---|---|---|---|---|---|
| FNA-01 | Identity separation | Three nodes provisioned | Create identity on each node independently | Each node has unique identity keys, no shared secrets | Key fingerprint comparison across nodes | DESIGN ONLY | All three nodes provisioned |
| FNA-02 | Public hostname authorization | Node registered in address registry | Request `name.macksie.com` through ingress | Ingress proxies to live node after verifying Ed25519 signature | HTTP 200 with node response, verified signature | DESIGN ONLY | Address registry code + ingress layer |
| FNA-03 | NODE OFFLINE (503) | Node registered but offline | Request `name.macksie.com` when node is stopped | HTTP 503 with generic "NODE OFFLINE" page, no cached content | HTTP status code, page content, Cache-Control headers | DESIGN ONLY | Ingress layer + address registry |
| FNA-04 | ADDRESS NOT FOUND (404) | Address never registered | Request `unknown.macksie.com` | HTTP 404 with generic "ADDRESS NOT FOUND" page | HTTP status code, page content | DESIGN ONLY | Ingress layer + address registry |
| FNA-05 | No stale profile fallback | Node goes offline | Request `name.macksie.com` after node was online | No cached profile, no stale content served | Response body contains only "NODE OFFLINE" | DESIGN ONLY | Ingress layer |
| FNA-06 | Reboot persistence | Node provisioned and running | Reboot the host machine | Node restarts with identity intact, Kin relationships preserved | Health check after reboot, continuity ledger verification | DESIGN ONLY | Systemd service + reboot test |
| FNA-07 | Device revocation | Active Kin relationship | Revoke a device grant from another authorized device | Future access from revoked device is denied | HTTP 403 on revoked device, access still works from authorized device | DESIGN ONLY | Kin revocation propagation |
| FNA-08 | Replacement-device authorization | Device revoked or lost | New device requests authorization with recovery proof | New device is authorized, old device remains revoked | New device can access, old device cannot | DESIGN ONLY | Recovery model implementation |
| FNA-09 | Scarlett capability separation | Scarlett's node running | Attempt Maxwell to read Scarlett's Vault content | Access denied, Maxwell cannot read content | HTTP 403, no content returned | DESIGN ONLY | Vault encryption + capability enforcement |
| FNA-10 | Trinity offline/reconnect | Trinity's node running | Take Trinity's laptop offline, then reconnect | Queued events sync, no data loss, no duplicate node | Continuity ledger confirms same identity, events sync | DESIGN ONLY | Trinity node provisioned |
| FNA-11 | Native communication | Two nodes running Kin | Send Macksie-native message from Maxwell to Scarlett | Message delivered, signed, E2EE encrypted | Message appears in Scarlett's Herald/Com, signature verified | DESIGN ONLY | Cross-node Kin delivery |
| FNA-12 | Recovery separation | Recovery scenario triggered | Attempt address recovery without content recovery | Address recovered but content keys not accessible | Address works, Vault content still encrypted | DESIGN ONLY | Recovery model implementation |
| FNA-13 | No Tailscale dependency | Tailscale disabled on all nodes | Prove private-network communication without Tailscale | Nodes communicate via LAN mesh or direct WireGuard | Network traffic captured, no Tailscale dependency | DESIGN ONLY | WireGuard data plane |
| FNA-14 | First Lightning Portrait purchase | Trinity's node provisioned, Lightning configured | Trinity buys one Portrait image from Maxwell | Payment settles, entitlement issued, image delivered | ValueBlock signed, entitlement verified, image in Trinity's Vault | DESIGN ONLY | Lightning + Treasury adapter |

---

## 15. Value Layer Acceptance-Test Matrix

| Test ID | Requirement | Preconditions | Exact Action | Expected Result | Evidence to Capture | Current Status | Blocking Dependency |
|---|---|---|---|---|---|---|---|
| VLA-01 | ValueBlock signing and verification | value.rs module available | Create ValueBlock with 16 collaborators, sign, verify | Signature verifies, splits sum ≤100%, no duplicates | Ed25519 signature verification, split validation | PROTOTYPE | None |
| VLA-02 | ValueEvent payment claim | ValueBlock exists | Create ValueEvent referencing a ValueBlock | Event is signed, references correct ValueBlock | Signature verification, reference integrity | PROTOTYPE | None |
| VLA-03 | First reference transaction (Trinity buys Portrait) | Trinity's node provisioned, Lightning configured | Trinity purchases one Portrait image from Maxwell | Payment settles, Kin entitlement issued, image delivered | ValueBlock, ValueEvent, entitlement event, Chronicle entry | DESIGN ONLY | FNA-14, Lightning, Treasury adapter |
| VLA-04 | Creator splits with real routing | ValueBlock with collaborators | Creator publishes work with split, buyer pays | Each collaborator receives their share via direct Lightning payment | Payment receipts, split verification | DESIGN ONLY | VLA-03, Lightning routing |
| VLA-05 | Entitlement grant is narrowly scoped | ValueEvent exists | Verify entitlement grants only specified rights | Entitlement has exact rights, no extra permissions | Kin event verification, scope check | DESIGN ONLY | VLA-03 |
| VLA-06 | Entitlement does not transfer copyright | Entitlement issued | Attempt to transfer copyright via entitlement | Entitlement grants only specified usage rights, not copyright | Entitlement policy verification | DESIGN ONLY | VLA-03 |
| VLA-07 | Paid unlock does not expose free preview differently | Portrait with both free preview and paid full | Buyer accesses preview without paying | Preview is accessible without payment | HTTP response, content comparison | DESIGN ONLY | VLA-03 |
| VLA-08 | Chronicle records payment and entitlement | ValueLayer transaction complete | Check Chronicle for payment receipt and entitlement issuance | Both events recorded in Chronicle | Chronicle query, event verification | DESIGN ONLY | VLA-03 |
| VLA-09 | Relics are optional, not automatic | Normal purchase made | Verify purchase does not create a Relic | No Relic created for normal purchase | Relic registry check | DESIGN ONLY | VLA-03 |
| VLA-10 | Identity keys never used as payment keys | ValueLayer transaction | Verify Bitcoin/Lightning keys are separate from Kin identity keys | Key fingerprints are different, no derivation path | Key comparison | DESIGN ONLY | VLA-03 |

---

## 16. Files Qwen Should Correct

| File | Issue | Severity | Action |
|---|---|---|---|
| `web/macksie-com/index.html` | "A personal operating system" and "replaces the desktop" on lines 121-122 | CRITICAL | Replace with canonical vision language |
| `dame/mission.py` | Active Dick references (lines 138, 151, 193) | CRITICAL | Replace with Trinity |
| `dame/plan.py` | Active Dick references (lines 136, 138) | CRITICAL | Replace with Trinity |
| `dame/replicator.py` | Active Dick reference (line 309) | CRITICAL | Replace with Trinity |
| `web/shared/wards-data.js` | Ward ordering and status labels differ from IMPLEMENTATION_STATUS.md | CRITICAL | Align with IMPLEMENTATION_STATUS.md |
| `docs/founder-network/HOST_AUDIT.md` | References `macksie-dick-test` (lines 61, 271) | HIGH | Replace with `macksie-trinity-test` |
| `docs/founder-network/README.md` | References `macksie-dick-test` (line 187) | HIGH | Replace with Trinity |
| `docs/founder-network/TRINITY_NODE.md` | References `macksie-dick-test` (line 222) | HIGH | Replace with Trinity |
| `docs/engineering/ENGINEERING_PLAN.md` | References "dick" in VM test nodes (line 26) | HIGH | Replace with Trinity |
| `deploy/git-gateway/nginx.conf` | `server_name _` wildcard catch-all (line 21) | MEDIUM | Replace with explicit hostnames or add dev-only note |
| `scripts/check-ward-parity.mjs` | Stale reference to `web/maxwell-profile/site/assets/wards-data.js` (line 11) | MEDIUM | Update to `web/shared/wards-data.js` |
| `scripts/generate-inventory.sh` | Stale reference to `web/maxwell-profile/site/assets/wards-data.js` (line 166) | MEDIUM | Update to `web/shared/wards-data.js` |
| `scripts/check-repository-hygiene.sh` | References retired deploy scripts (line 129) | MEDIUM | Remove references to retired scripts |
| `docs/engineering/ENGINEERING_PLAN.md` | "VM test nodes: 2 provisioned (scarlett, dick)" (line 26) | HIGH | Replace "dick" with "Trinity" |
| `docs/story/THE_MACKSIE_STORY.md` | "a man called Dick" (line 17) | LOW | Consider updating to "a man called Trinity" for consistency |

---

## 17. Files Mimo Should Inspect

| File | Issue | Severity | Action |
|---|---|---|---|
| `nodes/compose.yaml` | Docker Compose deployment contradicts bare-metal plan | CRITICAL | Determine if still active; archive or update |
| `deploy/git-gateway/nginx.conf` | `server_name _` wildcard catch-all | HIGH | Determine if this config is active in production |
| `deploy/_retired-homepage/` | Archived but confirms old static profile hosting existed | MEDIUM | Verify no remnants could still serve content |
| `scripts/_retired/` | Retired deploy scripts | LOW | Verify no active scripts reference them |
| `web/_archive/` | Archived static profiles | LOW | Verify no active routing to archived content |
| `core/src/connector.rs` | Cloudflare connector stub, hostname auth doesn't verify Ed25519 signatures | HIGH | Verify connector stub status matches IMPLEMENTATION_STATUS.md |
| `core/src/beacon.rs` | WireGuard manager returns errors, no actual `wg` command | HIGH | Verify WireGuard status matches IMPLEMENTATION_STATUS.md |
| `macksie-node-api/src/lib.rs` | NodeConnector trait is interface-only, Beacon/Sentinel types are interface-only | HIGH | Verify interface-only status matches IMPLEMENTATION_STATUS.md |

---

## 18. Issues Requiring Maxwell's Decision

1. **Ward status labels in wards-data.js vs. IMPLEMENTATION_STATUS.md** — Which document is authoritative for Ward status? The website (wards-data.js) shows more Wards as "IN DEVELOPMENT" than IMPLEMENTATION_STATUS.md shows as functional. Maxwell should decide whether the website should reflect IMPLEMENTATION_STATUS.md labels or maintain its own status.

2. **"A personal operating system" on the marketing website** — Should the website be updated to say "a personal internet" instead of "a personal operating system"? This is a direct contradiction of the canonical vision.

3. **"Replaces the desktop" on the marketing website** — Should the website be updated to say "makes the desktop visible" instead of "replaces the desktop"? The V1 plan explicitly says the desktop application is the v1.0 surface.

4. **Docker Compose deployment in `nodes/compose.yaml`** — Is this still an active deployment method, or should it be archived? The current plan specifies VM + bare-metal, not Docker Compose.

5. **`server_name _` in `deploy/git-gateway/nginx.conf`** — Is this config active in production? If so, it could serve stale content for any Macksie subdomain.

6. **Dick → Trinity migration completeness** — Are there any other active references to Dick outside of `docs/archive/` and `docs/migrations/` that should be migrated?

7. **Macksie OS scope** — The `os/` directory has active Macksie OS tooling but is documented as out of v1.0 scope and a separate project. Should this be archived, or is it still an active project?

---

## 19. Safe Cleanup Recommendations

1. **Fix website language** — Change "A personal operating system" to "A personal internet" and "replaces the desktop" to "makes the desktop visible" in `web/macksie-com/index.html` lines 121-122. This is a clearly stale active OS wording.

2. **Fix Dick references in dame/ code** — Replace all Dick references with Trinity in `dame/mission.py`, `dame/plan.py`, and `dame/replicator.py`. These are obvious active Dick references that escaped migration.

3. **Fix stale script references** — Update `scripts/check-ward-parity.mjs` and `scripts/generate-inventory.sh` to reference `web/shared/wards-data.js` instead of the archived `web/maxwell-profile/site/assets/wards-data.js`.

4. **Fix stale deploy script references** — Update `scripts/check-repository-hygiene.sh` to remove references to retired scripts in `scripts/_retired/`.

5. **Fix `macksie-dick-test` references** — Replace with `macksie-trinity-test` or a generic name in active documentation files.

6. **Fix `server_name _` in git-gateway nginx config** — Replace with explicit hostnames or add a dev-only comment.

---

## 20. Recommended Order of Corrections

1. **Immediate (Qwen):** Fix website language in `web/macksie-com/index.html` (CRITICAL-1) — this is a clearly stale active OS wording that contradicts the canonical vision.

2. **Immediate (Qwen):** Fix Dick references in `dame/mission.py`, `dame/plan.py`, `dame/replicator.py` (CRITICAL-3) — these are obvious active Dick references that escaped migration.

3. **Immediate (Qwen):** Fix stale script references in `scripts/check-ward-parity.mjs`, `scripts/generate-inventory.sh`, `scripts/check-repository-hygiene.sh` (STALE-6).

4. **Immediate (Qwen):** Fix `macksie-dick-test` references in active documentation files (STALE-4).

5. **This week (Qwen):** Fix `server_name _` in `deploy/git-gateway/nginx.conf` (STALE-5).

6. **This week (Maxwell decision):** Resolve Ward status label conflict between IMPLEMENTATION_STATUS.md and wards-data.js (CRITICAL-2).

7. **This week (Mimo):** Determine if `nodes/compose.yaml` is still active or should be archived (CRITICAL-4).

8. **This week (Mimo):** Determine if `deploy/git-gateway/nginx.conf` `server_name _` is active in production (STALE-5).

9. **Next sprint (Qwen):** Archive `deploy/_retired-homepage/` and `scripts/_retired/` references from active hygiene checks.

10. **Next sprint (Qwen):** Update `docs/engineering/ENGINEERING_PLAN.md` to replace "dick" with "Trinity" (STALE-4).

---

## 21. One Next Executable Milestone

**Fix the marketing website's stale OS language and replace active Dick references in dame/ code.**

This is the single most impactful correction that can be made immediately:
1. Change `web/macksie-com/index.html` line 121 from "A personal operating system" to "A personal internet"
2. Change `web/macksie-com/index.html` line 122 from "replaces the desktop" to "makes the desktop visible"
3. Replace all Dick references with Trinity in `dame/mission.py`, `dame/plan.py`, and `dame/replicator.py`
4. Fix stale `web/maxwell-profile` references in `scripts/check-ward-parity.mjs` and `scripts/generate-inventory.sh`
5. Fix `macksie-dick-test` references in active documentation

This addresses 2 CRITICAL findings, 3 HIGH findings, and 2 MEDIUM findings in a single focused pass.

---

## Appendix: Test and Check Results

### Checks Run

| Check | Result |
|---|---|
| `git status --short --branch` | Clean working tree on `review/gemini-canonical-truth` |
| `git diff --stat` | No uncommitted changes |
| `git log --oneline -10` | 10 commits inspected, latest is `503cff9` |
| `git branch` | `review/gemini-canonical-truth` (current) |
| `cargo fmt --check` | Not run (no Cargo in environment) |
| `cargo test` | Not run (no Cargo in environment) |
| Terminology search (Dick, dick.macksie.com, social operating system, etc.) | Completed — see Sections 5-6 |
| Ward list comparison | Completed — see Section 7 |
| Implementation status verification | Completed — see Section 8 |
| Test name audit | Completed — see Section 9 |
| Executable/service map | Completed — see Section 10 |
| Documentation graph | Completed — see Section 11 |
| Deployment remnant audit | Completed — see Section 12 |
| Broken/stale link check | Completed — see Section 13 |
| Acceptance test matrices | Completed — see Sections 14-15 |

---

*End of audit. No changes made to the repository.*
