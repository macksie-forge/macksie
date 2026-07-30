# Macksie Durable Project Context

Updated: 2026-07-30

## Purpose

This is persistent project knowledge for AI and human contributors working on
Macksie. Before changing Macksie code:

1. Read this file.
2. Inspect the repository and current Git status.
3. Treat repository state and verified live diagnostics as authoritative when
   they differ from this document.
4. Preserve unrelated and uncommitted work.
5. Never expose secrets, private keys, databases, private messages, or
   user-uploaded media.

## Naming: Wards, not modules; the Keep, not "Macksie Core"

Locked in 2026-07-30 during the medieval retheme of `maxwell.macksie.com`,
this is the public-facing product vocabulary:

- What this document (in older sections below) calls "modules" or "Core
  modules" are, in anything a user reads, called **Wards** — eighteen of
  them, listed in the Wards section below, replacing the stale list.
  Engineering text may still say "module" as a generic term (Guild's own
  plugin system, for instance, genuinely manages third-party "modules") —
  the rule governs user-facing language, not every internal identifier.
- What this document calls **Macksie Core** — the small trusted engine
  described in the Architecture section — is called **the Keep** wherever a
  person reads about it. The crate name, binary name (`macksie-core`), and
  systemd/Docker service names (`macksie-core-maxwell`, etc.) are unchanged;
  only the product-facing name changed. Architecture prose below still says
  "Macksie Core" where that literally names the executable/crate.

The canonical, always-current Ward list lives in code at
`web/maxwell-profile/site/assets/wards-data.js` (name, tagline, description,
status per Ward) — treat that file as authoritative over the prose list
below if they ever drift apart again.

## Founding constraint

Macksie comes from an idea Maxwell has developed for roughly twenty years:
one lightweight app that acts as the backbone of a person's own internet.

This is an architectural test, not merely a slogan. Essential identity,
communication, discovery, local service control, and continuity must remain
small enough to run on ordinary personal devices. Larger modules and stronger
AI can attach to this backbone without turning it into a heavy monolith or
making a central cloud the owner of the user's digital life.

The simplest product description is:

> Macksie is a retro MySpace-inspired social operating system combining
> communication, profiles, files, photos, music, short video, publishing,
> payments, applications, backups, AI, and devices into one coherent,
> user-owned system.

The `com` in `macksie.com` means communication.

## Kin is the Macksie protocol

Kin is the trust, continuity, replication, and authorization fabric behind the
entire Macksie experience. It is how independently owned identities and devices
form explicit relationships, grant narrow capabilities, exchange signed
events, preserve encrypted data, reconcile after disconnection, repair
redundancy, revoke future access, and keep a person's internet alive without
one company permanently owning it.

The executable currently called Macksie Core is the small trusted engine that
runs Kin on a device. Kin is incorporated into almost every feature through
stable capabilities and events, but it must not become a giant monolith:
modules retain their own product behavior and heavy runtimes. Trust is never a
master key. Storage participation, content access, backup restoration, and
recovery authority remain separate explicit grants.

The durable architecture is defined in `docs/KIN_ARCHITECTURE.md`,
`docs/KIN_APP_V1.md`, and `docs/KIN_CONTINUITY_LEDGER_V1.md`.

The public founding covenant is the Genesis Edition of **The Founding Charter
of Macksie**, published at `macksie.com/charter` and stored in
`docs/MACKSIE_CHARTER.md`. Its original text is immutable and future changes
must be append-only numbered amendments with public history. The Charter
centers individual sovereignty, ownership, privacy, free expression and
association, open code, voluntary federation, small room governments, the
right of exit, honest resilient communication, and protection without
universal surveillance.

## First real network

Macksie begins as a father-and-daughter network:

- `maxwell.macksie.com`
- `scarlett.macksie.com`

Maxwell's profile is the flagship public profile. Scarlett's demonstrates
protected family identities, trusted contacts, parental controls, private
communication, and private picture sharing.

