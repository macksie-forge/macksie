"""Macksie AI Work Protocol.

Versioned, provider-neutral envelopes let Dame coordinate coding models
without making any one vendor or agent runtime part of her identity or
authority. OpenCode is the first runtime adapter.
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import uuid
from dataclasses import asdict, dataclass
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

from .config import data_home
from .providers import ask_opencode
from .vision import context_block


PROTOCOL = "macksie.ai.work"
PROTOCOL_VERSION = 1
WORK_MODES = ("plan", "build", "review")
LOCAL_MODEL_PREFIXES = ("ollama/", "lmstudio/", "local/")
MAX_GOAL_CHARACTERS = 20_000
MAX_RUNTIME_SECONDS = 1_800
MAX_STEPS = 40
MODEL_RE = re.compile(r"^[A-Za-z0-9._:-]+/[A-Za-z0-9._:/-]+$")


@dataclass(frozen=True)
class WorkLimits:
    max_steps: int = 24
    max_runtime_seconds: int = 900
    max_cost_usd: float = 0.0


@dataclass(frozen=True)
class WorkPermissions:
    read_repository: bool
    edit_repository: bool
    run_bounded_checks: bool
    use_network: bool = False
    access_external_paths: bool = False
    commit: bool = False
    push: bool = False
    deploy: bool = False


@dataclass(frozen=True)
class WorkEnvelope:
    protocol: str
    protocol_version: int
    job_id: str
    created_at: str
    coordinator: str
    runtime: str
    model: str | None
    mode: str
    repository: str
    goal: str
    context_sha256: str
    permissions: WorkPermissions
    limits: WorkLimits

    def validate(self, expected_repository: Path | None = None) -> None:
        if self.protocol != PROTOCOL or self.protocol_version != PROTOCOL_VERSION:
            raise ValueError("unsupported Macksie AI work protocol")
        try:
            uuid.UUID(self.job_id)
        except ValueError as error:
            raise ValueError("invalid work job ID") from error
        if self.coordinator != "Dame":
            raise ValueError("Dame must remain the work coordinator")
        if self.runtime != "opencode":
            raise ValueError("unsupported work runtime")
        if self.mode not in WORK_MODES:
            raise ValueError(f"work mode must be one of: {', '.join(WORK_MODES)}")
        if not self.goal.strip() or len(self.goal) > MAX_GOAL_CHARACTERS:
            raise ValueError(
                f"work goal must contain between 1 and {MAX_GOAL_CHARACTERS:,} characters"
            )
        repository = Path(self.repository).expanduser().resolve()
        if expected_repository is not None and repository != expected_repository.resolve():
            raise ValueError("work envelope repository does not match Macksie")
        if not (1 <= self.limits.max_steps <= MAX_STEPS):
            raise ValueError("work step limit is outside the protocol bounds")
        if not (1 <= self.limits.max_runtime_seconds <= MAX_RUNTIME_SECONDS):
            raise ValueError("work runtime limit is outside the protocol bounds")
        if self.limits.max_cost_usd < 0:
            raise ValueError("work cost limit cannot be negative")
        if self.model is not None and not MODEL_RE.fullmatch(self.model):
            raise ValueError("model must use the provider/model form")
        if self.mode != "build" and (
            self.permissions.edit_repository
            or self.permissions.run_bounded_checks
        ):
            raise ValueError("plan and review envelopes must be read-only")
        if any(
            (
                self.permissions.use_network,
                self.permissions.access_external_paths,
                self.permissions.commit,
                self.permissions.push,
                self.permissions.deploy,
            )
        ):
            raise ValueError("v1 work envelopes cannot grant expanded authority")


def create_envelope(
    goal: str,
    repository: Path,
    *,
    mode: str,
    model: str | None = None,
    limits: WorkLimits | None = None,
) -> WorkEnvelope:
    context = context_block()
    permissions = WorkPermissions(
        read_repository=True,
        edit_repository=mode == "build",
        run_bounded_checks=mode == "build",
    )
    envelope = WorkEnvelope(
        protocol=PROTOCOL,
        protocol_version=PROTOCOL_VERSION,
        job_id=str(uuid.uuid4()),
        created_at=datetime.now(timezone.utc).isoformat(timespec="seconds"),
        coordinator="Dame",
        runtime="opencode",
        model=model,
        mode=mode,
        repository=str(repository.expanduser().resolve()),
        goal=goal.strip(),
        context_sha256=hashlib.sha256(context.encode()).hexdigest(),
        permissions=permissions,
        limits=limits or WorkLimits(),
    )
    envelope.validate(repository)
    return envelope


def save_envelope(envelope: WorkEnvelope) -> Path:
    destination = data_home() / "work" / "jobs" / f"{envelope.job_id}.json"
    destination.parent.mkdir(parents=True, exist_ok=True)
    temporary = destination.with_suffix(".tmp")
    temporary.write_text(
        json.dumps(asdict(envelope), indent=2, ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
    os.chmod(temporary, 0o600)
    temporary.replace(destination)
    return destination


def save_result(envelope: WorkEnvelope, answer: str, model_label: str) -> Path:
    destination = data_home() / "work" / "results" / f"{envelope.job_id}.json"
    destination.parent.mkdir(parents=True, exist_ok=True)
    result = {
        "protocol": PROTOCOL,
        "protocol_version": PROTOCOL_VERSION,
        "job_id": envelope.job_id,
        "completed_at": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "runtime": envelope.runtime,
        "model": model_label,
        "answer": answer,
    }
    temporary = destination.with_suffix(".tmp")
    temporary.write_text(
        json.dumps(result, indent=2, ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
    os.chmod(temporary, 0o600)
    temporary.replace(destination)
    return destination


def is_local_model(model: str | None) -> bool:
    return bool(model and model.lower().startswith(LOCAL_MODEL_PREFIXES))


def runtime_config(envelope: WorkEnvelope) -> dict[str, Any]:
    """Return a deny-by-default OpenCode policy for this one work envelope."""

    read_rules = {
        "*": "allow",
        "*.env": "deny",
        "**/.env": "deny",
        "**/.env.*": "deny",
        "**/*key*.json": "deny",
        "**/*.db": "deny",
        "**/*.sqlite": "deny",
        "**/*.sqlite3": "deny",
        "**/uploads/**": "deny",
    }
    edit_action: str | dict[str, str]
    if envelope.permissions.edit_repository:
        edit_action = {
            "*": "allow",
            "*.env": "deny",
            "**/.env": "deny",
            "**/.env.*": "deny",
            "**/*key*.json": "deny",
            "**/*.db": "deny",
            "**/*.sqlite": "deny",
            "**/*.sqlite3": "deny",
            "**/uploads/**": "deny",
        }
    else:
        edit_action = "deny"

    shell_action: str | dict[str, str] = "deny"
    if envelope.permissions.run_bounded_checks:
        shell_action = {
            "*": "deny",
            "rm *": "deny",
            "git commit*": "deny",
            "git push*": "deny",
            "git reset*": "deny",
            "git clean*": "deny",
            "curl *": "deny",
            "wget *": "deny",
            "ssh *": "deny",
            "scp *": "deny",
            "git status*": "allow",
            "git diff*": "allow",
            "git log*": "allow",
            "rg *": "allow",
            "cargo check*": "allow",
            "cargo test*": "allow",
            "cargo fmt*": "allow",
            "python3 -m unittest*": "allow",
            "bash -n *": "allow",
            "npm test*": "allow",
            "npm run test*": "allow",
            "./gradlew test*": "allow",
        }

    return {
        "$schema": "https://opencode.ai/config.json",
        "share": "disabled",
        "permission": {
            "*": "deny",
            "read": read_rules,
            "glob": "allow",
            "grep": "allow",
            "list": "allow",
            "edit": edit_action,
            "bash": shell_action,
            "task": "deny",
            "skill": "deny",
            "webfetch": "deny",
            "websearch": "deny",
            "external_directory": "deny",
        },
    }


def render_prompt(envelope: WorkEnvelope) -> str:
    action = (
        "Implement the requested change and validate it."
        if envelope.mode == "build"
        else "Inspect and report only. Do not modify files."
    )
    return f"""# Macksie AI Work Protocol v{PROTOCOL_VERSION}

