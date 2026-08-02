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
