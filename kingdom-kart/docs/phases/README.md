# Build in layers, not all at once

Eight phases. Each phase has a scope, deliverables, an acceptance
test, and dependencies. A phase is not complete until its acceptance
test passes.

## Phase 1 — Identity and inventory

### Scope
A player logs into a locally hosted Kingdom server using their
Macksie identity and sees their Kin-owned objects in the game world.

### Deliverables
- Kin session token issuance for Kingdom Kart (doctrine 1).
- Local server that accepts session tokens and verifies identity.
- Object record format (doctrine 5) — vehicles only, for now.
- Manor garage (doctrine 8): a 3D space showing owned vehicles.
- Basic client that connects to the local server and renders the
  garage.
- Portrait integration: avatar and display name from Kin.

### Acceptance test
"Maxwell logs into a local game server with his Macksie identity
and sees a vehicle owned by his Kin identity."

### Dependencies
- Macksie Core (the Keep) running locally.
- Kin identity and object signing operational.
- A game engine chosen and scaffolded.

---

## Phase 2 — One local world

### Scope
Two devices connect to the same locally hosted server and can move
around the same world.

### Deliverables
- Plaza District (doctrine 2): a single district, locally hosted.
- Server-authoritative movement (doctrine 11): basic physics,
  position sync.
- Interest-zone synchronization (doctrine 12): two players see each
  other.
- Basic driving: steering, throttle, brake, collisions with world
  geometry.
- Session management: two players connected simultaneously.

### Acceptance test
"Two devices enter the same locally hosted Plaza and can drive
around each other."

### Dependencies
- Phase 1 complete.
- Network layer between client and server operational.
- Basic world geometry for one district.

---

## Phase 3 — Social encounters

### Scope
Players can meet, see each other's profiles, and initiate
relationships.

### Deliverables
- First-encounter information (doctrine 9): display name, avatar,
  vehicle, badges, mutual friends count.
- Portrait opening (doctrine 8): view another player's public
  profile.
- Social actions (doctrine 9): wave, follow, friend request.
- Herald integration (doctrine 8): friend request notifications.
- Block and mute (doctrine 9): basic safety controls.
- Protected-child encounter rules (doctrine 9): silent restriction
  application.

### Acceptance test
"Maxwell encounters another player, opens their public Portrait,
and sends a signed friendship request."

### Dependencies
- Phase 2 complete.
- Herald Ward operational for notifications.
- Portrait Ward operational for public profiles.

---

## Phase 4 — Racing

### Scope
Players can enter races from the open world, compete, and receive
verifiable results.

### Deliverables
- Melee Ward (doctrine 8): race matchmaking, lap timing, standings.
- Track package format (doctrine 6): one track, locally hosted.
- Race record signing (doctrine 11): server-signed results.
- Chronicle integration (doctrine 8): race results recorded.
- Sentinel basic (doctrine 11): server-authoritative race
  simulation, no client-side result claims.
- Race entry from open world: drive to a track, enter without
  leaving the world.
- Ivy basic (doctrine 8): post-race replay from Chronicle data.

### Acceptance test
"Players drive to a track, enter a race without leaving the open
world, and receive verifiable results."

### Dependencies
- Phase 3 complete.
- At least one track built and packaged.
- Chronicle Ward operational for event recording.

---

## Phase 5 — Portable content

### Scope
A creator publishes a track, and another server verifies and hosts
it.

### Deliverables
- Track package verification (doctrine 6): manifest hashing,
  creator signature, license check.
- Forge integration (doctrine 8): track editor produces valid
  packages.
- Herald publishing (doctrine 8): creator announces a new track.
- Beacon discovery (doctrine 8): servers advertise hosted tracks.
- Server-to-server track fetching: a server downloads a track from
  another server's Forge and verifies it.
- Version handling (doctrine 6): servers choose whether to accept
  updates.

