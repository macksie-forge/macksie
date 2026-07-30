import os
import sys
import time
import unittest

sys.path.insert(0, os.path.dirname(__file__))

from relay_machine import (
    RelayMachine,
    RelayMessage,
    DeliveryState,
    TransitionError,
)


class TestDeliveryState(unittest.TestCase):
    def test_enum_values(self):
        self.assertEqual(DeliveryState.LOCAL.value, "local")
        self.assertEqual(DeliveryState.WAITING.value, "waiting")
        self.assertEqual(DeliveryState.TRUSTED_RELAY.value, "trusted-relay")
        self.assertEqual(DeliveryState.RECEIVED.value, "received")
        self.assertEqual(DeliveryState.EXPIRED.value, "expired")
        self.assertEqual(DeliveryState.REVOKED.value, "revoked")


class TestRelayMessage(unittest.TestCase):
    def test_default_state_is_local(self):
        msg = RelayMessage(message_id="m1")
        self.assertEqual(msg.state, DeliveryState.LOCAL)

    def test_is_terminal(self):
        terminal = [DeliveryState.RECEIVED, DeliveryState.EXPIRED, DeliveryState.REVOKED]
        non_terminal = [DeliveryState.LOCAL, DeliveryState.WAITING, DeliveryState.TRUSTED_RELAY]
        for s in terminal:
            self.assertTrue(RelayMessage("x", state=s).is_terminal)
        for s in non_terminal:
            self.assertFalse(RelayMessage("x", state=s).is_terminal)

    def test_is_active(self):
        active = [DeliveryState.LOCAL, DeliveryState.WAITING, DeliveryState.TRUSTED_RELAY]
        inactive = [DeliveryState.RECEIVED, DeliveryState.EXPIRED, DeliveryState.REVOKED]
        for s in active:
            self.assertTrue(RelayMessage("x", state=s).is_active)
        for s in inactive:
            self.assertFalse(RelayMessage("x", state=s).is_active)

    def test_elapsed_increases(self):
        msg = RelayMessage("m1")
        t0 = msg.elapsed
        time.sleep(0.01)
        self.assertGreater(msg.elapsed, t0)

    def test_transition_updates_state(self):
        msg = RelayMessage("m1", state=DeliveryState.LOCAL)
        msg.transition(DeliveryState.WAITING)
        self.assertEqual(msg.state, DeliveryState.WAITING)

    def test_transition_updates_timestamp(self):
        msg = RelayMessage("m1", state=DeliveryState.LOCAL)
        t0 = msg.updated_at
        time.sleep(0.001)
        msg.transition(DeliveryState.WAITING)
        self.assertGreater(msg.updated_at, t0)

    def test_invalid_transition_raises(self):
        msg = RelayMessage("m1", state=DeliveryState.LOCAL)
        msg.transition(DeliveryState.WAITING)
        msg.transition(DeliveryState.TRUSTED_RELAY)
        msg.transition(DeliveryState.RECEIVED)
        with self.assertRaises(TransitionError):
            msg.transition(DeliveryState.WAITING)

    def test_invalid_transition_from_terminal(self):
        msg = RelayMessage("m1", state=DeliveryState.RECEIVED)
        with self.assertRaises(TransitionError):
            msg.transition(DeliveryState.WAITING)


class TestRelayMachineCreate(unittest.TestCase):
    def test_create_message(self):
        m = RelayMachine()
        msg = m.create_message("m1")
        self.assertEqual(msg.state, DeliveryState.LOCAL)
        self.assertEqual(msg.message_id, "m1")
        self.assertEqual(msg.retry_count, 0)

    def test_create_duplicate_raises(self):
        m = RelayMachine()
        m.create_message("m1")
        with self.assertRaises(ValueError):
            m.create_message("m1")

    def test_get_unknown_message(self):
        m = RelayMachine()
        self.assertIsNone(m.get_message("nonexistent"))

    def test_get_unknown_message_raises_keyerror(self):
        m = RelayMachine()
        with self.assertRaises(KeyError):
            m._get("nonexistent")


