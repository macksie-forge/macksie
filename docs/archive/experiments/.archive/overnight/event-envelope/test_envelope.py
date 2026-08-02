"""Tests for the Macksie Event Envelope reference implementation."""

import json
import os
import unittest
from pathlib import Path

from envelope import (
    MAGIC,
    VERSION,
    DecodeError,
    EncodeError,
    build_envelope,
    build_proof,
    parse_envelope,
    parse_proof,
    proof_sha256,
)


class TestProofConstruction(unittest.TestCase):
    def test_identical_inputs_produce_identical_proofs(self):
        p1 = build_proof(
            message_id="a",
            identity="b",
            sender_device_id="c",
            body="d",
            sent_at_unix=0,
        )
        p2 = build_proof(
            message_id="a",
            identity="b",
            sender_device_id="c",
            body="d",
            sent_at_unix=0,
        )
        self.assertEqual(p1, p2)

    def test_different_body_produces_different_proof(self):
        p1 = build_proof("a", "b", "c", "hello", 0)
        p2 = build_proof("a", "b", "c", "world", 0)
        self.assertNotEqual(p1, p2)

    def test_different_identity_produces_different_proof(self):
        p1 = build_proof("a", "alice", "c", "d", 0)
        p2 = build_proof("a", "bob", "c", "d", 0)
        self.assertNotEqual(p1, p2)

    def test_different_timestamp_produces_different_proof(self):
        p1 = build_proof("a", "b", "c", "d", 0)
        p2 = build_proof("a", "b", "c", "d", 1)
        self.assertNotEqual(p1, p2)

    def test_empty_body_is_allowed(self):
        proof = build_proof("a", "b", "c", "", 0)
        self.assertIn(b"\x04\x00\x00", proof)

    def test_proof_starts_with_magic_and_version(self):
        proof = build_proof("a", "b", "c", "d", 0)
        self.assertEqual(proof[:4], MAGIC)
        self.assertEqual(proof[4], VERSION)

    def test_rejects_negative_timestamp(self):
        with self.assertRaises(EncodeError):
            build_proof("a", "b", "c", "d", -1)

    def test_rejects_oversized_timestamp(self):
        with self.assertRaises(EncodeError):
            build_proof("a", "b", "c", "d", 2**64)

    def test_accepts_max_u64_timestamp(self):
        proof = build_proof("a", "b", "c", "d", 2**64 - 1)
        # header(6) + tag1+len1+val1(4) + tag2+len2+val2(4) + tag3+len3+val3(4) + tag4+len4+val4(4) + tag5+len5+val5(11)
        self.assertEqual(len(proof), 6 + 4 + 4 + 4 + 4 + 11)

    def test_rejects_oversized_field(self):
        big = "x" * 70000
        with self.assertRaises(EncodeError):
            build_proof("a", "b", big, "d", 0)

    def test_rejects_field_count_overflow(self):
        with self.assertRaises(EncodeError):
            from envelope import _verify_field_count
            _verify_field_count(256)


class TestEnvelope(unittest.TestCase):
    def test_envelope_is_proof_plus_signature(self):
        proof = build_proof("a", "b", "c", "d", 0)
        sig = b"s" * 64
        env = build_envelope("a", "b", "c", "d", 0, sig)
        self.assertEqual(env, proof + sig)

    def test_rejects_wrong_signature_length(self):
        with self.assertRaises(EncodeError):
            build_envelope("a", "b", "c", "d", 0, b"tooshort")


