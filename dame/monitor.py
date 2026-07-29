"""Dame Monitor — live CPU, RAM, and GPU stats for the terminal.

Two modes:
  dame watch          — opens a live updating stats panel in your terminal
  dame watch --once   — print one snapshot and exit (used as a status header)

Uses only psutil (already available) + nvidia-smi subprocess for GPU.
No extra dependencies required.
"""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
import time
from dataclasses import dataclass

try:
    import psutil
    PSUTIL_OK = True
except ImportError:
    PSUTIL_OK = False


# ---------------------------------------------------------------------------
# Stats collection
# ---------------------------------------------------------------------------

@dataclass
class Stats:
    cpu_pct: float
    ram_used_gb: float
    ram_total_gb: float
    ram_pct: float
    gpu_name: str
    gpu_pct: float
    gpu_mem_used_mb: float
    gpu_mem_total_mb: float
    gpu_temp_c: float
    ollama_running: bool
    timestamp: str


def _nvidia_smi() -> dict[str, float | str]:
    """Query GPU stats via nvidia-smi. Returns empty dict on failure."""
    binary = shutil.which("nvidia-smi")
    if not binary:
        return {}
    try:
        result = subprocess.run(
            [
                binary,
                "--query-gpu=name,utilization.gpu,memory.used,memory.total,temperature.gpu",
                "--format=csv,noheader,nounits",
            ],
            text=True,
            capture_output=True,
            timeout=5,
            check=False,
        )
        if result.returncode != 0:
            return {}
        line = result.stdout.strip().splitlines()[0]
        parts = [p.strip() for p in line.split(",")]
        if len(parts) < 5:
            return {}
        return {
            "name": parts[0],
            "pct": float(parts[1]),
            "mem_used": float(parts[2]),
            "mem_total": float(parts[3]),
            "temp": float(parts[4]),
        }
    except (OSError, ValueError, subprocess.SubprocessError):
        return {}


def _ollama_running() -> bool:
    """Check if any ollama process is actively doing inference."""
    try:
        result = subprocess.run(
            ["ollama", "ps"],
            text=True, capture_output=True, timeout=3, check=False,
        )
        lines = result.stdout.strip().splitlines()
        # First line is header; if there are more lines, models are loaded
        return result.returncode == 0 and len(lines) > 1
    except (OSError, subprocess.SubprocessError):
        return False


def collect() -> Stats:
    now = time.strftime("%H:%M:%S")

    if PSUTIL_OK:
        cpu = psutil.cpu_percent(interval=0.1)
        mem = psutil.virtual_memory()
        ram_used = mem.used / 1024 ** 3
        ram_total = mem.total / 1024 ** 3
        ram_pct = mem.percent
    else:
        cpu = 0.0
        ram_used = ram_total = ram_pct = 0.0

    gpu = _nvidia_smi()
    ollama = _ollama_running()

    return Stats(
        cpu_pct=cpu,
        ram_used_gb=ram_used,
        ram_total_gb=ram_total,
        ram_pct=ram_pct,
        gpu_name=gpu.get("name", "N/A"),
        gpu_pct=gpu.get("pct", 0.0),
        gpu_mem_used_mb=gpu.get("mem_used", 0.0),
        gpu_mem_total_mb=gpu.get("mem_total", 0.0),
        gpu_temp_c=gpu.get("temp", 0.0),
        ollama_running=ollama,
        timestamp=now,
    )


# ---------------------------------------------------------------------------
# Rendering
# ---------------------------------------------------------------------------

BAR_WIDTH = 20


def _bar(pct: float, width: int = BAR_WIDTH) -> str:
    filled = int(pct / 100 * width)
    filled = max(0, min(width, filled))
    empty = width - filled
    # Color: green < 60%, yellow < 85%, red >= 85%
    if pct < 60:
        color = "\033[32m"   # green
    elif pct < 85:
        color = "\033[33m"   # yellow
    else:
        color = "\033[31m"   # red
    reset = "\033[0m"
    return f"{color}{'█' * filled}{'░' * empty}{reset}"


def _mem_bar(used: float, total: float, width: int = BAR_WIDTH) -> str:
    pct = (used / total * 100) if total > 0 else 0
    return _bar(pct, width)