The first proof is two independently owned identities that can securely
connect, customize profiles, post, communicate privately, exchange selected
pictures, comment, receive notifications, and work from Android and Linux.

Web resources use URL forms such as:

- `https://maxwell.macksie.com/profile`
- `https://maxwell.macksie.com/music`
- `https://maxwell.macksie.com/photos`

`maxwell@macksie.com` is a human communication identity and possible future
email address. Do not append web paths to the email-style form.

## Product principles

### User ownership

Users own their identity, keys, files, posts, photos, social graph, creative
work, device relationships, and canonical publishing records. They can export
and move them.

### Local first

Actions succeed locally first where practical. Meaningful functionality
continues without internet access. Trusted nodes synchronize after reconnecting
and nearby devices can communicate without a distant cloud.

### Open source and self-hostable

The core remains open source, self-hostable, and free for basic self-hosting.
Revenue comes from optional convenience, infrastructure, backup, continuity,
hardware, and professional services.

### Integration first

Prefer adapters to mature open-source projects over unnecessary rewrites or
forks. Keep upstream compatibility. Macksie Core unifies identity, permissions,
events, synchronization, and experience above those tools.

### Modular internally, unified externally

Macksie feels like one application while major capabilities remain separate
modules with explicit APIs and permissions. Do not build a fragile monolith.

### Privacy and understandable security

Messages, family photos, backups, keys, and files are private by default.
Never put private information in logs, fixtures, commits, screenshots, or AI
handoffs. Security must be strong without requiring ordinary users to become
cryptographers or server administrators.

### Anonymous participation and Troll mode

Make playful pseudonymous participation a product priority. A person should be
able to open Macksie and enter public spaces as a **Troll** without exposing a
real name, profile, email address, phone number, personal Macksie address, or
social graph to other users. Troll is a fun product role, not permission to
harass people or evade community rules.

For the first implementation, Troll mode belongs privately to a regular
Macksie account. The person turns Troll mode on and receives one persistent
anonymous Troll persona that is part of their account, can be switched into
deliberately, and can synchronize across their trusted devices. Other users,
rooms, public APIs, feeds, votes, and ordinary moderators must not be able to
discover which named profile owns that Troll.

Troll mode must be anonymous to the public while remaining strongly moderated:

- Generate a separate Troll key and identifier. Store the account-to-Troll
  link locally or in the account's encrypted private state, never in public
  profile records, room membership, ballots, moderation events, analytics, or
  recommendation data.
- Do not derive the Troll identifier from the account ID, username, email,
  profile key, or another value that lets observers correlate the identities.
- Make entering and leaving Troll mode visually unmistakable so a person does
  not accidentally post named content as their Troll or Troll content as their
  named profile.
- Let the Troll keep a room-scoped reputation and history across sessions
  without exposing the owner. Key recovery, trusted-device synchronization,
  rotation, export, and deletion need explicit designs.
- Keep reputation, moderation history, and rate limits scoped to the
  pseudonymous Troll identity or community; do not build a global advertising
  identity or cross-service tracking profile.
- Minimize server logs and retention. Never market Troll mode as protection
  from device compromise, network observation, or valid legal process.
- Use graduated trust, conservative posting limits, spam and abuse detection,
  community reports, blocking, quarantine, slow mode, temporary restrictions,
  transparent moderation reasons, and appeals.
- Let communities define additional rules while preserving a small network-wide
  floor against threats, targeted harassment, exploitation, non-consensual
  private material, and automated abuse.
- Anonymous users cannot contact protected child accounts, discover private
  family identities, or receive access to private pictures unless a trusted
  adult explicitly grants a separate relationship.
- Keep private moderation evidence access-controlled, purpose-limited, and
  short-lived where practical. Public moderation records should not reveal the
  operator's private identity.
- Preserve local-first and self-hosted moderation: a node can enforce its own
  boundaries and share only carefully designed abuse signals, not a central
  dossier of everyone using Macksie.
