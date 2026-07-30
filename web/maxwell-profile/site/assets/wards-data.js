"use strict";

/*
 * The single source of truth for Macksie's 17 Wards — a Ward being one
 * self-contained section of the product (never call these "modules" in
 * anything user-facing). Manor is the launcher/dashboard itself (site
 * root), not a subpage.
 * status: "live" (real and working), "progress" (real work exists, not
 * public yet), or "foretold" (not built).
 */

const MACKSIE_WARDS = [
    {
        slug: "plaza",
        name: "Plaza",
        tagline: "The public forum — no platform, no algorithm.",
        description:
            "A public square, built into every Macksie profile. Anyone can " +
            "start a Topic and set the rules for it, instead of one central " +
            "admin deciding for everyone. Every post is signed with a real " +
            "portable identity, never a throwaway. A public “troll " +
            "score” flags bad-faith posting for fun, not punishment.",
        status: "live",
        statusLabel: "LIVE"
    },
    {
        slug: "herald",
        name: "Herald",
        tagline: "Calls, messages, video and meetings, unified.",
        description:
            "One place for every way of reaching someone — calls, " +
            "messages, video, meetings — each with its own link, all " +
            "running on the same signed identity that powers every other " +
            "Ward.",
        status: "foretold",
        statusLabel: "COMING SOON"
    },
    {
        slug: "portrait",
        name: "Portrait",
        tagline: "Photos, albums, and a gallery worth keeping.",
        description:
            "Camera uploads, albums, and per-photo permissions. Portrait is " +
            "the public face of Vault's file store — photos marked public " +
            "here become gallery-worthy, and may eventually carry a value " +
            "block so people can tip the creator directly through Treasury.",
        status: "foretold",
        statusLabel: "COMING SOON"
    },
    {
        slug: "court",
        name: "Court",
        tagline: "Dating and meeting people, without the algorithm.",
        description:
            "A dating and meetup Ward built on real, signed identities " +
            "instead of an engagement algorithm — no bots, no catfish, no " +
            "bottomless swipe deck built to keep you scrolling. Interest " +
            "has to be mutual before contact happens, then a proper " +
            "introduction follows.",
        status: "foretold",
        statusLabel: "COMING SOON"
    },
    {
        slug: "vault",
        name: "Vault",
        tagline: "Your own cloud, synced across your own devices.",
        description:
            "A private, signed file store — documents, camera backups, " +
            "anything worth keeping — that never leaves your own trusted " +
            "devices unless you mark it public. The underlying engine " +
            "(signed uploads, camera-roll backup, private/public " +
            "visibility) is real and running today; it just isn't wired " +
            "into this public profile yet.",
        status: "progress",
        statusLabel: "IN DEVELOPMENT"
    },
    {
        slug: "sanctuary",
        name: "Sanctuary",
        tagline: "Backup and continuity, so nothing is ever truly lost.",
        description:
            "Local and encrypted off-site backup, with a secondary node " +
            "standing ready to cover the essentials if the primary one " +
            "goes down. Part of the resilience trio with Beacon and " +
            "Sentinel.",
        status: "foretold",
        statusLabel: "COMING SOON"
    },
    {
        slug: "beacon",
        name: "Beacon",
        tagline: "Offline and emergency communication, when all else fails.",
        description:
            "LAN, hotspot, and store-and-forward communication today; " +
            "mesh and radio later. Beacon is also the name of the SOS " +
            "identity mode — a way to reach and be reached when the wider " +
            "internet is unreachable.",
        status: "foretold",
        statusLabel: "COMING SOON"
    },
    {
        slug: "harp",
        name: "Harp",
        tagline: "Music, podcasts and radio, owned by the makers.",
        description:
            "One unified music module for music, podcasts, and internet " +
            "radio — a channel that's simply always on. Every piece of " +
            "content carries a value block of creator and collaborators, " +
            "so listeners can stream sats directly through Treasury while " +
            "they listen.",
        status: "progress",
        statusLabel: "IN DEVELOPMENT"
    },
    {
        slug: "ivy",
        name: "Ivy",
        tagline: "Short moving pictures, thirty seconds at a time.",
        description:
            "A short-video network for quick, thirty-second clips, tied " +
            "into Harp for music attribution and splits.",
        status: "foretold",
        statusLabel: "COMING SOON"
    },
    {
        slug: "treasury",
        name: "Treasury",
        tagline: "Noncustodial Lightning payments, threaded through all.",
        description:
            "The one payment layer beneath Harp's streaming sats, " +
            "Patronage's bounties, Faire's purchases, and Manor's " +
            "monetized embeds. Macksie never holds your money — it only " +
            "carries the signed content and the payment rail.",
        status: "foretold",
        statusLabel: "COMING SOON"
    },
    {
        slug: "patronage",
        name: "Patronage",
        tagline: "Crowdfunding and bounties, person to person.",
        description:
            "Fund the work you believe in directly, and post bounties for " +
            "the work you wish existed — no platform standing between " +
            "supporter and maker.",
        status: "foretold",
        statusLabel: "COMING SOON"
    },
    {
        slug: "faire",
        name: "Faire",
        tagline: "Commerce, marketplace and auctions, Lightning-first.",
        description:
            "A marketplace for goods and services between real, portable " +
            "identities, settled instantly and directly over Lightning.",
        status: "foretold",
        statusLabel: "COMING SOON"
    },
    {
        slug: "guild",
        name: "Guild",
        tagline: "The plugin and extension system for the whole platform.",
        description:
            "Software discovery, publishing, and funding — the open space " +
            "where new modules and extensions are built, shared, and kept " +
            "alive by the community that uses them.",
        status: "foretold",
        statusLabel: "COMING SOON"
    },
    {
        slug: "melee",
        name: "Melee",
        tagline: "Gaming, emulation and the arcade of old.",
        description:
            "Games, emulators, and automatic netplay, with friend invites " +
            "flowing through Herald so a match is never more than a " +
            "message away.",
        status: "foretold",
        statusLabel: "COMING SOON"
    },
    {
        slug: "sentinel",
        name: "Sentinel",
        tagline: "Home cameras, watching over your place.",
        description:
            "Home camera monitoring tied into Herald for live calls, Manor " +
            "for alerts, and Sanctuary and Beacon for the resilience trio " +
            "— watching your space even when the wider internet is " +
            "offline.",
        status: "foretold",
        statusLabel: "COMING SOON"
    },
    {
        slug: "chronicle",
        name: "Chronicle",
        tagline: "News, aggregated and ranked by the community.",
        description:
            "A news feed aggregator and community-ranked search, " +
            "answering to its readers rather than an algorithm built for " +
            "someone else's advertisers.",
        status: "foretold",
        statusLabel: "COMING SOON"
    },
    {
        slug: "forge",
        name: "Forge",
        tagline: "Self-hosted git, one repo per identity.",
        description:
            "A self-hostable git service. Everyone hosts their own " +
            "repositories under their own domain — same ownership model " +
            "as everything else on Macksie.",
        status: "live",
        statusLabel: "LIVE AT GIT.MACKSIE.COM",
        externalHref: "https://git.macksie.com"
    }
];

if (typeof window !== "undefined") {
    window.MACKSIE_WARDS = MACKSIE_WARDS;
}
