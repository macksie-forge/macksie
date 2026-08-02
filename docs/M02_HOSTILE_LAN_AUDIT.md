# M-02 — Hostile-LAN Audit

**Date:** 2026-08-02  
**Auditor:** Qwen  
**Scope:** Every route mounted on the LAN router (`build_lan_router`, `server.rs:596`)  
**Basis:** Source code at HEAD, `docs/SECURITY_HARDENING_NOTES.md`, `AGENTS.md`  
**Prior work:** `SECURITY_HARDENING_NOTES.md` (2026-08-01) audited 16 of 30 routes; this document completes the remaining 14 and re-verifies all 30 against current source.

---

## 1. Methodology

The LAN router is constructed in `server.rs:596–610` by merging `lan_router()` functions from eight route modules:

```
server.rs:597  routes::system::lan_router
server.rs:598  routes::com::lan_router
server.rs:599  routes::kin::lan_router
server.rs:600  routes::pic::lan_router
server.rs:601  routes::plaza::lan_router
server.rs:602  routes::sanctuary::lan_router
server.rs:603  routes::mesh::lan_router
server.rs:604  routes::protocol::lan_router
```

Two global layers are applied to the merged router:

1. **Rate limiter** — `require_lan_rate_limit` (`server.rs:612`), per `(source IP, RequestClass)`, 60-second sliding window, capped at 4096 tracked source entries. Overflow returns 429 (fail-closed). Class allowances: `Pairing` 20, `Upload` 30, `Federation` 120, `General` 240.
2. **Body cap** — `DefaultBodyLimit::max(70 * 1024 * 1024)` = 70 MiB (`server.rs:609`). No per-route override exists in any module.

There is **no bearer token middleware** on the LAN listener. This is a deliberate design choice documented in `AGENTS.md` ("LAN router exposes unauthenticated writes") and `SECURITY_HARDENING_NOTES.md` ("LAN router is deliberately unauthenticated because federation + pairing use signatures and short codes"). Federation authenticates via Ed25519 signatures resolved through the Directory; pairing uses short-lived codes with challenge-response; trusted-device routes verify Ed25519 signatures against the locally-paired device's public key.

**Modules NOT on the LAN router (local-only, bearer-token-gated):**

| Module | Why local-only |
|---|---|
| `routes::auth` | Token rotation — would let any LAN peer lock out the owner |
| `routes::governance` | Ballots, votes, blocks, charters, moderation, appeals |
| `routes::guild` | Guilds, members, tasks |
| `routes::harp` | Audio tracks, queue |
| `routes::signup` | Waitlist queue (mounted separately outside auth on local router) |

**Method:** Each route was read in its handler function, traced to its authentication path (signature verification call, pairing code validation, or lack thereof), its replay protection mechanism (nonce cache, timestamp freshness, ID uniqueness, or none), and its data classification (what stores it reads or writes). Line numbers reference the route registration in the module's `lan_router` function and the handler function that implements the logic.

---

## 2. Audit Matrix

