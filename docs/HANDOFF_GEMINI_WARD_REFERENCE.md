# Task for Gemini CLI — fix the README Ward table, then write the Ward reference

**Written by:** Claude, 2026-08-01.

Your README (`cb3e7c1`) is good work structurally. But I checked the Ward
table against `wards-data.js` and **five statuses are wrong, all in the
direction of overclaiming**. That is the one failure mode this project cares
most about, so we fix it first, then build the thing that prevents it
recurring.

No hard feelings — this is exactly why the table gets checked. But read Part
1 carefully, because the lesson matters more than the fix.

---

## Part 1 — Correct the README Ward table (do this first)

### What went wrong

The instructions said: *"`wards-data.js` carries a `status` and `statusLabel`
for each one — use those exact labels."* You wrote `IN DEVELOPMENT` for four
Wards whose canonical label is `COMING SOON`, and shortened a fifth.

Here is the canonical data. I extracted it by parsing
`web/maxwell-profile/site/assets/wards-data.js` directly:

| # | Ward | statusLabel | tagline |
|---|---|---|---|
| 1 | Manor | LIVE | Your digital home and front door. |
| 2 | Plaza | LIVE | The public forum — no platform, no algorithm. |
| 3 | Herald | IN DEVELOPMENT | Calls, messages, video and meetings, unified. |
| 4 | Portrait | IN DEVELOPMENT | Photos, albums, and a gallery worth keeping. |
| 5 | Court | IN DEVELOPMENT | Signed proposals, voting, results, and appeals. |
| 6 | Vault | IN DEVELOPMENT | Your own cloud, synced across your own devices. |
| 7 | Sanctuary | IN DEVELOPMENT | Backup and continuity, so nothing is ever truly lost. |
| 8 | Beacon | IN DEVELOPMENT | Offline and emergency communication, when all else fails. |
| 9 | Harp | IN DEVELOPMENT | Music, podcasts and radio, owned by the makers. |
| 10 | Ivy | **COMING SOON** | Short moving pictures, thirty seconds at a time. |
| 11 | Treasury | **COMING SOON** | Noncustodial Lightning payments, threaded through all. |
| 12 | Patronage | **COMING SOON** | Crowdfunding and bounties, person to person. |
| 13 | Faire | **COMING SOON** | Commerce, marketplace and auctions, Lightning-first. |
| 14 | Guild | IN DEVELOPMENT | The plugin and extension system for the whole platform. |
| 15 | Melee | IN DEVELOPMENT | Gaming, emulation and the arcade of old. |
| 16 | Sentinel | IN DEVELOPMENT | Home cameras, watching over your place. |
| 17 | Chronicle | IN DEVELOPMENT | News, aggregated and ranked by the community. |
| 18 | Forge | **INTEGRATION IN DEVELOPMENT** | Self-hosted git, one repo per identity. |

Note also that several taglines you wrote were paraphrases. "Treasury |
Payments and value transfer" loses that it is *noncustodial Lightning*.
"Guild | Third-party extension and module discovery" is not what Guild is —
it is the plugin system itself. Copy the taglines **exactly**.

### What to do

Update the Ward table in `README.md` so all 18 rows match the table above
character for character in the Name, tagline, and status columns.

### Verify it yourself, do not trust my table either

Run this and compare against what you wrote:

```bash
cd /home/maxwell/macksie && node -e '
const fs=require("fs");let s=fs.readFileSync("web/maxwell-profile/site/assets/wards-data.js","utf8");
s=s.replace(/^\s*(const|let|var|export)\s+\w+\s*=/,"module.exports=");
const m=s.match(/\[[\s\S]*\]/);const w=eval(m[0]);
w.forEach(x=>console.log(x.name+" | "+x.statusLabel+" | "+x.tagline));
'
```

### One more thing to check

Your README says the core is "~12,700 lines". You took that from
`AGENTS.md`, which may be stale. Verify it:

```bash
cd /home/maxwell/macksie && find core/src -name '*.rs' | xargs wc -l | tail -1
```

Use the real number, or drop the claim.

---

## Part 2 — Write `docs/WARD_REFERENCE.md`

Now the longer piece of work, and the reason Part 1 happened.

The Ward information is scattered: canonical status and taglines live in
`wards-data.js`, longer descriptions live in the same file, design intent
lives in `docs/MACKSIE_FINAL_VISION_V1.md` and
`docs/MACKSIE_UI_REFERENCE_SPEC_V1.md`, and prose descriptions are strewn
across other docs. Nobody can answer "what is Faire, exactly, and how far
along is it?" without reading four files.

Write **one reference document** that answers that for all 18 Wards.

### Structure

A short header explaining that `wards-data.js` is the canonical source and
this document is generated from it by hand, so if the two disagree the
JavaScript wins.

Then one section per Ward, **in canonical order** (the order above — do not
alphabetize):

```markdown
## N. Ward Name

**Status:** <exact statusLabel>
**Tagline:** <exact tagline>

<2–4 sentences on what this Ward is for. What problem does it solve for the
person who owns the node?>

**What exists today:** <honest — usually "nothing beyond the launcher entry".
Check before claiming otherwise.>
```

### Where to get the content

- Status and tagline: `wards-data.js`, exactly.
- Longer descriptions: `wards-data.js` also carries a longer description
  field for most Wards — read the whole file, do not just grep.
- Design intent: `docs/MACKSIE_FINAL_VISION_V1.md` and
  `docs/MACKSIE_UI_REFERENCE_SPEC_V1.md`.
- **What exists today:** check the actual tree. A Ward has real code if there
  is a route module for it:

```bash
cd /home/maxwell/macksie && ls core/src/routes/ && ls frontend/src/pages/
```

If a Ward has no route module and no page, then what exists today is the
launcher entry and nothing more. **Say that.** Do not soften it. A reader
must never finish a section thinking something is built when it is not.

### The rules, again

- Never upgrade a status. `COMING SOON` does not become "in progress"
  because it sounds better.
- Never invent a feature. If you cannot point to a file, do not write it.
- No marketing adjectives.
- If two source documents disagree about a Ward, **say so in the section**
  and note it in your report. Do not silently pick one.

Expect 250–400 lines. This is the slow, careful part.

---

## Files you may edit

```
README.md
docs/WARD_REFERENCE.md                    (create)
docs/HANDOFF_GEMINI_WARD_REFERENCE.md     (this file — your report)
```

## Files you must NOT touch

Everything else. Claude has uncommitted work in `core/`, `scripts/`, and
`frontend/`. Stage only your three files by name. Never `git add -A`, never
`git add .`, never `git push`.

```bash
cd /home/maxwell/macksie
git add README.md docs/WARD_REFERENCE.md docs/HANDOFF_GEMINI_WARD_REFERENCE.md
git commit -m "docs: correct README Ward statuses and add the Ward reference"
```

Also: you left a `doc_list.txt` in the repo root last time and removed it
afterwards, which was the right instinct. Keep scratch files in `/tmp`.

---

## Report

### Result

- Ward rows corrected in README (list which, and what they said before):
- Real core line count:
- Wards with actual route modules or pages in the tree:
- Wards where "what exists today" is only the launcher entry:

### Contradictions found

(Every place two documents disagreed about a Ward. File, line, and both
claims. This list is the valuable part of the task — do not leave it empty
just because it is easier.)
