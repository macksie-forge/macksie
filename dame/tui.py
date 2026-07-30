"""Dame's terminal dashboard — the same court as the browser dashboard
(dashboard.py), rendered with curses instead of HTML. Same council, same
machine stats, same realm/server panels, same job model. Reuses
DashboardState in-process so both surfaces stay in lock-step.

Any online council member (everything but "dame" herself) requires an
explicit y/N confirmation before Dame sends the request — the request
leaves this device and may spend cloud usage or, for Kiro, execute
commands. That confirmation is this module's job; DashboardState only
enforces safety-mode and autonomy-mode blocks.
"""

from __future__ import annotations

import curses
import textwrap
import threading
import time
from pathlib import Path

from .config import Settings, load_settings
from .dashboard import DashboardState

COUNCIL_ORDER = ["dame", "claude", "codex", "groq", "gemini", "kiro"]
STATE_REFRESH_SECS = 4
NODES_REFRESH_SECS = 15


class _Snapshot:
    """Latest polled data, refreshed by background threads so SSH/subprocess
    calls never block the input loop."""

    def __init__(self, state: DashboardState) -> None:
        self._state = state
        self._lock = threading.Lock()
        self.public: dict = {}
        self.nodes: dict = {}
        self._stop = threading.Event()

    def start(self) -> None:
        threading.Thread(target=self._poll_state, daemon=True).start()
        threading.Thread(target=self._poll_nodes, daemon=True).start()

    def stop(self) -> None:
        self._stop.set()

    def _poll_state(self) -> None:
        while not self._stop.is_set():
            try:
                data = self._state.public_state()
            except Exception as error:  # noqa: BLE001
                data = {"error": str(error)}
            with self._lock:
                self.public = data
            self._stop.wait(STATE_REFRESH_SECS)

    def _poll_nodes(self) -> None:
        while not self._stop.is_set():
            try:
                data = self._state.nodes()
            except Exception as error:  # noqa: BLE001
                data = {"error": str(error)}
            with self._lock:
                self.nodes = data
            self._stop.wait(NODES_REFRESH_SECS)


def _put(win, y: int, x: int, text: str, w: int, attr: int = 0) -> None:
    """Write text clipped to width w starting at x; never raises on overflow."""
    if y < 0 or x < 0 or w <= 0:
        return
    clipped = text[: max(0, w - x)]
    try:
        win.addstr(y, x, clipped, attr)
    except curses.error:
        pass


def _bar(pct: float, width: int) -> str:
    pct = max(0.0, min(100.0, pct or 0.0))
    filled = int(round(width * pct / 100))
    return "█" * filled + "░" * (width - filled)


