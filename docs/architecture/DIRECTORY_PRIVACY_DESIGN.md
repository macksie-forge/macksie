# Directory Privacy and Availability Hardening (M-07)

**Author:** Qwen (coordinating)
**Date:** 2026-08-01
**Status:** Design draft for review
**Depends on:** H-03 (private discovery), H-05 (identity-neutral boundary)

---

## 1. Problem statement

The current Directory server is a centralized registry where identities
publish their current addresses and signed key-exchange publications.
Two problems:

1. **Privacy**: the Directory currently stores every registered
   identity's full named identifier, device list, and last-seen
   timestamp. A Directory operator (or anyone who compromises it) can
   enumerate the entire network, correlate device movements over time,
   and distinguish protected accounts by their activity patterns.

2. **Availability**: the current implementation treats the Directory
   as required infrastructure. When it is unreachable, new
   relationships cannot be established and key rotation cannot
   propagate. Peers who already know each other should still be able
   to communicate through cached/known routes.

v1.0 must satisfy both: the Directory becomes **opt-in and
signed-metadata-only**, and existing trusted peers remain operational
during Directory outage.

---

## 2. Design goals

| Goal | Mechanism |
|---|---|
| Private identities never appear in the Directory | Opt-in publish; protected accounts default to opt-out |
| Stale entries expire | TTL + signed expiration timestamp; clients ignore expired entries |
| Poisoned entries fail verification | Every entry is Ed25519-signed by the publishing identity's device key; Directory cannot forge |
| Existing relationships work during outage | Peer cache with signed, timestamped entries; mesh relay for reachable peers |
| Directory cannot correlate device movements | Rotating publication IDs per epoch; Directory sees only one signed blob per identity per epoch |

---

## 3. Threat model

### Attacker A: Directory operator (honest-but-curious)

- Can read every record the Directory stores.
- Can observe request timing and source IP.
- Cannot forge signatures (does not hold identity keys).

**Mitigations:**

- Only identities that explicitly opt in publish records.
- Protected accounts (e.g. Scarlett) never publish; their relationships
  and keys are discovered only through direct pairing.
- Published records use rotating `publication_id` per epoch (e.g. daily)
  so the Directory cannot link records across epochs without the
  identity's cooperation.
- Clients batch Directory updates at randomized intervals (jitter ±30%)
  to resist timing correlation.

### Attacker B: network observer watching Directory traffic

- Sees HTTPS traffic to the Directory host.
- Sees source IPs and timing.

**Mitigations:**

- TLS 1.3 with certificate pinning learned during pairing.
- Requests are padded to uniform sizes (small / medium / large buckets).
- No identity string in the URL path — use opaque `publication_id`.

### Attacker C: malicious peer injecting poisoned entries

- Tries to publish a record claiming to be Maxwell with a fake key.

**Mitigations:**

- Every record is signed by the identity's device signing key.
- Clients verify the signature before trusting any Directory response.
- Signature mismatches are logged and the record is discarded.

### Attacker D: Directory outage (network failure, server crash, censorship)

- Clients cannot reach the Directory.

**Mitigations:**

- Clients cache the last verified record for each known peer with its
  signed expiration timestamp.
- Cached records are used for routing until they expire.
- Mesh relay carries messages for peers reachable through an
  intermediate node, independent of the Directory.
- New relationships cannot be established during outage (acceptable;
  this is a rare edge case and honest-state reporting surfaces it).

---

## 4. Directory record format (v1)

```json
{
  "protocol_version": 1,
  "publication_id": "<opaque UUID, rotates per epoch>",
  "identity_hash": "<SHA-256(identity), truncated 12 chars>",
  "epoch": 20260801,
  "expires_at_unix": 1754121600,
  "current_device": {
    "device_id_hash": "<SHA-256, truncated>",
    "exchange_public_key_base64": "<X25519 pub>",
    "address": "https://maxwell.macksie.com:7332",
    "tls_fingerprint_sha256": "<pin>"
  },
  "signature": "<Ed25519 over canonical JSON of the above fields>"
}
```

**What is NOT in the record:**

- Full named identity (only hash).
- Display name.
- Device name, type, or count.
- Last-seen timestamp (Directory sees only the record arrival time,
  which is already observable).
- Relationship list, grant list, or any Kin material.
- Any protected-child marker.

