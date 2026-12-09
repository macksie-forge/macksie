# H-05 Stages B–G: Strangler Migration Engineering Detail

**Author:** Qwen
**Date:** 2026-08-02
**Status:** Design document — ready for implementation
**Depends on:** H-05 Stage A (trait crate `macksie-node-api`, already done)
**Reference:** `docs/IDENTITY_NEUTRAL_DESIGN.md` (vision, field assignment, traits)

---

This document provides the engineering-level detail for each strangler
stage (B through G). Stage A — creating the `macksie-node-api` crate
with the four boundary traits — is already complete. Every section
below assumes the trait surface described in
`core/src/node_api.rs` is the authoritative contract.

## Conventions

- **"Keep"** = the `macksie-core` binary, the transport + protocol +
  routing process. It owns the HTTP listeners, the mesh, the outbox,
  the auth token, and the rate limiter.
- **"Node"** = the new `macksie-node` binary (built from
  `macksie-node-bin/`). It owns personal keys, private content, the
  grant/revocation ledger, and the event inbox.
- **"UDS"** = the Unix-domain socket between Keep and Node, using
  `SO_PEERCRED` uid verification plus a per-session bearer token.
- **"In-process adapter"** = a struct in `macksie-core` that
  implements a `node_api` trait by calling existing in-process stores
  directly. Used as the legacy half of the dual-run harness and as the
  fallback when the Node is unreachable.
- **"UDS client"** = a struct in `macksie-core` that implements a
  `node_api` trait by making JSON-RPC 2.0 calls over the Unix socket.
- **"Dual-run harness"** = a `DualRunner<A, B>` that invokes both
  implementations for every request, compares results, logs
  mismatches, and returns the legacy result.

---

## Stage B — Extract `IdentitySigner`

### Goal

Move the identity's signing keys out of the Keep's address space so
that the Keep can no longer sign as Maxwell without the Node's
cooperation.

### Acceptance test

```
cargo test --package macksie-core signer_uds_round_trip
```

passes, where `signer_uds_round_trip` spawns the Node binary as a
child process, connects over UDS, calls `sign_grant` via the trait,
and verifies the resulting signature against the known public key.
The existing `cargo test` suite (342 tests) must still pass with the
in-process adapter wired in.

### What code moves

| Leaves `core/` (goes to `macksie-node-bin/src/`) | Stays in `core/` |
|---|---|
| `crypto::load_device_keys` → `node/src/keys.rs` | `crypto::DeviceKeys` struct (shared type) |
| `identity::load_identity` → `node/src/identity.rs` | `identity::Identity` struct (shared type) |
| `device::load_device` → `node/src/device.rs` | `device::Device` struct (shared type) |
| Ed25519 signing logic → `node/src/signer.rs` | `routes/kin.rs` call sites (now via trait) |
| X25519 key exchange keypair → `node/src/keys.rs` | `routes/com.rs` call sites (now via trait) |

The shared types (`Identity`, `Device`, `DeviceKeys`) move to
`macksie-node-api` as serializable data types so both binaries can
reference them without depending on `macksie-core`.

### Trait surface exposed

This stage depends on **`IdentitySigner`** (already defined in
`core/src/node_api.rs`). Methods used:

```rust
async fn identity(&self) -> Result<String, SignError>;
async fn device_id(&self) -> Result<String, SignError>;
async fn signing_public_key_base64(&self) -> Result<String, SignError>;
async fn exchange_public_key_base64(&self) -> Result<String, SignError>;
async fn sign_bytes(&self, request: SignBytesRequest) -> Result<SignBytesResponse, SignError>;
async fn sign_grant(&self, body: GrantBody) -> Result<SignedGrant, SignError>;
async fn sign_revocation(&self, body: RevocationBody) -> Result<SignedRevocation, SignError>;
```

No additional methods needed.

### Dual-run harness

```rust
// In server.rs, AppState replaces:
//   device_keys: DeviceKeys
// with:
//   signer: Arc<dyn IdentitySigner>

// The harness wraps both implementations:
struct DualRunnerSigner {
    uds_client: UdsIdentitySigner,   // new path
    legacy: InProcessIdentitySigner, // old path, holds DeviceKeys directly
}

#[async_trait]
impl IdentitySigner for DualRunnerSigner {
    async fn sign_grant(&self, body: GrantBody) -> Result<SignedGrant, SignError> {
        let new_result = self.uds_client.sign_grant(body.clone()).await;
        let old_result = self.legacy.sign_grant(body).await;
        match (&new_result, &old_result) {
            (Ok(new_sig), Ok(old_sig)) if new_sig.signature_base64 == old_sig.signature_base64 => {
                old_result // match → use old (trusted) path
            }
            _ => {
                log::error!("DualRunner mismatch on sign_grant: new={:?}, old={:?}",
                    new_result, old_result);
                old_result // disagreement → old wins
            }
        }
    }
    // ... identical pattern for every other method
}
```

The `AppState` field changes from `device_keys: DeviceKeys` to
`signer: Arc<dyn IdentitySigner>`. Every route handler that currently
calls `state.device_keys.sign(...)` is rewritten to call
`state.signer.sign_bytes(...)` or `state.signer.sign_grant(...)`.

