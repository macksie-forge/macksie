# Macksie Device-Key Envelope v3

Status: implemented; real-host recovery drill remains a release gate.

## Purpose

`keys.json` contains one device's Ed25519 signing key and X25519 exchange
private key. Envelope v3 encrypts that payload once with a random 256-bit data
key, then wraps the data key independently for each permitted unlock method.
It does not merge identity, storage, content-access, or Kin recovery authority.

## File structure

- `version`: `3`
- `cipher`: `aes-256-gcm`
- `payload_nonce`: random 96-bit nonce
- `ciphertext`: authenticated encrypted v1 device-key payload
- `slots`: one to four unique wrapping slots

The payload uses `macksie-device-keys-v3` as authenticated data. Each slot
contains a unique identifier, a `platform` or `recovery` kind, fixed bounded
Argon2id parameters, independent salt and nonce, and an AES-256-GCM-wrapped
copy of the random data key. Slot identifier and kind are authenticated.

## Unlock methods

- `platform`: a random secret protected by Linux Secret Service or a
  non-exportable Android Keystore key;
- `recovery`: a user-held passphrase of at least twelve characters, kept
  separately from exported backups.

Environment-provided unlock material may try either slot for headless
recovery. Platform hosts request only the platform slot, preventing accidental
substitution between credential sources.

## Recovery and rotation

Enabling recovery unwraps the data key with the current platform slot and
adds or replaces one recovery slot. Restoring on a replacement device unwraps
with recovery, verifies the encrypted payload, and replaces only the platform
slot. The ciphertext, recovery slot, signing key, exchange key, and identity
remain unchanged.

Wrong secrets, duplicate slot identifiers or kinds, unknown slot types,
attacker-selected KDF costs, malformed lengths, slot tampering, and payload
tampering fail closed. The implementation accepts legacy plaintext v1 and
single-wrapper encrypted v2 files for compatibility, but explicit protection
and recovery operations write v3 atomically at owner-only permissions.

## Honest limits

Recovery cannot repair a forgotten recovery passphrase, a backup that predates
recovery enrollment, or compromised plaintext already obtained by another
party. It does not revoke copies, grant Kin capabilities, or make a platform
credential exportable.
