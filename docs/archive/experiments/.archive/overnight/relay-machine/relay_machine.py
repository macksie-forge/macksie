import time
from enum import Enum
from dataclasses import dataclass, field
from typing import Optional


class DeliveryState(Enum):
    LOCAL = "local"
    WAITING = "waiting"
    TRUSTED_RELAY = "trusted-relay"
    RECEIVED = "received"
    EXPIRED = "expired"
    REVOKED = "revoked"


class TransitionError(ValueError):
    pass


VALID_TRANSITIONS: dict[DeliveryState, set[DeliveryState]] = {
    DeliveryState.LOCAL: {DeliveryState.WAITING, DeliveryState.EXPIRED, DeliveryState.REVOKED},
    DeliveryState.WAITING: {DeliveryState.TRUSTED_RELAY, DeliveryState.EXPIRED, DeliveryState.REVOKED},
    DeliveryState.TRUSTED_RELAY: {DeliveryState.RECEIVED, DeliveryState.EXPIRED, DeliveryState.REVOKED},
    DeliveryState.RECEIVED: set(),
    DeliveryState.EXPIRED: set(),
    DeliveryState.REVOKED: set(),
}


@dataclass
class RelayMessage:
    message_id: str
    state: DeliveryState = DeliveryState.LOCAL
    retry_count: int = 0
    max_retries: int = 3
    created_at: float = field(default_factory=time.time)
    updated_at: float = field(default_factory=time.time)

    def transition(self, new_state: DeliveryState) -> "RelayMessage":
        allowed = VALID_TRANSITIONS[self.state]
        if new_state not in allowed:
            raise TransitionError(
                f"cannot transition from {self.state.value} to {new_state.value}"
            )
        self.state = new_state
        self.updated_at = time.time()
        return self

    @property
    def is_terminal(self) -> bool:
        return self.state in (DeliveryState.RECEIVED, DeliveryState.EXPIRED, DeliveryState.REVOKED)

    @property
    def is_active(self) -> bool:
        return self.state in (DeliveryState.LOCAL, DeliveryState.WAITING, DeliveryState.TRUSTED_RELAY)

    @property
    def elapsed(self) -> float:
        return time.time() - self.created_at


class RelayMachine:
    def __init__(self):
        self._messages: dict[str, RelayMessage] = {}

    def create_message(self, message_id: str, max_retries: int = 3) -> RelayMessage:
        if message_id in self._messages:
            raise ValueError(f"message {message_id} already exists")
        msg = RelayMessage(message_id=message_id, max_retries=max_retries)
        self._messages[message_id] = msg
        return msg

    def send(self, message_id: str) -> RelayMessage:
        msg = self._get_active(message_id)
        return msg.transition(DeliveryState.WAITING)

    def ack_relay(self, message_id: str) -> RelayMessage:
        msg = self._get(message_id)
        if msg.state == DeliveryState.TRUSTED_RELAY:
            return msg
        return msg.transition(DeliveryState.TRUSTED_RELAY)

    def ack_received(self, message_id: str) -> RelayMessage:
        msg = self._get(message_id)
        if msg.state == DeliveryState.RECEIVED:
            return msg
        return msg.transition(DeliveryState.RECEIVED)

    def retry(self, message_id: str) -> RelayMessage:
        msg = self._get(message_id)
        if msg.state != DeliveryState.WAITING:
            raise TransitionError(
                f"cannot retry message in state {msg.state.value}"
            )
        msg.retry_count += 1
        if msg.retry_count >= msg.max_retries:
            msg.transition(DeliveryState.EXPIRED)
        else:
            msg.updated_at = time.time()
        return msg

    def expire(self, message_id: str) -> RelayMessage:
        msg = self._get_active(message_id)
        return msg.transition(DeliveryState.EXPIRED)

    def revoke(self, message_id: str) -> RelayMessage:
        msg = self._get_active(message_id)
        return msg.transition(DeliveryState.REVOKED)

    def get_message(self, message_id: str) -> Optional[RelayMessage]:
        return self._messages.get(message_id)

    def _get(self, message_id: str) -> RelayMessage:
        msg = self._messages.get(message_id)
        if msg is None:
            raise KeyError(f"message {message_id} not found")
        return msg

    def _get_active(self, message_id: str) -> RelayMessage:
        msg = self._get(message_id)
        if not msg.is_active:
            raise TransitionError(
                f"message {message_id} is in terminal state {msg.state.value}"
            )
        return msg

    @property
    def messages(self) -> dict[str, RelayMessage]:
        return dict(self._messages)

    def __len__(self) -> int:
        return len(self._messages)

    def state_counts(self) -> dict[str, int]:
        counts: dict[str, int] = {}
        for msg in self._messages.values():
            key = msg.state.value
            counts[key] = counts.get(key, 0) + 1
        return counts