### Acceptance test
"Maxwell publishes a track, and another Kingdom server verifies and
hosts it."

### Dependencies
- Phase 4 complete.
- Forge Ward operational for track creation and hosting.
- At least two independent servers running.

---

## Phase 6 — Multi-server travel

### Scope
A player moves between districts operated by different servers
without logging in again.

### Deliverables
- District handoff protocol (doctrine 2): signed handoff records,
  state transfer.
- City configuration (doctrine 13): at least two districts on
  separate servers with a defined boundary.
- Server-to-server authentication: mutual Kin identity verification.
- Seamless boundary crossing (doctrine 2): no loading screen, no
  re-login.
- Object portability (doctrine 5): player's vehicle is verified and
  accepted on the destination server.
- Failure handling (doctrine 2): destination down → player stays in
  origin.

### Acceptance test
"Maxwell drives from Plaza on one server into Forge on another
without logging in again."

### Dependencies
- Phase 5 complete.
- At least two district servers running with a defined boundary.
- Handoff protocol implemented and tested.

---

## Phase 7 — Lightning economy

### Scope
Players can buy, sell, and tip using Lightning, with Kin-signed
ownership transfers.

### Deliverables
- Treasury integration (doctrine 7): Lightning invoice generation
  and payment confirmation.
- Faire marketplace (doctrine 8): creator stalls, object listings,
  purchase flow.
- Purchase → ownership transfer (doctrine 7): Lightning invoice
  memo triggers Kin transfer.
- Revenue splits (doctrine 7): automatic split payments on
  purchase.
- Tips (doctrine 7): in-world tipping to musicians, creators,
  players.
- Family controls (doctrine 7): Sanctuary spending limits applied
  through Treasury.
- Anti-purchase-to-win (doctrine 7): no purchasable competitive
  advantage enforced.

### Acceptance test
"Maxwell purchases a creator-made vehicle skin and can use it on
another server that recognizes its license."

### Dependencies
- Phase 6 complete.
- Treasury Ward operational with Lightning integration.
- Faire Ward operational for marketplace.
- At least one creator with published, priced content.

---

## Phase 8 — The living city

### Scope
100 concurrent players in Crown City with full social, racing,
creative, and economic activity.

### Deliverables
- All nine Crown City districts (doctrine 2) operational.
- Interest-zone scaling (doctrine 12): 100 players without
  degradation below minimum update rates.
- NPC traffic and pedestrians (doctrine 12): ambient city life.
- Harp concerts (doctrine 8): live or scheduled music events in
  public spaces.
- Ivy screens (doctrine 8): short clips playing on city screens.
- Convoy system (doctrine 4): spontaneous group formation and
  Herald announcements.
- Public transportation: trains or shuttles between districts.
- All 18 Wards integrated (doctrine 8).
- Guild operations (doctrine 8): Guilds hosting events, managing
  property, governing through Court.
- Full Chronicle (doctrine 8): all events recorded and queryable.

### Acceptance test
"100 concurrent players in Crown City with traffic, pedestrians,
concerts, and public transportation."

### Dependencies
- All prior phases complete.
- Server infrastructure capable of 100 concurrent connections per
  district.
- Sufficient content (tracks, vehicles, music, decorations) to
  populate a living city.
- All 18 Wards operational and integrated.

---

## Phase timeline (estimated, not committed)

| Phase | Estimated effort | Parallelizable with |
|-------|-----------------|---------------------|
| 1 | 2–3 months | — |
| 2 | 3–4 months | — |
| 3 | 2–3 months | Phase 5 (Forge) |
| 4 | 3–4 months | — |
| 5 | 2–3 months | Phase 3 |
| 6 | 3–4 months | — |
| 7 | 3–4 months | Phase 6 |
| 8 | 4–6 months | — |

These are rough estimates for a small team. Kingdom Kart is a
separate project from Macksie v1.0 and does not block Macksie's
release schedule.
