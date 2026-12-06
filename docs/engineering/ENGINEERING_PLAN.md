# Engineering Plan — Founder Network and Universal Value Layer

> Two parallel tracks building toward a working three-person Macksie network
> with creator monetization.

**Last updated:** 2026-08-02

---

## 1. Current State

| Metric | Value |
|--------|-------|
| Rust source | ~12,700 lines in `core/src/` |
| Tests | 399 unit/integration tests |
| Unsafe code | Zero |
| TODO comments | Zero |
| Kin protocol | Working across nodes (7-step milestone complete) |
| Continuity ledger | Working (10-step drill proven) |
| Replication | Working (compress → encrypt → erasure → repair) |
| ValueBlock/ValueEvent | PROTOTYPE (signed splits, no payment routing) |
| Treasury | NOT IMPLEMENTED (Foretold) |
| Patronage | NOT IMPLEMENTED (Foretold) |
| Faire | NOT IMPLEMENTED (Foretold) |
| Active nodes | 1 (maxwell.macksie.com on megadesk) |
| VM test nodes | 2 provisioned (scarlett, dick) — not yet running Kin |

---

## 2. Two Parallel Tracks

### Track A: Founder Network

Build a real three-person Macksie network: Maxwell, Scarlett, and Trinity.
Each person operates their own node, runs Kin, and communicates through
Macksie Wards.

### Track B: Universal Value Layer

Enable creators to monetize content through Lightning payments, Kin
entitlements, and encrypted delivery. See `docs/product/UNIVERSAL_VALUE_LAYER.md`.

**Tracks are parallel but have one critical dependency:** Track B Phase 2
(the first reference transaction) requires Track A Phase 4 (Trinity's node
must exist).

---

## 3. Track A — Founder Network Phases

### Phase 1: Security Audit (completed 2026-07-30)
- Reviewed all 69+ HTTP routes for auth gaps
- Identified: no auth on local API, unauthenticated LAN writes, plaintext keys
- Created P1–P3 priority remediation plan

### Phase 2: Template and Packaging (in progress)
- Macksie Core as installable package (not just `cargo run`)
- Default configuration with sane security defaults
- Systemd service template
- Documentation for first-time node operators

### Phase 3: Maxwell's Node (current)
- Harden megadesk node (bearer token, file permissions, LAN auth)
- Kin protocol live and tested (7-step milestone ✅)
- Continuity and replication proven (prime directive ✅)
- Herald profile serving (maxwell.macksie.com)

### Phase 4: Scarlett's Node (next)
- Provision Scarlett's bare-metal service on the home server (macksie-server)
- Dedicated service account, storage, keys, config, backup
- Kin relationship: Maxwell ↔ Scarlett (accept, grant, revoke)
- Portrait Ward: Scarlett's photographs with Vault protection
- Sanctuary Ward: private spaces for protected child account
- Mail Bridge: email-compatible communication between nodes

### Phase 5: Trinity's Node (after Scarlett)
- Configure Trinity's bare-metal service on the laptop (Macksie Core already running)
- Kin relationship: Maxwell ↔ Trinity, Scarlett ↔ Trinity
- Three-node mesh: Beacon discovery, message routing
- Full three-person network operational

### Phase 6: Mail and Recovery
- Mail Bridge: send/receive email through Macksie
- Recovery authority: cross-node recovery tested
- Directory: honest node-death handling
- Chronicle: cross-node event synchronization

---

## 4. Track B — Universal Value Layer Phases

### Phase 0: Architecture (current)
- Document Universal value layer vision ✅ (this document set)
- Define Macksie Object manifest format (DESIGN ONLY)
- Define payment/entitlement boundary (DESIGN ONLY)
- Define threat model and privacy defaults (DESIGN ONLY)

### Phase 1: Support Any Object
- Extend `value_block_id` reference to Portrait, Ivy, Forge
- Add support button to Herald profiles
- Implement boost/tip `ValueEvent` recording
- **Status: NOT IMPLEMENTED**
- **Depends on:** nothing (can start now)

### Phase 2: One Real Paid Unlock
- Implement Treasury adapter for one Lightning wallet
- Complete 10-step payment-to-entitlement flow
- First reference transaction: Trinity buys Portrait image from Maxwell
- **Status: NOT IMPLEMENTED**
- **Depends on:** Track A Phase 5 (Trinity's node must exist)

### Phase 3: Creator Splits
- Route collaborator shares via direct Lightning payments
- Split manifest UI
- Multi-recipient payment verification
- **Status: NOT IMPLEMENTED** (ValueBlock arithmetic works; routing does not)
- **Depends on:** Phase 2

### Phase 4: Memberships and Licenses
- Recurring payment support (Patronage Ward)
- License grant and verification
- Time-limited access with honest expiration
- **Status: NOT IMPLEMENTED**
- **Depends on:** Phase 2

### Phase 5: Relics
- Optional collectible/edition layer
- Keepsakes, Editions, Tradable Relics
- See `docs/architecture/RELICS.md`
- **Status: DESIGN ONLY**
- **Depends on:** Phase 2

### Phase 6: Optional Public Anchoring
- Blockchain minting adapter
- Public provenance for Relics
- Never required for native operation
- **Status: DESIGN ONLY**
- **Depends on:** Phase 5

---

## 5. Key Milestones

| Milestone | Track | Target | Current Status |
|-----------|-------|--------|---------------|
| Kin protocol working across nodes | A | — | ✅ DONE (2026-07-31) |
| Continuity drill proven | A | — | ✅ DONE (2026-07-31) |
| Prime directive (10 Keeps) | A | — | ✅ DONE (2026-08-01) |
| Security audit complete | A | — | ✅ DONE (2026-07-30) |
| Value layer architecture documented | B | — | ✅ DONE (2026-08-02) |
| ValueBlock/ValueEvent prototype | B | — | ✅ PROTOTYPE |
| Local API bearer token auth | A | Next | NOT IMPLEMENTED |
| Scarlett's node running Kin | A | After auth | NOT IMPLEMENTED |
| Trinity's node running Kin | A | After Scarlett | NOT IMPLEMENTED |
| First real Lightning payment | B | After Trinity | NOT IMPLEMENTED |
| Creator splits with real routing | B | After first payment | NOT IMPLEMENTED |
| Three-person mesh operational | A | After Trinity | NOT IMPLEMENTED |

---

## 6. Document Map

| Document | Track | Phase |
|----------|-------|-------|
| `docs/product/UNIVERSAL_VALUE_LAYER.md` | B | 0 |
| `docs/architecture/MACKSIE_OBJECTS.md` | B | 0 |
| `docs/architecture/PAYMENT_AND_ENTITLEMENT_BOUNDARY.md` | B | 0 |
| `docs/architecture/CREATOR_SPLITS.md` | B | 0, 3 |
| `docs/architecture/RELICS.md` | B | 5 |
| `docs/security/VALUE_LAYER_THREAT_MODEL.md` | B | 0 |
| `docs/privacy/PAYMENT_PRIVACY.md` | B | 0 |
| `docs/KIN_ARCHITECTURE.md` | A | — |
| `docs/KIN_APP_V1.md` | A | — |
| `docs/HARP_TREASURY_V1.md` | B | 1 |
| `docs/IDENTITY_NEUTRAL_DESIGN.md` | A | — |
| `docs/ENCRYPTED_VAULT_DESIGN.md` | A | — |
| `core/src/value.rs` | B | prototype |
| `core/src/harp.rs` | B | prototype |

---

*No overlords. Small Crowds. Free people. Open code.*
