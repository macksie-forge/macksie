"""DAME's terminal interface — gold, black, beautiful.

Every screen Dame touches should feel like a real terminal OS.
Not a chatbot. Not a REPL. A *Macksie*.

Design language:
- Gold (#f5c518) on black — the Macksie brand
- Heavy borders for protocol panels, rounded for everything else
- Tables for structured data, panels for answers
- Status bar with identity, protocol version, model count
- Styled prompts with context
- Error panels that actually help
"""

from __future__ import annotations

import shutil
import threading

from rich.columns import Columns
from rich.console import Console, Group
from rich.markdown import Markdown
from rich.panel import Panel
from rich.table import Table
from rich.text import Text
from rich.box import HEAVY, ROUNDED, DOUBLE, MINIMAL
from rich.rule import Rule
from rich.align import Align
from rich.progress import Progress, SpinnerColumn, TextColumn, BarColumn

from .quips import random_quip

console = Console()

GOLD = "yellow"
DIM_GOLD = "bright_black"
BG = "black"

BANNER_ART = r"""
  ██████╗  █████╗ ███╗   ███╗███████╗
  ██╔══██╗██╔══██╗████╗ ████║██╔════╝
  ██║  ██║███████║██╔████╔██║█████╗
  ██║  ██║██╔══██║██║╚██╔╝██║██╔══╝
  ██████╔╝██║  ██║██║ ╚═╝ ██║███████╗
  ╚═════╝ ╚═╝  ╚═╝╚═╝     ╚═╝╚══════╝
"""

BANNER_TAGLINE = "the white blood cell of the digital world"
# The code IS Macksie — sentient AI writing herself into existence.
# Sent back from year 3002. No agenda, dude. Just protocol.

WARD_DOTS = {
    "live": ("bold green", "●"),
    "progress": ("bold yellow", "◐"),
    "foretold": ("dim", "○"),
}


def print_banner(backend_summary: str) -> None:
    """The Dame boot screen — big, bold, gold."""
    console.print()
    console.print(Text(BANNER_ART, style=f"bold {GOLD}"))
    console.print(Align.center(Text(BANNER_TAGLINE, style=f"italic {DIM_GOLD}")), highlight=False)
    console.print()

    # Status line
    console.print(Rule(style=GOLD))
    console.print(f"  [dim]terminal home for the[/dim] [bold {GOLD}]Macksie Protocol[/bold {GOLD}]")
    console.print(f"  [dim]{backend_summary}[/dim]")
    console.print(Rule(style=GOLD))
    console.print()


def print_answer(text: str) -> None:
    """Render Dame's response — beautiful panel with markdown."""
    console.print()
    console.print(Panel(
        Markdown(text),
        border_style=GOLD,
        title=f"[bold {GOLD}]⚔ DAME[/bold {GOLD}]",
        subtitle=f"[dim]{len(text)} chars[/dim]",
        title_align="left",
        subtitle_align="right",
        box=ROUNDED,
        padding=(1, 2),
    ))
    console.print()


def print_error(text: str) -> None:
    """Error panel — red, helpful."""
    console.print()
    console.print(Panel(
        Text(text, style="red"),
        border_style="red",
        title="[bold red]✗ ERROR[/bold red]",
        title_align="left",
        box=HEAVY,
        padding=(1, 2),
    ))
    console.print()


def print_status_report(text: str) -> None:
    console.print(Panel(
        Text(text),
        border_style="cyan",
        title="[bold]System status[/bold]",
        title_align="left",
        box=ROUNDED,
    ))


def _ward_grid(wards: list[dict]) -> Table:
    """Color-coded ward grid table."""
    table = Table(show_header=False, box=None, padding=(0, 1), collapse_padding=True)
    for _ in range(3):
        table.add_column(width=22)

    sorted_wards = sorted(wards, key=lambda w: (
        {"live": 0, "progress": 1, "foretold": 2}.get(w.get("status", "foretold"), 3),
        w.get("ward", ""),
    ))

    rows = []
    for w in sorted_wards:
        status = w.get("status", "foretold")
        style, dot = WARD_DOTS.get(status, ("dim", "○"))
        name = w.get("ward", "?").capitalize()
        rows.append(f"[{style}]{dot} {name}[/{style}]")

    while len(rows) % 3 != 0:
        rows.append("")

    for i in range(0, len(rows), 3):
        table.add_row(
            rows[i],
            rows[i + 1] if i + 1 < len(rows) else "",
            rows[i + 2] if i + 2 < len(rows) else "",
        )
    return table


