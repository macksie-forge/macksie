# Macksie Final Vision v1

Status: authoritative implementation contract  
Source: the six concept boards in `/mnt/STORAGE/Macksie/Concepts/`  
Date locked: 2026-08-01

This specification translates Maxwell's final visual boards into one coherent,
testable product. The images define the target composition and feature set;
repository code and real diagnostics remain authoritative about what currently
works. A screen may not present concept data as live state.

## Product model

Macksie is one lightweight, local-first app with five permanent shell
destinations:

1. **Home** opens Manor.
2. **Modules** opens the 18-Ward launcher and the last active Ward.
3. **Macksie mark** returns to the owner's local front door.
4. **Messages** opens Com as a global communication surface.
5. **Profile** opens Portrait.

The final launcher contains Manor, Plaza, Herald, Portrait, Court, Vault,
Sanctuary, Beacon, Harp, Ivy, Treasury, Patronage, Faire, Guild, Melee,
Sentinel, Chronicle, and Forge. Com is global shell infrastructure as well as
Herald's current messaging surface; neither shortcut changes the canonical
Ward set.

Every surface shares one owner identity, device trust set, resource graph,
notification stream, search contract, offline vocabulary, and permission
engine. Dame is outside this system and has no Core or Kin role.

## Shared visual contract

- Near-black canvas with fine warm-gold borders and extremely restrained glow.
- Square or subtly clipped panels; no soft consumer-app cards.
- Compact condensed labels, uppercase section headers, tab underlines, and
  gold as the only primary action color.
- Persistent module name at top left; search, notifications, and contextual
  action at top right.
- Persistent five-destination bottom navigation on phone.
- Dense, vertically scrollable cards with 8–12 px gaps and clear hierarchy.
- Green means verified healthy/available, amber means pending/degraded, and
  red means failed/revoked. Text always accompanies color.
- Empty, offline, unknown, pending, failed, and revoked states retain the same
  geometry as live states to prevent layout jumps.

Concept portraits, balances, media, usernames, counts, rankings, products, and
activity are illustrative only. They must never ship as fabricated live data.

## Screen and feature contract

### Manor — home and hub

- Owner banner, roles, node status, sync status, recent activity, editable
  quick launch, storage allocation, reputation evidence, and persistent media
  player.
- Quick launch deep-links into modules without losing owner or node context.
- Reputation is evidence-backed and portable; never a hidden social score.

### Plaza — connect, share, discover

- Feed/following/circles/discover tabs; text, photo, music, poll, and event
  composer; posts, reactions, replies, saves, and presence strip.
- Ranking is owner/community selected and explainable; no opaque engagement
  algorithm.
- A Plaza post references shared resources rather than copying media blobs.

### Herald — news, drops, official updates

- Bulletins/top stories/announcements tabs; verified source identity; featured
  and ordinary bulletins; story cards; saves, discussion, and provenance.
- Herald publication can reference Treasury reports, Faire assemblies, Guild
  work, and Chronicle entries through typed resource links.

### Portrait — identity, reputation, legacy

- Owner portrait and banner, address, biography, location, verified links,
  evidence-backed badges, reputation history, follower/following/post counts,
  gallery, and recent posts.
- Protected-child policy is never a public badge. Audience selection and exact
  publication grants precede every private asset exposure.

### Court — govern, propose, decide

- Overview/proposals/cases/archive tabs; signed proposals; for/against/abstain;
  duration, participation, results, community cases, guardian review, appeals,
  and personal participation evidence.
- Eligibility, quorum, threshold, secrecy, and result finality are explicit.
  Unknown fields are never inferred.

### Guild — groups, collaborate, achieve

- Guild identity, membership and role, channels, presence, scoped roles,
  shared tasks, progress, events, group chat, files, and governance.
- Guild roles become scoped Kin grants, never global account privilege.

### Beacon — local network, broadcast, sync

- Mesh strength and topology, this-node identity, nearby devices, last seen,
  online/offline distinction, owner identity, broadcasts, sync state, and
  explicit on-device data state.
- Pairing is an intentional trust ceremony; discovery alone grants nothing.

### Harp — music, create, publish

- Studio/playlists/explore/feed tabs; track metadata, waveform, transport,
  record/instrument/effects/mix/master tools, multitrack list, collections,
  and publication.
- Heavy audio processing is an attached module. Core stores signed metadata,
  resource links, rights, and publication state.

### Ivy — short video, share, discover

- For-you/trending/following tabs, vertically focused player, creator and
  provenance, reaction/reply/share/save controls, captions/tags, creation, and
  trending clips.
- “Knowledge and learn” is a supported Ivy collection/category, reconciling
  the launcher subtitle with the short-video screen rather than redefining
  the module.

### Treasury — wallet and payments

- Wallet/activity/send/receive tabs; available/pending/locked balances,
  send/receive/scan, signed transaction history, rail/provenance labels, and
  transparency reports.
