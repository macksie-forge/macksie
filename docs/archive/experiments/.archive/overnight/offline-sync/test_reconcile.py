import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(__file__))

from reconcile import Event, EventLog, Peer, converge_all, IntegrityError, compute_hash


class TestEvent(unittest.TestCase):
    def test_event_creates_hash(self):
        e = Event("id-1", b"hello")
        self.assertEqual(e.event_id, "id-1")
        self.assertEqual(e.hash, compute_hash(b"hello"))
        self.assertEqual(e.content, b"hello")

    def test_event_to_from_dict(self):
        e1 = Event("id-1", b"hello world")
        d = e1.to_dict()
        e2 = Event.from_dict(d)
        self.assertEqual(e1.event_id, e2.event_id)
        self.assertEqual(e1.hash, e2.hash)
        self.assertEqual(e1.content, e2.content)


class TestEventLog(unittest.TestCase):
    def test_add_and_get(self):
        log = EventLog()
        e = Event("a", b"data")
        log.add(e)
        self.assertTrue(log.has("a"))
        self.assertEqual(log.get("a").hash, e.hash)

    def test_deduplicate_identical_event(self):
        log = EventLog()
        e1 = Event("a", b"data")
        log.add(e1)
        e2 = Event("a", b"data")
        log.add(e2)
        self.assertEqual(len(log), 1)

    def test_quarantine_hash_mismatch(self):
        log = EventLog()
        e1 = Event("a", b"data1")
        log.add(e1)
        e2 = Event("a", b"data2")
        with self.assertRaises(IntegrityError):
            log.add(e2)
        self.assertEqual(len(log.quarantined["a"]), 2)

    def test_quarantine_tracks_all_versions(self):
        log = EventLog()
        e1 = Event("x", b"v1")
        e2 = Event("x", b"v2")
        log.add(e1)
        try:
            log.add(e2)
        except IntegrityError:
            pass
        self.assertIn("x", log.quarantined)
        self.assertEqual(len(log.quarantined["x"]), 2)

    def test_quarantine_dedup_identical_conflict(self):
        log = EventLog()
        e1 = Event("x", b"v1")
        e2 = Event("x", b"v2")
        log.add(e1)
        try:
            log.add(e2)
        except IntegrityError:
            pass
        e2_dup = Event("x", b"v2")
        try:
            log.add(e2_dup)
        except IntegrityError:
            pass
        self.assertEqual(len(log.quarantined["x"]), 2)

    def test_ids(self):
        log = EventLog()
        log.add(Event("a", b"1"))
        log.add(Event("b", b"2"))
        self.assertEqual(log.ids(), {"a", "b"})


class TestPeerBasic(unittest.TestCase):
    def test_peer_ingest(self):
        p = Peer("alice")
        p.ingest(Event("e1", b"hello"))
        self.assertTrue(p.log.has("e1"))

    def test_receive_summary(self):
        p = Peer("alice")
        p.ingest(Event("e1", b"a"))
        p.ingest(Event("e2", b"b"))
        missing = p.receive_summary({"e1", "e2", "e3"})
        self.assertEqual(missing, {"e3"})

    def test_receive_summary_no_missing(self):
        p = Peer("alice")
        p.ingest(Event("e1", b"a"))
        missing = p.receive_summary({"e1"})
        self.assertEqual(missing, set())


