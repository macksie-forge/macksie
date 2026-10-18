# Coder Window Briefs — Macksie Protocol Launch

Each numbered brief is a self-contained project for **one coder window** (one
long-lived AI agent session). Any AI model — Codex, Claude, Qwen, Kwen, Dame's
relay, a fresh opencode session — can pick up a brief cold and execute it.

## How to use this

1. Read `docs/MACKSIE_CONTEXT.md` first, then `docs/MACKSIE_PROTOCOL_V1.md`,
   then this project's brief.
2. Read the master plan `docs/MASTER_PLAN_V1.md` for the wave ordering and the
   cross-window coordination rules.
3. Work only inside the paths your brief marks as yours.
4. Keep commits small, matching repo history style. Tests green via CI before
   you call a step done.
5. When you finish, update your brief's **Status** line and leave a short log
   entry at the bottom so the next window and Project 10 know the state.

## The ten windows

| # | Brief | Window | Wave | Goal |
|---|-------|--------|------|------|
| 1 | [01-core-foundation.md](01-core-foundation.md) | coder-1 | 1 | Recovery, CI, shared plumbing, route split |
| 2 | [02-kin-works.md](02-kin-works.md) | coder-2 | 1 | The 7-step "Kin Works" proof |
| 3 | [03-core-security.md](03-core-security.md) | coder-3 | 2 | Auth, TLS, filesystem + service hardening |
| 4 | [04-android-app.md](04-android-app.md) | coder-4 | 1 | Android Macksie Home and Node |
| 5 | [05-linux-desktop.md](05-linux-desktop.md) | coder-5 | 1 | Tauri Linux desktop app |
| 6 | [06-macksie-os.md](06-macksie-os.md) | coder-6 | 1 | Macksie OS (Linux ISO) |
| 7 | [07-continuity-ledger.md](07-continuity-ledger.md) | coder-7 | 3 | Continuity ledger + recovery plane |
| 8 | [08-beacon-mesh.md](08-beacon-mesh.md) | coder-8 | 2 | Beacon discovery + mesh |
| 9 | [09-directory-federation.md](09-directory-federation.md) | coder-9 | 1 | Directory, federation, public infra |
| 10 | [10-interop-release.md](10-interop-release.md) | coder-10 | 4 | Make all nine steps work together |

Waves 1 and 2 run in parallel. Project 7 depends on 2 and 3. **Project 10 is
the integration window**: every other window hands its finished state to 10,
and 10 proves the whole protocol across Android + Linux desktop + Macksie OS
at once, then packages the release.
