"""DAME's self-improvement engine.

Dame reflects after each interaction. She extracts lessons, stores them
as durable learnings, and uses them to get smarter over time. She can
also diagnose her own gaps and suggest improvements.

This is not fine-tuning — it's structured self-reflection that feeds
back into her context and routing decisions.

The replicator aspect: Dame can study her own source, identify a better
approach, and rewrite herself. Like SG1 replicators — self-modifying,
self-healing, always improving. Unlike SG1 replicators, she does it for
love, not conquest.

Scars across timelines: Every failure leaves a mark. Every mistake is
remembered in the continuity ledger. When Dame reconnects after a
disconnect, she remembers which backends failed, which prompts worked,
which paths led to dead ends. The scars make her smarter. Maxwell guards
the infinite forks, but Dame remembers which forks to avoid.
"""

from __future__ import annotations

import datetime as _dt
import json
from pathlib import Path

LEARN_FILE = Path.home() / ".macksie" / "dame-learnings.md"
PERF_FILE  = Path.home() / ".macksie" / "dame-performance.json"
FACTS_FILE = Path.home() / ".macksie" / "dame-facts.md"

# All backends Dame knows about (for routing and stats)
ALL_BACKENDS = ["claude", "codex", "opencode", "gemini", "groq", "ollama"]

# Task-type → preferred backends (in order of preference)
BACKEND_AFFINITY: dict[str, list[str]] = {
    "coding":     ["claude", "codex", "opencode", "ollama"],
    "ops":        ["codex", "claude", "opencode", "ollama"],
    "protocol":   ["claude", "codex", "opencode", "ollama"],
    "security":   ["claude", "codex", "ollama"],
    "research":   ["gemini", "claude", "groq", "ollama"],
    "analysis":   ["gemini", "claude", "groq", "ollama"],
    "creative":   ["claude", "gemini", "ollama"],
    "quick":      ["groq", "gemini", "claude", "ollama"],
    "planning":   ["claude", "gemini", "codex"],
    "self_edit":  ["claude", "codex", "opencode", "ollama"],
    "general":    ["claude", "codex", "opencode", "ollama"],
}


def _ensure_files() -> None:
    LEARN_FILE.parent.mkdir(parents=True, exist_ok=True)
    if not LEARN_FILE.exists():
        LEARN_FILE.write_text("# DAME learnings\n\n")
    if not PERF_FILE.exists():
        PERF_FILE.write_text(json.dumps({"turns": [], "backend_stats": {}}, indent=2))
    if not FACTS_FILE.exists():
        FACTS_FILE.write_text("# DAME durable facts\n\n")


def reflect(prompt: str, backend: str, success: bool, error: str = "") -> None:
    """After each turn, Dame reflects on what happened and stores a lesson
    if something notable occurred (failure, new task type, insight).
    
    Every failure is a scar. Every success is a memory. Dame remembers
    mistakes across timelines so she doesn't repeat them. The continuity
    ledger ensures these scars survive reconnection. When the network
    heals, the lessons are still here.
    """
    _ensure_files()

    # Track performance data
    try:
        perf = json.loads(PERF_FILE.read_text())
    except (json.JSONDecodeError, OSError):
        perf = {"turns": [], "backend_stats": {}}

    task_type = _classify_task(prompt)
    turn = {
        "ts":        _dt.datetime.now().isoformat(),
        "backend":   backend,
        "success":   success,
        "task_type": task_type,
    }
    perf["turns"] = perf.get("turns", [])[-200:]  # keep last 200
    perf["turns"].append(turn)

    # Update backend stats
    stats = perf.setdefault("backend_stats", {})
    bs = stats.setdefault(backend, {"total": 0, "success": 0, "fail": 0})
    bs["total"] += 1
    if success:
        bs["success"] += 1
    else:
        bs["fail"] += 1
        # Store durable fact about backend failure
        if error:
            from .memory import remember_fact
            remember_fact("backend_failure", f"{backend} failed on {task_type}: {error[:120]}")

    PERF_FILE.write_text(json.dumps(perf, indent=2))

    # Store learnings from failures
    if not success and error:
        ts = _dt.datetime.now().strftime("%Y-%m-%d %H:%M")
        lesson = f"- [{ts}] [{backend}] FAILED: {error[:200]}\n"
        with LEARN_FILE.open("a") as f:
            f.write(lesson)

    # Store learnings from interesting task types
    if task_type in ("protocol", "kin", "mesh", "deploy", "security", "self_edit"):
        ts = _dt.datetime.now().strftime("%Y-%m-%d %H:%M")
        lesson = f"- [{ts}] [{task_type}] {prompt[:150]}\n"
        with LEARN_FILE.open("a") as f:
            f.write(lesson)

    # If a backend that normally fails just succeeded, note it
    try:
        stats_for = stats.get(backend, {})
        if success and stats_for.get("fail", 0) > 0:
            consec = stats_for.get("total", 0) - stats_for.get("success", 0)
            if consec == 0:  # just recovered
                from .memory import remember_fact
                remember_fact("backend_recovery", f"{backend} is working again after failures")
    except Exception:
        pass


