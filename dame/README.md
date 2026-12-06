# DAME

Maxwell's coding agent. Type `dame` in any terminal to launch her — she
operates on whatever directory you're standing in, same as any other CLI
coding agent.

Rebuilt from scratch 2026-07-31 (the prior 20-file implementation with its
own router/council/dashboard/ledger is gone — see git history if any of it
is worth resurrecting piecemeal).

## What she is

A thin, honest orchestrator over three model backends, tried in order
until one actually answers:

1. **Claude** — shells out to `claude -p --output-format stream-json`.
   Full agentic coding (real file edits, real bash) because Claude Code's
   own tool-use harness does the work; DAME just streams the progress
   events into her spinner and hands back the final answer.
2. **Codex** — same idea via `codex exec --json -s workspace-write -o <file>`.
3. **Local Ollama** (`qwen2.5-coder:14b` by default, override with
   `DAME_OLLAMA_MODEL`) — the only backend DAME implements tool-use for
   herself (`dame/tools.py`: read/write/edit file, list dir, run bash,
   system status), since Ollama has no harness of its own. This is what
   keeps DAME a real agent — not just a chat fallback — when there's no
   cloud access at all.

`dame/backends.py` picks whichever of these looks reachable (binary
present / service up) and tries them in that order; a real failure
(billing, rate limit, crash) falls through to the next one rather than
just dying. `/model claude|codex|ollama|auto` in the REPL pins one.

**Known gotcha, fixed here:** the `ANTHROPIC_API_KEY` in this environment
(`~/.bashrc.d/anthropic.sh`) has no credit balance — confirmed live
2026-07-31, headless `claude -p` calls fail with a billing error if that
env var is present, even though the `claude.ai` OAuth login works fine.
`ClaudeBackend` strips `ANTHROPIC_API_KEY` from the subprocess env for
exactly this reason. If that key ever gets refilled and preferred again,
this is the line to revisit.

## Dashboard / status

`dame /status` (or `dame --status` from the shell, or the `system_status`
tool the local backend can call on its own) runs real checks — disk
space, `~/macksie` git state, local backup archives, the server's own
backups/disk/container health over SSH, secrets hygiene, which Ollama
models are installed. Every check fails soft: if the server's
unreachable, it says so, it never fabricates a clean bill of health.
This is the seed of "DAME knows about my backups and whether my files
are safe" — see `dame/status.py`.

## Memory

Not fine-tuning — `dame/memory.py` keeps a running log of prompts/backend/
cwd at `~/.macksie/dame-memory.md`, and folds the tail of it into context
so DAME has continuity across separate `dame` launches without an extra
model call to summarize anything.

## Relationship to the Macksie protocol

DAME and the Macksie protocol are being developed as separate projects
that are meant to know about and eventually work with each other (per
Maxwell, 2026-07-31) — DAME is not part of the protocol implementation.
She just happens to live in this repo today. "DAME as the backend for
the Macksie protocol for advanced users" is a stated future direction,
not built — needs its own design pass before anything like that gets
implemented.

Maxwell's stated mission for her, same day: **DAME's job is to help
implement the Macksie protocol and help maintain the network** — she's
not a generic assistant that happens to live here, building and
tending Macksie is the actual point of her existing. Concretely today
that mostly means the coding-agent + status-dashboard capabilities
above; the fuller "maintain the network" scope (proactively watching
node/backup health across devices, not just reporting when asked) is
further out and isn't built yet.

## Layout

- `cli.py` — entry point (`python3 -m dame`), REPL, one-shot mode, slash commands
- `backends.py` — Claude/Codex/Ollama wrappers + fallback selection
- `tools.py` — file/bash/status tools for the local Ollama agent loop
- `status.py` — the real system-status checks
- `ui.py` — rich-based spinner, progress log, answer rendering
- `quips.py` — the funny rotating spinner lines
- `memory.py` — the lightweight persistent session log

## Not built yet

- No real learning/fine-tuning — "getting smarter" today just means
  trying multiple models and keeping a session log, not weight updates.
- Local Ollama tool-calling depends on the model supporting it well;
  `qwen2.5-coder:14b` does, smaller/other local models may not.
- Codex session resume (`codex exec resume --last`) is attempted but not
  exhaustively verified against every codex-cli version — falls back to
  a fresh session if resume fails.
