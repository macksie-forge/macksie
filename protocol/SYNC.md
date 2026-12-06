# Macksie Synchronization Protocol — Version 1

## 1 Overview

The Macksie Synchronization Protocol enables same-identity multi-device sync.
When a user has multiple devices (e.g. a desktop and a phone), each running its
own Core under the same identity (e.g. `maxwell.macksie.com`), the sync
protocol keeps their message stores and trusted-device lists coherent.

This is distinct from federation (cross-identity messaging). Sync operates
between **sibling devices** — devices belonging to the same identity,
discovered via the Directory's multi-device registration endpoint.

## 2 Architecture

```
┌─────────────────────┐    ┌─────────────────────┐
│   Core A (desktop)   │    │   Core B (phone)     │
│                      │    │                      │
│  SiblingCache: ──────┼────┼── SiblingCache:      │
│  - phone: address    │    │  - desktop: address  │
│                      │    │                      │
│  MessageStore        │    │  MessageStore        │
│  PairingManager      │    │  PairingManager      │
└─────────┬───────────┘    └─────────┬────────────┘
          │                          │
          └──────────┬───────────────┘
                     │
            ┌────────▼────────┐
            │   Directory     │
            │  /api/v1/directory/{identity}/devices
            └─────────────────┘
```

Each Core:
1. Registers its address with the Directory (every 60 seconds).
2. Polls the Directory for all devices under its identity.
3. Caches the sibling list locally (excluding its own device_id).
4. Periodically pulls changes from each sibling (every 45 seconds).

## 3 Sibling Discovery

### 3.1 Directory Device List

```
GET /api/v1/directory/{identity}/devices
```

Response:

```json
[
  {
    "device_id": "550e8400-...",
    "address": "http://192.168.1.50:7332",
    "public_key": "<base64 Ed25519 public key>"
  },
  ...
]
```

### 3.2 Sibling Cache

Each Core maintains a `SiblingCache` that is refreshed on every Directory
registration cycle. The cache:

- Is initialized empty.
- Is replaced wholesale on each refresh.
- Excludes the local device's own `device_id`.
- Is used to authorize incoming sync-pull requests.

## 4 Sync Pull Protocol

### 4.1 SyncPullRequest

A signed request from a sibling device asking for new data:

```json
{
  "protocol_version": 1,
  "identity": "maxwell.macksie.com",
  "device_id": "550e8400-...",
  "since_unix": 1700000000,
  "signature": "<base64 Ed25519 signature>"
}
```

- `identity`: must match the receiving Core's identity.
- `device_id`: must be a known sibling (present in the SiblingCache).
- `since_unix`: return only messages with `accepted_at_unix > since_unix`.
- `signature`: Ed25519 signature of the canonical `SyncPullProof` JSON.

### 4.2 SyncPullResponse

```json
{
  "messages": [
    {
      "protocol_version": 1,
      "message_id": "...",
      "identity": "maxwell.macksie.com",
      "sender_device_id": "...",
      "body": "...",
      "sent_at_unix": 1700000000,
      "accepted_at_unix": 1700000005,
      "signature": "..."
    }
  ],
  "trusted_devices": [
    {
      "identity": "maxwell.macksie.com",
      "device_id": "...",
      "device_name": "macksie-phone",
      "device_type": "android",
      "public_key": "...",
      "paired_at_unix": 1700000000
    }
  ]
}
```

### 4.3 Verification

When a Core receives a `SyncPullRequest`:

1. Check that `request.identity` matches the Core's identity.
2. Look up the requesting `device_id` in the `SiblingCache`.
3. If not found, reject with "Unknown sibling device".
4. Decode the sibling's public key from the cache.
5. Verify the Ed25519 signature against the canonical proof bytes.
6. If verification fails, reject.

### 4.4 Response Construction

If verification succeeds, the Core returns:

- `messages`: `MessageStore::list_since(request.since_unix)` — messages with
  `accepted_at_unix > since_unix`.
- `trusted_devices`: `PairingManager::trusted_devices()` — the complete list.

## 5 Periodic Sync Loop

### 5.1 Scheduling

The sync loop (`sync::spawn_periodic_sync`) runs every 45 seconds
(`SYNC_INTERVAL`). It is spawned automatically when federation is configured.

