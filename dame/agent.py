"""Dame's real coding-agent tool loop.

Everything else in this package (council, work_protocol, delegate) has
Dame coordinate *other* agents to do the actual editing. This module gives
Dame her own hands: a bounded read/write/run loop, driven by a model of
her choosing, that can also treat "ask another AI for help" as just one
more tool — so she can pull in Claude/Codex/Groq/Gemini/Kiro for advice or
generated code, but Dame's own loop is what actually touches the
filesystem. One writer, several advisors.

Deliberately text-based rather than requiring a provider's native
function-calling API: every ask_* function in providers.py returns plain
text (that's the whole point of them being CLI wrappers), and the local
model this defaults to doesn't reliably speak a structured tool-call
format. A fixed, forgiving line-based action grammar works across every
backend the same way.
"""

from __future__ import annotations

import re
import subprocess
from dataclasses import dataclass
from pathlib import Path

from .config import Settings
from .ledger import record as record_outcome
from .providers import (
    ask_claude_cli,
    ask_codex_read_only,
    ask_gemini_llm,
    ask_groq,
    ask_kiro_cli,
    ask_local,
)
from .vision import context_block

MAX_STEPS = 12
MAX_OBSERVATION_CHARS = 4000
RUN_TIMEOUT_SECONDS = 60
DELEGATE_TIMEOUT_SECONDS = 60

DELEGATE_TARGETS = ("claude", "codex", "groq", "gemini", "kiro")

# Same posture as the .claude/settings.local.json deny list used earlier
# this session, plus a few generic ones — a real safety floor under the
# agent's own RUN action, independent of whatever shell permissions the
# host process happens to have.
_DENY_COMMAND_MARKERS = (
    "rm -rf",
    "git push --force",
    "git push -f",
    "git reset --hard",
    "git clean -f",
    "git branch -d",
    "sudo ",
    "mkfs",
    "dd if=",
    "> /dev/sd",
    ":(){ :",  # fork bomb
    "ssh macksie-server",
    "ssh maxwell@macksie.com",
)

# Files an agent must never read or write, matching the repo's own
# .gitignore secret-handling conventions.
_DENY_PATH_MARKERS = (
    ".env",
    ".pem",
    ".key",
    "id_rsa",
    "id_ed25519",
    ".sqlite",
    ".db",
    "hwparam.json",
)

ACTION_GRAMMAR = """\
Respond with exactly one action per turn, in this exact format (nothing before or after it):

ACTION: read
PATH: relative/path/to/file

ACTION: write
PATH: relative/path/to/file
CONTENT:
<full new file content>
ACTION_END

ACTION: list
PATH: relative/directory (use . for the repo root)

ACTION: run
COMMAND: a single shell command (runs from the repo root, bounded, timed out at 60s)

ACTION: delegate
AGENT: one of claude, codex, groq, gemini, kiro
TASK:
<what you want that agent's advice or generated code for>
ACTION_END

ACTION: done
SUMMARY:
<what you actually did, plain and honest — never claim a change happened if it didn't>
ACTION_END

Only claim something is done after you've actually seen it succeed (a `run` action's real
output, a `write` action's confirmation). Never invent file contents or command output.
"""


@dataclass(frozen=True)
class AgentAction:
    kind: str
    fields: dict[str, str]


_ACTION_RE = re.compile(r"ACTION:\s*(\w+)", re.IGNORECASE)
_FIELD_RE = re.compile(r"^([A-Z]+):\s*(.*)$")
_BLOCK_FIELDS = {"content", "task", "summary"}


def parse_action(text: str) -> AgentAction | None:
    """Parse one action out of a model's raw response. Lenient by design —
    the loop feeds a clear correction back and lets the model retry rather
    than crashing on a slightly malformed reply."""

    match = _ACTION_RE.search(text)
    if not match:
        return None
    kind = match.group(1).lower()

    lines = text[match.end():].splitlines()
    fields: dict[str, str] = {}
    index = 0
    while index < len(lines):
        line = lines[index]
        field_match = _FIELD_RE.match(line.strip())
        if not field_match:
            index += 1
            continue
        key, value = field_match.group(1).lower(), field_match.group(2)
        if key in _BLOCK_FIELDS:
            block_lines = []
            index += 1
            while index < len(lines) and lines[index].strip() != "ACTION_END":
                block_lines.append(lines[index])
                index += 1
            fields[key] = "\n".join(block_lines).strip()
        else:
            fields[key] = value.strip()
            index += 1
    return AgentAction(kind, fields)


def _resolve_safe_path(repo_root: Path, raw_path: str) -> Path:
    candidate = (repo_root / raw_path).resolve()
    try:
        candidate.relative_to(repo_root.resolve())
    except ValueError as error:
        raise ValueError(f"Path escapes the repository: {raw_path}") from error
    lowered = str(candidate).lower()
    if any(marker in lowered for marker in _DENY_PATH_MARKERS):
        raise ValueError(f"Refusing to touch a protected path: {raw_path}")
    return candidate


def _execute_read(repo_root: Path, fields: dict[str, str]) -> str:
    path = _resolve_safe_path(repo_root, fields.get("path", ""))
    if not path.exists():
        return f"No such file: {fields.get('path', '')}"
    if not path.is_file():
        return f"Not a file: {fields.get('path', '')}"
    try:
        text = path.read_text(encoding="utf-8", errors="replace")
    except OSError as error:
        return f"Could not read {fields.get('path', '')}: {error}"
    return text[:MAX_OBSERVATION_CHARS]


