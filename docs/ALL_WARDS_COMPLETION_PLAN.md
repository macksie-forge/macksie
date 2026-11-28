# Macksie Ward Completion Program

**Status:** Active plan; working product scope chosen, implementation audit in progress
**Prepared:** 2026-10-18
**Scope:** The 18 Wards in `web/shared/wards-data.js`. Directory, Commons, and Dame are adjacent/future concepts in the desktop notes, not part of the current 18-Ward catalog.

**Product frame:** Follow `docs/product/MACKSIE_PERSONAL_COMPUTING_VISION.md`.
Manor is the computing home; Wards are first-party apps/workspaces inside it.
They ship together initially and retain clear independent boundaries. Android
is an optional Home-screen launcher and Macksie node, not a replacement OS.

## Goal

Make all 18 Wards useful, safe, and interoperable parts of one user-owned system. A Rust type, route, demo screen, or design document alone does not make a Ward complete. Each Ward must have a deliberately small first release, real data paths, clear permissions, honest failure states, export/recovery behavior, and a working experience on the surfaces Macksie supports.

“Complete” means the Ward's agreed v1 scope is shippable and maintainable. It does not mean implementing every future idea in the Blueprint (for example paid-entry games, custodial payments, or radio mesh) before the basic product works.

All 18 Wards remain in the product scope. Beacon is deliberately on hold for
implementation while the other Wards move forward; preserve it as Maxwell's
long-term dream app and keep its prototype and gaps documented. The sequence
below is otherwise a dependency and integration guide, not a queue that parks
lower-listed Wards. Build independently where possible, connect shared services
as they become ready, and keep each Ward's unfinished work visible. External
requirements (provider approval, credentials, legal operations, or deployment
access) are tracked as concrete tasks while local implementation continues.

## Baseline and important discrepancies

The repository's implementation inventory is dated 2026-08-02. It is a useful starting point, not verified current production evidence. It says the 18 Ward backends range from stubs/design-only to working locally; none of the latter should be advertised as production-ready solely because code exists. For product scope, the October 14, 2026 desktop Protocol and Blueprint are the latest supplied input and take precedence over older Ward descriptions elsewhere in the repository. The Canonical Vision remains the north star for the system's principles.

Current project truth criteria in `docs/V1_FINISH_LINE_ENGINEERING_PLAN.md` define LIVE as a real experience, API, authorization, offline/error behavior, privacy review, end-to-end evidence, export/backup behavior, and documentation. Keep that bar. Promote one Ward at a time only when the evidence exists.

Older plans disagree on several Ward boundaries. To keep development moving, these are the working product decisions for this program. They preserve the recent product ideas and keep unrelated jobs out of the same Ward:

- **Herald** publishes articles, newsletters, books, and RSS. Direct messages remain a shared communication capability (Com), not a separate Ward.
- **Sanctuary** is the optional kindness-focused feed. Private account-protection rules are core policy; backup and recovery are shared platform services.
- **Sentinel** is the safety center: user reports, moderation queues, scoped safety actions, access reviews, and security alerts. Cameras and VPN/privacy exits are separate products and out of scope.
- **Guild** is for groups and shared projects. **Forge** is the extension, app, and theme ecosystem; it may use existing Git hosting rather than become another git service.
- **Chronicle** is an owner's private, exportable timeline. News aggregation belongs in Herald.
- **Portrait** is private and shared photos, albums, biographies, and memorials. A public profile is the identity's front door, not the entire Portrait Ward.
- **Plaza** is public posts and community discussion. **Beacon** is nearby/offline discovery and store-and-forward communication.
- **Treasury, Faire, Patronage, Ivy, Harp, Melee, Court, Manor, and Vault** keep the product purposes described in the October desktop notes and v1 engineering plan, with the exclusions and safety gates below.

These boundaries replace conflicting descriptions as implementation proceeds. The audit maps existing code to them and preserves reusable parts rather than deleting working code to make names line up.

The current implementation pass adds a local Herald publishing slice: signed
drafts, explicit publish/unpublish, owner JSON export, LAN RSS/read routes,
and an in-app reader for four fixed BBC/Guardian starter feeds. Core fetches
only reviewed feed IDs with redirects disabled, a timeout, and a response-size
cap; Herald displays summaries and links to the publisher rather than
republishing feed content.
It remains a prototype until the acceptance checklist below is met. Public
hosting, identity-key certification, newsletter delivery, payments,
moderation, cross-node discovery, independent-device proof, and a frontend
release build remain open. This slice does not bypass the dependency order for
promoting Herald to LIVE.

