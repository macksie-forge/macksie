# Interop Fixture: Two-Peer Public Voting

Demonstrates Maxwell-and-Scarlett public voting interoperability using
test-only generated keys. Two independent `InteropPeer` instances
(Maxwell-node, Scarlett-node) maintain separate `Poll` copies and
exchange ballots via hash-based sync.

## Scenarios

| Scenario | What it proves |
|----------|---------------|
| **Offline votes** | Votes cast while disconnected are exchanged on sync. Both peers converge to the same ballot set. |
| **Reversed sync order** | `A→B then B→A` produces the same final state as `B→A then A→B`. |
| **Duplicates** | Ingesting the same ballot twice is a no-op (sequence-number idempotency). |
| **Ineligible third identity** | An identity not in `eligible_voters` is rejected at proof-check time. |
| **Superseded vote** | A voter's edit sequence keeps only the latest ballot in the tally. |
| **Post-close rejection** | Votes after `close_time` raise `PollClosedError`, both on direct `vote()` and on `ingest_vote()` during sync. |
| **Identical final result hashes** | After full sync, both peers compute the same SHA-256 tally hash. |

## Dependencies

Python 3.10+ standard library only (hashlib, json, dataclasses, enum, time, unittest).

## Usage

```sh
python3 -m unittest test_interop_voting.py -v
```

## Design

`Ballot` objects carry a voter_id, string value, timestamp, sequence
number, and a SHA-256 proof derived from voter_id, poll_id, **value**,
and a shared secret key (test-only, never real keys). The proof binds
to the vote value — a proof for `"yes"` cannot be reused for `"no"`,
preventing ballot-value forgery by any party who observes a valid proof.

Each peer logs ballots locally. `sync_bidirectional` exchanges unknown
ballot hashes and ingests them with sequence-aware deduplication. The
tally produces a deterministic `result_hash` that must match across
peers after convergence.

## Production Boundary

This is an isolated experiment, not production. Remaining gaps before any
production use:

- **Shared-secret proof** — every eligible voter knows the same secret,
  so any voter can forge another's ballot. Production needs per-voter
  asymmetric signatures (e.g. Ed25519).
- **No revocation** — once a key is compromised there is no mechanism
  to rotate or revoke voter credentials.
- **No privacy** — ballots are in plaintext; anyone who sees a peer's
  store learns how every individual voted.
- **Single-poll scope** — no cross-poll identity or replay protection.
- **No transport security** — sync assumes a trusted channel; no TLS or
  message authentication between peers.
- **Clock-dependent** — poll open/close and ballot ordering rely on
  wall-clock timestamps with no consensus or drift tolerance.
- **In-memory only** — no persistence; a crash loses all ballots.
- **No Byzantine fault tolerance** — a malicious peer can inject
  arbitrary ballots if it holds the shared secret.

## Files

| File | Purpose |
|------|---------|
| `interop_voting.py` | Core types: Ballot, Poll, InteropPeer, Tally |
| `test_interop_voting.py` | Tests covering all required scenarios |
| `README.md` | This file |