The `identity` and `device` fields follow the same pattern:
`identity: Arc<dyn IdentitySigner>` (which exposes `.identity()` and
`.device_id()`), or a separate thin trait if keeping them distinct is
cleaner. For Stage B, keeping them inside `IdentitySigner` is simplest
because the trait already exposes those methods.

### Rollback procedure

Revert the `AppState` field from `signer: Arc<dyn IdentitySigner>`
back to `device_keys: DeviceKeys`. Revert the route handler call
sites to direct method calls on `DeviceKeys`. Remove the UDS client
from `AppState`. The in-process code path was never deleted — it is
the `legacy` arm of `DualRunnerSigner` — so reverting the wiring
restores identical behavior. A single `git revert` of the Stage B
commit series achieves this.

### Risk

**The Node crashes or the UDS socket dies during a signing request.**
Every route handler that calls `sign_grant` or `sign_bytes` must
handle `SignError::KeyUnavailable` and return HTTP 503
`node_unreachable` with an honest status body. The dual-run harness
already handles this: if the UDS path returns an error, the legacy
path still succeeds, and the mismatch is logged. During the 7-day
green period, this means a Node crash produces ERROR logs but no
user-visible failures.

---

## Stage C — Extract `AuthorizationQuery`

### Goal

Move the Kin grant/revocation ledger and authorization evaluation
out of the Keep so that the Keep can no longer read or modify grant
state directly.

### Acceptance test

```
cargo test --package macksie-core authz_dual_run_no_mismatch
```

passes. This test constructs a `DualRunnerAuthorizer` with both an
in-process `KinStore` and a UDS client pointing at the Node, issues
10 grants, revokes 3, and checks that every `authorize()` call
returns identical decisions from both paths with zero logged
mismatches. The existing `continuity_drill.rs` and
`continuity_ledger_steps.rs` integration tests must still pass.

### What code moves

| Leaves `core/` (goes to `macksie-node-bin/src/`) | Stays in `core/` |
|---|---|
| `kin::KinStore` → `node/src/kin_ledger.rs` | `kin::KinStore` type definition (shared via `node-api` types) |
| `kin::load_kin_store` → `node/src/kin_ledger.rs` | `routes/kin.rs` handlers (now call trait) |
| Grant signature verification → `node/src/kin_ledger.rs` | Continuity verification code (pure library, stays in `core/src/continuity.rs`) |
| Capability evaluation logic → `node/src/authz_eval.rs` | `continuity.rs` Merkle/tombstone logic (stays) |

**Important:** the Kin *verification code* (Ed25519 signature checks,
capability string parsing, expiry math) remains in `core/` as a pure
library because the Keep needs to verify *incoming* federated events
before forwarding them to the Node. What moves to the Node is the
*ledger state* — the set of active grants, revocations, and
relationships — and the authorization *decision*.

### Trait surface exposed

This stage depends on **`AuthorizationQuery`**:

```rust
async fn authorize(
    &self,
    request: AuthorizationRequest,
) -> Result<AuthorizationDecision, AuthzError>;

async fn authorization_checkpoint(
    &self,
) -> Result<AuthorizationCheckpoint, AuthzError>;
```

Additionally, the `IdentitySigner` trait from Stage B is still needed
because `routes/kin.rs` handlers call `sign_grant` and
`sign_revocation` before writing the result back to the Node via
`EventDelivery::deliver_grant` (Stage E). During Stages B–D, the
grant write-back happens in-process (the `KinStore` is still local);
Stage E completes the loop.

**New method needed:** None. The existing trait surface is sufficient.

### Dual-run harness

```rust
struct DualRunnerAuthorizer {
    uds_client: UdsAuthorizationQuery,
    legacy: InProcessAuthorizationQuery, // wraps KinStore directly
}

#[async_trait]
impl AuthorizationQuery for DualRunnerAuthorizer {
    async fn authorize(
        &self,
        request: AuthorizationRequest,
    ) -> Result<AuthorizationDecision, AuthzError> {
        let new = self.uds_client.authorize(request.clone()).await;
        let old = self.legacy.authorize(request).await;
        match (&new, &old) {
            (Ok(n), Ok(o)) if n == o => old,
            _ => {
                log::error!("DualRunner authorize mismatch: new={:?}, old={:?}", new, old);
                old
            }
        }
    }

    async fn authorization_checkpoint(
        &self,
    ) -> Result<AuthorizationCheckpoint, AuthzError> {
        let new = self.uds_client.authorization_checkpoint().await;
        let old = self.legacy.authorization_checkpoint().await;
        // Checkpoints include merkle_root_hex — must match exactly
        match (&new, &old) {
            (Ok(n), Ok(o)) if n.merkle_root_hex == o.merkle_root_hex => old,
            _ => {
                log::error!("DualRunner checkpoint mismatch: new={:?}, old={:?}", new, old);
                old
            }
        }
    }
}
```

