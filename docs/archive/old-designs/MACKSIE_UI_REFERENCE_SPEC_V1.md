# Macksie UI Reference Specification v1

Status: superseded by `MACKSIE_FINAL_VISION_V1.md` for final implementation  
Date: 2026-08-01  
Authority: the twelve non-sensitive black-and-gold product images on Maxwell's
Desktop, interpreted alongside the Charter design system and canonical Ward
data. The driver's-license photograph is explicitly excluded from all product,
test, design, and training use.

The six boards in `/mnt/STORAGE/Macksie/Concepts/` were later designated by
Maxwell as the final vision. `MACKSIE_FINAL_VISION_V1.md` is authoritative when
the earlier reference set differs.

## Product direction

Macksie is a personal operating environment, not a collection of unrelated
web pages. It opens into a persistent shell, keeps identity and node state
visible, and lets a person enter independently useful module worlds without
losing their place. It should feel like a sovereign workstation: dense,
deliberate, tactile, customizable, and alive on the person's own hardware.

The implementation must combine the reference set's two compatible modes:

- **Working OS:** near-black, warm gold, compact monospace labels, serif Ward
  titles, bordered panels, persistent navigation, honest green/amber/red state.
- **Personal worlds:** each Ward may carry a restrained accent and atmosphere
  while retaining the shell, permissions, identity, and Kin behavior.

The yellow-and-black Macksie flag remains permanent. Multicolor Ward accents
are subordinate identity colors, never a replacement brand.

## Reference inventory

### Primary application references

| File | Required surface or behavior |
| --- | --- |
| `22d1b710-…png` | Dense Manor dashboard, 18-Ward rail/dock, Beacon topology, Sentinel health, media, activity, Vault, Court, Chronicle |
| `52fafcbd-…png` | Responsive Home/Profile across phone, desktop, and laptop; quick launch, feed, status, groups, player |
| `9d25a4d2-…png` | Com conversations, voice rooms, group chat, video-call presentation, shared files, node state |
| `adf80da3-…png` | Portrait profile, friends, posts, badges, playlist, creator/group panels, responsive parity |
| `fce9436d-…png` | Customizable Home spaces/widgets across phone, desktop, and tablet |
| `d865d6af-…png` | Parchment working views for Manor, Plaza, Herald, Portrait, Court, Vault, Sanctuary, Beacon, Harp, Ivy |
| `2c72c38e-…png` | Ward-specific atmospheric colors with a persistent 18-Ward shell and bottom launcher |

### Protocol and conceptual references

| File | Required principle or primitive |
| --- | --- |
| `a5d20c0b-…png` | Identity, modules, owned data, reputation, Guilds, creator earnings, governance, interoperability, privacy, Chronicle |
| `9975bfce-…png` | Sovereign identity, modules-not-algorithms, portable export, free interoperability, community tools, private access, economy, publishing, voting, legacy |
| `689004eb-…png` | Manor-as-home, signal-based social, verified Herald, sacred privacy, value flows, Guild projects, Sentinel/Court protection |
| `6fd0ee8f-…png` | Movable module windows, manor:// vocabulary, composability, retro terminal/pixel personality, multiple simultaneous Wards |
| `ad27e543-…png` | One identity, interconnected Ward universes, cross-module assets, aligned social graph, collection, Patronage, meaningful reputation, export |

UUID filenames are recorded only as local design references; application code
must not depend on Desktop paths or ship the mockup images as product assets.

## Canonical shell

Every first-party surface uses the same shell contract:

1. A persistent Macksie mark and owner identity entry.
2. A Ward launcher containing all 18 canonical Wards.
3. Current node name and local/online/offline state.
4. Trusted-device and synchronization state that never overclaims delivery.
5. Notifications, search, settings, and identity-mode controls.
6. A content workspace capable of one focused Ward or multiple tiled windows.
7. Desktop left rail plus optional bottom dock; compact mobile bottom dock.
8. A stable route/deep-link contract, with `macksie://` presentation allowed
   while HTTPS remains the interoperable external form.

The shell must survive Core unavailability. It should say what is unavailable,
keep locally cached work reachable, and never convert an error into “online.”

## Visual tokens

