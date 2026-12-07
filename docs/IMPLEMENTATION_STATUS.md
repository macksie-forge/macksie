# Macksie Implementation Status

**Last updated:** 2026-12-06 (run #17 — desktop appearance gap closure; legacy Android app retired in docs).
This document supersedes the Ward-era audit of 2026-10-25, which
described a product that no longer exists. What follows is the
state of the shipping product as it stands today, stated plainly,
including the parts that are stubs or not switched on.

## The product

Macksie is your own place on the internet: keep your files and
photos, message your people, and play games, with free books,
music, and films to enjoy — no ads, no tracking, and your data
stays yours. Nobody is ever charged for anything. It runs as one
Core (Rust) per member household, with three faces over it: the
desktop app, the Android app, and the public website (the
entrance, a separate tree that deploys to the public door).

## What ships and works

- **Core** (this repo, `core/`): the member's node. Identity,
  sessions, device pairing and trust, the vault, file and picture
  shelves with sync between the member's own machines, Talk
  messaging, notifications, the planner (lists, calendar, habits)
  with node-to-node sync, contacts, the Centre (flags, cases,
  verdicts, the public ledger), comments everywhere, Meet (the
  privacy ladder: server-side mosaic until the message threshold),
  the Forge (git hosting inside Core, per-repo scoped tokens),
  Harp (music and podcasts), Ivy (short films), Herald (written
  works and news), Lantern (search and the public-page proxy
  road), Wake (locked reminder channel), and automatic daily
  backups to the member's chosen holders. The Core runs live on
  the founder's three desks as a user systemd service.
- **Game save sync** (run #15): wired games keep the member's
  progress the same on all their own machines; the newest
  progress wins and the replaced progress is kept as a restorable
  backup. Mario Kart 8 (Cemu) is the first wired game. Pretendo
  online play is prepared and honestly labelled — it needs the
  member's own Wii U account files, which only the member can
  supply; split-screen works today.
- **Desktop app** (`linux-app/`): the Tauri shell and its whole
  face — butterfly home, planner, contacts, Play with game
  saves, Bank and phone faces — live in this repo, `dist/`
  included, and are covered by the desktop JS suites.
- **Android app** (separate tree): the phone face — activation,
  butterfly, Talk, planner with on-device exact-alarm reminders
  and notification permission asked in context, Wake, saves,
  Bank, Meet, the public rooms, and the rest of the 33 spaces.
- **Entrance** (separate tree): the public website — homepage,
  the Manor, the public shelves — in five languages.

## Built, but not switched on (honest states)

- **Bitcoin**: the Bank face, QR, and every tip line are wired
  to one address value. The address is empty until the founder
  sets his wallet's address; the faces say so.
- **Phone numbers**: the plumbing is built and verified (add,
  confirm, remove; private; never shown to anyone else). No
  sending provider is connected, so the roads answer honestly
  that phone numbers are not switched on yet.
- **Bridge treasury**: Lightning is not connected. The bridge
  treasury road refuses with a plain "not switched on" answer
  (run #16) instead of signing a pending receipt for a payment
  that does not exist.
- **LAN phone gateway**: the Core binds its smaller LAN router
  (default port 7332) only when `lan_enabled` is set in the
  node's config. It is off by default, so on a default node
  nothing listens on 7332 — that is the configuration, not a
  fault.

## Stubs and known gaps

- **`macksie-node-bin`** is a stub: it prints that the identity
  node is not implemented and does nothing else. The shipping
  node is the Core binary. The stub stays in the workspace so
  the boundary traits it links against keep compiling.
- **Beacon `relayed_links`** is not tracked yet (the mesh status
  reports direct links truthfully and relayed links as 0, with
  the TODO standing in `core/src/beacon.rs`).
- **Watchpost** (space 24) has no built surface and **Sentry**
  (space 27) is unbuilt; the apps say so honestly.
- Waiting on founder decisions, not on code: the Tor transport
  choice, Ivy federation, WMA music playback (1,367 tracks the
  apps cannot play), and the legacy Chronicle calendar's fate.

## Legacy trees in this repo

This repo also carries earlier experiments and game work
(`city-bridge/`, `kingdom-kart/`, `dame/`, `os/`, `macksie_city/`
and friends). They are kept for reference and parts; they are
not the shipping product, and their internal status notes are
historical.

The **`android/` directory is the retired legacy Android app**
(package `com.macksie.home`): not built, not shipped, superseded
by the Android app in the separate app-android tree. See
`android/RETIRED.md`. It is kept for reference, not deleted.

## Test suites (floors at this update)

Core 1395 · Android 794 · desktop JS 259 · frontend 46 ·
entrance 244 — all zero-failure. The counts only move up.
