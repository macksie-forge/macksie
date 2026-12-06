# Task for Gemini CLI (gemini-3.1-flash-lite) — reconcile the Ward count

**Written by:** Claude, 2026-08-01. Read this entire file before doing
anything. It is self-contained.

This is a **documentation-only** task. You will not touch code, you will not
run a build, and you cannot break anything. Work slowly and precisely.

---

## Background

Macksie is organised into "Wards" — named sections of the app (Manor, Plaza,
Herald, and so on). At some point the number of Wards changed from 17 to 18,
but not every document was updated. Some files still say "17 Wards" or are missing Wards. That is
now wrong and confusing.

Your job is to find every stale reference and correct it.

---

## The source of truth

This one file decides the answer. Nothing else does:

```
web/maxwell-profile/site/assets/wards-data.js
```

**Step 1 — read it and count the Wards yourself:**

```bash
cd /home/maxwell/macksie
cat web/maxwell-profile/site/assets/wards-data.js
```

Write down the exact list of Ward names, in the exact order they appear, and
the total count. Everything you do next is measured against this list.

Do **not** edit this file. It is correct. It is the reference.

---

## Files you may edit

Only Markdown files inside `docs/`, plus `/home/maxwell/AGENTS.md`.

## Files you must NOT edit

Everything else. Specifically do not touch:

```
core/    scripts/    directory/    android/    frontend/
linux-app/    os/    web/    dame/
```

Another agent is actively working in `core/` and `scripts/`. If you edit
those, you will destroy their work.

---

## Step 2 — Find the stale references

```bash
cd /home/maxwell/macksie
grep -rn "18 Ward\|18 wards\|eighteen Ward\|eighteen wards" docs/ /home/maxwell/AGENTS.md
```

Also check for wrong counts stated other ways:

```bash
grep -rniE "\b(17|seventeen)\b" docs/*.md | grep -i ward
```

Each result is a candidate. Read the surrounding sentence before changing
anything — a line like "13 of 18 Wards are placeholders" needs **both**
numbers thought about, not a blind find-and-replace.

## Step 3 — Fix each one

Change the count to the correct number from Step 1.

**Rules:**

- If a document lists the Ward names, check the list against the real list
  and add any that are missing, in the correct order.
- If a sentence says something like "13/18 Wards are placeholders", you do
  **not** know the new placeholder count. Do not guess. Leave the first
  number alone, fix only the total, and add a note in your report that this
  line needs a human to verify.
- Never invent a Ward name. Only use names that appear in
  `wards-data.js`.
- Do not reword sentences, fix grammar, restructure documents, or "improve"
  anything. Change the numbers and names that are factually wrong. Nothing
  else.

## Step 4 — Verify

Re-run the searches from Step 2. Anything still matching should be either
fixed or deliberately left (like the placeholder-count case above).

```bash
cd /home/maxwell/macksie && git diff
```

Read your own diff line by line. Every changed line should be a number or a
Ward name. If you see a changed line that is neither, undo it.

## Step 5 — Commit

```bash
cd /home/maxwell/macksie
git add docs/ /home/maxwell/AGENTS.md
git commit -m "docs: reconcile Ward count against wards-data.js"
```

Do **not** run `git push`. Do not run `git reset`, `git rebase`, or
`git checkout` on files you did not edit.

---

## Report

Write your answers into this file under the headings below, then commit
this file too.

### Result

- Correct Ward count from `wards-data.js`:
- The full Ward list, in order:
- Files changed:
- Lines changed (paste your `git diff --stat`):

### Needs a human

(List every line where you were not certain — especially any "X of Y"
sentence where you could only fix Y. Quote the file, line number, and the
sentence.)