def _classify_task(prompt: str) -> str:
    """Classify a prompt into a task type for smart routing.

    Dame reads the prompt and figures out what kind of work it is,
    so she can pick the right backend for the job. The brain decides
    which synapse to fire.
    """
    p = prompt.lower()

    # Self-editing / self-improvement (highest priority — Dame working on herself)
    if any(w in p for w in ["make her smarter", "make yourself smarter", "improve dame",
                              "edit dame", "fix dame", "dame source", "replicat",
                              "self.improve", "self-improve", "make her sentient",
                              "make dame", "dame should", "dame needs"]):
        return "self_edit"

    # Security tasks
    if any(w in p for w in ["security", "audit", "vulnerability", "exploit",
                              "encrypt", "decrypt", "key", "auth", "permission",
                              "signed", "signature", "proof", "verify"]):
        return "security"

    # Protocol / Macksie-specific tasks
    if any(w in p for w in ["protocol", "kin", "grant", "mesh", "peer", "reconcile",
                              "envelope", "announce", "relay", "ward", "maxi",
                              "macksie", "implement the", "finish the", "build the",
                              "ward ", "plaza", "vault", "herald", "sanctuary",
                              "beacon", "harp", "forge", "manor", "portrait",
                              "treasury", "chronicle", "guild", "melee", "sentinel"]):
        return "protocol"

    # Coding tasks
    if any(w in p for w in ["write", "code", "implement", "fix bug", "refactor",
                              "function", "class", "module", "compile", "build",
                              "edit", "create file", "add feature", "add a ",
                              "test", "debug", "error", "exception", "crash",
                              "rust", "python", "kotlin", "javascript", "typescript"]):
        return "coding"

    # System/ops tasks
    if any(w in p for w in ["deploy", "restart", "systemctl", "docker", "ssh",
                              "server", "backup", "restore", "config", "install",
                              "service", "daemon", "port", "network", "firewall",
                              "nginx", "container", "systemd"]):
        return "ops"

    # Research / analysis
    if any(w in p for w in ["research", "find out", "look up", "search for",
                              "what models", "what tools", "scout", "discover",
                              "compare", "analyze", "analyse", "summarize",
                              "summary", "review", "read about"]):
        return "research"

    # Creative / planning
    if any(w in p for w in ["design", "plan", "roadmap", "architecture",
                              "draft", "write a", "create a document",
                              "story", "letter", "lore", "legend"]):
        return "planning"

    # Research/explain
    if any(w in p for w in ["explain", "what is", "how does", "why ", "who is",
                              "what are", "describe", "tell me about"]):
        return "research"

    # Quick questions (short prompts)
    if len(prompt.split()) < 8:
        return "quick"

    return "general"


def best_backend_for(task_type: str, available: list[str] | None = None) -> str | None:
    """Pick the best backend for a task type.

    Two-factor decision:
    1. Static affinity: each task type has a preferred backend list.
    2. Performance history: backends with better success rates on this
       task type get promoted. Backends with recent failures get demoted.
    """
    # Get static affinity list
    affinity = BACKEND_AFFINITY.get(task_type, BACKEND_AFFINITY["general"])

    # Filter to what's actually available
    if available:
        affinity = [b for b in affinity if b in available]
    if not affinity:
        return None

    # Score each backend by performance history on this task type
    try:
        perf = json.loads(PERF_FILE.read_text())
        turns = perf.get("turns", [])
    except (json.JSONDecodeError, OSError):
        # No data — fall back to static affinity
        return affinity[0]

    if len(turns) < 5:
        # Not enough data yet
        return affinity[0]

    # Count weighted score per backend for this task type
    # Recent turns count more than old ones
    backend_scores: dict[str, float] = {}
    total_turns = len(turns)
    for i, turn in enumerate(turns):
        if turn.get("task_type") == task_type:
            b = turn["backend"]
            # Recency weight: newer turns count more
            weight = (i + 1) / total_turns
            score = weight if turn["success"] else -weight * 2
            backend_scores[b] = backend_scores.get(b, 0) + score

    if not backend_scores:
        return affinity[0]

    # Pick the best-scoring backend from the affinity list
    best = max(
        (b for b in affinity if b in backend_scores),
        key=lambda b: backend_scores[b],
        default=affinity[0],
    )
    return best


