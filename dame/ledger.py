"""Dame's provider-reliability ledger.

A live `dame health` probe only tells you the instant it ran. Maxwell's
actual complaint is that he keeps running out of credits on different
models over a session — Dame needs to *remember* that, not just discover
it fresh every time she happens to ping. This module is a small append-only
history of real outcomes (from health probes and real delegated/agent
calls) so Dame can show trends ("claude has failed 4 times in the last
hour") and so callers can weight a choice by recent reliability, not just
whichever provider answers a probe this second.
"""

from __future__ import annotations

import json
import time
from dataclasses import asdict, dataclass
from pathlib import Path

from .config import data_home

LEDGER_FILE_NAME = "provider_ledger.jsonl"
MAX_ENTRIES = 2000
DEFAULT_WINDOW_SECONDS = 3600.0


@dataclass(frozen=True)
class Outcome:
    provider: str
    status: str
    detail: str
    at_unix: float


def ledger_path() -> Path:
    return data_home() / LEDGER_FILE_NAME


def record(provider: str, status: str, detail: str = "") -> None:
    """Append one real outcome. Never raises — a full disk or permissions
    problem here must not take down the health check or agent loop that's
    reporting it."""
    try:
        path = ledger_path()
        path.parent.mkdir(parents=True, exist_ok=True)
        entry = Outcome(provider, status, detail[:200], time.time())
        with path.open("a", encoding="utf-8") as handle:
            handle.write(json.dumps(asdict(entry)) + "\n")
        _trim_if_needed(path)
    except (OSError, ValueError):
        pass


def _trim_if_needed(path: Path) -> None:
    try:
        lines = path.read_text(encoding="utf-8").splitlines()
    except (OSError, ValueError):
        return
    if len(lines) <= MAX_ENTRIES:
        return
    try:
        path.write_text("\n".join(lines[-MAX_ENTRIES:]) + "\n", encoding="utf-8")
    except (OSError, ValueError):
        pass


def load_recent(window_seconds: float = DEFAULT_WINDOW_SECONDS) -> list[Outcome]:
    path = ledger_path()
    if not path.exists():
        return []
    cutoff = time.time() - window_seconds
    results: list[Outcome] = []
    try:
        lines = path.read_text(encoding="utf-8").splitlines()
    except (OSError, ValueError):
        return []
    for line in lines:
        try:
            data = json.loads(line)
        except json.JSONDecodeError:
            continue
        if data.get("at_unix", 0) >= cutoff:
            try:
                results.append(Outcome(**data))
            except TypeError:
                continue
    return results


@dataclass(frozen=True)
class Reliability:
    provider: str
    ok: int
    failed: int
    last_status: str
    last_at_unix: float


def summarize(window_seconds: float = DEFAULT_WINDOW_SECONDS) -> dict[str, Reliability]:
    by_provider: dict[str, list[Outcome]] = {}
    for outcome in load_recent(window_seconds):
        by_provider.setdefault(outcome.provider, []).append(outcome)

    summary: dict[str, Reliability] = {}
    for provider, outcomes in by_provider.items():
        outcomes.sort(key=lambda o: o.at_unix)
        ok = sum(1 for o in outcomes if o.status == "ok")
        failed = len(outcomes) - ok
        last = outcomes[-1]
        summary[provider] = Reliability(provider, ok, failed, last.status, last.at_unix)
    return summary


def render(window_seconds: float = DEFAULT_WINDOW_SECONDS) -> str:
    summary = summarize(window_seconds)
    minutes = int(window_seconds / 60)
    if not summary:
        return f"No provider outcomes recorded in the last {minutes} min."
    lines = [f"Provider reliability, last {minutes} min:"]
    for provider in sorted(summary):
        stats = summary[provider]
        age = int(time.time() - stats.last_at_unix)
        lines.append(
            f"  {provider:<8} ok={stats.ok:<3} failed={stats.failed:<3} "
            f"last={stats.last_status} ({age}s ago)"
        )
    return "\n".join(lines)