class TestHappyPath(unittest.TestCase):
    def test_full_delivery_cycle(self):
        m = RelayMachine()
        msg = m.create_message("m1")
        self.assertEqual(msg.state, DeliveryState.LOCAL)

        m.send("m1")
        self.assertEqual(msg.state, DeliveryState.WAITING)
        self.assertEqual(msg.retry_count, 0)

        m.ack_relay("m1")
        self.assertEqual(msg.state, DeliveryState.TRUSTED_RELAY)

        m.ack_received("m1")
        self.assertEqual(msg.state, DeliveryState.RECEIVED)
        self.assertTrue(msg.is_terminal)

    def test_local_to_revoked(self):
        m = RelayMachine()
        m.create_message("m1")
        m.revoke("m1")
        self.assertEqual(m.get_message("m1").state, DeliveryState.REVOKED)

    def test_local_to_waiting_to_revoked(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        m.revoke("m1")
        self.assertEqual(m.get_message("m1").state, DeliveryState.REVOKED)

    def test_waiting_to_expired(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        m.expire("m1")
        self.assertEqual(m.get_message("m1").state, DeliveryState.EXPIRED)

    def test_trusted_relay_to_expired(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        m.ack_relay("m1")
        m.expire("m1")
        self.assertEqual(m.get_message("m1").state, DeliveryState.EXPIRED)

    def test_trusted_relay_to_revoked(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        m.ack_relay("m1")
        m.revoke("m1")
        self.assertEqual(m.get_message("m1").state, DeliveryState.REVOKED)


class TestBoundedRetry(unittest.TestCase):
    def test_retry_increments_count(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        for _ in range(2):
            m.retry("m1")
        self.assertEqual(m.get_message("m1").retry_count, 2)
        self.assertEqual(m.get_message("m1").state, DeliveryState.WAITING)

    def test_retry_exceeds_max_expires(self):
        m = RelayMachine()
        m.create_message("m1", max_retries=3)
        m.send("m1")
        m.retry("m1")
        m.retry("m1")
        m.retry("m1")
        self.assertEqual(m.get_message("m1").state, DeliveryState.EXPIRED)
        self.assertEqual(m.get_message("m1").retry_count, 3)

    def test_retry_exactly_at_boundary_stays_waiting(self):
        m = RelayMachine()
        m.create_message("m1", max_retries=3)
        m.send("m1")
        m.retry("m1")
        m.retry("m1")
        self.assertEqual(m.get_message("m1").retry_count, 2)
        self.assertEqual(m.get_message("m1").state, DeliveryState.WAITING)
        m.retry("m1")
        self.assertEqual(m.get_message("m1").state, DeliveryState.EXPIRED)

    def test_retry_on_non_waiting_raises(self):
        m = RelayMachine()
        m.create_message("m1")
        with self.assertRaises(TransitionError):
            m.retry("m1")

    def test_retry_on_trusted_relay_raises(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        m.ack_relay("m1")
        with self.assertRaises(TransitionError):
            m.retry("m1")

    def test_retry_on_terminal_raises(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        m.expire("m1")
        with self.assertRaises(TransitionError):
            m.retry("m1")

    def test_custom_max_retries(self):
        m = RelayMachine()
        m.create_message("m1", max_retries=1)
        m.send("m1")
        m.retry("m1")
        self.assertEqual(m.get_message("m1").state, DeliveryState.EXPIRED)


class TestDuplicateAcknowledgement(unittest.TestCase):
    def test_dup_ack_relay_is_idempotent(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        m.ack_relay("m1")
        self.assertEqual(m.get_message("m1").state, DeliveryState.TRUSTED_RELAY)
        m.ack_relay("m1")
        self.assertEqual(m.get_message("m1").state, DeliveryState.TRUSTED_RELAY)

    def test_dup_ack_received_is_idempotent(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        m.ack_relay("m1")
        m.ack_received("m1")
        self.assertEqual(m.get_message("m1").state, DeliveryState.RECEIVED)
        m.ack_received("m1")
        self.assertEqual(m.get_message("m1").state, DeliveryState.RECEIVED)

    def test_multiple_dup_acks_do_not_change_count(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        m.ack_relay("m1")
        for _ in range(10):
            m.ack_received("m1")
        self.assertEqual(m.get_message("m1").state, DeliveryState.RECEIVED)


class TestExpiry(unittest.TestCase):
    def test_expire_local(self):
        m = RelayMachine()
        m.create_message("m1")
        m.expire("m1")
        self.assertEqual(m.get_message("m1").state, DeliveryState.EXPIRED)

    def test_expire_waiting(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        m.expire("m1")
        self.assertEqual(m.get_message("m1").state, DeliveryState.EXPIRED)

    def test_expire_trusted_relay(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        m.ack_relay("m1")
        m.expire("m1")
        self.assertEqual(m.get_message("m1").state, DeliveryState.EXPIRED)

    def test_expire_terminal_raises(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        m.expire("m1")
        with self.assertRaises(TransitionError):
            m.expire("m1")

    def test_expire_revoked_raises(self):
        m = RelayMachine()
        m.create_message("m1")
        m.revoke("m1")
        with self.assertRaises(TransitionError):
            m.expire("m1")


class TestRevocation(unittest.TestCase):
    def test_revoke_local(self):
        m = RelayMachine()
        m.create_message("m1")
        m.revoke("m1")
        self.assertEqual(m.get_message("m1").state, DeliveryState.REVOKED)

    def test_revoke_waiting(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        m.revoke("m1")
        self.assertEqual(m.get_message("m1").state, DeliveryState.REVOKED)

    def test_revoke_trusted_relay(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        m.ack_relay("m1")
        m.revoke("m1")
        self.assertEqual(m.get_message("m1").state, DeliveryState.REVOKED)

    def test_revoke_terminal_raises(self):
        m = RelayMachine()
        m.create_message("m1")
        m.revoke("m1")
        with self.assertRaises(TransitionError):
            m.revoke("m1")

    def test_revoke_received_raises(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        m.ack_relay("m1")
        m.ack_received("m1")
        with self.assertRaises(TransitionError):
            m.revoke("m1")


class TestMachineState(unittest.TestCase):
    def test_multiple_messages_independent(self):
        m = RelayMachine()
        m.create_message("m1")
        m.create_message("m2")
        m.create_message("m3")
        m.send("m1")
        m.send("m2")
        m.ack_relay("m1")
        m.ack_received("m1")
        m.expire("m2")
        m.revoke("m3")
        self.assertEqual(m.get_message("m1").state, DeliveryState.RECEIVED)
        self.assertEqual(m.get_message("m2").state, DeliveryState.EXPIRED)
        self.assertEqual(m.get_message("m3").state, DeliveryState.REVOKED)

    def test_state_counts(self):
        m = RelayMachine()
        m.create_message("m1")
        m.create_message("m2")
        m.create_message("m3")
        m.send("m1")
        m.send("m2")
        m.ack_relay("m1")
        m.ack_received("m1")
        m.expire("m2")
        counts = m.state_counts()
        self.assertEqual(counts.get("received"), 1)
        self.assertEqual(counts.get("expired"), 1)
        self.assertEqual(counts.get("local"), 1)

    def test_len(self):
        m = RelayMachine()
        self.assertEqual(len(m), 0)
        m.create_message("m1")
        self.assertEqual(len(m), 1)
        m.create_message("m2")
        self.assertEqual(len(m), 2)

    def test_messages_property_is_copy(self):
        m = RelayMachine()
        m.create_message("m1")
        msgs = m.messages
        self.assertIn("m1", msgs)
        msgs["m2"] = RelayMessage("m2")
        self.assertNotIn("m2", m.messages)


class TestEdgeCases(unittest.TestCase):
    def test_ack_relay_from_local_raises(self):
        m = RelayMachine()
        m.create_message("m1")
        with self.assertRaises(TransitionError):
            m.ack_relay("m1")

    def test_ack_received_from_waiting_raises(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        with self.assertRaises(TransitionError):
            m.ack_received("m1")

    def test_send_from_waiting_raises(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        with self.assertRaises(TransitionError):
            m.send("m1")

    def test_send_from_terminal_raises(self):
        m = RelayMachine()
        m.create_message("m1")
        m.expire("m1")
        with self.assertRaises(TransitionError):
            m.send("m1")

    def test_send_from_trusted_relay_raises(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        m.ack_relay("m1")
        with self.assertRaises(TransitionError):
            m.send("m1")

    def test_ack_received_from_expired_raises(self):
        m = RelayMachine()
        m.create_message("m1")
        m.send("m1")
        m.expire("m1")
        with self.assertRaises(TransitionError):
            m.ack_received("m1")

    def test_ack_received_from_revoked_raises(self):
        m = RelayMachine()
        m.create_message("m1")
        m.revoke("m1")
        with self.assertRaises(TransitionError):
            m.ack_received("m1")

    def test_operation_on_unknown_message_raises(self):
        m = RelayMachine()
        with self.assertRaises(KeyError):
            m.send("nonexistent")

    def test_max_retries_defaults_to_three(self):
        msg = RelayMessage("m1")
        self.assertEqual(msg.max_retries, 3)

    def test_create_with_custom_max_retries(self):
        m = RelayMachine()
        msg = m.create_message("m1", max_retries=5)
        self.assertEqual(msg.max_retries, 5)


if __name__ == "__main__":
    unittest.main()
