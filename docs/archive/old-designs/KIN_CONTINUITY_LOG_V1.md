# Continuity Log — getting back on the network without an overlord

**Status:** design, 2026-08-01. Extends `KIN_ATTESTATION_RECOVERY_V1.md`.

Maxwell's idea: *the server I run could keep a log of some sort that lets
authorized people back on the network.*

Yes — and the design hinges on one distinction.

---

## Witness, never judge

| The server as **witness** | The server as **judge** |
|---|---|
| Records what identities said about themselves | Decides who an identity is |
| Cannot forge an entry — everything is self-signed | Can mint or alter entries |
| Cannot suppress an entry undetectably | Can quietly erase someone |
| Cannot recover an account | Can restore an account by itself |
| Losing it is an inconvenience | Losing it is losing your identity |

Everything below is the left column. The moment any of it becomes the right
column, Macksie has become the thing it exists to replace.

The rule from the attestation design still holds without exception:

> **A verifier can decline to vouch. A verifier can never delete, freeze, or
> recover an identity.**

---

## The problem this actually solves

The USB recovery gets *you* your keys back — offline, no nodes, nobody's
permission. Good. But then you rejoin a network where:

- Your friends' nodes hold your **old** key and have no idea it changed.
- Nothing distinguishes you from someone who stole your name.
- Your old devices may still be out there, and may be in someone else's
  hands.

Recovering your keys is not the same as **being recognised again**. That
second half is what a log fixes, and it needs somewhere durable to live —
which is exactly the job Maxwell wants his server to do.

---

## What the log holds

Append-only, hash-chained, **entirely public**, containing only self-signed
statements:

```
LogEntry {
  sequence            monotonic
  previous_hash       hash of the entry before it — the chain
  identity            maxwell.macksie.com
  event               key_epoch_advanced | device_revoked
                    | recovery_declared | recovery_completed
                    | identity_retired
  new_public_key      (for key events)
  key_epoch           n
  recorded_at_unix
  signature           by the identity's key at the epoch that authorised it
  log_signature       by the log operator — proof of receipt only
}
```

**Nothing secret is ever in here.** No private keys, no encrypted blobs, no
personal data, no contact lists. Public keys and the fact that something
happened. If the whole log leaked tomorrow it would cost nothing.

That property is what makes it safe to run, safe to mirror, and safe to
delete.

---

## Why the operator cannot cheat

**Cannot forge.** Every entry is signed by the identity's own key. The
operator's signature only proves *"I received this at time T"* — a
timestamp, not an authorisation.

**Cannot rewrite.** Each entry commits to the hash of the previous one.
Changing history changes every subsequent hash, and anyone holding an older
copy sees it instantly.

**Cannot suppress silently.** Anyone may mirror the log — your other nodes,
a friend, a Guild, a stranger. Two mirrors that disagree prove misbehaviour
without needing to know which is honest.

**Cannot recover anyone.** The operator holds no key material. Recovery is
still n-of-m across your own nodes and your Kin relationships, exactly as
designed. The log **records** that a recovery happened; it never performs
one.

---

## The recovery flow, end to end

```
1. USB + email material   →  you hold your keys again, offline
2. Recovery quorum signs  →  n-of-m of your nodes and Kin approve
3. recovery_declared      →  written to the log, signed by the quorum
4. Your peers see it      →  and re-verify you on their own terms
5. Old devices revoked    →  device_revoked entries, publicly checkable
```

Step 4 is the point. Your friend's node does not trust the log. It reads the
log, checks the quorum signatures **itself**, and decides. The log is how it
finds out; it is not why it believes.

## What "authorized" honestly means

Not "the server approved you." It means:

- enough of your own recovery set signed, **and**
- the chain shows no conflicting claim, **and**
- each peer independently verified the signatures.

A stranger who steals your name produces no valid quorum signatures and gets
nowhere — even with the operator's full cooperation, even if the operator is
the attacker.

---

