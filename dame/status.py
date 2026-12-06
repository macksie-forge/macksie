"""Real system/backup/dashboard checks for DAME.

Every check here does actual work (disk stats, git, ssh, ollama) with a
short timeout and fails soft — a check that can't complete shows up as
"unknown", never as fabricated good news. This module is the single
source of truth for "how is my stuff doing" and is used by:
  - `dame status` (direct CLI command)
  - the `/status` REPL command
  - the `system_status` tool the local Ollama agent loop can call
so a user question about backups/disk/safety gets the same real answer
no matter which backend answered it.
"""

from __future__ import annotations

import json
import shutil
import subprocess
import time
from dataclasses import dataclass, field
from pathlib import Path

HOME = Path.home()
TIMEOUT_FAST = 3
TIMEOUT_SLOW = 8


def _run(cmd: list[str], timeout: int = TIMEOUT_FAST) -> tuple[bool, str]:
    try:
        r = subprocess.run(
            cmd, capture_output=True, text=True, timeout=timeout, cwd=str(HOME)
        )
        out = (r.stdout or r.stderr or "").strip()
        return r.returncode == 0, out
    except subprocess.TimeoutExpired:
        return False, "(timed out)"
    except FileNotFoundError:
        return False, "(command not found)"
    except Exception as e:  # noqa: BLE001 - status checks must never crash DAME
        return False, f"(error: {e})"


@dataclass
class Section:
    title: str
    lines: list[str] = field(default_factory=list)
    ok: bool = True


def disk_section() -> Section:
    s = Section("Disk")
    try:
        total, used, free = shutil.disk_usage(str(HOME))
        pct = used / total * 100
        s.lines.append(
            f"{HOME}: {free / 2**30:.1f} GB free of {total / 2**30:.1f} GB ({pct:.0f}% used)"
        )
        if pct > 90:
            s.ok = False
            s.lines.append("⚠ over 90% full — worth clearing space soon")
    except OSError as e:
        s.ok = False
        s.lines.append(f"⚠ couldn't read disk usage: {e}")

    ok, out = _run(
        ["bash", "-c", f"du -sh --max-depth=1 {HOME} 2>/dev/null | sort -rh | head -6"],
        timeout=TIMEOUT_SLOW,
    )
    if ok and out:
        s.lines.append("Largest top-level items in home:")
        s.lines.extend(f"  {line}" for line in out.splitlines())
    return s


def git_section() -> Section:
    s = Section("Macksie repo (~/macksie)")
    repo = HOME / "macksie"
    if not repo.is_dir():
        s.ok = False
        s.lines.append("⚠ ~/macksie not found")
        return s

    def g(*args: str) -> tuple[bool, str]:
        return _run(["git", "-C", str(repo), *args])

    ok, branch = g("branch", "--show-current")
    ok2, dirty = g("status", "--short")
    dirty_count = len([l for l in dirty.splitlines() if l.strip()]) if ok2 else 0
    s.lines.append(f"branch: {branch or 'unknown'}")
    s.lines.append(f"uncommitted changes: {dirty_count} file(s)")
    if dirty_count:
        s.ok = False

    ok3, ahead = g("rev-list", "--count", "@{u}..HEAD")
    if ok3 and ahead.isdigit() and int(ahead) > 0:
        s.lines.append(f"⚠ {ahead} commit(s) not pushed to remote")
        s.ok = False
    elif not ok3:
        s.lines.append("(no upstream tracking branch, or remote unreachable)")

    ok4, last = g("log", "-1", "--format=%ar: %s")
    if ok4:
        s.lines.append(f"last commit: {last}")
    return s


def backup_section() -> Section:
    s = Section("Local backups")
    patterns = ["*backup*.tar.gz", "*.backup", "dame-cleanup-backup*"]
    found = []
    for pat in patterns:
        found.extend(HOME.glob(pat))
    found = sorted(set(found), key=lambda p: p.stat().st_mtime, reverse=True)
    if not found:
        s.lines.append("no local backup archives found in home directory")
    for p in found[:5]:
        age_days = (time.time() - p.stat().st_mtime) / 86400
        size_mb = p.stat().st_size / 2**20
        s.lines.append(f"{p.name} — {size_mb:.0f} MB, {age_days:.0f} day(s) old")
        if age_days > 30:
            s.lines.append("  ⚠ getting stale")
    return s


def server_section() -> Section:
    s = Section("Server (macksie-server)")
    ok, out = _run(
        ["ssh", "-o", "ConnectTimeout=3", "-o", "BatchMode=yes", "macksie-server", "echo ok"]
    )
    if not ok:
        s.ok = False
        s.lines.append("⚠ unreachable (ssh timed out or failed — could be offline, VPN down, or key issue)")
        return s
    s.lines.append("reachable via ssh ✓")

    ok2, df = _run(
        ["ssh", "-o", "ConnectTimeout=3", "macksie-server", "df -h / --output=avail,pcent | tail -1"],
        timeout=TIMEOUT_SLOW,
    )
    if ok2:
        s.lines.append(f"root disk: {df}")

    ok3, backups = _run(
        [
            "ssh",
            "-o", "ConnectTimeout=3",
            "macksie-server",
            "ls -lt ~/docker/backups 2>/dev/null | head -4",
        ],
        timeout=TIMEOUT_SLOW,
    )
    if ok3 and backups:
        s.lines.append("recent server backups:")
        s.lines.extend(f"  {line}" for line in backups.splitlines())
    else:
        s.lines.append("(no ~/docker/backups entries found, or dir doesn't exist)")

    ok4, containers = _run(
        [
            "ssh",
            "-o", "ConnectTimeout=3",
            "macksie-server",
            "docker ps --format '{{.Names}}: {{.Status}}' 2>/dev/null",
        ],
        timeout=TIMEOUT_SLOW,
    )
    if ok4 and containers:
        unhealthy = [l for l in containers.splitlines() if "unhealthy" in l.lower() or "restarting" in l.lower()]
        s.lines.append(f"{len(containers.splitlines())} docker container(s) running")
        if unhealthy:
            s.ok = False
            s.lines.append("⚠ unhealthy/restarting: " + ", ".join(unhealthy))
    return s


