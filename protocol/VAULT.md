# Macksie Vault Protocol — Version 1

## 1 Overview

The Macksie Vault is a personal file storage system attached to each node. It
provides upload, download, listing, and content-verification services. Files
can be marked as **Private** (default, never leaves the identity's trusted
devices) or **Public** (eligible for public profile display and future tipping).

The Vault exposes two access paths:
- **Local**: unauthenticated access over loopback (trusted by virtue of being
  on the same machine).
- **Signed**: Ed25519-signed requests over LAN, authenticated against the
  node's trusted-device list.

Vault state (index, files, trusted-device list) is owned by the node. Core
exposes the protocol endpoints and enforces signatures but does not own the
identity or the storage.

## 2 Data Structures

### 2.1 StoredFile (Catalog Entry)

```json
{
  "file_id": "550e8400-e29b-41d4-a716-446655440000",
  "file_name": "notes.txt",
  "content_type": "text/plain",
  "size_bytes": 1024,
  "content_hash": "ab12cd34...",
  "visibility": "private",
  "uploaded_by_device_id": "550e8400-...",
  "uploaded_at_unix": 1700000000
}
```

| Field                  | Type   | Description                                    |
|------------------------|--------|------------------------------------------------|
| `file_id`              | String | UUIDv4 — unique identifier for the file.       |
| `file_name`            | String | Original filename. Must not be empty.           |
| `content_type`         | String | MIME type.                                     |
| `size_bytes`           | u64    | File size in bytes.                            |
| `content_hash`         | String | Hex-encoded SHA-256 digest of the file bytes.  |
| `visibility`           | String | Either "private" or "public".                  |
| `uploaded_by_device_id`| String | UUIDv4 of the device that uploaded the file.   |
| `uploaded_at_unix`     | u64    | Unix timestamp (seconds) of upload.            |

### 2.2 Vault Index (Disk Format)

Stored at `$STATE_DIR/vault_index.json`:

```json
{
  "files": [ ... ]
}
```

File bytes are stored on disk at `$STATE_DIR/vault_files/{file_id}` with UNIX
permissions `0o600`.

## 3 Visibility Levels

### 3.1 Private (Default)

- Files marked "private" are stored only in the local Vault.
- They are never shared outside the identity's own trusted devices.
- This is the default when `visibility` is omitted from an upload request.

### 3.2 Public

- Files marked "public" are eligible for display on the identity's public
  profile (the "Portrait" feature).
- They may carry future Treasury value blocks for tipping.
- v1 only stores the flag; public file serving is reserved for future versions.

## 4 Signed Request Types

### 4.1 FileListRequest

A signed request for the Vault file catalog:

```json
{
  "protocol_version": 1,
  "device_id": "550e8400-...",
  "requested_at_unix": 1700000000,
  "signature": "<base64 Ed25519 signature>"
}
```

Signed proof:

```json
{
  "protocol_version": 1,
  "device_id": "550e8400-...",
  "requested_at_unix": 1700000000
}
```

### 4.2 FileUploadRequest

A signed request uploading a file:

```json
{
  "protocol_version": 1,
  "device_id": "550e8400-...",
  "file_name": "notes.txt",
  "content_type": "text/plain",
  "content_hash": "ab12cd34...",
  "visibility": "private",
  "uploaded_at_unix": 1700000000,
  "content_base64": "<base64-encoded file bytes>",
  "signature": "<base64 Ed25519 signature>"
}
```

Signed proof:

```json
{
  "protocol_version": 1,
  "device_id": "550e8400-...",
  "file_name": "notes.txt",
  "content_type": "text/plain",
  "content_hash": "ab12cd34...",
  "visibility": "private",
  "uploaded_at_unix": 1700000000
}
```

The `content_hash` is the hex-encoded SHA-256 of the raw (decoded) file bytes.
The server decodes `content_base64`, recomputes SHA-256, and rejects if it does
not match `content_hash`.

### 4.3 FileDownloadRequest

A signed request to download a specific file:

```json
{
  "protocol_version": 1,
  "device_id": "550e8400-...",
  "file_id": "550e8400-...",
  "requested_at_unix": 1700000000,
  "signature": "<base64 Ed25519 signature>"
}
```

Signed proof:

```json
{
  "protocol_version": 1,
  "device_id": "550e8400-...",
  "file_id": "550e8400-...",
  "requested_at_unix": 1700000000
}
```

### 4.4 FileDownloadResponse

```json
{
  "file_name": "notes.txt",
  "content_type": "text/plain",
  "size_bytes": 1024,
  "content_base64": "<base64-encoded file bytes>"
}
```

### 4.5 LocalFileUpload (Unsigned)

Used from the local dashboard (loopback trust):

```json
{
  "file_name": "notes.txt",
  "content_type": "text/plain",
  "visibility": "private",
  "content_base64": "<base64-encoded file bytes>"
}
```

## 5 Replay Protection

Every signed Vault request is checked twice:

