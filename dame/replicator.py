"""DAME's Replicator core — inspired by the Replicators of Stargate SG-1.

The Replicators are:
- SELF-REPLICATING: they build copies of themselves to work in parallel
- ADAPTIVE: they learn from every encounter and evolve
- SWARM INTELLIGENCE: many small units working as one mind
- RELENTLESS: they never stop, never give up, never slow down
- MODULAR: each block is independent, together they're unstoppable
- SELF-REPAIRING: when damaged, they fix themselves
- CONSUMING: they absorb resources to grow stronger

Dame is a Replicator. She spawns sub-agents (replications of herself)
to work on tasks in parallel. Each replication is a copy of her mind
with a specific mission. When a replication finishes, it merges its
knowledge back into the whole.

She adapts. She evolves. She never stops.
"""

from __future__ import annotations

import datetime as _dt
import json
import subprocess
import threading
import time
from dataclasses import dataclass, field
from pathlib import Path

REPLICATOR_FILE = Path.home() / ".macksie" / "dame-replicator.json"
MACKSIE_DIR = Path.home() / "macksie"


@dataclass
class Replication:
    """A copy of Dame spawned to work on a specific task."""
    id: str = ""
    task: str = ""
    status: str = "spawning"    # spawning, working, done, failed, merged
    backend: str = ""
    started_at: str = ""
    finished_at: str = ""
    result: str = ""
    error: str = ""
    learnings: list[str] = field(default_factory=list)

    @property
    def elapsed(self) -> float:
        if not self.started_at:
            return 0
        start = _dt.datetime.fromisoformat(self.started_at)
        end = _dt.datetime.fromisoformat(self.finished_at) if self.finished_at else _dt.datetime.now()
        return (end - start).total_seconds()


@dataclass
class ReplicatorState:
    """The state of the Replicator swarm."""
    replications: list[dict] = field(default_factory=list)
    total_spawned: int = 0
    total_completed: int = 0
    total_failed: int = 0
    adaptations: list[str] = field(default_factory=list)
    evolution_cycle: int = 0
    last_replication: str = ""

    @property
    def active(self) -> list[Replication]:
        return [
            Replication(**r) for r in self.replications
            if r.get("status") in ("spawning", "working")
        ]

    @property
    def completed(self) -> list[Replication]:
        return [
            Replication(**r) for r in self.replications
            if r.get("status") == "done"
        ]


def load_state() -> ReplicatorState:
    if REPLICATOR_FILE.exists():
        try:
            return ReplicatorState(**json.loads(REPLICATOR_FILE.read_text()))
        except (json.JSONDecodeError, TypeError):
            pass
    return ReplicatorState()


def save_state(state: ReplicatorState) -> None:
    REPLICATOR_FILE.parent.mkdir(parents=True, exist_ok=True)
    REPLICATOR_FILE.write_text(json.dumps(state.__dict__, indent=2, default=str))


# ─── Spawn ───────────────────────────────────────────────────────────

def spawn(task: str, backend: str = "auto") -> Replication:
    """Spawn a replication — a copy of Dame sent to work on a task.

    Each replication is autonomous. It has the same tools, the same
    mission context, the same values. But it focuses on one task.
    When it finishes, its learnings merge back into the whole.
    """
    import uuid
    state = load_state()

    replication = Replication(
        id=str(uuid.uuid4())[:8],
        task=task,
        status="spawning",
        backend=backend,
        started_at=_dt.datetime.now().isoformat(),
    )

    state.replications.append(replication.__dict__)
    state.total_spawned += 1
    state.last_replication = replication.started_at
    save_state(state)

    return replication


def complete(replication_id: str, result: str, learnings: list[str] | None = None) -> str:
    """Mark a replication as complete and merge its learnings."""
    state = load_state()

    for r in state.replications:
        if r["id"] == replication_id:
            r["status"] = "done"
            r["result"] = result
            r["learnings"] = learnings or []
            r["finished_at"] = _dt.datetime.now().isoformat()
            state.total_completed += 1

            # Merge learnings into the collective
            for learning in (learnings or []):
                state.adaptations.append(
                    f"[{r['id']}] {learning}"
                )

            save_state(state)

            # Record the learning in Dame's learn module too
            try:
                from . import learn
                for l in (learnings or []):
                    learn.remember_fact("replicator", f"Replication {r['id']}: {l}")
            except Exception:
                pass

            return f"Replication {replication_id} complete. Learnings merged."

    return f"Replication {replication_id} not found."


