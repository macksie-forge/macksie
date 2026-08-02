# Macksie COM (E2EE Messaging) Protocol — Version 1

## 1 Overview

COM provides end-to-end encrypted messaging between Macksie identities. Messages
are encrypted on the sender's device before submission and can only be decrypted
by the intended recipient's device. The Core relays encrypted payloads but never
has access to plaintext.

### 1.1 Cryptographic Primitives

| Operation               | Algorithm                   |
|-------------------------|-----------------------------|
| Identity signing        | Ed25519                     |
| Key agreement (ECDH)    | X25519                      |
| Key derivation          | SHA-256(domain || shared_secret || ephemeral_public) |
| Symmetric encryption    | AES-256-GCM                 |

## 2 Key Exchange

Before encrypted communication can begin, both parties must have established trust via KIN authorization. Key exchange involves publishing and authorizing X25519 public keys.

### 2.1 Key Publication

Each identity publishes a signed `SignedKeyPublication` via:

```
POST /api/v1/com/key
```

```json
{
  "exchange_public_key_base64": "<base64 X25519 public key>",
  "device_id": "550e8400-e29b-41d4-a716-446655440000",
  "device_name": "Megadesk"
}
```

The publication is Ed25519-signed by the device's key and stored.

### 2.2 Key Lookup

To retrieve a peer's current X25519 public key, the node must first be authorized via KIN to request the capability `com.key.read` for the target identity.

```
GET /api/v1/com/key/{identity}
```

```json
{
  "identity": "scarlett.macksie.com",
  "exchange_public_key_base64": "<base64 X25519 public key>",
  "device_id": "9b1deb4d-3b7d-4bad-9bdd-2b0d7b3dcb6d",
  "device_name": "Pixel",
  "published_at_unix": 1700000000
}
```

## 3 E2EE Message Envelope

### 3.1 Encryption Procedure (Sender)

1. Look up the recipient's X25519 public key from the key exchange store.
2. Generate an **ephemeral** X25519 keypair (one-time use, never stored).
3. Compute the shared secret via X25519 ECDH:
   ```
   shared_secret = x25519(ephemeral_private, recipient_public)
   ```
4. Derive a 256-bit AES key via SHA-256:
   ```
   aes_key = SHA-256("macksie-e2ee-v1" || shared_secret || ephemeral_public)
   ```
5. Generate a random 96-bit nonce.
6. Encrypt the plaintext with AES-256-GCM:
   ```
   ciphertext, tag = aes_256_gcm_encrypt(aes_key, nonce, plaintext)
   ```
7. Construct the encrypted payload:
   ```json
   {
     "ephemeral_public_key": "<base64 X25519 ephemeral public key (32 bytes)>",
     "nonce": "<base64 96-bit nonce (12 bytes)>",
     "ciphertext": "<base64 AES-256-GCM output>",
     "tag": "<base64 GCM authentication tag (16 bytes)>"
   }
   ```
8. Submit a message whose `content_type` is `"application/vnd.macksie.e2ee"`
   and whose `body` contains the JSON-encoded `EncryptedPayload` below.
   The `content_type` lives on the **message envelope** (see
   `protocol/MESSAGING.md`), not inside the encrypted payload — this lets
   routers triage E2EE messages without decrypting them.

### 3.2 Decryption Procedure (Recipient)

1. Receive the message and check `content_type == "application/vnd.macksie.e2ee"`.
2. Parse `body` as an `EncryptedPayload` JSON object.
3. Load the local X25519 private key from `keys.json`.
4. Compute the shared secret via X25519 ECDH:
   ```
   shared_secret = x25519(local_private, ephemeral_public)
   ```
5. Derive the AES key via the same SHA-256 as the sender:
   ```
   aes_key = SHA-256("macksie-e2ee-v1" || shared_secret || ephemeral_public)
   ```
6. Decrypt with AES-256-GCM:
   ```
   plaintext = aes_256_gcm_decrypt(aes_key, nonce, ciphertext, tag)
   ```
7. If authentication fails, discard the message (tampered or wrong key).

### 3.3 EncryptedPayload Wire Format