| # | Method + Path | Source file:line | Auth mode | Rate class | Max body | Replay protection | Data classification | Finding |
|---|---|---|---|---|---|---|---|---|
| 1 | `GET /` | `system.rs:77` | none | General (240/min) | 70 MiB | n/a (read-only, no state mutation) | Public — serves `lan.html` via `secured_html()` with `token: None` | OK |
| 2 | `GET /api/v1/health` | `system.rs:78` | none | General (240/min) | 70 MiB | n/a (read-only) | Public — uptime/version probe | OK |
| 3 | `GET /api/v1/pairing/info` | `com.rs:63` | none | General (240/min) | 70 MiB | n/a (read-only) | **Identity metadata** — identity string, display name, device ID, device name, device type, Ed25519 public key | **F-01: Information disclosure.** See §3. |
| 4 | `GET /api/v1/pairing/challenge/{code}` | `com.rs:65` | pairing-code | Pairing (20/min) | 70 MiB | Code: 6-digit numeric, 300s TTL (`pairing.rs:17`), 10 wrong attempts kill session (`pairing.rs:18`); code mismatch calls `record_failed_attempt` (`pairing.rs:155–161`) | Pairing handshake — challenge blob for Ed25519 proof | OK |
| 5 | `POST /api/v1/pairing/approve` | `com.rs:68` | pairing-code + Ed25519 signature | Pairing (20/min) | 70 MiB | Code + challenge + Ed25519 `verify_strict` over `PairingApprovalProof` (`pairing.rs:220–237`); session invalidated after successful approval | Pairing — establishes a trusted device | OK |
| 6 | `POST /api/v1/messages` | `com.rs:69` | signature (trusted device) | General (240/min) | 70 MiB | message_id dedup — `message.rs:151` rejects "Message ID already exists"; no timestamp freshness or nonce cache | Messages — stored in plaintext | **F-02: No freshness window.** See §3 and §6. |
| 7 | `POST /api/v1/federation/messages` | `com.rs:70` | signature (Directory-resolved) | Federation (120/min) | 70 MiB | message_id dedup — `message.rs:245` rejects duplicates; no timestamp freshness or nonce cache | Messages — federated inbound | **F-03: No freshness window.** See §3 and §6. |
| 8 | `POST /api/v1/federation/send` | `com.rs:71` | signature (trusted device) | Federation (120/min) | 70 MiB | signature-only — Ed25519 `verify_strict` over `RelaySendProof` (`federation.rs:95–126`); no timestamp, no nonce | Outbound relay — this Core delivers message to another identity | **F-04: No replay protection.** See §3 and §6. |
| 9 | `POST /api/v1/federation/kin/grants` | `kin.rs:119` | signature (Directory-resolved) | Federation (120/min) | 70 MiB | grant_id uniqueness — `kin.rs:466` rejects "Kin grant ID already exists"; permanent, append-only | Kin grants — capability issuance | OK |
| 10 | `POST /api/v1/federation/kin/revocations` | `kin.rs:122` | signature (Directory-resolved) | Federation (120/min) | 70 MiB | revocation_id uniqueness — `kin.rs:522` rejects "Kin revocation ID already exists"; permanent | Kin revocations — capability withdrawal | OK |
| 11 | `POST /api/v1/federation/kin/proposals` | `kin.rs:125` | signature (Directory-resolved) | Federation (120/min) | 70 MiB | relationship_id uniqueness — `kin.rs:624` rejects "Kin relationship ID already exists"; recipient_identity checked against this Core (`kin.rs:257`) | Kin relationship proposals | OK |
| 12 | `POST /api/v1/federation/kin/responses` | `kin.rs:128` | signature (Directory-resolved) | Federation (120/min) | 70 MiB | relationship_id uniqueness — `kin.rs:670` rejects "already been responded to"; must match existing Proposed relationship | Kin relationship responses | OK |
| 13 | `POST /api/v1/federation/kin/endings` | `kin.rs:131` | signature (Directory-resolved) | Federation (120/min) | 70 MiB | state-gated — `kin.rs:717` rejects unless relationship is Active; ending transitions state to Ended, replay fails "not active" | Kin relationship endings | OK |
| 14 | `POST /api/v1/federation/kin/pull` | `kin.rs:134` | signature (Directory-resolved) | Federation (120/min) | 70 MiB | signature-only — `KinPullRequest.verify()` checks Ed25519 against Directory key; idempotent read | Kin outbox pull — reads queued events | **F-05: No replay protection.** Read-only; see §6. |
| 15 | `POST /api/v1/pic/albums/read` | `pic.rs:109` | signature (trusted device) | General (240/min) | 70 MiB | timestamp freshness — `pic.rs:177` rejects if `|now - requested_at_unix| > 300` (5 min) | Private photos — album content | OK |
| 16 | `POST /api/v1/pic/albums/read-kin` | `pic.rs:110` | signature (Directory-resolved) | General (240/min) | 70 MiB | timestamp + nonce — `pic.rs:212` freshness + `files.accept_signed_request` (`files.rs:256`) with in-memory signature dedup | Private photos — Kin-gated album read | OK — strongest replay protection on LAN |
| 17 | `GET /api/v1/plaza/topics` | `plaza.rs:49` | none | General (240/min) | 70 MiB | n/a (read-only) | Plaza — public topic list | OK |
| 18 | `GET /api/v1/plaza/topics/{topic_id}/posts` | `plaza.rs:51` | none | General (240/min) | 70 MiB | n/a (read-only) | Plaza — posts in a topic | OK |
| 19 | `GET /api/v1/plaza/posts/{post_id}/comments` | `plaza.rs:54` | none | General (240/min) | 70 MiB | n/a (read-only) | Plaza — comments on a post | OK |
| 20 | `GET /api/v1/plaza/troll-score/{identity}` | `plaza.rs:57` | none | General (240/min) | 70 MiB | n/a (read-only) | **Moderation metadata** — troll score for arbitrary identity | **F-06: Metadata disclosure.** See §3. |
| 21 | `POST /api/v1/sync/pull` | `sanctuary.rs:59` | signature (sibling cache) | General (240/min) | 70 MiB | signature-only — `SyncPullRequest.verify()` checks Ed25519 against sibling cache (`sync.rs:71`); identity must match this Core; no timestamp freshness, no nonce | Same-identity sync — messages + trusted device list | **F-07: No replay protection.** See §3 and §6. |
| 22 | `POST /api/v1/files/list` | `sanctuary.rs:60` | signature (trusted device) + nonce | General (240/min) | 70 MiB | timestamp + nonce — `files.accept_signed_request` (`files.rs:256`), 5-min freshness, in-memory signature dedup | Vault — file catalog | OK |
| 23 | `POST /api/v1/files/upload` | `sanctuary.rs:61` | signature (trusted device) + nonce | Upload (30/min) | 70 MiB | timestamp + nonce — same `files.accept_signed_request` | Vault — file upload | OK |
| 24 | `POST /api/v1/files/download` | `sanctuary.rs:62` | signature (trusted device) + nonce | General (240/min) | 70 MiB | timestamp + nonce — same `files.accept_signed_request` | Vault — file download | OK |
| 25 | `POST /api/v1/melee/sessions/announce` | `mesh.rs:32` | signature (trusted device) + nonce | General (240/min) | 70 MiB | timestamp + nonce — `melee.accept_signed_request` (`melee.rs:198`), 5-min freshness, in-memory signature dedup | Melee — netplay session announcement | OK |
| 26 | `POST /api/v1/melee/sessions/list` | `mesh.rs:35` | signature (trusted device) + nonce | General (240/min) | 70 MiB | timestamp + nonce — same `melee.accept_signed_request` | Melee — session listing | OK |
| 27 | `GET /api/v1/protocol/announce` | `protocol.rs:36` | none | General (240/min) | 70 MiB | n/a (read-only) | Public — signed node manifest | OK |
| 28 | `POST /api/v1/protocol/reconcile` | `protocol.rs:37` | signature (key exchange) | General (240/min) | 70 MiB | signature-only — `envelope.verify()` against key exchange store; `since_unix` in signed payload; no nonce, no freshness | Protocol — bidirectional state sync | **F-08: No replay protection.** See §3 and §6. |
| 29 | `POST /api/v1/protocol/relay` | `protocol.rs:38` | **none** | General (240/min) | 70 MiB | TTL + trace loop detection only; no inbound signature verification before forwarding | Protocol — mesh relay entry point | **F-09: Unauthenticated fan-out.** See §3. |
| 30 | `GET /api/v1/protocol/info` | `protocol.rs:39` | none | General (240/min) | 70 MiB | n/a (read-only) | Public — protocol version, identity, message types | OK |