- Base black: `#050606`; raised black: `#0b0d0d` to `#141412`.
- Flag gold: `#f5b916`; bright control gold: `#ffd44a`.
- Warm parchment: `#eee4ca`; parchment ink: `#17140e`.
- Healthy: restrained green; pending/degraded: amber; failed/revoked: dark red.
- Borders are always visible and generally 1px. Corners are small (0–8px),
  never soft consumer-app bubbles.
- Serif is reserved for Ward/proclamation identity. Monospace carries protocol,
  status, metadata, addresses, timestamps, and control labels. A compact sans
  may carry conversational content.
- Texture may suggest CRT phosphor, paper grain, grid lines, or aged metal but
  must not lower content contrast or become a bitmap dependency.
- Ward accents are restrained: Manor violet, Plaza green, Herald ochre,
  Portrait rose, Court steel/lilac, Vault blue, Sanctuary green, Beacon blue,
  Treasury gold, Guild teal. Flag gold remains present in the shell.

## Interaction contract

The visual references imply real behavior. The following cannot be static
decoration:

- Ward navigation, tabs, notifications, search, settings, and responsive dock.
- Widget/module add, remove, reorder, focus, and persisted layout.
- Feed composition, filters, reactions, comments, and honest local submission.
- Profile editing, audience selection, galleries, badges, friends, and music.
- Com conversation selection, encrypted composition, attachments, offline
  outbox, sent/pending/delivered/read state, and group membership.
- Beacon peer discovery, last-seen state, trusted/untrusted distinction, and
  pairing entry.
- Vault listing, upload/download, exact sharing grants, export, and separation
  of storage/content/recovery permissions.
- Court proposals and ballots with eligibility, duration, quorum, threshold,
  privacy, results, and appeals.
- Guild membership, scoped roles, projects, activity, treasury, and governance.
- Chronicle signed history, continuity/recovery state, and portable export.
- Sentinel security health, actionable findings, audit evidence, and no false
  “secure” badge when checks are unknown.

## Ward map

The canonical list is Manor, Plaza, Herald, Portrait, Vault, Sanctuary,
Beacon, Harp, Ivy, Treasury, Patronage, Faire, Guild, Melee, Sentinel,
Chronicle, Forge, and Court. `web/maxwell-profile/site/assets/wards-data.js`
remains authoritative if naming or ordering differs elsewhere.

Personal assistants are outside this map. Dame is Maxwell's private AI and has
no Core, Kin, Ward, protocol-governance, security, or task-assignment role.

Each Ward must declare one of three honest implementation states:

- **Live:** backed by working local data and actions.
- **In development:** bounded prototype with explicit missing behavior.
- **Foretold:** navigable explanation, never fabricated live content.

## Responsive requirements

- Desktop (>= 1180px): persistent rail, top node bar, dense 3–5 column grid,
  optional dock, multi-window workspace.
- Tablet (700–1179px): compact rail or drawer, 2–3 columns, reorderable widgets.
- Phone (< 700px): focused single-column Ward, bottom dock, thumb-sized primary
  actions, no horizontally compressed desktop panels.
- Functional state, terminology, permissions, and Kin results must be identical
  across web/Linux, Android, and Macksie OS even when layout changes.

## Accessibility and truthfulness

- Keyboard access, visible focus, semantic controls, reduced-motion support,
  minimum touch targets, and contrast are release requirements.
- Color never carries state alone; every state includes plain language.
- Protected-child status never appears as a public profile badge.
- Troll ownership links never appear in public UI or shared payloads.
- Revocation is always described as preventing future access; it never claims
  to erase plaintext already received.
- Example identity is Maxwell. Private hostnames, personal data, private media,
  and secrets never enter fixtures or screenshots.

## Definition of visual completion

Completion requires more than resemblance to one image. For every implemented
surface there must be:

1. a desktop screenshot compared against the corresponding reference;
2. a phone screenshot proving intentional reflow;
3. working keyboard and pointer interactions;
4. live, offline, pending, empty, error, and revoked states where relevant;
5. no placeholder presented as live data;
6. the same Kin authorization outcome on web/Linux, Android, and OS surfaces.

This document locks the reference interpretation. Any intentional departure
must be recorded here with its product, security, or accessibility reason.