- A moderation action normally applies to the Troll persona. Repeated or severe
  abuse may trigger a private account-level restriction enforced by the
  person's own node or authorized service, but the public action must not
  reveal the named account behind the Troll. Define this escalation and its
  appeal path before claiming strong anonymity.

The first proof should be a persistent account-owned Troll persona that can
read a public room, post under a generated medieval-style pseudonym, be
rate-limited, reported, blocked, muted, and banned, then demonstrate that none
of those actions expose or weaken the named account or Maxwell and Scarlett's
protected identities.

### Troll Rooms, courts, and voting

The **Troll Room** is the priority public-social prototype. It is a live,
local-first chatroom whose participants can enter pseudonymously, build a
room-scoped reputation, propose changes, vote, moderate, appeal decisions, and
leave without attaching the room to their named Macksie profile.

Use a playful medieval court as the understandable governance model:

- **King or Queen:** the room's founding or elected custodian. A Crown is
  scoped to one room, constrained by its charter, auditable, recallable, and
  transferable. It is never global power over Macksie.
- **Knights and Dames:** elected or appointed moderators who protect the room,
  explain actions, manage reports, and can be recalled. Capital-D **Dame**
  remains Macksie's single AI coordinator; a human "Dame" is only a room role.
- **Trolls:** pseudonymous participants. Troll is the normal anonymous role,
  not a lower class and not permission to abuse others.
- **Scribes:** maintain proposals, summaries, citations, vote records, and
  public moderation explanations without exposing private evidence.
- **Heralds:** announce approved proposals, events, warnings, and elections.
- **Jesters:** optional community-elected culture and entertainment role with
  no automatic moderation authority.
- **Wardens:** a safety-focused role for high-risk reports and protected
  spaces. Wardens cannot reveal child or family identities to the court.

Rooms may invent additional polished roles, but every permission must be
explicit, room-scoped, reviewable, and revocable. Titles cannot override
cryptographic permissions, privacy boundaries, appeals, or node-owner safety
controls.

Make voting a native Macksie primitive rather than a decorative poll:

- Rooms vote on charters, rules, elected roles, recalls, moderation policy,
  events, proposals, feature priorities, budgets, and whether shared resources
  should be accepted.
- Every ballot declares eligibility, duration, quorum, threshold, privacy,
  delegation, edit policy, tie handling, and when the result becomes binding.
- Support public, secret, ranked-choice, approval, yes/no, and multi-option
  ballots. Later experiments may include delegated or quadratic voting, but
  never imply that money equals personhood.
- Use room-scoped pseudonymous keys and graduated eligibility to resist bots
  and duplicate identities without demanding a public real-world identity.
  New Trolls can speak under conservative limits before earning governance
  weight.
- Publish signed proposals, results, rule changes, moderator actions, and
  appeals as portable events. Secret ballots reveal the result and audit
  commitments, not how a particular Troll voted.
- Votes may guide ordinary moderation and hear appeals, but cannot authorize
  doxxing, private-data disclosure, access to protected children, targeted
  harassment, non-consensual media, key extraction, or removal of the
  network-wide safety floor.
- Emergency moderator action is allowed for immediate harm, followed by a
  time-limited explanation and review. Popularity alone is not evidence.

The first Troll Room implementation needs one simple charter, generated Troll
names, chronological chat, replies, reactions, reports, blocks, slow mode,
temporary mutes and bans, a King or Queen, elected Knights and Dames, one
proposal type, one secret ballot type, quorum, moderator recall, and an appeal
vote. Build and test these mechanics before adding a global discovery feed.

### Universal block signal and local government

Prioritize an always-visible public block count on every Macksie account:
`Blocked by N accounts`. Count distinct, currently active, valid account-level
blocks rather than raw button presses or an irreversible lifetime total.
Blocker identities remain private. A block is immediate personal sovereignty
and needs no stated reason; its aggregate is a safety signal, never proof of
guilt or an automatic trigger for bans, demotion, or search suppression.

