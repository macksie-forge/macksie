# Macksie status

Last updated: 2026-12-16 (evening), by Claude. This file replaces the old STATUS/START-HERE notes in `~/macksie-dev` (which stop at 2026-11-07).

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

## Health (checked 2026-12-16)
- OVH backup pull (`macksie-backup.service`): FIXED. It had failed every night since Dec 9 because `~/macksie-dev` pointed at a moved folder. Snapshot `snapshot-20261217T014717Z`, 38,126 files verified.
- `macksie-live-check`: still checks the old server's routes and fails every night. Needs to be retargeted.
- No off-site backup yet. The nightly external-drive job was skipped 3 nights under the gaming guard.
- OVH disk is 84% full. megadesk `/mnt/STORAGE` is 95% full.
- Rollback for the live website: Lane G backups on OVH (`backup-pre-laneg-20261214`). No `DEPLOYED.json` marker yet.

## Waiting on Maxwell (one at a time)
1. Activate knight with the fresh code before about Dec 19, 19:08 CST. This unlocks the content pack.
2. Telnyx identity check and $10 top-up. SMS in Talk goes live after this.
3. Cloudflare: delete the `*.macksie.com` wildcard rule and the `ssh` DNS record.
