// Mirrors web/maxwell-profile/site/assets/wards-data.js — the 17 Wards of the
// realm, plus Manor (the launcher itself) and Dame (the AI Order, not a Ward).
// Keep this list in sync with that file when a Ward's status changes.
export const WARDS = [
  { slug: "plaza", name: "Plaza", tagline: "The public forum, ruled by no one crown.", status: "live" },
  { slug: "forge", name: "Forge", tagline: "Self-hosted git, one repo per keep.", status: "live" },
  { slug: "vault", name: "Vault", tagline: "Thy own cloud, synced across thy own devices.", status: "progress" },
  { slug: "harp", name: "Harp", tagline: "Music, podcasts and radio, owned by the makers.", status: "progress" },
  { slug: "herald", name: "Herald", tagline: "Calls, messages, video and meetings, unified.", status: "foretold" },
  { slug: "portrait", name: "Portrait", tagline: "Photos, albums, and a gallery worth keeping.", status: "foretold" },
  { slug: "court", name: "Court", tagline: "Courtship, held to older rules.", status: "foretold" },
  { slug: "sanctuary", name: "Sanctuary", tagline: "Backup and continuity, so nothing is ever truly lost.", status: "foretold" },
  { slug: "beacon", name: "Beacon", tagline: "Offline and emergency communion, when all else fails.", status: "foretold" },
  { slug: "ivy", name: "Ivy", tagline: "Short moving pictures, thirty seconds at a time.", status: "foretold" },
  { slug: "treasury", name: "Treasury", tagline: "Noncustodial Lightning payments, threaded through all.", status: "foretold" },
  { slug: "patronage", name: "Patronage", tagline: "Crowdfunding and bounties, lord to lord.", status: "foretold" },
  { slug: "faire", name: "Faire", tagline: "Commerce, marketplace and auctions, Lightning-first.", status: "foretold" },
  { slug: "guild", name: "Guild", tagline: "The plugin and module system for the whole realm.", status: "foretold" },
  { slug: "melee", name: "Melee", tagline: "Gaming, emulation and the arcade of old.", status: "foretold" },
  { slug: "sentinel", name: "Sentinel", tagline: "Home cameras, watching over the keep.", status: "foretold" },
  { slug: "chronicle", name: "Chronicle", tagline: "News, aggregated and ranked by the community.", status: "foretold" },
];

export const STATUS_LABEL = {
  live: "LIVE",
  progress: "UNDER SIEGE OF WORK",
  foretold: "FORETOLD",
};
