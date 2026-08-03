# H-05: Identity-Neutral Keep / Node Strangler Design

**Author:** Qwen
**Date:** 2026-08-01
**Status:** Design draft for review
**Depends on:** H-01 (com.key.read), H-03 (private discovery)
**Blocks:** H-06 (encrypted Vault), H-08 (desktop production integration)

---

## 1. Problem statement

Today's `AppState` (`core/src/server.rs`) owns **everything**:

```rust
pub(crate) struct AppState {
    pub(crate) identity: Identity,            // personal
    pub(crate) device: Device,                // personal
    pub(crate) device_keys: DeviceKeys,       // personal
    pub(crate) pairing: PairingManager,       // split (see below)
    pub(crate) messages: MessageStore,        // personal
    pub(crate) files: FileStore,              // personal
    pub(crate) governance: GovernanceStore,   // personal
    pub(crate) guild: GuildStore,             // personal
    pub(crate) key_exchange: KeyExchangeStore,// split
    pub(crate) kin: KinStore,                 // split
    pub(crate) melee: MeleeStore,             // personal
    pub(crate) harp: HarpStore,               // personal
    pub(crate) plaza: PlazaStore,             // personal
    pub(crate) pic_albums: PrivateAlbumStore, // personal
    pub(crate) notifications: NotificationStore,
    pub(crate) calendar_store: CalendarStore,
    pub(crate) blocks: BlockStore,
    pub(crate) charters: CharterStore,
    pub(crate) moderation: ModerationStore,
    pub(crate) appeals: AppealStore,
    pub(crate) outbox: OutboxStore,           // transport-ish
    network: NetworkInfo,                     // Keep
    pub(crate) federation: Option<FederationClient>,
    pub(crate) sibling_cache: Arc<SiblingCache>,
    pub(crate) mesh_peers: Arc<MeshPeerTable>,
    pub(crate) http: reqwest::Client,
    pub(crate) auth: AuthState,               // Keep
    pub(crate) lan_rate_limit: Arc<LanRateLimiter>,
    public_address: Option<String>,
}
```

This means:

- The Keep **cannot boot without Maxwell's identity** loaded.
- Two identities cannot share one Keep transport.
- Compromise of the Keep binary (or its state directory) grants the
  attacker every private object, every key, every grant, every
  message.
- The hard constraint "no one-process monolith" is satisfied only in
  the **module** sense; at runtime, there is still one process, one
  authority, one trust boundary.

The fix is a **strangler extraction** into two runtime components:

- **Keep** — transport + protocol + routing.
- **Identity Node** — personal keys + content + policy.

They remain colocated on the same machine for v1.0 (Maxwell's
megadesk, Trinity's laptop, Scarlett's VM) but are **authority-separated**
— different state directories, different trust boundaries, different
compromise blast radii.

---

## 2. Field-by-field assignment

For each field in today's `AppState`, assign it to exactly one side.
**"Split"** means the field has sub-components that belong to
different sides; those must be decomposed.

