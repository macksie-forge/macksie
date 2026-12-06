# Documentation Drift Report

_Generated alongside `docs/GENERATED_INVENTORY.md` on 2026-08-01._

## Resolved (inventory script now working)

- ~~**AGENTS.md**: "62 HTTP routes"~~ — AGENTS.md does not currently
  name a route count; inventory now reports 69 registrations. No prose
  change needed.
- ~~**README.md**: "318 unit tests"~~ — updated to **329** in this
  commit.

## Open

_None detected at the time of this run._

## How to catch drift in the future

Run `scripts/generate-inventory.sh` and diff the output against the
previous committed version. Any row-level diff is a candidate prose
update.
