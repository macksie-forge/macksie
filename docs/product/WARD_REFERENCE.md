# Ward Reference

This document is the canonical reference for Macksie's 18 Wards. Information is generated directly from `web/maxwell-profile/site/assets/wards-data.js`. If this document and the JavaScript file disagree, the JavaScript file is authoritative.

---

## 1. Manor

**Status:** LIVE
**Tagline:** Your digital home and front door.

The owner-controlled launcher for identity, devices, Kin, and all eighteen Wards. Manor reports local Core state honestly and keeps optional heavy tools outside the lightweight backbone.

**What exists today:** Dashboard and launcher functionality are implemented and active.

## 2. Plaza

**Status:** LIVE
**Tagline:** The public forum — no platform, no algorithm.

A public square, built into every Macksie profile. Anyone can start a Topic and set the rules for it, instead of one central admin deciding for everyone. Every post is signed with a real portable identity, never a throwaway. A public “troll score” flags bad-faith posting for fun, not punishment.

**What exists today:** Core route and UI page are implemented.

## 3. Herald

**Status:** IN DEVELOPMENT
**Tagline:** Calls, messages, video and meetings, unified.

One place for every way of reaching someone — calls, messages, video, meetings — each with its own link, all running on the same signed identity that powers every other Ward.

**What exists today:** Route and UI page entry points exist, but functionality is in development.

## 4. Portrait

**Status:** IN DEVELOPMENT
**Tagline:** Photos, albums, and a gallery worth keeping.

Camera uploads, albums, and per-photo permissions. Portrait is the public face of Vault's file store — photos marked public here become gallery-worthy, and may eventually carry a value block so people can tip the creator directly through Treasury.

**What exists today:** Route and UI page entry points exist, but functionality is in development.

## 5. Court

**Status:** IN DEVELOPMENT
**Tagline:** Signed proposals, voting, results, and appeals.

Owner-controlled governance built from signed proposals, votes, results, blocks, and appeals. Authority remains scoped, reviewable, and revocable rather than becoming a central court.

**What exists today:** Route and UI page entry points exist, but functionality is in development.

## 6. Vault

**Status:** IN DEVELOPMENT
**Tagline:** Your own cloud, synced across your own devices.

A private, signed file store — documents, camera backups, anything worth keeping — that never leaves your own trusted devices unless you mark it public. The underlying engine (signed uploads, camera-roll backup, private/public visibility) is real and running today; it just isn't wired into this public profile yet.

**What exists today:** Nothing beyond the launcher entry.

## 7. Sanctuary

**Status:** IN DEVELOPMENT
**Tagline:** Backup and continuity, so nothing is ever truly lost.

Local and encrypted off-site backup, with a secondary node standing ready to cover the essentials if the primary one goes down. Part of the resilience trio with Beacon and Sentinel.

**What exists today:** Core route for sanctuary exists; full integration is in development.

## 8. Beacon

**Status:** IN DEVELOPMENT
**Tagline:** Offline and emergency communication, when all else fails.

LAN, hotspot, and store-and-forward communication today; mesh and radio later. Beacon is also the name of the SOS identity mode — a way to reach and be reached when the wider internet is unreachable.

**What exists today:** Nothing beyond the launcher entry.

## 9. Harp

**Status:** IN DEVELOPMENT
**Tagline:** Music, podcasts and radio, owned by the makers.

One unified music module for music, podcasts, and internet radio — a channel that's simply always on. Every piece of content carries a value block of creator and collaborators, so listeners can stream sats directly through Treasury while they listen.

**What exists today:** Nothing beyond the launcher entry.

## 10. Ivy

**Status:** COMING SOON
**Tagline:** Short moving pictures, thirty seconds at a time.

A short-video network for quick, thirty-second clips, tied into Harp for music attribution and splits.

**What exists today:** Nothing beyond the launcher entry.

## 11. Treasury

**Status:** COMING SOON
**Tagline:** Noncustodial Lightning payments, threaded through all.

The one payment layer beneath Harp's streaming sats, Patronage's bounties, Faire's purchases, and Manor's monetized embeds. Macksie never holds your money — it only carries the signed content and the payment rail.

**What exists today:** Nothing beyond the launcher entry.

## 12. Patronage

**Status:** COMING SOON
**Tagline:** Crowdfunding and bounties, person to person.

Fund the work you believe in directly, and post bounties for the work you wish existed — no platform standing between supporter and maker.

**What exists today:** Nothing beyond the launcher entry.

## 13. Faire

**Status:** COMING SOON
**Tagline:** Commerce, marketplace and auctions, Lightning-first.

A marketplace for goods and services between real, portable identities, settled instantly and directly over Lightning.

**What exists today:** Nothing beyond the launcher entry.

## 14. Guild

**Status:** IN DEVELOPMENT
**Tagline:** The plugin and extension system for the whole platform.

Software discovery, publishing, and funding — the open space where new modules and extensions are built, shared, and kept alive by the community that uses them.

**What exists today:** Route and UI page entry points exist, but functionality is in development.

## 15. Melee

**Status:** IN DEVELOPMENT
**Tagline:** Gaming, emulation and the arcade of old.

Games, emulators, and automatic netplay, with friend invites flowing through Herald so a match is never more than a message away.

**What exists today:** Nothing beyond the launcher entry.

## 16. Sentinel

**Status:** IN DEVELOPMENT
**Tagline:** Home cameras, watching over your place.

Home camera monitoring tied into Herald for live calls, Manor for alerts, and Sanctuary and Beacon for the resilience trio — watching your space even when the wider internet is offline.

**What exists today:** Nothing beyond the launcher entry.

## 17. Chronicle

**Status:** IN DEVELOPMENT
**Tagline:** News, aggregated and ranked by the community.

A news feed aggregator and community-ranked search, answering to its readers rather than an algorithm built for someone else's advertisers.

**What exists today:** Nothing beyond the launcher entry.

## 18. Forge

**Status:** INTEGRATION IN DEVELOPMENT
**Tagline:** Self-hosted git, one repo per identity.

A self-hostable git service. Everyone hosts their own repositories under their own domain — same ownership model as everything else on Macksie.

**What exists today:** UI page for git exists; integration is in development.
