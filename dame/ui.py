"""DAME's terminal presence: banner, animated spinner, progress log, answers.

Built on `rich`. The spinner cycles a funny status line every couple of
seconds while a backend is working, and any real progress event (a file
being read/edited, a command being run) gets printed as its own line
above the spinner without disturbing the animation — same trick Claude
Code and friends use so waiting doesn't feel like a black box.
"""

from __future__ import annotations

import threading

from rich.columns import Columns
from rich.console import Console
from rich.markdown import Markdown
from rich.panel import Panel
from rich.text import Text

from .quips import random_quip

console = Console()

BANNER = r"""
 ____    _    __  __ _____
|  _ \  / \  |  \/  | ____|
| | | |/ _ \ | |\/| |  _|
| |_| / ___ \| |  | | |___
|____/_/   \_\_|  |_|_____|
"""


def print_banner(backend_summary: str) -> None:
    console.print(f"[bold yellow]{BANNER}[/bold yellow]")
    console.print("[dim]terminal home for the Macksie protocol[/dim]")
    console.print(f"[dim]{backend_summary}[/dim]\n")


def print_answer(text: str) -> None:
    console.print(Panel(Markdown(text), border_style="yellow", title="[bold]DAME[/bold]", title_align="left"))


def print_error(text: str) -> None:
    console.print(f"[bold red]DAME:[/bold red] {text}")


def print_status_report(text: str) -> None:
    console.print(Panel(Text(text), border_style="cyan", title="[bold]System status[/bold]", title_align="left"))


def render_dashboard(sections) -> None:
    """The 'terminal OS' home screen: one bordered panel per status section,
    laid out in a grid, colored by whether that section is clean or flagged."""
    panels = []
    for sec in sections:
        style = "green" if sec.ok else "yellow"
        mark = "OK" if sec.ok else "!!"
        body = Text("\n".join(sec.lines) or "(nothing to report)")
        panels.append(
            Panel(body, title=f"[bold]{mark} {sec.title}[/bold]", border_style=style, width=76)
        )
    console.print(Columns(panels, equal=False, expand=False))
    console.print()


class Spinner:
    """Animated 'DAME is thinking' line with funny rotating text.

    Use as a context manager. Call .log(line) for real progress events
    (tool calls, file edits) — they print above the spinner cleanly.
    """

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
        """Update the spinner's own text to something specific, e.g. a tool name."""
        if self._status:
            self._status.update(self._render(text))

    def log(self, line: str, style: str = "cyan") -> None:
        """Print a real progress line above the spinner."""
        console.print(f"[{style}]{line}[/{style}]")
