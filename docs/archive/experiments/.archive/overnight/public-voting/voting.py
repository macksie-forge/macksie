import hashlib
import time
from dataclasses import dataclass, field
from enum import Enum
from typing import List, Optional, Set, Dict, Union, Tuple


class YesNo(Enum):
    YES = "yes"
    NO = "no"
    ABSTAIN = "abstain"


@dataclass(frozen=True)
class SingleChoice:
    option: str

    def __post_init__(self):
        if not self.option or not isinstance(self.option, str):
            raise ValueError("option must be a non-empty string")

    def __str__(self):
        return self.option


VoteType = Union[YesNo, SingleChoice]


def _validate_vote_type(value, context="value"):
    if not isinstance(value, (YesNo, SingleChoice)):
        raise TypeError(f"vote {context} must be a YesNo or SingleChoice, got {type(value).__name__}")


def make_proof(voter_id: str, poll_id: str, secret_key: str) -> str:
    raw = f"{voter_id}::{poll_id}::{secret_key}"
    return hashlib.sha256(raw.encode()).hexdigest()


def verify_proof(voter_id: str, poll_id: str, secret_key: str, proof: str) -> bool:
    return make_proof(voter_id, poll_id, secret_key) == proof


@dataclass(frozen=True)
class Voter:
    voter_id: str
    proof: str

    def __post_init__(self):
        if not self.voter_id:
            raise ValueError("voter_id must be non-empty")
        if not self.proof:
            raise ValueError("proof must be non-empty")


@dataclass(frozen=True)
class Ballot:
    voter_id: str
    value: VoteType
    timestamp: float
    sequence: int

    def __post_init__(self):
        if self.sequence < 0:
            raise ValueError("sequence must be >= 0")


@dataclass
class EditSequence:
    voter_id: str
    entries: List[Ballot] = field(default_factory=list)

    def add(self, value: VoteType, timestamp: Optional[float] = None) -> Ballot:
        ts = timestamp if timestamp is not None else time.time()
        seq = len(self.entries)
        ballot = Ballot(voter_id=self.voter_id, value=value, timestamp=ts, sequence=seq)
        self.entries.append(ballot)
        return ballot

    @property
    def latest(self) -> Optional[Ballot]:
        if not self.entries:
            return None
        return self.entries[-1]

    @property
    def edit_count(self) -> int:
        return len(self.entries)


@dataclass
class PollConfig:
    poll_id: str
    title: str
    secret_key: str
    close_time: float
    quorum: int
    thresholds: Dict[VoteType, int]
    eligible_voters: Set[str]

    def __post_init__(self):
        if self.quorum < 0:
            raise ValueError("quorum must be >= 0")
        if self.close_time <= 0:
            raise ValueError("close_time must be positive")
        if not self.poll_id:
            raise ValueError("poll_id must be non-empty")
        for k, v in self.thresholds.items():
            if v < 0:
                raise ValueError(f"threshold for {k} must be >= 0")


class PollState(Enum):
    OPEN = "open"
    CLOSED = "closed"


class DuplicateVoteError(ValueError):
    pass


class PollClosedError(ValueError):
    pass


class EligibilityError(ValueError):
    pass


@dataclass
class Tally:
    counts: Dict[VoteType, int]
    total_votes: int
    quorum_met: bool
    thresholds_met: Dict[VoteType, bool]
    winner: Optional[VoteType]

    def to_dict(self) -> Dict:
        return {
            "counts": {str(k): v for k, v in self.counts.items()},
            "total_votes": self.total_votes,
            "quorum_met": self.quorum_met,
            "thresholds_met": {str(k): v for k, v in self.thresholds_met.items()},
            "winner": str(self.winner) if self.winner else None,
        }


class Poll:
    def __init__(self, config: PollConfig):
        self.config = config
        self.state = PollState.OPEN
        self._edits: Dict[str, EditSequence] = {}
        self._closed_at: Optional[float] = None
        self._registered_voters: Dict[str, Voter] = {}

    def register_voter(self, voter_id: str, secret_key: str) -> Voter:
        if voter_id not in self.config.eligible_voters:
            raise EligibilityError(f"{voter_id} is not eligible for this poll")
        proof = make_proof(voter_id, self.config.poll_id, secret_key)
        voter = Voter(voter_id=voter_id, proof=proof)
        self._registered_voters[voter_id] = voter
        return voter

    def verify_voter(self, voter_id: str, proof: str) -> bool:
        return verify_proof(voter_id, self.config.poll_id, self.config.secret_key, proof)

    def _ensure_voter_registered(self, voter_id: str, proof: str):
        if voter_id not in self.config.eligible_voters:
            raise EligibilityError(f"{voter_id} is not eligible")
        if not self.verify_voter(voter_id, proof):
            raise EligibilityError(f"invalid proof for {voter_id}")

    def vote(self, voter_id: str, proof: str, value: VoteType, timestamp: Optional[float] = None) -> Ballot:
        self._ensure_voter_registered(voter_id, proof)
        if self.state != PollState.OPEN:
            raise PollClosedError("poll is closed")
        ts = timestamp if timestamp is not None else time.time()
        if ts > self.config.close_time:
            self.close(at=ts)
            raise PollClosedError(f"poll closed at {self.config.close_time}, vote at {ts} rejected")
        if voter_id in self._edits:
            existing = self._edits[voter_id]
            if existing.latest and existing.latest.value == value:
                raise DuplicateVoteError(f"{voter_id} already voted {value}")
        seq = self._edits[voter_id].edit_count if voter_id in self._edits else 0
        ballot = Ballot(voter_id=voter_id, value=value, timestamp=ts, sequence=seq)
        if voter_id not in self._edits:
            self._edits[voter_id] = EditSequence(voter_id=voter_id)
        self._edits[voter_id].entries.append(ballot)
        return ballot

    def tally(self, at: Optional[float] = None) -> Tally:
        ts = at if at is not None else time.time()
        if ts < self.config.close_time and self.state == PollState.OPEN:
            raise ValueError("cannot tally before close time")
        latest_ballots: Dict[str, Ballot] = {}
        for voter_id, es in self._edits.items():
            lb = es.latest
            if lb is not None:
                latest_ballots[voter_id] = lb
        counts: Dict[VoteType, int] = {}
        for b in latest_ballots.values():
            counts[b.value] = counts.get(b.value, 0) + 1
        total_votes = sum(counts.values())
        quorum_met = total_votes >= self.config.quorum
        thresholds_met: Dict[VoteType, bool] = {}
        for vt, threshold in self.config.thresholds.items():
            thresholds_met[vt] = counts.get(vt, 0) >= threshold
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
            thresholds_met=thresholds_met,
            winner=winner,
        )

    def close(self, at: Optional[float] = None) -> None:
        self.state = PollState.CLOSED
        self._closed_at = at if at is not None else time.time()

    def edit_sequence(self, voter_id: str) -> Optional[EditSequence]:
        return self._edits.get(voter_id, None)

    @property
    def all_edit_sequences(self) -> Dict[str, EditSequence]:
        return dict(self._edits)
