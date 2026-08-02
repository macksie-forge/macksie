import hashlib
import json
import time
from dataclasses import dataclass, field
from enum import Enum
from typing import Optional


class YesNo(Enum):
    YES = "yes"
    NO = "no"
    ABSTAIN = "abstain"


def make_proof(voter_id: str, poll_id: str, value: str, secret_key: str) -> str:
    raw = f"{voter_id}::{poll_id}::{value}::{secret_key}"
    return hashlib.sha256(raw.encode()).hexdigest()


def verify_proof(voter_id: str, poll_id: str, value: str, secret_key: str, proof: str) -> bool:
    return make_proof(voter_id, poll_id, value, secret_key) == proof


@dataclass(frozen=True)
class Ballot:
    voter_id: str
    value: str
    timestamp: float
    sequence: int
    proof: str

    def to_dict(self) -> dict:
        return {
            "voter_id": self.voter_id,
            "value": self.value,
            "timestamp": self.timestamp,
            "sequence": self.sequence,
            "proof": self.proof,
        }

    @classmethod
    def from_dict(cls, d: dict) -> "Ballot":
        return cls(
            voter_id=d["voter_id"],
            value=d["value"],
            timestamp=d["timestamp"],
            sequence=d["sequence"],
            proof=d["proof"],
        )


@dataclass
class EditSequence:
    voter_id: str
    entries: list = field(default_factory=list)

    @property
    def latest(self) -> Optional[Ballot]:
        return self.entries[-1] if self.entries else None

    @property
    def edit_count(self) -> int:
        return len(self.entries)


class DuplicateVoteError(ValueError):
    pass


class PollClosedError(ValueError):
    pass


class EligibilityError(ValueError):
    pass


@dataclass
class PollConfig:
    poll_id: str
    title: str
    secret_key: str
    close_time: float
    quorum: int
    eligible_voters: set


class PollState(Enum):
    OPEN = "open"
    CLOSED = "closed"


@dataclass
class Tally:
    counts: dict
    total_votes: int
    quorum_met: bool
    winner: Optional[str]

    def result_hash(self) -> str:
        raw = json.dumps({
            "counts": {str(k): v for k, v in sorted(self.counts.items())},
            "total_votes": self.total_votes,
            "quorum_met": self.quorum_met,
            "winner": str(self.winner) if self.winner else None,
        }, sort_keys=True)
        return hashlib.sha256(raw.encode()).hexdigest()


