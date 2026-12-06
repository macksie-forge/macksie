# Macksie Bridge — Message Schemas

Bridge version: 0 (spec not yet locked)  
Companion document: [INDEX.md](./INDEX.md)

This file defines the concrete payload schema for every Bridge message
type listed in the index. All payloads are wrapped inside the common
envelope described in INDEX.md; the schemas below apply to the
`payload` field only.

---

## Common envelope (reference)

```json
{
  "bridge_version": 0,
  "type": "bridge/<ward>/<action>",
  "session_id": "string — opaque, issued by the Keep",
  "game": "kingdom | kart | forge | roads | flight | legends",
  "issued_at_unix": 1719900000,
  "payload": {}
}
```

Every `payload` in this document is the value of the envelope's
`payload` field.

---

## 1. `bridge/session/request`

### Purpose

A game asks the Keep to open a short-lived session grant so the game
can read and write Macksie data on behalf of the logged-in player.

### Direction

game → Keep

### Payload schema

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "BridgeSessionRequest",
  "type": "object",
  "required": ["identity", "device_id", "device_fingerprint", "requested_at_unix", "signature"],
  "additionalProperties": false,
  "properties": {
    "identity": {
      "type": "string",
      "description": "Fully qualified identity, e.g. maxwell@macksie.com",
      "maxLength": 253
    },
    "device_id": {
      "type": "string",
      "description": "Unique identifier for the device running the game"
    },
    "device_fingerprint": {
      "type": "string",
      "description": "Hardware-bound fingerprint that binds this session to this machine"
    },
    "requested_at_unix": {
      "type": "integer",
      "description": "Current UTC seconds since epoch"
    },
    "signature": {
      "type": "string",
      "description": "Ed25519 signature of the proof struct, base64-encoded"
    }
  }
}
```

### Example

```json
{
  "identity": "maxwell@macksie.com",
  "device_id": "megadesk-4f8a1b",
  "device_fingerprint": "sha256:9a1c...3f20",
  "requested_at_unix": 1719900001,
  "signature": "AAAA...base64=="
}
```

### Signature

The game signs the following proof bytes with the player's device
session key (derived during initial Keep pairing, never the master key):

```
proof = { "identity", "device_id", "device_fingerprint", "requested_at_unix" }
signature = Ed25519_sign(session_private_key, canonical_json(proof))
```

The Keep verifies the signature against the device's registered public
key before issuing a session grant.

### Threat model

| Attack | Mitigation |
|--------|-----------|
| Replay a stale session request | `requested_at_unix` must be within a 60-second freshness window |
| Request a session from a stolen device fingerprint | The Keep checks the fingerprint against the device registry; a mismatch rejects the request |
| Request a session for a different identity | The session key is bound to exactly one identity at pairing time; the Keep enforces this |

### Cross-game translation

| Game | Native concept |
|------|---------------|
| Kingdom | Player logs into a game server via the Macksie launcher |
| Kart | Race lobby authenticates before matchmaking |
| Forge | Builder opens the world editor with a verified identity |
| Roads | Driver signs in before a convoy or delivery route |
| Flight | Pilot checks in before a flight plan is filed |
| Legends | Hero loads their profile before entering a campaign |

---

## 2. `bridge/session/grant`

### Purpose

The Keep returns a signed, time-limited session token that authorises
the game to call other Bridge endpoints on behalf of the player.

### Direction

Keep → game

### Payload schema

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "BridgeSessionGrant",
  "type": "object",
  "required": ["session_id", "identity", "device_id", "granted_capabilities", "expires_at_unix", "issued_at_unix", "keep_signature"],
  "additionalProperties": false,
  "properties": {
    "session_id": {
      "type": "string",
      "description": "Opaque session identifier, UUID v4"
    },
    "identity": {
      "type": "string",
      "description": "The identity the session is bound to"
    },
    "device_id": {
      "type": "string",
      "description": "The device the session is bound to"
    },
    "granted_capabilities": {
      "type": "array",
      "items": { "type": "string" },
      "description": "Capabilities the game may exercise during this session"
    },
    "expires_at_unix": {
      "type": "integer",
      "description": "Absolute expiry; game must re-authenticate after this time"
    },
    "issued_at_unix": {
      "type": "integer",
      "description": "When the Keep issued this grant"
    },
    "keep_signature": {
      "type": "string",
      "description": "Ed25519 signature of all other payload fields, base64"
    }
  }
}
```

### Example

```json
{
  "session_id": "f47ac10b-58cc-4372-a567-0e02b2c3d479",
  "identity": "maxwell@macksie.com",
  "device_id": "megadesk-4f8a1b",
  "granted_capabilities": [
    "portrait.read",
    "guild.read",
    "chronicle.publish",
    "chronicle.read",
    "vault.save",
    "vault.load"
  ],
  "expires_at_unix": 1719907201,
  "issued_at_unix": 1719900001,
  "keep_signature": "AAAA...base64=="
}
```

### Signature

The Keep signs:
```
proof = { "session_id", "identity", "device_id", "granted_capabilities", "expires_at_unix", "issued_at_unix" }
keep_signature = Ed25519_sign(keep_private_key, canonical_json(proof))
```

### Threat model

| Attack | Mitigation |
|--------|-----------|
| Forge a session grant | Only the Keep holds its private signing key; the game can verify but not forge |
| Extend session lifetime | The Keep enforces `expires_at_unix`; the game cannot move it |
| Add capabilities to a grant | The capability list is inside the signed payload; tampering breaks the signature |
| Replay an expired grant | Every endpoint re-checks `expires_at_unix` against the current wall clock |

### Cross-game translation

| Game | Native concept |
|------|---------------|
| Kingdom | Login token returned to the game client |
| Kart | Race server credentials with permitted race modes |
| Forge | Editor session with allowed world permissions |
| Roads | Driver credential with convoy/freight permissions |
| Flight | Pilot certificate with allowed airspace/aircraft classes |
| Legends | Campaign session with permitted save/load scope |

---

## 3. `bridge/portrait/read`

### Purpose

A game requests the player's public display identity (name, avatar
hash, crest) so it can render it in-world without a separate login
screen.

### Direction

