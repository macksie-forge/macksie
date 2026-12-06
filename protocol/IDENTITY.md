# Macksie Identity Protocol — Version 1

## 1 Overview

The Macksie Identity Protocol defines how a user identity is created, stored,
and used throughout the system. Each identity is a human-readable string in the
form `<username>.macksie.com` and is backed by a per-device Ed25519 signing key.
Identities are self-sovereign: there is no central authority that issues them,
and every device generates its own cryptographic material locally.

## 2 Identity Format

### 2.1 String Representation

```
<username> "." "macksie" "." <domain>
```

- `username` — the local UNIX username of the device's primary user (e.g.
  `maxwell`).
- `domain` — `com` for the production federation; `local` for offline starter
  identities that have not yet been registered with the Directory.

Starter identities are written as `<username>.macksie.local` and are intended
for initial setup before federation is configured. Once a Directory is
available and the identity is registered, the domain portion is expected to
become `com` (or another TLD).

### 2.2 Identity JSON Structure

Stored on disk at `$STATE_DIR/identity.json`:

```json
{
  "identity": "maxwell.macksie.com",
  "node_name": "megadesk",
  "display_name": "Maxwell"
}
```

Fields:

| Field          | Type   | Description                                          |
|----------------|--------|------------------------------------------------------|
| `identity`     | String | The fully-qualified identity string.                  |
| `node_name`    | String | The device's hostname (from `/etc/hostname`).        |
| `display_name` | String | The user's display name (defaults to `$USER`).       |

### 2.3 Bootstrapping

On first run, the node creates `identity.json` automatically if it does not exist:

```
identity = format!("{username}.macksie.local")
node_name = read("/etc/hostname") or "macksie-device"
display_name = username
```

Identity creation is a **node-level** operation — it happens in the device's
own state directory, not in Core. Core is an identity-neutral protocol engine
that serves whichever identity the node configures.

The `local` TLD signals that this identity has not yet been registered with a
Directory. When federation is configured, the identity is expected to be
manually updated to use the production domain.

## 3 Key Generation

### 3.1 Algorithm

Keys use **Ed25519** (Edwards-curve Digital Signature Algorithm, Curve25519).
The implementation uses `ed25519-dalek` for signing and verification.

### 3.2 Key File

Stored on disk at `$STATE_DIR/keys.json`:

```json
{
  "version": 1,
  "algorithm": "ed25519",
  "private_key": "<base64-encoded 32-byte seed>"
}
```

| Field         | Type   | Description                                       |
|---------------|--------|---------------------------------------------------|
| `version`     | u8     | Key format version (must be `1`).                  |
| `algorithm`   | String | Algorithm identifier (must be `"ed25519"`).        |
| `private_key` | String | Base64-encoded 32-byte Ed25519 seed (secret key). |

### 3.3 Key Lifecycle

1. **Generation**: On first run, `SigningKey::generate()` via `getrandom` (syscall-based CSPRNG) produces a fresh 32-byte seed.
2. **Storage**: The seed is written to `keys.json` with UNIX permissions `0o600` (owner read/write only).
3. **Loading**: On subsequent runs, the seed is read, decoded, and used to reconstruct the `SigningKey`.
4. **Public Key**: Derived from the signing key via `VerifyingKey::from(&SigningKey)` and exported as base64.

### 3.4 Signing Interface

```rust
pub fn sign_base64(&self, message: &[u8]) -> String
pub fn public_key_base64(&self) -> String
```

- `sign_base64`: signs arbitrary bytes with Ed25519, returns base64-encoded 64-byte signature.
- `public_key_base64`: returns base64-encoded 32-byte verifying key.

## 4 Device Registration

### 4.1 Device Identity

Each device has its own persistent identity stored at `$STATE_DIR/device.json`:

```json
{
  "device_id": "550e8400-e29b-41d4-a716-446655440000",
  "device_name": "megadesk",
  "device_type": "linux-desktop"
}
```