class TestReconciliation(unittest.TestCase):
    def test_two_peers_exchange_missing(self):
        alice = Peer("alice")
        bob = Peer("bob")
        alice.ingest(Event("e1", b"from alice"))
        alice.ingest(Event("e2", b"shared"))
        bob.ingest(Event("e2", b"shared"))
        bob.ingest(Event("e3", b"from bob"))
        alice.exchange(bob)
        self.assertTrue(alice.log.has("e3"))
        self.assertTrue(bob.log.has("e1"))
        self.assertEqual(len(alice.log), 3)
        self.assertEqual(len(bob.log), 3)

    def test_convergence_identical_after_exchange(self):
        alice = Peer("alice")
        bob = Peer("bob")
        alice.ingest(Event("e1", b"a"))
        alice.ingest(Event("e2", b"b"))
        bob.ingest(Event("e3", b"c"))
        bob.ingest(Event("e4", b"d"))
        alice.exchange(bob)
        self.assertEqual(alice.log, bob.log)

    def test_convergence_disjoint_sets(self):
        alice = Peer("alice")
        bob = Peer("bob")
        for i in range(5):
            alice.ingest(Event(f"a-{i}", f"alice-data-{i}".encode()))
        for i in range(5):
            bob.ingest(Event(f"b-{i}", f"bob-data-{i}".encode()))
        converge_all([alice, bob])
        self.assertEqual(alice.log, bob.log)
        self.assertEqual(len(alice.log), 10)

    def test_convergence_three_peers(self):
        peers = [Peer("p1"), Peer("p2"), Peer("p3")]
        for i in range(4):
            peers[0].ingest(Event(f"e{i}", f"p1-data".encode()))
            peers[1].ingest(Event(f"e{i}", f"p1-data".encode()))
        peers[2].ingest(Event("x", b"unique"))
        peers[2].ingest(Event("y", b"also-unique"))
        converge_all(peers)
        for p in peers:
            self.assertEqual(len(p.log), 6)

    def test_delivery_order_independence(self):
        events = [Event(f"e{i}", f"content-{i}".encode()) for i in range(10)]
        order_a = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]
        order_b = [9, 8, 7, 6, 5, 4, 3, 2, 1, 0]
        order_c = [4, 2, 7, 0, 9, 1, 5, 8, 3, 6]

        p1 = Peer("p1")
        p2 = Peer("p2")
        p3 = Peer("p3")

        for idx in order_a:
            p1.ingest_unsafe(events[idx])
        for idx in order_b:
            p2.ingest_unsafe(events[idx])
        for idx in order_c:
            p3.ingest_unsafe(events[idx])

        converge_all([p1, p2, p3])
        self.assertEqual(p1.log, p2.log)
        self.assertEqual(p2.log, p3.log)
        self.assertEqual(len(p1.log), 10)

    def test_quarantine_during_reconciliation(self):
        alice = Peer("alice")
        bob = Peer("bob")
        alice.ingest(Event("conflict-id", b"alice-version"))
        bob.ingest(Event("conflict-id", b"bob-version"))
        results = alice.exchange(bob)
        self.assertEqual(results["alice"]["conflicts_resolved"], 1)
        self.assertEqual(results["bob"]["conflicts_resolved"], 1)
        self.assertIn("conflict-id", alice.log.quarantined)
        self.assertIn("conflict-id", bob.log.quarantined)

    def test_duplicate_acceptance(self):
        alice = Peer("alice")
        bob = Peer("bob")
        e = Event("shared-id", b"same-content")
        alice.ingest(e)
        bob.ingest(e)
        alice.exchange(bob)
        self.assertEqual(len(alice.log), 1)
        self.assertEqual(len(bob.log), 1)

    def test_partial_overlap(self):
        alice = Peer("alice")
        bob = Peer("bob")
        for i in range(5):
            alice.ingest(Event(f"common-{i}", b"shared"))
            bob.ingest(Event(f"common-{i}", b"shared"))
        alice.ingest(Event("alice-only", b"a"))
        bob.ingest(Event("bob-only", b"b"))
        converge_all([alice, bob])
        self.assertEqual(len(alice.log), 7)
        self.assertEqual(alice.log, bob.log)

    def test_no_events(self):
        alice = Peer("alice")
        bob = Peer("bob")
        converge_all([alice, bob])
        self.assertEqual(len(alice.log), 0)
        self.assertEqual(len(bob.log), 0)

    def test_single_peer(self):
        p = Peer("lonely")
        p.ingest(Event("e1", b"x"))
        results = converge_all([p])
        self.assertEqual(len(p.log), 1)
        self.assertEqual(results, [])

    def test_repeated_convergence_stable(self):
        alice = Peer("alice")
        bob = Peer("bob")
        for i in range(20):
            alice.ingest(Event(f"e{i}", f"data-{i}".encode()))
        for i in range(10, 30):
            bob.ingest(Event(f"e{i}", f"data-{i}".encode()))
        converge_all([alice, bob])
        before = len(alice.log)
        converge_all([alice, bob])
        self.assertEqual(len(alice.log), before)
        self.assertEqual(alice.log, bob.log)

    def test_event_log_equality(self):
        log1 = EventLog()
        log2 = EventLog()
        log1.add(Event("a", b"hello"))
        log2.add(Event("a", b"hello"))
        self.assertEqual(log1, log2)

    def test_event_log_inequality(self):
        log1 = EventLog()
        log2 = EventLog()
        log1.add(Event("a", b"hello"))
        log2.add(Event("a", b"world"))
        self.assertNotEqual(log1, log2)

    def test_state_summary(self):
        log = EventLog()
        log.add(Event("e1", b"test"))
        s = log.state_summary()
        self.assertEqual(s["event_count"], 1)
        self.assertIn("e1", s["ids_and_hashes"])


if __name__ == "__main__":
    unittest.main()
