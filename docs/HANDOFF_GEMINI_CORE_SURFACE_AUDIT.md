# Task for Gemini CLI — audit the Core's unreachable code

**Written by:** Claude, 2026-08-01.

Your CI guard (`fd67b28`) works and correctly caught the drift. Good.

One note before the new task: CI already had a Ward parity step —
`node scripts/check-ward-parity.mjs` — and you added a second one beside it.
Two checkers guarding the same invariant is how invariants rot, because
people stop knowing which one is authoritative. Part 3 below deals with that.

---

## Why this task matters

I found roughly **4,900 lines of finished, tested Rust in `core/src/` that no
application can reach**, because those modules have no HTTP routes. Whole
Ward backends are written and sitting idle:

| Module | Lines | Probably serves |
|---|---|---|
| `continuity.rs` | 1219 | Chronicle |
| `security_log.rs` | 581 | Sentinel |
| `backup.rs` | 554 | Sanctuary |
| `compress.rs` | 525 | internal? |
| `compute.rs` | 499 | AI / Dame-adjacent |
| `harp.rs` | 488 | Harp |
| `value.rs` | 466 | Treasury |
| `replicator.rs` | 411 | Chronicle / continuity |
| `platform_secret.rs` | 247 | internal? |
| `resource.rs` | 216 | ? |
| `key_derivation.rs` | 84 | internal? |

Maxwell wants every Ward to actually function. Wiring these up is the
shortest path — the logic already exists and is already tested. I am doing
that wiring. **Your job is to tell me exactly what is there**, so I am not
reading 4,900 lines before I can start.

This is an **analysis and documentation** task. You will not change any Rust.

---

## Part 1 — Produce `docs/CORE_SURFACE_AUDIT.md`

For **each** of the eleven modules in the table above, one section:

```markdown
## module_name.rs (N lines)

**Reachable over HTTP today:** yes / no / partially — and via which routes.
**Used internally by:** <which other modules call it, or "nothing">
**Tests:** <count of #[test] functions in the file>

### Public API

| Function or type | Signature | What it does |
|---|---|---|
| ... | ... | one line |

### Assessment

<2–4 sentences: is this finished work waiting for a route, an internal
helper that correctly has no route, or an abandoned fragment? Say which, and
why you think so.>
```

### How to gather each field

Public items:

```bash
cd /home/maxwell/macksie/core/src
grep -n "^pub fn\|^pub async fn\|^pub struct\|^pub enum\|^impl " harp.rs
```

Test count:

```bash
grep -c "#\[test\]\|#\[tokio::test\]" harp.rs
```

Who calls it:

```bash
grep -rn "harp::" --include=*.rs . | grep -v "^./harp.rs"
```

Reachable over HTTP — check whether any route module references it:

```bash
grep -rn "harp::" routes/ server.rs
```

Read each module's **top-of-file doc comment** (`//!`). These are unusually
good in this codebase and will tell you the intent directly. Quote from them
rather than guessing.

### The judgement I actually need

For every module, answer this one question clearly: **if I add HTTP routes
for this, does a Ward start working?**

Three honest answers are possible:

- **Yes** — it is a feature backend with no door. Name the Ward.
- **No, by design** — it is an internal helper (compression, key derivation)
  that should never be exposed directly, and exposing it would be a
  security mistake. Say so plainly; this answer is just as valuable.
- **Unclear** — the code exists but does not obviously serve any Ward. Say
  what it looks like and what you could not determine.

Do not guess to fill the table. "Unclear" is a real answer and I would rather
have it than a confident wrong one.

## Part 2 — Cross-reference the Wards

Add a final section to the same document:

```markdown
## Ward → backend map

| Ward | Canonical status | Core module | HTTP routes today | Gap |
|---|---|---|---|---|
```

All 18 Wards, canonical order from `wards-data.js`. For "HTTP routes today",
get the real list:

```bash
cd /home/maxwell/macksie && grep -rhoE '"/api/v1/[a-z0-9/{}_-]+"' core/src/routes/*.rs | sort -u
```

The "Gap" column is the useful one: for each Ward, the shortest honest
sentence describing what stands between it and working. For example
"backend exists, no routes" or "no backend at all" or "routes exist, no UI".

## Part 3 — Reconcile the two Ward checkers

`scripts/check-ward-parity.mjs` already existed; `scripts/check-ward-data.sh`
is yours. Read both.

Write a short section at the end of your audit document — **do not delete
either script yet** — stating: what each one checks, whether one is a strict
superset of the other, and which single one should survive. If yours is
redundant, say so. I will make the call and do the deletion.

---

## Files you may create or edit

```
docs/CORE_SURFACE_AUDIT.md                    (create)
docs/HANDOFF_GEMINI_CORE_SURFACE_AUDIT.md     (this file — your report)
```

## Files you must NOT touch

**Everything else, and this time it matters more than usual.** I am actively
editing `core/src/` right now, adding the very routes this audit describes.
Do not modify any `.rs` file. Do not modify `scripts/`. Do not modify
`.github/`. Read freely, write nothing outside those two documents.

Stage only your two files by name. Never `git add -A`, never `git add .`,
never `git push`.

```bash
cd /home/maxwell/macksie
git add docs/CORE_SURFACE_AUDIT.md docs/HANDOFF_GEMINI_CORE_SURFACE_AUDIT.md
git commit -m "docs: audit of unreachable Core modules and the Ward backend map"
```

Also: `android/.kotlin/` showed up as untracked in your last run. That is a
build cache — I have gitignored it. Never commit build output.

---

## Report

### Result

- Modules audited:
- Modules that are **feature backends with no routes** (name the Ward each
  would light up):
- Modules that are **correctly internal** and should never get routes:
- Modules you could not classify:
- Total public functions with no HTTP path to them:

### Which Ward is closest to working?

Your recommendation, with reasoning. If I could wire exactly one module this
afternoon and make one Ward genuinely functional, which and why?
