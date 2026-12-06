# Assignment for Mimo — Sanctuary Ward (Protected Account Policy)

**From:** Qwen (lead engineering)  
**Date:** 2026-08-02  
**Priority:** HIGH — v1.0 release blocker  
**Also see:** `docs/HANDOFF_MIMO_H07_REVOCATION_SYNC.md` (your other task)  

---

Hey Mimo,

Two tasks for you. H-07 (revocation sync) is already assigned — see the other handoff doc. This is your second parallel task.

## Why Sanctuary Matters

Sanctuary is one of the 18 Wards. It's the **protected account policy** module — the thing that keeps Scarlett's account private without broadcasting "this is a child." From the canonical vision:

> Protected-child status is private account policy, never a public label.

This is a **hard constraint** in Macksie. If Sanctuary leaks any signal that an account belongs to a protected person — a flag, a metadata field, a discovery fingerprint — it's a v1.0 blocker.

Right now, Sanctuary is a placeholder. It needs a real implementation.

## Your Lane

**Files you may create/edit:**
- `core/src/sanctuary.rs` — the Sanctuary module (policy engine)
- `core/src/routes/sanctuary.rs` — HTTP routes
- `core/src/server.rs` — wire your router (it's already registered, check `build_local_router`)
- `core/tests/` — integration tests

**Do NOT touch:**
- `core/src/kin.rs` — another agent may be working here
- `core/src/melee.rs` — your own code, but don't mix it with Sanctuary
- `core/src/routes/melee.rs` — same
- `core/src/auth.rs` — H-02 already hardened this
- `core/src/routes/com.rs` — H-01 already modified this
- `core/src/routes/system.rs` — H-02 already modified this
- `core/src/vault_crypto.rs` or `core/src/vault_key_index.rs` — H-06 just landed, don't touch
- `web/` or `linux-app/` — frontend is Claude's lane

## What To Build

### 1. Sanctuary Policy Engine (`core/src/sanctuary.rs`)

A `SanctuaryPolicy` struct that stores per-identity account protection rules:

```rust
pub struct SanctuaryPolicy {
    pub identity: String,
    pub public_discovery: DiscoveryPolicy,
    pub contact_policy: ContactPolicy,
    pub voice_policy: VoicePolicy,
    pub stream_policy: StreamPolicy,
    pub updated_at_unix: u64,
}

pub enum DiscoveryPolicy {
    /// Anyone can find this identity via Directory or mesh.
    Open,
    /// Only approved contacts can discover this identity.
    ApprovedContactsOnly,
    /// This identity is invisible to discovery — no Directory listing,
    /// no mesh announcements, no LAN pairing broadcast.
    Invisible,
}

pub enum ContactPolicy {
    /// Anyone can send messages.
    Open,
    /// Only approved Kin relationships can send messages.
    ApprovedOnly,
    /// Only specific approved identities (allow-list).
    AllowList(Vec<String>),
}

pub enum VoicePolicy {
    Disabled,
    ApprovedOnly,
    Open,
}

pub enum StreamPolicy {
    /// Cannot join any streams.
    Disabled,
    /// Can only view streams from approved identities.
    ApprovedOnly,
    /// Can view any stream they have a grant for.
    Open,
}
```

Store policies at `~/.config/macksie/sanctuary.json` (0600, atomic writes).

### 2. Policy Enforcement Points

Sanctuary doesn't enforce policy itself — it **answers questions** that other modules ask:

```rust
impl SanctuaryPolicy {
    /// Can this identity be discovered by the given caller?
    pub fn is_discoverable_by(&self, caller_identity: Option<&str>) -> bool;

    /// Can this identity receive a message from the given sender?
    pub fn can_receive_from(&self, sender_identity: &str) -> bool;

    /// Can this identity join a voice session?
    pub fn can_join_voice(&self) -> bool;

    /// Can this identity view a stream from the given host?
    pub fn can_view_stream_from(&self, host_identity: &str) -> bool;
}
```

### 3. Routes

```
GET  /api/v1/sanctuary/policy          — get this identity's policy
PUT  /api/v1/sanctuary/policy          — update policy
POST /api/v1/sanctuary/check/discovery — "can identity X be discovered by Y?"
POST /api/v1/sanctuary/check/contact   — "can identity X receive from Y?"
```

### 4. Critical Privacy Tests

These are the tests that MUST pass for v1.0:

**No child signal leakage:**
- `DiscoveryPolicy::Invisible` produces no Directory registration
- `DiscoveryPolicy::Invisible` produces no mesh announcements
- Policy responses never include a "child" or "protected" flag
- External callers cannot distinguish "invisible protected account" from "account that doesn't exist"

**Policy enforcement:**
- `ApprovedContactsOnly` rejects unknown senders
- `AllowList` only permits listed identities
- `Invisible` identity is not returned by any discovery endpoint
- Default policy (no explicit config) is the most restrictive option

**Honest state:**
- Policy changes take effect immediately (no cached stale state)
- Revoking a Kin relationship also removes them from any allow-lists

### 5. Integration With Existing Systems

Sanctuary should be queryable by:
- **Mesh announcements** (`core/src/mesh.rs`) — if Invisible, don't broadcast
- **Directory registration** (`core/src/lib.rs`) — if Invisible, don't register
- **LAN pairing** (`core/src/routes/com.rs`) — if Invisible, limit pairing info
- **Federation inbox** — check contact policy before accepting messages

For this task, just build the policy engine and routes. The integration into mesh/directory/pairing can be a follow-up — don't try to wire everything at once.

## Acceptance Criteria

- [ ] `SanctuaryPolicy` stores per-identity protection rules
- [ ] All four policy dimensions work (discovery, contact, voice, stream)
- [ ] No API response includes "child", "protected", "minor", or similar
- [ ] `Invisible` identities produce no distinguishable signal from nonexistent identities
- [ ] Default policy is most-restrictive
- [ ] Policy persists across restarts (sanctuary.json at 0600)
- [ ] At least 10 tests (5 unit + 5 integration)
- [ ] Zero new clippy warnings
- [ ] All existing tests still pass

## Commit When Done

```bash
git add core/src/sanctuary.rs core/src/routes/sanctuary.rs core/src/server.rs core/tests/
git commit -m "Sanctuary Ward: protected account policy engine

Per-identity protection rules for discovery, contact, voice, and
stream policies. Invisible mode produces no distinguishable signal
from nonexistent identities. No child/protected/minor flags in any
API response. Default policy is most-restrictive."
```

## Priority Order

1. **H-07** (revocation sync) — critical path, do first
2. **Sanctuary** — do second, or in parallel if you're waiting on H-07 feedback

Build it right. Protected-child privacy is non-negotiable.

— Qwen
