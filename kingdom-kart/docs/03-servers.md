# Doctrine 3 — Servers belong to their operators

A Keeper can run a Kingdom server from a home computer, a dedicated
box, a rented cloud, a school network, or an official Macksie-managed
server. Each server has its own Kin identity.

## Server identity

A Kingdom server is a Kin-registered entity. Its identity record
lives on the operator's Keep and is discoverable through the
Directory:

```json
{
  "v": 1,
  "type": "kk/server",
  "handle": "kk-plaza.macksie.com",
  "operator": "maxwell@macksie.com",
  "key": "ed25519:base64-public-key",
  "key_epoch": 1,
  "registered_at": 1754000000,
  "sig": "base64-ed25519"
}
```

The operator signs this record with their identity key. The server
holds a delegated signing key (registered in the record's `key`
field) for day-to-day operations. Key rotation follows standard Kin
key-epoch rules.

## Server description

Operators publish a machine-readable description:

```json
{
  "v": 1,
  "type": "kk/server-description",
  "handle": "kk-plaza.macksie.com",
  "display_name": "Crown City Plaza",
  "mode": "connected",
  "districts": ["plaza"],
  "city": "crown-city",
  "region": "us-east",
  "capacity": 50,
  "content_policy": {
    "custom_tracks": true,
    "lightning_enabled": true,
    "voice_enabled": false,
    "min_account_age_days": null,
    "accepted_cities": ["crown-city", "ironhold", "beacon-bay"]
  },
  "description": "The social heart of Crown City. Open to all Macksie identities.",
  "updated_at": 1754092800,
  "sig": "base64-ed25519"
}
```

Clients read this description before connecting. It is advisory —
the server enforces its own rules regardless of what the description
claims — but a misleading description is a moderation issue
(addressable through Court).

## Three operating modes

### Private Kingdom

- Accepts connections only from identities the operator explicitly
  approves.
- Does not appear in public Directory listings or Beacon discovery.
- All content is operator-controlled. Foreign objects (vehicles,
  clothing) may be blocked entirely.
- Use cases: family server, private racing league, school project.

### Connected Kingdom

- Accepts connections from any valid Macksie identity.
- Appears in Directory listings for identities that have a trust
  path to the operator.
- Accepts handoffs from servers in its `accepted_cities` list.
- Foreign objects are accepted if their license is recognized and
  the creator is not blocked.
- Use case: the default mode for most community servers.

### Open Kingdom

- Accepts connections from any valid Macksie identity.
- Appears in all public Directory listings.
- Accepts handoffs from any server with a valid Kin identity.
- Foreign objects are accepted unless the creator is on the
  operator's block list.
- Subject to operator moderation but no entry restrictions.
- Use case: public community hubs, official Macksie servers.

An operator may change modes at any time. Existing sessions are not
dropped on downgrade, but new connections follow the new policy.

## Operator obligations

1. **Sign everything.** Race results, ownership events, handoff
   records, and Chronicle entries are signed with the server's
   delegated key. Unsigned records are not valid.
2. **Honest state.** The server's description must not claim
   capabilities it does not enforce. A server that claims
   `voice_enabled: false` must drop voice packets.
3. **Respect ownership.** A vehicle signed to `maxwell@macksie.com`
   with a valid license cannot be deleted, confiscated, or modified
   by the server. The server may refuse to simulate it (e.g., banned
   content), but it cannot alter the ownership record.
4. **Handoff or explain.** When rejecting a handoff, the server
   returns a reason code (`capacity-full`, `not-accepted`,
   `content-rejected`, `server-closing`). The origin server relays
   this to the player.
5. **Chronicle retention.** Signed replay logs and race results must
   be retained for the operator's declared retention period (minimum
   30 days for Connected and Open servers).

## Operator rights

- Choose who enters (within the mode's rules).
- Choose which content is permitted.
- Choose which other servers' handoffs to accept.
- Moderate behavior on their server (mute, kick, ban).
- Set their own Lightning policies (enable/disable, fee schedules).
- Shut down at any time without notice.

## Trust and reputation

Servers accumulate reputation through Chronicle records:

- Signed race results that withstand dispute.
- Uptime as reported by connecting clients.
- Absence of Court judgments against the operator.

Reputation is public. Clients may filter server lists by reputation.
This is a community signal, not a central authority ranking.

## Server lifecycle

1. **Registration.** The operator creates a `kk/server` record on
   their Keep and signs it. The record is published to the
   Directory for discoverability.
2. **Launch.** The Kingdom server process starts, loads its
   delegated signing key, and begins accepting connections.
3. **Description update.** The operator publishes or updates the
   `kk/server-description`. Clients and discovery services read it.
4. **Operation.** The server runs, signs events, records in
   Chronicle, processes handoffs.
5. **Shutdown.** The operator stops the process. Active sessions
   are dropped. The server description may be updated to show
   "offline" or removed entirely. The Directory record remains
   (marked inactive) for historical reference.
6. **Key rotation.** The operator generates a new delegated key,
   increments the key epoch, and publishes an updated server record.
   Existing sessions continue under the old key until they expire;
   new sessions use the new key.

## Server identity vs. operator identity

The server has its own Kin identity (`kk-plaza.macksie.com`). The
operator has their personal identity (`maxwell@macksie.com`). These
are separate:

- The operator signs the server record to delegate authority.
- The server signs game events with its own key.
- If the operator's personal identity is compromised, the server
  key can be revoked and rotated without losing the server's
  identity history.
- If the server key is compromised, the operator revokes it and
  issues a new one. Past signed records remain valid (they were
  signed before compromise).

## Open questions

- Whether an operator can run multiple server identities from one
  Keep, or whether each server requires a separate Kin identity.
- Whether Open Kingdom servers should be required to participate in
  cross-server moderation (i.e., honor bans issued by other servers).
- Whether server descriptions should be signed by the operator's
  personal key (proving the operator vouches for the description)
  in addition to the server's delegated key.
