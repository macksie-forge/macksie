# Macksie community moderation and local governance v1

## Constitutional idea

Macksie protects both expression and association:

- A person may speak and publish from a place they own.
- Nobody is entitled to another person's attention, inbox, room, device, or
  private property.
- Every person can block immediately without obtaining permission or proving a
  case.
- Every room governs itself through a small, explicit charter.
- Local rules cannot override the small network-wide safety floor, protected
  identities, cryptographic permissions, or due process promised by Macksie.

This distinction lets Macksie value free speech without forcing people or local
communities to host abuse.

## The universal block signal

Every Macksie account profile always displays:

```text
Blocked by N accounts
```

`N` is the number of distinct, currently active, valid account-level blocks
against that identity. It is not the number of button presses. Repeated
block/unblock cycles by one account cannot inflate it.

The count is:

- public and machine-readable;
- aggregated, with no list of blockers;
- updated from signed block and unblock events;
- portable with the identity;
- accompanied by plain language explaining that it is a signal, not a verdict;
- never sufficient by itself to ban, demote, search-suppress, or publicly label
  somebody.

Use a current count rather than an irreversible lifetime total so repaired
relationships and changed behavior can matter. A person may privately see
their own history and broad trend, but Macksie should not turn a permanent
mistake total into a social credit score.

### Counting rules

- One durable Macksie identity contributes at most one active account-level
  block to another identity's public count.
- Self-blocks, deleted identities, invalid signatures, automated service
  accounts, and known duplicate or abusive identities do not count.
- A block remains effective locally even when it is excluded from the public
  aggregate.
- Troll blocks remain effective for the Troll and within the room, but do not
  contribute to a named account's global count until Macksie can prove
  one-person-one-count eligibility without revealing the Troll's owner.
- Blocker identities are never disclosed to the blocked account, room court,
  public API, analytics, or other users.
- Small counts use the same display as large counts. Do not add wording that
  lets observers infer a protected person's relationships.
- Protected child accounts show the universal count but provide no drill-down,
  trend, notification, or discovery surface that could reveal who interacted
  with them. Anonymous users cannot contact them.

The first implementation may use the hosted identity registry to validate
unique contributors. The durable design should use signed eligibility proofs
that can move to user-owned nodes without creating a central dossier.

## A block is not a conviction

People block for incompatible beliefs, unwanted attention, personal history,
spam, safety, politics, or no stated reason. Therefore:

- no reason is required to block;
- reasons are private by default;
- public block counts do not claim the blocked person did anything wrong;
- block thresholds may open a rate-limited review or community proposal, but
  cannot automatically punish;
- coordinated blocking is itself detectable abuse;
- buying, trading, automating, or coercing blocks violates the network floor.

Macksie should show context such as account age and room-scoped standing near
the count rather than collapsing reputation into one number.

## Local government

Each room is a small jurisdiction with a signed, readable charter. The charter
defines:

- the room's purpose and membership boundary;
- permitted content and conduct;
- eligibility to speak, propose, vote, and hold office;
- moderation powers and maximum durations;
- quorum and voting thresholds;
- emergency powers and their expiration;
- appeal and recall procedures;
- amendment rules;
- the room's data retention and federation policy.

### Crown

A King or Queen is the room's founding or elected custodian. The Crown:

- keeps the charter operational;
- appoints officers only where the charter permits;
- can take temporary emergency action for immediate harm;
- cannot see secret ballots, reveal Troll owners, bypass protected identities,
  or overrule cryptographic permissions;
- is recallable and replaceable;
- has power only inside that room.

Founding ownership is not permanent divine right. A founder may keep explicitly
declared property rights over their node while the community elects a different
moderating Crown.

### Knights and Dames

Knights and Dames are room-scoped moderators. They:

- respond to reports;
- apply slow mode, quarantine, temporary mute, and temporary ban;
- attach a rule, duration, and understandable explanation to consequential
  actions;
- preserve private evidence only as long as necessary;
- recuse from personal disputes;
- are reviewable and recallable.

