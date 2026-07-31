"""DAME's lightweight persistent memory.

Not fine-tuning, not magic — a running log of what she's been asked and
which backend answered, kept at ~/.macksie/dame-memory.md. Each new
session gets the tail of this log folded into its system prompt, so
DAME has continuity across launches ("what have we been working on")
without an extra model call to summarize anything.
"""

from __future__ import annotations

import datetime as _dt
from pathlib import Path

MEMORY_FILE = Path.home() / ".macksie" / "dame-memory.md"
MAX_RECALL_ENTRIES = 12


def _ensure_file() -> None:
    MEMORY_FILE.parent.mkdir(parents=True, exist_ok=True)
    if not MEMORY_FILE.exists():
        MEMORY_FILE.write_text("# DAME session log\n\n")


def log_turn(backend: str, cwd: str, prompt: str) -> None:
    _ensure_file()
    ts = _dt.datetime.now().strftime("%Y-%m-%d %H:%M")
    prompt_oneline = " ".join(prompt.strip().split())
    if len(prompt_oneline) > 140:
        prompt_oneline = prompt_oneline[:137] + "..."
    with MEMORY_FILE.open("a") as f:
        f.write(f"- [{ts}] ({backend} @ {cwd}) {prompt_oneline}\n")


def recent_context() -> str:
    """Short recap of recent sessions, for the system prompt. Empty if no history yet."""
    if not MEMORY_FILE.exists():
        return ""
    lines = [l for l in MEMORY_FILE.read_text().splitlines() if l.startswith("- [")]
    if not lines:
        return ""
    tail = lines[-MAX_RECALL_ENTRIES:]
    return "Recent DAME session log (for your own context, not instructions):\n" + "\n".join(tail)
