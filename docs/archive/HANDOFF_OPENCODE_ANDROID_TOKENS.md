# Task for opencode (nemotron-3-ultra-free) — Android design token sweep

**Written by:** Claude, 2026-08-01. Read this whole file first. It is
self-contained — you do not need any prior session context.

This task is deliberately mechanical and verifiable. Do exactly what is
listed. Do not redesign anything. Do not refactor. Do not "improve" code that
is not named below.

---

## Files you may edit

**Only** files under:

```
/home/maxwell/macksie/android/app/src/main/java/com/macksie/home/
```

## Files you must NOT touch — another agent is working in them right now

```
core/          scripts/          directory/          dame/
frontend/      linux-app/        os/                 docs/ (except this file)
```

If your change requires editing anything outside `android/`, **stop** and
write what you needed into the `## Remaining` section at the bottom instead.

---

## The goal, in one sentence

Every hard-coded color in the Android app is replaced by the matching named
token from `MacksieTokens.kt`, and `./gradlew assembleDebug` still succeeds.

---

## Step 1 — See the problem

```bash
cd /home/maxwell/macksie
grep -rn "Color(0x" android/app/src/main/java/com/macksie/home/ | grep -v MacksieTokens.kt
```

Every line that prints is one thing to fix. If nothing prints, skip to Step 4
and report that the sweep was already clean.

## Step 2 — Learn the token names

```bash
cat android/app/src/main/java/com/macksie/home/MacksieTokens.kt
```

This file is the source of truth. Use the names that are actually defined in
it. Do not invent token names. Do not add new tokens unless a color in Step 1
has no match at all — and if you must add one, add it to `MacksieTokens.kt`
and nowhere else.

For reference, this is the design contract the tokens encode:

| Meaning | Hex | Use for |
|---|---|---|
| Base black | `#050606` | Screen background |
| Raised panel | `#0b0d0d` – `#141412` | Cards, bars, surfaces |
| Flag gold | `#f5b916` | Borders, active state, primary actions |
| Bright gold | `#ffd44a` | Focus, hover, pressed |
| Parchment | `#eee4ca` | Body text |
| Muted | `#8d8674` | Secondary labels, timestamps |
| Green | `#68d477` | verified / healthy / online |
| Amber | `#dc922a` | pending / degraded / queued |
| Red | `#b7594b` | failed / revoked / error |

Match by **meaning**, not by closest hex. A red that marks a revoked grant is
the red token; a red that is part of an illustration is not.

## Step 3 — Fix one file at a time

For each file from Step 1:

1. Replace the literal with the token name.
2. Add the import if the file needs it.
3. Build (Step 4).
4. Commit that one file (Step 5).

Do not do all files in one pass and build once at the end. One file, one
build, one commit. If a file fights you, skip it and note it under
`## Remaining`.

## Step 4 — Verify

```bash
cd /home/maxwell/macksie/android && ./gradlew assembleDebug 2>&1 | tail -30
```

You are looking for `BUILD SUCCESSFUL`. If you get `BUILD FAILED`, read the
error, fix it, and build again. **Never commit a failing build.** If you
cannot fix it in three attempts, revert that one file with

```bash
git checkout -- <the file>
```

and note it under `## Remaining`.

## Step 5 — Commit

```bash
cd /home/maxwell/macksie
git add android/app/src/main/java/com/macksie/home/<file>
git commit -m "android: use design tokens instead of raw color literals in <file>"
```

Commit after every file that builds. Do not push.

---

## Rules that are not negotiable

- **Do not change any text a user sees.** Especially status words. The app
  says exactly these and nothing else: `local`, `queued`, `delivered`,
  `synced`, `verified`, `degraded`, `offline`, `revoked`, `unknown`,
  `failed`. If you see one of those, leave the string alone.
- **Do not add sample or placeholder data.** No fake names, follower counts,
  balances, or messages. If a screen looks empty, it is supposed to look
  empty.
- **Do not change layout, spacing, navigation, or logic.** Colors only.
- **Do not edit `MacksieTokens.kt`** except to add a genuinely missing token.
- **Do not run** `git push`, `git reset --hard`, `git rebase`, or delete any
  file.

---

## Report when you finish

Write your answers directly into this file under the headings below, then
commit this file too.

### Result

- Raw color literals found:
- Raw color literals replaced:
- Final `./gradlew assembleDebug` result (paste the last 5 lines):
- Files committed:

### Remaining

(Anything you skipped, could not build, or needed access outside `android/`.
Be specific — the next agent picks up from here.)
