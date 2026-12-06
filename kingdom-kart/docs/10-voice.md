# Doctrine 10 — Voice and proximity chat are optional and conservative

Voice chat in an open world with strangers is a safety surface.
The defaults are restrictive. Players opt in, not out.

## Default-off for new accounts

A new Macksie identity has voice permissions set to:

```json
{
  "voice": {
    "proximity": "denied",
    "friends": "denied",
    "guild": "denied",
    "race_team": "denied"
  }
}
```

The player must explicitly enable voice through Manor settings.
This is a deliberate step, not an oversight.

## Voice channels

### Proximity chat
Hear and be heard by nearby players in the open world. Attenuated
by distance (audible within 30 m, fading to silence at 50 m).
Spatial audio — voices come from the direction of the speaker's
avatar.

### Friends-only
Voice channel limited to the player's accepted friends list. Works
across districts within the same city.

### Guild-only
Voice channel limited to members of a specific Guild. Works across
districts and, if the Guild spans multiple cities, across city
boundaries (through Herald relay).

### Race team
Temporary voice channel for the duration of a race. Created when
the race starts, destroyed when it ends. Team members only (if
team-based) or all racers (if free-for-all).

## Controls

### Push-to-talk
The default activation mode. The player holds a key to transmit.
No accidental broadcasts. An always-on mode is available as an
option but requires explicit selection.

### Local mute
The player mutes a specific other player. They cannot hear that
player's voice. The muted player is not notified. The mute persists
across sessions on the same Keep.

### Server mute
The server operator mutes a player for all participants on that
server. A moderation action, recorded in Chronicle. The muted
player sees "Voice disabled by server" and cannot transmit.

### Parent control
Sanctuary can set voice permissions for protected-child identities:

- `proximity: denied` — no voice with strangers (default for all
  new accounts, enforced longer for children).
- `friends: approved-only` — voice with friends requires parent
  approval of each friend.
- `guild: denied` — no Guild voice channels.

These are enforced by the child's Keep. The server sees "voice
permission denied" without a reason code.

## No recording by default

Voice audio is not recorded by the client or the server. It is
transient, like a phone call.

Recording can be enabled explicitly:

- **Race replay audio.** Melee may record team voice during a race
  for the Chronicle replay. All participants are notified before
  the race starts: "This race records voice for replay." Players
  can decline and race without recorded voice.
- **Event recording.** A Harp concert or Guild meeting may be
  recorded. Participants are notified. The recording is a signed
  Kin object (type `music` or `ivy`) with attribution.

Unconsented recording is a moderation offense.

## Transmitting indicator

When a player is transmitting voice, a visible indicator appears:

- **On the speaker's avatar.** A glowing ring or waveform icon near
  the player's vehicle or character model.
- **On the listener's HUD.** A list of currently transmitting
  nearby players, with direction indicators.
- **On the speaker's screen.** A persistent "TRANSMITTING" overlay
  while the push-to-talk key is held.

The indicator cannot be disabled. It is a safety feature, not a
preference.

## Voice permissions are independent of game-login permissions

A server may accept a player's game connection but deny voice:

- The server's description includes `voice_enabled: false`.
- The client connects, the player appears in-world, but voice
  channels are not available.
- The player's voice permissions are not transmitted to the server
  — the server simply does not offer voice as a feature.

Conversely, a player may have voice enabled on their Keep but
connect to a voice-disabled server. The client adapts: voice UI
elements are hidden.

## Network architecture

Voice audio is routed through the district server, not P2P:

- The server receives audio from transmitting players.
- The server mixes and spatializes audio for each listener based on
  their position in the world.
- The server enforces distance attenuation and channel membership.
- P2P voice is not used because it leaks IP addresses.

For Guild voice across city boundaries, Herald acts as the relay
between servers.

## Codec and bandwidth

- Codec: Opus, 48 kHz, variable bitrate.
- Target bitrate: 24 kbps per active speaker.
- Maximum concurrent speakers per listener: 8 (closest 8, others
  dropped).
- Bandwidth budget: ~200 kbps per player in a crowded area.

## Voice and the open-world experience

Voice in an open world creates unique design challenges:

- **Driving noise.** Vehicle engines, wind, and ambient city sounds
  compete with voice. The audio mix must prioritize voice when a
  player is transmitting (duck ambient audio by 6 dB).
- **Speed and distance.** Two players in fast vehicles pass through
  each other's proximity zones quickly. Voice connections must
  establish in under 200 ms or the exchange is over before audio
  arrives.
- **Crowded areas.** In a 100-player district, proximity chat could
  produce cacophony. The 8-speaker limit and spatial attenuation
  prevent this, but the server must prioritize the closest speakers
  and fade others smoothly.

## Open questions

- Whether proximity chat should support a "whisper" mode (very
  short range, 5 m) as a separate channel or just rely on distance
  attenuation.
- Whether the transmitting indicator should be visible to all
  players or only to those within hearing range.
- Whether voice data should be end-to-end encrypted between players
  (with the server unable to decrypt) or encrypted in transit only
  (server can enforce moderation).
