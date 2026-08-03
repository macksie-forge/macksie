# Macksie public voting protocol v1

Status: proposed protocol for implementation
Privacy: public ballots only

## Scope

Version 1 proves one narrow capability: independently owned Macksie identities
can make a shared decision while offline, synchronize later, reject invalid or
duplicate votes, and calculate the same result from the same signed events.

This is a protocol primitive for room governance and shared resources. It is
not a global election system, proof of legal identity, or permission to vote
away another person's privacy, property, block, keys, or right to leave.

## Non-goals

- secret ballots;
- quadratic or money-weighted voting;
- global one-person-one-vote;
- automatic punishment based on popularity;
- binding decisions outside the declared jurisdiction;
- arbitrary execution of a winning proposal.

## Event envelope

Every governance event uses the normal Macksie signed-event envelope:

```json
{
  "protocol_version": 1,
  "event_id": "uuid",
  "event_type": "governance.proposal",
  "issuer_identity": "maxwell.macksie.com",
  "issuer_device_id": "uuid",
  "jurisdiction": "room-or-resource-id",
  "created_at_unix": 0,
  "expires_at_unix": null,
  "causal_event_ids": [],
  "payload": {},
  "signature": "base64-ed25519"
}
```

The signature covers a canonical encoding of every field except `signature`.
JSON object ordering is not a sufficient canonicalization rule. Before
federation, choose a stable encoding such as deterministic CBOR or an explicit
field-by-field proof format and publish test vectors.

## Events

### Charter

A charter establishes the jurisdiction and references the policy that decides
who may propose, vote, tally, enact, and appeal. A new charter version appends
an event and never silently edits the old one.

Required payload:

```text
charter_id
version
previous_version_event_id
purpose
membership boundary
eligibility policy
proposal policy
offices and scoped powers
amendment policy
appeal policy
retention and federation policy
```

### Proposal

Required payload:

```text
proposal_id
charter_id and charter version
title and body
author
created time
resource or decision affected
requested action
```

The requested action is data, not executable code. A winning event may request
that a module change a setting, but the module independently checks the
jurisdiction, charter, result, local policy, and owner authority.

### Ballot definition

Required payload:

```text
ballot_id
proposal_id
eligibility snapshot or eligibility-rule reference
opens and closes
quorum
threshold
method
ordered options
privacy = public
delegation policy
vote edit policy
tie policy
enactment time
```

Version 1 methods:

- `yes_no`;
- `single_choice`.

Version 1 delegation is `none`. Declaring the field now prevents a future
implementation from silently changing its meaning.

### Eligibility proof

An eligibility proof is scoped to one ballot. It states that a voting key is
eligible without granting authority elsewhere.

For the Maxwell-and-Scarlett proof, the ballot may name the two identity keys
directly. Troll Rooms later require room-scoped pseudonymous keys and a
privacy-preserving issuer; they must not reuse named profile keys.

Required payload:

```text
ballot_id
eligible voting key
eligibility rule or issuer
issued time
expiry
revocation reference
```

### Vote

Required payload:

```text
vote_id
ballot_id
eligibility-proof ID
selected option
sequence number
cast time
```

The eligible voting key signs the vote. Device signatures alone do not prove
that two devices are two voters. Deduplication uses the ballot-scoped eligible
voting key, not device ID, network address, or account display name.

If edits are permitted, a later vote with a higher sequence number supersedes
the earlier vote. Both remain in the audit history. Equal sequence numbers
with different contents are a visible conflict and neither is silently chosen.

### Result

Any node can calculate a provisional result. A final signed result includes:

```text
ballot definition event ID
sorted accepted vote event IDs
sorted rejected vote event IDs and public reason codes
eligible count when disclosure is safe
turnout
per-option totals
quorum outcome
threshold outcome
tie handling
winning option or no-result reason
calculation algorithm version
```

Nodes compare the hash of the canonical result input. Different hashes mean
they do not yet share the same event set and must not claim consensus.

### Enactment, appeal, and correction

Results do not mutate previous events. Enactment appends the exact authorized
change. An appeal references the disputed event and charter rule. A correction
references the error and replacement; it never deletes the original record.

## State machine

```text
draft -> scheduled -> open -> closed -> tallied -> enacted
                    |          |          |
                    +-> void   +-> no result
                                           \
                                            -> appealed -> affirmed/corrected
```

Peers reject transitions that move backward, skip required authority, change a
closed ballot definition, or enact before the declared time.

## Deterministic tally

For each ballot:

1. Verify the ballot and charter signatures.
2. Verify the current charter permits the ballot issuer.
3. Verify every eligibility proof.
4. Verify each vote signature and ballot reference.
5. Reject votes outside the open interval.
6. Group votes by ballot-scoped eligible voting key.
7. Apply the declared edit policy and sequence rules.
8. Count only declared options.
9. Apply quorum before threshold.
10. Apply threshold and tie policy exactly as declared.
11. Sort all event IDs before hashing the result input.

Percent comparisons use integers to avoid floating-point disagreement:

```text
winning_votes * 100 >= counted_votes * threshold_percent
```

For `yes_no`, passage requires `yes` to meet the threshold; a winning `no` is
a rejected proposal, not a passed proposal whose outcome happens to be `no`.

## Synchronization

Governance records are append-only signed events. Sync exchanges event IDs
first, then missing events. Receiving a duplicate is success, not an error, if
the content hash matches. The same event ID with different content is
quarantined as equivocation.

Closing time uses the ballot author's declared time plus conservative clock
tolerance. Nodes retain receipt time and do not let a wildly incorrect local
clock silently decide an election. Finalization may wait through a charter
defined reconciliation window for offline votes.

Revoked-device policy must distinguish:

- a vote validly cast before device revocation;
- a forged or compromised vote identified by an explicit correction process;
- a vote cast after revocation.

Revocation does not silently rewrite history.

## Privacy and safety

Public means votes and voting keys may be visible. The UI must state that
before casting. Logs should avoid duplicating ballot contents or identities.
Protected family membership must not be published as public eligibility data.

Version 1 must reject `privacy = secret`. Hashing a small option string is
reversible by trying every option. Adding a nonce hides the immediate value
but still does not provide unlinkability, eligibility privacy, coercion
resistance, a robust reveal phase, or a trustworthy tally.

No ballot may authorize:

- disclosure of Troll ownership or private relationships;
- access to protected child identities or pictures;
- extraction or transfer of private keys;
- removal of another person's block;
- non-consensual media or targeted harassment;
- removal of the network-wide safety floor;
- forced hosting or federation by a node owner.

## First interoperability test

1. Maxwell's Core creates a public yes/no ballot scoped to a test Round Table.
2. Maxwell and Scarlett receive distinct ballot-scoped eligibility proofs.
3. Both devices go offline and cast signed votes.
4. The devices reconnect and exchange events in opposite orders.
5. Both reject a duplicate and an invalid third identity.
6. Both calculate the same result-input hash and result.
7. One vote is superseded under an `until_close` edit policy.
8. A post-close vote is rejected.
9. Exported events verify in a standalone protocol test tool.

Passing this test is the minimum evidence for calling public voting a Macksie
protocol capability.
