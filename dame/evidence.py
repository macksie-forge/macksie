from __future__ import annotations

import re
import subprocess
from dataclasses import dataclass
from datetime import datetime
from pathlib import Path


CURRENT_STATE_WORDS = re.compile(
    r"\b(actual|currently|deployed|did .* pass|does .* exist|health|installed|"
    r"latest|live|right now|running|status|tests?|verified|what exists|working)\b",
    re.IGNORECASE,
)

UNSUPPORTED_CLAIM_WORDS = re.compile(
    r"\b(all tests? pass(?:ed)?|deployed|live|no hidden|no phantom|"
    r"nothing else|running|secure enclave|session token)\b",
    re.IGNORECASE,
)


@dataclass(frozen=True)
class RepositoryEvidence:
    checked_at: str
    root: Path
    branch: str
    commit: str
    changed_paths: tuple[str, ...]
    components: tuple[str, ...]
    error: str = ""


def needs_repository_evidence(prompt: str) -> bool:
    """Return whether an answer is likely to make current-state claims."""

    return bool(CURRENT_STATE_WORDS.search(prompt))


def has_risky_current_claim(answer: str) -> bool:
    """Detect state/security language a repository path snapshot cannot prove."""

    return bool(UNSUPPORTED_CLAIM_WORDS.search(answer))


def _git(root: Path, *arguments: str) -> str:
    completed = subprocess.run(
        ["git", *arguments],
        cwd=root,
        text=True,
        capture_output=True,
        timeout=10,
        check=False,
    )
    if completed.returncode != 0:
        detail = completed.stderr.strip() or f"git exited {completed.returncode}"
        raise OSError(detail)
    # Keep leading spaces: porcelain status uses the first two columns for
    # index/worktree state. Stripping them corrupts the first path.
    return completed.stdout.rstrip()


def inspect_repository(root: Path) -> RepositoryEvidence:
    checked_at = datetime.now().astimezone().isoformat(timespec="seconds")
    root = root.expanduser().resolve()
    components = tuple(
        name
        for name in ("android", "core", "dame", "directory", "linux", "nodes", "web")
        if (root / name).exists()
    )
    try:
        branch = _git(root, "branch", "--show-current") or "(detached)"
        commit = _git(root, "rev-parse", "--short", "HEAD")
        status = _git(root, "status", "--short")
        changed = []
        for line in status.splitlines():
            path = line[3:].strip()
            if path and path != ".macksie/status.json":
                changed.append(path)
        return RepositoryEvidence(
            checked_at=checked_at,
            root=root,
            branch=branch,
            commit=commit,
            changed_paths=tuple(changed[:20]),
            components=components,
        )
    except (OSError, subprocess.SubprocessError) as error:
        return RepositoryEvidence(
            checked_at=checked_at,
            root=root,
            branch="unknown",
            commit="unknown",
            changed_paths=(),
            components=components,
            error=str(error),
        )


def render(evidence: RepositoryEvidence) -> str:
    lines = [
        "Dame Truth Check",
        "================",
        f"Checked:    {evidence.checked_at}",
        f"Repository: {evidence.root}",
        f"Git:        {evidence.branch} @ {evidence.commit}",
        f"Components: {', '.join(evidence.components) or 'none found'}",
    ]
    if evidence.changed_paths:
        lines.append(f"Changes:    {', '.join(evidence.changed_paths)}")
    else:
        lines.append("Changes:    none (generated heartbeat ignored)")
    if evidence.error:
        lines.append(f"Warning:    repository inspection incomplete: {evidence.error}")
    lines.extend(
        [
            "Live realm: not checked; run `dame kingdom` for deployed service health.",
            "Meaning:    facts above were inspected; model conclusions remain analysis.",
        ]
    )
    return "\n".join(lines)


def prompt_block(evidence: RepositoryEvidence) -> str:
    changed = ", ".join(evidence.changed_paths) if evidence.changed_paths else "none"
    return f"""VERIFIED REPOSITORY EVIDENCE
Checked at: {evidence.checked_at}
Git: {evidence.branch} @ {evidence.commit}
Present components: {", ".join(evidence.components) or "none"}
Uncommitted paths (generated heartbeat excluded): {changed}
Inspection error: {evidence.error or "none"}

EVIDENCE RULES
- Treat only the facts above and supplied tool output as verified.
- The component list checks selected top-level paths; it is not exhaustive.
- Do not infer live server health from repository state.
- Label proposals, memories, and assumptions explicitly.
- Never claim a command ran, a test passed, or a deployment exists without
  corresponding evidence.
"""
