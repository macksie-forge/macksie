# Macksie status

Last updated: 2026-12-19, by Claude. This file replaces the old STATUS/START-HERE notes in `~/macksie-dev` (which stop at 2026-11-07).

## Who is driving
Maxwell, 2026-12-16: "you do everything for a while and I want to see some results." Claude (megadesk session) leads the UI overhaul, merges and deploys. Muse's relay lanes are paused while it does. Muse can still verify.

Law book: Muse's handoff `~/Desktop/macksie-handoff-for-claude-2026-12-16.pdf`. Plan: `~/.claude/plans/word-im-going-to-lovely-spindle-of-d02c3e63-e990-4eba-ad06-0d1fdfa446b1.md`.

## Where the code is
| What | Where |
|---|---|
| Canonical tree | minidesk `/mnt/sdb/build/macksie`, branch `run14-merged` (Lane G, `5f4bb71` in its own history) |
| Real history on GitHub (private) | `github.com/macksie-forge/macksie-dev`: every branch and tag. The committed `web/macksie-com/node_modules` was stripped (a 119 MB binary broke GitHub's limit), so commit ids differ from minidesk's. Same files. |
| Local mirror of that | megadesk `/mnt/STORAGE/Macksie/github/macksie-dev-gh.git` |
| Public clean snapshots | `github.com/macksie-forge/macksie` (main, entrance, android) |
| UI overhaul work tree | megadesk `/mnt/STORAGE/claude-lanes/overhaul`, branch `overhaul/ui-v2` (on the GitHub history) |
| Website (entrance) | Lane G copy `/mnt/STORAGE/claude-lanes/content1-entrance`; live on OVH `~/macksie-entrance/app` |

## UI v2 (2026-12-16)
Decisions: dark and light themes; Xu is a sleek geometric butterfly mark (`art/xu-v2/`); the 33 hexagons stay exactly where they are; one plain sentence per space; a plain fullscreen app with one menu instead of window pills; controller first (D-pad/stick moves, A opens, B back, Start = menu, Select = home); Talk is a phone-style messenger; website and apps look the same.

Done on `overhaul/ui-v2`:
- `linux-app/dist/v2.css`, `v2.js`, `space-icons.js`: tokens, menu, theme, icons, blurbs.
- Butterfly home, top bar, menu, side rail, Talk messenger, Kin/Tidings wording.
- Flicker: the 10 s routine refresh no longer rebuilds an unchanged page, and WebKit's DMA-BUF renderer is off.
- Native: real icons (fixes the black tray box and the "W" in the taskbar), tray menu, starts fullscreen.
- Tests: linux-app 496/496, frontend 133/133.

Next:
1. Install the desktop build on megadesk and show Maxwell.
2. Push `overhaul/ui-v2` and merge it into the canonical tree.
3. Website: port v2 so it matches.
4. Go through every one of the 33 spaces.
5. Android phone and TV, then the watch app.
6. SMS via Telnyx.

## Every ask from 2026-12-16 (status)
| Ask | Status |
|---|---|
| Taskbar logo, tray icon and menu, fullscreen, controller, no window pills | DONE, installed on megadesk |
| Out of fullscreen the window should move and resize like a normal app | DONE: native title bar when windowed (needs the next desktop build installed; built) |
| Flicker | DONE (refresh no longer redraws; WebKit DMA-BUF off). Waiting on Maxwell's eye |
| Butterfly: cooler, wings must not overlap hexes | DONE: fitted wings (script-checked 14-unit margin), swept fore and hind wings |
| Talk like a phone app | DONE (layout). SMS via Telnyx: NOT BUILT (Phase 3) |
| Every room looks better and makes sense | IN PROGRESS: shell, rail, Talk, Library, 8 framed rooms re-themed; the rest of the 33 to do |
| Framed rooms showed the old landing page | FIXED (hash routing when framed) |
| Library: much more free content, read in the app | DONE for books (Gutenberg, ~75k, in-app reader). Next: Internet Archive, LibriVox audiobooks, Standard Ebooks, members' own books |
| People can publish their own books (and earn credits) | TODO, design with credits |
| Host free redistributable content on our own servers | TODO; needs disk (STORAGE 95%, OVH 84%) |
| Fully public, no login needed; savable accounts; Round Table invite-only with extras (phone number) | IN PROGRESS: access table below; phone gate DONE; room gates to open up |
| maxwell@macksie.com inbox in Mail; 1 GB free mail for all, more for Round Table; per-account storage quotas on our own server | TODO (investigate why mail is not tied to his name) |
| Languages easy to switch (website has EN ES FR DE PT) | TODO: desktop has none yet |
| Melee + Melee Arcade as one app; RetroDeck-like setup; launcher for any game; online features | PART (2026-12-18): one app with Library / Arcade / Online / Saves tabs; old Arcade links land on its tab. Next: any-game launcher (Lutris/Proton), online lobby |
| MacksieOS USB ready, themed, current | TODO (build on minidesk; ask Maxwell which USB device before writing) |
| Website looks exactly like the apps | TODO |
| POD T-shirt shop on the Fair taking cards; maybe card-bought Macksie Credits network-wide instead of Bitcoin | DESIGN ONLY until Maxwell says go (money). Research: ~/Downloads/macksie-credits-research-2026-12-16.pdf |
| Make the whole platform much more secure | TODO: full security pass |
| Herald: Google-News-style reader, every feed built in, most customizable ever; members post to the Soapbox | BUILT: news desk (849 feeds by topic and country, any site addable, stories grouped across outlets, in-app reader, muted words, auto refresh) + Soapbox tab with a working Proclaim button (it had none). Deploy pending |
| Harp: best music + podcast app; private MP3 collection; publicly post what you make; value for value / credits | PART (2026-12-18): Your music (Music folder, tracks, queue), Podcasts (search, covers, resume, download), Make (your own show + public feed, Share to Plaza), one player bar. Next: playlists, upload from the browser. Money questions batched for Maxwell |
| Plaza: THE social portal; every app shares here; go live; public / private / Kin circles; simple and sophisticated | PART (2026-12-18): Feed with Everyone / Kin / circles / Only me, cheers, answers, report, circles you manage; Share to Plaza from Herald, Library, Harp. Core: square.rs + tests. Next: share from Ivy, Photos, Shops; go live |
| Rooms said "Macksie is not running" / "Load failed" (Herald, Harp, Plaza) | FIXED in code: framed rooms borrow the shell's Core bridge. Desktop rebuild pending |
| maxwell@macksie.com in Mail | Mailbox created on OVH and tied to his account 2026-12-16. Mail to it still forwards to Gmail (routing unchanged until he decides) |
| Language switch (EN ES FR DE PT) | BUILT in the desktop menu; home, rail and Library words follow it |
| Heavy work off megadesk so Maxwell can game | DONE: builds on minidesk (desktop in a Fedora 44 container there); background services on megadesk lowered in priority, file indexer paused, preview server stopped. bigtop: login needed |
| Find issues and fix them; suggest ideas; ask questions | ONGOING |

| Bug hunt (2026-12-18): signed-in walk of 41 screens | FIXED: members browsing the owner's rooms locked the house out (429); tests wrote into the real settings folder; framed rooms never acted as the member (Ivy, Forge); Ivy face always signed out; Photos showed a developer test album; Herald could never Proclaim; banned words on ~100 screens |

## Built 2026-12-18 and 2026-12-19 (on `overhaul/ui-v2`)
| What | Status |
|---|---|
| The butterfly is 16 apps in four wings plus the Round Table body | DONE (desktop home); website and Android still on the old grid |
| Kids and teens butterfly | DONE: Core tells the app the age band; a kid sees 9 safe apps, a teen everything but Bank and Market |
| Teddy Quest | DONE: its own screen and a Melee tab (catalog, shelf, family quests, ask the Table to show a photo) |
| Office: Docs, Sheets, Slides | DONE: Macksie's own editors, autosave, share by name to read or edit, stale saves refused; Word, web, text, PDF, CSV and web-deck out |
| Notes | DONE |
| Passwords | DONE: zero knowledge (the house never sees a password), recovery key, five wrong tries lock it |
| Texts (SMS) | BUILT, off until Telnyx is set up: `docs/TEXTS-SETUP.md` |
| Calls, and a call that goes live on Ivy (video) or Harp (audio) | DONE (calls are not end-to-end encrypted yet) |
| Live together on Ivy and Harp (up to 9 on stage) | DONE; the Round Table can end a live |
| Ivy: For You feed | DONE: one public formula, no AI, two clips per maker per page |
| Ivy: members post in their own name; only a clip's maker can publish it | DONE 2026-12-19 (before this only the house owner could upload, and any member who knew a private clip's id could publish it) |
| Ivy editor (record, trim, looks, speed, words) | DONE |
| Plaza's Ten Marks; three flags hold a post for the Table | DONE |
| Score: posting and Rises move it; the Table can adjust it with a reason | DONE; profit share is a plan only |
| Kart and Clash renamed Macksie Kart and Macksie Clash | DONE (display names) |
| Tips and money | WAITING on Maxwell: no real money moves until he picks a payment company |
| Known gaps | Members cannot preview a private Ivy clip before publishing; calls not end-to-end encrypted; lives need sign-in to watch |
| Studio, the Workshop: video, sound and picture benches; keep to device, Vault or Ivy | DONE 2026-12-19 (the Studio hex used to open the old work board; Lantern opened the boards, now the browser) |
| Plaza: follow, Following feed, people pages, pass along, edit, pin, polls, #tags, search; all Ten Marks | DONE 2026-12-19 |
| Lives: anyone can watch a public live without an account (crowd only) | DONE 2026-12-19 |
| Tip jars: Lightning, Bitcoin and pay links per person; Tip on Ivy and Plaza; set in the Bank; Macksie never touches the money | DONE 2026-12-19 |
| Android `ivy-app` branch pushed to GitHub as `android/ivy-app` | DONE 2026-12-19 (secret scan clean) |
| Ivy: long clips upload in resumable 8 MB chunks (Glimpse 64 MB, Tale 256 MB, Saga 512 MB; 1 GB per person); Studio uses it too | DONE 2026-12-19, installed on megadesk |
| Ivy rebuilt as a video app: Watch, Live, Make, Mine; full-height player; Live TV wording | DONE 2026-12-19, built on minidesk (lib 1,276, frontend 140, desktop 496) and installed on megadesk 20:24; rollback `~/.local/bin/macksie.bak-20261219-2024-pre-ivyapp`. Checked running 2026-12-20 |
| MacksieOS in the repo (`macksieos/`), new wallpaper, logo, icon, app drop-in | DONE 2026-12-19; the USB image needs Maxwell to run `ssh -t scarlett@minidesk.local sudo bash /mnt/sdb/build/macksieos-iso/build-as-root.sh` |
| Tests (2026-12-19) | Full Core suite 1,606 with only the long-known demo_two_node_fixture failing; lib 1,286, frontend 144, desktop 496 |

