// Product boundaries and current state for Wards whose primary screen is
// still being built. Keep these descriptions aligned with the completion
// scope in docs/ALL_WARDS_COMPLETION_PLAN.md.
export const WARD_EXPLAINERS = {
  herald: {
    whatItWillBe: "Herald is Macksie's publishing app: articles, newsletters, books, and RSS, attached to the author who made them. Private drafts and published work have separate visibility.",
    whyItExists: "Your writing and readers should stay connected to you when you change devices or services. Publishing is a distinct job from private messaging.",
    whatYouCanDoNow: "Create and revise signed local drafts, publish or unpublish them on this computer, and export JSON or RSS. LAN readers can see published records. Public hosting, newsletter delivery, paid books, and cross-node discovery are not connected yet.",
  },
  portrait: {
    whatItWillBe: "Portrait keeps private and shared photos, albums, biographies, and memorials. A public profile is the front door to your identity, not the whole Portrait Ward.",
    whyItExists: "Photos and life stories can be personal, shared with a few people, or published. Each choice should be explicit and independently revocable where possible.",
    whatYouCanDoNow: "A local profile editor, Vault-backed gallery, and private album prototype are present. Saving a biography keeps it in this Core; it does not publish or grant access to it.",
  },
  court: {
    whatItWillBe: "Court records scoped proposals, ballots, results, and appeals for groups that choose to use them.",
    whyItExists: "People need a reviewable way to make shared decisions without pretending a Macksie vote has legal authority over anyone.",
    whatYouCanDoNow: "The desktop prototype creates local signed proposals and votes. Eligibility, independent multi-node tallying, appeals workflow, and legal authority are not established by this screen.",
  },
  vault: {
    whatItWillBe: "Vault is your private cloud for files you keep on your own trusted devices, with explicit sharing and reliable export.",
    whyItExists: "Storage, permission to read a file, and authority to recover an identity must remain separate.",
    whatYouCanDoNow: "The local Core has file inventory, upload/download, and encrypted-at-rest storage paths. Everyday cross-device sync, a complete sharing manager, and recovery workflows are still in development.",
  },
  sanctuary: {
    whatItWillBe: "Sanctuary is an optional kindness-focused feed. It changes what you see without deleting or hiding the original post for everyone.",
    whyItExists: "People should be able to choose a calmer view without surrendering control of the wider conversation to one platform.",
    whatYouCanDoNow: "Choose Plaza topics, mute authors or literal phrases, and view the remaining signed posts newest first. Preferences stay on this computer; filters only change your view. Automatic tone classification, cross-device preference sync, and the full reports/moderation workflow are not connected yet.",
  },
  beacon: {
    whatItWillBe: "Beacon helps nearby and trusted devices discover one another and pass messages when the usual connection is unavailable.",
    whyItExists: "Communication should be able to resume across local and intermittent networks while discovery remains separate from trust.",
    whatYouCanDoNow: "LAN peer discovery and relay groundwork exist. Persistent enrollment, authenticated revocation, store-and-forward delivery, and a WireGuard data plane are not ready.",
  },
  harp: {
    whatItWillBe: "Harp is the music app for a personal collection, creator-authorized releases, podcasts, and radio.",
    whyItExists: "Artists should be able to keep their work and attribution connected to them, with payments added only when a safe payment path exists.",
    whatYouCanDoNow: "The Core can store signed track metadata and a local queue. It does not yet store, play, or stream audio through a finished Harp experience.",
  },
  ivy: {
    whatItWillBe: "Ivy is a short-video app with explicit audiences, captions, moderation, and a chronological feed you can understand.",
    whyItExists: "Video sharing should not require an opaque recommendation system or make every upload public by default.",
    whatYouCanDoNow: "Core has a signed local upload and streaming prototype. Transcoding, captions, moderation, rights handling, quotas, and a usable publishing/feed experience remain unfinished.",
  },
  treasury: {
    whatItWillBe: "Treasury connects a creator's chosen value terms to a noncustodial payment provider, including Lightning and card options when supported.",
    whyItExists: "Macksie should help value flow between people without turning identity keys into money keys or holding a customer balance.",
    whatYouCanDoNow: "Signed value-split records are groundwork only. Wallet connection, invoices, card checkout, settlement, refunds, and payment verification do not exist; no payments are accepted.",
  },
  patronage: {
    whatItWillBe: "Patronage lets people offer one-time support and later memberships or campaigns with clear goals, terms, and updates.",
    whyItExists: "Supporters and makers should understand where money goes and what happens when a project changes or cannot deliver.",
    whatYouCanDoNow: "Create signed private campaign drafts, publish terms to your LAN, post updates, pause or close campaigns, and export records. Payments are not connected.",
  },
  faire: {
    whatItWillBe: "Faire is the person-to-person shop for digital and physical goods, with transparent seller terms and fulfillment.",
    whyItExists: "A shop should connect buyers and makers while making delivery, refunds, and payment responsibilities clear.",
    whatYouCanDoNow: "The Macksie Goods page collects product interest only. Core product listings, checkout, seller settlement, and order management are not implemented.",
  },
  melee: {
    whatItWillBe: "Melee is the game launcher and play space for local games, invitations, sessions, and opponent-confirmed results.",
    whyItExists: "Playing together should not require handing identity, match history, or game ownership to a single platform.",
    whatYouCanDoNow: "Session, match, and tournament records have local prototype paths. Game discovery, launchers, anti-cheat boundaries, and independent-device proof are still missing.",
  },
  sentinel: {
    whatItWillBe: "Sentinel is the safety center for reports, moderation queues, scoped actions, access reviews, and security alerts.",
    whyItExists: "Safety decisions need accountable people, narrow powers, and records that can be reviewed and appealed.",
    whatYouCanDoNow: "Submit local or Bridge reports to this Core, review them in the owner-only queue, and add signed dismiss, follow-up, or referral notes. Decisions are local records only: they do not enforce bans, notify reporters on other nodes, connect to Court appeals, or provide 24/7 moderation.",
  },
  chronicle: {
    whatItWillBe: "Chronicle is a private, exportable timeline built from events and memories the owner can access.",
    whyItExists: "A person's history should remain portable and private rather than being ranked into a public feed by default.",
    whatYouCanDoNow: "Add private signed memories, view owner events newest first, delete records with same-ID tombstones, and export JSON. Chronicle data is not synchronized across devices and exports cannot yet be imported.",
  },
  forge: {
    whatItWillBe: "Forge is the catalog and distribution path for apps, extensions, and themes with clear, narrow permissions.",
    whyItExists: "People should be able to extend their personal computer without granting every add-on access to everything.",
    whatYouCanDoNow: "Git hosting is a separate service. Forge has no extension catalog, package signing, capability review, sandbox, or rollback workflow yet.",
  },
};
