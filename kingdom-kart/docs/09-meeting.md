# Doctrine 9 — Meeting people safely

The open world is a social space. Meeting strangers is the point.
Doing it safely is the constraint.

## Public information on first encounter

When two players are near each other in-world, each client
receives:

- **Display name.** The name the player chose for their Portrait.
- **Avatar.** The player's public avatar image.
- **Vehicle.** The vehicle they are currently driving (public
  object record — name, creator, type).
- **Server-local reputation.** A score or badge set by the current
  district server based on behavior on that server only.
- **Public Guild affiliations.** Guilds the player chose to display
  on their Portrait.
- **Badges.** Public achievement badges (race wins, creator awards,
  community recognition).
- **Mutual friends.** Count only — "3 mutual friends." Names are
  not revealed until the player opens the Portrait.

That is the complete list. Nothing else is sent on first encounter.

## Information the server must never reveal

- **Home server location.** The player's home Keep address, IP,
  or network topology.
- **Private contacts.** Friends list, message history, relationship
  details.
- **Legal name.** Real-world identity of any kind.
- **Child status.** Whether the player has protected-child status
  or any age-related restriction.
- **Exact IP.** The player's network address.
- **Wallet balance.** Lightning channel state or transaction history.
- **Personal files.** Vault contents, Manor details (unless the
  player explicitly invites), private Portrait entries.
- **Cross-server identity linkage.** The server knows the player's
  Kin handle but does not reveal which other servers the player has
  visited.

## Social actions

### Wave
A quick emote. No state change. The other player sees a wave
animation. No notification if the player is offline.

### Follow
Begin trailing another player's vehicle. The followed player is
notified: "Someone is following you." They can see who in the
minimap. They can break the follow by driving into a private area
or using the block action.

### Race
Challenge a nearby player to a race. Sends a Herald invitation.
The recipient accepts or declines. If accepted, both players are
teleported to the nearest available track (or a track they choose).

### Friend
Send a signed friendship request through Kin. The recipient's Keep
processes it. If accepted, both identities add each other to their
relationship graph. Friends see each other's extended Portrait and
can visit each other's Manors (if permitted).

### Guild
Invite to a Guild. Requires the inviter to be a Guild member with
invite permissions. The recipient accepts or declines. Guild
membership is visible on Portrait if the member chooses to display it.

### Portrait
Open the other player's public Portrait. Shows: full display name,
avatar gallery, public achievements, public vehicle collection,
Guild list, mutual friends (names now visible), server reputation
history, creator credits (if the player is a builder/musician).

### Block
Immediately stop receiving the other player's messages, proximity
events, and visual presence. The blocked player becomes invisible
to the blocker and vice versa. The block is recorded on the
blocker's Keep and propagates to all servers the blocker visits.
The blocked player is not notified.

### Mute
Stop receiving voice from the other player. Does not affect other
interactions. Can be per-player or per-channel (proximity, Guild,
friends).

### Report
Flag the other player for moderator review. The report is sent to
the current district server's moderation queue (through Court). It
includes: the reporter's identity, the reported player's identity,
the server context, a description, and any attached evidence
(Chronicle replay of the incident). Reports are signed and
immutable.

## Protected-child encounter rules

When a player with protected-child status encounters others:

- **The child's restrictions apply silently.** The child's Keep
  filters what the child can do (no voice with strangers, limited
  follow range, no unsupervised Manor visits). The other player
  does not see why these restrictions exist.
- **The child's public info is the same shape.** Display name,
  avatar, vehicle, badges. No child label. No age indicator.
- **Strangers cannot initiate certain actions toward any player.**
  The server enforces that some actions (e.g., Manor invitations
  from non-friends) require mutual friendship. This applies to
  everyone, not just children, so the restriction is not a signal.
- **If an adult tries to circumvent restrictions** (e.g., asking
  the child to share their Keep address), the child's Keep detects
  the pattern and can alert the parent through Sanctuary.

## Reputation visibility

Server-local reputation is visible on first encounter. It is:

- Scoped to the current server.
- Based on observable behavior (race results, reports, Court
  judgments on that server).
- Not aggregated across servers (to prevent cross-server reputation
  attacks).
- Not a global score. There is no "Kingdom Kart social credit."

## Encounter distance and visibility

Players become visible to each other when within the server's
"encounter radius" (typically 150 m, matching the Near interest
zone from doctrine 12). Before that distance:

- Players are rendered as distant vehicles (no name tag, no avatar).
- No social actions are available.
- No public information is transmitted.

The encounter is progressive:

1. **150 m:** Vehicle appears with a name tag and avatar.
2. **50 m:** Full public info available (badges, Guild, reputation).
3. **10 m:** Social action menu becomes available (wave, follow,
   race, friend, block, mute, report).
4. **0 m (collision range):** Physical interaction only.

A player can set their "approachability" in Manor settings:

- **Open.** All social actions available at 10 m.
- **Selective.** Only wave and race challenges at 10 m. Friend
  requests require opening the Portrait first.
- **Closed.** Only wave at 10 m. All other actions require the
  other player to open the Portrait and send a request through
  Herald (asynchronous, not in-world).

## Blocking propagation

When Player A blocks Player B:

- The block is recorded on A's Keep as a Kin relationship event.
- On A's current server, B becomes invisible (not rendered, no
  messages, no voice).
- When A travels to another server, the block propagates with A's
  session token (the server queries A's Keep for block lists).
- B is not notified of the block. B may notice that A is no longer
  visible but cannot distinguish a block from A logging off.
- B cannot initiate any social action toward A (friend request,
  race challenge, message) — these are filtered by A's Keep before
  reaching B's server.

## Open questions

- Whether mutual-friend counts should be available on first
  encounter, or only after opening the Portrait.
- Whether the follow action should require consent (opt-in) or be
  opt-out (anyone can follow, you can block).
- Whether approachability settings should be per-server or global
  (same setting across all servers the player visits).
- Whether the block list should be stored encrypted on the Keep
  (so even a compromised Keep replica cannot reveal whom the player
  has blocked).