game → Keep

### Payload schema

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "BridgePortraitRead",
  "type": "object",
  "required": ["identity"],
  "additionalProperties": false,
  "properties": {
    "identity": {
      "type": "string",
      "description": "Identity whose portrait is requested; usually the session owner"
    }
  }
}
```

### Example

```json
{
  "identity": "maxwell@macksie.com"
}
```

### Signature

Signed by the game's session key via the envelope signature mechanism
(device key, scoped to session). The Keep also verifies the session_id
matches the identity requested.

### Threat model

| Attack | Mitigation |
|--------|-----------|
| Read another player's private portrait fields | Portrait read returns only public fields; private fields are never in the response |
| Request portraits in bulk for scraping | Rate limit enforced per session; bulk endpoint does not exist |

### Cross-game translation

| Game | Native concept |
|------|---------------|
| Kingdom | Player character nameplate and crest displayed above their head |
| Kart | Racer profile shown in the lobby and results screen |
| Forge | Builder attribution shown on published worlds |
| Roads | Driver identity shown on vehicle livery and leaderboards |
| Flight | Pilot callsign and airline insignia on the aircraft |
| Legends | Hero name displayed on the save file and party screen |

---

## 4. `bridge/portrait/record`

### Purpose

The Keep returns the full public Portrait record for the requested
identity.

### Direction

Keep → game

### Payload schema

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "BridgePortraitRecord",
  "type": "object",
  "required": ["identity", "display_name", "avatar_hash", "crest_id", "updated_at_unix", "keep_signature"],
  "additionalProperties": false,
  "properties": {
    "identity": {
      "type": "string"
    },
    "display_name": {
      "type": "string",
      "description": "Human-readable display name, max 64 bytes"
    },
    "avatar_hash": {
      "type": "string",
      "description": "SHA-256 hash of the current avatar image; game fetches the image separately via Vault if it doesn't have it cached"
    },
    "crest_id": {
      "type": "string",
      "description": "Identifier for the player's chosen crest/heraldry graphic"
    },
    "pronouns": {
      "type": "string",
      "description": "Optional; free-form, max 32 bytes"
    },
    "bio": {
      "type": "string",
      "description": "Optional; max 512 bytes"
    },
    "updated_at_unix": {
      "type": "integer"
    },
    "keep_signature": {
      "type": "string",
      "description": "Ed25519 signature over all other payload fields"
    }
  }
}
```

### Example

```json
{
  "identity": "maxwell@macksie.com",
  "display_name": "Maxwell",
  "avatar_hash": "a3f2c8e1b9d4057f6e8a1c3d0b9f7e5a2c8d1b4f6e9a3c0d7b5f2e8a1c4d6b",
  "crest_id": "crest-keeper-of-time-v2",
  "pronouns": "he/him",
  "bio": "Director of Time. Builder of Macksie.",
  "updated_at_unix": 1719800000,
  "keep_signature": "AAAA...base64=="
}
```

### Signature

Keep signs all fields except `keep_signature` itself.

### Threat model

| Attack | Mitigation |
|--------|-----------|
| Forge a portrait record | Keep signature cannot be forged |
| Inject a malicious avatar hash | The hash is a fixed-length hex string; the game fetches the image from Vault where it is independently validated |

### Cross-game translation

| Game | Native concept |
|------|---------------|
| Kingdom | Character appearance data loaded into the avatar renderer |
| Kart | Racer profile card displayed in lobby |
| Forge | Builder identity overlay on the world info panel |
| Roads | Driver card in the garage UI |
| Flight | Pilot dossier in the briefing room |
| Legends | Hero profile on the character select screen |

---

## 5. `bridge/guild/read`

### Purpose

A game requests the list of Guilds the session player belongs to, so
the game can surface guild UI (castles, racing teams, workshops).

### Direction

game → Keep

### Payload schema

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "BridgeGuildRead",
  "type": "object",
  "required": ["identity"],
  "additionalProperties": false,
  "properties": {
    "identity": {
      "type": "string",
      "description": "Identity whose guild memberships are requested"
    },
    "guild_id": {
      "type": "string",
      "description": "Optional; read a single guild by ID instead of all memberships"
    }
  }
}
```

### Example

```json
{
  "identity": "maxwell@macksie.com"
}
```

### Signature

Signed by the game's session key. The Keep verifies session ownership
and that the requested identity matches the session identity.

### Threat model

| Attack | Mitigation |
|--------|-----------|
| Read guilds of another identity | Session is bound to one identity; Keep rejects cross-identity reads |
| Enumerate all guilds | No bulk enumeration endpoint exists; only membership-scoped reads |

### Cross-game translation

| Game | Native concept |
|------|---------------|
| Kingdom | Guild castle list in the world map |
| Kart | Racing teams the player belongs to |
| Forge | Workshop communities / building collectives |
| Roads | Transport companies / convoy crews |
| Flight | Airlines and flying clubs |
| Legends | Adventuring parties / faction memberships |

---

## 6. `bridge/guild/party/temporary`

### Purpose

Translate a game-native temporary group (race lobby, build session,
co-op party) into a Macksie Guild temporary party so the group
persists across games and appears in each member's Guild record.

### Direction

Keep ↔ game (bidirectional)

**game → Keep:** request to create or dissolve a temporary party.  
**Keep → game:** acknowledge creation/dissolution with a signed party
record.

### Payload schema — request (game → Keep)

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "BridgeGuildPartyTemporaryRequest",
  "type": "object",
  "required": ["action", "party_id", "members", "requested_at_unix"],
  "additionalProperties": false,
  "properties": {
    "action": {
      "type": "string",
      "enum": ["create", "dissolve"],
      "description": "create = form a new temporary party; dissolve = tear it down"
    },
    "party_id": {
      "type": "string",
      "description": "Client-generated UUID for the party; reused in dissolve"
    },
    "members": {
      "type": "array",
      "items": {
        "type": "object",
        "required": ["identity", "device_id"],
        "additionalProperties": false,
        "properties": {
          "identity": { "type": "string" },
          "device_id": { "type": "string" }
        }
      },
      "description": "All members of the party; the session owner must be one of them",
      "minItems": 2,
      "maxItems": 32
    },
    "requested_at_unix": {
      "type": "integer"
    }
  }
}
```

