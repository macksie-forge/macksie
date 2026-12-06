import os
import sys
import time
import unittest

sys.path.insert(0, os.path.dirname(__file__))

from voting import (
    YesNo, SingleChoice,
    make_proof, verify_proof,
    Voter, Ballot, EditSequence,
    PollConfig, Poll, Tally,
    PollState,
    DuplicateVoteError, PollClosedError, EligibilityError,
)


class TestYesNoVoting(unittest.TestCase):

    def setUp(self):
        self.poll_id = "test-poll-1"
        self.secret = "hunter2"
        self.close_time = time.time() + 3600
        self.config = PollConfig(
            poll_id=self.poll_id,
            title="Test Yes/No Poll",
            secret_key=self.secret,
            close_time=self.close_time,
            quorum=3,
            thresholds={YesNo.YES: 3, YesNo.NO: 3},
            eligible_voters={"alice", "bob", "carol", "dave"},
        )
        self.poll = Poll(self.config)

    def test_proof_verification(self):
        proof = make_proof("alice", self.poll_id, self.secret)
        self.assertTrue(verify_proof("alice", self.poll_id, self.secret, proof))
        self.assertFalse(verify_proof("alice", self.poll_id, "wrong-secret", proof))
        self.assertFalse(verify_proof("bob", self.poll_id, self.secret, proof))

    def test_register_and_vote_yes(self):
        self.poll.vote("alice", make_proof("alice", self.poll_id, self.secret), YesNo.YES, time.time())
        self.poll.vote("bob", make_proof("bob", self.poll_id, self.secret), YesNo.YES, time.time())
        self.poll.vote("carol", make_proof("carol", self.poll_id, self.secret), YesNo.YES, time.time())

    def test_duplicate_rejection_same_value(self):
        p = make_proof("alice", self.poll_id, self.secret)
        self.poll.vote("alice", p, YesNo.YES, time.time())
        with self.assertRaises(DuplicateVoteError):
            self.poll.vote("alice", p, YesNo.YES, time.time())

    def test_edit_sequence_tracking(self):
        p = make_proof("alice", self.poll_id, self.secret)
        now = time.time()
        b1 = self.poll.vote("alice", p, YesNo.YES, now)
        b2 = self.poll.vote("alice", p, YesNo.NO, now + 10)
        b3 = self.poll.vote("alice", p, YesNo.YES, now + 20)
        seq = self.poll.edit_sequence("alice")
        assert seq is not None
        self.assertEqual(seq.edit_count, 3)
        self.assertEqual(seq.entries, [b1, b2, b3])
        self.assertEqual(seq.latest, b3)

    def test_edit_updates_latest_vote(self):
        p = make_proof("alice", self.poll_id, self.secret)
        self.poll.vote("alice", p, YesNo.YES, time.time())
        self.poll.vote("alice", p, YesNo.NO, time.time() + 10)
        ts = time.time() + 3600
        self.poll.close(at=ts)
        tally = self.poll.tally(at=ts)
        self.assertEqual(tally.counts.get(YesNo.NO, 0), 1)
        self.assertEqual(tally.counts.get(YesNo.YES, 0), 0)

    def test_quorum_not_met(self):
        p = make_proof("alice", self.poll_id, self.secret)
        self.poll.vote("alice", p, YesNo.YES, time.time())
        self.poll.close(at=time.time() + 3600)
        tally = self.poll.tally(at=time.time() + 3600)
        self.assertFalse(tally.quorum_met)

    def test_quorum_met(self):
        for name in ("alice", "bob", "carol"):
            p = make_proof(name, self.poll_id, self.secret)
            self.poll.vote(name, p, YesNo.YES, time.time())
        self.poll.close(at=time.time() + 3600)
        tally = self.poll.tally(at=time.time() + 3600)
        self.assertTrue(tally.quorum_met)

    def test_threshold_met(self):
        for name in ("alice", "bob", "carol"):
            p = make_proof(name, self.poll_id, self.secret)
            self.poll.vote(name, p, YesNo.YES, time.time())
        self.poll.close(at=time.time() + 3600)
        tally = self.poll.tally(at=time.time() + 3600)
        self.assertFalse(tally.thresholds_met.get(YesNo.NO, True))
        self.assertTrue(tally.thresholds_met.get(YesNo.YES, False))

    def test_winner_determination(self):
        for name in ("alice", "bob", "carol"):
            p = make_proof(name, self.poll_id, self.secret)
            self.poll.vote(name, p, YesNo.YES, time.time())
        p = make_proof("dave", self.poll_id, self.secret)
        self.poll.vote("dave", p, YesNo.NO, time.time())
        self.poll.close(at=time.time() + 3600)
        tally = self.poll.tally(at=time.time() + 3600)
        self.assertEqual(tally.winner, YesNo.YES)

    def test_winner_tie_no_winner(self):
        for name in ("alice", "bob"):
            p = make_proof(name, self.poll_id, self.secret)
            self.poll.vote(name, p, YesNo.YES, time.time())
        for name in ("carol", "dave"):
            p = make_proof(name, self.poll_id, self.secret)
            self.poll.vote(name, p, YesNo.NO, time.time())
        self.poll.close(at=time.time() + 3600)
        tally = self.poll.tally(at=time.time() + 3600)
        self.assertIsNone(tally.winner)

    def test_invalid_proof_rejected(self):
        with self.assertRaises(EligibilityError):
            self.poll.vote("alice", "fake-proof", YesNo.YES, time.time())

    def test_ineligible_voter_rejected(self):
        bad_proof = make_proof("eve", self.poll_id, self.secret)
        with self.assertRaises(EligibilityError):
            self.poll.vote("eve", bad_proof, YesNo.YES, time.time())

    def test_vote_after_close_rejected(self):
        self.poll.close(at=self.close_time - 1)
        p = make_proof("alice", self.poll_id, self.secret)
        with self.assertRaises(PollClosedError):
            self.poll.vote("alice", p, YesNo.YES, time.time())

    def test_vote_after_natural_close_rejected(self):
        p = make_proof("alice", self.poll_id, self.secret)
        with self.assertRaises(PollClosedError):
            self.poll.vote("alice", p, YesNo.YES, self.close_time + 1)

    def test_tally_before_close_raises(self):
        with self.assertRaises(ValueError):
            self.poll.tally(at=time.time())

    def test_order_independent_tally(self):
        voters = ["alice", "bob", "carol", "dave"]
        votes = [YesNo.YES, YesNo.NO, YesNo.YES, YesNo.NO]
        permutations = [
            [0, 1, 2, 3],
            [3, 2, 1, 0],
            [1, 3, 0, 2],
            [2, 0, 3, 1],
        ]
        tallies = []
        for perm in permutations:
            poll = Poll(self.config)
            t = time.time()
            for idx in perm:
                name = voters[idx]
                p = make_proof(name, self.poll_id, self.secret)
                poll.vote(name, p, votes[idx], t)
            poll.close(at=t + 1)
            tallies.append(poll.tally(at=t + 1))
        for tally in tallies:
            self.assertEqual(tally.counts, {YesNo.YES: 2, YesNo.NO: 2})
            self.assertIsNone(tally.winner)

    def test_edit_order_independent_tally(self):
        p_a = make_proof("alice", self.poll_id, self.secret)
        p_b = make_proof("bob", self.poll_id, self.secret)
        t = time.time()
        poll_a = Poll(self.config)
        poll_a.vote("alice", p_a, YesNo.YES, t)
        poll_a.vote("bob", p_b, YesNo.NO, t)
        poll_a.vote("alice", p_a, YesNo.NO, t + 10)
        poll_a.close(at=t + 20)
        poll_b = Poll(self.config)
        poll_b.vote("alice", p_a, YesNo.YES, t)
        poll_b.vote("alice", p_a, YesNo.NO, t + 10)
        poll_b.vote("bob", p_b, YesNo.NO, t)
        poll_b.close(at=t + 20)
        ta = poll_a.tally(at=t + 20)
        tb = poll_b.tally(at=t + 20)
        self.assertEqual(ta.counts, tb.counts)
        self.assertEqual(ta.winner, tb.winner)

    def test_edit_sequence_auto_increment(self):
        edit_seq = EditSequence(voter_id="alice")
        t = time.time()
        b1 = edit_seq.add(YesNo.YES, t)
        b2 = edit_seq.add(YesNo.NO, t + 10)
        self.assertEqual(b1.sequence, 0)
        self.assertEqual(b2.sequence, 1)
        self.assertEqual(edit_seq.edit_count, 2)

    def test_latest_none_on_empty(self):
        edit_seq = EditSequence(voter_id="alice")
        self.assertIsNone(edit_seq.latest)

    def test_single_choice(self):
        config = PollConfig(
            poll_id="single-choice-test",
            title="Favorite color",
            secret_key="secret123",
            close_time=time.time() + 3600,
            quorum=2,
            thresholds={"red": 2, "blue": 2, "green": 2},
            eligible_voters={"alice", "bob", "carol"},
        )
        poll = Poll(config)
        t = time.time()
        poll.vote("alice", make_proof("alice", config.poll_id, config.secret_key), "red", t)
        poll.vote("bob", make_proof("bob", config.poll_id, config.secret_key), "blue", t)
        poll.vote("carol", make_proof("carol", config.poll_id, config.secret_key), "red", t)
        poll.close(at=t + 1)
        tally = poll.tally(at=t + 1)
        self.assertEqual(tally.counts, {"red": 2, "blue": 1})
        self.assertEqual(tally.winner, "red")
        self.assertTrue(tally.quorum_met)
        self.assertTrue(tally.thresholds_met.get("red", False))
        self.assertFalse(tally.thresholds_met.get("blue", True))

    def test_poll_config_validation(self):
        with self.assertRaises(ValueError):
            PollConfig(poll_id="", title="x", secret_key="s", close_time=100, quorum=0, thresholds={}, eligible_voters=set())
        with self.assertRaises(ValueError):
            PollConfig(poll_id="p", title="x", secret_key="s", close_time=-1, quorum=0, thresholds={}, eligible_voters=set())
        with self.assertRaises(ValueError):
            PollConfig(poll_id="p", title="x", secret_key="s", close_time=100, quorum=-1, thresholds={}, eligible_voters=set())

    def test_poll_state_transitions(self):
        self.assertEqual(self.poll.state, PollState.OPEN)
        self.poll.close()
        self.assertEqual(self.poll.state, PollState.CLOSED)

    def test_all_edit_sequences(self):
        p = make_proof("alice", self.poll_id, self.secret)
        self.poll.vote("alice", p, YesNo.YES, time.time())
        sequences = self.poll.all_edit_sequences
        self.assertEqual(set(sequences.keys()), {"alice"})

    def test_tally_to_dict(self):
        for name in ("alice", "bob"):
            p = make_proof(name, self.poll_id, self.secret)
            self.poll.vote(name, p, YesNo.YES, time.time())
        self.poll.close(at=time.time() + 3600)
        tally = self.poll.tally(at=time.time() + 3600)
        d = tally.to_dict()
        self.assertEqual(d["total_votes"], 2)
        self.assertFalse(d["quorum_met"])
        self.assertIsNotNone(d["winner"])

    def test_vote_edge_timestamp(self):
        p = make_proof("alice", self.poll_id, self.secret)
        self.poll.vote("alice", p, YesNo.YES, self.close_time)
        self.poll.close(at=self.close_time + 1)
        tally = self.poll.tally(at=self.close_time + 1)
        self.assertEqual(tally.total_votes, 1)

    def test_empty_poll_tally(self):
        self.poll.close(at=time.time() + 3600)
        tally = self.poll.tally(at=time.time() + 3600)
        self.assertEqual(tally.total_votes, 0)
        self.assertFalse(tally.quorum_met)
        self.assertIsNone(tally.winner)

    def test_abstain_tracking(self):
        p = make_proof("alice", self.poll_id, self.secret)
        self.poll.vote("alice", p, YesNo.ABSTAIN, time.time())
        self.poll.close(at=time.time() + 3600)
        tally = self.poll.tally(at=time.time() + 3600)
        self.assertEqual(tally.counts.get(YesNo.ABSTAIN, 0), 1)

    def test_bad_ballot_sequence_negative(self):
        with self.assertRaises(ValueError):
            Ballot(voter_id="x", value=YesNo.YES, timestamp=100.0, sequence=-1)

    def test_single_choice_option_validation(self):
        with self.assertRaises(ValueError):
            SingleChoice(option="")
        with self.assertRaises(ValueError):
            SingleChoice(option=123)

    def test_single_choice_str(self):
        self.assertEqual(str(SingleChoice(option="red")), "red")
        self.assertEqual(str(SingleChoice(option="blue")), "blue")

    def test_single_choice_object_voting(self):
        config = PollConfig(
            poll_id="sc-object-test",
            title="Object test",
            secret_key="sk",
            close_time=time.time() + 3600,
            quorum=2,
            thresholds={SingleChoice("red"): 2, SingleChoice("blue"): 2},
            eligible_voters={"alice", "bob", "carol"},
        )
        poll = Poll(config)
        t = time.time()
        poll.vote("alice", make_proof("alice", config.poll_id, config.secret_key), SingleChoice("red"), t)
        poll.vote("bob", make_proof("bob", config.poll_id, config.secret_key), SingleChoice("red"), t)
        poll.close(at=t + 1)
        tally = poll.tally(at=t + 1)
        self.assertEqual(tally.counts, {SingleChoice("red"): 2})
        self.assertEqual(tally.winner, SingleChoice("red"))
        self.assertTrue(tally.quorum_met)
        self.assertEqual(tally.to_dict()["winner"], "red")

    def test_single_choice_object_duplicate_rejection(self):
        config = PollConfig(
            poll_id="sc-dup-test",
            title="Dup test",
            secret_key="sk",
            close_time=time.time() + 3600,
            quorum=1,
            thresholds={},
            eligible_voters={"alice"},
        )
        poll = Poll(config)
        p = make_proof("alice", config.poll_id, config.secret_key)
        t = time.time()
        poll.vote("alice", p, SingleChoice("red"), t)
        with self.assertRaises(DuplicateVoteError):
            poll.vote("alice", p, SingleChoice("red"), t + 10)
        poll.vote("alice", p, SingleChoice("blue"), t + 20)
        seq = poll.edit_sequence("alice")
        assert seq is not None
        self.assertEqual(seq.edit_count, 2)
        self.assertEqual(seq.latest.value, SingleChoice("blue"))

    def test_single_choice_object_tally_order_independence(self):
        config = PollConfig(
            poll_id="sc-order-test",
            title="Order test",
            secret_key="sk",
            close_time=time.time() + 3600,
            quorum=3,
            thresholds={},
            eligible_voters={"alice", "bob", "carol"},
        )
        p_a = make_proof("alice", config.poll_id, config.secret_key)
        p_b = make_proof("bob", config.poll_id, config.secret_key)
        p_c = make_proof("carol", config.poll_id, config.secret_key)
        t = time.time()
        poll1 = Poll(config)
        poll1.vote("alice", p_a, SingleChoice("red"), t)
        poll1.vote("bob", p_b, SingleChoice("blue"), t)
        poll1.vote("carol", p_c, SingleChoice("red"), t)
        poll1.close(at=t + 1)
        poll2 = Poll(config)
        poll2.vote("carol", p_c, SingleChoice("red"), t)
        poll2.vote("alice", p_a, SingleChoice("red"), t)
        poll2.vote("bob", p_b, SingleChoice("blue"), t)
        poll2.close(at=t + 1)
        self.assertEqual(poll1.tally(at=t + 1).counts, poll2.tally(at=t + 1).counts)
        self.assertEqual(poll1.tally(at=t + 1).winner, poll2.tally(at=t + 1).winner)


if __name__ == "__main__":
    unittest.main()
