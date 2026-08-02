import hashlib
import json


class IntegrityError(ValueError):
    pass


def compute_hash(content: bytes) -> str:
    return hashlib.sha256(content).hexdigest()


class Event:
    def __init__(self, event_id: str, content: bytes):
        self.event_id = event_id
        self.content = content
        self.hash = compute_hash(content)

    def to_dict(self) -> dict:
        return {"event_id": self.event_id, "hash": self.hash, "content_hex": self.content.hex()}

    @classmethod
    def from_dict(cls, d: dict) -> "Event":
        return cls(d["event_id"], bytes.fromhex(d["content_hex"]))

    def __eq__(self, other):
        if not isinstance(other, Event):
            return NotImplemented
        return self.event_id == other.event_id and self.hash == other.hash

    def __hash__(self):
        return hash((self.event_id, self.hash))

    def __repr__(self):
        return f"Event({self.event_id}, hash={self.hash[:12]}...)"


class EventLog:
    def __init__(self):
        self._events: dict[str, Event] = {}
        self._quarantine: dict[str, list[Event]] = {}

    def add(self, event: Event) -> None:
        existing = self._events.get(event.event_id)
        if existing is not None:
            if existing.hash == event.hash:
                return
            q = self._quarantine.setdefault(event.event_id, [existing])
            if event not in q:
                q.append(event)
            raise IntegrityError(
                f"hash mismatch for event {event.event_id}: "
                f"have {existing.hash}, got {event.hash}"
            )
        self._events[event.event_id] = event

    def has(self, event_id: str) -> bool:
        return event_id in self._events

    def get(self, event_id: str) -> Event | None:
        return self._events.get(event_id)

    def ids(self) -> set[str]:
        return set(self._events.keys())

    def ids_and_hashes(self) -> dict[str, str]:
        return {eid: self._events[eid].hash for eid in self._events}

    @property
    def events(self) -> dict[str, Event]:
        return dict(self._events)

    @property
    def quarantined(self) -> dict[str, list[Event]]:
        return {k: list(v) for k, v in self._quarantine.items()}

    def __len__(self):
        return len(self._events)

    def __eq__(self, other):
        if not isinstance(other, EventLog):
            return NotImplemented
        return self._events.keys() == other._events.keys() and all(
            self._events[eid].hash == other._events[eid].hash for eid in self._events
        )

    def state_summary(self) -> dict:
        return {
            "event_count": len(self._events),
            "quarantined_ids": list(self._quarantine.keys()),
            "ids_and_hashes": self.ids_and_hashes(),
        }


class Peer:
    def __init__(self, peer_id: str):
        self.peer_id = peer_id
        self.log = EventLog()

    def ingest(self, event: Event) -> None:
        self.log.add(event)

    def ingest_unsafe(self, event: Event) -> None:
        try:
            self.log.add(event)
        except IntegrityError:
            pass

    def receive_summary(self, remote_ids: set[str]) -> set[str]:
        return remote_ids - self.log.ids()

    def receive_events(self, events: list[Event]) -> dict[str, str]:
        results: dict[str, str] = {}
        for ev in events:
            try:
                self.log.add(ev)
                results[ev.event_id] = "accepted"
            except IntegrityError:
                results[ev.event_id] = "quarantined"
        return results

    def exchange(self, other: "Peer") -> dict:
        self_ids = self.log.ids_and_hashes()
        other_ids = other.log.ids_and_hashes()
        all_ids = self_ids.keys() | other_ids.keys()

        self_needs: set[str] = set()
        other_needs: set[str] = set()
        conflicts: list[tuple[str, Event, Event]] = []

        for eid in all_ids:
            s_hash = self_ids.get(eid)
            o_hash = other_ids.get(eid)
            if s_hash is None:
                self_needs.add(eid)
            elif o_hash is None:
                other_needs.add(eid)
            elif s_hash != o_hash:
                s_ev = self.log.get(eid)
                o_ev = other.log.get(eid)
                if s_ev is not None and o_ev is not None:
                    conflicts.append((eid, s_ev, o_ev))

        for eid, s_ev, o_ev in conflicts:
            try:
                self.log.add(o_ev)
            except IntegrityError:
                pass
            try:
                other.log.add(s_ev)
            except IntegrityError:
                pass

        self_sends = [self.log.get(eid) for eid in other_needs if self.log.get(eid) is not None]
        other_sends = [other.log.get(eid) for eid in self_needs if other.log.get(eid) is not None]

        results: dict[str, dict] = {}
        results[self.peer_id] = {
            "sent": len(self_sends),
            "received": self.receive_events(other_sends),
            "conflicts_resolved": len(conflicts),
        }
        results[other.peer_id] = {
            "sent": len(other_sends),
            "received": other.receive_events(self_sends),
            "conflicts_resolved": len(conflicts),
        }
        return results

    def converge(self, others: list["Peer"], rounds: int = 3) -> list[dict]:
        all_results = []
        for _ in range(rounds):
            round_results = []
            for other in others:
                if self.peer_id == other.peer_id:
                    continue
                result = self.exchange(other)
                round_results.append(result)
            all_results.append(round_results)
            if all(self._converged_with(o) for o in others if o.peer_id != self.peer_id):
                break
        return all_results

    def _converged_with(self, other: "Peer") -> bool:
        return self.log.ids() == other.log.ids() and all(
            self.log.get(eid).hash == other.log.get(eid).hash for eid in self.log.ids()
        )

    def __repr__(self):
        return f"Peer({self.peer_id}, events={len(self.log)})"


def converge_all(peers: list[Peer], rounds: int = 5) -> list[dict]:
    results = []
    if len(peers) < 2:
        return results
    for _ in range(rounds):
        round_results = {}
        for peer in peers:
            for other in peers:
                if peer.peer_id == other.peer_id:
                    continue
                r = peer.exchange(other)
                round_results.setdefault(peer.peer_id, {}).update(r)
        results.append(round_results)
        if all(a._converged_with(b) for a in peers for b in peers if a.peer_id != b.peer_id):
            break
    return results