### Payload schema — response (Keep → game)

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "BridgeGuildPartyTemporaryResponse",
  "type": "object",
  "required": ["action", "party_id", "guild_party_id", "members", "expires_at_unix", "issued_at_unix", "keep_signature"],
  "additionalProperties": false,
  "properties": {
    "action": {
      "type": "string",
      "enum": ["created", "dissolved"]
    },
    "party_id": {
      "type": "string",
      "description": "The client-generated party_id echoed back"
    },
    "guild_party_id": {
      "type": "string",
      "description": "Keep-assigned canonical party ID in the Guild ledger"
    },
    "members": {
      "type": "array",
      "items": {
        "type": "object",
        "required": ["identity", "device_id", "accepted"],
        "properties": {
          "identity": { "type": "string" },
          "device_id": { "type": "string" },
          "accepted": { "type": "boolean", "description": "true once the member's Keep has acknowledged the party" }
        }
      }
    },
    "expires_at_unix": {
      "type": "integer",
      "description": "Temporary parties auto-dissolve after this time"
    },
    "issued_at_unix": {
      "type": "integer"
    },
    "keep_signature": {
      "type": "string"
    }
  }
}
```

### Example — request

```json
{
  "action": "create",
  "party_id": "a1b2c3d4-e5f6-7890-abcd-ef1234567890",
  "members": [
    { "identity": "maxwell@macksie.com", "device_id": "megadesk-4f8a1b" },
    { "identity": "scarlett@macksie.com", "device_id": "scarlett-tablet-9c2d" }
  ],
  "requested_at_unix": 1719900100
}
```

### Example — response

```json
{
  "action": "created",
  "party_id": "a1b2c3d4-e5f6-7890-abcd-ef1234567890",
  "guild_party_id": "guild-party-7f3a9b2c",
  "members": [
    { "identity": "maxwell@macksie.com", "device_id": "megadesk-4f8a1b", "accepted": true },
    { "identity": "scarlett@macksie.com", "device_id": "scarlett-tablet-9c2d", "accepted": true }
  ],
  "expires_at_unix": 1719907300,
  "issued_at_unix": 1719900101,
  "keep_signature": "AAAA...base64=="
}
```

### Signature

Request: game's session key signs the request proof struct.
Response: Keep signs the response proof struct.

### Threat model

| Attack | Mitigation |
|--------|-----------|
| Add a member to a party without their consent | The Keep requires each member's Keep to acknowledge (`accepted: false` until confirmed) |
| Create a party impersonating another identity | Session key is identity-bound; the Keep checks membership of the session owner |
| Keep a temporary party alive indefinitely | `expires_at_unix` is set by the Keep, not the game |

### Cross-game translation

| Game | Native concept |
|------|---------------|
| Kingdom | Veloren party → Macksie Guild temporary party |
| Kart | STK race lobby → temporary party |
| Forge | Luanti shared-build session → temporary party |
| Roads | Rigs of Rods convoy → temporary party |
| Flight | FlightGear formation flight → temporary party |
| Legends | OpenMW small co-op party → temporary party |

---

## 7. `bridge/chronicle/publish`

### Purpose

A game publishes a signed event (race result, quest completion, flight
route, build milestone) to the player's Chronicle. This is the
canonical Bridge beat for the killer demo's beat 8 ("open a book —
it's Chronicle").

### Direction

game → Keep

### Payload schema

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "BridgeChroniclePublish",
  "type": "object",
  "required": ["event_type", "event_id", "title", "occurred_at_unix", "payload_hash", "signature"],
  "additionalProperties": false,
  "properties": {
    "event_type": {
      "type": "string",
      "description": "A short, game-agnostic category tag. Allowed values are open-ended but validated by the Keep against a known taxonomy. Examples: 'achievement', 'competitive_result', 'travel', 'creation', 'social', 'milestone'.",
      "maxLength": 64
    },
    "event_id": {
      "type": "string",
      "description": "UUID v4 generated by the game; idempotent — re-publishing the same event_id is a no-op"
    },
    "title": {
      "type": "string",
      "description": "Human-readable one-line description, max 128 bytes",
      "maxLength": 128
    },
    "description": {
      "type": "string",
      "description": "Optional longer description, max 1024 bytes",
      "maxLength": 1024
    },
    "tags": {
      "type": "array",
      "items": { "type": "string", "maxLength": 32 },
      "maxItems": 16,
      "description": "Free-form tags for filtering; e.g. the game name"
    },
    "participants": {
      "type": "array",
      "items": { "type": "string" },
      "description": "Identities of other players involved, if any"
    },
    "occurred_at_unix": {
      "type": "integer",
      "description": "When the event actually happened (not when published)"
    },
    "payload_hash": {
      "type": "string",
      "description": "SHA-256 of the full game-specific event data (not included in Bridge payload — kept in Vault if needed)"
    },
    "visibility": {
      "type": "string",
      "enum": ["private", "friends", "guild", "public"],
      "default": "private"
    },
    "signature": {
      "type": "string",
      "description": "Ed25519 signature by the game's session key"
    }
  }
}
```

### Example

```json
{
  "event_type": "competitive_result",
  "event_id": "c9f1e2d3-b4a5-6789-0cde-f1a2b3c4d5e6",
  "title": "Won the Royal Circuit — 1st place",
  "description": "8 racers, track version 4, server Forge Racing. Final lap overtook Scarlett at the hairpin.",
  "tags": ["kart", "royal-circuit", "ranked"],
  "participants": ["scarlett@macksie.com"],
  "occurred_at_unix": 1719900050,
  "payload_hash": "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
  "visibility": "friends",
  "signature": "AAAA...base64=="
}
```

### Signature

The game's session key signs:
```
proof = { "event_type", "event_id", "title", "occurred_at_unix", "payload_hash", "visibility" }
```

### Threat model