Sanctuary now has a separate local feed slice over signed Plaza posts. The
owner may include selected topics and mute exact authors or literal phrases;
these filters alter only that private view. Automatic tone classification,
cross-device preference sync, reporting/moderation integration, independent-
device proof, and release verification remain open. Backup, recovery, and
account-protection policy remain shared Core services rather than Sanctuary's
primary job.

Chronicle now exposes a private owner timeline over existing application
events, allows signed local memories, exports records plus deletion
tombstones, and deletes an event without allowing same-ID republish on that
Core. Cross-device sync, archive import/restore, independent signature
verification, and release proof remain open.

Sentinel now persists reports from its local owner UI and authenticated Bridge
sessions into a private queue, and appends signed owner decisions without
mutating the original report. Follow-up stays open; dismiss/referral closes
the local review. Court now accepts appeals against local moderation notices
and records a device-signed review. Role-separated review authority,
cross-node action propagation, reporter notifications, access reviews,
escalation staffing, and release proof remain open.

Ivy now has a local upload/library/player surface. New uploads use signed v2
metadata, default to private, have a 64 MiB file cap, 500-video/4 GiB library
limits, and duration/extension limits, and can be explicitly published to
the LAN only after a rights/permission attestation. The UI hides adult-labeled and unclassified videos by default;
those self-reported labels are not verification. Transcoding, captions,
quotas, community moderation, formal rights handling, and cross-node delivery
remain active implementation work.

Forge now has a separate Ward catalog page that links built-in apps and
describes the still-missing extension trust pipeline. Macksie Git remains a
separate Forgejo service; the marketing copy no longer claims that Lightning
sales, Faire checkout, or extension distribution already work.

Treasury now stores signed creator/collaborator value blocks, validates split
arithmetic, supports private or LAN-public terms, and exposes a catalog UI.
Harp can attach a value block to an owned Vault audio file. This is creator
metadata only; no wallet, invoice, payment, settlement, card, refund, or
entitlement path is connected yet.

Patronage now connects the previously unreferenced signed campaign store to
Core startup, owner-only mutation/export routes, LAN reads of open campaigns,
and a desktop Ward screen. Drafts, paused/closed campaigns, and campaigns past
their deadline are excluded from LAN reads. Campaigns and updates survive reload
with verified signatures. Payments, memberships, organizer verification, and
release/device proof remain open.

## Completion sequence

The sequence is dependency-led, not a promise of calendar dates. It can be re-estimated after a fresh audit and a working cross-device proof.

### 0. Reconcile scope and truth

1. Re-read the current code, deployment state, and desktop notes; update the dated implementation inventory with evidence and unknowns.
2. Align implementation, docs, and public descriptions to the working Ward boundaries above. Identify shared platform services separately from Wards.
3. Replace the stale v1.0 roadmap that promises a fixed Ward count/payment scope with one prioritized release plan.
4. Make public status labels distinguish **LIVE**, **Preview**, **In development**, and **Future**. “Live” requires the full acceptance bar below.

### 1. Stabilize shared foundations

Complete identity-neutral node boundaries, Kin grants and revocations, device pairing, authenticated APIs, portable export/import, backup and restore, migration discipline, privacy/security review, and release automation. Add explicit extension boundaries so optional Wards cannot weaken identity, storage, or messaging. Keep the shared core small and Ward failures isolated.

### 2. Finish the daily-use foundation

Recommended order:

1. **Manor** — identity and device overview, node status, settings, Ward entry, desktop/Android app launch, export/delete, recovery guidance.
2. **Herald** — articles, newsletters, books, and RSS, with portable author-owned content. Keep direct messages under the shared Com capability; ship publishing after identity, permissions, export, and moderation are in place.
3. **Vault** — usable file/folder flows, client-side encryption and key recovery, explicit sharing, storage limits, export, and honest irrecoverable-loss messaging.
4. **Portrait** — private and shared albums, per-item permissions, public gallery as explicit opt-in, and reliable photo import/export.
5. **Plaza** — signed posts/comments, explicit visibility, follows/feeds, blocking/muting, reports/moderation, pagination, rate limits, and export.

### 3. Prove resilience and safe operation

1. **Sanctuary** — a user-controlled kindness feed that filters its own view without hiding or deleting the original post. Keep sensitive account policy private in Core. Backup/restore belongs in a shared platform service.
2. **Sentinel** — reporting, moderation queues, scoped account actions, access reviews, security alerts, and incident audit trails. Do not add camera surveillance or VPN exit features under this name.
3. **Chronicle** — private, exportable timelines over events the owner can access; define deletion/tombstone behavior. Keep news aggregation in Herald.

