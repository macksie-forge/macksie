# Macksie Governance Protocol — Version 1

## 1 Overview

The Macksie Governance Protocol provides on-device tools for democratic
decision-making, moderation, and appeals within the Macksie ecosystem. It
defines ballot creation, voting, tallying, and result computation. v1 supports
**public ballots** only — secret ballots are blocked at the API level pending a
proper encrypted-commitment design.

Governance is local to each Core in v1. Distributed governance across
federated identities is reserved for future protocol versions.

## 2 Data Structures

### 2.1 CreateBallotRequest

```json
{
  "title": "Should we adopt solar power?",
  "body": "We need to decide on renewable energy.",
  "choices": ["yes", "no"],
  "closes_in_seconds": 86400,
  "secret": false
}
```

| Field              | Type     | Description                                      |
|--------------------|----------|--------------------------------------------------|
| `title`            | String   | Ballot title. Must not be empty.                  |
| `body`             | String   | Ballot description. Max 64 KiB.                   |
| `choices`          | [String] | Array of at least 2 non-empty choices.            |
| `closes_in_seconds`| u64      | Voting period in seconds (minimum 60).            |
| `secret`           | bool     | If true, votes are hashed. v1 rejects secret ballots. |
## 2.2 SignedBallot

```json
{
  "protocol_version": 1,
  "ballot_id": "550e8400-e29b-41d4-a716-446655440000",
  "title": "Should we adopt solar power?",
  "body": "We need to decide on renewable energy.",
  "choices": ["yes", "no"],
  "author_identity": "maxwell.macksie.com",
  "author_device_id": "550e8400-...",
  "secret": false,
  "created_at_unix": 1700000000,
  "closes_at_unix": 1700086400,
  "signature": "<base64 Ed25519 signature>",
  "status": "open"
}
```

| Field              | Type     | Description                                    |
|--------------------|----------|------------------------------------------------|
| `protocol_version` | u8       | Must be `1`.                                   |
| `ballot_id`        | String   | UUIDv4 — unique ballot identifier.             |
...

| `title`            | String   | Ballot title.                                  |
| `body`             | String   | Ballot description.                            |
| `choices`          | [String] | Voting options.                                |
| `author_identity`  | String   | Identity of the ballot creator.                |
| `author_device_id` | String   | Device ID of the ballot creator.               |
| `secret`           | bool     | Whether votes are secret (v1 always false).     |
| `created_at_unix`  | u64      | Creation timestamp (seconds).                  |
| `closes_at_unix`   | u64      | Voting deadline (seconds).                     |
| `signature`        | String   | Ed25519 signature of the ballot proof.         |
| `status`           | String   | Either "open" or "closed".                     |

### 2.3 CastVoteRequest

```json
{
  "ballot_id": "550e8400-...",
  "choice": "yes"
}
```

| Field       | Type   | Description                              |
|-------------|--------|------------------------------------------|
| `ballot_id` | String | UUIDv4 of the ballot to vote on.         |
| `choice`    | String | The chosen option (must match a choice). |

### 2.4 SignedVote

```json
{
  "vote_id": "550e8400-...",
  "ballot_id": "550e8400-...",
  "voter_identity": "maxwell.macksie.com",
  "voter_device_id": "550e8400-...",
  "choice_hash": "yes",
  "cast_at_unix": 1700000100,
  "signature": "<base64 Ed25519 signature>"
}
```

| Field            | Type   | Description                                    |
|------------------|--------|------------------------------------------------|
| `vote_id`        | String | UUIDv4 — unique vote identifier.               |
| `ballot_id`      | String | The ballot being voted on.                     |
| `voter_identity` | String | Identity of the voter.                         |
| `voter_device_id`| String | Device ID of the voter.                        |
| `choice_hash`    | String | For public ballots: the raw choice string. For secret: SHA-256 of choice. |
| `cast_at_unix`   | u64    | Timestamp when the vote was cast.              |
| `signature`      | String | Ed25519 signature of the vote proof.           |

### 2.5 BallotResult

```json
{
  "ballot_id": "550e8400-...",
  "title": "Should we adopt solar power?",
  "total_votes": 5,
  "choices": {
    "yes": 3,
    "no": 2
  },
  "outcome": "yes",
  "status": "closed"
}
```

| Field         | Type              | Description                                |
|---------------|-------------------|--------------------------------------------|
| `ballot_id`   | String            | UUIDv4 of the ballot.                      |
| `title`       | String            | Ballot title.                              |
| `total_votes` | usize             | Number of votes cast.                      |
| `choices`     | Map<String, usize>| Per-choice vote counts.                    |
| `outcome`     | String or null    | Winning choice, or null if no votes.       |
| `status`      | String            | "open" or "closed".                        |