The `AppState` field `kin: KinStore` becomes
`authz: Arc<dyn AuthorizationQuery>`. The `routes/kin.rs` handlers
that list grants, issue grants, revoke grants, and query delivery
status are rewritten to call `state.authz.authorize(...)` for
authorization checks. The grant/revocation *issuance* handlers still
call `state.signer.sign_grant(...)` (from Stage B) and then write the
signed event back to the ledger. During Stages C–D, that write-back
still goes to the in-process `KinStore` directly; Stage E moves the
write-back to `EventDelivery`.

### Rollback procedure

Revert `AppState.authz: Arc<dyn AuthorizationQuery>` to
`kin: KinStore`. Revert all call sites in `routes/kin.rs` and
`routes/pic.rs` (file download authorization) to direct `KinStore`
method calls. `git revert` of the Stage C commit series.

### Risk

**The Kin ledger falls out of sync between the in-process copy and
the Node copy during dual-run.** During Stages B–D, both the Keep and
the Node maintain a copy of the grant ledger. The dual-run harness
compares authorization decisions, but if a grant is written to one
copy and not the other, the comparison will detect the mismatch.
Mitigation: during the dual-run period, all grant writes go to the
in-process `KinStore` first, and a background replicator pushes
committed events to the Node's ledger over UDS. The replicator is
part of Stage C and is tested independently.

---

## Stage D — Extract `ContentStore`

### Goal

Move private Vault content (files, photos, albums) out of the Keep's
address space so that object bytes never reside in Keep memory longer
than the duration of a single streaming HTTP response.

### Acceptance test

```
cargo test --package macksie-core content_store_no_bytes_in_keep
```

passes. This test uploads a 1 MB file via the local API, then
inspects the Keep process's memory map (`/proc/<pid>/maps` + a
targeted byte search via `/proc/<pid>/mem`) to confirm the file's
SHA-256 preimage does not appear in the Keep's resident memory after
the upload handler returns. The existing Vault-related tests in
`routes/pic.rs` must still pass.

### What code moves

| Leaves `core/` (goes to `macksie-node-bin/src/`) | Stays in `core/` |
|---|---|
| `files::FileStore` → `node/src/vault.rs` | `files::FileStore` type (shared) |
| `pic::PrivateAlbumStore` → `node/src/albums.rs` | `routes/pic.rs` handlers (call trait) |
| File-on-disk I/O → `node/src/vault.rs` | Multipart upload parsing (stays in `routes/`) |
| Per-object key wrapping → `node/src/vault.rs` | Content hash computation (stays — used by the Keep for dedup) |

**Note on streaming:** the Keep's upload handler parses the multipart
body, computes the SHA-256 of the bytes, and streams the ciphertext to
the Node over UDS in 64 KB chunks. The Node wraps the per-object key
and writes to disk. The Keep never holds the full plaintext in
memory.

### Trait surface exposed

This stage depends on **`ContentStore`**:

```rust
async fn read_private_object(
    &self,
    request: ContentReadRequest,
) -> Result<PrivateObjectBytes, ContentError>;

async fn write_private_object(
    &self,
    request: ContentWriteRequest,
) -> Result<ContentId, ContentError>;

async fn delete_private_object(
    &self,
    request: ContentDeleteRequest,
) -> Result<TombstoneId, ContentError>;

async fn list_metadata(&self) -> Result<Vec<ContentMetadata>, ContentError>;
```

This stage also depends on **`AuthorizationQuery`** (Stage C) because
the `routes/pic.rs` download handler must check authorization before
calling `read_private_object`.

**New method needed:** None. The existing `ContentStore` surface
covers read, write, delete, and metadata listing.

**Streaming consideration:** The current `ContentStore::write_private_object`
takes `bytes: Vec<u8>`. For large files (>10 MB), this should be
augmented with a streaming variant. **This method needs to be added
to `node_api.rs` in Stage D:**

```rust
/// Stream a large private object in chunks. The Node reassembles
/// and writes to disk. Returns the same ContentId as write_private_object.
async fn write_private_object_stream(
    &self,
    metadata: ContentWriteRequest,  // bytes field is ignored; chunks follow
    chunks: impl Stream<Item = Vec<u8>> + Send,
) -> Result<ContentId, ContentError>;
```

Alternatively, if streaming over UDS is too complex for v1, the
`write_private_object` method can simply accept the full byte vector.
The 70 MB body limit from `DefaultBodyLimit::max(70 * 1024 * 1024)`
in `build_local_router` already caps uploads, so holding 70 MB in
memory for the duration of a single upload is acceptable for v1.

### Dual-run harness

```rust
struct DualRunnerContentStore {
    uds_client: UdsContentStore,
    legacy: InProcessContentStore, // wraps FileStore + PrivateAlbumStore
}

#[async_trait]
impl ContentStore for DualRunnerContentStore {
    async fn read_private_object(
        &self,
        request: ContentReadRequest,
    ) -> Result<PrivateObjectBytes, ContentError> {
        let new = self.uds_client.read_private_object(request.clone()).await;
        let old = self.legacy.read_private_object(request).await;
        match (&new, &old) {
            (Ok(n), Ok(o)) if n.bytes == o.bytes
                && n.content_hash_sha256_hex == o.content_hash_sha256_hex => old,
            _ => {
                log::error!("DualRunner read_private_object mismatch");
                old
            }
        }
    }
    // write, delete, list_metadata follow the same pattern
}
```