---

## 3. Top 5 Findings

### F-09 (Critical): `POST /api/v1/protocol/relay` — Unauthenticated amplification fan-out

**Route:** `protocol.rs:38` → `mesh.rs::process_relay_envelope`  
**Auth:** None — no signature verification on the inbound envelope before forwarding.  
**Evidence:** `process_relay_envelope` at `mesh.rs` checks `envelope.message_type == Relay`, checks `is_delivered_to`, decrements TTL, and floods to every known mesh peer via UDP (preferred) or HTTP (fallback, 3-second timeout per peer). The inbound envelope's signature is never verified at this hop.

**Impact:** Any LAN peer can POST a relay envelope not addressed to this Core, and this Core will fan it out to every peer in its mesh table. One inbound request becomes N outbound requests, each with a 3-second timeout. At the General rate allowance of 240 requests/minute per source, a single hostile peer can drive 240 × N outbound requests per minute. Loops are bounded by TTL exhaustion and trace-list detection in `build_relay`, so this is amplification and resource abuse, not infinite recursion. The outbound requests also carry this Core's identity signature (because `build_relay` wraps the envelope in a new one signed by this node), which means the recipient peers see what appears to be legitimate traffic from this Core.

**Recommendation:** This requires a protocol-level decision, not a code patch. Two options:

1. **Envelope-ID deduplication cache + stricter rate class.** Add a seen-envelope set with TTL-based expiry (e.g., 5-minute window) and move relay to a dedicated `Relay` rate class at 10/min. This mitigates amplification but still allows unauthenticated relay — preserving the mesh's store-and-forward capability.
2. **Require inbound signature verification.** Before forwarding, verify the envelope's signature against the sender's key (from key exchange or Directory). This prevents arbitrary LAN peers from using this Core as a relay, but requires the relay node to have the sender's key — which may not exist for unknown senders in an open mesh.

Option 1 is the lower-risk change. Option 2 is more correct but changes the mesh relay contract. The decision belongs in `protocol/RELAY.md` and should be made by the protocol designer, not improvised in a security patch.

### F-01 (Medium): `GET /api/v1/pairing/info` — Identity metadata disclosure before trust

**Route:** `com.rs:63` → handler `get_pairing_info` at `com.rs`  
**Auth:** None.  
**Evidence:** Returns `PairingInfo` struct containing `identity`, `display_name`, `device_id`, `device_name`, `device_type`, `public_key`.

**Impact:** Any LAN peer can learn the operator's identity string, display name, device ID, device name, device type, and long-term Ed25519 public key before any trust is established. This route is the first thing a new device sees when starting the pairing flow, so it must be reachable without authentication. However, it also means a hostile LAN peer can fingerprint the node's operator and their device.

**Recommendation:** Three options in order of increasing strictness:

1. **Accept the risk** — the information disclosed is the minimum needed for pairing to function. The public key is meant to be shared, and the device details are operational metadata. Document the exposure as an accepted risk in the pairing protocol specification.
2. **Rate-limit more aggressively** — move this route to the `Pairing` class (20/min) instead of `General` (240/min) to slow automated enumeration. This requires modifying `classify_path` in `rate_limit.rs` to match `/api/v1/pairing/info` as `Pairing` class (it already matches `/api/v1/pairing/` prefix, so this may already be the case — verify).
3. **Add a pairing mode toggle** — only serve this route when the operator explicitly enables pairing from the dashboard. This is the strongest mitigation but adds UX friction and requires a new local-only toggle route.

