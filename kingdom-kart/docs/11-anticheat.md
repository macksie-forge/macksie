# Doctrine 11 — Anti-cheat is server-authoritative

The client is the visual world, not the truth. Every decision that
affects competition, ownership, or other players is made by the
server and signed.

## What the client cannot decide

The client sends input (steering, throttle, brake, item use). It
does not send outcomes. The following are server-authoritative:

- **Vehicle speed.** The server computes velocity from physics
  simulation. The client cannot report "I'm going 300 km/h."
- **Position.** The server tracks every player's world coordinates.
  The client renders what the server says.
- **Collisions.** The server detects and resolves collisions. The
  client may predict visually but the server's result is final.
- **Item hits.** A client fires an item. The server determines
  whether it hit, whom it hit, and what effect it has.
- **Checkpoints and laps.** The server tracks race progress. A
  client cannot claim "I crossed the finish line" without server
  confirmation.
- **Race results.** The server produces the final standings, signed
  with its key.
- **Prize eligibility.** The server determines who qualifies for
  prizes based on signed race results.
- **Inventory creation.** A client cannot create objects. Objects
  are created by the Forge and signed by the creator.
- **Ownership changes.** Transfers require two signatures and are
  recorded in Chronicle. A client cannot claim ownership it does
  not hold.
- **Lap times.** The server's clock is authoritative. Client-side
  timers are display only.

## What the server signs

Every authoritative event is a signed Kin record:

### Race record

```json
{
  "v": 1,
  "type": "kk/race-result",
  "race_id": "race-2026-08-01-royal-001",
  "track_id": "track-crimson-canyon-v1.4",
  "server": "kk-royal.macksie.com",
  "participants": [
    {
      "identity": "maxwell@macksie.com",
      "vehicle_id": "obj-7a3f...",
      "finish_position": 1,
      "lap_times_ms": [45200, 44800, 45100],
      "total_time_ms": 135100
    },
    {
      "identity": "scarlett@macksie.com",
      "vehicle_id": "obj-9b2c...",
      "finish_position": 2,
      "lap_times_ms": [45500, 45200, 45300],
      "total_time_ms": 136000
    }
  ],
  "started_at": 1754093000,
  "finished_at": 1754093136,
  "sig": "ed25519-by-server"
}
```

### Ownership event

```json
{
  "v": 1,
  "type": "kk/ownership-event",
  "event": "transfer",
  "object_id": "obj-7a3f...",
  "from": "maxwell@macksie.com",
  "to": "scarlett@macksie.com",
  "server": "kk-faire.macksie.com",
  "at": 1754093200,
  "sig": "ed25519-by-server"
}
```

Both participants' signatures are also present (see doctrine 5).
The server signature attests that the event occurred under its
authority and was consistent with its simulation state.

## Chronicle storage of signed replay logs

Every race produces a replay log:

- **Input stream.** Every player's input events (steering, throttle,
  brake, item) timestamped to server clock.
- **State snapshots.** Server simulation state at 10 Hz (positions,
  velocities, item states).
- **Events.** Collisions, item hits, checkpoint crossings, finish.

The replay log is stored in Chronicle as a signed Kin object. It
can be:

- Reviewed by the players after the race (Ivy replay viewer).
- Submitted as evidence in a Court dispute.
- Verified by Sentinel's anomaly detector.
- Used to re-simulate the race offline (deterministic physics
  engine + recorded inputs = identical result).

Replay logs are retained for the server's declared retention period
(minimum 30 days for Connected and Open servers).

## Threat model

### Client-side speed hacks

**Threat:** A modified client sends false input claiming extreme
acceleration or ignores friction.

**Mitigation:** The server runs its own physics simulation. Client
input is throttle/brake values, not velocity. A client claiming to
be at position X when the server's simulation says Y is corrected
(rubber-banding). Persistent discrepancies flag the player for
Sentinel review.

### Position spoofing

**Threat:** A client reports a position ahead of where the server
believes the player is.

**Mitigation:** The server is authoritative on position. The client
renders the server's state. If the client predicts locally for
smoothness, the server's update overrides the prediction.

### Item duplication

**Threat:** A client replays a "use item" command multiple times to
get extra items.

**Mitigation:** Every item use is assigned a server-side sequence
number. Duplicate sequence numbers are rejected. Items are tracked
in server state, not client state.

### Inventory forgery

**Threat:** A client presents a fabricated object record claiming
ownership of a vehicle it does not own.

**Mitigation:** Object records are signed by the creator and the
owner (doctrine 5). The server verifies both signatures and checks
the Kin timeline for revocations. A forged signature fails Ed25519
verification.

### Fake race results

**Threat:** A client presents a fabricated race result claiming a
win or a record time.

**Mitigation:** Race results are signed by the server. Other servers
verify the signature against the originating server's Kin identity.
A result signed by an unknown or revoked server key is rejected.

### Collusion between player and server operator

**Threat:** A server operator signs fake race results for a friend.

**Mitigation:** Chronicle records are public. Sentinel's anomaly
detector can flag statistically improbable results (e.g., a player
with no prior history winning every race on one server). Court can
investigate. Other servers may choose to ignore results from
low-reputation servers.

## Sentinel's role

Sentinel is not a client-side anti-cheat agent. It does not scan
the player's machine, inject drivers, or monitor processes. It
operates entirely on the server side:

- Statistical analysis of player behavior (impossible lap times,
  perfect input patterns).
- Replay verification (re-simulate races and compare results).
- Cross-server reputation signals (a player banned on three servers
  is flagged on others).
- Anomaly detection on ownership events (rapid transfers suggesting
  wash trading).

## Open questions

- Whether the replay log format should be standardized at the
  protocol level (for cross-server replay compatibility) or left to
  each server's physics engine.
- Whether Sentinel should have the power to retroactively invalidate
  race results, or whether that power belongs exclusively to Court.
