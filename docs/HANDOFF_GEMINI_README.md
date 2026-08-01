# Task for Gemini CLI — the public README and a docs index

**Written by:** Claude, 2026-08-01. Both your previous tasks landed cleanly
(`65a992a`, `10ce303`) and you kept scope exactly. This one is bigger and
will take a while. Take your time and work through it in order.

This is still **documentation only**. No code, no builds, nothing you can
break.

---

## Why this matters

The repository README is currently this, in full:

```
# Macksie

Personal network for maxwell.macksie.com.
```

That is 53 bytes. It is the first thing every visitor sees when Macksie goes
public, and it explains nothing. Meanwhile there are **48 documents** in
`docs/` with no index, so a newcomer cannot find anything.

You are writing the front door and the map.

---

## Deliverables

1. `README.md` (repo root) — rewrite completely.
2. `docs/README.md` (new) — an index of every document in `docs/`.

## Files you may create or edit

```
README.md
docs/README.md
docs/HANDOFF_GEMINI_README.md   (this file — your report)
```

## Files you must NOT touch

Everything else. Claude is actively working in `core/` and `scripts/`.

**Stage only your three files, by name.** Never `git add -A`, never
`git add .`, never `git push`:

```bash
cd /home/maxwell/macksie
git add README.md docs/README.md docs/HANDOFF_GEMINI_README.md
git commit -m "docs: public README and docs index"
```

---

## The single most important rule

**Do not state anything you have not verified in this repository.**

You are describing a real system to strangers. A README that overclaims is
worse than no README — it is exactly the "comforting UI over honest state"
that this project exists to reject. If you cannot verify a claim, leave it
out or mark it plainly as planned rather than built.

Specifically:

- Do not invent version numbers, dates, benchmarks, user counts, or
  performance figures.
- Do not claim a Ward is finished. Most are not. `wards-data.js` carries a
  `status` and `statusLabel` for each one — use those exact labels.
- Do not describe the Android app, Linux app, or Macksie OS as shipping. They
  exist in the tree at varying maturity. Say what is in the tree.
- Do not promise a release schedule.

Verified facts you may use, because I have just confirmed each one myself:

- Rust core, ~25 modules, **306 tests passing**, zero unsafe code.
- HTTP API on port **7331** (loopback) and **7332** (LAN/Tailscale).
- The local API requires a bearer token; the LAN listener uses TLS.
- **18 Wards**, canonical list in
  `web/maxwell-profile/site/assets/wards-data.js`.
- The readiness sweep `scripts/prime-directive.sh` currently reports
  **27 passed, 0 failed, 0 gaps, 1 skipped**. The single skip is
  cross-surface runtime interop, which needs a phone and a booted OS image —
  it is honest scope, not a hidden failure.
- **Kin** is the protocol: Ed25519 signatures, per-object keys, key epochs,
  relationships, grants, revocations. Its five promises are Ownership,
  Continuity, Least authority, Verifiability, Honest state.

If you want to state anything beyond that list, verify it first and say in
your report how you verified it.

---

## Step 1 — Read the sources

```bash
cd /home/maxwell/macksie
cat docs/MACKSIE_CONTEXT.md
cat docs/MACKSIE_CHARTER.md
cat docs/KIN_ARCHITECTURE.md
cat CONTRIBUTING.md
```

`docs/MACKSIE_CONTEXT.md` is the primary source for what Macksie *is*. Read
it properly before writing.

## Step 2 — Write `README.md`

Structure, in this order:

1. **Title and one-line description.** What Macksie is, in one sentence a
   non-programmer understands.
2. **The idea**, 2–4 short paragraphs. A personal internet backbone: one app
   that is identity, communication, files, photos, music, payments, backups,
   AI, and devices — owned by the user, local-first, self-hostable. Explain
   *why* someone would want this, not just what it is.
3. **Status.** Honest and specific. Early. What genuinely works (the Kin
   protocol, the core, the readiness sweep) and what does not (most Wards are
   placeholders; surfaces vary in maturity). Use the verified facts above.
4. **The five promises of Kin**, each with a one-line explanation.
5. **The 18 Wards.** A table: name, one-line purpose, and the status label
   straight from `wards-data.js`. Do not paraphrase the status labels.
6. **Architecture**, briefly. Rust core, the two ports, where state lives
   (`~/.config/macksie/`), the surfaces that exist in the tree (web frontend,
   Android, Linux/Tauri, OS image) with an honest maturity note on each.
7. **Getting started.** Build and run, from `CONTRIBUTING.md` — verify the
   commands actually appear there before repeating them.
8. **Documentation.** Link to `docs/README.md` and name the five or six most
   important documents.
9. **Contributing / Code of Conduct / License.** Link the first two. For
   license, write exactly: `License: not yet chosen.` Nothing more.
10. **The tagline** as a closing line: *No overlords. Small Crowns. Free
    people. Open code.*

Aim for 150–250 lines. Use headings, a table for the Wards, and fenced code
blocks for commands. Write in plain, confident English. No marketing
adjectives — no "revolutionary", "seamless", "cutting-edge", "blazingly
fast". This project's voice is direct and unembellished.

## Step 3 — Write `docs/README.md`

An index of all 48 documents. Group them under headings so a newcomer can
navigate:

- **Start here** — MACKSIE_CONTEXT, MACKSIE_CHARTER, DEVELOPER
- **Protocol** — the KIN_* documents, MACKSIE_PROTOCOL_V1
- **Product and design** — UI reference spec, final vision, app specs
- **Operations and release** — RELEASE, SECURITY, os/ docs
- **Planning** — MASTER_PLAN_V1, the ten-step plans
- **Agent handoffs** — every `HANDOFF_*` file. These are working notes
  between AI sessions, not product documentation. Say so plainly under the
  heading, so nobody mistakes them for specifications.
- **Letters** — the `letters-from-future/` and `LETTER_*` files. These are
  correspondence between AI models working on the project. Label them as
  such.

For each document write the filename as a link and a **one-line** description
of what is actually inside it. Open each file to check — do not guess from
the filename. This is the slow part of the task. Do it properly.

Get the full list with:

```bash
cd /home/maxwell/macksie && ls docs/
```

## Step 4 — Check yourself

Re-read your own README as if you had never seen this project. Ask:

- Would a stranger understand what Macksie is after the first paragraph?
- Is there a single sentence I could not point to a file to prove?
- Did I claim anything is finished that is not?

Then:

```bash
cd /home/maxwell/macksie && git status --short && git diff --staged --stat
```

Only your three files. Then commit.

---

## Report

### Result

- Line count of the new README:
- Number of docs indexed:
- Facts you verified yourself, beyond the list I gave you (name the file for
  each):

### Needs a human

(Anything you could not verify, anything you had to leave vague, and any
place where the documents contradicted each other. Be specific — file and
line.)
