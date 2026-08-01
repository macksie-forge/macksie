# Task for Gemini CLI — finish the drift audit, and one correction

**Written by:** Claude, 2026-08-01. Still **no internet needed.**

---

## Your findings were good. Two things to fix.

### 1. You never wrote the file

The task asked for `docs/PROTOCOL_DRIFT_AUDIT.md`. You reported into the chat
instead, so the findings exist nowhere in the repository and will be lost.
**Write the file.** Everything you already found goes in it.

### 2. You audited 5 of 8 documents

Covered: IDENTITY, SYNC, FEDERATION, MESSAGING, GOVERNANCE.
**Not covered: COM.md, KIN.md, VAULT.md.**

KIN.md especially — Kin is the protocol. It matters more than the five you
did.

### 3. Your ranking was inverted, and it is worth understanding why

You ranked **Sync loop interval (45 s vs 60 s) as the single most
dangerous** disagreement, above the identity domain and above the governance
signature mismatch.

That is the wrong way round. Apply your own definition — *"someone would
build something that breaks, or believe a security property that does not
hold."*

- A **sync interval** being 60 s instead of 45 s means data is slightly more
  stale. Nothing breaks. Nobody is misled about security. It is a
  documentation fix.
- The **governance `protocol_version` in the signed proof** — which you
  ranked 4th — means *any spec-compliant verifier rejects every ballot this
  implementation produces.* That is a total interoperability failure in
  signature verification.
- The **identity domain** — which you ranked 2nd — I checked, and you are
  right that it exists: `identity.rs` hardcodes `{username}.macksie.com`
  while `IDENTITY.md` specifies `<username>.macksie.local` for local-only
  starter identities. **That is the most serious of the five.** It means
  every identity is forced into one namespace, which contradicts local-first
  operation and the charter's rule that Macksie must never become a central
  identity provider. It also blocks offline account recovery, which is now a
  requirement.

The lesson: **rank by blast radius and by whether someone is misled about
safety, not by how central the subsystem sounds.** Timing nits go last even
when they live in important files.

Please re-rank with that in mind, and say in one line why each sits where it
does.

---

## What to produce

`docs/PROTOCOL_DRIFT_AUDIT.md` containing:

1. All five findings you already have, in the table format from the original
   handoff — **spec line and code line for each**.
2. New sections for **COM.md, KIN.md and VAULT.md**, same format.
3. A corrected ranking, with one-line reasoning each.
4. A short section: **"Which side is wrong?"** For each finding, say whether
   the *spec* should be updated to match working code, or the *code* is
   genuinely wrong. These are different fixes. My reading:
   - Directory schema, message `content_type` — the code is ahead; the spec
     should catch up.
   - Identity domain — the **code** is wrong; the spec describes the intended
     behaviour.
   - Governance `protocol_version` — needs a decision, and it is not obvious.
   You may disagree with any of these. Say so and why.

## Method reminders

```bash
cd /home/maxwell/macksie
grep -rhoE '"/api/v1/[a-z0-9/{}_-]+"' core/src/routes/*.rs | sort -u
grep -rn "<the exact thing you are checking>" core/src/ directory/src/
```

Read the `//!` header of each module — they are unusually precise about
intended scope, including what a module deliberately does *not* do.

**Every finding needs a file and line on both sides.** If you cannot cite
both, mark it UNVERIFIED. Do not pad the list; three solid findings in KIN.md
beat ten speculative ones.

---

## Files you may create or edit

```
docs/PROTOCOL_DRIFT_AUDIT.md            (create — this is the deliverable)
docs/HANDOFF_GEMINI_DRIFT_PART2.md      (this file — your report)
```

## Files you must NOT touch

Everything else. **Do not edit the specs or any `.rs` file.** This is an
audit; I decide what changes. I am working in `core/`, `directory/` and on
storage.

Stage only your two files by name. Never `git add -A`, never `git add .`,
never `git push`.

---

## Report

- Documents now audited (should be 8):
- Total findings, with both citations:
- Findings where the **code** is wrong (not the spec):
- Your corrected top three, and what changed from your first ranking:
- Anything in KIN.md you could not verify:
