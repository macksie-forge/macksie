# MACKSIE ENGINEERING SPECIFICATION
## Melee v1.0 — Retro Multiplayer Framework

**Author:** ChatGPT (Architecture), refined by Maxwell  
**Audience:** Lead Engineer  
**Status:** Engineering Proposal  
**Priority:** Post-v1.0 (not blocking Macksie Core v1.0 release)  
**Date:** 2026-08-02  

---

## Executive Summary

Melee is Macksie's universal gaming layer.

It is not an emulator. It is not a game launcher. It is not a streaming application.

Instead, Melee is a protocol-aware service that allows Keepers to play games together using their Macksie identity.

The first implementation targets retro gaming. Future implementations support PC games, open-source games, Kingdom Kart, Kingdom, Flight, Forge, and third-party games without changing the protocol.

### Philosophy

Melee should make multiplayer gaming feel like messaging.

A Keeper should never have to think about emulator versions, ROM hashes, traversal servers, NAT, controller mapping, save synchronization, IP addresses, or streaming software.

Instead:

```
Open Melee → Choose Game → Invite Friend → Play
```

Everything else is automatic.

---

## 1. Product Objective

A Keeper should be able to open Melee and see:

```
Mario Kart: Double Dash

Stored locally: Yes
Playable devices: Core, Studio TV
Native Play: Available
Couch Stream: Available

[Invite Friend]
```

After choosing a friend, Macksie determines the best compatible session:

```
Maxwell                Ready
Scarlett               Ready

Game compatibility     Exact
Emulator compatibility Exact
Controllers            Ready
Connection             Direct
Recommended mode       Native Play

[Begin]
```

When the guest lacks a matching local copy:

```
Native Play unavailable
Matching local game not found

Couch Stream available
Maxwell will run the game

[Join Maxwell's Couch]
```

### The protocol should make this possible without exposing:

- The game file
- Vault encryption keys
- Master identity keys
- Recovery secrets
- The host desktop
- Permanent control of the host machine
- Private child-account status

---

## 2. Design Goals

Melee has two completely separate multiplayer modes.

### Mode 1: Native Play

Every participant owns their own local copy. Each computer runs the game locally. Melee handles compatibility, matchmaking, controller assignment, session management, and invitations. This provides the best latency.

### Mode 2: Couch Stream

Only one Keeper owns and runs the game. Guests receive encrypted video and audio. Guests send controller input. The guest never receives ROM, ISO, executable, save files, or desktop access.

Think: "Virtual Couch Multiplayer"

---

## 3. Architectural Boundary

```
                Macksie Home
                      │
                      ▼
                  Melee UI
                      │
                      ▼
               Melee Coordinator
      ┌──────────────┼──────────────┐
      │              │              │
 Game Library   Emulator Adapter  Stream Engine
      │              │              │
      └──────────────┼──────────────┘
                     │
              Controller Broker
                     │
                     ▼
               Macksie Bridge
                     │
                     ▼
                 Kin Protocol
```

**Kin is NEVER emulator-aware.**

Kin only knows: identities, invitations, permissions, grants, revocations, Chronicle events.

Nothing game-specific belongs inside Kin.

### Responsibility Matrix

| Layer | Responsible For |
|-------|----------------|
| **Kin** | Identity, relationships, trust, session grants, authorization, Chronicle, revocation |
| **Melee** | Emulator launching, game discovery, compatibility, streaming, controllers, save synchronization, session lifecycle |
| **Emulator Adapter** | Dolphin, RetroArch, PCSX2, PPSSPP, future adapters — each exposes the same interface |

---

## 4. New Components

### A. Melee Coordinator

A local service responsible for: game discovery, emulator discovery, compatibility checks, session creation, invitation state, launching the correct play mode, tracking participant readiness, ending and cleaning up sessions, publishing safe Chronicle events.

Suggested location:

```
melee/
├── coordinator/
├── adapters/
├── schemas/
├── streaming/
├── controllers/
└── tests/
```

It should run outside the core Kin implementation.

### B. Game Library Adapter

Discovers games without making the Vault a piracy-sharing service.

It records local metadata:

```json
{
  "object_type": "melee_game_reference",
  "platform": "gamecube",
  "game_id": "GM4E01",
  "region": "NTSC-U",
  "revision": "1.0",
  "content_hash": "sha256:...",
  "local_object_id": "vault-object-...",
  "redistribution_allowed": false
}
```

**Important distinction:**
- The game file remains local and encrypted in Vault.
- The fingerprint may be compared with another Keeper's fingerprint.
- The game file is never included in an invitation or replicated as session content.

### C. Emulator Adapter

A standard interface for launching an emulator:

