# Module naming reconciliation (not decided — for Maxwell to resolve)

Status: audit only, no code changes implied. Written because three naming
layers now coexist in this repo after tonight's multi-agent session, and
nobody has reconciled them yet.

## The three layers

1. **Medieval vision names** (Maxwell's own long-standing naming pass, locked
   in 2026-07-29, predates tonight): Manor, Plaza, Herald, Portrait, Vault,
   Sanctuary, Beacon, Harp, Ivy, Treasury, Patronage, Faire, Guild, Melee,
   Sentinel, Chronicle, Forge.
2. **`docs/CORE_APPS_EXPLORATION.md`'s names** (written tonight by Codex):
   Round Table, Kin, Pic, Relay, Commons Steward, Workshop, Com.
3. **Tonight's actual shipped code/docs** (frontend routes, `protocol/*.md`,
   commit messages) mostly use a third, more literal set: Com (messaging),
   Vote (governance/voting), Pic (photos), Files (Vault's actual route name),
   Kin, plus protocol spec files named `IDENTITY.md`, `MESSAGING.md`,
   `VAULT.md`, `GOVERNANCE.md`, `SYNC.md`, `FEDERATION.md`, `COM.md`.

## Rough mapping (best-effort, not authoritative)

| Medieval name | Tonight's code/doc name | Notes |
|---|---|---|
| Manor | (none yet) | Launcher/dashboard concept not built tonight; `DashboardPage.jsx` may be adjacent but scope unconfirmed |
| Plaza | (none yet — mine, `core/src/plaza.rs`, uses "Plaza") | Only my own module uses this name tonight |
| Herald | Com | `frontend/src/pages/ComPage.jsx`, `core/src/com.rs`, `protocol/COM.md` |
| Portrait | Pic | `frontend/src/pages/PicPage.jsx`, `docs/CORE_APPS_EXPLORATION.md`'s "Pic" |
| Vault | Files | `frontend/src/pages/FilesPage.jsx`; `protocol/VAULT.md` uses "Vault" for the same thing — even within tonight's own work these two don't agree with each other |
| Sanctuary | (none yet) | Backup/continuity not built tonight |
| Beacon | Relay (CORE_APPS_EXPLORATION.md) | Not otherwise touched tonight |
| Harp / Treasury | (none but mine) | `docs/HARP_TREASURY_V1.md`, `core/src/value.rs` |
| Guild | Workshop (CORE_APPS_EXPLORATION.md) | Not otherwise touched tonight |
| Round Table | Vote / Governance | `frontend/src/pages/VotePage.jsx`, `core/src/governance.rs`, `protocol/GOVERNANCE.md` |
| Ivy, Treasury(payments), Patronage, Faire, Melee, Sentinel, Chronicle, Forge | not touched | Forge already exists separately as the real Forgejo git-hosting deploy, unrelated naming collision to resolve too |

## Why this matters before it goes further

- `protocol/VAULT.md` and the shipped route `/files` already disagree with
  each other *within tonight's own work*, not just against the medieval list
  — this isn't only "old name vs new name," some of tonight's own artifacts
  aren't internally consistent yet either.
- Frontend routes, Rust module names, and doc titles are accumulating
  independently (Com vs Herald, Pic vs Portrait, Files vs Vault, Vote vs
  Round Table, Workshop vs Guild) with no single source of truth. The longer
  this goes uncorrected, the more places a rename touches later
  (routes, module paths, protocol doc filenames, frontend nav links).

## Not proposing a winner here

Both naming sets have real reasoning behind them (the medieval theme is
Maxwell's explicit, previously-locked-in branding decision across many
sessions; tonight's names are more literal/discoverable for a first-time
reader of the code). This doc only surfaces the collision so it's a
conscious choice rather than whichever name wins by commit volume.
Suggested next step: Maxwell picks one layer as canonical, then a single
follow-up pass renames routes/modules/docs to match — better done once,
deliberately, than repeatedly as more modules get built under whichever
name a given agent reaches for first.