### Rollback procedure

Revert `AppState.content: Arc<dyn ContentStore>` back to
`files: FileStore` and `pic_albums: PrivateAlbumStore`. Revert
`routes/pic.rs` handlers to direct store calls. `git revert` of the
Stage D commit series. The Node's copy of Vault files can be
discarded; the in-process store was the authoritative copy during
dual-run.

### Risk

**Large file uploads double memory consumption during dual-run.**
Both the UDS client and the legacy path hold a copy of the bytes.
Mitigation: the 70 MB upload limit bounds the worst case at ~140 MB
of resident memory during a single upload. This is acceptable on
megadesk (32 GB RAM) and Dick's laptop (4 GB RAM — but Dick's
uploads are small). Post-Stage-D, once the legacy path is removed,
memory returns to the pre-migration baseline.

---

## Stage E — Extract `EventDelivery` + Outbox

### Goal

Move the message inbox, notification store, and event delivery
pipeline to the Node, so the Keep only handles verified-event
forwarding and transport-layer outbox flushing.

### Acceptance test

```
cargo test --package macksie-core event_delivery_offline_reconverge
```

passes. This test simulates the Kin offline-sync drill: Maxwell's
Keep receives a federated grant while Scarlett's Node is disconnected,
queues it in the outbox, reconnects, flushes, and both Nodes converge
to identical grant ledgers. The existing
`continuity_drill.rs` 10-step drill must still pass.

### What code moves

| Leaves `core/` (goes to `macksie-node-bin/src/`) | Stays in `core/` |
|---|---|
| `message::MessageStore` → `node/src/inbox.rs` | `message::MessageStore` type (shared) |
| `notification::NotificationStore` → `node/src/notifications.rs` | Outbox transport logic (`outbox.rs` stays) |
| Grant/revocation persistence → `node/src/kin_ledger.rs` (extends Stage C) | Outbox flush scheduler (`outbox::spawn_outbox_flusher`) stays in Keep |
| Relationship proposal handling → `node/src/relationships.rs` | Federated event signature verification stays in Keep |

**The outbox split:** The `OutboxStore` itself stays in the Keep
because it is a transport-layer queue — entries reference Node-owned
event IDs but the queue management (retry, backoff, flush scheduling)
is the Keep's responsibility. The *contents* of outbox entries (the
signed grants, revocations, messages) originate from the Node.

The workflow after Stage E:

1. A local user issues a grant via `POST /api/v1/kin/grants`.
2. The Keep calls `state.signer.sign_grant(body)` → Node signs.
3. The Keep calls `state.events.deliver_grant(signed_grant)` → Node
   persists to its ledger and returns a `DeliveryReceipt`.
4. If federation is enabled, the Keep enqueues the signed grant in
   the outbox for delivery to the recipient's Keep.
5. The outbox flusher sends the signed grant over HTTP to the
   recipient's Keep's `POST /api/v1/federation/kin/grants` endpoint.
6. The recipient's Keep verifies the signature (pure library code
   that stays in `core/src/kin.rs`) and calls
   `state.events.deliver_grant(signed_grant)` on its own Node.

### Trait surface exposed

This stage depends on **`EventDelivery`**:

```rust
async fn deliver_grant(&self, grant: SignedGrant)
    -> Result<DeliveryReceipt, DeliveryError>;
async fn deliver_revocation(&self, revocation: SignedRevocation)
    -> Result<DeliveryReceipt, DeliveryError>;
async fn deliver_message(&self, message: StoredMessage)
    -> Result<DeliveryReceipt, DeliveryError>;
async fn deliver_relationship_proposal(&self, proposal: SignedRelationshipProposal)
    -> Result<DeliveryReceipt, DeliveryError>;
async fn deliver_checkpoint(&self, checkpoint: SignedCheckpoint)
    -> Result<DeliveryReceipt, DeliveryError>;
```

This stage also depends on all three previous traits
(`IdentitySigner`, `AuthorizationQuery`, `ContentStore`) because the
full event pipeline now runs through the Node.

**New method needed:** None. The five delivery methods cover all
current event types.

### Dual-run harness

```rust
struct DualRunnerEventDelivery {
    uds_client: UdsEventDelivery,
    legacy: InProcessEventDelivery, // wraps MessageStore, KinStore directly
}

#[async_trait]
impl EventDelivery for DualRunnerEventDelivery {
    async fn deliver_grant(
        &self,
        grant: SignedGrant,
    ) -> Result<DeliveryReceipt, DeliveryError> {
        let new = self.uds_client.deliver_grant(grant.clone()).await;
        let old = self.legacy.deliver_grant(grant).await;
        match (&new, &old) {
            (Ok(n), Ok(o)) if n.event_id == o.event_id
                && n.delivery_status == o.delivery_status => old,
            _ => {
                log::error!("DualRunner deliver_grant mismatch: new={:?}, old={:?}", new, old);
                old
            }
        }
    }
    // deliver_revocation, deliver_message, etc. follow the same pattern
}
```