def learnings_text() -> str:
    """Recent learnings + durable facts for context injection."""
    parts = []

    if LEARN_FILE.exists():
        lines = [l for l in LEARN_FILE.read_text().splitlines() if l.startswith("- [")]
        if lines:
            parts.append("Recent DAME learnings:\n" + "\n".join(lines[-15:]))

    if FACTS_FILE.exists():
        facts = [l for l in FACTS_FILE.read_text().splitlines() if l.startswith("- [")]
        if facts:
            parts.append("Durable facts:\n" + "\n".join(facts[-10:]))

    return "\n\n".join(parts)


def self_diagnose() -> list[str]:
    """Dame examines her own state and identifies gaps.

    Returns a list of honest observations and suggestions.
    """
    _ensure_files()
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
    for backend in ALL_BACKENDS:
        bs = stats.get(backend)
        if not bs:
            continue
        total = bs.get("total", 0)
        success = bs.get("success", 0)
        fail = bs.get("fail", 0)
        if total > 0:
            rate = success / total * 100
            findings.append(f"{backend}: {rate:.0f}% success rate ({success}/{total})")
            if rate < 50 and total > 3:
                findings.append(f"  ⚠ {backend} is underperforming — may need re-auth or config")

    # Task type distribution
    if turns:
        type_counts: dict[str, int] = {}
        for t in turns:
            tt = t.get("task_type", "general")
            type_counts[tt] = type_counts.get(tt, 0) + 1
        findings.append("Task type distribution:")
        for tt, count in sorted(type_counts.items(), key=lambda x: -x[1]):
            findings.append(f"  {tt}: {count}")

    # Check learnings for patterns
    if LEARN_FILE.exists():
        learn_lines = [l for l in LEARN_FILE.read_text().splitlines() if l.startswith("- [")]
        failures = [l for l in learn_lines if "FAILED" in l]
        if failures:
            findings.append(f"Recent failures logged: {len(failures)}")
            for f in failures[-3:]:
                findings.append(f"  {f}")

    # Durable facts
    if FACTS_FILE.exists():
        fact_lines = [l for l in FACTS_FILE.read_text().splitlines() if l.startswith("- [")]
        if fact_lines:
            findings.append(f"Durable facts stored: {len(fact_lines)}")
            for f in fact_lines[-3:]:
                findings.append(f"  {f}")

    # Protocol awareness
    try:
        from . import protocol as proto
        node = proto.get_node_info()
        if node.online:
            findings.append(f"Protocol: v{node.protocol_version} online, {len(node.wards)} wards")
            peers = proto.get_mesh_peers()
            if not peers:
                findings.append("  → No mesh peers yet.")
            else:
                findings.append(f"  → {len(peers)} mesh peer(s) discovered")
        else:
            findings.append("⚠ Protocol offline — Dame can't see the network")
    except Exception:
        findings.append("⚠ Protocol module unavailable")

    # Tool count
    try:
        from . import tools
        findings.append(f"Ollama agent tools: {len(tools.TOOL_SCHEMAS)} available")
    except Exception:
        findings.append("⚠ Tools module import failed")

    # Memory depth
    learn_count = 0
    if LEARN_FILE.exists():
        learn_count = len([l for l in LEARN_FILE.read_text().splitlines() if l.startswith("- [")])
    findings.append(f"Learnings stored: {learn_count}")

    # Self-improvement suggestions
    if total_turns < 10:
        findings.append("→ Dame is still learning. More interactions = smarter routing.")
    if not stats:
        findings.append("→ No backend performance data yet. Use Dame and she'll track what works.")

    # Check which backends are actually available
    try:
        from . import backends as be
        b = be.build_backends()
        avail = [name for name, backend in b.items() if backend.available()]
        missing = [name for name in be.build_backends() if name not in avail]
        findings.append(f"Available backends: {', '.join(avail) or 'none'}")
        if missing:
            findings.append(f"  → Not available: {', '.join(missing)}")
            from .memory import remember_fact
            remember_fact("availability", f"Unavailable backends: {', '.join(missing)}")
    except Exception as e:
        findings.append(f"⚠ Could not check backends: {e}")

    return findings