## Ivy new look (2026-12-20, branch `ivy-new-look`)
Maxwell, Dec 20: "the entire macksie ecosystem will be purple butterfly themed, subtle and modern". Ivy is redone in that look: Inter, one purple (#5E2B97), Night mode for watching, Day mode everywhere else. Built on minidesk, installed on megadesk only. Not pushed, not deployed.

What changed:
- One Ivy stylesheet (`frontend/src/styles/IvyPage.css`), tokens only. Deleted: the old boxed Ivy styles, the 2026-12-19 override block, the dead `IvyFeed.css`, and Ivy's rules in `room.css` (one rule stays there because a test pins it: the file-chooser button).
- Screens: nav is a slim left rail on wide windows and a bottom bar on narrow ones (icon plus word). Watch fills the window, shows only maker and title, and has heart, comments and more. More holds Tip (coin), Share, Captions and "Send to the Round Table" (same Flag-mark road as before). Controls fade after 2 s idle and come back on any input; comments slide in from the side; keyboard: arrows or j/k move, Space plays or pauses, Esc closes. Live is sections of large tiles ("Live now" today; "Stations" slots in later). Make has a big "Choose a video", "Record in Studio" and "Go live". Mine has clip cards with length, Glimpse/Tale/Saga label, size and visibility, and a purple wax seal on private clips.
- The butterfly (outline, purple) appears only on loading, empty states and the upload bar's leading edge. The 3-butterfly burst on a heart was removed.
- Core: the maker can turn comments off per clip (`POST /api/v1/ivy/mine/{id}/comments {"on": bool}`, `comments_off` on the record, not in the signed proof). Tests: one unit test, one HTTP test (`core/tests/http_ivy_comments_off.rs`).
- Frontend test `frontend/tests/ivy-look.test.mjs` pins the defaults below.

Token names (step 4): the old names lie (`--m-gold` is purple, `--m-black` is white, `--m-parchment`/`--m-cream` are near-black, `--m-amber` is grey). They are not renamed. Honest aliases were added in `tokens.css`: `--canvas`, `--ink`, `--muted`, `--surface`, `--hairline`, `--accent`, `--accent-deep`, `--accent-deep-hover`, `--accent-wash`, `--on-accent`, `--seal`, `--brass`, plus fixed `--day-*` and `--night-*` sets. Found while doing it: in light mode `--m-line`, `--m-wash` and `--m-disabled-fill` point at themselves, so they resolve to nothing on every page that uses them. Not fixed (it would change other apps); `--hairline` and `--accent-wash` carry real values instead.

Open question for Maxwell: the launcher's butterfly is brass (`--m-brass`, #9A7B24). Keep it brass, or make it purple like the rest? Left alone.

Defaults (each is "default, changeable"):
| Default | Where |
|---|---|
| New clips start "Only me"; only the owner can move one to "Everyone" (in Make, or Mine > Options > Show to everyone) | Make, Mine; Core already defaults to private |
| Watch feed: makers you follow first, newest first, then the newest public clips. No ranking. The old "For You" tab is gone from Ivy (its Core road `/feed/foryou` still exists for the Android and old desktop faces) | Watch |
| Glimpse/Tale/Saga are filter chips on the one feed | Watch |
| Heart counts are shown only to the clip's maker (in the Ivy screens) | Watch, maker page |
| Comments on for public clips; the maker can turn them off per clip | Mine > Options |
| Night mode on Watch and the players; Day mode on Live, Make, Mine and maker pages, even when the shell is dark | Ivy only |
| Controls fade after 2 seconds idle | Watch |
| Upload limits unchanged: 8 MB pieces; Glimpse 64 MB, Tale 256 MB, Saga 512 MB; 1 GB per person; 64 GB per house | Core |
| Go live: the shared live form starts at "Everyone" (Members only is the other choice) | LivePicker, shared with Harp and Plaza |

Privacy findings (steps 14 to 16):
- Private clips: stored on the owner's own machine (their Keep) in `~/.config/macksie/videos/` (files written 0600; the folder itself is 0755 on megadesk) with the list in `~/.config/macksie/ivy.json` (0600). Found not encrypted; Maxwell said yes to encrypting everything private (Dec 20). Built: see "Ivy encryption at rest" below.
- Outside addresses: Ivy's own code loads none (no third-party scripts, fonts, analytics or embeds; Inter is served from the app). Two things can reach outside, only when a person acts: a maker's own tip links (Lightning, Bitcoin, pay links they typed) open on click; and Live connects to the house's own LiveKit server at whatever address is set in the Core config (none is set on megadesk).
- View counts and watch history: Ivy keeps neither. Heart counts: the Core still sends every clip's heart count to anyone who reads a feed (the new screens hide it from everyone but the maker; the Android app and the old desktop face still show it). Hiding it in the Core too needs Maxwell's yes, since it changes what other apps receive.
- Public-clip hosting choice ("Only my Keep" or "My Keep plus Macksie"): there is no Macksie server copy of public clips today (the node's public profile server only passes requests through to the owner's Core), so the setting is not shown.
- The Dec 19 rule (the house key on the owner's own computer acts as the owner) is unchanged.

Tests (2026-12-20, minidesk): Core lib 1,287/1,287; full Core suite 1,607 passed, 1 failed (`demo_two_node_fixture`, the long-known one); frontend 155/155 (144 + 11 new); desktop 496/496.

Installed on megadesk 2026-12-20 10:40 (desktop `~/.local/bin/macksie` and Core `~/macksie-door-deploy/bin/macksie-core`, service restarted, new comments road answers). Rollback: `macksie.bak-20261220-1040-pre-ivylook` and `macksie-core.bak-20261220-1040-pre-ivylook` beside them. The Dec 19 `20261219-2024` backups are untouched. Two older Ivy windows (started Dec 19 20:24 and Dec 20 09:24) still run the old binary until closed.

Not done as asked:
- "Go live opens Studio": Studio has no live mode yet, so Go live opens Ivy's own live form (Make > Go live, and the Live screen's button). "Record in Studio" does open Studio.
- The old desktop dist face for Ivy (`renderIvy` in `linux-app/dist/app.js`) is dead code (Ivy is a framed React room) but tests pin it, so it stays.
- Make no longer embeds the clip editor; trimming happens in Studio.

## Ivy encryption at rest (2026-12-20, branch `ivy-new-look`, not installed)
Maxwell, Dec 20: "yes, encrypt private clips, and encrypt everything that's private." Built in the Core (`core/src/ivy_crypto.rs`, wired into `core/src/ivy.rs`), with tests. Installed on megadesk 2026-12-20 13:42 on Maxwell's yes ("Copy and install"). The first start sealed 54 clips, 23 covers and the record file; all 54 clips and 23 covers were then read back through the Core and match the plain copy by SHA-256. Plain copy (with `keys.json`, needed to open the sealed files): `~/macksie-ivy-backup-20261220-pre-seal/` (0700, 1.8 GB). It holds the clips unencrypted, so delete it once Maxwell has watched a few. Rollback binaries: `*.bak-20261220-1345-pre-seal` beside the Core and desktop binaries (the older Core can't read sealed clips, so a rollback also needs the plain copy put back).

