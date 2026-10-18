"use strict";

/*
 * The single source of truth for Macksie's 18 Wards — a Ward being one
 * self-contained section of the product (never call these "modules" in
 * anything user-facing). Manor is the launcher/dashboard and remains a Ward.
 * status: "live" (real and working), "progress" (prototype or local work, not
 * a complete public release), or "foretold" (stub/design only).
 */

const MACKSIE_WARDS = [
    /*
     * Manor — the knight's digital home.
     * An immortal protector of time sent a code backward through the centuries.
     * It arrived as a whisper in a terminal, and the Keep rose around it.
     * Eighteen rooms. One front door. No overlords.
     */
    {
        slug: "manor",
        name: "Manor",
        tagline: "Your digital home and front door.",
        description:
            "The owner-controlled launcher for identity, devices, Kin, and " +
            "all eighteen Wards. Manor reports local Core state honestly " +
            "and keeps optional heavy tools outside the lightweight backbone.",
        status: "progress",
        statusLabel: "PROTOTYPE"
    },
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
        status: "progress",
        statusLabel: "WORKING LOCALLY"
    },
    {
        slug: "herald",
        name: "Herald",
        tagline: "Publishing that stays connected to its author.",
        description:
            "Long-form writing, newsletters, books, and RSS feeds, " +
            "published under an identity the author can take anywhere. " +
            "Direct messages are a shared Com capability.",
        status: "progress",
        statusLabel: "PROTOTYPE"
    },
    {
        slug: "portrait",
        name: "Portrait",
        tagline: "Photos, albums, profiles, and a gallery worth keeping.",
        description:
            "Camera uploads, albums, and per-photo permissions. Portrait is " +
            "the public face of Vault's file store — photos marked public " +
            "here become gallery-worthy, and may eventually carry a value " +
            "block so people can tip the creator directly through Treasury.",
        status: "progress",
        statusLabel: "PROTOTYPE"
    },
    {
        slug: "court",
        name: "Court",
        tagline: "Signed proposals, voting, results, and appeals.",
        description:
            "Owner-controlled governance built from signed proposals, votes, " +
            "results, blocks, and appeals. Authority remains scoped, " +
            "reviewable, and revocable rather than becoming a central court.",
        status: "progress",
        statusLabel: "PROTOTYPE"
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
        statusLabel: "WORKING LOCALLY"
    },
    {
        slug: "sanctuary",
        name: "Sanctuary",
        tagline: "A kinder corner of the internet, on your terms.",
        description:
            "A personal view over Plaza. Choose topics and mute authors or " +
            "literal phrases; those choices change only your view and never " +
            "hide or delete the original post for anyone else.",
        status: "progress",
        statusLabel: "PROTOTYPE"
    },
    /*
     * Beacon — the neon humming through the mesh.
     * When the towers fall and the fiber goes dark, the neon still glows.
     * Every brain in the network becomes a relay. No agenda — just signal.
     * The Podfather knew: if you can speak, you are the network.
     */
    {
        slug: "beacon",
        name: "Beacon",
        tagline: "Offline and emergency communication, when all else fails.",
        description:
            "LAN, hotspot, and store-and-forward communication today; " +
            "mesh and radio later. Beacon is also the name of the SOS " +
            "identity mode — a way to reach and be reached when the wider " +
            "internet is unreachable.",
        status: "progress",
        statusLabel: "PROTOTYPE"
    },
    /*
     * Harp — the Podfather's instrument.
     * Audio is the oldest form of free speech: a voice carried on the wind,
     * no permission required. The Podfather lit the torch — Adam Curry,
     * the neon, no agenda, dude. Harp is the channel that never goes silent.
     * Every note carries a value block; every sat flows to the maker.
     */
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
        statusLabel: "WORKING LOCALLY"
    },
    {
        slug: "ivy",
        name: "Ivy",
        tagline: "Video for your people. No opaque feed.",
        description:
            "A local video library with explicit private or LAN sharing. " +
            "New uploads stay private unless the owner chooses to publish.",
        status: "progress",
        statusLabel: "PROTOTYPE"
    },
    {
        slug: "treasury",
        name: "Treasury",
        tagline: "Creator terms and collaborator splits. Payments are next.",
        description:
            "Signs creator terms and collaborator splits. Wallet connections " +
            "and payment settlement are not connected yet.",
        status: "progress",
        statusLabel: "PROTOTYPE"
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
        statusLabel: "STUB"
    },
    {
        slug: "faire",
        name: "Faire",
        tagline: "Commerce, marketplace and auctions, Lightning-first.",
        description:
            "A marketplace for goods and services between real, portable " +
            "identities, settled instantly and directly over Lightning.",
        status: "foretold",
        statusLabel: "STUB"
    },
    {
        slug: "guild",
        name: "Guild",
        tagline: "Groups and shared projects that stay under members' control.",
        description:
            "Shared spaces for teams, families, and communities, with " +
            "members, scoped roles, discussions, tasks, and files.",
        status: "progress",
        statusLabel: "WORKING LOCALLY"
    },
    {
        slug: "melee",
        name: "Melee",
        tagline: "Bring your game files. Play in your own arcade.",
        description:
            "An in-browser emulator for user-supplied game files, with " +
            "social play and game sessions as the next step.",
        status: "progress",
        statusLabel: "LOCAL PLAY PROTOTYPE"
    },
    {
        slug: "sentinel",
        name: "Sentinel",
        tagline: "Safety tools for people and public spaces.",
        description:
            "Local and Bridge reports enter a private owner queue. The host " +
            "can record signed dismiss, follow-up, or referral notes; those " +
            "decisions do not enforce actions on other nodes.",
        status: "progress",
        statusLabel: "PROTOTYPE"
    },
    {
        slug: "chronicle",
        name: "Chronicle",
        tagline: "A private timeline of the people and things you keep.",
        description:
            "A private, owner-controlled timeline of events and memories. " +
            "Add signed memories, remove entries with tombstones, and export " +
            "the record from this Core.",
        status: "progress",
        statusLabel: "PROTOTYPE"
    },
    {
        slug: "forge",
        name: "Forge",
        tagline: "An open home for apps, extensions, and themes.",
        description:
            "Discover and publish extensions with narrow, reviewable " +
            "permissions. Existing Git hosting can power source code; " +
            "Macksie does not need to build another git service.",
        status: "foretold",
        statusLabel: "DESIGN ONLY",
        externalHref: "https://git.macksie.com"
    }
];

if (typeof window !== "undefined") {
    window.MACKSIE_WARDS = MACKSIE_WARDS;
}