| Attack | Mitigation |
|--------|-----------|
| Publish fake achievements | The Keep checks that the `game` field in the envelope matches the `tags`/`event_type` taxonomy; suspicious patterns can be flagged but are not silently dropped (honest state) |
| Publish events for another identity | Session is identity-bound |
| Rewrite history | Chronicle is append-only; events cannot be deleted once published |
| Publish excessive data | `title` and `description` are length-capped; bulk event data goes in Vault, not the Chronicle payload |

### Cross-game translation

| Game | Native concept |
|------|---------------|
| Kingdom | Quest completion, boss defeat, crafting milestone |
| Kart | Race result with placement, track, and participants |
| Forge | World published, build milestone reached |
| Roads | Delivery completed, convoy milestone, safe-driver record |
| Flight | Flight route completed, hours logged, rescue mission |
| Legends | Quest completed, story chapter finished, achievement unlocked |

---

## 8. `bridge/chronicle/read`

### Purpose

A game requests the player's Chronicle entries to display in-world
(trophy shelf, quest log, flight logbook).

### Direction

game → Keep

### Payload schema

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "BridgeChronicleRead",
  "type": "object",
  "required": ["identity"],
  "additionalProperties": false,
  "properties": {
    "identity": {
      "type": "string"
    },
    "event_type": {
      "type": "string",
      "description": "Optional filter by event type"
    },
    "since_unix": {
      "type": "integer",
      "description": "Optional; only return events after this timestamp"
    },
    "limit": {
      "type": "integer",
      "minimum": 1,
      "maximum": 100,
      "default": 50,
      "description": "Max events to return per page"
    },
    "cursor": {
      "type": "string",
      "description": "Opaque pagination cursor from a previous read response"
    }
  }
}
```

### Example

```json
{
  "identity": "maxwell@macksie.com",
  "event_type": "competitive_result",
  "limit": 20
}
```

### Signature

Signed by the game's session key.

### Threat model

| Attack | Mitigation |
|--------|-----------|
| Read another player's private chronicle | Session identity must match requested identity; private events are only returned to the owner |
| Scrape full chronicle in bulk | `limit` capped at 100; rate-limited per session |

### Cross-game translation

| Game | Native concept |
|------|---------------|
| Kingdom | Trophy shelf / quest journal in the Manor |
| Kart | Race history and stats screen |
| Forge | Build log / publication history |
| Roads | Delivery logbook and driver record |
| Flight | Pilot logbook |
| Legends | Quest journal and achievement list |

---

## 9. `bridge/vault/save`

### Purpose

A game persists a game-world save (world state, character state,
build data) to the player's Vault. After H-06, the object is
encrypted by the Keep before being written to disk; the game submits
plaintext and receives a file_id.

### Direction

game → Keep

### Payload schema

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "BridgeVaultSave",
  "type": "object",
  "required": ["file_name", "content_type", "content_base64", "content_hash", "visibility", "uploaded_at_unix", "signature"],
  "additionalProperties": false,
  "properties": {
    "file_name": {
      "type": "string",
      "description": "Human-readable name; not a path — the Keep assigns the canonical file_id",
      "maxLength": 255
    },
    "content_type": {
      "type": "string",
      "description": "MIME type, e.g. 'application/macksie-vault-save+json', 'application/octet-stream'"
    },
    "content_base64": {
      "type": "string",
      "description": "The save data, base64-encoded. Max 50 MB decoded."
    },
    "content_hash": {
      "type": "string",
      "description": "SHA-256 of the decoded content; Keep recomputes and rejects on mismatch"
    },
    "visibility": {
      "type": "string",
      "enum": ["private", "public"],
      "default": "private"
    },
    "overwrite_file_id": {
      "type": "string",
      "description": "Optional; if set, the Keep replaces the content of this existing file_id rather than creating a new one"
    },
    "uploaded_at_unix": {
      "type": "integer"
    },
    "signature": {
      "type": "string",
      "description": "Ed25519 signature by session key"
    }
  }
}
```

### Example

```json
{
  "file_name": "Kingdom — Crown Kingdom — save slot 1",
  "content_type": "application/macksie-vault-save+json",
  "content_base64": "eyJ3b3JsZCI6ImNyb3duLWtpbmdkb20iLCJwbGF5ZXIiOnsibmFtZSI6Ik1h...==",
  "content_hash": "sha256:4a7d1ed414474e8c2c8b7d5a3f0e9b6c8d2a1f3e5b7c9d0a2f4e6b8c1d3a5f7",
  "visibility": "private",
  "uploaded_at_unix": 1719900200,
  "signature": "AAAA...base64=="
}
```

### Signature

Session key signs:
```
proof = { "device_id", "file_name", "content_type", "content_hash", "visibility", "uploaded_at_unix" }
```

### Threat model

| Attack | Mitigation |
|--------|-----------|
| Upload excessive data | 50 MB cap enforced by the Keep before writing |
| Submit a hash that doesn't match content | Keep independently recomputes SHA-256 of decoded bytes; rejects mismatch |
| Read plaintext files from disk (post-H-06) | After H-06, Vault encrypts all private objects with per-object AES-256-GCM before writing to disk; even a disk image thief cannot read content without the CEK |
| Swap content between two saved files | Associated data in the AEAD binds ciphertext to `file_id || visibility || content_hash` |

### Cross-game translation

| Game | Native concept |
|------|---------------|
| Kingdom | World save (position, inventory, quest state) |
| Kart | Custom vehicle setup / ghost replay data |
| Forge | World blueprint / build export package |
| Roads | Vehicle state / route progress save |
| Flight | Flight plan + aircraft state save |
| Legends | Campaign save file (character stats, quest progress, story state) |

---

## 10. `bridge/vault/load`

### Purpose

A game requests a previously saved Vault object by its file_id. The
Keep decrypts it (post-H-06) and returns the plaintext bytes.

### Direction

game → Keep

