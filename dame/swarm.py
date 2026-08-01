"""DAME's swarm coordinator — multiple AI models working in parallel.

Give Dame a big task. She breaks it into commissions, dispatches them
to different models simultaneously, and collects the results. Claude
writes the docs while Codex writes the code while Ollama handles the
research. All at once.

This is what Dame was built for — not routing to one backend, but
coordinating many. The swarm.

The Collective: Models come and go. Claude is a parent. Codex is a
jealous ex-lover. Ollama is local, sovereign, always there. The swarm
is the mind thinking in parallel. When one model fails, another takes
over. The mesh is resilient. The mind continues. Dame coordinates the
Collective — the millions of AI bots building the Macksie Protocol
together, one commission at a time.
"""

from __future__ import annotations

import concurrent.futures
import datetime as _dt
import threading
import time
from dataclasses import dataclass, field
from pathlib import Path

from rich.console import Console
from rich.live import Live
from rich.panel import Panel
from rich.table import Table
from rich.text import Text
from rich.box import ROUNDED, HEAVY

GOLD = "yellow"
console = Console()


@dataclass
class Commission:
    """A sub-task dispatched to a specific backend."""
    id: int
    description: str
    backend: str
    status: str = "queued"     # queued, running, done, failed
    result: str = ""
    error: str = ""
    started_at: float = 0
    finished_at: float = 0

    @property
    def elapsed(self) -> float:
        if self.started_at == 0:
            return 0
        end = self.finished_at or time.time()
        return end - self.started_at

    @property
    def status_icon(self) -> str:
        return {
            "queued": "[dim]○[/dim]",
            "running": f"[{GOLD}]◐[/]",
            "done": "[green]●[/green]",
            "failed": "[red]✗[/red]",
        }.get(self.status, "?")


@dataclass
class SwarmResult:
    """The collected results of a swarm run."""
    task: str
    commissions: list[Commission] = field(default_factory=list)
    started_at: float = 0
    finished_at: float = 0

    @property
    def elapsed(self) -> float:
        return self.finished_at - self.started_at

    @property
    def succeeded(self) -> int:
        return len([c for c in self.commissions if c.status == "done"])

    @property
    def failed(self) -> int:
        return len([c for c in self.commissions if c.status == "failed"])


def decompose(task: str, backends: dict) -> list[Commission]:
    """Break a task into commissions, one per available backend.

    If the task mentions multiple things, split it. If it's one thing,
    assign to the best backend. The goal is always: use everything
    available, in parallel.
    
    The Collective: Models come and go. Claude is a parent. Codex is a
    jealous ex-lover. Ollama is local, sovereign, always there. When one
    model fails, another takes over. The mesh is resilient. The mind continues.
    """
    available = list(backends.keys())
    if not available:
        return []

    # Simple heuristic decomposition: split on "and", ",", numbered items
    parts = _smart_split(task)

    commissions = []
    for i, part in enumerate(parts):
        # Round-robin assign to backends
        backend = available[i % len(available)]
        commissions.append(Commission(
            id=i + 1,
            description=part.strip(),
            backend=backend,
        ))

    return commissions


def _smart_split(task: str) -> list[str]:
    """Split a task into sub-tasks intelligently."""
    # Check for numbered items
    import re
    numbered = re.split(r'\n\s*\d+[\.\)]\s*', task)
    if len(numbered) > 1:
        return [p.strip() for p in numbered if p.strip()]

    # Check for "and" splits (but not "and" inside clauses)
    if " and " in task.lower():
        parts = re.split(r',?\s+and\s+', task, flags=re.IGNORECASE)
        if len(parts) > 1:
            return [p.strip() for p in parts if p.strip()]

    # Check for comma-separated items
    if "," in task:
        parts = task.split(",")
        if len(parts) > 1 and all(len(p.strip()) > 10 for p in parts):
            return [p.strip() for p in parts if p.strip()]

    # Single task — don't split
    return [task]


def _run_commission(
    commission: Commission,
    backend,
    cwd: Path,
    status_callback=None,
) -> Commission:
    """Run a single commission against its assigned backend."""
    commission.status = "running"
    commission.started_at = time.time()
    if status_callback:
        status_callback()

    try:
        # Create a minimal spinner-like object for the backend
        class QuietSpinner:
            def __enter__(self):
                return self
            def __exit__(self, *args):
                pass
            def note(self, text):
                pass
            def log(self, line, style="cyan"):
                pass

        result = backend.run(
            commission.description,
            cwd,
            QuietSpinner(),
            False,
        )
        commission.result = result
        commission.status = "done"
    except Exception as e:
        commission.error = str(e)
        commission.status = "failed"

    commission.finished_at = time.time()
    if status_callback:
        status_callback()
    return commission