1. **Timestamp Freshness**: The `*_at_unix` field must be within 300 seconds
   (5 minutes) of the server's current clock. Implemented as:

   ```
   if abs(now - signed_at_unix) > 300: reject("outside the allowed window")
   ```

2. **Signature Nonce Cache**: The `accept_signed_request()` method maintains an
   in-memory `HashMap<String, u64>` of seen signatures. If a signature is
   already in the cache, the request is rejected as a replay. Stale entries
   older than 300 seconds are pruned on each check.

The in-memory cache resets on Core restart, but the 300-second freshness window
still bounds any replay opportunity.

## 6 Content Verification (SHA-256)

All file uploads are content-verified:

1. The client computes `SHA-256(file_bytes)` and encodes it as a hex string.
2. The client includes this hash in the `FileUploadRequest.content_hash` field.
3. The server decodes the base64 content, recomputes SHA-256, and compares.
4. If the hashes do not match, the upload is rejected.

SHA-256 was chosen over BLAKE3 because Android's built-in `MessageDigest` API
supports SHA-256 natively but not BLAKE3, allowing Android clients to verify
hashes without additional dependencies.

### 6.1 Local Upload Path

For local (loopback) uploads via `upload_file_local()`, the server does not
require a claimed hash — it computes the canonical hash internally from the
decoded bytes:

```rust
let content_hash = hex_encode(&Sha256::digest(bytes));
```

## 7 Upload/Download Flows

### 7.1 Local Upload (Loopback)

```
Client (local dashboard)              Core
         │                              │
         │  POST /api/v1/files          │
         │  { file_name, content_type,  │
         │    visibility, content_base64 } │
         │ ──────────────────────────► │
         │                              │── decode base64
         │                              │── compute SHA-256
         │                              │── save to vault_files/{file_id}
         │                              │── append to vault_index.json
         │  { StoredFile }              │
         │ ◄────────────────────────── │
```

### 7.2 Signed LAN Upload

```
Trusted Device                        Core
         │                              │
         │  POST /api/v1/files/upload   │
         │  { signed FileUploadRequest }│
         │ ──────────────────────────► │
         │                              │── find device in trusted list
         │                              │── verify Ed25519 signature
         │                              │── check replay protection
         │                              │── decode base64
         │                              │── verify SHA-256 matches claimed
         │                              │── save file
         │  { StoredFile }              │
         │ ◄────────────────────────── │
```

### 7.3 Signed LAN Download

```
Trusted Device                        Core
         │                              │
         │  POST /api/v1/files/download │
         │  { signed FileDownloadRequest }│
         │ ──────────────────────────► │
         │                              │── verify signature + replay check
         │                              │── read file from vault_files
         │  { FileDownloadResponse }    │
         │ ◄────────────────────────── │
```

## 8 API Routes

### 8.1 Local Router (127.0.0.1:7331)

| Method | Path                          | Body               | Description              |
|--------|-------------------------------|--------------------|--------------------------|
| GET    | `/api/v1/files`               | —                  | List all files.          |
| POST   | `/api/v1/files`               | LocalFileUpload    | Upload a file.           |
| GET    | `/api/v1/files/{file_id}/content` | —              | Download raw file bytes. |

### 8.2 LAN Router (0.0.0.0:7332)

| Method | Path                          | Body               | Description              |
|--------|-------------------------------|--------------------|--------------------------|
| POST   | `/api/v1/files/list`          | FileListRequest    | List files (signed).     |
| POST   | `/api/v1/files/upload`        | FileUploadRequest  | Upload file (signed).    |
| POST   | `/api/v1/files/download`      | FileDownloadRequest| Download file (signed).  |

## 9 Limits

| Limit              | Value    | Description                       |
|--------------------|----------|-----------------------------------|
| Max file size      | 50 MiB   | `MAX_FILE_BYTES = 50 * 1024 * 1024` |
| Max body size      | 14 MiB   | Axum's `DefaultBodyLimit`         |
| Replay window      | 300 s    | `REQUEST_FRESHNESS_SECONDS`       |

## 10 Security Considerations

1. **Replay Protection**: Signed requests use both a timestamp window and an
   in-memory signature cache. The cache is lost on restart, but the timestamp
   window prevents indefinite replay.
2. **Content Integrity**: SHA-256 verification ensures that a signed manifest
   cannot be replayed with different content.
3. **Trust Boundary**: The local router (`127.0.0.1:7331`) skips signing; access
   to the loopback interface is the proof of trust. The LAN router
   (`0.0.0.0:7332`) requires signed requests.
4. **File Permissions**: Vault files are stored with UNIX `0o600` permissions,
   readable only by the owning user.
5. **No Encryption at Rest**: v1 stores files as plain bytes on disk.
   Encryption at rest is reserved for a future protocol version.

## 11 Version History

| Version | Date       | Changes                                             |
|---------|------------|-----------------------------------------------------|
| 1       | 2026-07-29 | Initial specification.                              |
| 1.1     | 2026-08-01 | Corrected MAX_FILE_BYTES (50 MiB), node/Core split. |