What is sealed on disk (AES-256-GCM):
| What | File | Key |
|---|---|---|
| Every clip, private and public | `videos/<id>.ivy` (the name says nothing; the original file name is gone from disk) | the maker's own key |
| Cover frames | `videos/<id>.cover.ivy` | the maker's key |
| Captions | `videos/<id>_captions.vtt` (same name, sealed contents) | the maker's key |
| Titles, descriptions, comments, hearts, follows (the record file) | `ivy.json` | the house key |
| Upload pieces while a clip comes up | `videos/uploads/<id>.part` | a fresh key kept only in memory; a restart drops it with the upload |

Public clips are sealed too: "everything that's private" includes who made what and when, and one rule is simpler than two. The Core opens a public clip when someone asks for it, as before.

Keys: each maker gets their own random key; the house has one for the record file. They are kept in `ivy_keys.json` (0600), listed under a keyed hash rather than the maker's name (so the file does not say who has clips here), each one sealed with a key derived from this Core's device exchange key, which on megadesk is itself locked in the system's credential store (`keys.json` v3). Clips are sealed in 64 KiB pieces, each bound to the clip's id and its place, so a piece cannot be swapped, reordered or cut without the read failing; seeking opens only the pieces a range touches.

Limits (plain):
- This is encryption at rest, not end to end. The house's own Core opens what it serves, so anyone running as Maxwell's user on megadesk while the Core is unlocked can still get the clips through it. It protects a copied disk, a stolen backup or another program reading the folder.
- If `keys.json` (or the credential-store secret that unlocks it) is lost, the clips cannot be opened. Device-key recovery is not built. Backups of `~/.config/macksie` need `keys.json`, `ivy_keys.json` and the credential-store secret to be any use.
- Lengths are not hidden (a sealed clip is about the size of the clip). The number of makers with clips (count of keys) and the number of clips (count of files) are visible on disk.
- Nothing else private is kept by Ivy: the screens keep nothing in browser storage.