```rust
trait EmulatorAdapter {
    fn identify(&self) -> EmulatorIdentity;
    fn inspect_game(&self, game: &GameReference) -> GameMetadata;
    fn verify_profile(&self, profile: &CompatibilityProfile) -> Verification;
    fn launch_native_host(&self, session: &SessionConfig) -> LaunchResult;
    fn launch_native_guest(&self, session: &SessionConfig) -> LaunchResult;
    fn launch_local_stream_host(&self, session: &SessionConfig) -> LaunchResult;
    fn stop_session(&self, session_id: &str) -> Result<(), EmulatorError>;
}
```

Initial adapter: **DolphinAdapter**  
Future adapters: RetroArch, PCSX2, PPSSPP, ScummVM, NativePCGame

### D. Controller Broker

Receives approved controller events and maps them to an emulator port.

It must distinguish: local physical controller, remote approved controller, touch controller, TV controller, spectator with no input permission.

A remote participant gets a capability for one specific controller slot:

```json
{
  "capability": "melee.controller.submit",
  "session_id": "session-123",
  "controller_slot": 2,
  "expires_at": 1785700000
}
```

The controller broker must not accept unrestricted keyboard, mouse, shell, or desktop-control events.

**Allowed:** ✓ Gamepad input, ✓ Pause, ✓ Menu navigation (optional)  
**Denied:** ✗ Mouse, ✗ Keyboard, ✗ Terminal, ✗ Emulator configuration, ✗ Desktop

### E. Stream Host and Client

For Couch Stream:

```
Host emulator
    ├── Captured game video
    ├── Captured game audio
    └── Controller input endpoint
             ▲
             │
       Encrypted transport
             │
Guest client
    ├── Video/audio playback
    └── Controller capture
```

The first implementation should use an existing low-latency media stack behind a Macksie adapter rather than inventing a codec and transport from scratch.

---

## 5. Protocol Objects

### MeleeGameReference

Describes a local game without revealing its bytes:

```json
{
  "type": "melee.game_reference",
  "reference_id": "game-ref-123",
  "keeper": "maxwell@macksie.com",
  "platform": "gamecube",
  "game_id": "GM4E01",
  "region": "NTSC-U",
  "revision": "1.0",
  "content_fingerprint": "sha256:...",
  "redistributable": false,
  "signature": "..."
}
```

This object should normally remain private.

### MeleeCompatibilityProfile

Defines the known-good runtime:

```json
{
  "type": "melee.compatibility_profile",
  "profile_id": "gamecube-gm4e01-v1",
  "platform": "gamecube",
  "game_id": "GM4E01",
  "emulator_family": "dolphin",
  "emulator_build": "approved-build-id",
  "settings_hash": "sha256:...",
  "save_mode": "host_session_card",
  "patches": [],
  "signature": "..."
}
```

Profiles should be signed and versioned.

### MeleeSessionOffer

Created by the host:

```json
{
  "type": "melee.session_offer",
  "session_id": "session-123",
  "host": "maxwell@macksie.com",
  "invited": ["scarlett@macksie.com"],
  "platform": "gamecube",
  "game_match_key": "GM4E01-NTSC-U-1.0",
  "supported_modes": ["native_play", "couch_stream"],
  "max_players": 4,
  "expires_at": 1785700000,
  "signature": "..."
}
```

Do not include the raw game hash unless necessary. Prefer a privacy-preserving compatibility exchange.

### MeleeReadiness

Each participant reports:

```json
{
  "type": "melee.readiness",
  "session_id": "session-123",
  "participant": "scarlett@macksie.com",
  "native_game_match": true,
  "emulator_match": true,
  "stream_capable": true,
  "controller_count": 1,
  "network_class": "direct_possible",
  "signature": "..."
}
```

### MeleeModeSelection

The host or coordinator selects:

```json
{
  "type": "melee.mode_selection",
  "session_id": "session-123",
  "mode": "native_play",
  "profile_id": "gamecube-gm4e01-v1",
  "signature": "..."
}
```

### MeleeCapabilityGrant

Grant types:

- `melee.session.observe`
- `melee.session.join`
- `melee.stream.view`
- `melee.audio.receive`
- `melee.controller.submit`
- `melee.voice.join`
- `melee.result.publish`

Each grant must be: session-scoped, participant-scoped, expiring, revocable, signed, least-authority.

### MeleeSessionEnded

```json
{
  "type": "melee.session_ended",
  "session_id": "session-123",
  "ended_by": "maxwell@macksie.com",
  "reason": "normal",
  "ended_at": 1785699000,
  "signature": "..."
}
```

Ending a session revokes all live session grants.

---