def render_compact(s: Stats) -> str:
    """One-line compact summary for inline use."""
    gpu_str = f"GPU {s.gpu_pct:.0f}% {s.gpu_mem_used_mb/1024:.1f}/{s.gpu_mem_total_mb/1024:.1f}GB {s.gpu_temp_c:.0f}°C" if s.gpu_name != "N/A" else "GPU N/A"
    ollama_str = " [Ollama active]" if s.ollama_running else ""
    return (
        f"[{s.timestamp}] "
        f"CPU {s.cpu_pct:.0f}%  "
        f"RAM {s.ram_used_gb:.1f}/{s.ram_total_gb:.1f}GB ({s.ram_pct:.0f}%)  "
        f"{gpu_str}{ollama_str}"
    )


def render_panel(s: Stats) -> str:
    """Multi-line panel for dame watch mode."""
    gpu_available = s.gpu_name != "N/A"
    gpu_mem_pct = (s.gpu_mem_used_mb / s.gpu_mem_total_mb * 100) if s.gpu_mem_total_mb > 0 else 0

    yellow = "\033[33m"
    cyan = "\033[36m"
    bold = "\033[1m"
    reset = "\033[0m"
    dim = "\033[2m"

    ollama_indicator = f"  {yellow}⚡ Ollama active{reset}" if s.ollama_running else f"  {dim}○ Ollama idle{reset}"

    lines = [
        f"{bold}{cyan}Dame Watch{reset}  {dim}{s.timestamp}{reset}{ollama_indicator}",
        f"{'─' * 50}",
        f"  CPU   {_bar(s.cpu_pct)}  {s.cpu_pct:5.1f}%",
        f"  RAM   {_mem_bar(s.ram_used_gb, s.ram_total_gb)}  {s.ram_used_gb:.1f}/{s.ram_total_gb:.1f} GB ({s.ram_pct:.0f}%)",
    ]

    if gpu_available:
        lines += [
            f"{'─' * 50}",
            f"  {dim}{s.gpu_name}{reset}",
            f"  GPU   {_bar(s.gpu_pct)}  {s.gpu_pct:5.1f}%",
            f"  VRAM  {_bar(gpu_mem_pct)}  {s.gpu_mem_used_mb/1024:.1f}/{s.gpu_mem_total_mb/1024:.1f} GB",
            f"  Temp  {s.gpu_temp_c:.0f}°C",
        ]
    else:
        lines.append(f"  GPU   not available")

    lines.append(f"{'─' * 50}")
    lines.append(f"  {dim}Ctrl+C to exit{reset}")
    return "\n".join(lines)


# ---------------------------------------------------------------------------
# Watch loop
# ---------------------------------------------------------------------------

def watch_loop(interval: float = 1.0) -> None:
    """Continuously refresh stats in the terminal."""
    if not PSUTIL_OK:
        print("psutil is not installed. Run: pip install psutil", file=sys.stderr)
        return

    # Hide cursor
    print("\033[?25l", end="", flush=True)
    try:
        # Count lines in panel so we can move cursor back up
        first = True
        line_count = 0
        while True:
            s = collect()
            panel = render_panel(s)
            lines = panel.splitlines()

            if not first:
                # Move cursor up and clear lines
                print(f"\033[{line_count}A\033[J", end="", flush=True)
            else:
                first = False

            print(panel, flush=True)
            line_count = len(lines)
            time.sleep(interval)
    except KeyboardInterrupt:
        print()
    finally:
        # Restore cursor
        print("\033[?25h", end="", flush=True)


def print_once() -> None:
    """Print a single stats snapshot and exit."""
    if not PSUTIL_OK:
        return
    s = collect()
    print(render_compact(s))


def open_watch_window() -> bool:
    """Try to open dame watch in a new terminal window/tab.
    Returns True if launched successfully.
    """
    dame_bin = shutil.which("dame")
    if not dame_bin:
        return False

    # Try Konsole (KDE), then gnome-terminal, then xterm
    terminals = [
        (["konsole", "--new-tab", "-e", dame_bin, "watch"], "konsole"),
        (["gnome-terminal", "--", dame_bin, "watch"], "gnome-terminal"),
        (["xterm", "-e", dame_bin, "watch"], "xterm"),
        (["kitty", dame_bin, "watch"], "kitty"),
        (["alacritty", "-e", dame_bin, "watch"], "alacritty"),
        (["wezterm", "start", dame_bin, "watch"], "wezterm"),
    ]

    for cmd, term in terminals:
        if shutil.which(term):
            try:
                subprocess.Popen(
                    cmd,
                    start_new_session=True,
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                )
                return True
            except OSError:
                continue
    return False