### Rollback procedure

Revert `AppState.events: Arc<dyn EventDelivery>` back to
`messages: MessageStore`, `notifications: NotificationStore`, and
direct `KinStore` persistence calls. Revert `routes/kin.rs` grant
issuance to write to `KinStore` directly instead of calling
`state.events.deliver_grant(...)`. `git revert` of the Stage E commit
series.

### Risk

**Event ordering divergence between the two paths.** If the legacy
path writes a grant to `KinStore` and the UDS path delivers it to the
Node in a different order (due to async scheduling), the two ledgers
may temporarily disagree on event sequence. Mitigation: events carry
monotonic `issued_at_unix` timestamps and the Node's ledger orders by
`(issued_at_unix, event_id)`, not by arrival order. The dual-run
harness compares `event_id` and `delivery_status`, not sequence
numbers, so ordering differences do not trigger false mismatches.

---

## Stage F — Boot Keep with No Identity

### Goal

Remove every dependency on `identity.json`, `keys.json`, and
`device.json` from the Keep's startup path, so the Keep can boot as
a pure transport node that does not know whose identity it serves
until a Node connects.

### Acceptance test

```
cargo test --package macksie-core keep_boots_identity_neutral
```

passes. This test:
1. Starts the Keep binary with `--identity-node-socket /tmp/test.sock`
   and **no** `identity.json` in the state directory.
2. Verifies the Keep reaches the "Macksie Core" startup banner and
   binds its TCP listeners.
3. Verifies that `GET /api/v1/identity` returns
   `503 {"error":"node_unreachable"}`.
4. Starts the Node binary, which connects to the UDS.
5. Verifies that `GET /api/v1/identity` now returns
   `200 {"identity":"maxwell.macksie.com",...}`.
6. Runs a grant round-trip (issue → deliver → verify) to confirm
   the full pipeline works post-connection.

### What code moves

| Removed from Keep startup | Added to Keep startup |
|---|---|
| `identity::load_identity(base_dir_ref)?` | `--identity-node-socket <path>` CLI flag |
| `device::load_device(base_dir_ref, device_type)?` | UDS connection establishment |
| `crypto::load_device_keys(base_dir_ref)?` | Health probe for Node connectivity |
| Direct field assignment in `AppState` | `Arc<dyn IdentitySigner>` from UDS client |

The `lib.rs::start_inner` function changes as follows:

```rust
// BEFORE (current code):
let identity = identity::load_identity(base_dir_ref)?;
let device = device::load_device(base_dir_ref, device_type)?;
let device_keys = crypto::load_device_keys(base_dir_ref)?;

// AFTER Stage F:
let node_socket = cli_args.identity_node_socket; // Option<PathBuf>
let (signer, authz, content, events) = match node_socket {
    Some(path) => {
        let client = UdsNodeClient::connect(&path).await?;
        (
            Arc::new(client.clone()) as Arc<dyn IdentitySigner>,
            Arc::new(client.clone()) as Arc<dyn AuthorizationQuery>,
            Arc::new(client.clone()) as Arc<dyn ContentStore>,
            Arc::new(client) as Arc<dyn EventDelivery>,
        )
    }
    None => {
        // Fallback: in-process (for dev, Dick's laptop, tests)
        let identity = identity::load_identity(base_dir_ref)?;
        // ... same as today ...
    }
};
```

**The in-process fallback remains available.** This is the answer to
open question #2 from `IDENTITY_NEUTRAL_DESIGN.md`: the fallback
stays for development, testing, and constrained environments. The
UDS path is the production path for megadesk and future multi-node
deployments.

The `AppState` struct changes:

```rust
pub(crate) struct AppState {
    // REMOVED:
    //   identity: Identity,
    //   device: Device,
    //   device_keys: DeviceKeys,
    //   kin: KinStore,
    //   files: FileStore,
    //   pic_albums: PrivateAlbumStore,
    //   messages: MessageStore,
    //   notifications: NotificationStore,

    // ADDED (replacing the above):
    pub(crate) signer: Arc<dyn IdentitySigner>,
    pub(crate) authz: Arc<dyn AuthorizationQuery>,
    pub(crate) content: Arc<dyn ContentStore>,
    pub(crate) events: Arc<dyn EventDelivery>,

    // KEPT (these stay in the Keep):
    pub(crate) pairing: PairingManager,
    pub(crate) key_exchange: KeyExchangeStore,
    pub(crate) outbox: OutboxStore,
    pub(crate) signup: routes::signup::SignupStore,
    network: NetworkInfo,
    pub(crate) federation: Option<FederationClient>,
    pub(crate) sibling_cache: Arc<SiblingCache>,
    pub(crate) mesh_peers: Arc<MeshPeerTable>,
    pub(crate) http: reqwest::Client,
    pub(crate) auth: AuthState,
    pub(crate) lan_rate_limit: Arc<LanRateLimiter>,
    public_address: Option<String>,

    // PERSONAL WARDS (Stage F decision: keep in-process for now,
    // extract in a future stage if needed):
    pub(crate) governance: GovernanceStore,
    pub(crate) guild: GuildStore,
    pub(crate) melee: MeleeStore,
    pub(crate) harp: HarpStore,
    pub(crate) plaza: PlazaStore,
    pub(crate) calendar_store: CalendarStore,
    pub(crate) blocks: BlockStore,
    pub(crate) charters: CharterStore,
    pub(crate) moderation: ModerationStore,
    pub(crate) appeals: AppealStore,
}
```