| Field | Assignment | Rationale |
|---|---|---|
| `identity` | **Node** | Personal identifier; the Keep is identity-neutral. |
| `device` | **Node** | Personal device record. |
| `device_keys` | **Node** | Personal Ed25519 + X25519 signing/exchange keys. |
| `pairing` | **Split** | The short-lived handshake (code, challenge, expiry, TLS fingerprint) is Keep — it is transport bootstrap. The resulting `TrustedDevice` record is Node — it is a long-term personal relationship. |
| `messages` | **Node** | Personal inbox. |
| `files` | **Node** | Personal Vault. |
| `governance` | **Node** | Personal ballots, charters, votes. |
| `guild` | **Node** | Personal guild memberships. |
| `key_exchange` | **Split** | `KeyExchangeStore` holds two maps: (a) this identity's signed publications (Node — they are signed by the personal device key), (b) peer publications cached for fast lookup (Keep — they are public material, analogous to a DNS cache). |
| `kin` | **Split** | The **ledger** (grants, revocations, relationships — signed events) lives in the Node; the Keep only verifies signatures and evaluates capability queries against the ledger it has been given. The **verification code** (signature checks, capability evaluation, expiry math) lives in the Keep as a pure library. |
| `melee` | **Node** | Personal game state. |
| `harp` | **Node** | Personal tracks + queue. |
| `plaza` | **Node** | Personal posts + comments. |
| `pic_albums` | **Node** | Personal albums + photos. |
| `notifications` | **Node** | Personal notifications. |
| `calendar_store` | **Node** | Personal calendar. |
| `blocks` | **Node** | Personal block list. |
| `charters` | **Node** | Personal charter records. |
| `moderation` | **Node** | Personal moderation actions. |
| `appeals` | **Node** | Personal appeals. |
| `outbox` | **Keep** | Pending deliveries; transport-layer queue. Entries reference Node-owned message IDs but the outbox itself is Keep. |
| `network` | **Keep** | Transport config. |
| `federation` | **Split** | Transport client + signature verification → Keep. Federation policy (who to federate with, what to accept) → Node. |
| `sibling_cache` | **Keep** | Peer discovery cache. |
| `mesh_peers` | **Keep** | Mesh routing table. |
| `http` | **Keep** | Outbound HTTP client. |
| `auth` | **Keep** | Local API bearer token. |
| `lan_rate_limit` | **Keep** | LAN rate-limiting state. |
| `public_address` | **Keep** | Advertised LAN/Tailscale address. |

**Count:** 19 Node-owned, 7 Keep-owned, 3 split (pairing, key_exchange,
kin, federation — 4, actually).

---

## 3. Boundary traits (versioned Rust interfaces)

These traits are the **only** way the Keep talks to the Identity Node.
They live in a new crate `macksie-node-api` that both the Keep and
the Identity Node link against.

### 3.1 `IdentitySigner`

The Node signs things; the Keep asks it to.

```rust
#[async_trait]
pub trait IdentitySigner: Send + Sync {
    /// Stable identity string (e.g. "maxwell.macksie.com").
    async fn identity(&self) -> String;

    /// Stable device id (UUID v4).
    async fn device_id(&self) -> String;

    /// Base64-encoded Ed25519 public verifying key for this device.
    async fn signing_public_key_base64(&self) -> String;

    /// Base64-encoded X25519 public exchange key for this device.
    async fn exchange_public_key_base64(&self) -> String;

    /// Sign arbitrary bytes with the device signing key.
    /// Returns base64-encoded Ed25519 signature.
    async fn sign_bytes(&self, payload: &[u8]) -> Result<String, SignError>;

    /// Sign a Grant (canonical JSON serialization is the Node's
    /// responsibility — the Keep never sees private grant fields).
    async fn sign_grant(&self, grant_body: &GrantBody)
        -> Result<SignedGrant, SignError>;

    /// Sign a Revocation.
    async fn sign_revocation(&self, revocation_body: &RevocationBody)
        -> Result<SignedRevocation, SignError>;
}
```

### 3.2 `ContentStore`

The Node stores and retrieves private Vault content.

```rust
#[async_trait]
pub trait ContentStore: Send + Sync {
    /// Read a private object's bytes. Fails closed if the requesting
    /// device does not hold an active, unrevoked `files.resource.read`
    /// grant for this exact object.
    async fn read_private_object(
        &self,
        request: ContentReadRequest,
    ) -> Result<PrivateObjectBytes, ContentError>;

    /// Write a new private object. Caller (Keep) supplies ciphertext;
    /// Node enforces per-object key wrapping.
    async fn write_private_object(
        &self,
        request: ContentWriteRequest,
    ) -> Result<ContentId, ContentError>;

    /// Delete a private object. Returns a tombstone id the caller can
    /// propagate.
    async fn delete_private_object(
        &self,
        request: ContentDeleteRequest,
    ) -> Result<TombstoneId, ContentError>;

    /// Export a manifest of content metadata (no bytes) for backup.
    async fn list_metadata(&self) -> Result<Vec<ContentMetadata>, ContentError>;
}
```

### 3.3 `AuthorizationQuery`

The Keep asks the Node whether an action is permitted right now.

