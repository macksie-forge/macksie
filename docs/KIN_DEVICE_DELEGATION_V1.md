# Kin device delegation v1

Status: implementation contract  
Date: 2026-08-01

## Purpose

An identity root should normally remain offline. Daily Cores need independent,
rotatable signing keys without letting an attacker claim an identity merely by
inventing a new device ID. This protocol gives a daily device bounded authority
through an explicit signature from that identity's root.

This is per-identity authority. It is never a family key, payment key, recovery
share, public social graph, or permission to read another Ward's data. Dame is
outside this protocol and receives no key or authority from it.

## Device delegation object

`DeviceDelegationV1` is serialized as canonical compact JSON in exactly this
field order before Ed25519 signing:

```text
protocol_version                 = 1
delegation_id                    = UUID
identity                         = canonical lowercase DNS identity
device_id                        = 1-128 safe ASCII characters
device_signing_public_key_base64 = exactly 32 Ed25519 bytes
key_epoch                        = positive integer
purposes                         = sorted, unique bounded purpose names
not_before_unix                  = inclusive
expires_at_unix                  = exclusive
issued_at_unix                   = within the validity interval
```

The wire object adds `root_signature_base64`, an Ed25519 signature over those
fields. The initial allowed purposes are:

- `beacon.sign`
- `directory.list-siblings`
- `directory.register`
- `federation.sign`
- `kin.sign`

Unknown purposes fail closed. Directory registration requires the two
Directory purposes; a verifier must still check the purpose required by the
specific operation. A purpose never bypasses Kin resource, audience, device,
time, constraint, or relationship authorization.

Validity is bounded to at most 90 days. Renewal creates a new delegation. A
higher key epoch is required when the signing key for an existing device ID
changes. Reusing an epoch with different signed content fails closed.

## Directory registration v3

A v3 registration carries:

1. the HTTPS endpoint and normalized TLS certificate fingerprint;
2. the device's public signing key;
3. its complete `DeviceDelegationV1`;
4. a fresh registration timestamp; and
5. the device signature over the entire registration, including delegation.

Directory verifies, in order:

1. canonical identity, device ID, address, pin, key, and bounded sizes;
2. the identity root against its operator-provisioned public trust file;
3. the root signature and exact identity/device/key binding;
4. required purposes, validity interval, and epoch monotonicity;
5. registration freshness and rollback protection; and
6. the registration signature using the delegated device key.

The Directory stores and returns the delegation as public verification
evidence. It never stores a root private key, device private key, recovery
material, relationships, messages, grants, content, or Dame state.

## Revocation object

`DeviceDelegationRevocationV1` is root-signed canonical compact JSON:

```text
protocol_version = 1
revocation_id     = UUID
identity
delegation_id
device_id
key_epoch
revoked_at_unix
reason_code       = lost | replaced | compromised | retired | policy
```

A valid revocation immediately prevents future Directory registration and
sibling listing by that delegation. It is also a signed continuity event so
peers can reject future Kin, federation, and Beacon objects from the revoked
key after learning the revocation. Revocation cannot erase messages or content
already received while authority was valid.

Directory revocation ingestion must require the root signature, freshness,
idempotent replay behavior, and durable atomic persistence. Unknown delegation
IDs may be recorded as preventive tombstones. A revocation event never grants
replacement authority.

## Root handling and provisioning

- Daily Core accepts a pre-issued delegation plus its matching device private
  key. It does not need or request the root private key.
- A separate offline ceremony creates or renews delegations and revocations.
- Root private material never enters Directory, public web, Android logs,
  command-line arguments, online AI, or release artifacts.
- Recovery authorizes an explicit root rotation and device revocations; it does
  not reveal an old daily key.
- Initial production root provisioning remains an operator-reviewed public-key
  action. Automatic root rotation requires a separately reviewed transition
  proof and is outside v1.

## Safe migration

Directory v2 remains a temporary compatibility form only when the registering
key exactly equals the operator-provisioned identity root. It cannot introduce
an independent device key and its endpoint lease still expires after 15
minutes. A distinct daily key requires v3 delegation.

Disposable isolated labs may explicitly use v2 TOFU. Production never uses
TOFU, and v3 never infers a root from the device's own claim.

Rollout order:

1. back up and provision the identity root public key;
2. issue a bounded delegation offline for each daily device;
3. install only the delegation and matching daily private key;
4. register through v3 and prove sibling discovery;
5. revoke the legacy root-as-device registration; and
6. retain signed rotation, expiry, offline, and recovery evidence.

## Required interoperation evidence

Completion requires fixed JSON/signature vectors plus tests proving:

- two devices with different delegated keys register under one identity;
- an undelegated device and a delegation signed by another identity fail;
- changing identity, device ID, public key, purposes, epoch, or validity breaks
  verification;
- an expired, not-yet-valid, rolled-back, or revoked delegation fails;
- same-epoch conflicting renewal fails and higher-epoch rotation succeeds;
- persisted Directory state is reverified against root trust at startup;
- sibling listing verifies the requesting delegated key and required purpose;
- a captured registration cannot roll an address or TLS pin backward;
- no root private key appears in Core state, Directory state, logs, or API
  responses; and
- Maxwell and Scarlett's independent identities never share a root.
