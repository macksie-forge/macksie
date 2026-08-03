# The Commons — Peer-to-Peer Data Layer Design

**Author:** Qwen
**Date:** 2026-08-02
**Status:** Design draft for review
**Depends on:** H-05 (Keep/Node boundary), H-06 (encrypted Vault), existing `core/src/replicator.rs`

---

## 1. What the Commons is

From the canonical vision document:

> The Commons is Macksie's peer-to-peer data layer. Trusted devices
> and people can hold encrypted fragments for one another without
> receiving the keys required to read them. A few trusted nodes can
> keep a person's identity, music, books, photographs, and history
> alive after the original device fails. Storage providers can
> optionally receive small Lightning payments for capacity and
> uptime. **But storage never becomes access.**

Today, `core/src/replicator.rs` does the cryptographic part:
compress → AES-256-GCM encrypt → XOR 2-of-3 erasure → opaque
fragments. The continuity drill (10-step, green) proves the
fragments repair.

What is missing is the **network layer**: how do fragments travel
between peers, how do peers discover which fragments they hold for
whom, how does a dying node get repaired, and how do Lightning
payments flow to storage providers without leaking identity or
content?

This document designs that layer.

---

## 2. Hard constraints (carry over from canonical vision)

These are non-negotiable:

1. **Storage never becomes access.** A storage peer holds encrypted
   fragments. It does not hold file keys, file names, content
   hashes, album membership, grant metadata, or any other
   information that would let it reconstruct what it is storing.
2. **No single peer holds enough to reconstruct.** The 2-of-3
   erasure code means any single peer's fragments are opaque noise
   even if the encryption were broken.
3. **Lightning payments never link to content.** A storage provider
   is paid for capacity and uptime, not for what it stores. The
   payment metadata must not reveal the owner's identity, the
   content's identity, or the fragment's relationship to any other
   fragment.
4. **Peers cannot be compelled to become access points.** A storage
   peer's Kin grant is `backup.fragment.store` only. It cannot be
   upgraded, implicitly or explicitly, to `files.resource.read` or
   `backup.restore.assist`.
5. **The Commons is not a cloud.** It is millions of small
   agreements between people who remain free. No central registry,
   no global index, no aggregate view.

---

## 3. Fragment lifecycle

A fragment's lifecycle, end to end:

```
owner's device                    trusted peer A                  trusted peer B
─────────────                    ──────────────                  ──────────────
file uploaded
  │
  ├─ compress
  ├─ AES-256-GCM encrypt (per-object CEK from H-06)
  ├─ XOR 2-of-3 erasure → fragments F1, F2, F3
  │
  ├─ F1 → peer A (store) ──────► F1 stored, opaque
  ├─ F2 → peer B (store) ──────► F2 stored, opaque
  ├─ F3 → kept locally
  │
  ├─ periodic proof-of-storage ◄─────────────────────  challenge/response
  ├─ periodic Lightning tip ─────────────────────────► received, no content link
```

Each fragment carries:
- `fragment_id` (UUID, opaque)
- `owner_identity_hash` (SHA-256 of identity, truncated 12 chars — enough
  to distinguish, not enough to enumerate)
- `shard_index` (1, 2, or 3)
- `shard_threshold` (2, always in v1)
- `shard_total` (3, always in v1)
- `ciphertext` (the fragment bytes, already encrypted by the owner)
- `storage_contract_id` (links to a Lightning payment contract;
  see §5)
- `expires_at_unix` (peer commits to holding for this long; can be
  renewed)
- `owner_signature` (over the above; peer verifies on receipt)

**Not in the fragment metadata:** file name, file id, content type,
content hash, album membership, grant list, owner's full identity,
other peers' identities.

---

## 4. Storage contract and proof-of-storage

A storage contract is a signed agreement between an owner and a
storage peer:

```rust
pub struct StorageContract {
    pub contract_id: String,
    pub owner_identity: String,
    pub storage_peer_identity: String,
    pub storage_peer_device_id: String,
    pub fragment_ids: Vec<String>,          // opaque to peer
    pub capacity_bytes: u64,
    pub expires_at_unix: u64,
    pub payment_schedule: PaymentSchedule,  // see §5
    pub proof_interval_seconds: u64,        // default 3600
    pub owner_signature: String,
    pub peer_signature: String,
}
```

**Proof-of-storage:** at each `proof_interval_seconds`, the owner
picks a random fragment and a random 64-byte challenge. The peer
must respond with `HMAC-SHA256(fragment_bytes, challenge)` within a
short window. The owner verifies without re-downloading the
fragment. A peer that cannot produce the proof is in breach; the
contract is revoked and the owner re-replicates the fragment to a
new peer.

**Why challenge/response rather than a Merkle tree:** a Merkle tree
reveals the shape of the content (file count, rough size
distribution). A challenge reveals nothing except "I still have
these bytes." For the Commons, the less the peer learns about the
owner's data shape, the better.

---

## 5. Lightning payments for storage

A storage peer is compensated for capacity and uptime, not for
content. The payment flow:

```
Owner                        Lightning network                 Storage peer
─────                        ─────────────────                 ────────────
contract signed
  │
  ├─ open HTLC stream ──────────────────────────────────────► reserved
  │    (capacity_bytes * rate_sats_per_byte_per_month)
  │
  ├─ periodic proof ok ──────────────────────────────────────► release N sats
  ├─ periodic proof ok ──────────────────────────────────────► release N sats
  ├─ proof failed (breach) ──────────────────────────────────► HTLC cancelled, refund
  ├─ contract expires normally ──────────────────────────────► final release
```

The payment metadata (HTLC invoice, timing) must not link back to
the content. Concretely:

- Payments use fresh invoice routes per contract, not reusable
  Lightning addresses.
- The owner's wallet and the identity's wallet can be different
  keys — a "commons fund" wallet pays for storage; the identity
  wallet signs grants and messages. The two are never
  cryptographically linked on the network.
- No memo field that could carry fragment IDs.

**Bitcoin keys are completely separate from Kin identity keys.**
This is the existing canonical constraint; the Commons reinforces it
with a separate wallet per function.

---

## 6. Peer discovery

Peers discover each other through **existing Kin relationships**,
not through the Directory. The Directory (Guardian of the Dead) is
for finding people; the Commons is for storing fragments, and the
two stay separate.

Flow:

1. Owner has a Kin relationship with peer (e.g. Maxwell ↔ Scarlett,
   or Maxwell ↔ a trusted backup node).
2. Owner issues `backup.fragment.store` grant to peer, scoped to a
   capacity ceiling and a time window.
3. Peer's Keep advertises `commons.capacity_available` via its
   existing LAN/Tailscale/mesh presence.
4. Owner's Keep matches grants to capacity and initiates storage
   contracts.

**The Directory does not index Commons capacity.** A Directory
operator cannot enumerate who is storing for whom.

---

## 7. Repair when a node dies

When an owner's device dies, recovery is a separate Kin grant:
`backup.restore.assist`. The recovery flow:

1. A trusted guardian (with `recovery.guardian.participate`) helps
   the owner establish a new identity on a new device. (H-06 handles
   the VMK reconstruction via Shamir.)
2. The new device presents the VMK to the storage peers.
3. Each storage peer verifies the VMK via a signed challenge from
   the old device's signing key (which is in the contract).
   Concretely, the old device's signing key is recorded in the
   contract at signing time; the new device must produce a signature
   that chains back to that key via a signed delegation from the
   guardians.
4. Each peer releases its fragments to the new device.
5. The new device reconstructs the original files via the existing
   `replicator.rs` repair logic.

**A storage peer cannot refuse a legitimate restore** (contract
says so), and **cannot serve a restore to anyone else** (the VMK
challenge fails).

---

## 8. Threat model

| Attack | Mitigation |
|---|---|
| Storage peer reads fragments | Fragments are AES-256-GCM ciphertext with per-object CEKs wrapped for authorized readers only; peer has no CEK |
| Storage peer correlates fragments to identities | `owner_identity_hash` is truncated; payments use a separate wallet; no memo field |
| Storage peer refuses to release on restore | Contract signed with peer signature; breach is a publicly-verifiable event; reputation damage + Lightning refund |
| Storage peer colludes with another peer to reconstruct | 2-of-3 erasure means any 2 fragments suffice, but each peer only knows its own shard_index; collusion requires the owner's CEK, which neither peer holds |
| Owner disappears; peers hold fragments forever | Contracts have `expires_at_unix`; after expiry, peer may delete; Directory (Guardian of the Dead) decides whether to memorialize or let rest |
| Lightning payment reveals owner | Separate "commons fund" wallet; no memo; fresh invoice routes |
| Central registry of Commons capacity | No such registry; capacity advertised only over existing Kin presence; Directory is not indexed for Commons |

---

## 9. Acceptance criteria

- [ ] A storage peer cannot, from the data it holds, produce a
      plaintext file, a file name, a content hash, or an album
      membership.
- [ ] A storage peer cannot link the fragments it holds to the
      owner's full identity.
- [ ] A Lightning payment from owner to peer does not carry fragment
      IDs, content hashes, or the owner's identity wallet public key.
- [ ] Two colluding peers cannot reconstruct without the owner's CEK.
- [ ] A legitimate restore (VMK + guardian chain) succeeds against
      every peer in the contract.
- [ ] An illegitimate restore (no VMK, no guardian chain) fails
      against every peer.
- [ ] The Directory cannot enumerate Commons storage relationships.
- [ ] `scripts/prime-directive.sh 10` still passes 27/27 with
      Commons enabled.

---

## 10. Out of scope

- Post-quantum erasure codes (v2 consideration).
- Public / CDN-style distribution (the Commons is private by
  default; public distribution is a separate pattern).
- Multi-hop relay storage (v1 stores directly; relay is for
  messages, not for long-term fragment holding).

---

## 11. Open questions for Maxwell

1. **Storage peer reputation**: when a peer breaches a contract,
   who learns? Only the owner, or also other identities considering
   that peer? (The Commons is not a reputation system by design,
   but some minimal signal may be necessary to avoid repeated
   breaches.)
2. **Payment rates**: who sets them? Fixed per contract, or
   market-discovered?
3. **Fragment expiry vs memorialization**: when an owner dies
   (Directory decides), do fragments live forever until no peer
   renews, or does the Directory have a say?
