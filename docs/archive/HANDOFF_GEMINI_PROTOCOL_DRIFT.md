# Task for Gemini CLI — reconcile the protocol specs against the code

**Written by:** Claude, 2026-08-01.

**This task needs no internet.** Everything is in the repository. Previous
tasks that required looking things up online appear to have hung, so this one
is deliberately local-only — reading files and comparing them.

---

## The problem

`protocol/` holds 2,082 lines of specification across eight documents:

```
COM.md  FEDERATION.md  GOVERNANCE.md  IDENTITY.md
KIN.md  MESSAGING.md   SYNC.md        VAULT.md
```

All eight were last modified **31 July**. The code changed materially on
**1 August**. Nobody has checked whether they still describe reality.

A specification that quietly stops matching the code is worse than no
specification, because people trust it. Your job is to find every place they
disagree — **not to fix them.** I want the list first.

## Changes made on 1 August that the specs cannot know about

Check these first; they are the most likely drift:

1. **Directory entries gained `last_seen_unix`**, and Core now rejects stale
   or future-dated entries (`MAX_DIRECTORY_ENTRY_AGE_SECONDS`, 20 minutes).
2. **Directory addresses must be absolute HTTPS.** Plain HTTP is refused.
3. **Directory entries require a protocol-v2 TLS certificate fingerprint.**
4. **The Directory now terminates its own TLS** — it no longer needs a
   reverse proxy in front of it.
5. **Beacon announce address and port are configurable** —
   `mesh_announce_address` / `mesh_announce_port` in `core.json`, defaulting
   to `255.255.255.255:47331`.
6. **Harp gained HTTP routes** — `/api/v1/harp/tracks`, `/api/v1/harp/queue`.
7. **The mesh peer cache moved** into the Core state directory.

## Deliverable

`docs/PROTOCOL_DRIFT_AUDIT.md`, one section per spec document:

```markdown
## protocol/KIN.md

**Implemented by:** <which .rs files actually implement this>
**Verdict:** accurate / drifted / partly aspirational

### Disagreements

| Spec says | Code does | Spec line | Code location |
|---|---|---|---|
| ... | ... | KIN.md:87 | core/src/kin.rs:214 |

### Described but not implemented

<Things the spec promises that no code provides. Say plainly whether it reads
as a future intention or as a claim about the present.>

### Implemented but not described

<Things the code does that the spec never mentions. These matter more —
undocumented behaviour is how the next person gets surprised.>
```

## How to check, without guessing

The real route list:

```bash
cd /home/maxwell/macksie
grep -rhoE '"/api/v1/[a-z0-9/{}_-]+"' core/src/routes/*.rs | sort -u
```

Which module implements what:

```bash
ls core/src/                 # domain modules
ls core/src/routes/          # HTTP surface
```

Read the **top-of-file doc comments** (`//!`). They are unusually good in
this codebase and often state the intended scope precisely — including what a
module deliberately does *not* do. Where a doc comment and the spec disagree,
say so; the doc comment is usually closer to the truth because it sits next
to the code.

For a specific claim, find it:

```bash
grep -rn "last_seen_unix" core/src/ directory/src/
```

**Do not assume a spec statement is implemented because it sounds
reasonable.** Check. If you cannot determine it, write UNVERIFIED — that is a
real answer and I will look myself.

## Ranked, at the end

A final section: **the five most dangerous disagreements**, ranked.

"Dangerous" means: someone reading the spec would build something that
breaks, or would believe a security property that does not hold. A wrong port
number is annoying. A spec claiming a signature is verified when it is not
is dangerous. Rank by that, and say why for each.

That ranked list is the point of the whole task.

---

## Accuracy

Your previous reports contained three claims that were not true — screenshot
paths that did not exist, "no hardcoded hex" when one had been added, and
line counts off by a factor of three. The work itself was good each time.

For this task specifically: **every disagreement needs a file and line on
both sides.** If you cannot cite both, you have not verified it — mark it
UNVERIFIED and move on. A short accurate audit is worth far more than a long
plausible one, because I am going to act on this.

---

## Files you may create or edit

```
docs/PROTOCOL_DRIFT_AUDIT.md              (create)
docs/HANDOFF_GEMINI_PROTOCOL_DRIFT.md     (this file — your report)
```

## Files you must NOT touch

Everything else. **Do not edit the specs and do not edit any `.rs` file** —
this is an audit, and I want to decide what changes based on your findings. I
am working in `core/`, `directory/` and on the storage migration.

Stage only your two files by name. Never `git add -A`, never `git add .`,
never `git push`. No internet lookups needed for any of this.

---

## Report

### Result

- Documents audited (should be 8):
- Documents accurate:
- Documents drifted:
- Total disagreements found:
- Things implemented but undocumented:

### The five most dangerous disagreements

(Ranked, with reasoning. This is the part I will act on first.)

### Honesty check

- How many findings have a file and line on **both** sides?
- How many are UNVERIFIED?
- Which document are you least confident about, and why?
