# MACKSIE KART

## A Social Racing World Inside Melee

**Author:** Maxwell
**Recorded by:** Qwen
**Date:** 2026-08-02
**Status:** Long-term Melee vision — not a v1.0 priority, but locked as doctrine for when Melee is ready

---

## The seed

The game this grows from is **SuperTuxKart**. It is already open source,
already supports Linux and Android, already has online multiplayer,
split-screen play, multiple game modes, and a large add-on system
for community-created tracks and karts. Its game code is
GPL-licensed, so Macksie can legally fork and modify it as long as
the distributed derivative follows the GPL requirements. Its
individual art assets have mixed licenses, so those need a careful
audit or replacement with original Macksie artwork.

This document records the vision. It is not a build plan. It is the
thing the build plan serves.

---

## Racing becomes a social place

**Macksie Kart should not merely be SuperTuxKart painted yellow and black.**

It should become the flagship game inside Melee — a living social
racing world connected to the rest of Macksie.

You open Melee and enter your personal garage. Your Macksie identity
is your permanent racer identity. Your friends, teams, statistics,
creations, trophies, replays, and tournament history belong to you
rather than a centralized game account.

From the garage, you can see:

- Friends currently racing
- Open parties and community events
- Guild teammates
- New tracks from creators you follow
- Racing clips published through Ivy
- New music released through Harp
- Upcoming tournaments
- Your karts, cosmetics, trophies, and time-trial ghosts

You invite Scarlett or another friend through Kin. Beacon finds
available players and nearby devices. Macksie creates the party,
launches the race, and records the result in Chronicle.

The game ends, but the social experience continues.

Players remain together in the paddock, talk, challenge each other
to another race, watch the replay, send friend requests, join a
Guild, or post the best crash directly to Ivy.

That is the difference.

**Mario Kart is a racing game with online features. Macksie Kart would be a social world built around racing.**

---

## The Macksie garage

Every player gets a customizable garage attached to their Manor.

It can display:

- Favorite karts
- Racing suits and helmets
- Trophies
- Fastest laps
- Guild banners
- Created tracks
- Published add-ons
- Ivy highlight reels
- Harp playlists
- Scheduled races
- Current rivals
- Community reputation

Friends can visit the garage, inspect a kart, challenge the owner's
ghost, leave a message, tip a creator, or invite the player into a
race.

It brings back the personality of old MySpace pages, but makes the
profile playable.

---

## Kin identity instead of a disposable game account

Your racer is your Macksie identity.

`maxwell@macksie.com` can sign race invitations, results, tournament
entries, creations, and friendships. The public racing name can be
different, but the underlying ownership remains verifiable.

Kin can manage:

- Friend relationships
- Private invitations
- Party membership
- Guild membership
- Tournament permissions
- Parental permissions
- Server access
- Signed race results
- Creator ownership
- Revocations and bans scoped to individual communities

This does **not** belong inside the neutral Macksie Core as game
logic. Macksie Kart should remain a separate Melee application that
communicates with Core through a narrow local API. SuperTuxKart
remains the racing engine; Kin supplies identity, relationships,
permissions, and continuity.

**Do not rewrite a working C++ racing engine in Rust. Connect it to Macksie.**

---

## Guild racing

Guilds can form racing teams.

A Guild can have:

- Team colors
- Custom karts
- Practice nights
- Private servers
- Team rankings
- Home tracks
- Coaches
- Mechanics and designers
- Seasonal leagues
- Rival Guilds

A Guild could also build a track together. One person models the
environment, another designs the course, another writes music, and
another tests the physics.

The resulting track contains a signed creator manifest showing
everyone who contributed.

---

## Creator-built tracks and karts

SuperTuxKart already supports downloadable community add-ons,
including karts, tracks, and arenas. Macksie Kart can turn that into
a real creator economy.

Creators could publish:

- Tracks
- Karts
- Arenas
- Character models
- Music
- Sound packs
- Racing leagues
- Tournament formats
- Announcer voices
- Cosmetic packs
- Complete themed Grand Prix collections

Every creation remains attached to the creator's Macksie identity.

Players can follow the creator, receive updates, report problems,
donate Bitcoin, or purchase eligible original content.

Licensing must be displayed clearly. GPL or share-alike work can
still be sold, but buyers retain the rights granted by the license —
including redistribution rights where applicable. Original assets can
use whatever compatible distribution model Macksie ultimately
approves.

---

## Lightning in Macksie Kart

The game itself should remain free and never become pay-to-win.

Lightning gives the community ways to support the people creating the
world.

After a race, players might see:

> **Great track? Send the builder 100 sats.**

One tap sends value directly to the creator.

Lightning could support:

- Tips for track builders
- Tips for kart designers
- Tips for musicians
- Tips for commentators and streamers
- Direct purchases of eligible creator packs
- Guild membership dues
- Community server funding
- Sponsored race nights
- Crowdfunded tracks
- Coaching payments
- Design commissions
- Bug and development bounties
- Tournament prizes where legally permitted

A track can automatically divide incoming support among its
contributors:

- 50% to the track designer
- 20% to the environment artist
- 15% to the musician
- 10% to the kart designer
- 5% to the server host