## Deliberate limits

- **It does not recover data.** Only recognition. Data is backups and Kin
  replication.
- **It does not stop you losing everything.** Lose your USB, your email
  recovery *and* your recovery quorum, and your identity is gone. That is the
  honest cost of nobody being able to seize it.
- **It leaks metadata.** Key rotations, revocations and recovery events are
  public and timestamped — that is the price of verifiability. Do not put
  anything in it that would matter if published, because it *is* published.
- **A lost log is survivable.** Peers cache what they have seen. Recovery
  gets slower and more manual, not impossible. Nothing single-points here.

---

---

## Where it lives — one chain per identity, not one chain for everyone

Maxwell's follow-up: *every Macksie node could have a log, like Bitcoin.*

The instinct is right and it supersedes the single-witness design above. One
witness is still one witness. **But the Bitcoin mechanism specifically would
be the wrong tool**, and the reason matters.

### Why not a blockchain

Bitcoin's chain solves **double-spend** — a global ordering problem among
anonymous participants who may lie. Everyone must agree that this coin moved
before that one, so it needs mining: an objective tiebreak between competing
histories.

**Identity events have no such conflict.** Nobody needs to agree whether
Maxwell's key rotation happened before or after Scarlett's. There is no rival
claim to arbitrate, because **only an identity's own recovery quorum can sign
that identity's events.** A stranger cannot produce a competing history — it
would require signatures they do not have.

Global consensus would be paid for and unused. The charter also rules it out
directly: no blockchain with personal content, no proof-of-work or token
required to communicate, no storage botnet.

### The structure that fits

**Each identity owns its own hash chain.** Nodes keep copies of the chains
belonging to identities they actually have relationships with.

```
maxwell.macksie.com   chain  ──┬──▶ held by Maxwell's own nodes
                               ├──▶ held by Scarlett's node (they are Kin)
                               ├──▶ held by Dick's node (they are Kin)
                               └──▶ mirrored by macksie.com, optionally

scarlett.macksie.com  chain  ──▶  a completely separate chain
```

Properties this gives, without consensus:

- **No global state.** You carry your friends' chains, not the world's. It
  scales with your relationships, not with the network.
- **No mining, no tokens, no ordering problem.** Each chain has exactly one
  authorised author.
- **No mandatory operator.** macksie.com becomes just another mirror. If it
  vanishes, your Kin still hold your history.
- **Disagreement is proof, not a vote.** Two copies of the same chain that
  differ mean somebody misbehaved — detectable without deciding who is
  "right" by majority.
- **Gossip, not broadcast.** New entries travel along existing Kin
  relationships, which are exactly the nodes that care.

### Why this is stronger than the server version

Your friends already hold your history because they already know you. To
erase you, an attacker would have to reach every node that has ever been in
a relationship with you — and each one holds a signed chain they can verify
themselves.

That is a better guarantee than any single log, and it needs no new trust of
anyone.

### It is largely already built

`core/src/continuity.rs` (1,219 lines, tested) already implements signed
event ledgers, tombstones, checkpoints and Merkle roots, and the three-peer
drill proves peers converge on identical roots. The continuity log is that
machinery applied to identity events rather than to file objects.

**Still ordered after Milestones A-C.** The design improves; the sequencing
does not.

---

## Implementation sketch

Small, and mostly not new:

1. `core/src/continuity_log.rs` — per-identity entry type, hash chain,
   verification. The Merkle work in `continuity.rs` is directly reusable.
2. Core publishes on key rotation, device revocation and recovery completion,
   to its **own** chain.
3. Chains gossip along existing Kin relationships — the nodes that already
   care. No broadcast, no global state.
4. Peers check a chain when they meet an unexpected key, verifying the quorum
   signatures themselves.
5. Optional mirrors, including macksie.com, hold copies but hold no
   authority.

Correctly ordered **after** Milestones A–C. It is not needed until two real
people run real identities, and it must never be built before recovery
itself works.