### 2.6 BallotStatus

```rust
enum BallotStatus {
    Open,
    Closed,
}
```

A ballot's status is determined dynamically: if `now >= closes_at_unix`, it is
"closed"; otherwise "open". The status is stored in `SignedBallot` at creation
time and updated by the `result()` method.

### 2.7 Proof Structures

#### BallotProof (signed to create a ballot):

```json
{
  "protocol_version": 1,
  "ballot_id": "550e8400-...",
  "title": "...",
  "body": "...",
  "choices": ["yes", "no"],
  "author_identity": "maxwell.macksie.com",
  "author_device_id": "550e8400-...",
  "secret": false,
  "created_at_unix": 1700000000,
  "closes_at_unix": 1700086400
}
```

#### VoteProof (signed to cast a vote):

```json
{
  "protocol_version": 1,
  "vote_id": "550e8400-...",
  "ballot_id": "550e8400-...",
  "voter_identity": "maxwell.macksie.com",
  "voter_device_id": "550e8400-...",
  "choice_hash": "yes",
  "cast_at_unix": 1700000100
}
```

## 3 Ballot Creation

### 3.1 Validation Rules

1. `title` must not be empty.
2. `body` must not exceed 64 KiB.
3. `choices` must contain at least 2 non-empty items.
4. If `secret` is true, the request is rejected (not implemented safely yet).
5. `closes_in_seconds` must be at least 60.

### 3.2 Storage

Ballots are persisted to `$STATE_DIR/ballots.json`:

```json
{
  "items": [ ... ]
}
```

## 4 Voting

### 4.1 Validation Rules

1. `choice` must not be empty.
2. The ballot must exist and be open (`now < closes_at_unix`).
3. `choice` must be one of the ballot's `choices`.
4. The voter identity must not have already voted on this ballot.

### 4.2 Choice Hashing

- For **public ballots**: `choice_hash` is the raw choice string.
- For **secret ballots** (v1 rejects creation, but the code path exists):
  `choice_hash = SHA-256(choice)`. Note that without a nonce, this is trivially
  reversible for small choice sets — hence secret ballots are disabled.

### 4.3 Storage

Votes are persisted to `$STATE_DIR/votes.json`:

```json
{
  "items": [ ... ]
}
```

## 5 Tallying and Results

### 5.1 Result Computation

1. Load all votes for the given `ballot_id`.
2. For public ballots: count occurrences of each `choice_hash` directly.
3. For secret ballots: map each `choice_hash` back to a choice by re-hashing
   each candidate and matching.
4. The outcome is the choice with the highest count, or `null` if no votes.
5. The returned status is `Closed` if `now >= closes_at_unix`, else `Open`.

## 6 Storage Format

Both `ballots.json` and `votes.json` use `0o600` permissions and are written
atomically (create + truncate). The GovernanceStore is initialized from these
files on Core startup.

## 7 API Routes

| Method | Path                                         | Body                  | Description              |
|--------|----------------------------------------------|-----------------------|--------------------------|
| GET    | `/api/v1/governance/ballots`                 | —                     | List all ballots.        |
| POST   | `/api/v1/governance/ballots`                 | CreateBallotRequest   | Create a new ballot.     |
| POST   | `/api/v1/governance/votes`                   | CastVoteRequest       | Cast a vote.             |
| GET    | `/api/v1/governance/ballots/{ballot_id}/result` | —                  | Get ballot result.       |

## 8 Security Considerations

1. **One Person, One Vote**: v1 enforces one vote per identity per ballot. If
   the same identity controls multiple devices, they can each vote — the
   second vote is rejected.
2. **Secret Ballot Limitations**: Secret ballots are disabled in v1 because the
   naive SHA-256 hashing without a nonce is trivially reversible for small
   choice sets. A proper encrypted-commitment scheme is needed before this can
   be offered.
3. **Minimum Voting Period**: 60-second minimum prevents ballot stuffing via
   automation.
4. **Signature Verification**: All ballots and votes are signed with the
   identity's device key through the Core's signing interface, ensuring
   non-repudiation.
5. **Clock Dependence**: Ballot open/closed status depends on the server's
   system clock. Clock manipulation could extend or shorten voting periods.
6. **Local Only**: Governance data is not federated in v1. It lives only on
   the creating Core.

## 9 Version History

| Version | Date       | Changes                             |
|---------|------------|-------------------------------------|
| 1       | 2026-07-29 | Initial specification.              |