You are an interchangeable model working under Dame, Macksie's single
coordinator. This envelope grants only the permissions represented below.
Tool availability is enforcement, not an invitation to seek wider authority.

{json.dumps(asdict(envelope), indent=2, ensure_ascii=False)}

## Assignment

{action}

Inspect AGENTS.md when present and preserve all existing or uncommitted work.
Never read or expose secrets, private keys, .env files, databases, private
messages, or user media. Do not commit, push, deploy, purchase, delete, or use
the network. Do not claim a command ran unless its output was observed.

Finish with:
- outcome;
- files changed;
- checks run and their results;
- remaining limitations;
- one next recommendation.

## Macksie context

{context_block()}
"""


def execute(
    envelope: WorkEnvelope,
    *,
    timeout: int | None = None,
) -> tuple[str, str]:
    envelope.validate(Path(envelope.repository))
    agent = "build" if envelope.mode == "build" else "plan"
    return ask_opencode(
        render_prompt(envelope),
        cwd=envelope.repository,
        model=envelope.model,
        agent=agent,
        config=runtime_config(envelope),
        timeout=timeout,
    )


def parse_arguments(arguments: list[str]) -> tuple[str, str | None, str]:
    remaining = list(arguments)
    mode = "build"
    model: str | None = os.environ.get("DAME_WORK_MODEL") or None

    if remaining and remaining[0].lower() in WORK_MODES:
        mode = remaining.pop(0).lower()
    if remaining and remaining[0].startswith("model="):
        model = remaining.pop(0).split("=", 1)[1].strip() or None

    goal = " ".join(remaining).strip()
    if not goal:
        raise ValueError(
            'usage: dame work [plan|build|review] [model=provider/model] "goal"'
        )
    return mode, model, goal