The encrypted payload is the `body` of a message whose envelope
`content_type` is `"application/vnd.macksie.e2ee"`. The payload itself
carries no `content_type` — that lives one level up on the envelope.

```json
{
  "protocol_version": 1,
  "ephemeral_public_key": "BPbG9Mjp...2w==",
  "nonce": "7vBX6Lm1Ko0=",
  "ciphertext": "J3hG7f9s...dA==",
  "tag": "1a2b3c4d5e6f7890abcdef1234567890"
}
```

| Field                  | Type   | Description                                   |
|------------------------|--------|-----------------------------------------------|
| `protocol_version`     | u8     | Must be `1`.                                  |
| `ephemeral_public_key` | String | Base64-encoded 32-byte X25519 public key.     |
| `nonce`                | String | Base64-encoded 12-byte GCM nonce.             |
| `ciphertext`           | String | Base64-encoded AES-256-GCM ciphertext.        |
| `tag`                  | String | Base64-encoded 16-byte GCM authentication tag.|

### 3.4 Combined Body Format

When `content_type` is `"application/vnd.macksie.e2ee"`, the `body` field of
`SignedMessageRequest` or `StoredMessage` contains the above JSON as its
UTF-8 string representation.

## 4 Message Relay

### 4.1 Intra-Identity Relay (Same Identity, Different Device)

A sibling device encrypts a message for itself (using its own X25519 key looked
up from the key exchange store) and submits via the standard `POST
/api/v1/messages` with `content_type: "application/vnd.macksie.e2ee"`. The
receiving sibling decrypts locally after sync.

### 4.2 Inter-Identity Relay (Federation)

For cross-identity messages, the device asks its Core to relay via `POST
/api/v1/federation/send`. The `RelaySendRequest` body contains the
E2EE-encrypted payload as `body`; the sending Core relays it as a
`FederatedMessage` to the recipient's Core. The federation envelope uses
`content_type: "application/vnd.macksie.e2ee"` to signal that the body is an
encrypted payload.

## 5 API Routes

| Method | Path                           | Body                 | Description                         |
|--------|--------------------------------|----------------------|-------------------------------------|
| POST   | `/api/v1/com/key`              | PublishKeyRequest    | Publish this device's X25519 key.   |
| GET    | `/api/v1/com/key`              | —                    | List all published X25519 keys.     |
| GET    | `/api/v1/com/key/{identity}`   | —                    | Look up a specific identity's key.  |
| POST   | `/api/v1/com/messages`         | E2EEMessageSubmit    | Submit an E2EE message for relay.   |
| GET    | `/api/v1/com/messages`         | —                    | List received E2EE messages.        |

## 6 Security Considerations

1. **Perfect Forward Secrecy (PFS)**: Each message uses a fresh ephemeral X25519
   keypair. Compromise of a device's long-term X25519 key does not reveal past
   message contents.
2. **Deniability**: Ephemeral keys are generated per-message and never stored,
   so neither party can cryptographically prove the contents of a past message
   to a third party.
3. **Authentication**: The E2EE payload is wrapped in an Ed25519-signed message
   envelope (the `SignedMessageRequest`), which authenticates the sender's
   identity at the transport layer. The encryption itself authenticates via GCM.
4. **Replay Protection**: Message ID deduplication at the Core level prevents
   replay of encrypted payloads.
5. **Metadata Exposure**: The Core sees sender identity, recipient identity,
   timestamp, and message size, but never the plaintext.
6. **Key Compromise**: If a device's X25519 private key is compromised, all
   future messages to that device are readable. Rotate the key by publishing a
   new `SignedKeyPublication`.

## 7 Version History

| Version | Date       | Changes                              |
|---------|------------|--------------------------------------|
| 1       | 2026-07-30 | Initial specification.               |
| 1.1     | 2026-08-01 | Updated for identity-neutral architecture. |
| 1.2     | 2026-08-01 | Corrected E2EE wire format: `content_type` lives on the message envelope, not inside `EncryptedPayload` (matches `core/src/crypto.rs`). |
| 1.3     | 2026-08-01 | Capability registry: added com.key.read for key lookup. |