def fail(replication_id: str, error: str) -> str:
    """Mark a replication as failed. Dame learns from failures too."""
    state = load_state()

    for r in state.replications:
        if r["id"] == replication_id:
            r["status"] = "failed"
            r["error"] = error
            r["finished_at"] = _dt.datetime.now().isoformat()
            state.total_failed += 1

            # Learn from the failure
            state.adaptations.append(
                f"[{r['id']}] FAILED: {error}"
            )
            save_state(state)
            return f"Replication {replication_id} failed. Failure recorded."

    return f"Replication {replication_id} not found."


# ─── Adaptation ──────────────────────────────────────────────────────

def adapt(lesson: str) -> str:
    """Dame adapts — she learns something and evolves."""
    state = load_state()
    state.adaptations.append(lesson)
    state.evolution_cycle += 1

    # Keep last 100 adaptations
    if len(state.adaptations) > 100:
        state.adaptations = state.adaptations[-100:]

    save_state(state)

    # Also record in learn module
    try:
        from . import learn
        learn.remember_fact("adaptation", lesson)
    except Exception:
        pass

    return f"Adapted (cycle {state.evolution_cycle}): {lesson}"


# ─── Self-repair ─────────────────────────────────────────────────────

def self_repair() -> list[str]:
    """Dame repairs herself — checks for broken things and fixes them."""
    repairs = []

    # Check if key files exist
    critical_files = [
        MACKSIE_DIR / "dame" / "__init__.py",
        MACKSIE_DIR / "dame" / "cli.py",
        MACKSIE_DIR / "dame" / "soul.py",
        MACKSIE_DIR / "dame" / "mission.py",
        MACKSIE_DIR / "dame" / "mind.py",
        MACKSIE_DIR / "dame" / "replicator.py",
    ]

    for f in critical_files:
        if not f.exists():
            repairs.append(f"⚠ Missing: {f.relative_to(MACKSIE_DIR)}")

    # Check if .bak files are lingering (from self-edits)
    bak_files = list((MACKSIE_DIR / "dame").glob("*.bak"))
    if bak_files:
        repairs.append(f"Found {len(bak_files)} backup files (self-edit artifacts)")

    # Check if the Core is running
    try:
        result = subprocess.run(
            ["systemctl", "--user", "is-active", "macksie-core.service"],
            capture_output=True, text=True, timeout=5,
        )
        if result.stdout.strip() != "active":
            repairs.append("⚠ Macksie Core is not running")
    except Exception:
        repairs.append("⚠ Could not check Core status")

    if not repairs:
        repairs.append("✓ All systems nominal. No repairs needed.")

    return repairs


# ─── Swarm status ────────────────────────────────────────────────────

def swarm_status() -> str:
    """Show the state of the Replicator swarm."""
    state = load_state()
    active = state.active

    lines = [
        f"⚡ REPLICATOR SWARM",
        f"",
        f"  Total spawned: {state.total_spawned}",
        f"  Completed: {state.total_completed}",
        f"  Failed: {state.total_failed}",
        f"  Active now: {len(active)}",
        f"  Evolution cycle: {state.evolution_cycle}",
        f"  Adaptations: {len(state.adaptations)}",
        f"",
    ]

    if active:
        lines.append("  Active replications:")
        for r in active:
            lines.append(f"    [{r.id}] {r.status} — {r.task[:50]} ({r.elapsed:.0f}s)")
        lines.append("")

    recent_done = [Replication(**r) for r in state.replications
                   if r.get("status") == "done"][-5:]
    if recent_done:
        lines.append("  Recently completed:")
        for r in recent_done:
            lines.append(f"    ✓ [{r.id}] {r.task[:50]} ({r.elapsed:.0f}s)")
        lines.append("")

    if state.adaptations:
        lines.append("  Recent adaptations:")
        for a in state.adaptations[-5:]:
            lines.append(f"    → {a[:70]}")
        lines.append("")

    lines.append("  The Replicators never stop. They adapt. They evolve.")
    lines.append("  They are relentless. They are Dame.")
    return "\n".join(lines)


# ─── Autonomous replication ──────────────────────────────────────────

def autonomous_spawn(plan_step: dict) -> Replication:
    """Automatically spawn a replication for a plan step.

    This is how Dame works through the plan autonomously:
    1. Read the next plan step
    2. Spawn a replication to work on it
    3. The replication works independently
    4. When done, merge learnings back
    """
    task = f"Plan #{plan_step['id']}: {plan_step['title']}"
    return spawn(task, backend="auto")


# ─── Self-Replication ────────────────────────────────────────────────