class TestParseRoundTrip(unittest.TestCase):
    def test_round_trip_basic(self):
        inputs = dict(
            message_id="abc-def",
            identity="user.macksie.com",
            sender_device_id="dev-1",
            body="Hello!",
            sent_at_unix=42,
        )
        proof = build_proof(**inputs)
        parsed = parse_proof(proof)
        self.assertEqual(parsed, inputs)

    def test_round_trip_large_body(self):
        inputs = dict(
            message_id="id-1",
            identity="x.macksie.local",
            sender_device_id="dev-99",
            body="x" * 60000,
            sent_at_unix=1234567890,
        )
        proof = build_proof(**inputs)
        parsed = parse_proof(proof)
        self.assertEqual(parsed, inputs)

    def test_round_trip_zero_timestamp(self):
        inputs = dict(
            message_id="id",
            identity="a",
            sender_device_id="b",
            body="",
            sent_at_unix=0,
        )
        proof = build_proof(**inputs)
        parsed = parse_proof(proof)
        self.assertEqual(parsed, inputs)

    def test_round_trip_max_timestamp(self):
        inputs = dict(
            message_id="id",
            identity="a",
            sender_device_id="b",
            body="x",
            sent_at_unix=18446744073709551615,
        )
        proof = build_proof(**inputs)
        parsed = parse_proof(proof)
        self.assertEqual(parsed, inputs)


class TestParseErrors(unittest.TestCase):
    def test_rejects_truncated_data(self):
        with self.assertRaises(DecodeError):
            parse_proof(b"MKS1\x01")

    def test_rejects_bad_magic(self):
        with self.assertRaises(DecodeError):
            parse_proof(b"BAD1\x01\x05" + b"\x00" * 10)

    def test_rejects_unsupported_version(self):
        with self.assertRaises(DecodeError):
            parse_proof(b"MKS1\x02\x00")

    def test_rejects_unknown_tag(self):
        bad = MAGIC + bytes([VERSION, 1, 99, 0, 1, ord("x")])
        with self.assertRaises(DecodeError):
            parse_proof(bad)

    def test_rejects_duplicate_field(self):
        tag_msg = MAGIC + bytes([VERSION, 2])
        tag_msg += bytes([1, 0, 1, ord("a")]) * 2
        with self.assertRaises(DecodeError):
            parse_proof(tag_msg)

    def test_rejects_out_of_order_fields(self):
        tag_msg = MAGIC + bytes([VERSION, 2])
        tag_msg += bytes([2, 0, 1, ord("x")])
        tag_msg += bytes([1, 0, 1, ord("y")])
        with self.assertRaises(DecodeError):
            parse_proof(tag_msg)

    def test_rejects_same_tag_repeated(self):
        tag_msg = MAGIC + bytes([VERSION, 2])
        tag_msg += bytes([1, 0, 1, ord("a")])
        tag_msg += bytes([1, 0, 1, ord("b")])
        with self.assertRaises(DecodeError):
            parse_proof(tag_msg)


class TestParseStrictness(unittest.TestCase):
    def test_rejects_trailing_bytes_after_proof(self):
        proof = build_proof("a", "b", "c", "d", 0)
        with self.assertRaises(DecodeError):
            parse_proof(proof + b"extra")

    def test_rejects_trailing_bytes_envelope_sig(self):
        proof = build_proof("a", "b", "c", "d", 0)
        sig = b"s" * 64
        with self.assertRaises(DecodeError):
            parse_proof(proof + sig)

    def test_rejects_trailing_garbage_after_full_envelope(self):
        proof = build_proof("a", "b", "c", "d", 0)
        sig = b"s" * 64
        with self.assertRaises(DecodeError):
            parse_proof(proof + sig + b"garbage")


