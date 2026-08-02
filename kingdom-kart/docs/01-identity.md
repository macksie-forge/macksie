# Doctrine 1 — Your Macksie identity is your game identity

No separate account. Kin issues the game a limited, revocable
capability token. The game never receives the master private key.

## Capability token

The game client requests a scoped token from the local Macksie Core
(the Keep) via the Unix socket or local HTTP. The token is a signed
JSON object:

```json
{
  "v": 1,
  "type": "kingdom-kart/session",
  "subject": "maxwell@macksie.com",
  "device": "megadesk-a3f8",
  "scopes": [
    "identity:read-public",
    "inventory:read",
    "inventory:present",
    "relationships:read-friends",
    "guild:read-membership",
    "portrait:read-public"
  ],
  "audience": "kk-server://crown-city-plaza.macksie.com",
  "issued_at": 1754092800,
  "expires_at": 1754179200,
  "nonce": "8f3a2c...",
  "sig": "base64-ed25519-over-canonical-json"
}
```

### Field rules

| Field | Rule |
|-------|------|
| `subject` | The player's Kin identity handle. Opaque to the game server beyond display and lookup. |
| `scopes` | Enumerated, never a wildcard. The server cannot escalate. |
| `audience` | Binds the token to one server. A token for Crown City Plaza cannot be replayed against Ironhold. |
| `expires_at` | Hard ceiling. Default 24 h, configurable down to 1 h. |
| `nonce` | 128-bit random. The server records nonces to reject replays within the validity window. |
| `sig` | Ed25519 over the canonical (RFC 8785) JSON of every other field. |

## What the game can see

- Display name, avatar hash, public badges.
- Inventory list (object IDs + metadata, not private keys).
- Public relationship list (friends who opted in to visibility).
- Guild memberships the player chose to expose.
- Public Portrait entries marked game-visible.

## What the game cannot see

- The identity master private key.
- Private messages, contacts, files, or Vault contents.
- Wallet balance or Lightning channel state.
- Home server IP or network topology.
- Protected-child status (see below).
- Any Kin event not scoped to the game.

## Token lifecycle

1. **Issuance.** Player launches Kingdom Kart → client calls Keep →
   Keep presents a consent screen listing scopes and audience →
   player approves → signed token returned.
2. **Refresh.** Five minutes before expiry, the client requests a
   new token. The Keep may issue silently if the session is still
   active and the audience has not changed; otherwise it re-prompts.
3. **Revocation.** The player (or a parent, via Sanctuary) revokes
   the token through Manor. The Keep publishes a revocation event
   on the Kin timeline. The server checks revocation on every
   authenticated request, not just at login.
4. **Server-side invalidation.** A server operator may drop a
   session at any time. This does not revoke the token globally —
   only ends that player's presence on that server.

## Protected-child status

A child's Keep enforces additional scopes silently:

- The token's `scopes` array is the same shape as any other player's.
- The Keep strips or narrows scopes internally before signing
  (e.g., `voice:proximity` is omitted, `relationships:read-friends`
  becomes `relationships:read-approved-friends`).
- The server receives a valid token with fewer capabilities. It
  observes that certain actions are unavailable but does not
  receive a field that says "this player is a child."
- If the server asks the Keep "is this player a child?" the Keep
  returns `authorization:restricted` without a reason code.

## Threat model

### Token theft

**Threat:** An attacker intercepts the token (MITM, memory scrape,
logfile leak).

**Mitigation:** Tokens are audience-bound and time-limited. The
attacker can only impersonate the player on the specific server for
the remaining validity window. Revocation ends the window early.
The Keep never writes tokens to disk; they live in process memory.
Transport between Keep and client is the local Unix socket
(`SO_PEERCRED`-verified), not HTTP.

### Server spoofing

**Threat:** A rogue server accepts tokens and impersonates a
legitimate district.

**Mitigation:** The `audience` field is signed. The client verifies
the server's Kin identity (its public key is in the player's known-
servers list or verified through the Directory) before sending the
token. The server must prove possession of the private key matching
its Kin identity record.

### Replay

**Threat:** A captured token is submitted again after the session
ends.

**Mitigation:** The server records the `nonce` for the token's
validity window and rejects duplicates. After `expires_at`, the
nonce can be discarded. Tokens are single-audience, so a replay
against a different server fails the audience check regardless.

## Session continuity across servers

A player may hold valid tokens for multiple servers simultaneously:

- A token for Crown City Plaza and a token for Ironhold Grand
  Circuit can coexist. The Keep tracks active sessions.
- When the player travels between cities (doctrine 13), the origin
  token remains valid until expiry. The destination receives a new
  token or reuses an existing one.
- If the player's Keep goes offline, all active tokens remain valid
  until their individual `expires_at` timestamps. No new tokens can
  be issued, and revocation cannot propagate until the Keep returns.

## Token consent and transparency

The Keep never issues a token silently. The player always sees:

- Which server is requesting access.
- Which scopes are being granted.
- How long the token is valid.
- An option to deny without penalty.

On first connection to a new server, consent is always explicit.
On reconnection to a previously approved server with the same
scopes, the Keep may remember the approval for the session duration
(configurable: per-launch, per-day, or always-ask).

## Open questions

- Whether the Keep should support a "long-lived game session" mode
  (>24 h) for always-on family servers, or whether the 24 h ceiling
  is absolute.
- Whether token refresh should be automatic when the game is
  foregrounded, or always require explicit consent.
- Whether a server should be able to request scope escalation mid-
  session (e.g., "this race requires voice permission") or whether
  the player must re-authenticate with a new token.
