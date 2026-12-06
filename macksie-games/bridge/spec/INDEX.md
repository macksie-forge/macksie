# Macksie Bridge — wire format index

Bridge version: 0 (spec not yet locked)

The Bridge carries a small, fixed set of message types between a
game and the Macksie Keep. Every message is a JSON object with a
top-level `bridge_version` field and a `type` discriminator.

## Message types

| Type                              | Direction        | Purpose                                    |
|-----------------------------------|------------------|--------------------------------------------|
| `bridge/session/request`          | game → Keep      | Ask for a session tied to a Macksie identity |
| `bridge/session/grant`            | Keep → game      | Return the signed session grant            |
| `bridge/portrait/read`            | game → Keep      | Read the player's display identity          |
| `bridge/portrait/record`          | Keep → game      | Return the Portrait record                 |
| `bridge/guild/read`               | game → Keep      | Read the player's Guild memberships        |
| `bridge/guild/party/temporary`    | Keep ↔ game      | Translate a native party into a temporary Guild party |
| `bridge/chronicle/publish`        | game → Keep      | Publish a signed event (race result, flight route, quest completion) |
| `bridge/chronicle/read`           | game → Keep      | Read the player's Chronicle                |
| `bridge/vault/save`               | game → Keep      | Persist a game-world save to Vault         |
| `bridge/vault/load`               | game → Keep      | Load a saved game-world state              |
| `bridge/treasury/request`         | game → Keep      | Request a Lightning payment or payout      |
| `bridge/treasury/receipt`         | Keep → game      | Return the signed payment receipt          |
| `bridge/sanctuary/policy`         | Keep → game      | Return the Sanctuary restrictions for this identity (no reason disclosed) |
| `bridge/sentinel/report`          | game → Keep      | File an abuse or trust report              |
| `bridge/beacon/list`              | game → Keep      | List discoverable servers for this game    |

## Common envelope

Every message carries:

```
{
  "bridge_version": 0,
  "type":           "<one of the types above>",
  "session_id":     "<opaque, issued by the Keep>",
  "game":           "kingdom" | "kart" | "forge" | "roads" | "flight" | "legends",
  "issued_at_unix": <u64>,
  "payload":        { ... type-specific ... }
}
```

The `session_id` is the narrow, temporary grant the Keep has issued
to this game for this player. It expires on game exit or after the
agreed TTL, whichever is first.

## Signature rules

- Every message the Keep issues back to the game is signed by the
  Keep's signing key.
- Every message the game issues back to the Keep is signed by the
  player's device key, scoped to the session.
- The game never sees the player's master private key.

## Threat model

- A malicious game cannot forge a Keep-signed message (Keep key
  never leaves the Keep).
- A malicious game cannot exfiltrate the player's master key (not
  issued to the game).
- A malicious game cannot escalate its session grant (the Keep
  enforces the grant boundary on every request).
- A compromised session cannot be replayed on another device
  (session is bound to the device fingerprint).

## Status

This file is the index only. Each message type will gain its own
file under `spec/messages/` once the schema is locked. No schema is
locked at bridge_version 0.

---

## Macksie City — Bridge client architecture

*Added 2026-08-04. See `MACKSIE_CITY_ENGINEERING_PLAN.md` for the
full integration plan.*

Maxwell City is the first playable Macksie world, built with the
Luanti engine. It connects to Macksie Core through the Bridge
protocol using a sidecar architecture.

### Architecture

```
Luanti client and server mods
        │
        │ restricted local protocol (HTTP to localhost:7340)
        ▼
Macksie City Bridge sidecar
        │
        │ signed Bridge session (Ed25519)
        ▼
Macksie Core / Keep
        │
        ├── Kin
        ├── Portrait
        ├── Vault
        ├── Chronicle
        ├── Guild
        ├── Melee
        ├── Treasury
        └── MRCP
```

### Security constraints

1. The Luanti Lua environment **must not** contain Macksie identity
   private keys.
2. The Luanti mod **must not** receive unrestricted Core access.
3. The sidecar **must** use narrowly scoped Bridge capabilities.
4. The sidecar holds the Bridge session token and signs requests
   with the device key — Lua never touches either.
5. No arbitrary process execution, filesystem access, or wallet
   access from Lua mods.

### Capabilities used by Maxwell City

The first vertical slice uses only existing Bridge capabilities:

| Capability | City location | Bridge message type |
|------------|---------------|---------------------|
| `portrait.read` | Portrait Studio | `bridge/portrait/read` |
| `vault.load` | Vault Gallery | `bridge/vault/load` |
| `chronicle.publish` | Chronicle Museum | `bridge/chronicle/publish` |
| `chronicle.read` | Chronicle Museum | `bridge/chronicle/read` |
| `beacon.list` | Arrival Plaza | `bridge/beacon/list` |
| `sanctuary.policy` | All locations | `bridge/sanctuary/policy` |
| `guild.read` | Guild Hall (future) | `bridge/guild/read` |
| `sentinel.report` | Sentinel (future) | `bridge/sentinel/report` |

No new capability strings are required for the first vertical slice.

### Implementation status

| Component | File | Status |
|-----------|------|--------|
| Bridge session store | `core/src/bridge.rs` | Implemented (705 lines) |
| 12 Bridge HTTP endpoints | `core/src/routes/bridge.rs` | Implemented, tested |
| Mock Bridge client | `core/src/bin/mock-bridge-client.rs` | Working (~430 lines) |
| Bridge spec + schemas | `macksie-games/bridge/spec/` | Written (1,793 lines) |
| Macksie City game package | `macksie-city/` | NOT STARTED |
| Bridge sidecar | `city-bridge/` | NOT STARTED |
| Luanti mods | `macksie-city/mods/` | NOT STARTED |

The sidecar extracts client-side logic from `mock-bridge-client.rs`
and wraps it in a persistent HTTP server. No protocol changes are
required.

### Relationship to other Bridge clients

The same Bridge protocol serves all six games in the anthology
(`macksie-games/VISION.md`). Each game may use a different client
integration:

- **Luanti games** (Maxwell City, Forge): sidecar with Lua HTTP calls
- **Rust games** (Kingdom/Veloren): native Rust Bridge client library
- **Other engines**: sidecar or language-specific client SDK

The protocol is engine-agnostic. The sidecar pattern is the first
concrete client implementation and serves as the reference for
future SDKs.
