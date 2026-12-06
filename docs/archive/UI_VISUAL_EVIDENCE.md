# Macksie UI visual evidence

Status: local pre-release evidence  
Date: 2026-08-01

This record is not a deployment or a claim that every surface is visually
complete. The six non-sensitive final concept boards under
`/mnt/STORAGE/Macksie/Concepts/` are the comparison authority. The excluded
driver-license photograph was not accessed.

## Linux Modules — offline state

The current static Linux/Tauri surface was rendered directly with headless
Chrome at the two dimensions required by the visual contract:

| Viewport | Local evidence | SHA-256 |
| --- | --- | --- |
| 1440 × 1000 | `/tmp/macksie-linux-modules-current.png` | `5367a5707458282ee257c3c883abd096dd2a256a7775c4df49449120df98873c` |
| 390 × 844 | `/tmp/macksie-linux-modules-phone.png` | `a86446aafedcbd543ece0412a49d0e16d7d58fed2e15ad9d1d5a7c9c05e13a45` |

Compared with the final All Modules board, the render proves:

- near-black canvas, warm-gold hairline borders, serif Ward names, condensed
  metadata, square panels, and restrained glow;
- exact canonical 18-Ward order and metadata;
- dense five-column desktop workspace with a persistent Ward rail;
- intentional single-column phone reflow with the permanent five-destination
  bottom dock;
- functional Ward search present in the same geometry on both viewports;
- honest offline banner and `UNKNOWN` evidence labels instead of fictional
  concept status, people, balances, media, or activity.

The screenshots are local build evidence under `/tmp`, not release assets and
not source-controlled personal media. A release run must reproduce them from a
reviewed source revision and retain its own artifacts.

## Still required

- Linux working-Core screenshots for Manor, Kin, Portrait, Vault, and Com,
  including empty, pending, delivered, revoked, and error states.
- Current Android 390 × 844 screenshots after Gradle assembly and emulator or
  phone instrumentation.
- Macksie OS screenshots from the rebuilt image.
- Pointer, keyboard, touch, and accessibility acceptance evidence.
- Cross-surface proof that the same Kin event produces the same authorization
  and honest-state wording.

## React frontend — Manor, offline state (2026-08-01)

Rendered from `frontend/dist` with headless Chrome at the two viewports the
visual contract requires, with no Core running — so every panel shows its
honest offline state rather than live data.

| Viewport | Local evidence | SHA-256 |
| --- | --- | --- |
| 1440 × 1000 | `/tmp/mx-desktop.png` | `03eb58892a25cffeaa567eb110aeff4f91c458e42c8f6edae829ac0df4b4f96d` |
| 390 × 844 | `/tmp/mx-phone.png` | `ba7ba5c5a481fd80e0ea297fa6bcd3ce11190d66af17f7861e69a7a9154f7730` |

Confirmed against the six concept boards in `/mnt/STORAGE/Macksie/Concepts/`:

- near-black canvas, gold hairline borders, serif Ward names, monospace
  status labels, square panels;
- persistent 18-Ward rail on desktop in canonical order, each Ward showing
  its status label beneath its name;
- phone reflows to a single column with the permanent five-destination dock
  (Home / Modules / Macksie mark / Messages / Profile), mark centered;
- offline banner present and not dismissible;
- **no fabricated data.** Where the boards show invented people, balances and
  media, the running app shows "Core activity unavailable", "Core state
  unknown", "Continuity unknown", "Vault unavailable", "Trusted devices
  unknown". The concept art is art direction, not content, and none of it
  shipped as live state.

Known divergence, needs a decision: the rail renders the fourth state as
`FORETOLD` (per `frontend/src/data/wards.js` and
`docs/UI_REDESIGN_TEN_STEPS.md`) while canonical
`web/maxwell-profile/site/assets/wards-data.js` labels the same four Wards
`COMING SOON`. The status buckets agree — 2 live, 12 in development, 4 not
started — only the displayed word differs. Canonical data is meant to win, so
one of the two labels should change. Affects Ivy, Treasury, Patronage, Faire.

Screenshots are local build evidence under `/tmp`, not release assets, and
are not source-controlled.
