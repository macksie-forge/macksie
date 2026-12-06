# Macksie Content, Privacy, Value, and Community Rules

**State:** Product and implementation policy for the 18 Ward completion program.

## One person's library is not a public channel

Files in a person's private Vault, drafts, private messages, and private albums
are not public posts. Macksie must not place private files in public search,
feeds, recommendation systems, public reputation signals, or community
moderation queues. Private storage is a personal workspace: the owner can
organize and use their library without declaring that every item is a public
release, a sale, or an endorsement.
Macksie should not promote itself as a destination for pirated material or
unauthorized public distribution. Privacy protects a user's personal
workspace; it does not grant rights to reproduce, publish, or monetize a
work. Public distribution and monetization require an appropriate rights
basis and remain subject to valid legal process and service rules.

The user chooses when to publish an item, which audience can access it, and
whether to attach a price, tip, license, or other value request. A private
item does not become monetized because it is stored, indexed for its owner, or
shared with a specifically invited person. Public publishing and commerce are
separate, explicit actions with a clear audience and terms.

Where the owner chooses private sharing, the serving Ward must enforce the
chosen recipients and permissions. End-to-end encrypted sharing is the target
for content that should remain unreadable to the hosting node. Macksie must
describe actual encryption and retention behavior accurately; a private label
alone is not encryption, and product language must not promise immunity from
complaints, device compromise, recipient copying, or valid legal process.

## Publishing and earning

Any supported creator format may carry owner-selected value terms when the
format and delivery path can honor them: free, optional tip, pay what you want,
fixed price, or a clearly described recurring offer. The creator chooses the
recipient and any split. Macksie should prefer direct, non-custodial settlement
to creator-controlled payment endpoints and must not claim a payment is live
until settlement, receipts, refunds, revocation, and provider operations work.

Podcast RSS may carry Podcasting 2.0 `value` recipient metadata. The player
must display the recipient/split and require an intentional wallet action; it
must never silently spend. For other formats, a shared value manifest should
bind a content identifier and version to the creator, selected audience,
license/terms, and payment recipients. The creator can export or revoke the
manifest where the underlying protocol permits it. A listing or payment link
does not transfer copyright or prove ownership.

## Community stewardship and rights reports

Community moderation applies to the public item or community space within
that community's stated jurisdiction. A report is an allegation with a
reason, not a finding. Communities define visible rules, elected or
time-limited steward powers, evidence access, action duration, notice, and an
appeal path. Actions should be scoped, explained, reviewable, and reversible
where possible. Macksie has no universal court and no automatic global
silencing switch.

Reputation is contextual to a community or activity. Show useful signals such
as helpful contributions, upheld decisions, or completed commitments with
their context and time range; do not reduce a person to one global score.
Private moderation evidence and private-library contents do not become a
public reputation input. Provide controls to block, mute, leave, and appeal.

Copyright complaints require a distinct rights-report path, a way to identify
the specific public work and claimed rights, notice to the affected creator,
and a meaningful response/counter-notice process appropriate to the service's
jurisdiction. Community votes may flag or discuss a public item but do not by
themselves establish infringement. A private Vault file must not be exposed to
community review merely because a public item was reported. Any required legal
notice is handled through a documented, access-controlled process and the
service must accurately state what it can and cannot access.

## Ward application

- **Vault / Portrait / Com:** private by default, explicit recipient grants,
  owner export, and no public-feed indexing of private material.
- **Plaza / Herald / Ivy / Harp:** publishing is an explicit audience change;
  creator terms travel with the published item. Rights reporting and appeals
  are required before broad public hosting or paid distribution.
- **Sentinel / Court:** private intake, scoped decisions, explained outcomes,
  evidence minimization, and appeals. These Wards do not adjudicate copyright
  or law on behalf of a court.
- **Treasury / Faire / Patronage:** identify creator-controlled recipients
  and show all value terms before payment; do not imply custody or payout
  capability that is not implemented.

## U.S. intermediary design

For a U.S. service, product architecture should preserve the distinction
between user-created material and Macksie's own material: users compose and
publish their posts; Macksie supplies hosting, discovery controls, reporting
tools, and community-governed moderation. Clearly state that users are
responsible for material they create and have rights to share, while Macksie
remains responsible for its own conduct, its own content, and operational
duties that apply to the service. Community moderation is a transparent
safety process, not a way to hide Macksie's editorial role or evade valid
notices.

47 U.S.C. § 230 includes protections concerning treatment of third-party
content and certain good-faith restrictions of material. It also contains
exceptions, including for intellectual-property law and federal criminal
law. Section 230 is not blanket immunity or a substitute for copyright
process. Copyright notice handling is planned separately under Section 512;
a community flag or vote cannot replace it. See the [current U.S. Code text
for Section 230](https://uscode.house.gov/view.xhtml?req=%28title%3A47+section%3A230+edition%3Aprelim%29)
and [Copyright Office Section 512 guidance](https://copyright.gov/512/).

For U.S. online services, Section 512 describes a notice-and-takedown and
counter-notice framework and sets out conditions such as designating an
agent for services seeking that safe-harbor protection. Macksie's report
queue is not that process, and its existence does not establish compliance.
See the [U.S. Copyright Office's Section 512 guide](https://copyright.gov/512/)
and [designated-agent directory](https://www.copyright.gov/dmca-directory/).

## Current implementation truth

This policy is the target for the Ward program. Current private file, sharing,
public hosting, community governance, and payments implementations do not yet
collectively meet it. See [the Ward completion plan](ALL_WARDS_COMPLETION_PLAN.md)
and [the value-exchange plan](MACKSIE_VALUE_EXCHANGE_PLAN.md) for release gates.

Treasury has a local signed value-block catalog for creator attribution and
suggested amounts. It is metadata only; it neither moves nor verifies money.
Public blocks are readable on the Core's LAN, and private blocks stay behind
local authentication. Identity certification and a payment rail remain open.
