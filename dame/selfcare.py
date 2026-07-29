from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

from . import __version__
from .config import Settings
from .providers import local_model, registry
from .evidence import inspect_repository


@dataclass(frozen=True)
class SelfCheck:
    name: str
    passed: bool
    detail: str


def repository() -> Path:
    configured = os.environ.get("MACKSIE_ROOT")
    return Path(configured).expanduser() if configured else Path.home() / "macksie"


def _run(command: list[str], *, timeout: int = 120) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        command,
        cwd=repository(),
        text=True,
        capture_output=True,
        timeout=timeout,
        check=False,
    )


def installed_models() -> set[str]:
    try:
        response = _run(["ollama", "list"], timeout=15)
    except (OSError, subprocess.SubprocessError):
        return set()
    if response.returncode != 0:
        return set()
    models = set()
    for line in response.stdout.splitlines()[1:]:
        fields = line.split()
        if fields:
            models.add(fields[0])
    return models


def status(settings: Settings) -> str:
    root = repository()
    launcher = shutil.which("dame")
    models = installed_models()
    expected = {
        local_model("whisper"),
        local_model("local"),
        local_model("deep"),
        local_model("local", "code"),
    }
    lines = [
        f"Dame Self Status — {__version__}",
        "========================",
        f"Repository: {root}",
        f"Launcher:   {launcher or 'missing'}",
        f"Mode:       {settings.intelligence}",
        f"Autonomy:   {settings.autonomy}",
        f"Cloud:      {'allowed' if settings.allow_cloud else 'locked'}",
        "Configured brains:",
    ]
    for model in sorted(expected):
        lines.append(f"  {'PASS' if model in models else 'MISS':<4} {model}")
    lines.append("Specialists:")
    for provider in registry(settings.intelligence):
        lines.append(
            f"  {'PASS' if provider.configured else 'MISS':<4} "
            f"{provider.name} — {provider.location}"
        )
    return "\n".join(lines)


def checks() -> list[SelfCheck]:
    root = repository()
    evidence = inspect_repository(root)
    results = [
        SelfCheck("Repository", (root / "dame/main.py").is_file(), str(root)),
        SelfCheck(
            "Truth evidence",
            evidence.commit != "unknown" and "dame" in evidence.components,
            f"{evidence.branch} @ {evidence.commit}",
        ),
        SelfCheck("Launcher", bool(shutil.which("dame")), shutil.which("dame") or "missing"),
        SelfCheck("Ollama", bool(shutil.which("ollama")), shutil.which("ollama") or "missing"),
        SelfCheck("Codex CLI", bool(shutil.which("codex")), shutil.which("codex") or "missing"),
        SelfCheck("Claude CLI", bool(shutil.which("claude")), shutil.which("claude") or "missing"),
    ]

    commands = [
        (
            "Python compile",
            [sys.executable, "-m", "compileall", "-q", "dame"],
        ),
        (
            "Dame tests",
            [sys.executable, "-m", "unittest", "discover", "-s", "dame/tests"],
        ),
    ]
    for name, command in commands:
        try:
            completed = _run(command)
            detail = (
                completed.stderr.strip().splitlines()[-1]
                if completed.stderr.strip()
                else f"exit {completed.returncode}"
            )
            results.append(SelfCheck(name, completed.returncode == 0, detail))
        except (OSError, subprocess.SubprocessError) as error:
            results.append(SelfCheck(name, False, str(error)))

    models = installed_models()
    for mode in ("whisper", "local", "deep"):
        model = local_model(mode)
        results.append(SelfCheck(f"{mode.title()} brain", model in models, model))

    return results


def render_checks(results: list[SelfCheck]) -> str:
    lines = ["Dame Self Check", "==============="]
    for result in results:
        lines.append(
            f"{'PASS' if result.passed else 'FAIL':<5} "
            f"{result.name:<18} {result.detail}"
        )
    passed = sum(result.passed for result in results)
    lines.extend(["", f"Result: {passed}/{len(results)} checks passed"])
    return "\n".join(lines)


def improvement_envelope(goal: str, before: list[SelfCheck]) -> str:
    evidence = [
        {
            "name": item.name,
            "passed": item.passed,
            "detail": item.detail,
        }
        for item in before
    ]
    return f"""# Dame self-improvement job

## Goal

{goal}

## Verified preflight

{json.dumps(evidence, indent=2)}

## Scope

- Work only in `dame/` and Dame-specific documentation or tests.
- Inspect before editing.
- Preserve every unrelated and uncommitted change.
- Make one coherent improvement, not a broad rewrite.
- Run `python3 -m unittest discover -s dame/tests -v`.
- Run `python3 -m compileall -q dame`.
- Do not commit, push, deploy, delete data, change credentials, or alter cloud
  spending settings.
- Return files changed, commands run, test results, limitations, and one next
  recommendation.
"""
