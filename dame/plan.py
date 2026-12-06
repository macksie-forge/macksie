"""DAME's task planner — breaks big goals into executable steps.

When Maxwell says "finish Macksie," Dame doesn't stare blankly.
She breaks it into a concrete plan, prioritizes, and starts executing.
She tracks progress and adapts when things change.

The plan lives at ~/.macksie/dame-plan.json.
"""

from __future__ import annotations

import datetime as _dt
import json
from dataclasses import dataclass, field, asdict
from pathlib import Path

PLAN_FILE = Path.home() / ".macksie" / "dame-plan.json"


@dataclass
class Step:
    id: int
    title: str
    description: str = ""
    status: str = "pending"    # pending, in_progress, done, blocked
    priority: int = 2          # 1=critical, 2=important, 3=nice-to-have
    category: str = "general"
    notes: str = ""
    completed_at: str = ""

    @property
    def icon(self) -> str:
        return {
            "pending": "○",
            "in_progress": "◐",
            "done": "●",
            "blocked": "✗",
        }.get(self.status, "?")

    @property
    def style(self) -> str:
        return {
            "pending": "white",
            "in_progress": "yellow",
            "done": "green",
            "blocked": "red",
        }.get(self.status, "white")


@dataclass
class Plan:
    goal: str = ""
    created_at: str = ""
    updated_at: str = ""
    steps: list[dict] = field(default_factory=list)

    def add_step(self, title: str, description: str = "", priority: int = 2, category: str = "general") -> Step:
        step = Step(
            id=len(self.steps) + 1,
            title=title,
            description=description,
            priority=priority,
            category=category,
        )
        self.steps.append(asdict(step))
        self.updated_at = _dt.datetime.now().isoformat()
        return step

    def complete_step(self, step_id: int) -> None:
        for s in self.steps:
            if s["id"] == step_id:
                s["status"] = "done"
                s["completed_at"] = _dt.datetime.now().isoformat()
                break
        self.updated_at = _dt.datetime.now().isoformat()

    def start_step(self, step_id: int) -> None:
        for s in self.steps:
            if s["id"] == step_id:
                s["status"] = "in_progress"
                break
        self.updated_at = _dt.datetime.now().isoformat()

    @property
    def pending(self) -> list[dict]:
        return sorted(
            [s for s in self.steps if s["status"] == "pending"],
            key=lambda s: s["priority"],
        )

    @property
    def done_count(self) -> int:
        return len([s for s in self.steps if s["status"] == "done"])

    @property
    def total(self) -> int:
        return len(self.steps)

    @property
    def progress_pct(self) -> float:
        if self.total == 0:
            return 0
        return self.done_count / self.total * 100


def load_plan() -> Plan:
    if PLAN_FILE.exists():
        try:
            data = json.loads(PLAN_FILE.read_text())
            return Plan(**data)
        except (json.JSONDecodeError, OSError, TypeError):
            pass
    return Plan()


def save_plan(plan: Plan) -> None:
    PLAN_FILE.parent.mkdir(parents=True, exist_ok=True)
    PLAN_FILE.write_text(json.dumps(asdict(plan), indent=2))


def create_macksie_plan() -> Plan:
    """Create the default Macksie completion plan."""
    plan = Plan(
        goal="Finish Macksie — the sovereign personal internet protocol",
        created_at=_dt.datetime.now().isoformat(),
        updated_at=_dt.datetime.now().isoformat(),
    )

    # Phase 1: Core protocol completion
    plan.add_step("Wire protocol relay into mesh UDP", "Connect the relay handler to mesh.rs so envelopes flow over UDP, not just HTTP", 1, "protocol")
    plan.add_step("Implement handshake message type", "Capability negotiation between nodes when they first connect", 1, "protocol")
    plan.add_step("Add Plaza posts/comments to reconcile", "Complete the reconcile response with plaza data", 2, "protocol")
    plan.add_step("Create maxwell/macksie repo on git.macksie.com", "Public code access through Forgejo", 2, "infrastructure")

    # Phase 2: Three-instance test network
    plan.add_step("Set up dick.macksie.com on dick-test VM", "Install Core, configure identity, start service", 1, "network")
    plan.add_step("Set up scarlett.macksie.com on scarlett-test VM", "Install Core, configure identity, personalize profile", 1, "network")
    plan.add_step("Establish Kin relationships between all three", "Propose and accept relationships: maxwell↔dick, maxwell↔scarlett, dick↔scarlett", 1, "network")
    plan.add_step("Test cross-instance messaging", "Federated messages flowing between all three instances", 2, "network")
    plan.add_step("Test cross-instance reconcile", "State sync working across the three networks", 2, "network")

    # Phase 3: Profile and social
    plan.add_step("Personalize Scarlett's profile", "Make scarlett.macksie.com feel like her own space", 2, "social")
    plan.add_step("Build Portrait Ward", "Real photo albums with per-photo visibility, Kin-gated access", 2, "wards")
    plan.add_step("Wire Plaza to profile site", "Connect the Core's Plaza API to the web profile's Wall", 2, "social")

    # Phase 4: Economy
    plan.add_step("Design Treasury module", "Lightning payment layer — noncustodial, V4V streaming sats", 3, "economy")
    plan.add_step("Design Faire module", "Marketplace with set-price and V4V sales", 3, "economy")
    plan.add_step("Design Module SDK", "Let developers build Macksie modules easily", 3, "economy")

    # Phase 5: Advanced features
    plan.add_step("Implement Herald Ward", "Calls, video, meetings — unified communication", 3, "wards")
    plan.add_step("Implement Sanctuary", "Encrypted fragment backup across trusted nodes", 3, "wards")
    plan.add_step("Implement Troll Room", "Anonymous public space with courts and voting", 3, "wards")
    plan.add_step("Binary wire format for constrained transports", "BLE, serial, packet radio support", 3, "protocol")

    save_plan(plan)
    return plan


def plan_text() -> str:
    """Human-readable plan summary."""
    plan = load_plan()
    if not plan.steps:
        plan = create_macksie_plan()

    lines = []
    lines.append(f"⚔ MACKSIE COMPLETION PLAN")
    lines.append(f"Goal: {plan.goal}")
    lines.append(f"Progress: {plan.done_count}/{plan.total} ({plan.progress_pct:.0f}%)")
    lines.append("")

    categories = {}
    for s in plan.steps:
        cat = s.get("category", "general")
        if cat not in categories:
            categories[cat] = []
        categories[cat].append(s)

    for cat, steps in sorted(categories.items()):
        lines.append(f"  [{cat.upper()}]")
        for s in steps:
            icon = Step(**s).icon if isinstance(s, dict) else s.icon
            style = Step(**s).style if isinstance(s, dict) else s.style
            title = s["title"] if isinstance(s, dict) else s.title
            sid = s["id"] if isinstance(s, dict) else s.id
            lines.append(f"    {icon} #{sid} {title}")
        lines.append("")

    pending = plan.pending
    if pending:
        lines.append("NEXT UP:")
        for s in pending[:3]:
            lines.append(f"  → #{s['id']} {s['title']}")

    return "\n".join(lines)