def secrets_section() -> Section:
    s = Section("Secrets hygiene")
    bashrc = HOME / ".bashrc"
    leaked = False
    if bashrc.exists():
        try:
            if "ANTHROPIC_API_KEY=" in bashrc.read_text(errors="ignore"):
                leaked = True
        except OSError:
            pass
    if leaked:
        s.ok = False
        s.lines.append("⚠ ANTHROPIC_API_KEY found in plaintext ~/.bashrc — should live in ~/.bashrc.d/ (chmod 600)")
    else:
        s.lines.append("no plaintext ANTHROPIC_API_KEY in ~/.bashrc ✓")
    return s


def ollama_section() -> Section:
    s = Section("Local AI models")
    ok, out = _run(["ollama", "list"], timeout=TIMEOUT_FAST)
    if not ok:
        s.ok = False
        s.lines.append("⚠ ollama not reachable (is the service running?)")
        return s
    lines = [l for l in out.splitlines()[1:] if l.strip()]
    s.lines.append(f"{len(lines)} local model(s) available")
    for l in lines[:8]:
        s.lines.append(f"  {l}")
    return s


def _http_status(url: str, timeout: int = TIMEOUT_FAST) -> str:
    ok, out = _run(["curl", "-s", "-o", "/dev/null", "-w", "%{http_code}", "--max-time", str(timeout), url])
    if not ok or not out.strip().isdigit():
        return "unreachable"
    return out.strip()


def protocol_section() -> Section:
    """Macksie-the-protocol's own health — Core status, protocol info,
    mesh peers, Kin relationships, remote compute, and public site reachability."""
    s = Section("Macksie protocol")

    ok, active = _run(["systemctl", "--user", "is-active", "macksie-core.service"])
    if ok and active.strip() == "active":
        s.lines.append("this node's macksie-core: active ✓")
    else:
        s.ok = False
        s.lines.append(f"⚠ this node's macksie-core: {active.strip() or 'not running'}")

    # Rich protocol data from the Core API
    try:
        from . import protocol as proto
        node = proto.get_node_info()
        if node.online:
            s.lines.append(
                f"protocol v{node.protocol_version} — {node.identity} "
                f"({len(node.message_types)} message types)"
            )
            live_wards = [w for w in node.wards if w.get("status") == "live"]
            progress_wards = [w for w in node.wards if w.get("status") == "progress"]
            s.lines.append(
                f"wards: {len(live_wards)} live, {len(progress_wards)} in progress, "
                f"{len(node.wards) - len(live_wards) - len(progress_wards)} foretold"
            )

            peers = proto.get_mesh_peers()
            if peers:
                s.lines.append(f"mesh peers: {len(peers)}")
                for p in peers[:3]:
                    s.lines.append(f"  {p.get('identity', '?')} @ {p.get('address', '?')}")
            else:
                s.lines.append("mesh peers: none (local only)")

            relationships = proto.get_relationships()
            active_rels = [r for r in relationships if r.get("state") == "Active"]
            if relationships:
                s.lines.append(
                    f"kin relationships: {len(active_rels)} active / {len(relationships)} total"
                )

            remote_compute = proto.find_mesh_ollama()
            if remote_compute:
                s.lines.append(f"remote AI compute on mesh: {len(remote_compute)} node(s)")
                for rc in remote_compute[:3]:
                    models_str = ", ".join(rc["models"][:2])
                    s.lines.append(f"  {rc['peer']}: {models_str}")

            unread = proto.get_notifications(unread_only=True)
            if unread:
                s.lines.append(f"unread notifications: {len(unread)}")
        else:
            s.lines.append("(Core API not responding — limited protocol visibility)")
    except Exception:  # noqa: BLE001
        s.lines.append("(protocol introspection unavailable)")

    # Public site reachability
    for site in ("maxwell.macksie.com", "scarlett.macksie.com", "git.macksie.com"):
        code = _http_status(f"https://{site}")
        if code == "200":
            s.lines.append(f"{site}: up ✓")
        elif code == "unreachable":
            s.ok = False
            s.lines.append(f"⚠ {site}: unreachable")
        else:
            s.ok = False
            s.lines.append(f"⚠ {site}: HTTP {code}")
    return s


def gather_all() -> list[Section]:
    checks = [
        protocol_section,  # first — the whole point of the dashboard
        disk_section,
        git_section,
        backup_section,
        secrets_section,
        ollama_section,
        server_section,  # last — slowest, network-dependent
    ]
    return [c() for c in checks]


def as_text() -> str:
    """Plain-text rendering, used by the CLI and by tool-calling backends."""
    out = []
    for sec in gather_all():
        mark = "✓" if sec.ok else "⚠"
        out.append(f"[{mark}] {sec.title}")
        for line in sec.lines:
            out.append(f"    {line}")
    return "\n".join(out)


def as_json() -> str:
    sections = gather_all()
    return json.dumps(
        [{"title": s.title, "ok": s.ok, "lines": s.lines} for s in sections], indent=2
    )


if __name__ == "__main__":
    print(as_text())