class Poll:
    def __init__(self, config: PollConfig):
        self.config = config
        self.state = PollState.OPEN
        self._edits: dict = {}
        self._closed_at: Optional[float] = None

    def vote(self, voter_id: str, proof: str, value: str,
             timestamp: Optional[float] = None, require_new: bool = True) -> Ballot:
        if voter_id not in self.config.eligible_voters:
            raise EligibilityError(f"{voter_id} is not eligible")
        if not verify_proof(voter_id, self.config.poll_id, value, self.config.secret_key, proof):
            raise EligibilityError(f"invalid proof for {voter_id}")
        if self.state != PollState.OPEN:
            raise PollClosedError("poll is closed")
        ts = timestamp if timestamp is not None else time.time()
        if ts > self.config.close_time:
            self.close(at=ts)
            raise PollClosedError(f"poll closed at {self.config.close_time}, vote at {ts} rejected")
        if require_new and voter_id in self._edits:
            existing = self._edits[voter_id]
            if existing.latest and existing.latest.value == value:
                raise DuplicateVoteError(f"{voter_id} already voted {value}")
        seq = self._edits[voter_id].edit_count if voter_id in self._edits else 0
        ballot = Ballot(voter_id=voter_id, value=value, timestamp=ts,
                        sequence=seq, proof=proof)
        if voter_id not in self._edits:
            self._edits[voter_id] = EditSequence(voter_id=voter_id)
        self._edits[voter_id].entries.append(ballot)
        return ballot

    def ingest_vote(self, ballot: Ballot) -> None:
        if ballot.voter_id not in self.config.eligible_voters:
            raise EligibilityError(f"{ballot.voter_id} is not eligible")
        if not verify_proof(ballot.voter_id, self.config.poll_id,
                            ballot.value, self.config.secret_key, ballot.proof):
            raise EligibilityError(f"invalid proof for {ballot.voter_id}")
        if ballot.timestamp > self.config.close_time:
            raise PollClosedError(
                f"ballot timestamp {ballot.timestamp} after close {self.config.close_time}"
            )
        if ballot.voter_id not in self._edits:
            self._edits[ballot.voter_id] = EditSequence(voter_id=ballot.voter_id)
        seq = self._edits[ballot.voter_id]
        if seq.latest and seq.latest.sequence >= ballot.sequence:
            return
        seq.entries.append(ballot)

    def tally(self, at: Optional[float] = None) -> Tally:
        ts = at if at is not None else time.time()
        if ts < self.config.close_time and self.state == PollState.OPEN:
            raise ValueError("cannot tally before close time")
        latest_ballots = {}
        for voter_id, es in self._edits.items():
            lb = es.latest
            if lb is not None:
                latest_ballots[voter_id] = lb
        counts = {}
        for b in latest_ballots.values():
            counts[b.value] = counts.get(b.value, 0) + 1
        total_votes = sum(counts.values())
        quorum_met = total_votes >= self.config.quorum
        winner = None
        if total_votes > 0:
            max_count = max(counts.values())
            winners = [vt for vt, c in counts.items() if c == max_count]
            if len(winners) == 1:
                winner = winners[0]
        return Tally(
            counts=counts,
            total_votes=total_votes,
            quorum_met=quorum_met,
            winner=winner,
        )

    def close(self, at: Optional[float] = None) -> None:
        self.state = PollState.CLOSED
        self._closed_at = at if at is not None else time.time()

    @property
    def ballot_count(self) -> int:
        return sum(es.edit_count for es in self._edits.values())

    @property
    def voter_count(self) -> int:
        return len(self._edits)


def compute_vote_hash(ballot: Ballot) -> str:
    raw = f"{ballot.voter_id}::{ballot.value}::{ballot.timestamp}" \
          f"::{ballot.sequence}::{ballot.proof}"
    return hashlib.sha256(raw.encode()).hexdigest()


class InteropPeer:
    def __init__(self, peer_id: str, poll: Poll):
        self.peer_id = peer_id
        self.poll = poll
        self._vote_log: dict = {}

    def cast_vote(self, voter_id: str, proof: str, value: str,
                  timestamp: Optional[float] = None) -> Ballot:
        ballot = self.poll.vote(voter_id, proof, value, timestamp)
        vh = compute_vote_hash(ballot)
        self._vote_log[vh] = ballot
        return ballot

    def known_hashes(self) -> set:
        return set(self._vote_log.keys())

    def ballots_for_hashes(self, hashes: set) -> list:
        return [self._vote_log[h] for h in hashes if h in self._vote_log]

    def sync_from(self, other: "InteropPeer") -> dict:
        their_hashes = other.known_hashes()
        my_hashes = self.known_hashes()
        missing = their_hashes - my_hashes
        accepted = []
        rejected = []
        for ballot in other.ballots_for_hashes(missing):
            try:
                self.poll.ingest_vote(ballot)
                vh = compute_vote_hash(ballot)
                self._vote_log[vh] = ballot
                accepted.append(ballot.voter_id)
            except (EligibilityError, PollClosedError):
                rejected.append(ballot.voter_id)
        return {"from": other.peer_id, "accepted": accepted, "rejected": rejected}

    def sync_bidirectional(self, other: "InteropPeer") -> dict:
        a = self.sync_from(other)
        b = other.sync_from(self)
        return {"self": a, "other": b}

    def result_hash(self) -> str:
        return self.poll.tally(at=self.poll.config.close_time + 1).result_hash()