**Decision on personal Ward stores (governance, guild, melee, harp,
plaza, calendar, blocks, charters, moderation, appeals):** these
remain in the Keep's `AppState` during Stage F. They are personal
data, but they do not contain signing keys or encrypted content, and
extracting them is not required to satisfy the "Keep boots with no
identity" constraint. They will be extracted in a follow-on stage
(H-08 or later) when the desktop app integration demands it.

**New method needed on `IdentitySigner`:** The `GET /api/v1/identity`
route currently returns the full `Identity` struct. With the Node
owning identity, this route must either (a) call
`signer.identity()` and construct a response from the returned
string, or (b) a richer method is needed. **Option (a) is
sufficient** for the current route surface. If future routes need
the full identity record, add:

```rust
// Needs to be added to node_api.rs in Stage F if routes require
// more than the identity string:
async fn identity_record(&self) -> Result<IdentityRecord, SignError>;
```

For v1, `signer.identity()` returning the string is enough.

### Dual-run harness

Stage F does not add a new dual-run pair — it **removes** the
dual-run harness. By Stage F, Stages B through E have been green for
their respective 7-day periods, and the legacy in-process paths have
been deleted. Stage F is the cutover: the Keep boots with UDS or
in-process fallback, but never both simultaneously.

The in-process fallback *is* the legacy code — it is the same code
that runs today. If the UDS path fails in production, the operator
removes the `--identity-node-socket` flag and restarts the Keep. The
Keep comes up in legacy mode (in-process, with `identity.json` loaded
from the state directory) until the Node issue is fixed.

### Rollback procedure

Remove the `--identity-node-socket` CLI flag from the systemd unit
file (`~/.config/systemd/user/macksie-core.service`). Restart the
Keep with `systemctl --user restart macksie-core`. The Keep boots in
in-process fallback mode, loading `identity.json`, `keys.json`, and
`device.json` from `~/.config/macksie/` exactly as it did before the
strangler began. No data migration is needed because the Node's state
directory is a superset of the Keep's original state directory —
copying the Node's `identity.json`, `keys.json`, `kin/`, and
`vault_files/` back to `~/.config/macksie/` restores the original
layout.

### Risk

**A route handler accesses `state.identity` or `state.device_keys`
directly, bypassing the trait, and panics when the field is gone.**
Mitigation: Stages B through E already rewrote every call site to use
trait methods. Stage F is purely a startup change — the field
replacement already happened. The compiler enforces this: if any
route handler still references `state.identity` or
`state.device_keys`, `cargo build` fails before Stage F can ship.

---

## Stage G — Move Identity to a Separate Node

### Goal

Run Maxwell's identity on a separate machine (or VM) connected to
the Keep on megadesk, proving that the architecture supports
geographic and administrative separation between transport and
identity.

### Acceptance test

```
cargo test --package macksie-core --test multi_node_identity
```

passes. This integration test:
1. Spawns the Keep on megadesk (the host).
2. Spawns two Node processes: one for `maxwell.macksie.com` (on a
   Debian 12 VM via `virsh`), one for `scarlett.macksie.com` (on a
   second VM).
3. Both Nodes connect to the same Keep over Tailscale (or local UDS
   if both VMs are on the same host).
4. Maxwell issues a grant to Scarlett via his Node → Keep →
   Scarlett's Node pipeline.
5. Scarlett's Node receives and persists the grant.
6. Scarlett queries authorization for the granted resource — allowed.
7. Maxwell revokes the grant — Scarlett's Node receives the
   revocation.
8. Scarlett queries again — denied with `DenialReason::Revoked`.
9. A third identity (`dick.macksie.com`) attempts to access
   Scarlett's resource — denied with `DenialReason::NoGrant`.

This test is the end-to-end proof of the Kin "Works" milestone in a
multi-node topology.

### What code moves

No code moves in Stage G. This stage is an **operational deployment**
step: the Node binary (built in Stages B–E) is deployed to a VM, its
state directory is populated with Maxwell's identity, and the Keep's
systemd unit is updated with the Node's socket path.

Specifically:
1. Build `macksie-node` binary: `cargo build --release -p macksie-node-bin`.
2. Copy the binary to the VM (or run locally for same-host testing).
3. Initialize the Node's state directory with Maxwell's identity:
   ```
   macksie-node init --identity maxwell.macksie.com --state-dir /var/lib/macksie-node
   ```
   This creates `identity.json`, `keys.json`, `device.json`, and the
   Kin ledger in the Node's state directory. The files are **moved**
   (not copied) from `~/.config/macksie/` to ensure the Keep no
   longer has access to them.
4. Update `macksie-core.service`:
   ```
   ExecStart=/home/maxwell/.local/bin/macksie-core \
     --identity-node-socket /run/macksie-node/macksie-node.sock
   ```