## 6. Native Play Flow

1. Maxwell selects game.
2. Melee creates session offer.
3. Scarlett accepts.
4. Both nodes inspect their local game.
5. Nodes compare compatibility proofs.
6. Both verify emulator profile.
7. Controller assignments are agreed.
8. Host creates native netplay room.
9. Connection details are encrypted to invited participants.
10. Both emulator instances launch.
11. Session begins.
12. Session result is optionally published.
13. Temporary session data is destroyed.

### Compatibility Comparison

Do not publicly exchange a catalog of owned games.

For a specific invitation, each node can compute a keyed proof based on: game ID, region, revision, content fingerprint, compatibility profile.

The output should answer only: Exact match / Compatible but not exact / No match / Unable to verify.

### Native Play Acceptance Criteria

- [ ] Two Linux devices can detect matching local copies.
- [ ] Neither device transfers the game file.
- [ ] A mismatched game revision is rejected before launch.
- [ ] Emulator settings are isolated from the user's normal emulator profile.
- [ ] The netplay room opens without manual code exchange.
- [ ] Closing Macksie revokes and destroys session connection credentials.

---

## 7. Couch Stream Flow

1. Maxwell selects game.
2. Maxwell chooses Couch Stream.
3. Scarlett accepts.
4. Kin grants Scarlett stream-view permission.
5. Kin grants Scarlett controller-slot-2 permission.
6. Host starts emulator in isolated session.
7. Stream host captures only the game surface.
8. Scarlett receives audio and video.
9. Scarlett's controller input returns to the broker.
10. Broker validates and forwards approved gamepad events.
11. Host remains authoritative.
12. Session ends and capabilities expire.

### Host Protection

The guest must never receive generic remote-desktop control.

**Allowed:** View game stream, hear game audio, submit gamepad events, use session voice  
**Denied:** Browse host desktop, open files, send arbitrary keyboard commands, use shell, control emulator menus unless explicitly granted, reconnect after expiration

### Couch Stream Acceptance Criteria

- [ ] Guest joins without possessing the game.
- [ ] No game bytes are transferred.
- [ ] Guest sees only the selected game capture.
- [ ] Input is limited to one virtual controller.
- [ ] Revoking the controller grant stops guest input immediately.
- [ ] Ending the session destroys temporary credentials.
- [ ] Host can eject a participant without ending the local game.

---

## 8. Save and Memory-Card Design

Save data must be separated from commercial game content.

### Modes

**local_personal** — Each Keeper uses their own local save. Best when the emulator's netplay mode handles it safely.

**host_session** — The host creates a temporary shared session save. At the end: host may discard it, retain it in Vault, or explicitly share it as a separate user-created object.

**shared_object** — A save is a Vault object with explicit access grants:

```json
{
  "type": "melee.shared_save",
  "owner": "maxwell@macksie.com",
  "platform": "gamecube",
  "game_id": "GM4E01",
  "content_object": "vault-object-save-123",
  "authorized_users": ["scarlett@macksie.com"]
}
```

Storage, access, and recovery permissions must remain independent here as everywhere else in Macksie.

---

## 9. Network Routing

Connection strategy priority:

1. Same-machine local session
2. Same-LAN direct connection
3. Existing trusted private route (Tailscale)
4. Internet peer-to-peer
5. Traversal service
6. Optional Macksie relay

A relay only forwards: netplay packets, stream media, controller events, session control messages.

It must not receive: game images, master identity keys, Vault keys, recovery information, unrelated Macksie traffic.

---

## 10. Honest-State User Interface

Macksie must accurately show why a mode is or is not available:

- "Native Play unavailable: The other player has a different game revision."
- "Couch Stream limited: Host upload speed may support 720p, not 1080p."
- "Controller disconnected: Scarlett can still watch but cannot play."
- "Session revoked: The host ended your access."
- "Direct connection failed: Using an encrypted relay."

This follows Kin's fifth promise: the interface must clearly state what has synced, what has not, and what cannot be undone.

---

## 11. Security and Privacy Requirements

### Never transmit commercial game content automatically

Melee must not expose: share ISO, send game to participant, replicate game to party, download missing commercial game. Openly redistributable games may use a separate, explicit content-distribution flow.

### No game ownership surveillance

The Directory must not hold a public list of every Keeper's games. Game compatibility should be checked only within a specific invited session.

### Protected-child privacy

Sanctuary supplies policy decisions (public matchmaking: denied, approved contacts only: enabled, voice: friends only, streaming from unknown hosts: denied). It must not send "This user is a child." Protected-child status is private account policy.

### Fail closed

When authorization cannot be verified: do not show stream, do not accept input, do not disclose game metadata, do not launch a session, do not fall back to anonymous access.

