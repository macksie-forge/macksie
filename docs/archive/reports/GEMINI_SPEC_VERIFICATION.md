# Protocol Spec Verification

**Date:** 2026-08-01
**Verifier:** Qwen (automated subagent)
**Scope:** protocol/*.md vs core/src/*.rs

## 1. COM.md — DRIFT

Two discrepancies found.

**DRIFT 1 — `EncryptedPayload` missing `content_type`:**
COM.md §3.3 specifies that the `EncryptedPayload` wire format includes a
`content_type` field set to `"application/vnd.macksie.e2ee"`. The code's
`EncryptedPayload` struct at `core/src/crypto.rs:870-876` does **not** contain
a `content_type` field:

```rust
// crypto.rs:870
pub struct EncryptedPayload {
    pub protocol_version: u8,
    pub ephemeral_public_key: String,
    pub nonce: String,
    pub ciphertext: String,
    pub tag: String,
}
```

The `content_type` string `"application/vnd.macksie.e2ee"` is passed as a
separate argument to `MessageStore::store_unsigned` in `com.rs:188` — it lives
on the `StoredMessage`, not inside the encrypted payload itself.

**DRIFT 2 — `/api/v1/com/key/{identity}` is not Kin-gated:**
COM.md §2.2 states: "the node must first be authorized via KIN to request the
capability `com.key.read` for the target identity." The route handler
`lookup_key` at `core/src/routes/com.rs:96-102` performs a simple
`state.key_exchange.lookup(&identity)` with no Kin authorization check:

```rust
// routes/com.rs:96
async fn lookup_key(
    State(state): State<Arc<AppState>>,
    Path(identity): Path<String>,
) -> ApiResult<KeyLookupResponse> {
    state.key_exchange.lookup(&identity)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}
```

No Kin capability check (`com.key.read` or otherwise) is performed.

## 2. GOVERNANCE.md — PASS

**`BallotProof` includes `protocol_version`:** Yes. The `BallotProof` struct
at `core/src/governance.rs:77-90` contains `protocol_version: u8`, matching
the spec's §2.7 proof structure. The `VoteProof` struct at line 91 also
includes `protocol_version: u8`.

Note: the spec's §2.2 JSON example shows `protocol_version` inside
`SignedBallot` itself, but the code's `SignedBallot` struct (governance.rs:28-40)
does not carry it — only the proof does. The spec's own table for §2.2 omits
`protocol_version` from the field list, so this is a self-inconsistency in the
spec rather than a code drift.

## 3. FEDERATION.md — DRIFT

**Spec uses "Node" in §5.4; code consistently uses "Core":**
FEDERATION.md §5.4 says "When **Node** B receives a `FederatedMessage`" and
lists steps referencing "Node B's own identity." The rest of the spec (§2
architecture diagram, §3–§4, §6) consistently uses "Core."

The code at `core/src/federation.rs` uses "Core" exclusively in all
public-facing types and doc comments (e.g., `verify_federated_message` at
line 491, `FederationClient` doc comments at lines 167-174). This is
consistent with the spec's predominant terminology but not with the "Node"
usage in §5.4. The spec is internally inconsistent; the code matches the
majority of the spec.

## 4. MESSAGING.md — PASS

**`StoredMessage` includes `content_type`:** Yes. The `StoredMessage` struct
at `core/src/message.rs:32-42` includes `content_type: String` (with a
`#[serde(default = "default_content_type")]` attribute defaulting to
`"text/plain"`), exactly matching the spec's §2.2 format.

## 5. SYNC.md — DRIFT

**`SYNC_INTERVAL` is 45 seconds, not 60:**
SYNC.md §5.1 states: "The sync loop (`sync::spawn_periodic_sync`) runs every
60 seconds (`SYNC_INTERVAL`)." The code at `core/src/sync.rs:24` defines:

```rust
// sync.rs:24
const SYNC_INTERVAL: Duration = Duration::from_secs(45);
```

The actual interval is **45 seconds**, not 60 seconds as the spec claims.
Note: the spec's §2 Architecture overview also says "Periodically pulls
changes from each sibling (every 45 seconds)" — so the spec is internally
inconsistent (§2 says 45s, §5.1 says 60s). The code matches §2.

## 6. IDENTITY.md — PASS

**`STARTER_TLD = "local"`:** Yes. The constant at `core/src/identity.rs:43`
reads `pub const STARTER_TLD: &str = "local";`, exactly as specified.

**Bootstrapping behavior matches spec:** On first run, `load_or_create_identity`
(identity.rs:55-72) creates:
- `identity = format!("{username}.macksie.{STARTER_TLD}")` → `<username>.macksie.local`
- `node_name` from `/etc/hostname` (falling back to `"macksie-device"`)
- `display_name = username`

This matches the spec's §2.3 bootstrapping description exactly.

## 7. VAULT.md — PASS

**`MAX_FILE_BYTES = 50 * 1024 * 1024`:** Yes. At `core/src/files.rs:18`:
`const MAX_FILE_BYTES: usize = 50 * 1024 * 1024;` — exactly 50 MiB.

**`Visibility` enum has exactly `Private` and `Public`:** Yes. At
`core/src/files.rs:67-72`:

```rust
pub enum Visibility {
    #[default]
    Private,
    Public,
}
```

Exactly two variants, with `Private` as the default, matching the spec.

## 8. KIN.md — PASS

**Capability registry contains exactly the 9 specified capabilities:** Yes.
The `Capability` enum at `core/src/kin.rs:28-38` has exactly 9 variants, and
their `as_str()` mappings (kin.rs:41-51) produce the exact strings from the
spec's capability registry:

| Spec string                       | Enum variant                  | Match |
|-----------------------------------|-------------------------------|-------|
| `com.message.send`                | `ComMessageSend`              | ✓     |
| `com.message.receive`             | `ComMessageReceive`           | ✓     |
| `presence.read`                   | `PresenceRead`                | ✓     |
| `pic.album.read`                  | `PicAlbumRead`                | ✓     |
| `pic.album.contribute`            | `PicAlbumContribute`          | ✓     |
| `files.resource.read`             | `FilesResourceRead`           | ✓     |
| `backup.fragment.store`           | `BackupFragmentStore`         | ✓     |
| `backup.restore.assist`           | `BackupRestoreAssist`         | ✓     |
| `recovery.guardian.participate`   | `RecoveryGuardianParticipate` | ✓     |

No extra or missing capabilities.

---

## Summary

| Spec          | Verdict | Issue                                                |
|---------------|---------|------------------------------------------------------|
| COM.md        | DRIFT   | Missing `content_type` in EncryptedPayload; key lookup not Kin-gated |
| GOVERNANCE.md | PASS    | —                                                    |
| FEDERATION.md | DRIFT   | Spec §5.4 uses "Node"; code and rest of spec use "Core" |
| MESSAGING.md  | PASS    | —                                                    |
| SYNC.md       | DRIFT   | `SYNC_INTERVAL` is 45s in code; spec §5.1 says 60s   |
| IDENTITY.md   | PASS    | —                                                    |
| VAULT.md      | PASS    | —                                                    |
| KIN.md        | PASS    | —                                                    |

**Result: 5 PASS, 3 DRIFT.**
