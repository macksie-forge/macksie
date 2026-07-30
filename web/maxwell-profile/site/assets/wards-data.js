"use strict";

/*
 * The single source of truth for Macksie's 18 medieval-themed Wards — a
 * Ward being one self-contained section of the realm (never call these
 * "modules" in anything user-facing). Manor is the launcher/dashboard
 * itself (site root), not a subpage.
 * status: "live" (real and working), "progress" (real work exists, not
 * public yet), or "foretold" (not built).
 */

const MACKSIE_WARDS = [
    {
        slug: "plaza",
        name: "Plaza",
        tagline: "The public forum, ruled by no one crown.",
        description:
            "A Reddit-style public square. Any soul may found a Topic and " +
            "become its King or Queen, setting the rules of their own patch " +
            "rather than bowing to one central admin — the Kingdom " +
            "philosophy, carried down to forum level. Every post is signed " +
            "with a real portable identity, never a throwaway. A public " +
            "“troll score” marks mischief for fun, not punishment.",
        status: "live",
        statusLabel: "OPEN FOR BUSINESS"
    },
    {
        slug: "herald",
        name: "Herald",
        tagline: "Calls, messages, video and meetings, unified.",
        description:
            "One Herald for every way of speaking to another soul — " +
            "calls, messages, video, meetings — each carrying its own " +
            "link, all running atop the same signed identity that powers " +
            "every other module.",
        status: "foretold",
        statusLabel: "FORETOLD"
    },
    {
        slug: "portrait",
        name: "Portrait",
        tagline: "Photos, albums, and a gallery worth keeping.",
        description:
            "Camera uploads, albums, and per-photo permissions. Portrait is " +
            "the public face of Vault's file store — photos marked " +
            "public here become gallery-worthy, and may one day carry a " +
            "value block so admirers can tip the creator direct through " +
            "Treasury.",
        status: "foretold",
        statusLabel: "FORETOLD"
    },
    {
        slug: "court",
        name: "Court",
        tagline: "Courtship, held to older rules.",
        description:
            "A dating ward run on courtly rules rather than an engagement " +
            "algorithm. Suitors present themselves with a real, signed " +
            "identity — no bots, no catfish, no bottomless swipe deck " +
            "tuned to keep thee scrolling and lonely. Interest must be " +
            "mutual before word may be exchanged, then a proper " +
            "introduction follows, the way courtship worked before it " +
            "became a numbers game.",
        status: "foretold",
        statusLabel: "FORETOLD"
    },
    {
        slug: "vault",
        name: "Vault",
        tagline: "Thy own cloud, synced across thy own devices.",
        description:
            "A private, signed file store — documents, camera backups, " +
            "anything worth keeping — that never leaves thy own " +
            "trusted devices unless thou mark it public. The underlying " +
            "engine (signed uploads, camera-roll backup, private/public " +
            "visibility) is real and running inside the Keep today; " +
            "it simply is not yet wired to this public keep.",
        status: "progress",
        statusLabel: "UNDER SIEGE OF WORK"
    },
    {
        slug: "sanctuary",
        name: "Sanctuary",
        tagline: "Backup and continuity, so nothing is ever truly lost.",
        description:
            "Local and encrypted off-site backup, with a secondary node " +
            "standing ready to cover thy essentials should the primary " +
            "fall. Part of the resilience triangle with Beacon and " +
            "Sentinel.",
        status: "foretold",
        statusLabel: "FORETOLD"
    },
    {
        slug: "beacon",
        name: "Beacon",
        tagline: "Offline and emergency communion, when all else fails.",
        description:
            "LAN, hotspot and store-and-forward communion today; mesh and " +
            "radio in time to come. Beacon is also the name of the SOS " +
            "identity tier — a way to reach and be reached when the " +
            "wider realm is unreachable.",
        status: "foretold",
        statusLabel: "FORETOLD"
    },
    {
        slug: "harp",
        name: "Harp",
        tagline: "Music, podcasts and radio, owned by the makers.",
        description:
            "One unified minstrelsy module for music, podcasts, and " +
            "internet radio — a channel that is simply always on. " +
            "Every piece of content carries a value block of creator and " +
            "collaborators, so listeners may stream sats direct through " +
            "Treasury while they listen.",
        status: "progress",
        statusLabel: "UNDER SIEGE OF WORK"
    },
    {
        slug: "ivy",
        name: "Ivy",
        tagline: "Short moving pictures, thirty seconds at a time.",
        description:
            "A short-video network in the spirit of the old vine and the " +
            "new reel, tied into Harp for music attribution and splits.",
        status: "foretold",
        statusLabel: "FORETOLD"
    },
    {
        slug: "treasury",
        name: "Treasury",
        tagline: "Noncustodial Lightning payments, threaded through all.",
        description:
            "The one payment layer beneath Harp's streaming sats, " +
            "Patronage's bounties, Faire's purchases and Manor's " +
            "monetized embeds. Macksie never holds thy coin — it only " +
            "carries the signed content and the payment rail.",
        status: "foretold",
        statusLabel: "FORETOLD"
    },
    {
        slug: "patronage",
        name: "Patronage",
        tagline: "Crowdfunding and bounties, lord to lord.",
        description:
            "Fund the work thou believest in directly, and post bounties " +
            "for the work thou wishest existed — no platform standing " +
            "between patron and maker.",
        status: "foretold",
        statusLabel: "FORETOLD"
    },
    {
        slug: "faire",
        name: "Faire",
        tagline: "Commerce, marketplace and auctions, Lightning-first.",
        description:
            "A marketplace for goods and services between real, portable " +
            "identities, settled instantly and directly over Lightning.",
        status: "foretold",
        statusLabel: "FORETOLD"
    },
    {
        slug: "guild",
        name: "Guild",
        tagline: "The plugin and module system for the whole realm.",
        description:
            "Software discovery, publishing and funding — the open " +
            "hall where new modules and extensions are built, shared and " +
            "kept alive by the community that uses them.",
        status: "foretold",
        statusLabel: "FORETOLD"
    },
    {
        slug: "melee",
        name: "Melee",
        tagline: "Gaming, emulation and the arcade of old.",
        description:
            "Games, emulators and automatic netplay, with friend invites " +
            "flowing through Herald so a match is never more than a " +
            "message away.",
        status: "foretold",
        statusLabel: "FORETOLD"
    },
    {
        slug: "sentinel",
        name: "Sentinel",
        tagline: "Home cameras, watching over the keep.",
        description:
            "Home camera monitoring tied into Herald for live calls, " +
            "Manor for alerts, and Sanctuary and Beacon for the resilience " +
            "triangle — watching thy space even when the wider realm " +
            "is offline.",
        status: "foretold",
        statusLabel: "FORETOLD"
    },
    {
        slug: "chronicle",
        name: "Chronicle",
        tagline: "News, aggregated and ranked by the community.",
        description:
            "A news feed aggregator and community-ranked search — the " +
            "town crier of the realm, answering to its readers rather than " +
            "an algorithm built for someone else's advertisers.",
        status: "foretold",
        statusLabel: "FORETOLD"
    },
    {
        slug: "forge",
        name: "Forge",
        tagline: "Self-hosted git, one repo per keep.",
        description:
            "A self-hostable, GitHub-style git service. Every subject " +
            "hosts their own repositories under their own domain, same " +
            "ownership model as everything else in the realm.",
        status: "live",
        statusLabel: "LIVE AT GIT.MACKSIE.COM",
        externalHref: "https://git.macksie.com"
    }
];

if (typeof window !== "undefined") {
    window.MACKSIE_WARDS = MACKSIE_WARDS;
}