Keep named-account blocks, Troll and room-local blocks, moderation judgments,
and votes as separate primitives. Troll blocks work locally but must not alter
a named global count until the system can enforce one-person-one-count without
revealing the Troll owner. Protected child accounts show the universal count
without drill-down, trends, notifications, or relationship leakage.

Rooms are small local governments under signed charters. Kings and Queens are
room-scoped, constrained, recallable custodians; Knights and Dames are
reviewable moderators; voting controls shared authority, charters, offices,
appeals, and long restrictions, never another person's right to block.
Thresholds may trigger review but cannot automatically punish. Preserve a
narrow network-wide safety floor and node owners' right to refuse hosting or
federation. The full initial contract is in
`docs/MODERATION_GOVERNANCE_V1.md`.

## Experience and brand

The default visual identity is yellow and black: freedom, visibility, energy,
and independence. The Profile OS combines early MySpace personality, a
personal homepage, a customizable desktop, a music profile, a family photo
wall, and a modern communication dashboard.

Profiles support banners, avatars, backgrounds, themes, fonts, cards, module
ordering, Top Friends, music, guestbooks, links, status, mood, visibility, and
eventually drag-and-drop layouts and safe custom CSS.

The default remains polished, accessible, responsive, and useful without
customization. Do not make it look like a generic enterprise dashboard.

## The eighteen Wards