**Beacon (implementation hold):** retain the Ward, its discovery prototype, and
the dream-app vision. Resume deeper networking work after Maxwell asks to bring
it back into active development; no radio, mesh, or privacy-network claims should
be added to product copy in the meantime.

### 4. Finish creator and collaboration Wards

1. **Harp** — private owned-library playback, Podcast Index discovery, and artist-authorized publishing; build playback and creator controls alongside Treasury integration. Rights and takedown operations are required for broad public music hosting.
2. **Guild** — groups, roles, shared discussion/tasks/files, invitation/revocation, and member export. Leave optional git hosting to Forge.
3. **Court** — scoped proposals and dispute evidence, appeals, conflicts of interest, and transparent outcomes. It cannot claim legal authority.
4. **Forge** — safe extension/API discovery and permissions first; sandboxing, review, signing, and rollback before arbitrary app execution.
5. **Melee** — user-supplied game files run locally in an in-browser emulator; next add free-play sessions, invitations, and opponent-confirmed results. Do not provide ROM downloads or paid entry, prizes, or real-money competition without rights and legal review.

### 5. Build commerce and new media after safety gates

1. **Treasury** — connect a reviewed noncustodial wallet flow to the signed terms; add signed invoices/receipts, settlement verification, retries, refunds/disputes, privacy minimization, and wallet revocation. Keep the new manifest work active while the payment adapter is built; do not custody funds in v1.
2. **Faire** — seller profiles and product listings first, then checkout only with a processor that pays sellers directly and provides refunds/tax workflows. Disclose fees and seller obligations.
3. **Patronage** — one-time support before recurring gifts; goals, updates, refund rules, organizer verification, and transparent processor fees.
4. **Ivy** — short-video upload, transcode, moderation, captions, storage quotas, rights handling, and cost controls before feeds/recommendations. Keep a chronological/following feed as the default.

This order makes payments, video costs, moderation, and legal operations explicit instead of making them prerequisites for the core social/file product.

## Per-Ward acceptance checklist

Each Ward needs a reviewed scope sheet and these evidence items before LIVE:

- A named owner and user-facing purpose; one clear v1 scope and explicit exclusions.
- A non-placeholder desktop/web experience; Android experience or documented mobile subset.
- A real API and persistent data model, with migrations and versioned compatibility.
- Kin authorization for private or relationship-scoped data; least-authority grants and verified revocation.
- Loading, offline, pending, denied, failed, stale, and retry states that do not imply success prematurely.
- Privacy/data-retention review, abuse/report route where user content is involved, and security review for keys or payments.
- Export and restore behavior; deletion/tombstones do not resurrect after sync.
- End-to-end evidence across independent identities/devices, plus user and operator documentation.
- A failure-isolation check showing a broken optional Ward does not compromise Core, Kin, or other Wards.

## First execution tickets

1. Publish a short Ward charter per name using the working scope above.
2. Audit every Ward's current APIs, stores, UI surfaces, docs, and operational dependencies. Mark anything not inspected as unknown.
3. Reconcile `docs/IMPLEMENTATION_STATUS.md`, `web/shared/wards-data.js`, frontend Ward metadata, website cards, and roadmap from that audit.
4. Create one reusable readiness record per Ward with owner, scope, dependencies, evidence, and release blockers.
5. Run the first real two-identity proof for identity, grant, message, photo/file share, revocation, offline/reconnect, export, and restore.
6. Start implementation with the highest-priority failure found in the proof; close each ticket with evidence and update public labels only after acceptance.

## Decisions and help needed from Maxwell

No new decision is needed to continue the audit and foundation work. These Ward boundaries are the working defaults; Maxwell can steer any of them while implementation is local. As the product reaches external dependencies, Maxwell will need to provide or choose:

- A reachable support/contact address and moderation coverage before inviting broad public use.
- Legal review for terms/privacy, moderation and reporting procedures, copyrighted media, payments, fundraising, and any paid competition.
- Provider accounts and budget only when a concrete feature is ready (object storage/email/payment/video). Keep secrets out of the repository and never commit the Cloudflare Tunnel token from Desktop.
- A release operator to approve public deploys and domain/DNS changes after reviewing a concrete release candidate.

## Recommendation

First fix the security/recovery and multi-device foundations, then finish the smallest useful user journey end to end: create identity → connect a trusted person/device → send a private message → share one file/photo → revoke access → export and restore. This gives the rest of the Wards a real platform to build on and exposes architectural problems before money, video, or plugins multiply the cost.