The one-time conversion (`IvyStore::migrate_to_encrypted`, run at Core start): each plain clip, cover and captions file is sealed to a staging file, opened again and compared byte for byte, renamed into place, and only then is the plain copy deleted. The record file is sealed last. A clip that fails is left exactly as it was and still plays; the next start tries again. Running it twice changes nothing. Before installing on megadesk: copy `~/.config/macksie/videos` and `ivy.json` somewhere safe first (1.8 GB), then delete the copy once the clips play.

Tests: `ivy_crypto` unit tests (keyring per owner, reopen, wrong device key refused; sealed boxes bound to key, purpose and id; clip ranges across many lengths; tamper, cut and reorder refused; upload pieces), and store tests in `ivy.rs` (clip sealed on disk and plays whole and in ranges; record file sealed and refused under another device key; makers' keys differ; captions sealed; upload pieces sealed; old plain shelf converted, checked, plain copies gone, idempotent; delete removes sealed files). Existing tests that looked at stored bytes now read through the store and keep the same assertions. Plus `core/tests/http_ivy_sealed.rs`: a real Core takes a private clip whole and in chunks, nothing under its data folder holds the clip, title, description or original name in the clear, the owner streams it whole and in ranges (416 past the end), the public road refuses it, and it all opens after a restart.

Tests (2026-12-20, minidesk, after encryption): Core lib 1,299/1,299; full Core suite 1,620 passed, 1 failed (`demo_two_node_fixture`, same as before: the `macksie-directory` binary is not built); frontend 155/155; desktop 496/496.

## Core state encryption at rest (2026-12-20, branch `ivy-new-look`)
Maxwell, Dec 20: "make sure all personal data is encrypted and all systems secure", then "keep building". Built in `core/src/state_seal.rs`.

How it works: when the Core opens its device key it registers its data folder; from then on every `.json` state file written through the Core's shared writers (`paths::write_private_file_atomic`, `write_private_file`, every store's `save_json`, and the own-code writers of accounts, Kin, mail settings, messages, notes, passwords, calendar, lists, outbox, notifications, trusted devices, key exchange, tip jars, Plaza square, news feeds and the Vault key index) rests sealed (AES-256-GCM, key drawn from the device exchange key, each file bound to its own name). Every read in the Core goes through `state_seal::read`, which opens sealed and plain files alike. On start, plain `.json` files directly in the folder are sealed in place, each opened and compared before it replaces the plain one. The `macksie-core` tools (accounts, mail, seeds, bank, member-backup and the rest) open the device key first, so they read and write sealed state too.

