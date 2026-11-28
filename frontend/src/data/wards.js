// Frontend projection of the 18 canonical Wards. Com may be opened from the
// shell's Messages destination, but global navigation does not remove Herald
// or Forge from the Ward system.
export const WARDS = [
  { slug: "manor", name: "Manor", tagline: "Your digital home and front door.", status: "progress" },
  { slug: "plaza", name: "Plaza", tagline: "The public forum — no platform, no algorithm.", status: "progress" },
  { slug: "herald", name: "Herald", tagline: "Publishing that stays connected to its author.", status: "progress" },
  { slug: "portrait", name: "Portrait", tagline: "Photos, albums, profiles, and a gallery worth keeping.", status: "progress" },
  { slug: "court", name: "Court", tagline: "Signed proposals, voting, results, and appeals.", status: "progress" },
  { slug: "vault", name: "Vault", tagline: "Your own cloud, synced across your own devices.", status: "progress" },
  { slug: "sanctuary", name: "Sanctuary", tagline: "A kinder corner of the internet, on your terms.", status: "progress" },
  { slug: "beacon", name: "Beacon", tagline: "Offline and emergency communication, when all else fails.", status: "progress" },
  { slug: "harp", name: "Harp", tagline: "Music, podcasts and radio, owned by the makers.", status: "progress" },
  { slug: "ivy", name: "Ivy", tagline: "Video for your people. No opaque feed.", status: "progress" },
  { slug: "treasury", name: "Treasury", tagline: "Creator terms and collaborator splits. Payments are next.", status: "progress" },
  { slug: "patronage", name: "Patronage", tagline: "Signed campaigns and updates. Payments are not connected.", status: "progress" },
  { slug: "faire", name: "Faire", tagline: "Commerce, marketplace and auctions, Lightning-first.", status: "foretold" },
  { slug: "guild", name: "Guild", tagline: "Groups and shared projects that stay under members' control.", status: "progress" },
  { slug: "melee", name: "Melee", tagline: "Bring your game files. Play in your own arcade.", status: "progress" },
  { slug: "sentinel", name: "Sentinel", tagline: "Safety tools for people and public spaces.", status: "progress" },
  { slug: "chronicle", name: "Chronicle", tagline: "A private timeline of the people and things you keep.", status: "progress" },
  { slug: "forge", name: "Forge", tagline: "An open home for apps, extensions, and themes.", status: "foretold" },
];

export const ATTACHED_MODULES = [];

export const STATUS_LABEL = {
  live: "LIVE",
  progress: "IN DEVELOPMENT",
  foretold: "FORETOLD",
  coming_soon: "COMING SOON",
  integration_in_progress: "INTEGRATION IN DEVELOPMENT",
};
