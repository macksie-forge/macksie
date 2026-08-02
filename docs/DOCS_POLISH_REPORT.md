# Docs Polish Audit Report

**Date:** 2026-08-01
**Auditor:** Qwen
**Scope:** README.md, MACKSIE_CONTEXT.md, KIN_ARCHITECTURE.md, MACKSIE_CHARTER.md

## README.md — GAPS (5 issues)

**Line ~30** — "over 300 unit tests" is stale.
- Fix: change to "**318** unit tests" (current `cargo test --release` count).

**Line ~62** — "Macksie runs as a lightweight Rust binary" is imprecise.
- Per project rule: "Macksie is a desktop application that functions as
  an OS, not an actual OS."
- Fix: "Macksie is a desktop application built on a lightweight Rust
  Core binary. It functions as an OS — fullscreen, frameless — but is
  not yet an actual operating system (the `os/` project is separate)."

**Line ~62-70 Architecture section** — missing the identity-neutral architecture.
- Add a sentence: "Core is identity-neutral: Maxwell's identity lives
  on a regular node (VM on megadesk), not inside Core. Any identity can
  run Core; Core just enforces Kin and routes messages."

**Line ~62-70 Architecture section** — missing Dame separation.
- Add: "Dame is a separate AI product that lives in `~/dame/`, not a
  Ward, not part of Macksie Core."

**Line ~82** — Documentation section does not mention the protocol specs.
- Add a link to `protocol/README.md` or `docs/SPEC_UPDATE_SUMMARY.md`
  so readers know where the 8 reconciled specs live.

**Ward status column** — "IN DEVELOPMENT" covers everything from "has
real backend" (Manor, Plaza, Court, Vault) to "exists as scaffolding"
(Ivy, Treasury, Patronage, Faire). Consider splitting:
- LIVE (real backend, usable)
- IN DEVELOPMENT (scaffolding, some backend)
- COMING SOON (placeholder only)
Already mostly done — just tighten the labels.

## MACKSIE_CONTEXT.md — GAPS (1 critical, 1 minor)

**Line 54 — CRITICAL:**
> Macksie is a retro MySpace-inspired social operating system combining...

This contradicts the "not an OS" rule. Fix:
> Macksie is a retro MySpace-inspired **desktop application** that
> functions as a social operating system — combining communication,
> profiles, files, photos, music, short video, publishing, payments,
> applications, backups, AI, and devices into one coherent, user-owned
> system. Becoming an actual operating system (the `os/` project) is
> the long-term goal, not the current state.

**Line 375+ (Dame section) — GOOD:** Dame separation is correctly
described as outside Kin, Ward system, protocol governance. No changes.

**Missing: identity-neutral architecture.** Add a new section after
"First real network" (~line 100) describing:
- Core will become a neutral protocol engine.
- Maxwell's identity (keys, profile, data) moves to a VM on megadesk
  running a regular Macksie node.
- Reference `docs/HANDOFF_GEMINI_PROTOCOL.md` for the architectural plan.

## KIN_ARCHITECTURE.md — GAPS (1 minor)

**Line 167-170** — capability list shows only 4 examples:
```
com.message.send / conversation
pic.album.read / album
files.resource.read / object
backup.fragment.store / opaque lease
```
The code's registry has 9 capabilities (kin.rs:28-38). Either list
all 9 or mark the list as "examples, not exhaustive."
- Fix: add the missing 5 (`com.message.receive`, `presence.read`,
  `pic.album.contribute`, `backup.restore.assist`,
  `recovery.guardian.participate`) or append "…and 5 others; see
  `core/src/kin.rs` for the complete registry."

**Hard-constraints list (lines 278-287) — GOOD:** All the "Kin never
becomes" rules match AGENTS.md. No changes.

**Grant/revocation descriptions — GOOD:** Matches code behavior
(signature verification, device scope, validity interval,
revocation-first healing). No changes.

## MACKSIE_CHARTER.md — PASS

- All 14 Articles present (I through XIV) plus Preamble and Genesis
  Ratification Rule.
- Founding principles all named: sovereignty, ownership, speech,
  privacy, code liberation, small crowns, courts, troll mode, exit,
  federation, honest resilience, no empire, protection of vulnerable,
  voluntary commons, amendment ledger.
- Treated as immutable genesis with append-only amendments.

No changes recommended. This document is load-bearing and should be
touched only for ratified amendments.

## Proposed change priority

| Priority | File                  | Fix                                                   |
|----------|-----------------------|-------------------------------------------------------|
| HIGH     | MACKSIE_CONTEXT.md:54 | "operating system" → "desktop application"           |
| HIGH     | README.md:30          | test count 300 → 318                                  |
| MED      | README.md:62          | "lightweight Rust binary" → desktop-application framing |
| MED      | README.md:62-70       | add identity-neutral architecture sentence            |
| MED      | README.md:62-70       | add Dame separation note                              |
| MED      | KIN_ARCHITECTURE.md:167 | list all 9 capabilities or mark list as examples    |
| LOW      | README.md:82          | add link to protocol spec summary                     |
| LOW      | MACKSIE_CONTEXT.md    | new section on identity-neutral architecture          |
| LOW      | README.md wards       | tighten LIVE vs IN DEVELOPMENT vs COMING SOON         |