| Field         | Type   | Description                                      |
|---------------|--------|--------------------------------------------------|
| `device_id`   | UUIDv4 | Universally unique identifier for this device.    |
| `device_name` | String | Hostname or user-assigned name.                   |
| `device_type` | String | Device category (e.g. `"linux-desktop"`, `"android"`). |

### 4.2 Pairing (Trust-on-First-Use)

Pairing is done via a short-code challenge-response protocol (see
`protocol/MESSAGING.md` for the pairing flow). The result is a record in the
Core's `trusted_devices.json`:

```json
{
  "identity": "maxwell.macksie.com",
  "device_id": "550e8400-e29b-41d4-a716-446655440000",
  "device_name": "macksie-phone",
  "device_type": "android",
  "public_key": "<base64 Ed25519 public key>",
  "paired_at_unix": 1700000000
}
```

Once paired, a device can:
- Submit signed messages to the Core for storage.
- Submit relay requests for outbound federation.
- List, upload, and download Vault files (over LAN).
- Participate in same-identity multi-device sync.

## 5 Identity Lifecycle

### 5.1 States

```
UNINITIALIZED → STARTER → REGISTERED
```

- **UNINITIALIZED**: No `identity.json` exists. Created on first `load_identity()`.
- **STARTER**: Identity is `<username>.macksie.local`. Local-only operation.
- **REGISTERED**: Identity is `<username>.macksie.com` (or another domain).
  Federation is configured; device is registered with the Directory.

### 5.2 Directory Registration

When a `directory_url` and `public_address` are configured in the node's
`core.json`, the device registers with the Directory every 60 seconds:

```
PUT /api/v1/directory/{identity}
```

Request body (see `protocol/FEDERATION.md` for schema):

```json
{
  "protocol_version": 1,
  "identity": "maxwell.macksie.com",
  "device_id": "550e8400-...",
  "address": "http://192.168.1.50:7332",
  "public_key": "<base64 Ed25519 public key>",
  "registered_at_unix": 1700000000,
  "signature": "<base64 Ed25519 signature of registration proof>"
}
```

### 5.3 Periodic Refresh

The registration loop (`lib.rs::spawn_directory_registration`) runs
indefinitely every 60 seconds. Each iteration:
1. Re-registers this node's identity and address with the Directory.
2. Refreshes the sibling cache by calling `GET /api/v1/directory/{identity}/devices`.

Registration is a **node-level** activity — the node registers its own
identity with the Directory. Core exposes the Directory endpoints and serves
the registration data, but does not own the identity.

### 5.4 Identity Directory API

| Method | Path                                             | Description                    |
|--------|--------------------------------------------------|--------------------------------|
| PUT    | `/api/v1/directory/{identity}`                   | Register/refresh device.       |
| GET    | `/api/v1/directory/{identity}`                   | Resolve identity → address+key.|
| GET    | `/api/v1/directory/{identity}/devices`           | List all devices for identity. |

## 6 Security Considerations

1. **Key Compromise**: The Ed25519 seed is the root of trust for an identity. It
   is stored with `0o600` permissions on UNIX and should never be transmitted.
2. **Local TLD**: Starter identities using `.macksie.local` are not
   globally resolvable and cannot participate in federation. They live on the
   node until the owner registers them with a Directory.
3. **Device ID Uniqueness**: Device IDs are UUIDv4 — collision-resistant by
   design.
4. **Pairing Trust**: Pairing is trust-on-first-use (TOFU). The short code
   (6 digits, 300-second TTL) limits the window for MITM during initial
   pairing.
5. **No Key Rotation**: v1 does not implement key rotation. A key compromise
   requires manual regeneration of all device state.

## 7 Version History

| Version | Date       | Changes                                             |
|---------|------------|-----------------------------------------------------|
| 1       | 2026-07-29 | Initial specification.                              |
| 1.1     | 2026-08-01 | Clarified `.local` starter bootstrap, node/Core split. |