5. Start both services:
   ```
   systemctl --user start macksie-node
   systemctl --user restart macksie-core
   ```

### Trait surface exposed

All four traits are exercised. No new trait methods needed.

For cross-machine deployment (Node on a different host than the
Keep), the UDS transport is replaced with a TLS-authenticated TCP
connection. The trait surface is identical — the `UdsNodeClient`
is swapped for a `TlsNodeClient` that speaks the same JSON-RPC 2.0
protocol over a TCP+TLS connection with mutual certificate
authentication.

**New transport, not new trait:** The `TlsNodeClient` implements the
same four traits (`IdentitySigner`, `AuthorizationQuery`,
`ContentStore`, `EventDelivery`) but over TCP+TLS instead of UDS.
The Keep's route handlers are unchanged.

### Dual-run harness

Not applicable. Stage G is the final cutover — there is no legacy
path to compare against. The Stage F in-process fallback remains
available as the rollback path but is not used in normal operation.

### Rollback procedure

Stop the Node service: `systemctl --user stop macksie-node`. Copy
the Node's state directory back to the Keep's state directory:

```bash
cp /var/lib/macksie-node/identity.json ~/.config/macksie/
cp /var/lib/macksie-node/keys.json ~/.config/macksie/
cp /var/lib/macksie-node/device.json ~/.config/macksie/
cp -r /var/lib/macksie-node/kin/ ~/.config/macksie/
cp -r /var/lib/macksie-node/vault_files/ ~/.config/macksie/
```

Remove the `--identity-node-socket` flag from
`macksie-core.service`. Restart:
`systemctl --user restart macksie-core`. The Keep boots in
in-process fallback mode with Maxwell's identity loaded directly.

### Risk

**Network partition between Keep and Node causes all identity
operations to fail.** Mitigation: the Keep returns honest 503
`node_unreachable` errors. The outbox continues to queue outbound
events. When the Node reconnects, the outbox flushes, and the
continuity ledger detects and repairs any gaps. For v1.0 on a single
machine (UDS), this risk is equivalent to "the Node process crashed"
— systemd's `Restart=always` handles it. For cross-machine
deployment, Tailscale's reliability is the bounding factor, and
Tailscale is already the assumed transport for LAN/mesh
communication.

---

## Dependency Graph

```mermaid
graph TD
    A["Stage A<br/>node-api crate<br/>(done)"] --> B
    A --> C
    B --> C
    C --> D
    C --> E
    D --> E
    E --> F
    F --> G

    style A fill:#4a9,stroke:#333,color:#000
    style B fill:#69b,stroke:#333,color:#fff
    style C fill:#69b,stroke:#333,color:#fff
    style D fill:#69b,stroke:#333,color:#fff
    style E fill:#69b,stroke:#333,color:#fff
    style F fill:#b96,stroke:#333,color:#fff
    style G fill:#b96,stroke:#333,color:#fff
```

**Dependency detail:**

| Stage | Blocks on | Rationale |
|---|---|---|
| B | A | Needs the trait crate to compile the adapter. |
| C | A, B | Authorization queries need the signer (grant issuance calls `sign_grant` before writing to the ledger). |
| D | C | Content reads require authorization checks (`AuthorizationQuery` must be in place). |
| E | C, D | Event delivery includes grant events (Stage C) and may reference content (Stage D). |
| F | B, C, D, E | All four traits must be fully extracted before the Keep can boot without identity files. |
| G | F | The Node must be able to serve all four traits before it can run on a separate machine. |

Stages C and D have no dependency on each other and could be
parallelized, but serializing them is safer because content reads
call authorization checks.

---

## Final Proof: The Whole-Strangler Test

When all six stages are landed, the following single test proves the
strangler is complete:

