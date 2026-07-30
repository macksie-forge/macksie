# Dame

Dame is Macksie's scalable, local-first AI coordinator. Dame is one assistant
whose underlying intelligence can change without changing her identity,
permissions, or relationship with Maxwell.

Dame evaluates Macksie work against its founding constraint: build one
lightweight app that can serve as the backbone of a person's own internet.
Optional modules, powerful computers, and online AI can extend that backbone,
but must not make it cloud-owned or turn the essential node into a monolith.

## Command dashboard

Run `dame` to open the Lord's private command dashboard on
`http://127.0.0.1:7373`. It shows live workstation CPU, memory, GPU and
Ollama state; Macksie server resources; Directory and identity-node health;
repository state; and the installed provider council. Maxwell can address
Dame, Claude, Codex, or Kiro from one audience chamber. Online and
tool-capable shifts are labeled before the request is sent.

The dashboard binds only to loopback and uses an unguessable per-process token
for mutating requests. Safe mode remains a hard local-only boundary. Run
`dame chat` for the original terminal conversation.

## Modes

- `whisper`: smallest, fastest local model
- `local`: balanced local model
- `deep`: strongest configured local model
- `cloud`: an explicitly unlocked online provider
- `roundtable`: independent local and online answers

Intelligence, safety, and authority are separate:

- `regular` safety prefers local models, delegates suitable implementation to
  Codex and verifiable operations to Claude, and uses `assist` autonomy by
  default so Dame asks before invoking them.
- `safe` safety guarantees local-only routing, even if a request explicitly
  names an online provider.
- `advise`, `assist`, and `work` describe how much Dame may act. Changing
  intelligence never grants more authority.

There is no separate cloud switch to remember. Existing pre-0.5 settings
migrate to `regular + assist`.

## Truth and evidence

`dame truth` records a fresh, read-only repository snapshot: time, branch,
commit, present components, and uncommitted paths. When a local request asks
what is currently installed, working, tested, or present, Dame injects that
snapshot into the model prompt and marks the answer as repository-grounded.
Repository evidence does not prove that a deployed service is healthy;
`dame kingdom` performs that separate check.

Personality never upgrades a guess into a fact. Dame may joke in greetings,
empty states, and harmless errors, but security, payments, child safety,
possible data loss, and SOS communication remain direct and plain.

Round Table mode gets independent local and cloud answers, then asks a local
judge to identify agreement, disagreement, one decision, and one next action.

## Self maintenance

- `dame self status` shows the active installation, configured brains, and
  available specialists.
- `dame self check` compiles Dame, runs her tests, and verifies configured
  local models and provider CLIs.
- `dame self improve "goal"` records a verified preflight, prepares a
  Dame-only Codex job, applies autonomy/cloud gates, saves the real result, and
  reruns the checks. It never silently commits or deploys.

## Shift handoffs

For an urgent, direct interactive shift, use `dame summon codex`,
`dame summon claude`, or `dame summon kiro`. Dame yields the terminal to
that provider immediately. Exit the provider normally to return to the same
`Dame >` prompt. The explicit summons is the authorization, so Dame does not
add a second autonomy prompt; `safe` mode remains a hard local-only boundary.

Copy a handoff from Codex or Claude and run `dame take over`. Dame stores the
original before doing anything. With cloud locked, she stops safely. With
cloud authorized, Codex takes the implementation shift and Claude performs a
separate read-only review. `assist` mode asks before each provider; `work`
mode proceeds automatically.

Use `dame take over paste` to paste until `END`, or
`dame take over path/to/handoff.md` to import a file.

## Providers

Dame doesn't just pick a brain, she can actually call it:

Run `dame providers` to see each member of the Provider Guild, including its
capabilities and whether request data stays local or leaves the device.

`dame scout models` prepares a privacy-scoped, read-only research Quest and,
in regular mode, asks before letting Claude investigate current free-tier
online services and downloadable models. Reports are dated and saved with
Dame's other handoffs. Scouting never installs a model, creates an account, or
changes provider settings.

- `ollama`: always local, always available.
- `claude`: text-only requests use the Messages API directly. Requests
  Dame classifies as `ops` (server/deploy/verify/health-style questions —
  things Ollama has no tool access to actually check) use the real
  `claude -p` CLI instead, which can run commands and verify things, not
  just discuss them.
- `codex`: Dame prepares a signed job envelope (the request plus Macksie's
  project context) at `~/.local/share/dame/handoffs/codex-next.md`, then
  actually runs `codex exec` on it — she doesn't just leave a note for a
  human to relay anymore.
- `kiro`: an explicitly requested architecture, coordination, and implementation
  specialist. Ordinary consultations do not automatically trust tools. For
  code, operations, Android, or research work, Dame can grant Kiro its real CLI
  tools after the same `advise`/`assist`/`work` authority gate used for other
  online specialists. Dame always selects the repository-local `macksie` Kiro
  agent, which loads the managed context, Charter, OS doctrine, and concise
  `.kiro/steering/macksie-memory.md` at the start of every shift. Raw Dame
  conversation history remains local and is not used as online-agent memory.
  `dame summon kiro` is the direct interactive path.

`dame summon <anything>` is the general escape hatch for installed CLI
interfaces. Known online agents are still blocked by safe mode; regular mode
lets Maxwell use them without requiring Dame itself to be rewritten each time.

Whether Dame actually invokes Codex or the Claude CLI (as opposed to just
preparing the job and telling you) is gated by `dame autonomy`:

- `advise`: never acts, just prepares the envelope and tells you to run it.
- `assist`: asks `[y/N]` before invoking.
- `work`: invokes automatically.

This applies independently of which intelligence is selected. Safe mode is a
hard local-only boundary on top of Dame's autonomy setting.

Every provider handoff and its actual result are saved under
`~/.local/share/dame/handoffs/`, and Dame's `local`/`deep` responses (not
`whisper`, to keep it fast) are grounded with a condensed Macksie project
summary (`dame/vision.py`) so she — and anything she hands work to — knows
what's actually built versus still planned.

## Kingdom health

`dame kingdom` checks the deployed Directory, registration freshness, and
actual Core reachability for Maxwell and Scarlett. By default it performs the
checks through the `macksie-server` SSH host so loopback and LAN-only services
can be inspected safely from the Forge desktop.

Override the defaults with:

- `DAME_KINGDOM_SSH`
- `DAME_DIRECTORY_URL`
- `DAME_KINGDOM_IDENTITIES` (comma-separated)
