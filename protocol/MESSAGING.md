# Macksie Messaging Protocol — Version 1

## 1 Overview

The Macksie Messaging Protocol defines how authenticated messages are created,
signed, transmitted, stored, and relayed within and between identities. It
covers three transport paths:

1. **Local messaging**: a trusted device submits a signed message to its own
   Core over the loopback or LAN.
2. **Federation relay**: a trusted device asks its Core to relay a message to a
   different identity's Core via the Directory.
3. **Sync**: sibling devices of the same identity exchange message stores.

All messages are signed with Ed25519 and verified before acceptance. Once
accepted, messages are immutable and stored append-only.

## 2 Message Envelope

### 2.1 SignedMessageRequest

Submitted by a trusted device to its own Core for local storage:

```json
{
  "protocol_version": 1,
  "message_id": "550e8400-e29b-41d4-a716-446655440000",
  "identity": "maxwell.macksie.com",
  "sender_device_id": "550e8400-e29b-41d4-a716-446655440000",
  "body": "Hello from Macksie.",
  "sent_at_unix": 1700000000,
  "signature": "<base64 Ed25519 signature>"
}
```

| Field              | Type   | Description                                     |
|--------------------|--------|-------------------------------------------------|
| `protocol_version` | u8     | Must be `1`.                                    |
| `message_id`       | String | UUIDv4 — globally unique message identifier.    |
| `identity`         | String | Fully-qualified identity (e.g. `maxwell.macksie.com`). |
| `sender_device_id` | String | UUIDv4 of the sending device.                   |
| `body`             | String | UTF-8 message body. Max 64 KiB.                 |
| `sent_at_unix`     | u64    | Unix timestamp (seconds) when the message was composed. |
| `signature`        | String | Base64-encoded Ed25519 signature.               |

### 2.2 StoredMessage

The canonical storage format — identical to `SignedMessageRequest` plus an
`accepted_at_unix` field added by the accepting node:

```json
{
  "protocol_version": 1,
  "message_id": "550e8400-e29b-41d4-a716-446655440000",
  "identity": "maxwell.macksie.com",
  "sender_device_id": "550e8400-e29b-41d4-a716-446655440000",
  "body": "Hello from Macksie.",
  "content_type": "text/plain",
  "sent_at_unix": 1700000000,
  "accepted_at_unix": 1700000005,
  "signature": "<base64 Ed25519 signature>"
}
```

| Field              | Type   | Description                                     |
|--------------------|--------|-------------------------------------------------|
| `accepted_at_unix` | u64    | Unix timestamp (seconds) when the Core accepted the message. |

### 2.3 Federated Messages

A `FederatedMessage` (see `protocol/FEDERATION.md`) carries cross-identity
messages and is stored via `accept_federated()` with
`sender_device_id = "federation"`.

### 2.4 MessageProof

What is actually signed — not the full envelope, but a canonical JSON
serialization of the protocol fields:

```json
{
  "protocol_version": 1,
  "message_id": "550e8400-...",
  "identity": "maxwell.macksie.com",
  "sender_device_id": "550e8400-...",
  "body": "Hello from Macksie.",
  "content_type": "text/plain",
  "sent_at_unix": 1700000000
}
```

The signature covers these exact bytes (JSON without whitespace, produced by
`serde_json::to_vec`).

## 3 Signing and Verification

### 3.1 Signing (Device)

```python
proof = canonical_json({
    "protocol_version": 1,
    "message_id": message_id,
    "identity": identity,
    "sender_device_id": device_id,
    "body": body,
    "sent_at_unix": now
})
signature = ed25519_sign(proof, device_private_key)
```

### 3.2 Verification (Core)

1. Decode the sender's public key from the trusted-device list (base64 → 32
   bytes → `VerifyingKey`).
2. Decode the claimed signature (base64 → 64 bytes → `Signature`).
3. Recompute the canonical `MessageProof` JSON bytes.
4. Call `verifying_key.verify_strict(proof, signature)`.
5. If verification fails, reject with `"signature verification failed"`.

## 4 Acceptance Flow

### 4.1 Acceptance Rules

When a Core receives a `SignedMessageRequest`, it enforces in order:

1. `protocol_version` must be `1`.
2. `body` must not be empty (after trimming whitespace).
3. `body` must not exceed 64 384 bytes (64 KiB).
4. `message_id` must be a valid UUIDv4.
5. `sender_device_id` must be a valid UUIDv4.
6. `sender_device_id` must appear in the Core's trusted-device list.
7. The trusted device's `identity` must match the request's `identity`.
8. The Ed25519 signature must verify against the trusted device's public key.
9. `message_id` must not already exist in the store (deduplication).

If all checks pass, the message is stored with `accepted_at_unix` set to the
current server time.

### 4.2 Federated Acceptance

For federated messages arriving via `POST /api/v1/federation/messages`:

1. The receiving Core resolves the sender's public key from the Directory.
2. It verifies the `FederatedMessage` signature (see `protocol/FEDERATION.md`).
3. It calls `accept_federated()` which validates size, deduplication by
   `message_id`, and stores with `sender_device_id = "federation"`.

## 5 Message Storage

### 5.1 Disk Format

Messages are stored in `$STATE_DIR/messages.json`:

```json
{
  "messages": [
    {
      "protocol_version": 1,
      "message_id": "...",
      "identity": "...",
      "sender_device_id": "...",
      "body": "...",
      "sent_at_unix": 1700000000,
      "accepted_at_unix": 1700000005,
      "signature": "..."
    }
  ]
}
```

The file is written atomically (create + truncate) with UNIX permissions `0o600`.

### 5.2 Message Mutability

Once accepted, messages are **immutable and append-only**. There is no delete,
edit, or recall operation in v1. The `merge` operation (used by sync) only adds
messages whose `message_id` is not already present.

## 6 Federation Relay Protocol

### 6.1 Relay Flow

A trusted device relays a message to another identity's Core via its own Core:

```
Device ──(1)──→ Core A ──(2)──→ Directory ──(3)──→ Core B
```

1. The device sends a `RelaySendRequest` to its own Core (`POST /api/v1/federation/send`).
2. Core A verifies the device's signature, resolves Core B's address from the
   Directory, signs a new `FederatedMessage` with its own identity key, and
   sends it to Core B via `POST /api/v1/federation/messages`.
3. Core B resolves Core A's public key from the Directory, verifies the
   federated message signature, and stores it.

### 6.2 RelaySendRequest

```json
{
  "protocol_version": 1,
  "message_id": "550e8400-...",
  "sender_device_id": "550e8400-...",
  "to_identity": "scarlett.macksie.com",
  "body": "Hi Scarlett!",
  "sent_at_unix": 1700000000,
  "signature": "<base64 Ed25519 signature>"
}
```

Signed proof:

```json
{
  "protocol_version": 1,
  "message_id": "...",
  "sender_device_id": "...",
  "to_identity": "scarlett.macksie.com",
  "body": "Hi Scarlett!",
  "sent_at_unix": 1700000000
}
```

### 6.3 Verification of Relay Request

The receiving Core verifies the `RelaySendRequest` against the device's trusted
public key (same process as `SignedMessageRequest`).

## 7 Sync Protocol

### 7.1 SyncPullRequest

A sibling device asks another sibling for everything since a given timestamp:

```json
{
  "protocol_version": 1,
  "identity": "maxwell.macksie.com",
  "device_id": "550e8400-...",
  "since_unix": 1700000000,
  "signature": "<base64 Ed25519 signature>"
}
```

Signed proof:

```json
{
  "protocol_version": 1,
  "identity": "maxwell.macksie.com",
  "device_id": "550e8400-...",
  "since_unix": 1700000000
}
```

### 7.2 SyncPullResponse

```json
{
  "messages": [ ... ],
  "trusted_devices": [ ... ]
}
```

- `messages`: all `StoredMessage` entries with `accepted_at_unix > since_unix`.
- `trusted_devices`: the full list of trusted devices (for merging pairing state
  across devices).

### 7.3 Merge

The pulling device calls `MessageStore::merge(incoming)`, which:
1. For each incoming message, checks if its `message_id` already exists.
2. If not, appends it to the local store.
3. Saves the merged store to disk.

## 8 API Routes

| Method | Path                           | Body                  | Description                          |
|--------|--------------------------------|-----------------------|--------------------------------------|
| POST   | `/api/v1/messages`             | SignedMessageRequest  | Accept a message from a trusted device. |
| GET    | `/api/v1/messages`             | —                     | List all stored messages.            |
| POST   | `/api/v1/federation/messages`  | FederatedMessage      | Receive a federated message.         |
| POST   | `/api/v1/federation/send`      | RelaySendRequest      | Relay a message to another identity. |
| POST   | `/api/v1/sync/pull`            | SyncPullRequest       | Pull messages since timestamp.       |

## 9 Security Considerations

1. **Replay Protection**: Message-level deduplication uses `message_id` (UUIDv4).
   Duplicate submission of the same `message_id` is rejected.
2. **Size Limits**: All message bodies are capped at 64 KiB to prevent storage
   exhaustion.
3. **Trust Boundary**: Local API routes are bound to `127.0.0.1` and assume
   loopback trust. LAN routes authenticate via signed requests.
4. **Signature Verification**: All signatures use `verify_strict` which enforces
   that the public key is a valid, small-order-free Ed25519 point.
5. **Federated Message Trust**: The federation relay re-signs messages with the
   relaying Core's identity key, so the recipient verifies against the
   Directory's published key for the sender identity, not the originating
   device's key.

## 10 Version History

| Version | Date       | Changes                             |
|---------|------------|-------------------------------------|
| 1       | 2026-07-29 | Initial specification.              |