**Who can read the record:** only clients that already know the
identity's hash (learned during pairing or from a previous successful
lookup). The Directory does not support enumeration endpoints like
`GET /api/v1/directory` that list all records.

---

## 5. API surface (minimum)

| Method | Path | Auth | Purpose |
|---|---|---|---|
| PUT | `/api/v1/directory/{publication_id}` | signed body | Publish/refresh own record |
| GET | `/api/v1/directory/{publication_id}` | none | Fetch a record the client already knows the ID for |
| DELETE | `/api/v1/directory/{publication_id}` | signed body | Unpublish (opt-out) |

**Removed endpoints** (currently in the code):

- `GET /api/v1/directory/{identity}` by named identity → replaced with
  `publication_id` lookup.
- `GET /api/v1/directory/{identity}/devices` → removed; device list is
  not the Directory's job.
- Any enumeration/search endpoint.

---

## 6. Client behavior

### Publishing (opt-in)

1. User explicitly enables "Public Directory listing" in the desktop
   app's Manor ward settings.
2. Client generates a fresh `publication_id` (UUID v4) at each epoch
   boundary (default: daily at a randomized offset).
3. Client signs the record with its device signing key.
4. Client PUTs to the Directory with a jittered delay.
5. Client caches the record locally with its expiration.

### Looking up a peer

1. Client consults its local peer cache first. If a non-expired
   verified record exists, use it.
2. If the cache is stale, query the Directory by `publication_id`
   (which the client received during pairing or from a previous
   signed message header).
3. Verify the signature; reject mismatches.
4. Cache the verified record.

### During outage

- Local cache entries remain valid until `expires_at_unix`.
- Outbox continues to queue messages for offline peers.
- Mesh relay attempts delivery through any reachable intermediate
  node (existing mesh.rs logic).
- The desktop app shows an honest "Directory unreachable; using
  cached addresses" banner.

---

## 7. Hard constraints preserved

- Protected-child status is never published, never derivable from
  Directory traffic.
- Troll-mode owner linkage never appears in Directory records.
- The Directory is not an identity provider — it does not vouch for
  any identity, only relays signed records.
- Storage/content/recovery permissions remain separate; the Directory
  has no role in any of them.

---

## 8. Migration plan

| Stage | Work | Acceptance |
|---|---|---|
| 1 | Add `publication_id` field to current records, keep old endpoints working | Old clients still resolve; new clients use `publication_id` |
| 2 | Remove `GET /api/v1/directory/{identity}` by named identity | Clients that try get 404 with a helpful error pointing at the new API |
| 3 | Remove device-list endpoint | Same |
| 4 | Add opt-in publish flag to Core config; default OFF | Fresh install publishes nothing |
| 5 | Add peer cache with signed TTL to Core | Outage drill passes |
| 6 | Maxwell explicitly opts in; existing records are rotated to hashed form | Scarlett's identity no longer appears in the Directory |

---

## 9. Acceptance criteria

- [ ] Directory operator cannot enumerate registered identities.
- [ ] Network capture of Directory traffic shows only opaque
      publication IDs and ciphertext.
- [ ] A poisoned record (bad signature) is rejected and logged.
- [ ] Existing trusted peers communicate through cached records
      during a simulated Directory outage.
- [ ] Scarlett's identity is not present in the Directory unless
      Maxwell explicitly opts her in.
- [ ] Troll-mode owner linkage does not appear in any Directory
      record or traffic.
- [ ] `scripts/prime-directive.sh 10` still passes 27/27 after
      migration.

---

## 10. Out of scope

- Directory federation (multiple Directory servers) — v1.1.
- Anonymous submission (e.g. via onion routing) — separate threat
  model.
- Reputation or discovery services — explicitly rejected by hard
  constraints.

---

## 11. Open questions for Maxwell

1. Epoch length: daily rotation is the default. Should it be
   configurable per identity (e.g. weekly for low-mobility nodes)?
2. Opt-in UX: should the opt-in live in Manor (identity settings) or
   in a separate "Directory" panel?
3. Should the Directory server be self-hostable per identity, or is
   a shared macksie.com Directory acceptable for v1.0?
4. Cached record TTL: match the epoch (1 day) or longer (7 days) to
   survive extended outages?