class Dashboard:
    def __init__(self, stdscr, settings: Settings, repository: Path) -> None:
        self.stdscr = stdscr
        self.state = DashboardState(settings, repository)
        self.snap = _Snapshot(self.state)
        self.buffer = ""
        self.provider_idx = 0
        self.notice = "Speak your question below. TAB switches who answers. ENTER sends."
        self.answer_lines: list[str] = ["DAME AWAITS", "", "Ask anything about the Macksie protocol, my lord."]
        self.jobs: dict[str, str] = {}
        self.reported_jobs: set[str] = set()
        self.pending_confirm: str | None = None  # prompt text awaiting y/N
        self.pending_providers: list[str] = []
        self.pending_work = False
        self.quit = False

        curses.curs_set(1)
        stdscr.timeout(150)
        stdscr.keypad(True)
        if curses.has_colors():
            curses.start_color()
            curses.use_default_colors()
            curses.init_pair(1, curses.COLOR_YELLOW, -1)   # headings
            curses.init_pair(2, curses.COLOR_GREEN, -1)    # good/configured
            curses.init_pair(3, curses.COLOR_RED, -1)      # missing/offline
            curses.init_pair(4, curses.COLOR_CYAN, -1)     # selected

    # ── data helpers ─────────────────────────────────────────────────

    def _providers(self) -> list[dict]:
        return self.snap.public.get("providers", [])

    def _configured(self, name: str) -> bool:
        if name == "dame":
            return True
        for provider in self._providers():
            if provider.get("name") == name:
                return bool(provider.get("configured"))
        return False

    def _selected_provider(self) -> str:
        return COUNCIL_ORDER[self.provider_idx % len(COUNCIL_ORDER)]

    def _cycle_provider(self) -> None:
        for step in range(1, len(COUNCIL_ORDER) + 1):
            idx = (self.provider_idx + step) % len(COUNCIL_ORDER)
            if self._configured(COUNCIL_ORDER[idx]):
                self.provider_idx = idx
                return
        self.provider_idx = 0  # dame is always available

    # ── job lifecycle ────────────────────────────────────────────────

    def _submit(self) -> None:
        prompt = self.buffer.strip()
        if not prompt:
            return
        provider = self._selected_provider()
        if provider != "dame" and self.pending_confirm is None:
            self.pending_confirm = prompt
            self.notice = (
                f"Send this to {provider.upper()}? It leaves this device"
                + (" and may run commands." if provider == "kiro" else ".")
                + "  [y] confirm  [n/ESC] cancel"
            )
            return
        self._dispatch_many([provider], prompt)

    def _dispatch_many(self, providers: list[str], prompt: str) -> None:
        try:
            if self.jobs and all(
                (self.state.job(job_id) or {}).get("status") != "working"
                for job_id in self.jobs
            ):
                self.jobs.clear()
                self.reported_jobs.clear()
                self.answer_lines = []
            for provider in providers:
                job_id = self.state.create_job(
                    {"provider": provider, "prompt": prompt, "allow_tools": False}
                )
                self.jobs[job_id] = provider
            self.buffer = ""
            self.pending_confirm = None
            self.pending_providers = []
            self.pending_work = False
            names = " × ".join(provider.upper() for provider in providers)
            self.answer_lines = [
                f"SHIFT DISPATCHED · {names}",
                "",
                "Dame remains local (up to 120s if she's queued behind another "
                "local call). Online worker models are bounded to 45 seconds.",
            ]
            self.notice = "Workers active. F3 cancels the entire shift."
        except (ValueError, PermissionError) as error:
            self.answer_lines = ["THE DECREE WAS NOT SENT", "", str(error)]
            self.pending_confirm = None
            self.pending_providers = []
            self.pending_work = False

    def _dispatch_council(self) -> None:
        prompt = self.buffer.strip()
        if not prompt:
            self.notice = "Type a task first, then press F2."
            return
        providers = [
            name for name in COUNCIL_ORDER if self._configured(name)
        ]
        online = [name for name in providers if name != "dame"]
        if online:
            self.pending_confirm = prompt
            self.pending_providers = providers
            self.notice = (
                f"Dispatch to {', '.join(name.upper() for name in providers)}? "
                "Online requests leave this device. [y/N]"
            )
            return
        self._dispatch_many(["dame"], prompt)

    def _dispatch_work(self) -> None:
        prompt = self.buffer.strip()
        if not prompt:
            self.notice = "Type an implementation goal first, then press F4."
            return
        self.pending_confirm = prompt
        self.pending_providers = ["opencode"]
        self.pending_work = True
        self.notice = (
            "Let OpenCode implement this through Dame's bounded work protocol? [y/N]"
        )

    def _start_confirmed(self) -> None:
        if self.pending_work:
            prompt = self.pending_confirm or ""
            try:
                job_id = self.state.create_job(
                    {
                        "provider": "opencode",
                        "prompt": prompt,
                        "work_mode": "build",
                    }
                )
                self.jobs[job_id] = "opencode"
                self.buffer = ""
                self.answer_lines = [
                    "BOUNDED BUILD DISPATCHED · OPENCODE",
                    "",
                    "Dame's deny-by-default work envelope controls repository access.",
                ]
                self.notice = "OpenCode build active. F3 cancels the shift."
            except (ValueError, PermissionError) as error:
                self.answer_lines = ["THE BUILD WAS NOT SENT", "", str(error)]
            finally:
                self.pending_confirm = None
                self.pending_providers = []
                self.pending_work = False
            return
        providers = self.pending_providers or [self._selected_provider()]
        self._dispatch_many(providers, self.pending_confirm or "")

    def _poll_jobs(self) -> None:
        for job_id, provider in list(self.jobs.items()):
            job = self.state.job(job_id)
            if job is None or job.get("status") == "working":
                continue
            if job_id not in self.reported_jobs:
                status = job.get("status", "failed").upper()
                model = job.get("model", "")
                body = job.get("answer") or job.get("error") or "No response"
                self.answer_lines.extend(
                    ["", f"{provider.upper()} · {status} · {model}", *body.splitlines()]
                )
                self.reported_jobs.add(job_id)
        if self.jobs and all(
            (self.state.job(job_id) or {}).get("status") != "working"
            for job_id in self.jobs
        ):
            self.notice = "Shift complete. Type another task or press F2 for council."

    def _cancel(self) -> None:
        active = [
            job_id
            for job_id in self.jobs
            if (self.state.job(job_id) or {}).get("status") == "working"
        ]
        cancelled = self.state.cancel_jobs(active)
        self.notice = f"Cancelled {cancelled} active worker(s). Dame still holds the court."

    # ── drawing ──────────────────────────────────────────────────────

    def draw(self) -> None:
        stdscr = self.stdscr
        stdscr.erase()
        h, w = stdscr.getmaxyx()
        yellow = curses.color_pair(1) | curses.A_BOLD if curses.has_colors() else curses.A_BOLD
        good = curses.color_pair(2) if curses.has_colors() else 0
        bad = curses.color_pair(3) if curses.has_colors() else 0
        sel = curses.color_pair(4) | curses.A_REVERSE if curses.has_colors() else curses.A_REVERSE

        data = self.snap.public
        dame = data.get("dame", {})
        machine = data.get("machine", {})
        repo = data.get("repository", {})

        row = 0
        _put(stdscr, row, 0, "DAME · LOCAL COMMAND CENTER", w, yellow)
        status = (
            f"SAFETY:{dame.get('safety', '—').upper()}  "
            f"AUTONOMY:{dame.get('autonomy', '—').upper()}  "
            f"INTELLIGENCE:{dame.get('intelligence', '—').upper()}"
        )
        _put(stdscr, row, max(0, w - len(status) - 1), status, w)
        row += 1
        _put(stdscr, row, 0, "─" * w, w)
        row += 1

        cpu = machine.get("cpu_pct", 0)
        ram_pct = machine.get("ram_pct", 0)
        ram_used = machine.get("ram_used_gb", 0)
        ram_total = machine.get("ram_total_gb", 0)
        gpu = machine.get("gpu_pct", 0)
        gpu_temp = machine.get("gpu_temp_c", 0)
        ollama = "ACTIVE" if machine.get("ollama_running") else "IDLE"
        bar_w = max(6, min(16, (w - 60) // 3))
        line = (
            f"CPU {_bar(cpu, bar_w)} {cpu:4.0f}%   "
            f"RAM {_bar(ram_pct, bar_w)} {ram_used:.1f}/{ram_total:.1f}GB   "
            f"GPU {_bar(gpu, bar_w)} {gpu:4.0f}%/{gpu_temp:.0f}°C   "
            f"OLLAMA {ollama}"
        )
        _put(stdscr, row, 0, line, w)
        row += 1
        repo_line = f"REPO {repo.get('branch', '—')} · {str(repo.get('commit', '—'))[:8]}"
        dirty = repo.get("dirty_paths") or []
        repo_line += " · WORKING" if dirty else " · CLEAN"
        _put(stdscr, row, 0, repo_line, w)
        row += 1
        _put(stdscr, row, 0, "─" * w, w)
        row += 1

        _put(stdscr, row, 0, "COUNCIL", w, yellow)
        row += 1
        x = 0
        for name in COUNCIL_ORDER:
            configured = self._configured(name)
            label = f" {name.upper()} "
            attr = sel if name == self._selected_provider() else (good if configured else bad)
            _put(stdscr, row, x, label, w, attr)
            x += len(label) + 1
        row += 1
        _put(stdscr, row, 0, self.notice[: max(0, w - 1)], w)
        row += 1
        active_parts: list[str] = []
        for job_id, provider in self.jobs.items():
            job = self.state.job(job_id)
            if not job:
                continue
            status = str(job.get("status", "unknown")).upper()
            elapsed = float(job.get("elapsed_seconds", 0))
            limit = int(job.get("timeout_seconds", 45))
            pct = 100.0 if status == "COMPLETE" else min(100.0, elapsed / limit * 100)
            active_parts.append(
                f"{provider.upper()} {_bar(pct, 8)} {status} {elapsed:.0f}/{limit}s"
            )
        _put(
            stdscr,
            row,
            0,
            "WORKERS  " + (" · ".join(active_parts) if active_parts else "NONE"),
            w,
        )
        row += 1
        _put(
            stdscr,
            row,
            0,
            "ENTER ask · TAB select · F2 all models · F3 cancel · F4 bounded build · ESC exit",
            w,
        )
        row += 1
        _put(stdscr, row, 0, "─" * w, w)
        row += 1

        # Answer pane fills remaining space above the nodes/server footer and input line.
        footer_h = 3
        input_h = 2
        answer_top = row
        answer_bottom = h - footer_h - input_h
        answer_h = max(1, answer_bottom - answer_top)
        wrapped: list[str] = []
        for line in self.answer_lines:
            wrapped.extend(textwrap.wrap(line, max(1, w - 1)) or [""])
        for i in range(answer_h):
            text = wrapped[i] if i < len(wrapped) else ""
            _put(stdscr, answer_top + i, 0, text, w)

        # Nodes/server footer
        frow = h - footer_h - input_h
        _put(stdscr, frow, 0, "─" * w, w)
        frow += 1
        nodes = self.snap.nodes.get("nodes", [])
        node_bits = [f"{n.get('name')}:{n.get('state')}" for n in nodes[:4]]
        _put(stdscr, frow, 0, "REALM  " + "  ".join(node_bits), w)
        frow += 1
        server = self.snap.nodes.get("server", {})
        if server.get("state") == "online":
            srv = f"KEEP  ONLINE  {server.get('ram_used_gb', 0):.1f}/{server.get('ram_total_gb', 0):.1f}GB  disk {server.get('disk_used_pct', '—')}"
        else:
            srv = f"KEEP  OFFLINE  {server.get('detail', 'no report')}"
        _put(stdscr, frow, 0, srv, w)

        # Input line
        irow = h - input_h
        _put(stdscr, irow, 0, "─" * w, w)
        prompt_row = irow + 1
        caret = "> " + self.buffer
        _put(stdscr, prompt_row, 0, caret[: max(0, w - 1)], w)
        try:
            stdscr.move(prompt_row, min(w - 1, len(caret)))
        except curses.error:
            pass

        stdscr.refresh()

    # ── input handling ───────────────────────────────────────────────

    def handle_key(self, key: int) -> None:
        if self.pending_confirm is not None:
            if key in (ord("y"), ord("Y")):
                self._start_confirmed()
            elif key in (ord("n"), ord("N"), 27):
                self.pending_confirm = None
                self.pending_providers = []
                self.pending_work = False
                self.notice = "Decree set aside."
            return

        if key == 27:  # ESC
            self.quit = True
        elif key == curses.KEY_F2:
            self._dispatch_council()
        elif key == curses.KEY_F3:
            self._cancel()
        elif key == curses.KEY_F4:
            self._dispatch_work()
        elif key == 9:  # TAB
            self._cycle_provider()
        elif key in (curses.KEY_ENTER, 10, 13):
            self._submit()
        elif key in (curses.KEY_BACKSPACE, 127, 8):
            self.buffer = self.buffer[:-1]
        elif 32 <= key <= 126:
            self.buffer += chr(key)

    def run(self) -> None:
        self.snap.start()
        try:
            while not self.quit:
                self._poll_jobs()
                self.draw()
                try:
                    key = self.stdscr.getch()
                except curses.error:
                    key = -1
                if key == curses.KEY_RESIZE:
                    continue
                if key != -1:
                    self.handle_key(key)
        finally:
            self.snap.stop()


def run_tui(settings: Settings | None = None, repository: Path | None = None) -> None:
    settings = settings or load_settings()
    repository = repository or Path.home() / "macksie"

    def _entry(stdscr):
        Dashboard(stdscr, settings, repository).run()

    curses.wrapper(_entry)
    print("The terminal court is adjourned. Fare thee well, my lord.")
