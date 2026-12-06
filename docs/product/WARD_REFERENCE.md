# The Eighteen Wards

This is the product boundary reference for Macksie's built-in apps. Each Ward
has its own job and data boundary inside the Macksie personal-computing home.
Wards ship together initially; a Ward does not need a separate installer to
feel like an app. Future independent packages belong to Forge and must use
reviewed capability contracts.

The ordered catalog and public display labels live in
[`web/shared/wards-data.js`](../../web/shared/wards-data.js). The frontend
projection lives in `frontend/src/data/wards.js`. Actual code status and
evidence live in [`IMPLEMENTATION_STATUS.md`](../IMPLEMENTATION_STATUS.md).
Do not mark a Ward live based on its name, screen, route, or design alone.
The release bar and current sequence are in
[`ALL_WARDS_COMPLETION_PLAN.md`](../ALL_WARDS_COMPLETION_PLAN.md).

| Ward | Product boundary | Keep this elsewhere |
|------|------------------|---------------------|
| **Manor** | Personal home, launcher, settings, identity front door, and entry to the other Wards. | System-level device management belongs to Android or the Macksie OS image. |
| **Plaza** | Public posts, topics, replies, and community discussion. | Private direct messages are shared Com; scoped safety decisions belong to Sentinel and community governance. |
| **Herald** | Publishing articles, newsletters, books, and RSS under the author's identity. | Direct messages remain shared Com. News aggregation and recommendation are not Herald's job. |
| **Portrait** | Private and shared photos, albums, biographies, and memorials. | A public profile is Manor's front door; it does not publish every Portrait record. |
| **Court** | Scoped proposals, ballots, results, disputes, and appeals for groups that choose to use them. | Court has no legal authority and does not silently moderate all of Macksie. |
| **Vault** | Owner-controlled files, folders, storage, explicit sharing, and portable export. | Recovery authority and encrypted backup are separate platform capabilities. |
| **Sanctuary** | An optional kindness-focused feed that changes a person's view without deleting the source post. | Private account-protection rules stay in Core; backup/recovery are shared platform services. |
| **Beacon** | Nearby/offline discovery and authenticated store-and-forward communication. | No VPN exits, camera surveillance, or trust granted merely because a device was discovered. |
| **Harp** | Personal music library, creator-authorized releases, podcasts, and radio. | Payment settlement belongs to Treasury; public music hosting requires rights, takedowns, and storage controls. |
| **Ivy** | Short-video upload, sharing, captions, moderation, and an understandable feed. | Attribution may reference Harp; rights and moderation are required before broad public hosting. |
| **Treasury** | Noncustodial payment connections, invoices, verification, receipts, and value settlement. | Macksie must not hold customer balances or reuse identity keys as wallet keys. |
| **Patronage** | One-time support, crowdfunding, memberships, and bounties with explicit goals and terms. | The payment rail belongs to Treasury; project updates, fulfillment, and refunds remain visible. |
| **Faire** | Person-to-person listings, offers, purchases, and fulfillment for goods and services. | Payment processing belongs to Treasury/provider integrations; disputes and seller duties must be explicit. |
| **Guild** | Groups and shared projects with membership, roles, discussion, tasks, and shared files. | Extension and application discovery belongs to Forge; personal Git hosting is a separate service. |
| **Melee** | Game discovery, free-play sessions, invitations, confirmed results, and tournaments. | No paid entry, prizes, ROM hosting, or real-money competition before rights and legal review. |
| **Sentinel** | Reports, moderation queues, scoped safety actions, access reviews, security alerts, and review trails. | Camera monitoring and VPN/privacy exit services are out of scope. |
| **Chronicle** | An owner's private, exportable timeline of events and memories they can access. | News feeds and community-ranked search belong outside Chronicle. |
| **Forge** | Discovery and distribution of apps, extensions, and themes with narrow, reviewable permissions. | Existing Git hosting can hold source; Forge is not another Git server and must not run arbitrary code without sandboxing. |

## Shared product contracts

- The Keep/Core provides identity, cryptographic signing, authorization, local
  APIs, sync, and continuity; it does not become a monolith that owns each
  Ward's product behavior.
- Com provides private person-to-person communication across the shell and
  Ward apps. Com is not a nineteenth Ward and is not a synonym for Herald.
- Manor can present public information and private owner tools at one address;
  the server must enforce the distinction after sign-in. Hiding private data
  with client styling is never an access-control boundary.
- Each Ward has a separate persistence/API boundary and explicit capabilities.
  A broken optional Ward must not compromise identity, Kin, or another Ward.
- Payments are opt-in per object and cannot determine a person's right to
  communicate or participate. No payment UI is live until a provider actually
  verifies and settles the payment.
- “Built-in app” describes the experience and navigation. It does not mean
  every Ward is implemented, production-ready, or separately installable.
