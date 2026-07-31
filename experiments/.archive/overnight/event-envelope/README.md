# Macksie Event Envelope

Canonical signed-event proof encoding for Macksie. Uses explicit
tag-length-value (TLV) framing instead of JSON object serialization.

## Why not JSON?

Every Macksie signed event currently constructs to-be-signed bytes via
`serde_json::to_vec` on a serde-derived struct. This is fragile across
implementations because:

| Problem | Why it breaks signatures |
|---------|------------------------|
| **Key order** | JSON object keys are unordered per RFC 8259 §4. Two libraries may emit `{"a":1,"b":2}` vs `{"b":2,"a":1}`, producing different proof bytes. serde happens to follow struct field order, but *nothing guarantees* that a Python, Kotlin, or JS implementation serializing the same logical object will choose the same order. |
| **Whitespace** | `{"a":1}` and `{\n  "a": 1\n}` are semantically identical JSON but produce different byte sequences. |
| **Numeric precision** | `1` vs `1.0` vs `1.000` are semantically identical in JSON but differ as bytes. Integers ≥ 2⁵³ lose precision in some JSON implementations. |
| **String escaping** | `"\n"` vs `"\\n"` vs `"\u000a"` are semantically identical but differ as bytes. |
| **Floating point** | serde_json serializes `u64` as a JSON number, but JSON parsers in other languages may round-trip large integers differently. |

A TLV format eliminates all of these ambiguities: the field tag,
length, and value are always written in exactly one way. There is
no whitespace, no escaping, no ordering choice.

## Wire Format (v1)

```
proof_bytes:
  bytes 0-3:   magic "MKS1" (4 bytes)
  byte 4:      version (0x01)
  byte 5:      field_count (1 byte, number of fields)
  bytes 6...:  fields[], each:
    byte 0:      tag (1 byte, field identifier)
    bytes 1-2:   length (2 bytes, big-endian)
    bytes 3...:  value (exactly `length` bytes)

envelope_bytes:
  proof_bytes (variable)
  signature (64 bytes, Ed25519)
```

### Field tags

| Tag | Field            | Type    | Encoding            |
|-----|------------------|---------|---------------------|
| 1   | message_id       | string  | UTF-8 bytes         |
| 2   | identity         | string  | UTF-8 bytes         |
| 3   | sender_device_id | string  | UTF-8 bytes         |
| 4   | body             | string  | UTF-8 bytes         |
| 5   | sent_at_unix     | integer | u64 big-endian      |

Fields MUST appear in tag order (1, 2, 3, 4, 5). This is part of the
canonical form — no implementation may reorder them.

## Test vectors

`test_vectors.json` contains known inputs with pre-computed proof
hex and SHA-256(proof). Use them to verify any reimplementation:

```
# Python (reference)
python3 -m unittest test_envelope.py

# Rust (cross-language verification)
cd verify && cargo run
```

To add Ed25519 test vectors, include `signing_key_base64` (the
32-byte public key, base64-encoded) and `expected_signature_hex`
(the 64-byte Ed25519 signature over the proof bytes, hex-encoded).

## Files

| File | Purpose |
|------|---------|
| `envelope.py` | Reference implementation (Python stdlib) |
| `test_envelope.py` | Tests + test-vector verification |
| `test_vectors.json` | Published test vectors (no Ed25519 deps needed to cross-check) |
| `verify/` | Rust program for cross-language Ed25519 verification |
