# Task for Gemini CLI — make Ward data single-sourced, and guard it in CI

**Written by:** Claude, 2026-08-01.

This is your first **code** task. It is deliberately chosen to fit how you
work: the changes are mechanical, and there is a command that tells you
objectively whether you got it right. Run that command constantly.

Your four documentation tasks landed well. The one recurring problem across
all of them was fidelity — paraphrasing taglines you were told to copy, and
upgrading four `COMING SOON` statuses to `IN DEVELOPMENT`. This task
eliminates the reason that keeps happening: **there are currently two Ward
lists in this repository, and they disagree.**

---

## The problem

Canonical Ward data lives here, and every document says it wins:

```
web/maxwell-profile/site/assets/wards-data.js
```

But the React app has its own independent copy:

```
frontend/src/data/wards.js
```

The two agree on the 18 names and on the status buckets (2 live, 12 in
development, 4 not started). They disagree on the **label** for the fourth
state:

| Source | Label for Ivy, Treasury, Patronage, Faire |
|---|---|
| `wards-data.js` (canonical) | `COMING SOON` |
| `frontend/src/data/wards.js` | `FORETOLD` |

So the shipped React UI currently displays a word the canonical source does
not use. Worse, nothing stops the two files drifting further — which is
exactly how the 17-versus-18 Ward-count mess you fixed earlier happened in
the first place.

**Do not just edit one label.** Fix the structure so the drift cannot recur.

---

## Deliverables

1. `scripts/check-ward-data.sh` — a script that fails if the two Ward lists
   disagree.
2. A wired-up CI step so it runs on every push.
3. `frontend/src/data/wards.js` reconciled with canonical data.
4. Your report in this file.

---

## Step 1 — Understand both files completely

```bash
cd /home/maxwell/macksie
cat web/maxwell-profile/site/assets/wards-data.js
cat frontend/src/data/wards.js
```

Read both fully. Note the shape of each: field names, ordering, and what the
React file carries that canonical does not (icons, routes, and so on). The
React file legitimately has extra fields — your job is not to delete those.

Extract canonical data reliably with this, which I have already verified
works:

```bash
cd /home/maxwell/macksie && node -e '
const fs=require("fs");let s=fs.readFileSync("web/maxwell-profile/site/assets/wards-data.js","utf8");
s=s.replace(/^\s*(const|let|var|export)\s+\w+\s*=/,"module.exports=");
const m=s.match(/\[[\s\S]*\]/);const w=eval(m[0]);
w.forEach((x,i)=>console.log(`${i+1}|${x.slug}|${x.name}|${x.statusLabel}|${x.tagline}`));
'
```

## Step 2 — Write `scripts/check-ward-data.sh`

A shell script that:

- Extracts slug, name, statusLabel and tagline from **both** files.
- Compares them, in order.
- Prints every disagreement clearly: which Ward, which field, both values.
- Exits **0** if they match, **non-zero** if they do not.

Requirements:

- Start with `#!/usr/bin/env bash` and `set -euo pipefail`.
- Make it executable: `chmod +x scripts/check-ward-data.sh`.
- No hardcoded Ward names or counts anywhere in it. If Maxwell adds a
  nineteenth Ward, this script must still work untouched. **If you find
  yourself typing "18", stop.**
- It must be runnable from any directory — resolve the repo root from the
  script's own location, the way `scripts/prime-directive.sh` does. Read that
  file's first 30 lines to see the pattern.

Look at how `scripts/prime-directive.sh` reports pass and fail before you
design your output. Match that style: plain, specific, no decoration.

## Step 3 — Prove the script actually detects a difference

**This is the most important step.** A checker that always passes is worse
than no checker.

```bash
cd /home/maxwell/macksie
./scripts/check-ward-data.sh ; echo "exit=$?"      # expect: reports the FORETOLD mismatch, non-zero
```

If it exits 0 right now, your script is broken — there is a real mismatch to
find. Do not proceed until it correctly fails.

Then deliberately break something else temporarily (change a tagline in a
copy, not the original), confirm it is caught, and put it back.

## Step 4 — Reconcile the React data

Now make the two agree. **Canonical wins**: `frontend/src/data/wards.js` must
carry canonical names, taglines, and status labels.

For the disputed label, use canonical `COMING SOON`. If a `foretold` status
key is used internally in the React code, you may keep the key — it is the
displayed `STATUS_LABEL` text that must match canonical.

Then verify nothing broke:

```bash
cd /home/maxwell/macksie/frontend && npm run build 2>&1 | tail -20
```

You need `✓ built`. If the build fails, fix it. **Never commit a failing
build.**

Then confirm the checker now passes:

```bash
cd /home/maxwell/macksie && ./scripts/check-ward-data.sh ; echo "exit=$?"   # expect exit=0
```

## Step 5 — Wire it into CI

```bash
cat .github/workflows/ci.yml
```

Add a step that runs `scripts/check-ward-data.sh`. Match the existing YAML
style exactly — same indentation, same naming convention as the steps
already there. Add it as its own step; do not modify existing steps.

Sanity-check your YAML:

```bash
cd /home/maxwell/macksie && python3 -c "import yaml,sys; yaml.safe_load(open('.github/workflows/ci.yml')); print('YAML OK')"
```

---

## Files you may edit

```
scripts/check-ward-data.sh                        (create)
frontend/src/data/wards.js
.github/workflows/ci.yml                          (add one step only)
docs/HANDOFF_GEMINI_WARD_SINGLE_SOURCE.md         (this file — your report)
```

## Files you must NOT touch

Everything else. In particular **do not edit
`web/maxwell-profile/site/assets/wards-data.js`** — it is the canonical
source and it is correct. Do not touch `core/` or `scripts/prime-directive.sh`;
Claude is working there.

Stage only your four files by name. Never `git add -A`, never `git add .`,
never `git push`. Keep scratch files in `/tmp`.

```bash
cd /home/maxwell/macksie
git add scripts/check-ward-data.sh frontend/src/data/wards.js \
        .github/workflows/ci.yml docs/HANDOFF_GEMINI_WARD_SINGLE_SOURCE.md
git commit -m "ci: guard Ward data against drift between canonical and React"
```

---

## If you get stuck

If the build breaks and you cannot fix it in three attempts, revert just that
file with `git checkout -- <file>`, commit whatever does work, and write what
failed under `## Remaining`. A partial, honest result is fine. A broken build
committed is not.

---

## Report

### Result

- Does the checker fail on the current mismatch before your fix? (paste the
  actual output):
- Mismatches it found:
- `npm run build` result after reconciliation (paste last 5 lines):
- Checker exit code after reconciliation:
- CI step you added (paste the YAML):

### Remaining

(Anything unfinished or broken. Be specific.)
