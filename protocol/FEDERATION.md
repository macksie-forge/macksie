# Macksie Federation Protocol — Version 1

## 1 Overview

The Macksie Federation Protocol enables cross-identity messaging between
separate identities (e.g. `maxwell.macksie.com` → `scarlett.macksie.com`).
It relies on the **Macksie Directory** as a public registry for identity
resolution and public key distribution.

Federation is an optional feature. It is enabled only when both
`directory_url` and `public_address` are configured in `core.json`.

## 2 Architecture

```
┌──────────────┐     ┌──────────────┐     ┌──────────────┐
│  Trusted     │     │  Core A      │     │  Directory   │
│  Device      │     │  (sender)    │     │              │
│  (phone)     │     │              │     │              │
└──────┬───────┘     └──────┬───────┘     └──────┬───────┘
       │                    │                     │
       │  1. RelaySendReq   │                     │
       │ ─────────────────► │                     │
       │                    │  2. resolve(B)      │
       │                    │ ──────────────────► │
       │                    │  3. address + key   │
       │                    │ ◄────────────────── │
       │                    │                     │
       │                    │  4. FederatedMessage│
       │                    │ ──────────────────► │
       │                    │     Core B           │
       │                    │                     │
       │                    │  5. resolve(A)      │
       │                    │ ◄────────────────── │
       │                    │  6. verify sig      │
       │                    │  7. store message   │
```

## 3 Directory Service

### 3.1 Directory Entry Schema

```json
{
  "address": "http://192.168.1.50:7332",
  "public_key": "<base64 Ed25519 public key>"
}
```

| Field        | Type   | Description                                      |
|--------------|--------|--------------------------------------------------|
| `address`    | String | The Core's externally-reachable base URL.         |
| `public_key` | String | Base64-encoded 32-byte Ed25519 public key.        |

### 3.2 Sibling Device Schema

```json
{
  "device_id": "550e8400-...",
  "address": "http://192.168.1.50:7332",
  "public_key": "<base64 Ed25519 public key>"
}
```

| Field       | Type   | Description                                      |
|-------------|--------|--------------------------------------------------|
| `device_id` | String | UUIDv4 of the sibling device.                     |
| `address`   | String | The sibling device's reachable URL.               |
| `public_key`| String | Base64-encoded Ed25519 public key for this device.|

### 3.3 Identity Resolution

```
GET /api/v1/directory/{identity}
```

- Returns `200` with a `DirectoryEntry` JSON body if the identity is registered.
- Returns `404` if the identity has never registered.
- Returns `4xx`/`5xx` on other errors.

### 3.4 Multi-Device Listing

```
GET /api/v1/directory/{identity}/devices
```

- Returns `200` with a JSON array of `SiblingDevice` objects.
- Used by the sync protocol, not federation directly.

## 4 Directory Registration

### 4.1 Registration Request

```
PUT /api/v1/directory/{identity}
```

```json
{
  "protocol_version": 1,
  "identity": "maxwell.macksie.com",
  "device_id": "550e8400-...",
  "address": "http://192.168.1.50:7332",
  "public_key": "<base64 Ed25519 public key>",
  "registered_at_unix": 1700000000,
  "signature": "<base64 Ed25519 signature>"
}
```

### 4.2 Registration Proof (signed fields)

```json
{
  "protocol_version": 1,
  "identity": "maxwell.macksie.com",
  "device_id": "550e8400-...",
  "address": "http://192.168.1.50:7332",
  "public_key": "<base64 Ed25519 public key>",
  "registered_at_unix": 1700000000
}
```

### 4.3 Registration Flow

1. Core constructs the `RegistrationProof` JSON bytes.
2. Core signs the bytes with its Ed25519 device key.
3. Core sends the `RegistrationRequest` (including the signature) to the
   Directory via PUT.
4. The Directory verifies the signature against the provided `public_key`.
5. If valid, the Directory stores or updates the entry.
6. The Directory should also verify that no other identity has claimed the
   same `public_key` (TOFU binding).

### 4.4 Periodic Refresh

Registration is repeated every 60 seconds (`DIRECTORY_REFRESH_INTERVAL`) in a
background task spawned by `lib.rs::spawn_directory_registration`. This ensures
the Directory has a current address even if the device's IP changes.

## 5 Cross-Identity Message Relay

### 5.1 RelaySendRequest (Device → Own Core)

A trusted device asks its Core to relay a message to another identity:

```
POST /api/v1/federation/send
```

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

The Core verifies this request against the device's trusted public key as
stored in the Core's trusted-device list.

### 5.2 FederatedMessage (Core → Core)

After verification, the relaying Core signs a new `FederatedMessage` with its
own identity key and sends it directly to the recipient Core:

```
POST {recipient_address}/api/v1/federation/messages
```

```json
{
  "protocol_version": 1,
  "message_id": "550e8400-...",
  "from_identity": "maxwell.macksie.com",
  "to_identity": "scarlett.macksie.com",
  "body": "Hi Scarlett!",
  "sent_at_unix": 1700000000,
  "signature": "<base64 Ed25519 signature>"
}
```