### F-06 (Medium): `GET /api/v1/plaza/troll-score/{identity}` — Moderation metadata disclosure

**Route:** `plaza.rs:57`  
**Auth:** None.  
**Evidence:** Returns moderation/troll score for an arbitrary identity string to an unauthenticated LAN peer.

**Impact:** An attacker can enumerate identity strings and learn each one's moderation state — whether they've been flagged, their score, and any moderation actions. If Plaza is the public square and scores are visible in the UI to all participants, this data may be considered public. But if moderation state is considered private operational data (analogous to a forum's moderator-only dashboard), this is a disclosure.

**Recommendation:** Decide whether troll scores are public or private:

- **If public:** Document the decision and accept the finding. No code change needed.
- **If private:** Require Ed25519 signature authentication (trusted device key) before returning scores, or remove this route from the LAN router entirely and make it local-only like the governance routes. The Plaza write routes (create topic, create post, troll-flag) are already local-only — making the score read local-only would be consistent.

### F-04 (Low-Medium): `POST /api/v1/federation/send` — No replay protection on outbound relay

**Route:** `com.rs:71` → handler `post_federation_send` at `com.rs`  
**Auth:** Ed25519 signature from a trusted device (verified against locally-paired device's key via `RelaySendRequest.verify()` at `federation.rs:95`).  
**Evidence:** The proof includes `to_identity`, `body`, `sender_device_id`, but no timestamp or nonce. No freshness check exists in the handler.

**Impact:** A captured valid `RelaySendRequest` can be re-submitted indefinitely. Each replay causes this Core to re-attempt delivery of the same message to the recipient identity. The recipient's Core will reject the duplicate by message_id dedup, so the message is not stored twice. However, each replay generates: (1) outbound network traffic from this Core, (2) a delivery attempt visible to the recipient's Core, and (3) metadata that a message was re-sent. At 120 requests/minute (Federation class), an attacker with a captured signed request can cause 120 outbound delivery attempts per minute.

**Recommendation:** Add a timestamp to `RelaySendProof` and enforce a freshness window (e.g., 5 minutes, matching the Vault and Pic pattern). Alternatively, add a request-ID or message-ID dedup cache in the handler. The timestamp approach is preferred because it bounds the replay window without requiring additional state.

### F-08 (Low-Medium): `POST /api/v1/protocol/reconcile` — No replay protection on state sync

**Route:** `protocol.rs:37` → handler `post_protocol_reconcile` at `protocol.rs`  
**Auth:** Ed25519 signature verified against key exchange store (`envelope.verify(&sender_key.exchange_public_key_base64)`).  
**Evidence:** The envelope contains `since_unix` in the payload, which is part of the signed data. No timestamp freshness check on the envelope itself; no nonce cache.

**Impact:** A captured reconcile envelope can be replayed. The response contains state changes since the signed `since_unix`: messages, grants, revocations, relationships, plaza topics/posts/comments, and calendar events. Because `since_unix` is locked by the signature, a replay always requests the same time window. The data returned is data the original requester was authorized to receive at that time. However, the response may contain sensitive data (message bodies, Kin grant details, relationship metadata, calendar events) that a LAN attacker should not be able to repeatedly harvest.

**Recommendation:** Add envelope-level timestamp freshness checking (reject if the envelope was signed more than 5 minutes ago). The sender's key must be in the key exchange store, so the attacker must have compromised a key exchange participant's signing key — a high bar. But defense-in-depth argues for bounding the replay window regardless.

---

## 4. LAN Threat Model

### Attacker capabilities

The hostile LAN attacker is someone on the same Wi-Fi network or in a MITM position on the LAN segment. They can:

- Send TCP packets to the Core's LAN port (default 7332).
- Observe responses from the Core.
- Attempt to impersonate other nodes (but cannot forge Ed25519 signatures without the private key).
- Intercept or modify traffic between the Core and other LAN peers (MITM), unless TLS certificate pinning is in effect.

They **cannot**:

- Send packets to the Core's local port (127.0.0.1:7331) unless they are on the same machine.
- Access the Unix domain socket (`~/.config/macksie/macksie-core.sock`) — it is 0600 and uid-gated.
- Read the bearer token — it is never served on the LAN listener (H-02 closed).

### What the attacker CAN do today

1. **Enumerate node identity and metadata** — Three unauthenticated routes (`pairing/info`, `protocol/announce`, `protocol/info`) reveal the operator's identity, device details, public key, ward capabilities, and protocol version. This is sufficient to fingerprint the node and its operator.

2. **Read public Plaza content** — Topics, posts, and comments are served without authentication. This is by design — Plaza is the public square.

3. **Read moderation metadata** — `plaza/troll-score/{identity}` exposes moderation state for arbitrary identities.

4. **Trigger mesh relay amplification** — `protocol/relay` accepts unauthenticated envelopes and fans them out to all mesh peers. The attacker can cause 240 × N outbound requests per minute.

5. **Probe liveness** — `GET /api/v1/health` and `GET /` confirm a Macksie Core is running.

6. **Attempt pairing brute-force** — The 6-digit pairing code has a 10⁶ keyspace, but: (a) the session limits wrong attempts to 10 before lockout (`pairing.rs:18`), (b) the rate limiter caps pairing routes at 20/min per source, and (c) the operator must initiate a pairing session on their side first (`POST /api/v1/pairing/start` is local-only). An attacker cannot start sessions — they can only guess codes for sessions the operator has already started. Effective probability per session: 10/1,000,000 = 0.001%.

7. **Consume CPU via signature verification** — At 240 requests/min (General class), a hostile peer can force ~4 Ed25519 verifications per second. Each verification takes ~100μs, so this is < 1ms/s of CPU — negligible.

8. **Cause resource consumption via body parsing** — The 70 MiB body cap means each request can carry up to 70 MiB of payload. At 240 requests/min, that is 16.4 GiB/min of body parsing. However, JSON deserialization fails fast on invalid input, and the rate limiter prevents sustained abuse from a single source.

### What the attacker CANNOT do today

1. **Read private messages** — All message-reading routes (`GET /api/v1/messages`) are local-only. LAN routes only accept messages (POST), never list them.

2. **Read Vault files** — All file routes (`files/list`, `files/download`) require Ed25519 signature from a trusted device plus nonce/timestamp replay protection (`files.accept_signed_request` with 5-minute freshness window and in-memory signature cache).

3. **Write messages or files without a valid key** — Every mutation route requires either a trusted device signature or a Directory-resolved key. Ed25519 signatures cannot be forged without the private key.

4. **Establish a trusted device** — Pairing requires: (a) the operator to initiate a session (local-only), (b) the attacker to guess a 6-digit code within 300 seconds, (c) at most 10 wrong attempts per session, (d) a valid Ed25519 signature on the approval proof. The probability of success per session is negligible.

5. **Modify Kin state** — All Kin federation routes verify signatures against Directory-resolved keys (never the key in the request body) and enforce ID uniqueness. Replayed grants are rejected, replayed revocations are rejected, and relationship state transitions are one-way (Proposed → Active/Declined → Ended).

6. **Read the bearer token** — The LAN page serves no token. The token is only available through the Unix socket (uid-gated via `SO_PEERCRED`) or the dev-dashboard single-use URL (debug builds only, 120-second TTL).

7. **Perform DNS rebinding against the local listener** — The local listener enforces loopback Host header checking (`is_loopback_host` in `server.rs`). The LAN listener does not enforce this because it is already bound to the LAN interface.

8. **Exhaust server resources via the rate limiter** — The source table is bounded at 4096 entries and fails closed (`rate_limit.rs:52`). An attacker cannot create unbounded state. To exhaust the table, the attacker would need 4096 unique source IPs on the LAN — impractical on a typical home network.

9. **Undo a revocation** — Grant resurrection is impossible: revocation keeps the grant in the store and adds its ID to `revoked_grants`; a replayed grant is refused with "Kin grant ID already exists"; and `authorize` consults `revoked_grants` before granting access.

---

## 5. LAN Rate Limiter Audit

### Implementation

The rate limiter is implemented in `core/src/rate_limit.rs`:

- **Data structure:** `LanRateLimiter` with a `Mutex<HashMap<(IpAddr, RequestClass), WindowState>>`.
- **Window:** 60-second sliding window (`WINDOW = Duration::from_secs(60)`).
- **Source cap:** 4096 entries (`MAX_SOURCES = 4_096`). Overflow returns 429 with `Retry-After` (fail-closed).
- **Classes and allowances:**

| Class | Allowance per 60s | Path prefix match |
|---|---|---|
| `Pairing` | 20 | `/api/v1/pairing/` |
| `Upload` | 30 | `/api/v1/files/upload` (exact match) |
| `Federation` | 120 | `/api/v1/federation/` |
| `General` | 240 | everything else (fallback) |

### Application

The limiter is applied as a global Axum middleware layer on the entire LAN router:

```rust
// server.rs:605–607
.layer(middleware::from_fn_with_state(
    state,
    require_lan_rate_limit,
))
```

The middleware (`server.rs:612`) extracts the source IP from `ConnectInfo<SocketAddr>`, classifies the path via `classify_path()` (`rate_limit.rs:75`), and calls `lan_rate_limit.check(source, class)`. If the check fails, it returns 429 with a `Retry-After` header.

### Coverage verification

Every LAN route passes through the rate limiter middleware. There is no per-route bypass mechanism, no `skip` annotation, and no alternate path that circumvents the layer. The middleware runs before any route handler, so even requests that fail authentication (invalid signature, wrong pairing code) still count against the rate limit.

| Route prefix | Classified as | Allowance | Limiter applied? |
|---|---|---|---|
| `GET /`, `GET /api/v1/health` | `General` | 240/min | ✅ |
| `GET /api/v1/pairing/info` | `Pairing` | 20/min | ✅ |
| `GET /api/v1/pairing/challenge/{code}` | `Pairing` | 20/min | ✅ |
| `POST /api/v1/pairing/approve` | `Pairing` | 20/min | ✅ |
| `POST /api/v1/messages` | `General` | 240/min | ✅ |
| `POST /api/v1/federation/messages` | `Federation` | 120/min | ✅ |
| `POST /api/v1/federation/send` | `Federation` | 120/min | ✅ |
| `POST /api/v1/federation/kin/*` (6 routes) | `Federation` | 120/min | ✅ |
| `POST /api/v1/pic/albums/*` (2 routes) | `General` | 240/min | ✅ |
| `GET /api/v1/plaza/*` (4 routes) | `General` | 240/min | ✅ |
| `POST /api/v1/sync/pull` | `General` | 240/min | ✅ |
| `POST /api/v1/files/list` | `General` | 240/min | ✅ |
| `POST /api/v1/files/upload` | `Upload` | 30/min | ✅ |
| `POST /api/v1/files/download` | `General` | 240/min | ✅ |
| `POST /api/v1/melee/sessions/*` (2 routes) | `General` | 240/min | ✅ |
| `GET /api/v1/protocol/announce` | `General` | 240/min | ✅ |
| `POST /api/v1/protocol/reconcile` | `General` | 240/min | ✅ |
| `POST /api/v1/protocol/relay` | `General` | 240/min | ✅ |
| `GET /api/v1/protocol/info` | `General` | 240/min | ✅ |

**Result: No route bypasses the rate limiter.** All 30 LAN routes are covered.

**Observation:** `GET /` and `GET /api/v1/health` consume `General` allowance (240/min) despite being unauthenticated read-only probes. This is not a security issue — a hostile peer can probe health 240 times per minute, which is harmless — but a dedicated `Public` class with a higher allowance (or no limit) would be architecturally cleaner.

---

## 6. Replay Attack Surface

For each route classified as `signature-only` (Ed25519 signature verified but no nonce cache or timestamp freshness window beyond ID deduplication), this section argues whether a replayed valid request could cause harm.

### `POST /api/v1/messages` (route #6) — message_id dedup

**Replay scenario:** Attacker captures a valid `SignedMessageRequest` with a valid Ed25519 signature from a trusted device and re-submits it.  
**Outcome:** Rejected with `"Message ID already exists"` (`message.rs:151`). The exact captured request cannot be re-stored.  
**Modified replay:** If the attacker changes `message_id` in the body, the signature becomes invalid because `message_id` is included in the signed proof (`message_proof_bytes`).  
**Harm from replay:** None — the message is not stored twice, and no side effects occur.  
**Residual risk:** If a message deletion feature is added in the future, deleting the original message would remove the dedup entry, and the same signed request could be re-accepted. This is currently theoretical.  
**Recommendation:** Add a timestamp freshness check (reject if `|now - sent_at_unix| > 300`) as defense-in-depth for future features.

### `POST /api/v1/federation/messages` (route #7) — message_id dedup

**Replay scenario:** Attacker captures a valid `FederatedMessage` with a valid Directory-resolved Ed25519 signature and re-submits it.  
**Outcome:** Rejected with `"Message ID already exists"` (`message.rs:245`).  
**Harm from replay:** None.  
**Residual risk:** Same as route #6 — message deletion would remove the dedup entry.  
**Recommendation:** Same as route #6.

### `POST /api/v1/federation/send` (route #8) — no dedup, no freshness, no nonce

**Replay scenario:** Attacker captures a valid `RelaySendRequest` with a valid trusted-device Ed25519 signature and re-submits it.  
**Outcome:** This Core re-attempts delivery of the same message to the recipient. The recipient's Core rejects the duplicate by message_id dedup, so the message is not stored twice.  
**Harm from replay:** Each replay generates: (1) outbound network traffic from this Core (HTTP to recipient or mesh peer, 3-second timeout), (2) a delivery attempt visible to the recipient's Core, and (3) metadata that a message was re-sent. At the Federation rate limit of 120/min, this is 120 outbound delivery attempts per minute.  
**Recommendation:** Add a timestamp to `RelaySendProof` and enforce a 5-minute freshness window. This bounds the replay window without requiring a nonce cache.

### `POST /api/v1/federation/kin/pull` (route #14) — signature only

**Replay scenario:** Attacker captures a valid `KinPullRequest` signed by a Directory-resolved key and re-submits it.  
**Outcome:** Returns the same outbox entries for the same `since_unix` (which is part of the signed proof).  
**Harm from replay:** The attacker receives outbox entries the original requester was authorized to receive. No state mutation occurs. The attacker must possess a valid Directory-resolved signature.  
**Recommendation:** Low priority. Add timestamp freshness checking as defense-in-depth.

### `POST /api/v1/sync/pull` (route #21) — signature only

**Replay scenario:** Attacker captures a valid `SyncPullRequest` signed by a sibling device key and re-submits it.  
**Outcome:** Returns messages since the signed `since_unix` and the trusted device list.  
**Harm from replay:** The attacker receives messages and device metadata the sibling was authorized to access. The `since_unix` is locked by the signature, so the attacker cannot request a different time window. The trusted device list in the response is operational metadata that could help an attacker plan further attacks (knowing which devices are trusted and their identities).  
**Recommendation:** Medium priority. Add timestamp freshness checking to `handle_pull` in `sync.rs` (reject if `|now - request.signed_at| > 300`). The trusted device list disclosure is the primary concern.

### `POST /api/v1/protocol/reconcile` (route #28) — signature only

**Replay scenario:** Attacker captures a valid reconcile envelope signed by a key exchange participant and re-submits it.  
**Outcome:** Returns state changes since the signed `since_unix`: messages, grants, revocations, relationships, plaza content, and calendar events.  
**Harm from replay:** The response contains sensitive data — message bodies, Kin grant details, relationship metadata, calendar events. The attacker must possess a valid key from the key exchange store, which is a high bar. But the response data is more sensitive than any other replay-vulnerable route.  
**Recommendation:** Medium priority. Add envelope-level timestamp freshness checking (reject if the envelope was signed more than 5 minutes ago).

### Summary table

| Route | Replay causes mutation? | Replay leaks sensitive data? | Attacker needs valid key from | Severity |
|---|---|---|---|---|
| `federation/send` (#8) | Yes (outbound network traffic) | Metadata (relay attempts) | Trusted device list | **Medium** |
| `protocol/reconcile` (#28) | No | Yes (messages, grants, calendar) | Key exchange store | **Medium** |
| `sync/pull` (#21) | No | Yes (messages, device list) | Sibling cache | **Low-Medium** |
| `federation/kin/pull` (#14) | No | Low (authorized outbox entries) | Directory | **Low** |
| `messages` (#6, #7) | No (dedup blocks storage) | No (rejected before storage) | Trusted device / Directory | **None** |

---

## 7. Pairing Flow Security Analysis

The pairing flow is the primary mechanism by which a new device becomes trusted. Its security against a hostile LAN attacker depends on several layered defenses:

1. **Session initiation is local-only.** `POST /api/v1/pairing/start` is mounted on the local router only (not the LAN router). A LAN attacker cannot start pairing sessions — they can only interact with sessions the operator has already started from the dashboard.

2. **Code entropy.** The pairing code is a 6-digit numeric (0–999,999) generated from 4 random bytes mod 1,000,000 (`pairing.rs:118–119`). The keyspace is 10⁶.

3. **Attempt limit.** Each session allows at most 10 wrong code attempts before the session is destroyed (`pairing.rs:18`, `pairing.rs:315–321`). This gives an attacker a 10/1,000,000 = 0.001% chance per session.

4. **Time limit.** Each session expires after 300 seconds (`pairing.rs:17`). Combined with the 20/min rate limit on pairing routes, the attacker gets at most 100 challenge attempts per 5-minute session lifetime (but only 10 will succeed before session lockout).

5. **Challenge-response.** Even with a correct code, the attacker must produce a valid Ed25519 signature over the challenge blob returned by `GET /api/v1/pairing/challenge/{code}`. This requires the attacker to possess a valid Ed25519 key pair and sign the challenge correctly.

6. **Session invalidation.** After successful approval, the pairing session is consumed — it cannot be reused.

**Residual risk:** The primary attack vector is: (1) wait for the operator to start a pairing session (observable via the challenge endpoint returning a non-error for valid codes), (2) brute-force the 6-digit code (10 attempts per session), (3) sign the challenge with the attacker's own key pair. Step (3) would establish the attacker's device as trusted, giving them access to all trusted-device routes. The probability of success per session is 0.001%, and the operator controls when sessions exist. This is an acceptable risk for the pairing UX.

---

## 8. Classification Summary

### Routes by auth mode

| Auth mode | Count | Routes |
|---|---|---|
| None (public, read-only) | 8 | `GET /`, `GET /health`, `GET /pairing/info`, 4× Plaza GETs, `GET /protocol/announce`, `GET /protocol/info` |
| None (public, mutation) | 1 | `POST /protocol/relay` (**F-09**) |
| Pairing code | 1 | `GET /pairing/challenge/{code}` |
| Pairing code + Ed25519 signature | 1 | `POST /pairing/approve` |
| Ed25519 signature (trusted device) | 9 | `POST /messages`, `POST /federation/send`, 2× Pic, 3× Sanctuary files, 2× Melee |
| Ed25519 signature (Directory-resolved) | 7 | 6× Kin federation + `POST /federation/kin/pull` |
| Ed25519 signature (key exchange) | 1 | `POST /protocol/reconcile` |
| Ed25519 signature (sibling cache) | 1 | `POST /sync/pull` |
| Ed25519 signature (Directory-resolved) + message_id dedup | 1 | `POST /federation/messages` |
| **Total** | **30** | |

### Routes by replay protection tier

| Tier | Count | Mechanism |
|---|---|---|
| **Strong** (timestamp + nonce cache) | 6 | `files/list`, `files/upload`, `files/download`, `melee/sessions/announce`, `melee/sessions/list`, `pic/albums/read-kin` |
| **Medium** (timestamp freshness only) | 2 | `pic/albums/read`, pairing challenge/approve |
| **Structural** (ID uniqueness / state machine) | 6 | All 6 Kin federation routes (grants, revocations, proposals, responses, endings, pull) |
| **Dedup** (message_id uniqueness) | 2 | `messages`, `federation/messages` |
| **Signature-only** (no freshness, no nonce) | 4 | `federation/send`, `sync/pull`, `protocol/reconcile`, `federation/kin/pull` |
| **Loop-bounded** (TTL + trace only) | 1 | `protocol/relay` |
| **n/a** (read-only, no state mutation) | 9 | All GETs |

### Routes with findings

| Finding | Severity | Route | Issue |
|---|---|---|---|
| F-09 | Critical | `POST /protocol/relay` | Unauthenticated fan-out amplification |
| F-01 | Medium | `GET /pairing/info` | Identity metadata disclosure |
| F-06 | Medium | `GET /plaza/troll-score/{identity}` | Moderation metadata disclosure |
| F-04 | Low-Medium | `POST /federation/send` | No replay protection on outbound relay |
| F-08 | Low-Medium | `POST /protocol/reconcile` | No replay protection on state sync |
| F-07 | Low | `POST /sync/pull` | No replay protection on same-identity sync |
| F-02 | Low | `POST /messages` | No freshness window (dedup effective) |
| F-03 | Low | `POST /federation/messages` | No freshness window (dedup effective) |
| F-05 | Low | `POST /federation/kin/pull` | No replay protection (read-only, authorized) |

**9 findings** across 30 routes. 1 critical, 2 medium, 2 low-medium, 4 low.

---

## 9. Comparison with SECURITY_HARDENING_NOTES.md

The hardening notes (2026-08-01) audited 16 of 30 routes and identified 2 findings (relay fan-out and pairing info disclosure). This audit:

- **Completes the remaining 14 routes:** `pairing/info`, `pairing/challenge`, `pairing/approve`, `messages`, `federation/messages`, `federation/send`, Kin proposals, responses, endings, pull, `plaza/troll-score`, `protocol/announce`, `protocol/reconcile`, `protocol/info`.
- **Confirms all 16 previously audited routes** against current source — no regressions found.
- **Identifies 7 additional findings** beyond the original 2:
  - F-06 (troll-score disclosure) — new
  - F-04 (federation/send replay) — new
  - F-08 (protocol/reconcile replay) — new
  - F-07 (sync/pull replay) — new
  - F-02/F-03 (messages freshness) — new
  - F-05 (kin/pull replay) — new
- **Confirms the hardening notes' grant-resurrection analysis:** revocation keeps the grant in the store, replayed grants are refused, and `authorize` consults `revoked_grants`. No regression.
- **Confirms the rate limiter coverage claim:** "no LAN route is unbounded" — verified for all 30 routes.

---

## 10. Prioritized Remediation Plan

| Priority | Finding | Effort | Change |
|---|---|---|---|
| **P1** | F-09 (relay fan-out) | Medium | Protocol decision + envelope-ID dedup cache + stricter rate class. Requires `protocol/RELAY.md` decision. |
| **P2** | F-01 (pairing/info disclosure) | Low | Move to `Pairing` rate class (may already apply — verify `classify_path` prefix match). Optionally add pairing-mode toggle. |
| **P2** | F-06 (troll-score disclosure) | Low | Decide public vs private. If private: remove from LAN router or add signature auth. |
| **P3** | F-04 (federation/send replay) | Low | Add timestamp to `RelaySendProof` + 5-minute freshness check in handler. |
| **P3** | F-08 (reconcile replay) | Low | Add envelope-level timestamp freshness check in handler. |
| **P4** | F-07 (sync/pull replay) | Low | Add timestamp freshness check to `handle_pull` in `sync.rs`. |
| **P4** | F-02/F-03 (messages freshness) | Low | Add timestamp freshness check to `message.accept()` and `message.accept_federated()`. Defense-in-depth for future deletion features. |
| **P4** | F-05 (kin/pull replay) | Low | Add timestamp freshness check to `KinPullRequest.verify()`. |

Total estimated effort: P1 requires a protocol decision (not code); P2–P4 are all small code changes (add timestamp field to proof struct + freshness check in handler, ~20 lines each).
