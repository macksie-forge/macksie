# Doctrine 8 — The eighteen Macksie Wards become the game's system architecture

Kingdom Kart does not reinvent Macksie. It maps every game system
onto an existing Ward. The Wards are not game features — they are
the infrastructure the game runs on.

## The eighteen Wards in-game

**Manor.** The player's home and garage. Personal property, vehicle
collection, trophy room, workshop, and front door to the city. Runs
on the player's own Keep or a designated server. Addressable as
`handle@macksie.com/manor`.

**Plaza.** The social hub. Open public spaces, fountains, cafes,
gathering points. Where players cruise, meet, and form convoys.
Plaza District is the default spawn point for new sessions.

**Herald.** Announcements, messaging, and event coordination.
Convoy alerts, race invitations, friend requests, server
announcements, district news. The communication backbone inside
and between districts.

**Portrait.** The player's public profile. Avatar, display name,
badges, reputation, public achievements, owned vehicles (if the
player chooses to show them), Guild affiliations. What other players
see on first encounter.

**Court.** Dispute resolution. Race result challenges, ownership
disputes, moderation appeals, Guild governance votes. Signed
proposals, votes, and judgments. A Court ruling on one server is
recorded in Chronicle and visible to all servers.

**Vault.** Local asset storage. The player's downloaded track
packages, vehicle manifests, clothing textures. Vault keeps the
client's local cache honest — every file verified against its
signed hash.

**Sanctuary.** Family controls and safety. Spending limits, voice
restrictions, content filters, time limits, friend approval. Operates
silently through the player's Keep. The game server sees the
effects, not the rules.

**Beacon.** Discovery. Finding servers, districts, tracks, players,
Guilds, events. LAN and mesh discovery when the wider internet is
unavailable. The "where can I go?" system.

**Harp.** Music. Streaming audio for city radio stations, district
playlists, live concerts, creator attribution, streaming-sats
payouts. Every district can have its own station.

**Ivy.** Short clips and replays. Race highlights, trick-shot
compilations, convoy footage. Plays on screens in Ivy Boulevard and
other public spaces. Creator-attributed and tippable.

**Treasury.** Lightning payments. All in-game transactions: tips,
purchases, entry fees, prize payouts, revenue splits, Guild
sponsorship. Non-custodial. Family controls enforced here.

**Patronage.** Recurring creator support. Players subscribe to track
builders, vehicle designers, musicians, and district decorators.
Separate from one-time Faire purchases.

**Faire.** The marketplace. Creator stalls, vehicle skins, clothing,
track packages, decorations, music. Lightning-settled. Reputation-
ranked. No loot boxes.

**Guild.** Clubs and organizations. Racing leagues, builder
collectives, social groups, community servers. Guilds own shared
property (clubhouses, tracks, prize pools). Governance through Court.

**Melee.** Racing and competition. Race matchmaking, tournament
brackets, lap timing, leaderboards, spectator mode. The competitive
engine. Race results are signed and recorded in Chronicle.

**Sentinel.** Anti-cheat and integrity. Server-authoritative
simulation, anomaly detection, replay verification, fraud detection.
The watchdog. See doctrine 11.

**Chronicle.** History and audit log. Signed race results, ownership
transfers, handoff records, Court judgments, achievement records.
The permanent, verifiable timeline of everything that happened.

**Forge.** The builder's workshop. Track editor, vehicle designer,
clothing creator, decoration tools. Version control (git-backed).
Publishing pipeline (sign → license → distribute).

## Phase requirements

| Ward | Phase 1 | Phase 4 | Phase 6 | Phase 8 |
|------|---------|---------|---------|---------|
| Manor | ✓ | ✓ | ✓ | ✓ |
| Plaza | — | — | ✓ | ✓ |
| Herald | — | — | ✓ | ✓ |
| Portrait | ✓ | ✓ | ✓ | ✓ |
| Court | — | — | — | ✓ |
| Vault | ✓ | ✓ | ✓ | ✓ |
| Sanctuary | ✓ | ✓ | ✓ | ✓ |
| Beacon | — | — | ✓ | ✓ |
| Harp | — | — | — | ✓ |
| Ivy | — | — | — | ✓ |
| Treasury | — | — | — | ✓ |
| Patronage | — | — | — | ✓ |
| Faire | — | — | — | ✓ |
| Guild | — | — | ✓ | ✓ |
| Melee | — | ✓ | ✓ | ✓ |
| Sentinel | — | ✓ | ✓ | ✓ |
| Chronicle | ✓ | ✓ | ✓ | ✓ |
| Forge | — | — | ✓ | ✓ |

Phase 1 requires 6 Wards. Phase 8 requires all 18.

## Client vs. server communication

**Client talks to directly (through the player's Keep):**

- Manor (local state, garage, preferences)
- Vault (local asset cache)
- Sanctuary (family controls, permissions)
- Portrait (public profile reads)

**Client talks to through the district server:**

- Plaza (other players' positions, world state)
- Herald (messages routed through the server)
- Melee (race simulation, results)
- Sentinel (anti-cheat validation)
- Chronicle (event recording)

**Server-to-server (the client is not involved):**

- Beacon (discovery records between servers)
- Harp (music stream licensing and attribution)
- Faire (marketplace listings and transactions)
- Guild (membership verification across servers)
- Court (cross-server judgment records)

## Ward implementation status

The Wards exist at three levels of readiness for Kingdom Kart:

**Operational in Macksie Core (can be integrated directly):**
Manor, Plaza, Herald, Portrait, Vault, Beacon, Chronicle, Forge.

**Designed but not yet built in Macksie Core:**
Court, Sanctuary, Harp, Ivy, Treasury, Patronage, Faire, Guild,
Melee, Sentinel.

Kingdom Kart does not wait for every Ward to be fully implemented
in Macksie Core before starting. Early phases use stub
implementations (a local-only Chronicle, a simplified Melee) and
replace them with real Ward integrations as Macksie matures. The
phase table above reflects the target state, not the starting state.

## Open questions

- Whether Forge tools run inside the game client or as a separate
  application that publishes to the game's Vault.
- Whether Harp music streams should be served by the district server
  or directly from the creator's node (P2P audio).
- Whether Sentinel should be a standalone server process or embedded
  in each district server as a library.
