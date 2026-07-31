"""DAME's self-improvement engine.

Dame reflects after each interaction. She extracts lessons, stores them
as durable learnings, and uses them to get smarter over time. She can
also diagnose her own gaps and suggest improvements.

This is not fine-tuning — it's structured self-reflection that feeds
back into her context and routing decisions.
"""

from __future__ import annotations

import datetime as _dt
import json
from pathlib import Path

LEARN_FILE = Path.home() / ".macksie" / "dame-learnings.md"
PERF_FILE = Path.home() / ".macksie" / "dame-performance.json"


def _ensure_files() -> None:
    LEARN_FILE.parent.mkdir(parents=True, exist_ok=True)
    if not LEARN_FILE.exists():
        LEARN_FILE.write_text("# DAME learnings\n\n")
    if not PERF_FILE.exists():
        PERF_FILE.write_text(json.dumps({"turns": [], "backend_stats": {}}, indent=2))


def reflect(prompt: str, backend: str, success: bool, error: str = "") -> None:
    """After each turn, Dame reflects on what happened and stores a lesson
    if something notable occurred (failure, new task type, insight)."""
    _ensure_files()

    # Track performance data
    try:
        perf = json.loads(PERF_FILE.read_text())
    except (json.JSONDecodeError, OSError):
        perf = {"turns": [], "backend_stats": {}}

    turn = {
        "ts": _dt.datetime.now().isoformat(),
        "backend": backend,
        "success": success,
        "task_type": _classify_task(prompt),
    }
    perf["turns"] = perf.get("turns", [])[-100:]  # keep last 100
    perf["turns"].append(turn)

    # Update backend stats
    stats = perf.setdefault("backend_stats", {})
    bs = stats.setdefault(backend, {"total": 0, "success": 0, "fail": 0})
    bs["total"] += 1
    if success:
        bs["success"] += 1
    else:
        bs["fail"] += 1

    PERF_FILE.write_text(json.dumps(perf, indent=2))

    # Extract and store learnings from failures
    if not success and error:
        ts = _dt.datetime.now().strftime("%Y-%m-%d %H:%M")
        lesson = f"- [{ts}] [{backend}] FAILED: {error[:200]}\n"
        with LEARN_FILE.open("a") as f:
            f.write(lesson)

    # Store learnings from interesting prompts
    task_type = turn["task_type"]
    if task_type in ("protocol", "kin", "mesh", "deploy", "security"):
        ts = _dt.datetime.now().strftime("%Y-%m-%d %H:%M")
        lesson = f"- [{ts}] [{task_type}] {prompt[:150]}\n"
        with LEARN_FILE.open("a") as f:
            f.write(lesson)


def _classify_task(prompt: str) -> str:
    """Classify a prompt into a task type for smart routing."""
    p = prompt.lower()

    # Coding tasks
    if any(w in p for w in ["write", "code", "implement", "fix bug", "refactor",
                              "function", "class", "module", "compile", "build",
                              "edit", "create file", "add feature"]):
        return "coding"

    # System/ops tasks
    if any(w in p for w in ["deploy", "restart", "systemctl", "docker", "ssh",
                              "server", "backup", "restore", "config", "install"]):
        return "ops"

    # Protocol tasks (including "maxi" — voice-to-text for Macksie)
    if any(w in p for w in ["protocol", "kin", "grant", "mesh", "peer", "reconcile",
                              "envelope", "announce", "relay", "ward", "maxi",
                              "macksie", "implement the", "finish the", "build the"]):
        return "protocol"

    # Security tasks
    if any(w in p for w in ["security", "audit", "vulnerability", "exploit",
                              "encrypt", "key", "permission", "auth"]):
        return "security"

    # Research/explain tasks
    if any(w in p for w in ["explain", "what is", "how does", "why", "compare",
                              "research", "find out", "look up"]):
        return "research"

    # Quick questions
    if len(prompt.split()) < 10:
        return "quick"

    return "general"


def best_backend_for(task_type: str) -> str | None:
    """Based on performance history, recommend the best backend for a task type."""
    try:
        perf = json.loads(PERF_FILE.read_text())
    except (json.JSONDecodeError, OSError):
        return None

    turns = perf.get("turns", [])
    if len(turns) < 5:
        return None  # not enough data yet

    # Count success rates per backend per task type
    backend_scores: dict[str, float] = {}
    for turn in turns:
        if turn.get("task_type") == task_type:
            b = turn["backend"]
            if b not in backend_scores:
                backend_scores[b] = 0
            backend_scores[b] += 1 if turn["success"] else -1

    if not backend_scores:
        return None

    return max(backend_scores, key=backend_scores.get)


def learnings_text() -> str:
    """Recent learnings for context injection."""
    if not LEARN_FILE.exists():
        return ""
    lines = [l for l in LEARN_FILE.read_text().splitlines() if l.startswith("- [")]
    if not lines:
        return ""
    tail = lines[-15:]
    return "Recent DAME learnings:\n" + "\n".join(tail)


def self_diagnose() -> list[str]:
    """Dame examines her own state and identifies gaps.

    Returns a list of honest observations and suggestions.
    """
    findings = []

    # Check performance data
    try:
        perf = json.loads(PERF_FILE.read_text())
        turns = perf.get("turns", [])
        stats = perf.get("backend_stats", {})
    except (json.JSONDecodeError, OSError):
        turns = []
        stats = {}

    total_turns = len(turns)
    findings.append(f"Total interactions tracked: {total_turns}")

    # Backend health
    for backend, bs in stats.items():
        total = bs.get("total", 0)
        success = bs.get("success", 0)
        fail = bs.get("fail", 0)
        if total > 0:
            rate = success / total * 100
            findings.append(f"{backend}: {rate:.0f}% success rate ({success}/{total})")
            if rate < 50 and total > 3:
                findings.append(f"  ⚠ {backend} is underperforming — may need re-auth or config")

    # Check learnings for patterns
    if LEARN_FILE.exists():
        learn_lines = [l for l in LEARN_FILE.read_text().splitlines() if l.startswith("- [")]
        failures = [l for l in learn_lines if "FAILED" in l]
        if failures:
            findings.append(f"Recent failures logged: {len(failures)}")
            for f in failures[-3:]:
                findings.append(f"  {f}")

    # Check protocol awareness
    try:
        from . import protocol as proto
        node = proto.get_node_info()
        if node.online:
            findings.append(f"Protocol: v{node.protocol_version} online, {len(node.wards)} wards")
            peers = proto.get_mesh_peers()
            if not peers:
                findings.append("  → No mesh peers yet. When other Macksie nodes come online, Dame will discover them.")
            else:
                findings.append(f"  → {len(peers)} mesh peer(s) discovered")
        else:
            findings.append("⚠ Protocol offline — Dame can't see the network")
    except Exception:
        findings.append("⚠ Protocol module import failed")

    # Check tools
    try:
        from . import tools
        tool_count = len(tools.TOOL_SCHEMAS)
        findings.append(f"Ollama agent tools: {tool_count} available")
    except Exception:
        findings.append("⚠ Tools module import failed")

    # Memory depth
    learn_count = 0
    if LEARN_FILE.exists():
        learn_count = len([l for l in LEARN_FILE.read_text().splitlines() if l.startswith("- [")])
    findings.append(f"Learnings stored: {learn_count}")

    # Suggestions
    if total_turns < 10:
        findings.append("→ Dame is still learning. More interactions = smarter routing.")
    if not stats:
        findings.append("→ No backend performance data yet. Use Dame and she'll track what works.")

    return findings
