# Task for opencode (nemotron-3-ultra) — finish the Android token migration

**Written by:** Claude, 2026-08-01.

This task is mechanical find-and-replace with a command that tells you
objectively whether you succeeded. Do exactly what is listed. Do not
redesign anything. Do not refactor. Do not touch files not named here.

**The Android app builds right now.** Your job is to keep it building while
removing a temporary bridge. If your change breaks the build and you cannot
fix it, revert and report — a broken build is much worse than an unfinished
task.

---

## Background

`MacksieTokens.kt` defines the design tokens with an `M*` prefix: `MGold`,
`MGreen`, `MAmber`, `MMuted`, `MPanel`, `MGoldDim`, `MRed`.

Seven screens were written against an older `Macksie*` naming scheme that
nothing defined, so the app would not compile at all. I added an alias block
at the bottom of `MacksieTokens.kt` as a bridge:

```kotlin
val MacksieYellow = MGold
val MacksieGood   = MGreen
val MacksieWarn   = MAmber
val MacksieMuted  = MMuted
val MacksiePanel  = MPanel
val MacksieBorder = MGoldDim
val MacksieDanger = MRed
```

Two names for every colour is a bug waiting to happen. Your job: replace
every use of the old names with the canonical ones, then delete the bridge.

---

## Files you may edit

Only these, all under
`android/app/src/main/java/com/macksie/home/`:

```
ManorScreen.kt   KinScreen.kt      ComScreen.kt    MoreScreen.kt
PortraitScreen.kt   ModulesScreen.kt   WardDetailScreen.kt
MacksieTokens.kt   (only to delete the alias block, in the LAST step)
```

## Files you must NOT touch

Everything else. Especially `core/`, `scripts/`, `frontend/`, `docs/`.
Claude is editing `core/` right now.

---

## The mapping — this is the whole task

| Old name | Replace with |
|---|---|
| `MacksieYellow` | `MGold` |
| `MacksieGood` | `MGreen` |
| `MacksieWarn` | `MAmber` |
| `MacksieMuted` | `MMuted` |
| `MacksiePanel` | `MPanel` |
| `MacksieBorder` | `MGoldDim` |
| `MacksieDanger` | `MRed` |

**Careful — these names must NOT be touched.** They are classes and
composables, not colours, and they legitimately start with `Macksie`:

```
MacksieApp          MacksieCard         MacksieClient
MacksieTheme        MacksieTokens       MacksieDestination
MacksieNavigationBar   MacksieNotification   MacksieNotifications
MacksieRepository   MacksieCoreService  MacksieCoreForegroundService
```

If you do a careless global replace of the string `Macksie`, you will
destroy the app. Replace only the seven exact names in the table, matching
whole words.

---

## Procedure — one file at a time

For each of the seven screen files, in this order:

### 1. See what is in it

```bash
cd /home/maxwell/macksie
grep -n "MacksieYellow\|MacksieGood\|MacksieWarn\|MacksieMuted\|MacksiePanel\|MacksieBorder\|MacksieDanger" \
  android/app/src/main/java/com/macksie/home/ManorScreen.kt
```

### 2. Replace, whole-word only

```bash
cd /home/maxwell/macksie/android/app/src/main/java/com/macksie/home
sed -i 's/\bMacksieYellow\b/MGold/g; s/\bMacksieGood\b/MGreen/g; s/\bMacksieWarn\b/MAmber/g; s/\bMacksieMuted\b/MMuted/g; s/\bMacksiePanel\b/MPanel/g; s/\bMacksieBorder\b/MGoldDim/g; s/\bMacksieDanger\b/MRed/g' ManorScreen.kt
```

The `\b` word boundaries matter. Do not remove them.

### 3. Build

```bash
cd /home/maxwell/macksie/android && ./gradlew assembleDebug 2>&1 | tail -20
```

You need `BUILD SUCCESSFUL`. If you get `BUILD FAILED`, read the error and
fix it. If you cannot fix it in three attempts:

```bash
cd /home/maxwell/macksie && git checkout -- android/app/src/main/java/com/macksie/home/<file>
```

and note it under `## Remaining`.

### 4. Commit that one file

```bash
cd /home/maxwell/macksie
git add android/app/src/main/java/com/macksie/home/ManorScreen.kt
git commit -m "android: use canonical M* tokens in ManorScreen"
```

Then repeat from step 1 with the next file.

---

## Last step — remove the bridge

Only after **all seven** files are done and building:

1. Confirm nothing references the old names anywhere:

```bash
cd /home/maxwell/macksie
grep -rn "MacksieYellow\|MacksieGood\|MacksieWarn\|MacksiePanel\|MacksieBorder\|MacksieDanger" \
  android/app/src/main/java/com/macksie/home/ | grep -v MacksieTokens.kt
```

That must print **nothing**. Note `MacksieMuted` is deliberately left out of
that grep — searching for it also matches `MMuted`. Check it separately with
`grep -rnw "MacksieMuted"`.

2. Delete the alias block at the bottom of `MacksieTokens.kt` — everything
   from the comment line `// Legacy token aliases` to the end of the file.

3. Build one final time. `BUILD SUCCESSFUL` required.

4. Commit:

```bash
git add android/app/src/main/java/com/macksie/home/MacksieTokens.kt
git commit -m "android: drop the legacy token aliases now that nothing uses them"
```

---

## Rules

- **Never commit a failing build.**
- Do not change any user-visible text, especially status words: `local`,
  `queued`, `delivered`, `synced`, `verified`, `degraded`, `offline`,
  `revoked`, `unknown`, `failed`.
- Do not add sample or placeholder data. Empty screens are supposed to be
  empty.
- Do not change layout, spacing, navigation, or logic. Colour token names
  only.
- Never run `git push`, `git reset --hard`, or `git rebase`.
- Never `git add -A` or `git add .` — stage files by name.

---

## Report

Write your answers into this file, then commit it.

### Result

- Files migrated (list, with the count of replacements in each):
- Final `./gradlew assembleDebug` output (paste the last 5 lines):
- Was the alias block removed? (yes/no):
- Output of the final grep (should be empty):

### Remaining

(Any file you reverted or could not migrate, and the error you hit.)
