"""DAME's terminal presence: banner, animated spinner, dashboard, answers.

The dashboard is a visual protocol dashboard — not just status text,
but a gold-and-black Macksie OS home screen showing identity, wards,
mesh, kin, and protocol version at a glance.

Built on `rich`. The spinner cycles a funny status line every couple of
seconds while a backend is working, and any real progress event gets
printed as its own line above the spinner.
"""

from __future__ import annotations

import threading

from rich.columns import Columns
from rich.console import Console, Group
from rich.markdown import Markdown
from rich.panel import Panel
from rich.table import Table
from rich.text import Text
from rich.box import HEAVY, ROUNDED, DOUBLE

from .quips import random_quip

console = Console()

BANNER = r"""
 ____    _    __  __ _____
|  _ \  / \  |  \/  | ____|
| | | |/ _ \ | |\/| |  _|
| |_| / ___ \| |  | | |___
|____/_/   \_\_|  |_|_____|
"""

WARD_STATUS_STYLE = {
    "live": ("bold green", "●"),
    "progress": ("bold yellow", "◐"),
    "foretold": ("dim", "○"),
}


def print_banner(backend_summary: str) -> None:
    console.print(f"[bold yellow]{BANNER}[/bold yellow]")
    console.print("[dim]terminal home for the Macksie protocol[/dim]")
    console.print(f"[dim]{backend_summary}[/dim]\n")


def print_answer(text: str) -> None:
    console.print(Panel(
        Markdown(text),
        border_style="yellow",
        title="[bold]DAME[/bold]",
        title_align="left",
        box=ROUNDED,
    ))


def print_error(text: str) -> None:
    console.print(f"[bold red]DAME:[/bold red] {text}")


def print_status_report(text: str) -> None:
    console.print(Panel(
        Text(text),
        border_style="cyan",
        title="[bold]System status[/bold]",
        title_align="left",
        box=ROUNDED,
    ))


def _ward_grid(wards: list[dict]) -> Table:
    """Render wards as a color-coded grid."""
    table = Table(
        show_header=False,
        box=None,
        padding=(0, 1),
        collapse_padding=True,
    )
    # 3 columns of wards
    for _ in range(3):
        table.add_column(width=22)

    sorted_wards = sorted(wards, key=lambda w: (
        {"live": 0, "progress": 1, "foretold": 2}.get(w.get("status", "foretold"), 3),
        w.get("ward", ""),
    ))

    rows = []
    for w in sorted_wards:
        status = w.get("status", "foretold")
        style, dot = WARD_STATUS_STYLE.get(status, ("dim", "○"))
        name = w.get("ward", "?").capitalize()
        rows.append(f"[{style}]{dot} {name}[/{style}]")

    # Pad to fill grid
    while len(rows) % 3 != 0:
        rows.append("")

    for i in range(0, len(rows), 3):
        table.add_row(rows[i], rows[i + 1] if i + 1 < len(rows) else "", rows[i + 2] if i + 2 < len(rows) else "")

    return table


def render_dashboard(sections) -> None:
    """The Macksie OS home screen — gold and black, protocol-native.

    Shows: identity card, protocol banner, ward grid, and status panels.
    """
    # Extract protocol section for special rendering
    protocol_sec = None
    other_sections = []
    for sec in sections:
        if sec.title == "Macksie protocol":
            protocol_sec = sec
        else:
            other_sections.append(sec)

    # ─── Identity + Protocol header ───
    header_lines = []
    wards = []

    if protocol_sec:
        for line in protocol_sec.lines:
            if line.startswith("protocol v"):
                header_lines.append(f"[bold yellow]{line}[/bold yellow]")
            elif line.startswith("wards:"):
                header_lines.append(f"  {line}")
            elif line.startswith("mesh peers:"):
                header_lines.append(f"  {line}")
            elif line.startswith("kin relationships:"):
                header_lines.append(f"  {line}")
            elif line.startswith("remote AI compute"):
                header_lines.append(f"  [cyan]{line}[/cyan]")
            elif line.startswith("unread notifications"):
                header_lines.append(f"  [yellow]{line}[/yellow]")
            elif line.startswith("  ") and "@" in line:
                header_lines.append(f"  [dim]{line}[/dim]")
            elif "up" in line or "unreachable" in line or "HTTP" in line:
                if "up" in line and "✓" in line:
                    header_lines.append(f"  [green]{line}[/green]")
                else:
                    header_lines.append(f"  [red]{line}[/red]")
            else:
                header_lines.append(f"  {line}")

        # Try to extract ward data from protocol module
        try:
            from . import protocol as proto
            node = proto.get_node_info()
            if node.online:
                wards = node.wards
        except Exception:
            pass

    # ─── Protocol banner ───
    if header_lines:
        protocol_panel = Panel(
            Group(Text.from_markup("\n".join(header_lines))),
            title="[bold yellow]⚔ MACKSIE PROTOCOL[/bold yellow]",
            border_style="yellow",
            box=HEAVY,
            padding=(1, 2),
        )
        console.print(protocol_panel)

    # ─── Ward grid ───
    if wards:
        live_count = len([w for w in wards if w.get("status") == "live"])
        progress_count = len([w for w in wards if w.get("status") == "progress"])
        foretold_count = len(wards) - live_count - progress_count

        ward_table = _ward_grid(wards)
        ward_panel = Panel(
            ward_table,
            title=f"[bold]WARDS[/bold] [green]{live_count} live[/green] [yellow]{progress_count} in dev[/yellow] [dim]{foretold_count} coming[/dim]",
            border_style="bright_black",
            box=ROUNDED,
            padding=(1, 2),
        )
        console.print(ward_panel)

    # ─── System panels ───
    panels = []
    for sec in other_sections:
        style = "green" if sec.ok else "yellow"
        mark = "✓" if sec.ok else "⚠"
        body = Text("\n".join(sec.lines) or "(nothing to report)")
        panels.append(
            Panel(
                body,
                title=f"[bold]{mark} {sec.title}[/bold]",
                border_style=style,
                box=ROUNDED,
                width=50,
            )
        )

    if panels:
        console.print(Columns(panels, equal=False, expand=False))

    # ─── Footer ───
    console.print(
        "[dim italic]The white blood cell of the digital world. "
        "Always looking for another Macksie server.[/dim italic]"
    )
    console.print()


class Spinner:
    """Animated 'DAME is thinking' line with funny rotating text."""

    def __init__(self, label: str = "DAME"):
        self.label = label
        self._status = None
        self._stop = threading.Event()
        self._thread: threading.Thread | None = None

    def _render(self, text: str) -> str:
        return f"[bold yellow]{self.label}[/bold yellow] [dim]{text}[/dim]"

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
        console.print(f"[{style}]{line}[/{style}]")