### 5.2 Per-Sibling Sync

For each sibling in the cache:

1. Look up the last-synced timestamp for that sibling. Defaults to `0` (epoch)
   on first sync.
2. Build and sign a `SyncPullRequest` with the Core's own device keys.
3. POST the request to `{sibling.address}/api/v1/sync/pull`.
4. If the response is successful, parse the `SyncPullResponse`.
5. Call `MessageStore::merge(response.messages)` to add new messages.
6. Call `PairingManager::merge_trusted_devices(response.trusted_devices)`.
7. Update the last-synced timestamp to the current clock time.

### 5.3 Error Handling

If a sibling is unreachable or returns an error, the loop logs the error and
continues to the next sibling. The failed sibling's last-synced timestamp is
not updated, so it will be retried on the next cycle.

## 6 Message Deduplication

### 6.1 Merge Rules

`MessageStore::merge()` processes incoming messages:

```rust
for message in incoming:
    if message.message_id not in local_store:
        local_store.push(message)
        added += 1
```

Messages are keyed by `message_id` (UUIDv4). If a message with the same ID
already exists, it is silently skipped. No conflict resolution is needed —
messages are immutable once accepted.

### 6.2 Trusted Device Merging

`PairingManager::merge_trusted_devices()` uses last-write-wins:

```rust
for candidate in incoming:
    if candidate.device_id exists locally:
        if candidate.paired_at_unix > local.paired_at_unix:
            replace local with candidate
    else:
        append candidate
```

This handles:
- **New device pairing**: A device paired on one Core appears on all siblings.
- **Re-pairing**: If a device is re-paired, the newer `paired_at_unix` wins.

## 7 Data Flow Example

```
Time  Core A (desktop)              Core B (phone)              Directory
 │      │                              │                          │
 │      │   register address           │                          │
 │      │ ────────────────────────────►│                          │
 │      │                              │  register address         │
 │      │                              │ ───────────────────────► │
 │      │                              │                          │
 │      │  list_siblings               │                          │
 │      │ ◄───────────────────────────►│                          │
 │      │                              │                          │
 │      │  POST /api/v1/sync/pull      │                          │
 │      │  { signed, since_unix: 0 }   │                          │
 │      │ ──────────────────────────► │                          │
 │      │                              │── verify sibling key     │
 │      │  { messages: [...],          │                          │
 │      │    trusted_devices: [...] }   │                          │
 │      │ ◄────────────────────────── │                          │
 │      │                              │                          │
 │      │── merge messages             │                          │
 │      │── merge trusted devices      │                          │
 │      │                              │                          │
 │      │  POST /api/v1/sync/pull      │                          │
 │      │  { signed, since_unix: T }   │                          │
 │      │ ◄─────────────────────────► │                          │
 │      │                              │                          │
```

## 8 API Routes

| Method | Path                  | Body             | Description                      |
|--------|-----------------------|------------------|----------------------------------|
| POST   | `/api/v1/sync/pull`   | SyncPullRequest  | Pull messages since timestamp.   |

## 9 Security Considerations

1. **Sibling Authorization**: Sync requests are authorized against the sibling
   cache, not the trusted-device list. Siblings are other Cores of the same
   identity (learned from the Directory). Trusted devices are what the Core's
   owner has paired.
2. **Signature Verification**: Every sync pull request is Ed25519-signed and
   verified against the sibling's public key from the Directory.
3. **Deduplication**: Message IDs (UUIDv4) prevent duplicate storage. Trusted
   device merges use last-write-wins with `paired_at_unix`.
4. **Clock Skew**: The sync protocol relies on `accepted_at_unix` for
   incremental pulls. If sibling clocks are skewed, some messages may be
   missed or duplicated. The periodic retry loop mitigates this.
5. **Network**: Sync occurs over HTTP. v1 does not mandate TLS between
   sibling devices. A future version should require HTTPS.

## 10 Version History

| Version | Date       | Changes                             |
|---------|------------|-------------------------------------|
| 1       | 2026-07-29 | Initial specification.              |
| 1.1     | 2026-08-01 | Resolved §2/§5.1 internal inconsistency: code is 45s, §5.1 now matches §2. |