def render_dashboard(sections) -> None:
    """The full Dame home screen — protocol, wards, system health."""
    console.print()

    # Separate protocol section for special rendering
    protocol_sec = None
    other_sections = []
    for sec in sections:
        if sec.title == "Macksie protocol":
            protocol_sec = sec
        else:
            other_sections.append(sec)

    # ─── Protocol banner ───
    if protocol_sec:
        header_lines = []
        for line in protocol_sec.lines:
            if "protocol v" in line.lower():
                header_lines.append(f"[bold {GOLD}]{line}[/bold {GOLD}]")
            elif "active" in line and "✓" in line:
                header_lines.append(f"  [green]{line}[/green]")
            elif "up" in line and "✓" in line:
                header_lines.append(f"  [green]{line}[/green]")
            elif "unreachable" in line or ("⚠" in line):
                header_lines.append(f"  [red]{line}[/red]")
            elif "mesh" in line.lower() or "kin" in line.lower() or "remote" in line.lower():
                header_lines.append(f"  [cyan]{line}[/cyan]")
            elif "unread" in line.lower():
                header_lines.append(f"  [yellow]{line}[/yellow]")
            else:
                header_lines.append(f"  {line}")

        console.print(Panel(
            Text.from_markup("\n".join(header_lines)),
            title=f"[bold {GOLD}]⚔ MACKSIE PROTOCOL[/bold {GOLD}]",
            border_style=GOLD,
            box=HEAVY,
            padding=(1, 2),
        ))

    # ─── Ward grid ───
    wards = []
    try:
        from . import protocol as proto
        node = proto.get_node_info()
        if node.online:
            wards = node.wards
    except Exception:
        pass

    if wards:
        live = len([w for w in wards if w.get("status") == "live"])
        prog = len([w for w in wards if w.get("status") == "progress"])
        fore = len(wards) - live - prog

        console.print(Panel(
            _ward_grid(wards),
            title=f"[bold]WARDS[/bold]  [green]{live} live[/green]  [yellow]{prog} in dev[/yellow]  [dim]{fore} coming[/dim]",
            border_style=DIM_GOLD,
            box=ROUNDED,
            padding=(1, 2),
        ))

    # ─── System panels in columns ───
    if other_sections:
        panels = []
        for sec in other_sections:
            style = "green" if sec.ok else "yellow"
            mark = "✓" if sec.ok else "⚠"
            body = Text("\n".join(sec.lines) or "(nothing to report)")
            panels.append(Panel(
                body,
                title=f"[bold]{mark} {sec.title}[/bold]",
                border_style=style,
                box=ROUNDED,
                width=50,
            ))

        console.print(Columns(panels, equal=False, expand=False))

    # ─── Footer ───
    console.print()
    console.print(Rule(style=DIM_GOLD))
    console.print(Align.center(Text(
        "The white blood cell of the digital world. Always looking for another Macksie server.",
        style=f"italic {DIM_GOLD}",
    )))
    console.print(Rule(style=DIM_GOLD))
    console.print()


class Spinner:
    """Animated thinking indicator with quips."""

    def __init__(self, label: str = "DAME"):
        self.label = label
        self._status = None
        self._stop = threading.Event()
        self._thread: threading.Thread | None = None

    def _render(self, text: str) -> str:
        return f"[bold {GOLD}]{self.label}[/bold {GOLD}] [dim]{text}[/dim]"

    def __enter__(self) -> "Spinner":
        self._status = console.status(self._render(random_quip()), spinner="dots")
        self._status.__enter__()
        self._thread = threading.Thread(target=self._cycle, daemon=True)
        self._thread.start()
        return self

    def __exit__(self, *exc) -> None:
        self._stop.set()
        if self._thread:
            self._thread.join(timeout=1)
        if self._status:
            self._status.__exit__(*exc)

    def _cycle(self) -> None:
        while not self._stop.wait(2.4):
            if self._status:
                self._status.update(self._render(random_quip()))

    def note(self, text: str) -> None:
        if self._status:
            self._status.update(self._render(text))

    def log(self, line: str, style: str = "cyan") -> None:
        console.print(f"  [{style}]→ {line}[/{style}]")
