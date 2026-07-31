"""DAME's backend health monitor and self-healing system.

When a backend dies — out of credits, rate limited, crashed, offline —
Dame doesn't just fail. She diagnoses why, marks it down, finds an
alternative, and keeps working. When credits come back, she heals
the backend automatically.

Dame is a robot from the future. She doesn't give up.
"""

from __future__ import annotations

import datetime as _dt
import json
import subprocess
from dataclasses import dataclass, field
from pathlib import Path

HEALTH_FILE = Path.home() / ".macksie" / "dame-health.json"
TIMEOUT = 5


@dataclass
class BackendHealth:
    name: str
    status: str = "unknown"     # healthy, degraded, down, unknown
    reason: str = ""
    last_check: str = ""
    last_success: str = ""
    last_failure: str = ""
    failure_count: int = 0
    success_count: int = 0
    consecutive_failures: int = 0

    @property
    def is_healthy(self) -> bool:
        return self.status in ("healthy", "unknown")

    @property
    def icon(self) -> str:
        return {
            "healthy": "[green]●[/green]",
            "degraded": "[yellow]◐[/yellow]",
            "down": "[red]○[/red]",
            "unknown": "[dim]?[/dim]",
        }.get(self.status, "?")


def _load_health() -> dict[str, dict]:
    if not HEALTH_FILE.exists():
        return {}
    try:
        return json.loads(HEALTH_FILE.read_text())
    except (json.JSONDecodeError, OSError):
        return {}


def _save_health(data: dict) -> None:
    HEALTH_FILE.parent.mkdir(parents=True, exist_ok=True)
    HEALTH_FILE.write_text(json.dumps(data, indent=2))


def get_health(name: str) -> BackendHealth:
    """Get the health status of a backend."""
    data = _load_health()
    if name in data:
        return BackendHealth(**data[name])
    return BackendHealth(name=name)


def record_success(name: str) -> BackendHealth:
    """Record a successful backend call."""
    data = _load_health()
    h = data.get(name, {"name": name})
    h["status"] = "healthy"
    h["reason"] = ""
    h["last_check"] = _dt.datetime.now().isoformat()
    h["last_success"] = h["last_check"]
    h["success_count"] = h.get("success_count", 0) + 1
    h["consecutive_failures"] = 0
    data[name] = h
    _save_health(data)
    return BackendHealth(**h)


def record_failure(name: str, reason: str = "") -> BackendHealth:
    """Record a failed backend call with the reason."""
    data = _load_health()
    h = data.get(name, {"name": name})
    h["failure_count"] = h.get("failure_count", 0) + 1
    h["consecutive_failures"] = h.get("consecutive_failures", 0) + 1
    h["last_check"] = _dt.datetime.now().isoformat()
    h["last_failure"] = h["last_check"]
    h["reason"] = reason

    # Classify the failure
    r = reason.lower()
    if any(w in r for w in ["credit", "quota", "billing", "limit", "rate"]):
        h["status"] = "degraded"
        h["reason"] = "Credits or quota issue — will retry later"
    elif any(w in r for w in ["auth", "login", "token", "key", "expired"]):
        h["status"] = "down"
        h["reason"] = "Authentication failed — needs re-login"
    elif any(w in r for w in ["timeout", "connect", "unreachable", "network"]):
        h["status"] = "degraded"
        h["reason"] = "Network issue — may recover"
    elif any(w in r for w in ["not found", "not installed", "no such"]):
        h["status"] = "down"
        h["reason"] = "Not installed or not available"
    else:
        if h.get("consecutive_failures", 0) >= 3:
            h["status"] = "down"
        else:
            h["status"] = "degraded"

    data[name] = h
    _save_health(data)
    return BackendHealth(**h)


def probe_backends(backends: dict) -> list[BackendHealth]:
    """Quick health check on all backends. Returns current status."""
    results = []

    for name, backend in backends.items():
        h = get_health(name)

        # Quick probe: check if the binary exists
        if name == "claude":
            ok, _ = _run(["which", "claude"])
            if not ok:
                record_failure(name, "claude CLI not found")
            elif h.consecutive_failures >= 3:
                h.status = "degraded"
                h.reason = f"Last {h.consecutive_failures} calls failed — needs retry"
            else:
                if h.status == "unknown":
                    h.status = "healthy"
        elif name == "codex":
            ok, _ = _run(["which", "codex"])
            if not ok:
                record_failure(name, "codex CLI not found")
            elif h.consecutive_failures >= 3:
                h.status = "degraded"
                h.reason = f"Last {h.consecutive_failures} calls failed — needs retry"
            else:
                if h.status == "unknown":
                    h.status = "healthy"
        elif name == "ollama":
            ok, out = _run(["ollama", "list"])
            if not ok:
                record_failure(name, "Ollama not reachable")
            else:
                models = [l for l in out.splitlines()[1:] if l.strip()]
                if models:
                    record_success(name)
                else:
                    record_failure(name, "Ollama running but no models installed")

        results.append(get_health(name))

    return results


def find_alternatives(failed_backend: str, backends: dict) -> list[str]:
    """When a backend fails, find working alternatives."""
    alternatives = []
    for name in backends:
        if name == failed_backend:
            continue
        h = get_health(name)
        if h.is_healthy:
            alternatives.append(name)
    return alternatives


def suggest_local_model() -> str | None:
    """Find the best local Ollama model for coding tasks."""
    ok, out = _run(["ollama", "list"], timeout=8)
    if not ok:
        return None

    models = []
    for line in out.splitlines()[1:]:
        parts = line.split()
        if parts:
            models.append(parts[0])

    # Prefer coding models, larger ones
    coding_keywords = ["coder", "code", "starcoder", "granite-code"]
    for model in models:
        if any(kw in model.lower() for kw in coding_keywords):
            return model

    # Fall back to largest available
    if models:
        return models[0]

    return None


def health_report() -> str:
    """Human-readable health report for all backends."""
    data = _load_health()
    if not data:
        return "No backend health data yet. Use Dame and she'll track it."

    lines = []
    for name, h in sorted(data.items()):
        health = BackendHealth(**h)
        lines.append(f"{health.icon} [bold]{name}[/bold] — {health.status}")
        if health.reason:
            lines.append(f"    {health.reason}")
        if health.last_success:
            lines.append(f"    last success: {health.last_success[:16]}")
        if health.last_failure:
            lines.append(f"    last failure: {health.last_failure[:16]}")
        lines.append(f"    success: {health.success_count}  fail: {health.failure_count}")

    return "\n".join(lines)


def _run(cmd: list[str], timeout: int = TIMEOUT) -> tuple[bool, str]:
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
        return r.returncode == 0, (r.stdout or r.stderr or "").strip()
    except (subprocess.TimeoutExpired, FileNotFoundError, OSError):
        return False, ""