- Identity keys and payment keys remain separate. Macksie is noncustodial and
  does not require a token to communicate.

### Patronage — support and memberships

- Overview/memberships/supporters/goals tabs; aggregate owner support, creator
  memberships, tier management, campaigns, progress, remaining time, and
  Treasury-backed payments.
- A membership is a signed entitlement with bounded scope and duration.

### Faire — marketplace and exchange

- Search, discover/categories/orders/sell tabs, marketplace introduction,
  featured listings, creator cards, ratings with provenance, recent listings,
  orders, and seller tools.
- Listings reference Portrait identity, Vault assets, Treasury invoices, and
  Kin delivery rights; no module duplicates ownership records.

### Vault — storage, assets, control

- Storage allocation by type, folders, recent files, private collections,
  search, import/export, upload/download, and exact share actions.
- Storage, content access, restoration, and recovery are always separate
  permissions. No view implies a backup holder can decrypt content.

### Sanctuary — private, encrypted, yours

- Lock state, on-device encryption state, encrypted notes, journal, safe
  contacts, and private circles.
- Sanctuary is the owner's private space. Continuity/recovery evidence may be
  linked from it but is implemented by the continuity subsystem, not exposed
  as readable backup content.

### Sentinel — security, health, protection

- Security posture, last scan, scan action, device trust, backup evidence,
  alerts, privacy permissions, and node health.
- “Protected,” “secure,” “synced,” and “all good” appear only after their exact
  checks pass. Unknown checks are shown as unknown.

### Chronicle — history, memories, archive

- Timeline/memories/legacy/archive tabs; typed signed events, filters, private
  entries, saved media, continuity state, and portable export.
- Chronicle consumes signed events from every module without becoming a
  surveillance log or public activity graph.

### Melee — games, arcade, compete

- Arcade/multiplayer/tournaments/achievements tabs; attached game library,
  friend presence, lobby state, tournaments, progress, and evidence-backed
  achievements.
- Emulators and games attach to Macksie; they are not embedded in Core.

### All Wards

- Exact 18-Ward grid, consistent icons and subtitles, current implementation
  state, keyboard/touch navigation, and optional attached-module section.
- Foretold or unavailable modules remain navigable explanations and are never
  populated with fictional live state.

## Seamless cross-module architecture

Every durable object uses a typed resource reference:

```text
macksie:<module>/<owner-identity>/<resource-id>@<version>
```

The reference identifies metadata; content keys and bytes remain in their
own permission domains. Cross-module actions create references plus explicit
grants, never hidden copies.

Examples:

- Harp publishes a track resource to Portrait and Plaza.
- Ivy reuses the same Vault media resource and attaches a short-video
  presentation without duplicating ownership.
- Faire sells a signed listing whose fulfillment grant references a Vault
  asset and whose invoice references Treasury.
- Patronage payment creates a Treasury event and a bounded membership grant.
- Guild tasks and events may be announced in Plaza or Herald through links.
- Court decisions and appeals create Chronicle events with verifiable source
  signatures.
- Sentinel displays evidence emitted by Core checks; it never owns policy.

## Shared state vocabulary

All surfaces use these machine-readable states and matching plain language:

- `local`: committed on this device only;
- `queued`: waiting for a peer or transport;
- `delivered`: accepted by the destination Core;
- `synced`: relevant peers agree on the current event set;
- `verified`: signature and required evidence checked locally;
- `degraded`: usable with a named missing guarantee;
- `offline`: no current route, with local state still available;
- `revoked`: future authority denied; received plaintext may remain;
- `unknown`: evidence could not be gathered;
- `failed`: attempted operation did not commit.

No module invents synonyms that weaken these meanings.

## Implementation boundaries

- Core remains small: identity, device trust, Kin authorization, typed resource
  references, event log, encrypted messaging envelopes, continuity, and local
  module registration.
- Feature-heavy media editors, games, commerce adapters, payment nodes, and
  developer tooling attach through narrow module contracts.
- Modules cannot read another module's data directly. They request a typed
  reference and pass Kin authorization.
- UI composition may combine many modules while their storage and authority
  remain separate.
- Dame remains Maxwell's private AI outside Core, Kin, module governance,
  security authority, and task assignment.

## Validation contract

Each module milestone requires:

1. a 390 × 844 phone screenshot compared with its final concept screen;
2. a 1440 × 1000 desktop adaptation using the same information hierarchy;
3. keyboard and pointer/touch paths for every enabled control;
4. live, empty, offline, pending, error, and revoked states as applicable;
5. Core/API tests for every claimed durable action;
6. no concept-only data presented as real;
7. identical state meaning and Kin decisions on web, Linux, Android, and OS.

## Prime Directive

The Prime Directive is Step 10: public launch of the validated Macksie
protocol and its release surfaces. The internal `prime-directive.sh` sweep is
a readiness test only and must be renamed or clearly labeled before launch so
it cannot be confused with the public-release command.