---

## 12. Platform Support

### TV

TV is NOT the emulator. TV is a client. It should: join invitation, pair controller, display stream, voice chat, leave session.

### Android

Android can: receive invitations, pair controller, join Couch Stream, launch supported emulators. Eventually: Native Play when emulator support exists.

---

## 13. Development Phases

| Phase | What | Done When |
|-------|------|-----------|
| **M0** | Specification — schemas, protocol review | Schemas validate, no Kin constraint violated |
| **M1** | Local game launcher — select game, identify metadata, detect emulator, launch | Maxwell launches his local copy through Macksie without opening Dolphin manually |
| **M2** | Isolated compatibility profiles — signed profiles, approved builds, settings manifest | Repeated launches produce identical runtime config, user's normal config untouched |
| **M3** | Signed invitations — Kin integration, accept/reject, readiness, revocation | Two nodes exchange a signed invitation and display accurate readiness without launching |
| **M4** | Native Play prototype — Dolphin adapter, matching check, netplay launch, cleanup | Two devices with matching copies enter one playable session through a Macksie invitation |
| **M5** | Couch Stream LAN prototype — host capture, remote controller, capability validation | One computer runs the game, second device watches and controls P2 without desktop access |
| **M6** | Internet Couch Stream — NAT traversal, adaptive bitrate, reconnection, relay | Guest outside host LAN joins with acceptable latency, no manual port config |
| **M7** | TV experience — fullscreen client, controller pairing, party status | Maxwell starts game on computer, Scarlett joins from TV with paired controller |
| **M8** | Chronicle and Ivy — session history, optional screenshots/clips | Session history appears accurately without leaking private game-library data |

---

## 14. Repository Layout

```
macksie-games/
└── melee/
    ├── Cargo.toml
    ├── src/
    │   ├── coordinator.rs
    │   ├── session.rs
    │   ├── compatibility.rs
    │   ├── capability.rs
    │   ├── controller.rs
    │   ├── capture.rs
    │   ├── transport.rs
    │   └── adapters/
    │       └── dolphin.rs
    ├── schemas/
    ├── profiles/
    │   └── gamecube/
    └── tests/
        ├── invitation_flow.rs
        ├── capability_revocation.rs
        ├── game_privacy.rs
        ├── native_compatibility.rs
        └── couch_input_isolation.rs
```

Do not place emulator-specific code inside `core/src/kin.rs`.

---

## 15. Required Tests

### Protocol Tests
- Invitation signature verifies
- Expired invitation is rejected
- Non-invited identity is rejected
- Revoked participant cannot rejoin
- Controller grant cannot be reused for another session
- Stream-view grant does not imply controller permission
- Controller permission does not imply Vault access

### Privacy Tests
- Game file is never included in protocol events
- Public API does not expose game-library inventory
- Compatibility comparison reveals only the result
- Session logs do not contain Vault keys
- Protected status is absent from game messages

### Couch Stream Isolation Tests
- Guest input cannot escape the assigned virtual controller
- Keyboard and shell events are rejected
- Revocation stops input
- Closing stream does not leave a reconnectable endpoint
- Guest cannot capture the host desktop through the Macksie service

### Native Play Tests
- Exact match succeeds
- Region mismatch fails
- Revision mismatch fails
- Emulator mismatch fails
- Settings mismatch fails
- Session cleanup removes temporary credentials

---

## 16. First Executable Milestone

**Proof 1:** Two Linux Macksie nodes on the same LAN. Both have matching local Double Dash copies. Maxwell invites Scarlett through Melee. Macksie verifies compatibility, creates the temporary emulator profile, launches Dolphin Netplay, assigns controllers, and cleans up when the session ends.

**Proof 2:** Maxwell hosts the same game. Scarlett joins through Couch Stream on the same LAN with no local game copy. Scarlett sees the game and controls Player 2, but cannot access Maxwell's desktop.

Those two proofs establish the complete architecture.

---

## 17. Long-Term Vision

Melee should become the Steam of user-owned computing — with a different philosophy.

| Steam | Melee |
|-------|-------|
| Steam owns the account | Melee recognizes your Macksie identity |
| Steam owns the friends list | Melee uses your Kin relationships |
| Steam owns the cloud | Melee uses your Vault |
| Steam decides how games connect | Melee provides a common protocol that games plug into |

The end goal: a Keeper opens Macksie, sees their library, invites a friend, and is playing within seconds — whether that's a retro GameCube title, an open-source game, or a future Macksie-native experience.

---

*Your friend gets permission to join the experience — not ownership of your files, access to your machine, or authority over your identity.*