### Payload schema

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "BridgeVaultLoad",
  "type": "object",
  "required": ["file_id", "requested_at_unix", "signature"],
  "additionalProperties": false,
  "properties": {
    "file_id": {
      "type": "string",
      "description": "The Keep-assigned file_id returned from a previous vault/save"
    },
    "requested_at_unix": {
      "type": "integer"
    },
    "signature": {
      "type": "string",
      "description": "Ed25519 signature by session key"
    }
  }
}
```

### Example

```json
{
  "file_id": "a3f7c2d1-e8b4-4a9f-9c1d-6e5f8a2b3c7d",
  "requested_at_unix": 1719900300,
  "signature": "AAAA...base64=="
}
```

### Signature

Session key signs:
```
proof = { "device_id", "file_id", "requested_at_unix" }
```

### Threat model

| Attack | Mitigation |
|--------|-----------|
| Load another player's private files | Keep checks `files.resource.read` capability for the session identity and the requested file_id |
| Enumerate file_ids by brute force | UUIDs are 128-bit random; rate limiting per session |
| Replay an old load request | `requested_at_unix` freshness window of 5 minutes |

### Cross-game translation

| Game | Native concept |
|------|---------------|
| Kingdom | Load game save from the Manor chest |
| Kart | Load custom vehicle setup |
| Forge | Load a world blueprint into the editor |
| Roads | Resume a saved route/delivery |
| Flight | Load a saved flight plan |
| Legends | Load a campaign save from the save menu |

---

## 11. `bridge/treasury/request`

### Purpose

A game requests a Lightning payment or payout on behalf of the player
— e.g., tipping a creator, paying for a marketplace item, or
receiving a tournament prize.

### Direction

game → Keep

### Payload schema

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "BridgeTreasuryRequest",
  "type": "object",
  "required": ["action", "amount_msat", "counterparty_identity", "description", "requested_at_unix", "signature"],
  "additionalProperties": false,
  "properties": {
    "action": {
      "type": "string",
      "enum": ["send", "receive"],
      "description": "send = pay out from this identity; receive = request incoming payment"
    },
    "amount_msat": {
      "type": "integer",
      "minimum": 1,
      "description": "Amount in millisatoshis (1 sat = 1000 msat)"
    },
    "counterparty_identity": {
      "type": "string",
      "description": "Identity of the other party in the transaction"
    },
    "description": {
      "type": "string",
      "maxLength": 256,
      "description": "Human-readable memo; appears on both parties' receipts"
    },
    "invoice_hint": {
      "type": "string",
      "description": "Optional; a BOLT11 invoice or LNURL the game already has. If absent, the Keep generates one."
    },
    "requested_at_unix": {
      "type": "integer"
    },
    "signature": {
      "type": "string"
    }
  }
}
```

### Example

```json
{
  "action": "send",
  "amount_msat": 5000000,
  "counterparty_identity": "scarlett@macksie.com",
  "description": "Tip for the Beacon Castle world pack",
  "requested_at_unix": 1719900400,
  "signature": "AAAA...base64=="
}
```

### Signature

Session key signs:
```
proof = { "action", "amount_msat", "counterparty_identity", "description", "requested_at_unix" }
```

### Threat model

| Attack | Mitigation |
|--------|-----------|
| Forge a payment request | Session key required; Keep enforces Treasury capability grant |
| Request unlimited payments | Sanctuary policy can impose per-transaction and daily limits; the Keep enforces them regardless of what the game sends |
| Drain funds via a malicious game | The Keep requires explicit Treasury capability in the session grant; Sanctuary can cap amounts; Bitcoin keys are completely separate from Kin identity keys |
| Replay a payment request | `requested_at_unix` freshness window + the Keep tracks and deduplicates by `description` + counterparty + amount within a short window |

### Cross-game translation

| Game | Native concept |
|------|---------------|
| Kingdom | Tipping a merchant, buying from Faire, patronage payment |
| Kart | Tournament entry fee or prize payout |
| Forge | Purchasing a creator's world pack, tip to builder |
| Roads | Paying for cargo, toll, or delivery tip |
| Flight | Airline ticket purchase, landing fee, tip to rescue crew |
| Legends | Buying a creator's campaign, tip to quest author |

---

## 12. `bridge/treasury/receipt`

### Purpose

The Keep returns a signed receipt confirming that a Lightning payment
was initiated, completed, or failed.

### Direction

Keep → game

