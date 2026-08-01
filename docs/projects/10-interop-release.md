# Project 10 — Full-Stack Interop + Release

**Window:** coder-10 · **Wave:** 4 · **Depends on:** Projects 1–9 all done
**Status:** PENDING — the integration window

## Mission

Make all nine projects work together as ONE protocol, then package and release
it. Run the acceptance sweep across all three surfaces at once (Macksie OS
node + Linux desktop app + Android emulator/phone), run the battle-tests
(offline, revocation mid-flight, no resurrection), and hand Maxwell a
launch-ready set of artifacts and a green gate checklist.

## Where to look

- Everything. This window owns coordination, not feature code. Read the brief
  log entry at the bottom of every `docs/projects/0*.md` — that is how the
  other nine windows report state.
- Specs to enforce: `docs/KIN_APP_V1.md` milestone, `docs/KIN_CONTINUITY_LEDGER_V1.md`
  drill, `docs/MASTER_PLAN_V1.md` (Definition of Done, non-negotiables).
- Artifacts you are expected to consume: P6 ISO/VM image, P5 deb/AppImage, P4
  APK, P9 live Directory + public sites, P2 demo script, P7 continuity demo.

## File ownership

**Yours:** `tests/interop/`, `scripts/release-*`, `docs/RELEASE.md`, final
packaging + governance polish. Coordinate but do not own: `core/`, `android/`,
`linux-app/`, `os/`, `directory/`, `web/`.
**Not yours:** feature code (report regressions to the owning window instead
of fixing silently — check `git log --oneline -- <path>` first).

## The five steps

1. **Interop lab.** Matrix: Macksie OS node + desktop node + Android emulator
   (+ real phone when available), all on one identity; Kin grants flow in
   every direction; Directory + mesh discovery works from every surface.
2. **Acceptance sweep.** The 7 Kin steps and the continuity drill executed
   across all three surfaces; honest-state UI verified on each (Android,
   Linux app, OS dashboard). All 197+ core tests + every project's acceptance
   suite green.
3. **Battlefield tests.** Airplane-mode phone; unplugged OS node; revocation
   during offline; reconnect convergence; deleted resource does not resurrect;
   healthy peers end on identical Merkle roots.
4. **Release packaging.** ISO + APK + deb + AppImage signed and versioned;
   changelog; charter amendment + governance finalized; UX polish on all
   surfaces; Ward count reconciled across every site (`wards-data.js` is
   canonical).
5. **Launch gate.** P3 security audit sign-off, CI green, secrets checklist,
   backup/restore drill passed, public announcement draft. Hand to Maxwell
   for the public launch.

## Acceptance

One identity, three surfaces, identical behavior. Every artifact builds
reproducibly from `main`. The launch-gate checklist is all green. The release
is in Maxwell's hands.

## Hand to the swarm

This is the last window. Your brief log should become `docs/RELEASE.md` and
the record of what shipped.
