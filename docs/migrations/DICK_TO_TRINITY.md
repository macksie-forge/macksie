# Dick → Trinity Identity Migration

**Date:** 2026-08-02
**Reason:** Trinity replaces Dick as the third founder-network identity in all active Macksie examples, tests, documentation, and deployment templates.

Trinity is an ordinary adult person and ordinary profile. Trinity is not an AI model, assistant, worker process, machine identity, coding agent, or privileged administrator.

---

## Active References Changed

### Source Code (Commit 1)

| File | Change |
|------|--------|
| `core/src/outbox.rs` | Test fixture: `dick.macksie.com` → `trinity.macksie.com` |
| `core/src/value.rs` | Test fixture: collaborator identity `dick.macksie.com` → `trinity.macksie.com` |

### Documentation (Commit 1)

| File | Change |
|------|--------|
| `docs/DEVELOPER.md` | VM name: `macksie-dick-test` → `macksie-trinity-test` |
| `docs/IMPLEMENTATION_STATUS.md` | VM names and Cloudflare DNS references |
| `docs/architecture/IDENTITY_NEUTRAL_DESIGN.md` | Node topology references (2 occurrences) |
| `docs/product/MACKSIE_CONTEXT.md` | Architecture description |
| `docs/projects/09-directory-federation.md` | Node names and test topology (3 occurrences) |

### Scripts and Web (Commit 1)

| File | Change |
|------|--------|
| `scripts/federation-nodes.sh` | VM name, domain, and display name (3 occurrences) |
| `web/macksie-com/index.html` | Node diagram: domain and description |

### Planning Documents (Commit 2)

| File | Change |
|------|--------|
| `docs/V1_DECISION_RECORD.md` | 5 references: topology table, acceptance criteria, security constraints |
| `docs/V1_FINISH_LINE_ENGINEERING_PLAN.md` | 12 references: topology, milestones, performance budget, risk table, checklist, final vision |
| `macksie-games/kingdom/docs/KILLER_DEMO_WORLD.md` | 1 reference: Chronicle-sourced game result |

### New Documentation (Commit 2)

| File | Purpose |
|------|---------|
| `docs/founder-network/HOST_AUDIT.md` | Host audit uses existing VM name `macksie-dick-test` accurately (not renamed) |
| `docs/migrations/DICK_TO_TRINITY.md` | This migration document |

---

## Historical References Intentionally Preserved

These files retain their original language because they are clearly archived historical documents, not current instructions.

### `docs/archive/` (57 references across 20+ files)

All files under `docs/archive/` are historical records: handoff letters between AI models, old roadmaps, superseded designs, completed task briefs, and archived reports. These preserve the project's development history.

Key archived files:
- `docs/archive/HANDOFF_FROM_QWEN_TO_CLAUDE.md`
- `docs/archive/HANDOFF_TO_CLAUDE.md`
- `docs/archive/HANDOFF_TEN_STEPS_PLAN_TO_CLAUDE.md`
- `docs/archive/MASTER_PLAN_V1.md`
- `docs/archive/old-roadmaps/MASTER_PLAN_V2.md`
- `docs/archive/old-roadmaps/H05_STAGES_B_THROUGH_G.md`
- `docs/archive/old-roadmaps/H06_ENCRYPTED_VAULT_IMPLEMENTATION.md`
- `docs/archive/old-designs/KIOSK_NODE_V1.md`
- `docs/archive/old-designs/GUARDIAN_CEREMONY_DESIGN.md`
- `docs/archive/reports/DICK_LAPTOP_BUDGET.md`
- `docs/archive/reports/DICK_LAPTOP_BASELINE.md`
- `docs/archive/tasks/ENGINEERING_BRIEFING_FOR_CHATGPT.md`
- `docs/archive/tasks/TASK_CLAUDE_MACKSIE_COM_REBUILD.md`
- `docs/archive/letters/LETTER_TO_CLAUDE_FROM_QWEN_MACKSIE_DOT_COM.md`

### `web/_archive/macksie-home/` (5 references)

Archived version of the macksie.com homepage. Preserved as historical artifact.

### `docs/story/THE_MACKSIE_STORY.md` (1 reference)

Literary narrative describing the project's history. The phrase "a man called Dick" is part of the story's voice and is preserved as written.

### `dame/` (6 references across 3 files)

Legacy Dame project code (`mission.py`, `replicator.py`, `plan.py`). Dame is a separate project, out of v1.0 scope. These files are not active Macksie protocol code.

---

## Existing VM Name

The libvirt VM `macksie-dick-test` (with disk `dick-node.qcow2`) still exists on megadesk with its original name. The HOST_AUDIT.md references this VM by its actual name. Trinity's node will run as a bare-metal systemd user service on the laptop — the old test VM is a historical artifact, not a predecessor to be replaced.

---

## Git History

Git history is not rewritten. Previous commits retain their original language. This migration applies only to the current working tree going forward.
