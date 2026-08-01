# Handoff → Kiro: Android surface parity (Step 8 groundwork)

**Written by:** Claude, 2026-08-01
**Read this cold — it is self-contained. You do not need prior session context.**

## Why you and not Claude

Claude is working in `dame/`, `core/`, `frontend/src/pages/`, and on the
`macksie-server` box. **Stay out of those.** Your work is confined to
`android/` and `docs/UI_VISUAL_EVIDENCE.md`. That keeps us from colliding.

## What is already done (do not redo)

Step 1 of `docs/UI_REDESIGN_TEN_STEPS.md` is complete:

- `frontend/src/styles/tokens.css` — canonical tokens, audited.
- `MacksieShell.jsx` / `.css` — rail, topbar, mobile dock, hardened.
- `android/.../MacksieTokens.kt` — created, wired into `MaterialTheme`.
- `linux-app/dist/styles.css` — now references `var(--font-mono)`,
  `var(--font-serif)`, `var(--font-sans)` instead of raw font stacks.
- Core is green: **306 tests, 0 failing**, `cargo fmt --check` and clippy
  clean at commit `f47b3f7`. Claude fixed a stale test Directory stub that
  was breaking Kin federation delivery. Do not "fix" that again.

## Your task

### 1. Android token audit

No raw color literals anywhere in `android/app/src/main/java/com/macksie/home/`.
Every `Color(0xFF...)` outside `MacksieTokens.kt` is a bug. Find them:

```bash
cd /home/maxwell/macksie
grep -rn "Color(0x" android/app/src/main/java/com/macksie/home/ \
  | grep -v MacksieTokens.kt
```

Replace each with the matching token. The contract, from the concept boards
in `/mnt/STORAGE/Macksie/Concepts/`:

| Token | Value | Usage |
|---|---|---|
| Base black | `#050606` | Canvas everywhere |
| Raised panel | `#0b0d0d`–`#141412` | Cards, bars |
| Flag gold | `#f5b916` | Borders, active state, the only primary action color |
| Bright gold | `#ffd44a` | Focus, hover, pressed |
| Parchment | `#eee4ca` | Body text |
| Muted | `#8d8674` | Secondary labels, timestamps |
| Green | `#68d477` | Verified / healthy / online |
| Amber | `#dc922a` | Pending / degraded / queued |
| Red | `#b7594b` | Failed / revoked / error |

Serif (Georgia) for Ward names only. Monospace (Roboto Mono) for protocol
data, addresses, timestamps, status labels. Sans for body. Corner radius
0–6 dp — never a soft bubble. 1 px gold border at 25–58% opacity on every
panel.

### 2. Get the build green

```bash
cd /home/maxwell/macksie/android && ./gradlew assembleDebug 2>&1 | tail -30
```

If it fails, fix it. Note that these four files are **new and untracked** —
they may not be wired into navigation yet:

- `ModulesScreen.kt`, `WardDetailScreen.kt`
- `AndroidKeySecretStore.kt`, `MacksieTokens.kt`

`ModulesScreen.kt` must render all 18 Wards in the canonical order from
`web/maxwell-profile/site/assets/wards-data.js` — that file is the source of
truth, not any prose doc. Each card needs an honest state badge:
**Live / In Development / Foretold**.

### 3. Screenshot evidence at 390×844

Emulator or device, whichever is faster. For each screen that renders:
Manor, Modules, Portrait, Com, Kin. Capture the honest states you can
actually reach — including "Core unavailable" (stop the foreground service).

Append results to `docs/UI_VISUAL_EVIDENCE.md` in the existing table format:
viewport, local path, SHA-256. Screenshots stay in `/tmp` — they are build
evidence, **not** release assets, and must not be committed.

## Rules you must not break

- **No fabricated data.** The concept boards show `Luna Carter`, `RetroMech`,
  `12,456,789 sats`, `1,246 followers`. Those are art direction, not content.
  Never ship them as live state. Real Core data or an honest empty state.
- **Honest state wording only:** `local`, `queued`, `delivered`, `synced`,
  `verified`, `degraded`, `offline`, `revoked`, `unknown`, `failed`. Never
  invent synonyms. Never show "synced" when it isn't.
- **Foretold Wards** get a navigable explanation page, never fake data.
- **Gold is the only primary action color.** No blue or purple CTAs.
- **Dame is being removed from this repo entirely.** If you see `dame/`
  references, leave them alone — Claude is handling that split.

## Commit as you go

Small commits, honest messages. Do not wait until the end.

## When you are done, report

1. `./gradlew assembleDebug` result (paste the actual tail).
2. Count of raw color literals removed.
3. Which of the 18 Wards render on Android and which do not.
4. The screenshot table you appended.

If you run low on context, commit what works and write what is left into
this file under a `## Remaining` heading. Do not leave the tree broken.