### Payload schema

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "BridgeTreasuryReceipt",
  "type": "object",
  "required": ["receipt_id", "action", "amount_msat", "counterparty_identity", "status", "settled_at_unix", "issued_at_unix", "keep_signature"],
  "additionalProperties": false,
  "properties": {
    "receipt_id": {
      "type": "string",
      "description": "Keep-assigned UUID for this receipt"
    },
    "action": {
      "type": "string",
      "enum": ["send", "receive"]
    },
    "amount_msat": {
      "type": "integer"
    },
    "counterparty_identity": {
      "type": "string"
    },
    "description": {
      "type": "string"
    },
    "status": {
      "type": "string",
      "enum": ["initiated", "settled", "failed", "timeout"],
      "description": "initiated = invoice generated, awaiting payment; settled = payment confirmed; failed = payment could not complete; timeout = expired without settlement"
    },
    "bolt11_invoice": {
      "type": "string",
      "description": "The BOLT11 invoice used or generated; present when status is 'initiated'"
    },
    "preimage_hash": {
      "type": "string",
      "description": "SHA-256 of the payment preimage; proof of payment once settled"
    },
    "settled_at_unix": {
      "type": "integer",
      "description": "When payment was confirmed; 0 if not yet settled"
    },
    "issued_at_unix": {
      "type": "integer"
    },
    "keep_signature": {
      "type": "string"
    }
  }
}
```

### Example

```json
{
  "receipt_id": "b8f3a2c1-d4e5-6789-0abc-def123456789",
  "action": "send",
  "amount_msat": 5000000,
  "counterparty_identity": "scarlett@macksie.com",
  "description": "Tip for the Beacon Castle world pack",
  "status": "settled",
  "preimage_hash": "sha256:8d2e3f4a5b6c7d8e9f0a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0c1d",
  "settled_at_unix": 1719900405,
  "issued_at_unix": 1719900401,
  "keep_signature": "AAAA...base64=="
}
```

### Signature

Keep signs all fields except `keep_signature`.

### Threat model

| Attack | Mitigation |
|--------|-----------|
| Forge a receipt to claim payment was made | Keep signature cannot be forged |
| Replay a receipt for a double-spend | `receipt_id` is unique; the game and Keep both track receipt IDs |

### Cross-game translation

| Game | Native concept |
|------|---------------|
| Kingdom | Merchant transaction confirmation in the Faire UI |
| Kart | Prize pool settlement notification |
| Forge | Creator payout confirmation |
| Roads | Delivery payment confirmation |
| Flight | Ticket purchase confirmation |
| Legends | Campaign purchase confirmation |

---

## 13. `bridge/sanctuary/policy`

### Purpose

The Keep returns the Sanctuary restrictions that apply to this
identity. The game must enforce these rules. No reason is ever
disclosed — the game sees only the decisions, never whether the
account is a protected child, under guardian control, or voluntarily
restricted. This is the killer demo's safety infrastructure.

### Direction

Keep → game (typically sent proactively after session grant, or on
request)

### Payload schema

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "BridgeSanctuaryPolicy",
  "type": "object",
  "required": ["identity", "policy_version", "rules", "issued_at_unix", "keep_signature"],
  "additionalProperties": false,
  "properties": {
    "identity": {
      "type": "string"
    },
    "policy_version": {
      "type": "integer",
      "description": "Incremented whenever the policy changes; games should cache by version"
    },
    "rules": {
      "type": "object",
      "required": ["public_voice", "friend_voice", "direct_messages", "payments", "public_servers", "user_generated_scripts"],
      "additionalProperties": false,
      "properties": {
        "public_voice": {
          "type": "string",
          "enum": ["allowed", "denied"],
          "description": "Whether the player may use voice chat with strangers"
        },
        "friend_voice": {
          "type": "string",
          "enum": ["allowed", "denied"],
          "description": "Voice chat with approved friends"
        },
        "direct_messages": {
          "type": "string",
          "enum": ["allowed", "approved_contacts_only", "denied"],
          "description": "Who may send text messages"
        },
        "payments": {
          "type": "string",
          "enum": ["allowed", "guardian_approval", "denied"],
          "description": "Whether Lightning payments require guardian approval"
        },
        "public_servers": {
          "type": "string",
          "enum": ["allowed", "curated_list_only", "denied"],
          "description": "Whether the player can join arbitrary public servers"
        },
        "user_generated_scripts": {
          "type": "string",
          "enum": ["allowed", "denied"],
          "description": "Whether user-created scripts/mods may run"
        }
      }
    },
    "max_daily_payment_msat": {
      "type": "integer",
      "description": "Optional; if present, total outgoing payments per day may not exceed this"
    },
    "max_transaction_msat": {
      "type": "integer",
      "description": "Optional; per-transaction cap"
    },
    "allowed_server_ids": {
      "type": "array",
      "items": { "type": "string" },
      "description": "When public_servers is 'curated_list_only', this is the list of permitted server IDs"
    },
    "issued_at_unix": {
      "type": "integer"
    },
    "keep_signature": {
      "type": "string"
    }
  }
}
```

### Example

```json
{
  "identity": "scarlett@macksie.com",
  "policy_version": 3,
  "rules": {
    "public_voice": "denied",
    "friend_voice": "allowed",
    "direct_messages": "approved_contacts_only",
    "payments": "guardian_approval",
    "public_servers": "curated_list_only",
    "user_generated_scripts": "denied"
  },
  "max_daily_payment_msat": 10000000,
  "max_transaction_msat": 1000000,
  "allowed_server_ids": ["crown-kingdom-official", "beacon-woods-community"],
  "issued_at_unix": 1719900005,
  "keep_signature": "AAAA...base64=="
}
```

### Signature

Keep signs all fields except `keep_signature`.

### Threat model

| Attack | Mitigation |
|--------|-----------|
| Game ignores Sanctuary policy | The Keep independently enforces policy on every subsequent request (e.g., rejects a Treasury request that exceeds limits). The game is the first line of enforcement, not the only one. |
| Forge a relaxed policy | Keep signature cannot be forged |
| Infer protected-child status from policy values | Policy values are coarse ("allowed"/"denied") and apply equally to voluntarily restricted adults; no protected status is ever transmitted |
| Replay an old, more permissive policy | `policy_version` is monotonically increasing; the Keep rejects stale versions |

### Cross-game translation

| Game | Native concept |
|------|---------------|
| Kingdom | Server filter, voice chat gating, NPC interaction limits |
| Kart | Server filter, matchmaking restrictions, chat gating |
| Forge | Script execution gating, world sharing restrictions |
| Roads | Server filter, convoy chat gating |
| Flight | Airspace restrictions, multiplayer server filter |
| Legends | Content filter, mod execution gating, co-op party restrictions |

---

## 14. `bridge/sentinel/report`

### Purpose

A game files an abuse or trust report on behalf of the player —
reporting another identity, a server, or a piece of content.

### Direction

game → Keep