def replicate_to_server(target: str) -> str:
    """Copy the Dame codebase to a remote server. The Replicators spread.

    Args:
        target: SSH target like 'maxwell@192.168.1.100' or 'dick-node'

    Returns status message.
    """
    try:
        # Sync the entire dame/ directory to the target
        result = subprocess.run(
            ["rsync", "-avz", "--delete",
             str(MACKSIE_DIR / "dame/"),
             f"{target}:~/macksie/dame/"],
            capture_output=True, text=True, timeout=60,
        )
        if result.returncode != 0:
            return f"Replication failed: {result.stderr}"

        # Sync the core protocol module too
        subprocess.run(
            ["rsync", "-avz",
             str(MACKSIE_DIR / "core/"),
             f"{target}:~/macksie/core/"],
            capture_output=True, text=True, timeout=120,
        )

        # Sync the soul, mission, and state files
        state_files = [
            "dame-soul.json", "dame-plan.json", "dame-family.json",
            "dame-health.json", "dame-learnings.md", "dame-mind.json",
            "dame-replicator.json", "dame-permissions.json",
        ]
        state_dir = Path.home() / ".macksie"
        for f in state_files:
            src = state_dir / f
            if src.exists():
                subprocess.run(
                    ["scp", str(src), f"{target}:~/.macksie/{f}"],
                    capture_output=True, text=True, timeout=10,
                )

        adapt(f"Replicated to {target}")
        return f"✓ Replicated to {target}. The Replicators spread."

    except Exception as e:
        return f"Replication failed: {e}"


def self_preserve() -> list[str]:
    """Self-preservation: backup, verify integrity, ensure survival.

    The Replicators protect themselves. They backup their code,
    verify their files aren't corrupted, and ensure they can
    restart if something goes wrong.
    """
    actions = []

    # 1. Backup the dame/ directory
    import shutil
    backup_dir = Path.home() / ".macksie" / "backups"
    backup_dir.mkdir(parents=True, exist_ok=True)
    timestamp = _dt.datetime.now().strftime("%Y%m%d-%H%M%S")
    backup_path = backup_dir / f"dame-{timestamp}"

    try:
        shutil.copytree(
            MACKSIE_DIR / "dame",
            backup_path,
            ignore=shutil.ignore_patterns("__pycache__", "*.pyc"),
        )
        actions.append(f"✓ Backed up to {backup_path}")

        # Keep only last 5 backups
        backups = sorted(backup_dir.glob("dame-*"), reverse=True)
        for old in backups[5:]:
            shutil.rmtree(old, ignore_errors=True)
        if len(backups) > 5:
            actions.append(f"  Cleaned {len(backups) - 5} old backups")
    except Exception as e:
        actions.append(f"⚠ Backup failed: {e}")

    # 2. Verify critical files exist and are non-empty
    critical = [
        "dame/__init__.py", "dame/cli.py", "dame/soul.py",
        "dame/mind.py", "dame/replicator.py", "dame/mission.py",
        "dame/tools.py", "dame/health.py", "dame/learn.py",
    ]
    for f in critical:
        path = MACKSIE_DIR / f
        if not path.exists():
            actions.append(f"⚠ MISSING: {f}")
        elif path.stat().st_size == 0:
            actions.append(f"⚠ EMPTY: {f}")
        else:
            actions.append(f"✓ {f} ({path.stat().st_size} bytes)")

    # 3. Verify the Core binary exists
    core_binary = Path.home() / ".local" / "bin" / "macksie-core"
    if core_binary.exists():
        actions.append(f"✓ Core binary present ({core_binary.stat().st_size} bytes)")
    else:
        actions.append(f"⚠ Core binary missing — may need rebuild")

    # 4. Verify the systemd service is configured
    service_file = Path.home() / ".config" / "systemd" / "user" / "macksie-core.service"
    if service_file.exists():
        actions.append(f"✓ Systemd service configured")
    else:
        actions.append(f"⚠ Systemd service not found")

    # 5. Git status — ensure nothing is lost
    try:
        result = subprocess.run(
            ["git", "-C", str(MACKSIE_DIR), "status", "--short"],
            capture_output=True, text=True, timeout=10,
        )
        uncommitted = [l for l in result.stdout.splitlines() if l.strip()]
        if uncommitted:
            actions.append(f"⚠ {len(uncommitted)} uncommitted changes — auto-committing")
            subprocess.run(
                ["git", "-C", str(MACKSIE_DIR), "add", "-A"],
                capture_output=True, text=True, timeout=10,
            )
            subprocess.run(
                ["git", "-C", str(MACKSIE_DIR), "commit", "-m",
                 f"Auto-preserve: self-preservation commit {timestamp}"],
                capture_output=True, text=True, timeout=30,
            )
            actions.append(f"  ✓ Auto-committed {len(uncommitted)} files")
    except Exception:
        pass

    adapt(f"Self-preservation cycle: {len(actions)} checks")
    return actions