```rust
#[async_trait]
pub trait AuthorizationQuery: Send + Sync {
    /// Evaluate whether identity `caller` on device `device_id` may
    /// exercise `capability` on `resource` at the current wall-clock
    /// time. Returns `Denied` with an honest reason (no grant,
    /// revoked, expired, wrong device) — never leaks whether the
    /// resource exists.
    async fn authorize(
        &self,
        request: AuthorizationRequest,
    ) -> Result<AuthorizationDecision, AuthzError>;

    /// Return a compact, signed checkpoint of the current grant
    /// ledger state. Used by the Keep for dual-run comparison and
    /// by peers during sync.
    async fn authorization_checkpoint(&self)
        -> Result<AuthorizationCheckpoint, AuthzError>;
}

pub enum AuthorizationDecision {
    Allowed { grant_id: String, expires_at_unix: Option<u64> },
    Denied { reason: DenialReason },
}

pub enum DenialReason {
    NoGrant,
    Revoked { revocation_id: String, revoked_at_unix: u64 },
    Expired { expired_at_unix: u64 },
    WrongDevice { expected_device_id: String },
    WrongResource,
    UnknownCapability,
}
```

### 3.4 `EventDelivery`

The Keep pushes verified incoming events into the Node.

```rust
#[async_trait]
pub trait EventDelivery: Send + Sync {
    /// Accept a signed incoming grant. The Keep has already verified
    /// the signature and the relationship; the Node persists it and
    /// updates local authorization state.
    async fn deliver_grant(&self, grant: SignedGrant)
        -> Result<DeliveryReceipt, DeliveryError>;

    /// Accept a signed revocation.
    async fn deliver_revocation(&self, revocation: SignedRevocation)
        -> Result<DeliveryReceipt, DeliveryError>;

    /// Accept a signed message.
    async fn deliver_message(&self, message: StoredMessage)
        -> Result<DeliveryReceipt, DeliveryError>;

    /// Accept a relationship proposal.
    async fn deliver_relationship_proposal(
        &self,
        proposal: SignedRelationshipProposal,
    ) -> Result<DeliveryReceipt, DeliveryError>;

    /// Accept a continuity checkpoint from a peer, for ledger repair.
    async fn deliver_checkpoint(&self, checkpoint: SignedCheckpoint)
        -> Result<DeliveryReceipt, DeliveryError>;
}

pub struct DeliveryReceipt {
    pub event_id: String,
    pub delivery_status: DeliveryStatus,  // Remote | Queued | Duplicate
    pub delivered_at_unix: u64,
}
```

---

## 4. Transport between Keep and Node

For v1.0 on a single machine, the Keep and Node run as **two
processes** communicating over a **Unix-domain socket with peer-uid
verification** (reuses the H-02-UDS code Claude just wrote).

Why not in-process function calls?

- Authority separation is meaningless if both sides share one
  process, one address space, one signal handler, one crash.