class TestParseEnvelope(unittest.TestCase):
    def test_envelope_round_trip(self):
        inputs = dict(
            message_id="abc-def",
            identity="user.macksie.com",
            sender_device_id="dev-1",
            body="Hello!",
            sent_at_unix=42,
        )
        sig = b"e" * 64
        env = build_envelope(**inputs, signature_bytes=sig)
        fields, parsed_sig = parse_envelope(env)
        self.assertEqual(fields, inputs)
        self.assertEqual(parsed_sig, sig)

    def test_envelope_rejects_too_short(self):
        with self.assertRaises(DecodeError):
            parse_envelope(b"too short")

    def test_envelope_rejects_invalid_proof_part(self):
        env = b"\x00" * 93
        with self.assertRaises(DecodeError):
            parse_envelope(env)

    def test_envelope_rejects_wrong_sig_length_in_data(self):
        proof = build_proof("a", "b", "c", "d", 0)
        env = proof + b"s" * 32
        with self.assertRaises(DecodeError):
            parse_envelope(env)

    def test_envelope_round_trip_large_body(self):
        inputs = dict(
            message_id="id-1",
            identity="x.macksie.local",
            sender_device_id="dev-99",
            body="x" * 60000,
            sent_at_unix=1234567890,
        )
        sig = b"\xff" * 64
        env = build_envelope(**inputs, signature_bytes=sig)
        fields, parsed_sig = parse_envelope(env)
        self.assertEqual(fields, inputs)
        self.assertEqual(parsed_sig, sig)

    def test_envelope_any_valid_proof_accepted_with_sig(self):
        inputs = dict(
            message_id="",
            identity="",
            sender_device_id="",
            body="",
            sent_at_unix=0,
        )
        sig = b"\x00" * 64
        env = build_envelope(**inputs, signature_bytes=sig)
        fields, parsed_sig = parse_envelope(env)
        self.assertEqual(fields, inputs)
        self.assertEqual(parsed_sig, sig)

    def test_envelope_rejects_truncated_proof(self):
        sig = b"s" * 64
        truncated = b"MKS1\x01\x05" + sig
        with self.assertRaises(DecodeError):
            parse_envelope(truncated)


class TestJsonNonDeterminism(unittest.TestCase):
    def test_same_json_different_bytes(self):
        import json
        obj = {"z": 1, "a": 2}
        sorted_keys = json.dumps(obj, sort_keys=True, separators=(",", ":"))
        natural = json.dumps(obj, separators=(",", ":"))
        self.assertNotEqual(
            sorted_keys, natural,
            "JSON libraries may emit different key orderings for the same object"
        )

    def test_whitespace_changes_bytes(self):
        import json
        obj = {"a": 1}
        compact = json.dumps(obj, separators=(",", ":"))
        pretty = json.dumps(obj, indent=2)
        self.assertNotEqual(
            compact.encode(), pretty.encode(),
            "JSON whitespace differences produce different proof bytes"
        )

    def test_tlv_is_deterministic(self):
        from envelope import build_proof
        p1 = build_proof("id", "alice", "d1", "hello", 100)
        p2 = build_proof("id", "alice", "d1", "hello", 100)
        self.assertEqual(p1, p2)


class TestTestVectors(unittest.TestCase):
    VECTORS_PATH = Path(__file__).parent / "test_vectors.json"

    def setUp(self):
        with open(self.VECTORS_PATH) as f:
            self.vectors = json.load(f)["vectors"]

    def test_all_vector_proof_hex_matches(self):
        for vec in self.vectors:
            with self.subTest(vec["id"]):
                inp = vec["input"]
                proof = build_proof(
                    inp["message_id"],
                    inp["identity"],
                    inp["sender_device_id"],
                    inp["body"],
                    inp["sent_at_unix"],
                )
                self.assertEqual(proof.hex(), vec["expected_proof_hex"], vec["id"])

    def test_all_vector_sha256_matches(self):
        for vec in self.vectors:
            with self.subTest(vec["id"]):
                inp = vec["input"]
                h = proof_sha256(
                    inp["message_id"],
                    inp["identity"],
                    inp["sender_device_id"],
                    inp["body"],
                    inp["sent_at_unix"],
                )
                self.assertEqual(h, vec["expected_proof_sha256"], vec["id"])

    def test_all_vectors_round_trip(self):
        for vec in self.vectors:
            with self.subTest(vec["id"]):
                inp = vec["input"]
                proof = build_proof(
                    inp["message_id"],
                    inp["identity"],
                    inp["sender_device_id"],
                    inp["body"],
                    inp["sent_at_unix"],
                )
                parsed = parse_proof(proof)
                self.assertEqual(parsed, inp)


if __name__ == "__main__":
    unittest.main()