def _execute_write(repo_root: Path, fields: dict[str, str]) -> str:
    raw_path = fields.get("path", "")
    if not raw_path:
        return "write requires PATH"
    path = _resolve_safe_path(repo_root, raw_path)
    content = fields.get("content", "")
    path.parent.mkdir(parents=True, exist_ok=True)
    try:
        path.write_text(content, encoding="utf-8")
    except OSError as error:
        return f"Could not write {raw_path}: {error}"
    return f"Wrote {len(content)} bytes to {raw_path}."


def _execute_list(repo_root: Path, fields: dict[str, str]) -> str:
    path = _resolve_safe_path(repo_root, fields.get("path", "."))
    if not path.exists():
        return f"No such directory: {fields.get('path', '.')}"
    if not path.is_dir():
        return f"Not a directory: {fields.get('path', '.')}"
    entries = sorted(entry.name + ("/" if entry.is_dir() else "") for entry in path.iterdir())
    return "\n".join(entries)[:MAX_OBSERVATION_CHARS] or "(empty)"


def _execute_run(repo_root: Path, fields: dict[str, str]) -> str:
    command = fields.get("command", "")
    if not command.strip():
        return "run requires COMMAND"
    lowered = command.lower()
    if any(marker in lowered for marker in _DENY_COMMAND_MARKERS):
        return f"Refused: this command is blocked by Dame's safety floor: {command}"
    try:
        result = subprocess.run(
            command,
            shell=True,
            cwd=repo_root,
            text=True,
            capture_output=True,
            timeout=RUN_TIMEOUT_SECONDS,
        )
    except subprocess.TimeoutExpired:
        return f"Command timed out after {RUN_TIMEOUT_SECONDS}s: {command}"
    except OSError as error:
        return f"Could not run command: {error}"
    output = (result.stdout + result.stderr).strip() or "(no output)"
    return f"exit {result.returncode}\n{output[:MAX_OBSERVATION_CHARS]}"


def _execute_delegate(fields: dict[str, str]) -> str:
    agent = fields.get("agent", "").lower()
    task = fields.get("task", "")
    if agent not in DELEGATE_TARGETS:
        return f"Unknown delegate target '{agent}'. Choose one of: {', '.join(DELEGATE_TARGETS)}"
    if not task.strip():
        return "delegate requires TASK"

    envelope = (
        f"{context_block()}\n\nDame is delegating one sub-task from her own "
        f"agent loop and will apply any resulting code herself:\n{task}"
    )
    if agent == "claude":
        answer, model = ask_claude_cli(envelope, timeout=DELEGATE_TIMEOUT_SECONDS)
    elif agent == "codex":
        answer, model = ask_codex_read_only(envelope, timeout=DELEGATE_TIMEOUT_SECONDS)
    elif agent == "groq":
        answer, model = ask_groq(envelope, timeout=DELEGATE_TIMEOUT_SECONDS)
    elif agent == "gemini":
        answer, model = ask_gemini_llm(envelope, timeout=DELEGATE_TIMEOUT_SECONDS)
    else:
        answer, model = ask_kiro_cli(envelope, allow_tools=False, timeout=DELEGATE_TIMEOUT_SECONDS)

    failed = "request failed:" in answer.lower()
    record_outcome(agent, "error" if failed else "ok", answer if failed else "")
    return f"[{model}]\n{answer[:MAX_OBSERVATION_CHARS]}"


def execute_action(action: AgentAction, repo_root: Path) -> str:
    try:
        if action.kind == "read":
            return _execute_read(repo_root, action.fields)
        if action.kind == "write":
            return _execute_write(repo_root, action.fields)
        if action.kind == "list":
            return _execute_list(repo_root, action.fields)
        if action.kind == "run":
            return _execute_run(repo_root, action.fields)
        if action.kind == "delegate":
            return _execute_delegate(action.fields)
    except ValueError as error:
        return str(error)
    return f"Unknown action '{action.kind}'."


def build_prompt(goal: str, transcript: list[tuple[str, str]]) -> str:
    history = "\n\n".join(f"[{role}]\n{text}" for role, text in transcript[-10:])
    return (
        f"{context_block()}\n\n{ACTION_GRAMMAR}\n\n"
        f"GOAL: {goal}\n\n"
        f"TRANSCRIPT SO FAR:\n{history or '(nothing yet — this is your first turn)'}\n\n"
        "What is your next single action?"
    )


def run_agent(
    goal: str,
    settings: Settings,
    *,
    repo_root: Path,
    max_steps: int = MAX_STEPS,
    driver=None,
) -> str:
    """Run Dame's own tool loop toward `goal`. `driver` is a
    `(prompt) -> str` callable, injectable for tests; defaults to the
    local model at the configured intelligence level — no online quota
    spent on Dame's own reasoning, only on any `delegate` actions she
    chooses to take."""

    if settings.safety == "safe":
        raise PermissionError(
            "The Vigil holds thee within these walls — speak `dame regular` "
            "before Dame can run repository commands or delegate beyond this device."
        )
    if not goal.strip():
        raise ValueError('usage: dame agent "goal"')

    if driver is None:
        def driver(prompt: str) -> str:
            answer, _model = ask_local(prompt, mode=settings.intelligence, task="code")
            return answer

    transcript: list[tuple[str, str]] = []
    for _step in range(max_steps):
        raw = driver(build_prompt(goal, transcript))
        action = parse_action(raw)
        if action is None:
            transcript.append(("assistant", raw))
            transcript.append((
                "system",
                "Could not find a valid ACTION: block. Reply again using exactly "
                "the format shown, one action only.",
            ))
            continue
        if action.kind == "done":
            return action.fields.get("summary", "Done.")
        observation = execute_action(action, repo_root)
        transcript.append(("assistant", raw))
        transcript.append(("observation", observation))

    return (
        f"Reached the {max_steps}-step limit without a done action. "
        "Last observation:\n" + (transcript[-1][1] if transcript else "(none)")
    )