Replaces the stale module list below (kept only as a mapping reference to
older sessions' language). Superseded by the medieval naming pass locked in
2026-07-29 and reconciled with actual site content on 2026-07-30. The
canonical source is `web/maxwell-profile/site/assets/wards-data.js`; treat
this prose as a summary of that file, not the other way around.

- **Manor** *(was Home + Profile + Studio)*: dashboard, launcher, personal
  homepage, identity, themes, and the Ward directory itself. Live.
- **Plaza** *(was Wall)*: public forum; today one shared wall, in time
  sovereign per-Topic self-governance (Small Crowns, Article VI). Live.
- **Herald** *(was Com)*: calls, messages, video, meetings, unified. Foretold.
- **Portrait** *(was Pic)*: photos, albums, camera backup, per-photo
  visibility. Foretold; feeds from Vault's public-visibility files.
- **Vault** *(was Files)*: personal cloud/file store. Its engine (signed
  uploads, camera-roll backup, private/public visibility) already runs
  inside the Keep — see naming note above — not yet wired to the public
  site. In progress.
- **Sanctuary** *(was Backup and Continuity)*: local and encrypted off-site
  backup, failover, recovery. Foretold.
- **Beacon** *(was Relay, Beacon, and SOS)*: offline/emergency comms, also
  reused as an identity access tier (see Priority network direction
  sections below). Foretold.
- **Harp** *(was Jam, with News and Podcasts' podcast half merged in)*:
  music, podcasts, internet radio, value-block streaming sats. In progress
  (player UI built, not wired to a real feed).
- **Ivy**: unchanged, short video, tied to Harp for attribution and splits.
  Foretold.
- **Treasury** *(half of Pay and Support)*: the one noncustodial Lightning
  payment layer threaded through every other Ward. Foretold.
- **Patronage** *(the other half of Pay and Support)*: crowdfunding and
  bounties. Foretold.
- **Faire** *(was Sites, Shop, Marketplace, and Auctions — "Sites" itself
  was cut, see below)*: commerce/marketplace/auctions, Lightning-first.
  Foretold.
- **Guild** *(was Software)*: discovery, publishing, and funding for
  third-party modules and adapters — this is the one place "module" remains
  correct, describing what Guild manages, not what Guild itself is.
  Foretold.
- **Melee** *(was Arcade)*: games, emulation, netplay, invites via Herald.
  Foretold.
- **Sentinel** *(was Cameras)*: home camera monitoring, ties into Herald,
  Manor, Sanctuary, Beacon. Foretold.
- **Chronicle** *(was News and Podcasts' news half)*: news aggregation,
  community-ranked search. Foretold.
- **Forge** *(was Git, an existing near-term milestone above)*: self-hosted
  git per identity. Live at `git.macksie.com`, linked from
  `maxwell.macksie.com/forge/`.
- **Court** *(new, 2026-07-30)*: a dating Ward run on courtly rules rather
  than an engagement algorithm — real signed identities, mutual interest
  required before contact. Foretold, freshly named.

**Cut, not forgotten:** *Friends* (Top Friends/trusted contacts) is not a
separate Ward — it lives as a cross-cutting identity feature on Manor (the
"Round Table of Eight"). *Publish and Library* (canonical releases,
public-domain/Creative Commons collections) and *Sites* (user-built
websites) were explicitly decided against on 2026-07-29 — do not resurrect
under those names without a fresh product decision. **Macksie Commons /
The Commons** is not a Ward either — it's protocol-level infrastructure
Vault/Sanctuary are meant to sit on top of; see "Priority network
direction: The Commons" below, which still applies unchanged.

**Dame** is not a Ward — it is the AI layer described in the AI strategy
section below, present across every Ward rather than confined to one.

## AI strategy

Dame is the single user-facing AI. Dame's identity, memory, safety policy, and
Macksie knowledge live above any particular model.

Intelligence and authority are independent:

- Intelligence: whisper, local, deep, cloud, Round Table.
- Authority: advise, assist, work, and later carefully scoped operation.
- Safety: regular or safe. Regular is the default local-first experience:
  Dame may select Codex for implementation and Claude for verifiable
  operations, but `assist` authority asks before invoking them. Safe mode is
  a hard local-only boundary even when a request names an online provider.

Local models handle private conversation, routine analysis, offline work, and
small tasks. Codex handles repository implementation and testing. Claude is
suited to server operations, browser verification, and independent review.
Dame can also route explicitly requested architecture, review, coordination,
and implementation shifts through the installed Kiro CLI. Ordinary Kiro
consultations do not automatically trust tools; tool-enabled shifts remain
subject to Dame's independent safety and authority gates.
Dame chooses an appropriate worker, tells Maxwell where information is going,
records real envelopes and results, and never claims a provider responded when
it did not.

Dame must not require Maxwell to repeatedly unlock a separate cloud switch.
She should work naturally under regular safety, disclose when information
would leave the device, and ask at the consequential boundary. Provider
scouting is a read-only Quest: research current free-tier online services and
downloadable models from primary sources, save dated findings, and never
install, register, spend, or send private Macksie data during scouting.

Online calls, spending, deployment, deletion, publishing, purchases, and
permission expansion require explicit policy and confirmation. A smarter model
never automatically receives greater authority.

Architecture review may use specialist perspectives, but Dame remains the
single named coordinator and user-facing identity. In particular, there is no
separate assistant named Jane. Dame owns security coordination covering
identity, encryption, device trust, recovery, threat modeling, logging, and
permission boundaries.

## Architecture

### One app, several capability tiers

Macksie is the one app; Macksie OS is the environment where that app receives
full system capability. Preserve three honest tiers:

- **Macksie OS:** the complete launcher, always-available Core, owned update
  path, Beacon, services, and optional attached modules on minimal Android or
  Linux.
- **Macksie Companion:** the normal Android, iOS, Windows, macOS, or Linux app,
  using every capability the host grants without falsely promising background
  hosting or system control.
- **Macksie Beacon:** a bounded client/bridge for vintage or constrained
  machines, including Windows 95/98 and Commodore 64. It discovers, displays,
  and exchanges short messages through a modern trusted Bridge; it never holds
  identity roots, recovery shares, Bitcoin signing keys, or private media.

Start Macksie OS as a selectable Android launcher plus a narrow AOSP
GSI/reference-device image, and as a minimal Alpine/postmarketOS or mainstream
Linux session/image. Do not create a new kernel or permanent vendor fork.
iPhone is explicitly a Companion because background execution and local
network access are platform-controlled. The complete doctrine and staged
proofs are in `docs/MACKSIE_ONE_APP_OS_V1.md`.

Beacon is a transport-independent, signed, expiring capability manifest. It
degrades across paired addresses, mDNS/DNS-SD, BLE, platform peer-to-peer,
bounded legacy UDP, Directory rendezvous, QR/removable media, serial, modem,
and packet-radio Bridges. Discovery never substitutes for authentication, and
rotating identifiers/minimal announcements reduce passive tracking.

### Kinship recovery and Bitcoin separation

Offer explicit identity recovery policies: Iron Key (no recovery), Kinship
(guardian threshold), and optional Continuity (guardian threshold plus an
explicit service participant). Daily device keys remain rotatable; recovery
authorizes a root rotation and revocation rather than revealing an old device
key. Prefer threshold authorization over reconstructing a plaintext root once
the ceremony and distributed key generation have been reviewed.

The Kinship Cloud encrypts objects locally, erasure-codes ciphertext, and
places opaque fragments only on voluntary nodes with owner-defined quotas.
Storage placement spans failure domains and continuously proves/repairs
redundancy. Guardian recovery authority and storage participation are separate
roles; neither reveals files, social graphs, Troll ownership, or Bitcoin
balances.

Bitcoin custody is strictly separate from Macksie identity. Bitcoin keys are
never derived from identity keys, never sent to online AI, and never scattered
automatically through The Commons. Macksie may coordinate watch-only
descriptors, independent hardware-backed family multisig keys, recovery
metadata, and BIP 174 PSBT transport. Use signet drills and external review
before any mainnet custody feature.

Macksie Core is the small trusted control plane for identity, device trust,
permissions, configuration, events, synchronization, discovery, security
logging, backups, module registration, health, local APIs, and recovery.
Core must not absorb every product feature.

Rust is preferred for trusted identity, security, protocol, device, event, and
long-running core services.

Modules communicate through stable APIs and events. Shared concepts include
identity ID, device ID, content ID, visibility policy, trust relationship,
signed event, attachment, notification, sync state, and canonical record.

Synchronization must account for offline operation, multiple devices,
conflicts, deletions, permission changes, key rotation, revoked devices,
duplicate delivery, partial media upload, and resumable transfer. It is not
simple file copying.

Macksie naming and discovery help peers locate one another. Central
infrastructure should not become the permanent owner of profiles, messages,
files, or identity. Managed hosting is an optional convenience that preserves
ownership and export rights.

### Git identity and stable routes

Treat personal Git as an optional module of every Macksie identity:

- `macksie.com/git` is the public signup, discovery, and shared-project entry.
- `maxwell.macksie.com/git` is Maxwell's stable personal development address.
- `{handle}.macksie.com/git` is the optional stable Git address for every
  Macksie account.
- `git.macksie.com/{handle}` is the isolated shared Forgejo implementation used
  during the first hosted phase.

The Macksie identity owns the handle. Forgejo is an attached service and must
not run an independent long-term namespace that can assign the same handle to
someone else. One registration transaction validates the 3–20 character
Macksie name, reserves it, creates the durable identity, and then provisions or
links the matching Forgejo account. Disable Forgejo's independent public
registration when that Macksie provisioning path is ready.

Use a wildcard DNS and TLS gateway for user subdomains, with specific
infrastructure and founder hosts taking precedence. The gateway may redirect
browser routes to the shared forge at first. Do not promise authenticated Git
pushes through cross-host redirects because clients may drop credentials;
display `git.macksie.com/{handle}/{repo}.git` clone URLs until the personal
gateway natively implements Git smart HTTP or routes directly to the user's
node.

The hosted wildcard DNS, Cloudflare-to-origin certificate, Nginx Proxy Manager
wildcard host, and isolated Git gateway are active. Public verification confirms
valid personal profile and repository redirects, 404 responses for reserved
names, and exact-host precedence for Maxwell and the shared forge.

The stable `{handle}.macksie.com/git` address must survive migration from the
shared forge to a self-hosted node. Git deletion does not delete the Macksie
identity, handle changes use signed redirects and cooldowns, and partial
provisioning must be rolled back or quarantined rather than creating two
owners for one name. The implementation contract is in `docs/GIT_ROUTING_V1.md`.

## Current verified direction

The repository is historically `~/macksie` on a Fedora KDE development
computer. The Ubuntu home server runs reverse proxying and self-hosted
services. Inspect both before assuming their current state.

Reported and recently verified work includes:

- Rust Core identity, Ed25519 keys, pairing, signed messages, federation, and
  tests. Its first Vault implementation stores owner-only local files and lets
  trusted same-identity devices list, upload, and download them with signed
  LAN requests. Vault requests use freshness checks and replay rejection.
  Vault v1 deliberately caps files at 10 MiB because it uses bounded JSON;
  larger media needs a later authenticated streaming or chunked protocol.
- A signed Directory rendezvous service.
- Persistent Maxwell and Scarlett Cores.
- A Kotlin/Compose Android client with the yellow-and-black theme.
- A SQLite-backed Maxwell profile with login, Wall, and guestbook.
- Dame local models, provider discovery and routing, real Codex, Claude, and
  Kiro CLI handoffs, autonomy gates, local conversation continuity, hardware
  monitoring, Kingdom health, and Round Table synthesis. Dame 0.7 opens a
  loopback-only yellow-and-black command dashboard by default, unifying the
  four-member provider council with workstation, server, node, and repository
  status; `dame chat` preserves the terminal interface.
- `maxwell.macksie.com` (2026-07-30, Claude): full medieval retheme. One
  consolidated gold-and-black `styles.css` (was two conflicting palettes,
  several components never themed). Manor rebuilt as the actual
  dashboard/launcher with a live 18-Ward directory grid
  (`assets/wards-data.js` is the canonical Ward list). Plaza (the Wall),
  Harp (music player), and Forge (real link to `git.macksie.com`) are live
  single-Ward pages; the remaining 15 are honest placeholders stating real
  status. The Genesis Charter is now actually published at
  `maxwell.macksie.com/charter/`, verbatim from `docs/MACKSIE_CHARTER.md`,
  and linked from Manor — it was written but never live before this. Fixed
  a real bug in the process: `[hidden]` was losing to `.compose-box`'s own
  `display: grid` by CSS origin rules, so the login/compose toggle never
  actually hid the logged-out box.

Repository state remains authoritative. Do not claim completion without
inspection and applicable tests.

Do not reintroduce WordPress or WooCommerce as the core architecture.

## Immediate milestone

The immediate product is a convincing two-person Macksie network:

1. Secure identities and login.
2. Maxwell and Scarlett profiles.
3. Profile editing and customization.
4. Posts, comments, replies, and Top Friends.
5. Trusted-contact relationships.
6. Private messaging.
7. Picture upload, albums, and private picture sharing.
8. Notifications and responsive mobile layouts.
9. Persistent storage and backups.
10. Child-account and family controls.
11. A reviewed path to encryption and multi-device synchronization.
12. A small anonymous Troll Room with a charter, court roles, native voting,
    strong moderation, appeals, and no access to protected family identities.

Build one excellent node, make it repeatable, then grow the network.

## Priority social direction: Troll mode

After the Maxwell-and-Scarlett private relationship boundaries are working,
build the smallest safe anonymous public-space proof described above. Troll
mode is a distinct participation context, not a hidden alternate setting on a
normal profile. It is privately owned by the account but publicly separated
from it. It must never silently merge pseudonymous activity into a person's
named profile, expose the private link, or reuse private relationship data for
recommendations.

Moderation is part of the protocol and product architecture, not an afterthought.
Define signed moderation events, community-scoped roles, report and appeal
flows, local blocklists, rate-limit signals, and minimal evidence retention
before attempting large public rooms or discovery feeds.

Voting is likewise part of the protocol. Define signed proposal, eligibility,
ballot, delegation, result, enactment, recall, and appeal events. The first
implementation should favor a small understandable room constitution over a
general-purpose political system.

## Priority network direction: The Commons

After the identity-root, delegated-node, and public Core trust boundaries are
reviewed, prioritize a small real Commons proof:

1. Define authenticated encrypted-chunk and signed storage-lease formats.
2. Let a node donate an exact storage and monthly-bandwidth allowance.
3. Encrypt and erasure-code one test object locally.
4. Distribute fragments across independently authorized Maxwell and Scarlett
   nodes.
5. Remove one available copy and prove recovery from the remaining fragments.
6. Enforce quotas and bandwidth locally on every donating node.
7. Add possession checks, redundancy monitoring, and automatic repair.

Do not use convergent cross-user encryption merely to gain deduplication; it
can reveal whether another user possesses known content. The product and
protocol name is always **The Commons**; do not substitute alternate names.
Do not describe The Commons as malware in public product or security
documentation. The useful
"virus" metaphor means rapid voluntary growth and resilience through many
consenting nodes, never unauthorized installation, access, storage, execution,
or resource use.

## Vouch: web-of-trust admission and constrained nodes

Macksie has no central account authority. Trust has to come from people who
already trust each other:

> No cloud storage. Macksie users are the cloud storage. You only need a
> couple of trusted people, and the network stays alive through them.

**Vouch** is the signed, revocable attestation that lets one Macksie identity
extend trust to another, gating Kinship guardian eligibility, Commons donor
admission (its missing Sybil-resistance mechanism), and Troll Room graduated
trust without ever breaking Troll anonymity. It is distinct from Pairing:
Pairing joins a new device to one's own existing identity; Vouch connects two
different identities. The full doctrine is in `docs/VOUCH_PROTOCOL_V1.md`.

Node participation must account for constrained hardware, not assume every
node is a phone or desktop with ample storage and bandwidth. Every node
publishes a signed capacity manifest (storage quota, bandwidth budget, role
class) extending The Commons' donor limits to all sync behavior. The
**Relay/Backup node** role class is a minimal-mode Core for exactly this: an
Android TV box with an external USB drive is the first concrete target,
serving Beacon/discovery and bounded encrypted-fragment storage without
running the full social/profile experience. Family members share storage this
way by default once vouched into each other's trust graph; close friends get
the same mechanism at a smaller, explicitly bounded quota — there is no
separate product tier, only a smaller declared quota and narrower vouch scope.

## Funding

Do not fund Macksie by selling personal data or manipulating attention.
Potential revenue includes managed nodes, encrypted backup and continuity,
Macksie Box hardware, Creator Pro infrastructure, founder memberships,
deliverable-based crowdfunding, grants, direct Lightning support, professional
services, and community bounties.

Creators retain ownership, attribution, audience relationships, and payment
routes. Self-hosting remains possible without payment.

## Development discipline

Before work:

- Inspect `pwd`, repository root, Git status, branch, and recent commits.
- Read existing code before replacing it.
- Preserve unrelated changes.

Never:

- Expose or commit secrets, keys, databases, messages, or uploaded media.
- Run destructive Git or filesystem operations without explicit approval.
- Force-push without explicit justification and permission.
- Claim tests, commands, deployments, or provider responses that did not
  actually occur.

Prefer coherent milestones, focused commits, and the repository's existing
package managers and validation tools. Report files changed, commands run,
tests, limitations, and Git status.

## Long-term destination

Macksie becomes an operating system for a user-owned digital life: one owned
identity for communication, photos, publishing, music, video, files, backups,
games, cameras, commerce, creator support, local AI, and essential offline
operation.

The experience is unified. The architecture is modular. The user remains the
owner.