Capital-D Dame remains Macksie's single AI coordinator. Dame may summarize
evidence, identify inconsistent procedure, and help administer ballots, but she
does not secretly vote or become an unaccountable sovereign.

### Trolls and other offices

Trolls participate under room-scoped pseudonyms. Scribes maintain proposals and
public records. Heralds announce decisions. Wardens handle high-risk safety
reports with stricter access. Jesters may hold cultural office without automatic
moderation power.

All permissions are explicit, scoped, reviewable, and revocable regardless of
title.

## Decision ladder

Moderation should use the least power necessary:

1. **Personal boundary:** mute, unfollow, or block.
2. **Conversation boundary:** thread lock, reply limit, or participant removal.
3. **Room friction:** warning, slow mode, posting cooldown, or quarantine.
4. **Temporary judgment:** timed mute or ban with rule and reason.
5. **Community judgment:** charter-defined vote on an appeal, recall, or longer
   restriction.
6. **Node boundary:** a node owner refuses hosting, federation, or delivery.
7. **Network floor:** narrow action against threats, exploitation,
   non-consensual private material, targeted harassment, or automated abuse.

A room can be permissive, strange, political, profane, or unpopular. Other
people and nodes remain free to block it, leave it, or refuse federation.

## Voting

Voting governs shared power, not private boundaries. Nobody votes on whether a
person is allowed to block somebody.

Rooms may vote on charters, moderators, Crown elections and recalls, room
policy, budgets, shared resources, appeals, and long restrictions. Every ballot
declares:

- eligibility;
- start and end time;
- quorum;
- threshold;
- public or secret privacy;
- vote method;
- delegation policy;
- tie handling;
- when the result takes effect.

Secret ballots publish the signed result and audit commitments, not individual
choices. A majority cannot authorize doxxing, reveal Troll ownership, access a
protected child, extract keys, or remove the network safety floor.

## Appeals and public records

Consequential room actions create a portable moderation event containing:

- jurisdiction and charter version;
- rule invoked;
- action and duration;
- issuing office;
- public explanation;
- private evidence reference with access and expiration;
- appeal deadline;
- review result.

The subject can appeal without contacting the moderator personally. Emergency
actions expire unless reviewed within the charter's deadline. Successful
appeals restore access and append a correction rather than silently rewriting
history.

Individual account blocks are not appealable court judgments. A blocker can
remove their block voluntarily, but no Crown or vote can force them to receive
someone.

## Anti-brigading and anti-Sybil rules

Public block counts create an incentive to manipulate them, so the count needs:

- distinct-identity deduplication;
- account maturity and proof-of-personhood experiments that preserve
  pseudonymity, principally the signed web-of-trust **Vouch** mechanism in
  `docs/VOUCH_PROTOCOL_V1.md`, which lets an established member extend trust
  to a pseudonymous Troll ID without ever exposing the named account behind
  it;
- rate limits and delayed aggregation during suspicious bursts;
- detection of reciprocal rings and coordinated campaigns;
- quarantine of questionable contributions without undoing local blocks;
- no public blocker list, leaderboard, or "most blocked" discovery page;
- transparent notice when a count is being recomputed;
- an appeal path for aggregate integrity, separate from personal blocks.

The system must not reward moderators, Crowns, or voters for increasing block
counts.

## First working proof

Build and test:

1. A block/unblock signed event and immediate local enforcement.
2. An always-visible distinct active block count on named profiles.
3. No disclosure of blocker identities.
4. A Troll block that works locally without linking Troll and named account or
   changing the global named count.
5. One room charter with a King or Queen and elected Knights or Dames.
6. Warnings, slow mode, temporary mute, temporary ban, and private reports.
7. One secret appeal ballot and one moderator recall ballot.
8. A simulated block brigade that is quarantined rather than becoming an
   automatic punishment.
9. Protected child tests proving the signal leaks no contact or relationship
   information.

The block count, room standing, moderation record, and ballots remain separate
primitives. Macksie must never silently combine them into a universal score.
