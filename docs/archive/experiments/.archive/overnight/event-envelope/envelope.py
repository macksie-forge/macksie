"""
Macksie Event Envelope — canonical signed-event proof encoding.

Pure Python implementation using only the standard library. Provides
deterministic binary serialization for computing to-be-signed proof
bytes of a Macksie signed event.

Format (version 1):
  proof_bytes = magic(4) + version(1) + field_count(1) + fields[]
  envelope   = proof_bytes + signature(64)

  Each field:
    tag(1) + length(2 big-endian) + value(length bytes)

  Field tags for message events:
    1  message_id       (utf-8 string)
    2  identity         (utf-8 string)
    3  sender_device_id (utf-8 string)
    4  body             (utf-8 string)
    5  sent_at_unix     (u64 big-endian)

Why not JSON?
  JSON object key ordering is undefined per ECMA-404 / RFC 8259.
  Two implementations can produce semantically identical JSON objects
  with different byte representations (field order, whitespace,
  numeric precision, escape handling), yielding different proof bytes
  and thus broken signatures across implementations.

  This TLV (tag-length-value) framing guarantees that the same logical
  event always produces identical bytes, regardless of programming
  language, JSON library, or formatting choices.
"""

import hashlib
import struct

MAGIC = b"MKS1"
VERSION = 1

TAG_MESSAGE_ID = 1
TAG_IDENTITY = 2
TAG_SENDER_DEVICE_ID = 3
TAG_BODY = 4
TAG_SENT_AT_UNIX = 5

_FIELD_TAGS = [
    (TAG_MESSAGE_ID, "message_id"),
    (TAG_IDENTITY, "identity"),
    (TAG_SENDER_DEVICE_ID, "sender_device_id"),
    (TAG_BODY, "body"),
    (TAG_SENT_AT_UNIX, "sent_at_unix"),
]


class EncodeError(ValueError):
    pass


class DecodeError(ValueError):
    pass


def _encode_field(tag: int, value: bytes) -> bytes:
    if not (1 <= tag <= 255):
        raise EncodeError(f"tag out of range: {tag}")
    n = len(value)
    if n > 65535:
        raise EncodeError(f"field value too long ({n} bytes, max 65535)")
    return struct.pack("!BH", tag, n) + value


def _verify_field_count(count: int) -> None:
    if not (0 <= count <= 255):
        raise EncodeError(f"field count out of range: {count}")


def build_proof(
    message_id: str,
    identity: str,
    sender_device_id: str,
    body: str,
    sent_at_unix: int,
) -> bytes:
    if sent_at_unix < 0:
        raise EncodeError("sent_at_unix must be non-negative")
    if sent_at_unix > 0xFFFFFFFFFFFFFFFF:
        raise EncodeError(f"sent_at_unix exceeds u64 max: {sent_at_unix}")
    fields = [
        _encode_field(TAG_MESSAGE_ID, message_id.encode("utf-8")),
        _encode_field(TAG_IDENTITY, identity.encode("utf-8")),
        _encode_field(TAG_SENDER_DEVICE_ID, sender_device_id.encode("utf-8")),
        _encode_field(TAG_BODY, body.encode("utf-8")),
        _encode_field(TAG_SENT_AT_UNIX, struct.pack("!Q", sent_at_unix)),
    ]
    _verify_field_count(len(fields))
    header = MAGIC + struct.pack("!BB", VERSION, len(fields))
    return header + b"".join(fields)


def build_envelope(
    message_id: str,
    identity: str,
    sender_device_id: str,
    body: str,
    sent_at_unix: int,
    signature_bytes: bytes,
) -> bytes:
    if len(signature_bytes) != 64:
        raise EncodeError(f"signature must be 64 bytes, got {len(signature_bytes)}")
    return build_proof(message_id, identity, sender_device_id, body, sent_at_unix) + signature_bytes


def proof_sha256(
    message_id: str,
    identity: str,
    sender_device_id: str,
    body: str,
    sent_at_unix: int,
) -> str:
    return hashlib.sha256(
        build_proof(message_id, identity, sender_device_id, body, sent_at_unix)
    ).hexdigest()


def parse_proof(data: bytes) -> dict:
    if len(data) < 6:
        raise DecodeError(f"data too short ({len(data)} bytes, need at least 6)")
    if data[:4] != MAGIC:
        raise DecodeError(f"bad magic: {data[:4]!r}")
    version = data[4]
    if version != VERSION:
        raise DecodeError(f"unsupported version: {version}")
    field_count = data[5]
    pos = 6
    fields = {}
    tag_map = {tag: name for tag, name in _FIELD_TAGS}
    prev_tag = 0

    for _ in range(field_count):
        if pos + 3 > len(data):
            raise DecodeError(f"truncated field header at offset {pos}")
        tag = data[pos]
        if tag <= prev_tag:
            raise DecodeError(
                f"fields out of order: tag {tag} after tag {prev_tag}"
            )
        prev_tag = tag
        (field_len,) = struct.unpack("!H", data[pos + 1 : pos + 3])
        pos += 3
        if pos + field_len > len(data):
            raise DecodeError(f"truncated field value at offset {pos}")
        value = data[pos : pos + field_len]
        pos += field_len

        name = tag_map.get(tag)
        if name is None:
            raise DecodeError(f"unknown tag: {tag}")
        if name in fields:
            raise DecodeError(f"duplicate field: {name} (tag {tag})")

        if tag == TAG_SENT_AT_UNIX:
            if field_len != 8:
                raise DecodeError(f"sent_at_unix must be 8 bytes, got {field_len}")
            fields[name] = struct.unpack("!Q", value)[0]
        else:
            fields[name] = value.decode("utf-8")

    if pos != len(data):
        raise DecodeError(
            f"trailing data after proof: {len(data) - pos} byte(s) at offset {pos}"
        )

    return fields


def parse_envelope(data: bytes) -> tuple[dict, bytes]:
    if len(data) < 93:
        raise DecodeError(
            f"envelope too short: {len(data)} bytes, need at least 93"
        )
    proof = data[:-64]
    signature = data[-64:]
    fields = parse_proof(proof)
    return fields, signature
