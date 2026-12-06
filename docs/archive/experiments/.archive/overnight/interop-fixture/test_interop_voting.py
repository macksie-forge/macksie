import os
import sys
import time
import unittest

sys.path.insert(0, os.path.dirname(__file__))

from interop_voting import (
    YesNo, make_proof, verify_proof, Ballot, EditSequence,
    PollConfig, Poll, PollState, Tally, InteropPeer,
    DuplicateVoteError, PollClosedError, EligibilityError,
    compute_vote_hash,
)


SECRET = "test-only-secret-do-not-use"


def make_config(poll_id="interop-test-poll", close_offset=3600,
                quorum=2, eligible=None):
    if eligible is None:
        eligible = {"maxwell", "scarlett"}
    return PollConfig(
        poll_id=poll_id,
        title="Interop Test Poll",
        secret_key=SECRET,
        close_time=time.time() + close_offset,
        quorum=quorum,
        eligible_voters=eligible,
    )


def build_peer(peer_id, config=None):
    if config is None:
        config = make_config()
    return InteropPeer(peer_id, Poll(config))


class TestInteropVoting(unittest.TestCase):

    def test_offline_votes_converge_after_sync(self):
        config = make_config()
        maxwell = build_peer("maxwell-node", config)
        scarlett = build_peer("scarlett-node", config)

        p_max = make_proof("maxwell", config.poll_id, YesNo.YES.value, SECRET)
        p_scar = make_proof("scarlett", config.poll_id, YesNo.NO.value, SECRET)

        maxwell.cast_vote("maxwell", p_max, YesNo.YES.value, time.time())
        scarlett.cast_vote("scarlett", p_scar, YesNo.NO.value, time.time())

        self.assertEqual(maxwell.poll.voter_count, 1)
        self.assertEqual(scarlett.poll.voter_count, 1)

        maxwell.sync_bidirectional(scarlett)

        self.assertEqual(maxwell.poll.voter_count, 2)
        self.assertEqual(scarlett.poll.voter_count, 2)

        for peer in (maxwell, scarlett):
            self.assertEqual(peer.poll.ballot_count, 2)

    def test_reversed_sync_order_produces_same_state(self):
        config = make_config()
        p_max = make_proof("maxwell", config.poll_id, YesNo.YES.value, SECRET)
        p_scar = make_proof("scarlett", config.poll_id, YesNo.NO.value, SECRET)

        peer_a1 = build_peer("a1", config)
        peer_b1 = build_peer("b1", config)
        peer_a1.cast_vote("maxwell", p_max, YesNo.YES.value, time.time())
        peer_b1.cast_vote("scarlett", p_scar, YesNo.NO.value, time.time())
        peer_a1.sync_from(peer_b1)
        peer_b1.sync_from(peer_a1)

        peer_a2 = build_peer("a2", config)
        peer_b2 = build_peer("b2", config)
        peer_a2.cast_vote("maxwell", p_max, YesNo.YES.value, time.time())
        peer_b2.cast_vote("scarlett", p_scar, YesNo.NO.value, time.time())
        peer_b2.sync_from(peer_a2)
        peer_a2.sync_from(peer_b2)

        self.assertEqual(peer_a1.poll.voter_count, peer_a2.poll.voter_count)
        self.assertEqual(peer_b1.poll.voter_count, peer_b2.poll.voter_count)
        h1 = peer_a1.result_hash()
        h2 = peer_a2.result_hash()
        self.assertEqual(h1, h2)

    def test_duplicate_sync_is_idempotent(self):
        config = make_config()
        maxwell = build_peer("maxwell-node", config)
        scarlett = build_peer("scarlett-node", config)

        p_max = make_proof("maxwell", config.poll_id, YesNo.YES.value, SECRET)
        ballot = maxwell.cast_vote("maxwell", p_max, YesNo.YES.value, time.time())

        self.assertEqual(maxwell.poll.ballot_count, 1)

        scarlett.sync_from(maxwell)
        self.assertEqual(scarlett.poll.ballot_count, 1)

        scarlett.sync_from(maxwell)
        self.assertEqual(scarlett.poll.ballot_count, 1)

    def test_ineligible_third_identity_rejected(self):
        config = make_config()
        poll = Poll(config)
        p_eve = make_proof("eve", config.poll_id, YesNo.YES.value, SECRET)
        with self.assertRaises(EligibilityError):
            poll.vote("eve", p_eve, YesNo.YES.value, time.time())

    def test_superseded_vote_only_latest_counts(self):
        config = make_config()
        poll = Poll(config)
        p_yes = make_proof("maxwell", config.poll_id, YesNo.YES.value, SECRET)
        p_no = make_proof("maxwell", config.poll_id, YesNo.NO.value, SECRET)
        poll.vote("maxwell", p_yes, YesNo.YES.value, time.time())
        poll.vote("maxwell", p_no, YesNo.NO.value, time.time() + 10)
        poll.close(at=time.time() + 20)
        tally = poll.tally(at=time.time() + 20)
        self.assertEqual(tally.counts, {YesNo.NO.value: 1})
        self.assertEqual(tally.total_votes, 1)
        self.assertEqual(tally.winner, YesNo.NO.value)

    def test_post_close_rejection(self):
        config = make_config(close_offset=0)
        poll = Poll(config)
        p_max = make_proof("maxwell", config.poll_id, YesNo.YES.value, SECRET)
        with self.assertRaises(PollClosedError):
            poll.vote("maxwell", p_max, YesNo.YES.value, time.time() + 1)

    def test_ingest_post_close_ballot_rejected(self):
        config = make_config()
        poll = Poll(config)
        p_max = make_proof("maxwell", config.poll_id, YesNo.YES.value, SECRET)
        ballot = Ballot(
            voter_id="maxwell", value=YesNo.YES.value,
            timestamp=config.close_time + 1000, sequence=0, proof=p_max,
        )
        with self.assertRaises(PollClosedError):
            poll.ingest_vote(ballot)

    def test_identical_result_hashes_after_full_sync(self):
        config = make_config()
        p_max_yes = make_proof("maxwell", config.poll_id, YesNo.YES.value, SECRET)
        p_max_no = make_proof("maxwell", config.poll_id, YesNo.NO.value, SECRET)
        p_scar_yes = make_proof("scarlett", config.poll_id, YesNo.YES.value, SECRET)
        p_scar_no = make_proof("scarlett", config.poll_id, YesNo.NO.value, SECRET)

        maxwell = build_peer("maxwell-node", config)
        scarlett = build_peer("scarlett-node", config)

        maxwell.cast_vote("maxwell", p_max_yes, YesNo.YES.value, time.time())
        maxwell.cast_vote("maxwell", p_max_no, YesNo.NO.value, time.time() + 5)

        scarlett.cast_vote("scarlett", p_scar_yes, YesNo.YES.value, time.time())
        scarlett.cast_vote("scarlett", p_scar_no, YesNo.NO.value, time.time() + 5)

        maxwell.sync_bidirectional(scarlett)

        config.close_time = time.time() - 1
        h_max = maxwell.result_hash()
        h_scar = scarlett.result_hash()
        self.assertEqual(h_max, h_scar)

    def test_offline_votes_reversed_then_identical_hashes(self):
        config = make_config()
        p_max = make_proof("maxwell", config.poll_id, YesNo.YES.value, SECRET)
        p_scar = make_proof("scarlett", config.poll_id, YesNo.NO.value, SECRET)

        a = build_peer("A", config)
        b = build_peer("B", config)

        a.cast_vote("maxwell", p_max, YesNo.YES.value, time.time())
        b.cast_vote("scarlett", p_scar, YesNo.NO.value, time.time())

        a.sync_from(b)
        b.sync_from(a)

        a.poll.close(at=time.time() + 1)
        b.poll.close(at=time.time() + 1)

        ha = a.result_hash()
        hb = b.result_hash()
        self.assertEqual(ha, hb)

    def test_superseded_vote_across_peers(self):
        config = make_config()
        p_yes = make_proof("maxwell", config.poll_id, YesNo.YES.value, SECRET)
        p_scar_no = make_proof("scarlett", config.poll_id, YesNo.NO.value, SECRET)
        p_scar_yes = make_proof("scarlett", config.poll_id, YesNo.YES.value, SECRET)

        maxwell = build_peer("maxwell-node", config)
        scarlett = build_peer("scarlett-node", config)

        maxwell.cast_vote("maxwell", p_yes, YesNo.YES.value, time.time())

        scarlett.cast_vote("scarlett", p_scar_no, YesNo.NO.value, time.time())
        scarlett.cast_vote("scarlett", p_scar_yes, YesNo.YES.value, time.time() + 5)

        maxwell.sync_bidirectional(scarlett)

        maxwell.poll.close(at=time.time() + 1)
        scarlett.poll.close(at=time.time() + 1)

        h_max = maxwell.result_hash()
        h_scar = scarlett.result_hash()
        self.assertEqual(h_max, h_scar)

        tally = maxwell.poll.tally(at=time.time() + 1)
        self.assertEqual(tally.counts.get(YesNo.YES.value, 0), 2)
        self.assertEqual(tally.counts.get(YesNo.NO.value, 0), 0)

    def test_result_hash_deterministic(self):
        config = make_config()
        p_max = make_proof("maxwell", config.poll_id, YesNo.YES.value, SECRET)
        p_scar = make_proof("scarlett", config.poll_id, YesNo.YES.value, SECRET)

        peer_a = build_peer("A", config)
        peer_a.cast_vote("maxwell", p_max, YesNo.YES.value, time.time())
        peer_a.cast_vote("scarlett", p_scar, YesNo.YES.value, time.time())
        peer_a.poll.close(at=time.time() + 1)
        ha = peer_a.result_hash()

        peer_b = build_peer("B", config)
        peer_b.cast_vote("scarlett", p_scar, YesNo.YES.value, time.time())
        peer_b.cast_vote("maxwell", p_max, YesNo.YES.value, time.time())
        peer_b.poll.close(at=time.time() + 1)
        hb = peer_b.result_hash()

        self.assertEqual(ha, hb)

    def test_compute_vote_hash_deterministic(self):
        b1 = Ballot(voter_id="maxwell", value="yes", timestamp=1000.0,
                    sequence=0, proof="abc")
        b2 = Ballot(voter_id="maxwell", value="yes", timestamp=1000.0,
                    sequence=0, proof="abc")
        self.assertEqual(compute_vote_hash(b1), compute_vote_hash(b2))

    def test_tally_empty_poll(self):
        config = make_config()
        poll = Poll(config)
        poll.close(at=time.time() + 1)
        tally = poll.tally(at=time.time() + 1)
        self.assertEqual(tally.total_votes, 0)
        self.assertFalse(tally.quorum_met)
        self.assertIsNone(tally.winner)

    def test_ballot_serialization_roundtrip(self):
        b = Ballot(voter_id="maxwell", value="yes", timestamp=1000.0,
                   sequence=0, proof="abc123")
        d = b.to_dict()
        b2 = Ballot.from_dict(d)
        self.assertEqual(b, b2)

    def test_sync_with_no_new_votes(self):
        config = make_config()
        p_max = make_proof("maxwell", config.poll_id, YesNo.YES.value, SECRET)
        a = build_peer("A", config)
        b = build_peer("B", config)
        a.cast_vote("maxwell", p_max, YesNo.YES.value, time.time())
        a.sync_from(b)
        self.assertEqual(a.poll.voter_count, 1)
        self.assertEqual(b.poll.voter_count, 0)

    def test_vote_proof_verification(self):
        config = make_config()
        poll = Poll(config)
        p = make_proof("maxwell", config.poll_id, YesNo.YES.value, SECRET)
        self.assertTrue(verify_proof("maxwell", config.poll_id, YesNo.YES.value, SECRET, p))
        self.assertFalse(verify_proof("maxwell", config.poll_id, YesNo.YES.value, "wrong-secret", p))
        self.assertFalse(verify_proof("scarlett", config.poll_id, YesNo.YES.value, SECRET, p))

    def test_edit_sequence_increment(self):
        seq = EditSequence(voter_id="maxwell")
        p = make_proof("maxwell", "poll-id", "yes", SECRET)
        b1 = Ballot(voter_id="maxwell", value="yes", timestamp=100.0,
                    sequence=0, proof=p)
        b2 = Ballot(voter_id="maxwell", value="no", timestamp=200.0,
                    sequence=1, proof=p)
        seq.entries.extend([b1, b2])
        self.assertEqual(seq.edit_count, 2)
        self.assertEqual(seq.latest, b2)

    def test_poll_state_enum(self):
        self.assertEqual(PollState.OPEN.value, "open")
        self.assertEqual(PollState.CLOSED.value, "closed")


if __name__ == "__main__":
    unittest.main()