Stays plain on purpose: `keys.json`, `identity.json`, `device.json`, `core.json` (read before the device key opens; identity also by the public-profile server), `hands.json`, `leaderboard.json` (read by other programs), Ivy's own sealed files, append-only `.jsonl` logs (security log, events, standing, work records, signup queue), single-value secret files (auth token, LiveKit, bridge, door, backup key), and anything not JSON (game saves, media, Forge repositories, Sentry clips). Subfolders' plain `.json` are sealed when next saved, not swept at start.

The Vault: its objects were already encrypted, but the master key sat in plain text in `vault_keys.json`; that file is now sealed, so a copied folder no longer opens the Vault.

Member backup still copies files byte for byte (sealed files travel sealed, with `keys.json`), so a restore opens on the new machine as before.

Bug caught by the suite before install: four writers appended a newline after the bytes, which would have broken the sealed box (and accounts, Kin, outbox and the Vault key index after their first save). The newline now goes inside the box.

Tests (2026-12-20, minidesk): full Core suite 1,627 passed, 1 failed (`demo_two_node_fixture`, the long-known one: the directory binary is not built); new `state_seal` unit tests and `core/tests/http_state_sealed.rs` (a Core started on plain state seals it, keeps startup files plain, members still sign in, it all opens after a restart, and the member's email is nowhere on disk in the clear); frontend 155/155; desktop 496/496. Tests that read state files directly now read through `state_seal`, with the same assertions; the member-backup test hashes the raw (sealed) bytes, which is what travels.

Installed on megadesk 2026-12-20 16:39 (Core and desktop). The first start sealed 23 state files; the only plain `.json` left are `keys`, `identity`, `device`, `core` and Ivy's two (Ivy seals those itself). Seven API answers (Ivy clips, Harp tracks and playlists, Herald, calendar, Plaza topics, notes) match their pre-install answers byte for byte; `macksie-core accounts list` reads the sealed accounts. Plain copy of every top-level state file (with SHA256SUMS): `~/macksie-state-backup-20261220-1640-pre-stateseal/` (0700, 1.7 MB): delete once all is well. Rollback binaries: `*.bak-20261220-1640-pre-stateseal` (an older Core cannot read sealed state, so a rollback also needs that copy put back).

Same limits as Ivy: encryption at rest only; losing `keys.json` (or what unlocks it) loses everything sealed. **Device-key recovery is built but not turned on** on megadesk (`keys.json` has only the platform slot): Maxwell runs `~/macksie-door-deploy/bin/macksie-core keys recovery-enable` and types a recovery passphrase he keeps somewhere safe. Old backup copies such as `accounts.json.bak-20261206-run18` are not `.json` by name, so they stay plain; deleting them is Maxwell's call.

## Access (founder 2026-12-16, handoff section on trolls)
| | Visitor (automatic, no account) | Saved account (named troll) | Round Table (knight or dame, invite only) |
|---|---|---|---|
| Read everything public, Library, Plaza, Herald | yes | yes | yes |
| Own lists, planner, Kin book | on this device | synced | synced |
| Post, vote, comment, Talk, Mail | asked to save first | yes, small upload limits | yes |
| Phone number, big storage, the Table | no | no | yes |

## Health (checked 2026-12-16)
- OVH backup pull (`macksie-backup.service`): FIXED. It had failed every night since Dec 9 because `~/macksie-dev` pointed at a moved folder. Snapshot `snapshot-20261217T014717Z`, 38,126 files verified.
- `macksie-live-check`: still checks the old server's routes and fails every night. Needs to be retargeted.
- No off-site backup yet. The nightly external-drive job was skipped 3 nights under the gaming guard.
- OVH disk is 84% full. megadesk `/mnt/STORAGE` is 95% full.
- Rollback for the live website: Lane G backups on OVH (`backup-pre-laneg-20261214`). No `DEPLOYED.json` marker yet.

## Waiting on Maxwell (one at a time)
1. Activate knight with the fresh code before about Dec 19, 19:08 CST. This unlocks the content pack.
2. Telnyx identity check and $10 top-up, then the key file and number (steps in `docs/TEXTS-SETUP.md`). Texts go live after this.
3. Pick a payment company for tips, credits and the Faire shop (nothing moves money until then).
4. Cloudflare: delete the `*.macksie.com` wildcard rule and the `ssh` DNS record.
