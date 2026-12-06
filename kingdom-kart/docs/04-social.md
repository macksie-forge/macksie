# Doctrine 4 — The open world is a social space first

Kingdom Kart is not a racing game with a lobby. It is a living city
where driving is how you move, and everything else — meeting
friends, watching concerts, visiting garages, joining convoys — is
why you stay.

## What players can do in-world

Beyond racing, players can:

- **Cruise.** Drive around the city with no objective. Traffic,
  scenery, other players, ambient music.
- **Convoy.** Form ad-hoc groups. A player honks, others join, a
  snake of karts winds through the city. No formal system required —
  just follow the leader. The server tracks convoy proximity for
  UI grouping.
- **Visit Manors.** Enter another player's personal property
  (if invited or if the Manor is open). See their garage, their
  trophies, their decorations.
- **Attend events.** Harp concerts projected onto city stages. Ivy
  clips playing on screens in Ivy Boulevard. Guild meetings in
  Guild Row clubhouses.
- **Shop.** Browse creator stalls in Faire Market. Buy vehicles,
  clothing, track pieces, music, decorations. All Lightning.
- **Tip.** Tip a musician whose track is playing on a city radio
  station. Tip a track creator after a good race. Tip a decorator
  whose district art you like.
- **Show off.** Park a rare vehicle in Plaza. Open your garage for
  visitors. Display trophies on your Manor shelf.
- **Build.** Use Forge tools to design tracks, vehicles, clothing,
  or district decorations. Publish through Herald.
- **Govern.** Propose changes to a Guild's rules through Court.
  Vote on community decisions.

## The Manor as personal game property

Every player's Manor is addressable:

```
handle@macksie.com/manor
```

The Manor contains:

- **Garage.** The player's vehicle collection. A 3D space the player
  arranges. Visitors (if permitted) can walk through and inspect.
- **Trophy room.** Signed race results, achievement badges, and
  community awards displayed on shelves.
- **Workshop.** A personal Forge instance for building and testing
  tracks and vehicles before publishing.
- **Garden/yard.** Decorative space. The player places objects they
  own — fountains, trees, lights, sculptures.
- **Front door.** The transition point between the private Manor
  and the public city. The player chooses what the door opens to
  (Plaza, Guild Row, a specific district, or a menu).

The Manor runs on the player's own Keep (or on a server they
designate). Its state is the player's responsibility. If the Keep
is offline, the Manor is inaccessible but not destroyed — it
reappears when the Keep comes back.

### Manor permissions

The player controls:

- Who can enter (everyone, friends, Guild, nobody).
- Whether visitors can interact with objects (look only vs. use).
- Whether the Manor appears in Beacon discovery.
- Whether Ivy clips can be recorded inside the Manor.

## Spontaneous convoy events

No game system schedules these. They emerge from player behavior:

1. A player starts driving in a visible group.
2. The server detects 3+ vehicles traveling in proximity for 60+
   seconds and tags them as a convoy.
3. The Herald Ward may announce the convoy to nearby players:
   "A convoy is forming on Ivy Boulevard."
4. Other players can join by driving into the convoy's bounding box.
5. The convoy dissolves naturally when vehicles scatter.

The server does not force convoys. It notices them and makes them
visible.

## Harp concerts and Ivy screens

- **Harp.** Music streams through the city's radio system. Each
  district can have its own station. Musicians publish tracks through
  Harp; the server operator curates the playlist. Every playing track
  carries a value block — listeners tip through Treasury.
- **Ivy.** Short clips play on screens scattered through Ivy
  Boulevard and other districts. Creators publish through Ivy; server
  operators choose which clips appear. Clips are attributed and
  tippable.

## Honest state: what the UI must never fake

- **Player count.** If 3 players are in the district, the UI says 3.
  It does not multiply ghosts or inflate numbers.
- **Convoy membership.** A player is in a convoy only if the server
  confirms proximity. The client does not invent convoys.
- **Music attribution.** The currently playing track must show the
  real creator. No "featured artist" labels without their signed
  consent.
- **Ownership.** A vehicle in someone else's garage belongs to
  someone else. The UI does not imply the viewer owns it.
- **Manor availability.** If a Manor's Keep is offline, the door
  shows "unavailable," not a fake loading screen that implies it
  will load eventually.
- **Connection state.** If the server is unreachable, the UI says
  so. No silent retries that pretend everything is fine.

## Social spaces and their Ward mapping

| Activity | Primary Ward | Supporting Wards |
|----------|-------------|-----------------|
| Cruising the city | Plaza | Beacon (discovery) |
| Forming convoys | Plaza, Herald | Beacon |
| Visiting Manors | Manor | Vault (assets) |
| Attending concerts | Harp | Plaza (venue), Treasury (tips) |
| Watching clips | Ivy | Plaza (screens) |
| Shopping | Faire | Treasury (payments), Portrait (creator profiles) |
| Tipping creators | Treasury | Harp, Faire, Ivy |
| Building content | Forge | Vault (storage), Herald (publishing) |
| Governing communities | Court | Guild, Chronicle |
| Competing in races | Melee | Chronicle (results), Sentinel (integrity) |

## Events and their lifecycle

In-world events (concerts, tournaments, markets) follow a pattern:

1. **Announced.** A Herald event is published with time, location,
   and participants.
2. **Gathering.** Players arrive. The server increases update rates
   in the event zone (see doctrine 12).
3. **Active.** The event runs. Race results, music plays, clips
   are recorded.
4. **Concluded.** Results are signed and stored in Chronicle.
   Highlights may be published through Ivy.
5. **Archived.** The event record persists in Chronicle for
   historical reference and reputation calculation.

Events are never mandatory. A player can ignore every event and
still have a full experience driving through the city.

## Open questions

- Whether convoy tags should persist across district boundaries
  (requiring the handoff record to carry convoy state) or dissolve
  at borders.
- Whether Manor visitors consume a server slot on the host's Keep
  or whether Manors use a separate lightweight protocol.
- Whether the server should maintain a global "event calendar"
  visible to all players, or whether events are discovered organically
  through Herald announcements and word of mouth.
