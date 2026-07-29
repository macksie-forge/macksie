from __future__ import annotations

import json
import os
import re
import subprocess
import time
import urllib.error
import urllib.request
from dataclasses import dataclass


IDENTITY_PATTERN = re.compile(r"^[a-z0-9][a-z0-9.-]{0,252}[a-z0-9]$")
DEFAULT_IDENTITIES = ("maxwell.macksie.com", "scarlett.macksie.com")


@dataclass(frozen=True)
class Check:
    name: str
    state: str
    detail: str


def _http_json(url: str, timeout: int = 5) -> dict:
    request = urllib.request.Request(url, headers={"Accept": "application/json"})
    with urllib.request.urlopen(request, timeout=timeout) as response:
        return json.loads(response.read().decode("utf-8"))


def _ssh_json(host: str, url: str, timeout: int = 10) -> dict:
    completed = subprocess.run(
        ["ssh", host, "curl", "-fsS", "--max-time", "5", url],
        text=True,
        capture_output=True,
        timeout=timeout,
        check=False,
    )
    if completed.returncode != 0:
        raise OSError(completed.stderr.strip() or f"ssh exited {completed.returncode}")
    return json.loads(completed.stdout)


def _get_json(url: str, ssh_host: str | None) -> dict:
    return _ssh_json(ssh_host, url) if ssh_host else _http_json(url)


def configured_identities() -> tuple[str, ...]:
    raw = os.environ.get("DAME_KINGDOM_IDENTITIES", "")
    identities = tuple(item.strip().lower() for item in raw.split(",") if item.strip())
    return identities or DEFAULT_IDENTITIES


def inspect(
    *,
    directory_url: str | None = None,
    ssh_host: str | None = None,
    now: int | None = None,
) -> list[Check]:
    directory_url = (
        directory_url
        or os.environ.get("DAME_DIRECTORY_URL")
        or "http://127.0.0.1:7400"
    ).rstrip("/")
    if ssh_host is None:
        ssh_host = os.environ.get("DAME_KINGDOM_SSH", "macksie-server")
    current_time = int(time.time()) if now is None else now
    checks: list[Check] = []

    try:
        health = _get_json(f"{directory_url}/api/v1/health", ssh_host)
        healthy = health.get("status") == "ok"
        checks.append(
            Check(
                "Directory",
                "PASS" if healthy else "FAIL",
                f"{health.get('service', 'unknown')} {health.get('version', '')}".strip(),
            )
        )
    except (OSError, ValueError, urllib.error.URLError) as error:
        return [Check("Directory", "FAIL", str(error))]

    for identity in configured_identities():
        if not IDENTITY_PATTERN.fullmatch(identity):
            checks.append(Check(identity, "FAIL", "invalid identity syntax"))
            continue
        try:
            entry = _get_json(
                f"{directory_url}/api/v1/directory/{identity}",
                ssh_host,
            )
        except (OSError, ValueError, urllib.error.URLError) as error:
            checks.append(Check(identity, "MISSING", f"not registered: {error}"))
            continue

        last_seen = int(entry.get("last_seen_unix", 0))
        age = max(0, current_time - last_seen)
        freshness = "fresh" if age <= 180 else "stale"
        address = str(entry.get("address", ""))

        try:
            core = _get_json(f"{address.rstrip('/')}/api/v1/health", ssh_host)
            reachable = core.get("status") == "ok"
            state = "PASS" if reachable and freshness == "fresh" else "STALE"
            detail = f"{freshness} ({age}s), {'reachable' if reachable else 'unhealthy'}, {address}"
        except (OSError, ValueError, urllib.error.URLError) as error:
            state = "OFFLINE"
            detail = f"{freshness} ({age}s), unreachable at {address}: {error}"

        checks.append(Check(identity, state, detail))

    return checks


def render(checks: list[Check]) -> str:
    lines = ["Dame Kingdom Health", "==================="]
    for check in checks:
        lines.append(f"{check.state:<7} {check.name:<24} {check.detail}")
    return "\n".join(lines)