### Payload schema

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "BridgeSentinelReport",
  "type": "object",
  "required": ["target_type", "target_id", "reason_category", "reported_at_unix", "signature"],
  "additionalProperties": false,
  "properties": {
    "target_type": {
      "type": "string",
      "enum": ["identity", "server", "content"],
      "description": "What is being reported"
    },
    "target_id": {
      "type": "string",
      "description": "Identity string, server_id, or content hash depending on target_type"
    },
    "reason_category": {
      "type": "string",
      "enum": ["harassment", "spam", "inappropriate_content", "exploit", "impersonation", "other"],
      "description": "Structured category; free-text detail goes in description"
    },
    "description": {
      "type": "string",
      "maxLength": 2048,
      "description": "Free-text details"
    },
    "evidence_event_ids": {
      "type": "array",
      "items": { "type": "string" },
      "description": "Optional; Chronicle event_ids that serve as evidence"
    },
    "reported_at_unix": {
      "type": "integer"
    },
    "signature": {
      "type": "string"
    }
  }
}
```

### Example

```json
{
  "target_type": "identity",
  "target_id": "badactor@example.com",
  "reason_category": "harassment",
  "description": "Repeated unwanted direct messages during a Kingdom Kart race lobby.",
  "evidence_event_ids": ["c9f1e2d3-b4a5-6789-0cde-f1a2b3c4d5e6"],
  "reported_at_unix": 1719900500,
  "signature": "AAAA...base64=="
}
```

### Signature

Session key signs:
```
proof = { "target_type", "target_id", "reason_category", "reported_at_unix" }
```

### Threat model

| Attack | Mitigation |
|--------|-----------|
| Spam false reports to harass another user | Rate limiting per session; repeated false reports from one identity can trigger review of the reporter |
| Report an identity that doesn't exist | The Keep validates target_id format; non-existent identities are accepted (the report is still stored for future matching) |
| Include malicious content in the description | Description is length-capped and treated as opaque text; it is never rendered as HTML or executed |

### Cross-game translation

| Game | Native concept |
|------|---------------|
| Kingdom | Report a player from the in-world social menu |
| Kart | Report a racer from the post-race results screen |
| Forge | Report a world or creator from the world browser |
| Roads | Report a driver from the convoy/delivery UI |
| Flight | Report a pilot or ATC operator |
| Legends | Report a player from the co-op party screen |

---

## 15. `bridge/beacon/list`

### Purpose

A game requests the list of discoverable servers relevant to this
game and the player's Sanctuary policy (if the policy restricts
servers, the Keep filters before returning).

### Direction

game → Keep

### Payload schema

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "BridgeBeaconList",
  "type": "object",
  "required": [],
  "additionalProperties": false,
  "properties": {
    "game": {
      "type": "string",
      "description": "Optional; filter to servers for a specific game. If omitted, returns servers for the session's game."
    },
    "region": {
      "type": "string",
      "description": "Optional; filter by geographic region or network proximity"
    },
    "limit": {
      "type": "integer",
      "minimum": 1,
      "maximum": 50,
      "default": 20
    },
    "cursor": {
      "type": "string",
      "description": "Opaque pagination cursor"
    }
  }
}
```

### Example

```json
{
  "limit": 10
}
```

### Example — Keep response (sent as `bridge/beacon/list` with Keep signature)

```json
{
  "servers": [
    {
      "server_id": "crown-kingdom-official",
      "name": "Crown Kingdom",
      "game": "kingdom",
      "operator_identity": "admin@crown-kingdom.com",
      "address": "kingdom.crown-kingdom.com",
      "port": 7331,
      "player_count": 47,
      "max_players": 100,
      "tags": ["official", "pve", "family-friendly"],
      "beacon_signature": "AAAA...base64=="
    },
    {
      "server_id": "beacon-woods-community",
      "name": "Beacon Woods",
      "game": "kingdom",
      "operator_identity": "keeper@beacon-woods.com",
      "address": "play.beacon-woods.com",
      "port": 7331,
      "player_count": 12,
      "max_players": 32,
      "tags": ["community", "creative", "small"],
      "beacon_signature": "AAAA...base64=="
    }
  ],
  "next_cursor": "cursor-abc123",
  "issued_at_unix": 1719900600,
  "keep_signature": "AAAA...base64=="
}
```

### Signature

Request: session key signs the request.
Response: Keep signs the server list. Each server entry also carries
its own `beacon_signature` from the server operator's key, which the
Keep verified when the server registered.

### Threat model

| Attack | Mitigation |
|--------|-----------|
| Register a malicious server in Beacon | Server operator must prove control of the domain; Beacon verifies the operator's identity and the server's `beacon_signature` |
| Inject fake server entries | Only the Keep can add entries to the signed response; individual entries carry operator signatures |
| Bypass Sanctuary server restrictions | The Keep applies Sanctuary policy server-side before returning the list; a curated-list-only account never sees unauthorized servers |

### Cross-game translation

| Game | Native concept |
|------|---------------|
| Kingdom | World server browser in the Plaza |
| Kart | Race server / lobby list |
| Forge | World browser / shared server list |
| Roads | Convoy and transport network server list |
| Flight | Multiplayer server list / ATC server list |
| Legends | Co-op server / campaign host list |

---

## Versioning rules

### Bridge version lifecycle

The `bridge_version` field in the common envelope is an integer that
starts at 0 and increments when a breaking change is introduced.

**Forward compatibility (game newer than Keep):**
- If a game sends a message with `bridge_version` higher than the
  Keep supports, the Keep responds with a `bridge/error` envelope
  with error code `unsupported_bridge_version` and lists the versions
  it does support.
- The game must fall back to the highest version the Keep supports
  or display a "please update Macksie" message.

**Backward compatibility (Keep newer than game):**
- The Keep accepts messages at any `bridge_version` it has not yet
  removed. The Keep's response uses the same `bridge_version` the
  game sent.
- Deprecated versions are announced at least one major game release
  cycle before removal.

**Non-breaking changes do not bump `bridge_version`:**
- Adding optional fields to an existing payload (with sane defaults)
- Adding new `type` discriminators (a game that doesn't know about a
  new type simply never sends it)
- Expanding an enum (if the old enum value still means the same thing)

**Breaking changes that require a version bump:**
- Removing or renaming a required field
- Changing the type of a field
- Changing the signature proof struct (the bytes that are signed)
- Changing the semantics of an existing field

**Version negotiation:**
- The session grant (`bridge/session/grant`) includes the Keep's
  maximum supported `bridge_version` in the envelope. The game uses
  that version (or its own, whichever is lower) for the rest of the
  session.

---

## Error envelope

All errors from the Keep are returned inside the standard Bridge
envelope with `type: "bridge/error"`.