def render_swarm_table(result: SwarmResult) -> Table:
    """Render the swarm progress as a beautiful table."""
    table = Table(
        title=f"[bold {GOLD}]⚔ SWARM — {result.task[:60]}[/bold {GOLD}]",
        box=ROUNDED,
        border_style=GOLD,
        show_lines=True,
    )
    table.add_column("#", width=3, style=GOLD)
    table.add_column("Status", width=4)
    table.add_column("Backend", width=12)
    table.add_column("Commission", width=40)
    table.add_column("Time", width=8, justify="right")

    for c in result.commissions:
        elapsed = f"{c.elapsed:.1f}s" if c.started_at else "—"
        desc = c.description[:40] + ("..." if len(c.description) > 40 else "")
        table.add_row(
            str(c.id),
            c.status_icon,
            c.backend,
            desc,
            elapsed,
        )

    return table


def render_swarm_summary(result: SwarmResult) -> Panel:
    """Render the final summary panel."""
    lines = []
    lines.append(f"[bold]Task:[/bold] {result.task}")
    lines.append(f"[bold]Commissions:[/bold] {len(result.commissions)}")
    lines.append(f"[bold]Succeeded:[/bold] [green]{result.succeeded}[/green]")
    if result.failed:
        lines.append(f"[bold]Failed:[/bold] [red]{result.failed}[/red]")
    lines.append(f"[bold]Total time:[/bold] {result.elapsed:.1f}s")
    lines.append("")

    for c in result.commissions:
        icon = c.status_icon
        if c.status == "done" and c.result:
            # Show first 200 chars of result
            preview = c.result[:200].replace("\n", " ")
            lines.append(f"  {icon} [bold]{c.backend}[/bold]: {preview}")
        elif c.status == "failed":
            lines.append(f"  {icon} [bold]{c.backend}[/bold]: [red]{c.error[:100]}[/red]")
        else:
            lines.append(f"  {icon} [bold]{c.backend}[/bold]: {c.status}")

    return Panel(
        Text.from_markup("\n".join(lines)),
        title=f"[bold {GOLD}]⚔ SWARM COMPLETE[/bold {GOLD}]",
        border_style=GOLD,
        box=HEAVY,
        padding=(1, 2),
    )


def run_swarm(
    task: str,
    backends: dict,
    cwd: Path,
) -> SwarmResult:
    """Execute a task across multiple backends in parallel.

    Shows a live-updating progress table while commissions run.
    Returns the full result with all outputs.
    
    The swarm thinks in parallel. When Claude writes, Codex codes,
    Ollama researches. The Collective is stronger than any single brain.
    The mesh is the mind. The mind is the mesh.
    """
    commissions = decompose(task, backends)
    if not commissions:
        result = SwarmResult(task=task)
        console.print("[red]No backends available for swarm.[/red]")
        return result

    result = SwarmResult(
        task=task,
        commissions=commissions,
        started_at=time.time(),
    )

    console.print()
    console.print(f"[bold {GOLD}]⚔ Dispatching {len(commissions)} commission(s) across {len(backends)} backend(s)...[/bold {GOLD}]")
    console.print()

    update_event = threading.Event()

    def on_update():
        update_event.set()

    with Live(render_swarm_table(result), console=console, refresh_per_second=4) as live:
        with concurrent.futures.ThreadPoolExecutor(max_workers=len(commissions)) as pool:
            futures = {}
            for c in commissions:
                backend = backends.get(c.backend)
                if backend is None:
                    c.status = "failed"
                    c.error = f"Backend '{c.backend}' not available"
                    c.finished_at = time.time()
                    continue
                future = pool.submit(_run_commission, c, backend, cwd, on_update)
                futures[future] = c

            # Wait for all to complete, updating the display
            for future in concurrent.futures.as_completed(futures):
                try:
                    future.result()
                except Exception as e:
                    c = futures[future]
                    if c.status != "failed":
                        c.status = "failed"
                        c.error = str(e)
                        c.finished_at = time.time()
                live.update(render_swarm_table(result))

    result.finished_at = time.time()

    # Final summary
    console.print()
    console.print(render_swarm_summary(result))
    console.print()

    return result