Those percentages are just an example; the creators choose and
cryptographically sign the real split.

**The payment follows the work.**

---

## No pay-to-win garbage

Nobody should be able to purchase a faster engine, stronger weapon,
better handling, or an artificial competitive advantage.

Payments can support:

- Art
- Expression
- Hosting
- Events
- Creators
- Commissions
- Optional cosmetics
- Community projects

They cannot buy victory.

No loot boxes.

No gambling disguised as children's entertainment.

No fake currencies engineered to confuse people.

No $19.99 package containing 2,300 Royal Kart Gems.

Just Bitcoin moving directly from someone who enjoyed something to
the person who created it.

---

## Ivy integration

Every race can produce Ivy content.

A player presses one button and publishes:

- A ten-second crash
- A thirty-second overtake
- A medium-length race recap
- A full tournament replay
- A track-building documentary
- A kart-design tutorial
- A live championship broadcast

Ivy viewers can jump directly from a video into the featured track,
creator profile, scheduled event, or open racing lobby.

Creators receive Lightning tips through the video, while the
original track builder and musician can receive their signed share.

One race becomes entertainment.

The entertainment attracts new racers.

The racers support creators.

The creators build new tracks.

The tracks generate more races.

**That is a real Macksie loop.**

---

## Harp integration

Macksie Kart music should live in Harp.

Independent musicians can publish racing music and allow track
creators to license or include it. Players could follow musicians,
choose personal racing playlists, purchase albums, or tip a song
directly from the results screen.

The track knows who composed the music.

The replay knows which recording played.

The donation can reach both the video creator and the musician.

---

## Faire integration

Faire becomes the marketplace surrounding racing.

People could offer:

- Custom kart designs
- Guild logos
- Track-building commissions
- Racing lessons
- Physical controllers
- Printed posters
- Team merchandise
- 3D-printed kart models
- Event tickets
- Original soundtrack releases

Macksie connects the buyer and seller without claiming permanent
ownership of their relationship.

---

## Chronicle integration

Chronicle remembers the history of the sport:

- First races
- Track records
- Tournament winners
- Guild championships
- Famous rivalries
- Retired tracks
- Rule changes
- Creator credits
- Signed replays
- Community milestones

Years later, a player should be able to prove:

> **I was there. I ran that race. That was my kart. That was my record.**

Macksie is the Keeper of Time, so even the games have a history.

---

## Sanctuary and family racing

Macksie Kart could offer protected racing spaces where families and
younger players can race without public voice chat, harassment,
gambling mechanics, or adult strangers contacting them.

Parents could approve:

- Friends
- Guild membership
- Voice chat
- Public matchmaking
- Purchases
- Donations
- Tournament participation
- User-generated content

Protected-child status remains private. Other players do not receive
a public label announcing that a racer is a child.

---

## The practical build

The correct first version is smaller than the complete vision:

1. Fork SuperTuxKart under a temporary internal name.
2. Build it unchanged on Linux.
3. Prove the Android build.
4. Replace the login layer with Macksie identity.
5. Add Kin friend invitations and private race parties.
6. Create one original yellow-and-black Macksie kart.
7. Create one original Macksie track: **The Keep**.
8. Add a Macksie garage and profile screen.
9. Add one-click Ivy replay export.
10. Add Lightning tips for track, music, and kart creators.

Then expand into Guilds, leagues, creator sales, tournaments, local
Beacon racing, and the full social paddock.

The source code must remain compliant with SuperTuxKart's GPL
license, every inherited asset must be audited, and the name
**Macksie Kart** should receive a proper trademark search before
public release.

---

## The core idea

**Macksie Kart is not a side game attached to Macksie.**

It is the first place where the entire ecosystem becomes immediately
understandable.

Kin connects the racers.

Melee runs the competition.

Guild organizes the teams.

Ivy carries the highlights.

Harp supplies the music.

Forge builds the add-ons.

Faire sells the creations.

Lightning rewards the creators.

Chronicle remembers the victories.

And Macksie keeps the whole story through time.

---

## Hard constraints (locked)

These carry forward whenever the build begins:

- **No pay-to-win.** No purchasable competitive advantage, ever.
- **No loot boxes, no fake currencies, no gambling mechanics.**
- **GPL compliance.** The forked engine remains GPL; original Macksie
  assets may carry any compatible license but inherited assets must
  be audited before distribution.
- **Trademark search before public release.** The name "Macksie Kart"
  is not cleared yet; hold the name internally until cleared.
- **Kin stays outside the game engine.** Macksie Kart is a Melee
  application talking to the Keep through a narrow local API. Game
  logic does not live inside Core.
- **Protected-child status stays private.** No public label, no
  discoverable marker, no announcement.
- **Creator manifests are signed and attributable.** Every published
  track, kart, or sound pack carries a signed list of contributors
  so revenue splits and credit cannot be erased by a later fork.

---

## Why this is recorded now

This is not a v1.0 priority. Melee is in development; Macksie Kart
is years away. It is recorded now because the vision is the thing
the build plan serves, and if the vision is not written down while
it is clear, the build will drift toward a smaller, safer, less
interesting thing.

The Keeper remembers. This is now part of what she remembers.