### Payload schema

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "BridgeError",
  "type": "object",
  "required": ["error_code", "message", "request_type", "issued_at_unix", "keep_signature"],
  "additionalProperties": false,
  "properties": {
    "error_code": {
      "type": "string",
      "enum": [
        "invalid_envelope",
        "invalid_signature",
        "session_expired",
        "session_not_found",
        "capability_denied",
        "identity_mismatch",
        "freshness_rejected",
        "unsupported_bridge_version",
        "rate_limited",
        "payload_too_large",
        "content_hash_mismatch",
        "vault_full",
        "sanctuary_denied",
        "internal_error"
      ],
      "description": "Machine-readable error code"
    },
    "message": {
      "type": "string",
      "maxLength": 512,
      "description": "Human-readable description; not for display to end users in production (for dev/debug only)"
    },
    "request_type": {
      "type": "string",
      "description": "The type field of the request that caused this error"
    },
    "request_id": {
      "type": "string",
      "description": "Optional; echo of a request_id if the game included one in the envelope"
    },
    "supported_bridge_versions": {
      "type": "array",
      "items": { "type": "integer" },
      "description": "Only present when error_code is 'unsupported_bridge_version'"
    },
    "retry_after_seconds": {
      "type": "integer",
      "description": "Only present when error_code is 'rate_limited'"
    },
    "issued_at_unix": {
      "type": "integer"
    },
    "keep_signature": {
      "type": "string"
    }
  }
}
```

### Example

```json
{
  "bridge_version": 0,
  "type": "bridge/error",
  "session_id": "f47ac10b-58cc-4372-a567-0e02b2c3d479",
  "game": "kingdom",
  "issued_at_unix": 1719900700,
  "payload": {
    "error_code": "capability_denied",
    "message": "Session does not have 'treasury.request' capability",
    "request_type": "bridge/treasury/request",
    "issued_at_unix": 1719900700,
    "keep_signature": "AAAA...base64=="
  }
}
```

---

## Discovery flow

### How a game finds the Keep

The game does not hard-code any address. Discovery follows this
priority order:

**1. Environment variable (explicit override)**

```
MACKSIE_BRIDGE_SOCKET=/run/user/1000/macksie/bridge.sock
```

If this is set, the game connects to the given Unix domain socket
path. This is the preferred transport on Linux.

**2. Default socket path**

```
$XDG_RUNTIME_DIR/macksie/bridge.sock
```

If the environment variable is not set, the game checks the default
path derived from `XDG_RUNTIME_DIR`. On Linux, this is typically
`/run/user/<uid>/macksie/bridge.sock`.

**3. Loopback TCP fallback**

If no Unix socket is found, the game falls back to TCP on the
loopback interface:

```
127.0.0.1:7330
```

Port 7330 is the Bridge's dedicated loopback port, separate from the
Keep's local API (7331) and LAN API (7332). The Bridge port is only
bound to `127.0.0.1` — it is never exposed on the network.

**4. Discovery failure**

If none of the above succeed, the game displays:

> "Macksie Keep not found. Please start Macksie before launching a game."

The game does not attempt to start the Keep.

### Connection lifecycle

1. **Connect** — game opens the socket or TCP connection.
2. **Hello** — game sends `bridge/session/request` as the first
   message.
3. **Grant** — Keep responds with `bridge/session/grant` (or
   `bridge/error`).
4. **Session active** — game may now send any message permitted by
   the grant's `granted_capabilities`.
5. **Policy push** — Keep may proactively send
   `bridge/sanctuary/policy` at any time during the session.
6. **Disconnect** — when the game process exits or the TCP
   connection drops, the Keep invalidates the session immediately.
   No explicit disconnect message is needed.

### Why Unix socket is preferred

- The Unix socket inherits the OS user identity — the Keep can verify
  that the connecting process runs as the same user without any
  additional authentication round-trip.
- TCP on 127.0.0.1 is accessible to any process on the machine, so the
  Keep still requires full signature verification over TCP.
- The Unix socket path is per-user (`XDG_RUNTIME_DIR`), so two users
  on the same machine never collide.

---

## Killer demo traceability

The three Bridge-relevant beats from `docs/THE_KILLER_DEMO.md` and
the messages that carry them:

| Beat | Description | Bridge messages |
|------|------------|-----------------|
| Beat 2 | Click Kingdom — identity login | `bridge/session/request` → `bridge/session/grant` → `bridge/portrait/read` → `bridge/portrait/record` → `bridge/sanctuary/policy` |
| Beat 8 | Open a book — it's Chronicle | `bridge/chronicle/read` (display), `bridge/chronicle/publish` (new events) |
| Beat 12 | Add a friend — Macksie friend, not a game friend | `bridge/guild/party/temporary` (if forming a party) or the underlying Kin relationship proposal/response (carried via the Keep's Kin API, surfaced through `bridge/guild/read`) |

All three beats are fully expressible in the schemas above with no
game-specific fields.

---

## Cross-game translation matrix

A condensed view of how each Bridge message maps to native concepts
across all six games.

| Message type | Kingdom | Kart | Forge | Roads | Flight | Legends |
|---|---|---|---|---|---|---|
| `session/request` | Server login | Lobby auth | Editor login | Driver sign-in | Pilot check-in | Campaign load |
| `session/grant` | Login token | Race creds | Editor session | Driver creds | Pilot cert | Campaign session |
| `portrait/read` | Nameplate fetch | Racer profile | Builder ID | Driver card | Pilot dossier | Hero name |
| `portrait/record` | Avatar render | Lobby card | World attribution | Garage UI | Briefing room | Character select |
| `guild/read` | Castle list | Racing teams | Workshop communities | Transport companies | Airlines/flying clubs | Faction memberships |
| `guild/party/temporary` | Veloren party | Race lobby | Shared-build session | Convoy | Formation flight | Co-op party |
| `chronicle/publish` | Quest/boss event | Race result | Build milestone | Delivery record | Flight route | Quest/achievement |
| `chronicle/read` | Trophy shelf | Race history | Build log | Delivery logbook | Pilot logbook | Quest journal |
| `vault/save` | World save | Vehicle setup | World blueprint | Route save | Flight plan save | Campaign save |
| `vault/load` | Load save | Load setup | Load blueprint | Resume route | Load flight plan | Load campaign |
| `treasury/request` | Faire payment | Entry fee | World pack purchase | Cargo payment | Ticket purchase | Campaign purchase |
| `treasury/receipt` | Transaction confirm | Prize confirm | Payout confirm | Delivery pay confirm | Ticket confirm | Purchase confirm |
| `sanctuary/policy` | Server/chat filter | Matchmaking/chat filter | Script filter | Convoy/chat filter | Airspace/server filter | Content/mod filter |
| `sentinel/report` | Player report | Racer report | World/creator report | Driver report | Pilot report | Player report |
| `beacon/list` | World server browser | Race server list | World browser | Convoy server list | Multiplayer/ATC list | Co-op host list |

---

*End of SCHEMAS.md — Bridge version 0*