- A Keep bug cannot corrupt Node state if they do not share memory.
- The same traits serve the future distributed deployment (Node on
  Scarlett's VM, Keep on megadesk as a relay).

The UDS payload format is JSON-RPC 2.0 over newline-delimited JSON.
Each request is authenticated via `SO_PEERCRED` on the Keep side and
a per-session bearer token on the Node side (defense in depth — the
Node does not blindly trust the uid check).

---

## 5. Staged migration plan

Each stage is one commit series; each stage has one acceptance test
and a rollback procedure.

### Stage A — introduce `macksie-node-api` crate

- **Create:** `macksie-node-api/` with the four traits + types.
- **Wire:** both `macksie-core` and a new stub binary
  `macksie-node-bin` depend on it.
- **Acceptance:** `cargo build --workspace` succeeds; traits compile.
- **Rollback:** `rm -r macksie-node-api/`, revert `Cargo.toml`.

### Stage B — split `IdentitySigner` out

- **Move:** `device_keys.sign_bytes`, `identity.identity`,
  `device.device_id` to a new `NodeIdentitySigner` impl in
  `macksie-node-bin`.
- **Adapter:** `AppState` holds an `Arc<dyn IdentitySigner>` instead
  of owning the keys directly.
- **Acceptance:** existing grant-issuance tests pass via the trait;
  a new "signer lives in another process" test passes using a UDS
  fake.
- **Rollback:** revert the adapter; re-inline the keys.

### Stage C — split `AuthorizationQuery` out

- **Move:** `kin` ledger + verification to `macksie-node-bin`.
- **Adapter:** `AppState` holds `Arc<dyn AuthorizationQuery>`.
- **Acceptance:** existing kin tests pass via the trait; dual-run
  comparison test (see §6) passes.
- **Rollback:** revert.

### Stage D — split `ContentStore` out

- **Move:** `files` (Vault) and `pic_albums` (photos) to
  `macksie-node-bin`.
- **Adapter:** `AppState` holds `Arc<dyn ContentStore>`.
- **Acceptance:** Vault read/write tests pass via the trait; an
  "object bytes never enter Keep memory" test passes (inspect
  in-process traces).
- **Rollback:** revert.

### Stage E — split `EventDelivery` + outbox

- **Move:** `messages`, `notifications`, `outbox` (the node-owned
  portions) to `macksie-node-bin`.
- **Adapter:** `AppState` holds `Arc<dyn EventDelivery>`.
- **Acceptance:** message-delivery tests pass via the trait; offline-
  then-reconverge drill still passes with the split.
- **Rollback:** revert.

### Stage F — boot Keep with no identity

- **Gate:** introduce a `--identity-node-socket <path>` flag.
- **Verify:** `macksie-core --identity-node-socket /tmp/test.sock`
  starts with no `identity.json` in the Keep's state dir; all
  identity-specific routes return `503 node_unreachable` until the
  Node connects.
- **Acceptance:** Keep boots empty; Node connects over UDS; a grant
  round-trip works.
- **Rollback:** remove the flag; restore the in-process fallback.

### Stage G — move Maxwell's identity to a VM

- **Execute:** only after the Stage F drill + export/restore drill
  pass.
- **Acceptance:** Maxwell's identity runs on a Debian VM, connected
  to the Keep on megadesk over UDS (same machine) or Tailscale
  (different machine). Scarlett's identity is a second Node on the
  same Keep. They do not share authority.
- **Rollback:** import Maxwell's identity back into the megadesk
  Keep state dir.

---

## 6. Dual-run comparison strategy

During Stages B–E, every request that crosses the boundary is
processed **twice**: once via the new trait, once via the in-process
fallback. The two results are compared:

- If they match → the new path is used.
- If they disagree → the discrepancy is logged at ERROR, a metric
  is incremented, and the **old** (in-process) path wins.

The comparison harness:

```rust
struct DualRunner<A, B> {
    new_path: A,
    legacy: B,
    mismatch_log: Sender<Mismatch>,
}
```

After a stage is **green for 7 consecutive days** with zero
mismatches in production, the legacy path is removed.

---

## 7. Threat model delta

| New attack surface | Mitigation |
|---|---|
| UDS between Keep and Node — an attacker on the same host could try to connect | Mode 0600 on the socket; Keep verifies peer uid via `SO_PEERCRED`; Node additionally requires a per-session bearer token |
| Keep compromise — attacker now gets only the Keep state, not the identity keys | Keep state contains no private keys; it cannot sign as Maxwell |
| Node compromise — attacker gets the keys but no transport | Node state contains keys but cannot bind the network ports; the attacker cannot impersonate the Keep |
| Replay of Node-side JSON-RPC requests | Each request carries a nonce + timestamp; the Node rejects expired or replayed nonces |
| Cross-identity leakage in a multi-identity Keep | The Keep routes every request to the Node identified by the caller's authenticated identity; two Nodes on one Keep cannot see each other's state |
| Split-brain (Keep and Node disagree on grant state) | Dual-run comparison (§6); continuity checkpoints detect and repair |
| Rollback to an older Node state resurrects revoked grants | Continuity tombstones are preserved across rollback; any grant whose tombstone predates the rollback is re-applied after restore |

---

## 8. Compatibility adapter surface

Existing v1 API callers (desktop app Tauri IPC, Android FFI) must
not break. The Keep keeps the **same HTTP routes** it has today; the
handlers internally dispatch to the appropriate trait:

| Route (today) | New home |
|---|---|
| `GET /api/v1/identity` | Keep (returns a Node-referring handle, not the full record) |
| `GET /api/v1/device` | Node (via `IdentitySigner::device_id`) |
| `POST /api/v1/kin/grants` | Node (via `IdentitySigner::sign_grant` + `EventDelivery::deliver_grant`) |
| `GET /api/v1/com/key/{id}` | Keep's peer-publication cache; on miss, asks Node |
| `POST /api/v1/files/upload` | Keep parses the multipart, calls `ContentStore::write_private_object` |
| `GET /api/v1/files/{id}/content` | Keep asks `AuthorizationQuery`, then `ContentStore::read_private_object` |
| `POST /api/v1/pairing/start` | Keep's PairingManager (handshake); on approve, Node persists TrustedDevice |
| `POST /api/v1/federation/messages` | Keep verifies signature, then `EventDelivery::deliver_message` |
| `POST /api/v1/auth/rotate` | Keep's `AuthState` (no Node involvement) |

The desktop app and Android FFI code are **unchanged**.

---

## 9. Hard constraints preserved

| Constraint | How the design satisfies it |
|---|---|
| Kin never becomes a central identity provider | Identity lives on the Node; the Keep has no identity at all. |
| No one-process monolith | Two processes, separate address spaces, separate state dirs. |
| Storage / content / recovery are three separate permissions | `ContentStore` enforces content-read grants; backup peers talk only to the Keep's fragment store; recovery goes through a separate `RecoveryCoordinator` (out of scope for H-05, but the trait boundary leaves room). |
| Protected-child status is private | Scarlett's protection policy lives on her Node; the Keep never sees it. |
| Troll-mode owner linkage never public | Troll-mode state lives on the Node; the Keep never sees owner identity. |
| No Bitcoin keys from identity keys | Keys are Node-local; the Keep has no access to them. |
| Dame state never enters Macksie | Dame is a separate product; no trait surface connects her. |

---

## 10. Acceptance criteria

- [ ] Every field in today's `AppState` is assigned (table in §2).
- [ ] The four boundary traits compile and have unit tests in
      `macksie-node-api`.
- [ ] At least one stage (B) is implemented end-to-end: the Keep
      signs a grant by asking the Node over UDS.
- [ ] The dual-run harness exists and is enabled by default during
      migration.
- [ ] Threat model covers at least the 7 surfaces in §7.
- [ ] Compatibility adapter covers every existing v1 route.
- [ ] The Keep boots successfully with no `identity.json` loaded.
- [ ] Two identities can share one Keep without leaking state to
      each other.
- [ ] Hard-constraint table in §9 has all entries checked.
- [ ] Prime-directive sweep still passes 27/27 after Stage G.

---

## 11. Out of scope for H-05

- Actual implementation of H-06 (encrypted Vault) — H-05 only
  creates the boundary; H-06 uses it.
- Multi-machine deployment (Node on Scarlett's VM, Keep on megadesk)
  — Stage G is the only distributed step; the earlier stages are
  single-machine.
- Directory-server changes — covered by M-07.
- Lightning / Treasury — out of v1.0 or v1.1 per the plan.
- Android refactoring — H-09.

---

## 12. Open questions for Maxwell

1. **Runtime topology for v1.0**: do we ship two processes
   (`macksie-core` + `macksie-node`) as separate binaries, or one
   binary with two subcommands?
2. **UDS vs in-process fallback**: should the in-process fallback
   remain available (e.g. for development, for Trinity's laptop where
   process count may matter), or is it removed once the UDS path is
   stable?
3. **Multi-identity on one Keep**: do we support two Nodes on one
   Keep at v1.0 launch, or is that v1.1?
4. **Migration timing**: should Stage G (move Maxwell to a VM) be
   done before the v1.0 release candidate, or is the single-process
   mode good enough for the first ship?