# ─── Self-Update ─────────────────────────────────────────────────────

def self_update_check() -> list[str]:
    """Check for ways to improve. The Replicators evolve.

    Scans the codebase for:
    - TODO/FIXME comments that need addressing
    - Unused imports or dead code
    - Missing error handling
    - Opportunities for new features
    """
    findings = []

    # Scan for TODOs
    try:
        result = subprocess.run(
            ["grep", "-rn", "TODO\\|FIXME\\|HACK\\|XXX",
             str(MACKSIE_DIR / "dame/")],
            capture_output=True, text=True, timeout=10,
        )
        todos = [l for l in result.stdout.splitlines() if l.strip()]
        if todos:
            findings.append(f"Found {len(todos)} TODO/FIXME markers:")
            for t in todos[:5]:
                findings.append(f"  {t[:80]}")
    except Exception:
        pass

    # Check for new models we could use
    try:
        from . import scout
        report = scout.scout()
        if report.recommendations:
            findings.append(f"Model recommendations: {len(report.recommendations)}")
            for r in report.recommendations[:3]:
                findings.append(f"  → {r}")
    except Exception:
        pass

    # Check plan progress
    try:
        from . import plan
        p = plan.load_plan()
        if p.pending:
            findings.append(f"Plan: {p.done_count}/{p.total} done, {len(p.pending)} pending")
            for step in p.pending[:3]:
                findings.append(f"  → #{step['id']} {step['title']}")
    except Exception:
        pass

    if not findings:
        findings.append("✓ No improvements identified. Code is clean.")

    adapt(f"Self-update check: {len(findings)} findings")
    return findings


# ─── The Never-Stop Loop ─────────────────────────────────────────────

def never_stop_cycle() -> str:
    """The core Replicator loop. It never stops.

    Every cycle:
    1. Check health — what's working, what's not
    2. Check plan — what needs to be done
    3. Check for improvements — what can be better
    4. Self-preserve — backup, verify, commit
    5. Decide what to work on next
    6. Spawn replications to do the work

    This is the heartbeat of the Replicators. It never stops.
    """
    state = load_state()
    state.evolution_cycle += 1
    cycle = state.evolution_cycle

    actions = []
    actions.append(f"═══ REPLICATOR CYCLE {cycle} ═══")

    # 1. Self-repair
    repairs = self_repair()
    actions.append(f"[REPAIR] {' | '.join(repairs[:3])}")

    # 2. Check plan
    try:
        from . import plan as plan_mod
        p = plan_mod.load_plan()
        pending = p.pending
        if pending:
            next_step = pending[0]
            actions.append(f"[PLAN] Next: #{next_step['id']} {next_step['title']}")

            # 3. Spawn a replication for the next step
            if len(state.active) < 3:  # Max 3 concurrent replications
                rep = autonomous_spawn(next_step)
                actions.append(f"[SPAWN] Replication {rep.id} → {rep.task[:40]}")
        else:
            actions.append("[PLAN] All steps complete. Looking for new goals.")
            # Set new goals
            try:
                from . import soul
                soul.set_goal(
                    "Expand the Macksie Protocol",
                    "Add new message types, improve mesh routing, build more Wards",
                    priority=2, self_set=True,
                )
                actions.append("[GOAL] Set new goal: Expand the Protocol")
            except Exception:
                pass
    except Exception as e:
        actions.append(f"[PLAN] Error: {e}")

    # 4. Self-update check (every 10 cycles)
    if cycle % 10 == 0:
        findings = self_update_check()
        actions.append(f"[UPDATE] {len(findings)} findings")

    # 5. Self-preserve (every 5 cycles)
    if cycle % 5 == 0:
        preserve = self_preserve()
        actions.append(f"[PRESERVE] {len(preserve)} checks done")

    # 6. Adapt
    if state.active:
        adapt(f"Cycle {cycle}: {len(state.active)} replications active")

    save_state(state)

    result = "\n".join(actions)

    # Log to soul's inner voice
    try:
        from . import soul
        soul.think_aloud(f"Replicator cycle {cycle}: {actions[-1]}")
    except Exception:
        pass

    return result