### 5.3 FederatedMessageProof (signed fields)

```json
{
  "protocol_version": 1,
  "message_id": "550e8400-...",
  "from_identity": "maxwell.macksie.com",
  "to_identity": "scarlett.macksie.com",
  "body": "Hi Scarlett!",
  "sent_at_unix": 1700000000
}
```

### 5.4 Federated Message Reception

When Core B receives a `FederatedMessage`:

1. Verify `message.to_identity` matches Core B's own identity. Reject if not.
2. Ensure federation is configured (`CoreConfig.federation` is Some).
3. Resolve the sender's public key from the Directory:
   `GET /api/v1/directory/{message.from_identity}`.
4. If the sender identity is not registered, reject.
5. Verify the Ed25519 signature:
   - Decode the resolved public key (base64 → 32 bytes → `VerifyingKey`).
   - Decode the message signature (base64 → 64 bytes → `Signature`).
   - Recompute the canonical `FederatedMessageProof` JSON bytes.
   - Call `verify_strict(proof, signature)`.
6. If verification succeeds, call `MessageStore::accept_federated()`:
   - Validates body is non-empty and ≤ 64 KiB.
   - Validates `message_id` is a valid UUIDv4.
   - Deduplicates by `message_id`.
   - Stores with `sender_device_id = "federation"`.

## 6 Public Key Verification

### 6.1 Sender Key Resolution

```
Client → Core A:     Verify against Core A's trusted-device list (local pairing)
Core A → Directory:  Resolve Core B's public key
Core A → Core B:     FederatedMessage signed with Core A's identity key
Core B → Directory:  Resolve Core A's public key to verify the message
```

### 6.2 Verification Steps

All Ed25519 verifications follow the same process:

1. Decode the base64 public key → 32 bytes.
2. Construct `VerifyingKey::from_bytes(&bytes)`.
3. Decode the base64 signature → 64 bytes.
4. Construct `Signature::from_slice(&bytes)`.
5. Serialize the proof struct to canonical JSON bytes.
6. Call `verifying_key.verify_strict(&proof, &signature)`.

### 6.3 Important: Two Key Domains

| Key              | Where stored              | What it signs                              |
|------------------|---------------------------|--------------------------------------------|
| Device key       | Core's `keys.json`        | Messages, sync requests, Vault requests, registration |
| Device public key| Directory + trusted list  | Verification counterpart                   |

The relaying Core signs the outgoing `FederatedMessage` with its own identity
key (the key registered with the Directory), **not** with the originating
device's key. This means the recipient always verifies against the
Directory-published key of the sender identity.

## 7 Limits

| Limit                          | Value    | Description                        |
|--------------------------------|----------|------------------------------------|
| Max federated message body     | 64 KiB   | `MAX_FEDERATED_MESSAGE_BYTES`      |
| Directory registration refresh | 60 s     | `DIRECTORY_REFRESH_INTERVAL`       |

## 8 API Routes

| Method | Path                          | Body                  | Description                          |
|--------|-------------------------------|-----------------------|--------------------------------------|
| PUT    | `/api/v1/directory/{identity}`| RegistrationRequest   | Register/refresh device address.     |
| GET    | `/api/v1/directory/{identity}`| —                     | Resolve identity → address + key.    |
| GET    | `/api/v1/directory/{identity}/devices` | —            | List all sibling devices.            |
| POST   | `/api/v1/federation/send`     | RelaySendRequest      | Device-initiated federation relay.   |
| POST   | `/api/v1/federation/messages` | FederatedMessage      | Receive federated message.           |

## 9 Security Considerations

1. **TOFU**: The Directory binds an identity to a public key on first
   registration (trust-on-first-use). No external PKI is required.
2. **Replay Protection**: Federated messages are deduplicated by `message_id`
   (UUIDv4). The same message delivered twice is rejected.
3. **Spoofing Prevention**: A relaying Core signs with its own identity key.
   The recipient verifies against the Directory. An attacker cannot spoof
   `from_identity` without controlling the corresponding private key.
4. **Directory Trust**: The Directory is a trusted third party for identity
   resolution. If the Directory is compromised, an attacker could return a
   wrong public key. Future versions should support key pinning or a
   transparency log.
5. **No TLS Requirement**: v1 does not mandate HTTPS for federation. Messages
   and keys are transmitted in plaintext over HTTP. A production deployment
   should use TLS.
6. **De-registration**: v1 has no explicit de-registration. Entries are
   effectively soft-state (refreshed every 60 seconds). A device that stops
   refreshing will eventually be stale.

## 10 Version History

| Version | Date       | Changes                             |
|---------|------------|-------------------------------------|
| 1       | 2026-07-29 | Initial specification.              |
| 1.1     | 2026-08-01 | Resolved §5.4 internal inconsistency: "Node" → "Core" to match rest of spec and `core/src/federation.rs`. |