```rust
/// Test name: `strangler_complete_identity_neutral_keep`
/// Location: `core/tests/strangler_complete.rs`
///
/// This test passes only when:
/// 1. The Keep boots with no identity.json (Stage F).
/// 2. Two Nodes connect to one Keep (Stage G).
/// 3. The full Kin lifecycle works across the boundary
///    (Stages B, C, D, E).

#[tokio::test]
async fn strangler_complete_identity_neutral_keep() {
    // 1. Start Keep with --identity-node-socket, no identity.json
    let keep = spawn_keep_no_identity().await;
    assert_eq!(keep.health().await, 200);
    assert_eq!(keep.get_identity().await.status(), 503);

    // 2. Start two Nodes, both connect to the Keep
    let node_maxwell = spawn_node("maxwell.macksie.com").await;
    let node_scarlett = spawn_node("scarlett.macksie.com").await;

    // 3. Keep now reports identity
    assert_eq!(keep.get_identity().await.status(), 200);

    // 4. Full Kin lifecycle
    let relationship = keep.propose_relationship("maxwell", "scarlett").await;
    node_scarlett.accept_relationship(&relationship).await;

    let grant = keep.issue_grant("maxwell", "scarlett", "files.read", "album/1").await;
    assert_eq!(grant.status(), 200);

    let authz = keep.authorize("scarlett", "files.read", "album/1").await;
    assert!(matches!(authz, AuthorizationDecision::Allowed { .. }));

    // 5. Upload a file via the ContentStore trait
    let upload = keep.upload_file("maxwell", b"hello vault").await;
    assert_eq!(upload.status(), 200);

    // 6. Scarlett reads the file (authorized)
    let read = keep.read_file("scarlett", &upload.file_id).await;
    assert_eq!(read.bytes, b"hello vault");

    // 7. Maxwell revokes
    keep.revoke_grant("maxwell", &grant.grant_id).await;

    // 8. Scarlett is denied
    let authz_after = keep.authorize("scarlett", "files.read", "album/1").await;
    assert!(matches!(authz_after, AuthorizationDecision::Denied {
        reason: DenialReason::Revoked { .. }
    }));

    // 9. Dick (third identity, no grant) is denied
    let node_dick = spawn_node("dick.macksie.com").await;
    let authz_dick = keep.authorize("dick", "files.read", "album/1").await;
    assert!(matches!(authz_dick, AuthorizationDecision::Denied {
        reason: DenialReason::NoGrant
    }));

    // 10. Continuity: both Nodes agree on Merkle root
    let cp_maxwell = node_maxwell.checkpoint().await;
    let cp_scarlett = node_scarlett.checkpoint().await;
    assert_eq!(cp_maxwell.merkle_root_hex, cp_scarlett.merkle_root_hex);
}
```

This test is the single assertion that the strangler is done. It
exercises all four traits, both Nodes, the UDS transport, the
outbox, and the continuity ledger. It is the Stage G acceptance
test extended with the full Kin lifecycle.

---

## Whole-Migration Rollback Plan

If the strangler must be abandoned at any point between Stages B and
G, the following procedure returns to the pre-strangler state:

### Step 1: Stop the Node

```bash
systemctl --user stop macksie-node 2>/dev/null || true
```

### Step 2: Restore identity files to the Keep's state directory

If Stage F or G has been deployed, the identity files were moved to
the Node's state directory. Copy them back:

```bash
NODE_STATE="/var/lib/macksie-node"  # or wherever the Node was configured
KEEP_STATE="$HOME/.config/macksie"

cp "$NODE_STATE/identity.json" "$KEEP_STATE/"
cp "$NODE_STATE/keys.json" "$KEEP_STATE/"
cp "$NODE_STATE/device.json" "$KEEP_STATE/"
cp -r "$NODE_STATE/kin/" "$KEEP_STATE/"
cp -r "$NODE_STATE/vault_files/" "$KEEP_STATE/"
cp "$NODE_STATE/messages.json" "$KEEP_STATE/" 2>/dev/null || true
cp "$NODE_STATE/notifications.json" "$KEEP_STATE/" 2>/dev/null || true
```

### Step 3: Remove the Node socket flag from systemd

```bash
# Edit ~/.config/systemd/user/macksie-core.service
# Remove --identity-node-socket from ExecStart
systemctl --user daemon-reload
```

### Step 4: Restart the Keep

```bash
systemctl --user restart macksie-core
```

### Step 5: Verify

```bash
curl -s http://127.0.0.1:7331/api/v1/health | jq .
curl -s -H "Authorization: Bearer $(cat ~/.config/macksie/auth-token)" \
  http://127.0.0.1:7331/api/v1/identity | jq .
cargo test --package macksie-core  # 342 tests pass
```

### Step 6: Git revert (for development rollback)

If the rollback is during development (not production), revert the
stage commits:

```bash
# Find the Stage B commit
git log --oneline --grep="H-05 Stage B"

# Revert all strangler stages (G through B, in reverse order)
git revert --no-edit <stage-g-sha>..<stage-b-sha>
```

This restores the `AppState` struct, the `lib.rs` startup path, and
all route handlers to their pre-strangler state. The
`macksie-node-api` crate (Stage A) can be kept — it has no runtime
effect and may be useful for future work.

### Step 7: Rebuild and deploy

```bash
cd ~/macksie/core
cargo build --release
cp target/release/macksie-core ~/.local/bin/
systemctl --user restart macksie-core
```

The Keep is now running the pre-strangler binary with the
pre-strangler state directory layout. All 342 tests pass. The
prime-directive sweep still shows 27/27.

---

## Compatibility with the Killer Demo

Nothing in this design conflicts with `docs/THE_KILLER_DEMO.md`. The
strangler is a backend architecture change; the killer demo is a
frontend experience. The Keep's HTTP API surface is unchanged — every
route that the Kingdom game, the Tauri desktop app, or the Android
app calls today continues to work identically after the strangler.

The one user-visible change is honest error reporting: if the Node
is unreachable, the Keep returns `503 node_unreachable` instead of
silently failing. This is consistent with the Macksie value of
"honest state over comforting UI" — the Kingdom game can show a
"reconnecting" indicator rather than pretending everything is fine.

The killer demo does not require multi-identity or geographic
separation. Stage G (move identity to VM) is not on the critical
path for the demo. Stages B–F improve the architecture without
changing the demo's behavior. The demo can ship before Stage G is
complete.
