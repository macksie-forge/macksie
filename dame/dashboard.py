"""Dame's private localhost command dashboard."""

from __future__ import annotations

import errno
import json
import os
import secrets
import subprocess
import threading
import time
import uuid
import webbrowser
from dataclasses import asdict
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any
from urllib.parse import urlparse

from .config import Settings, load_settings
from .evidence import inspect_repository
from .agent import run_agent
from .health import PROBEABLE_PROVIDERS, check_all
from .kingdom import inspect as inspect_kingdom
from .monitor import collect
from .providers import (
    ask_claude_cli,
    ask_codex_read_only,
    cancel_active_provider_processes,
    ask_gemini_llm,
    ask_groq,
    ask_kiro_cli,
    ask_local,
    registry,
)
from .vision import context_block
from .work_protocol import create_envelope as create_work_envelope
from .work_protocol import execute as execute_work

DASHBOARD_HOST = "127.0.0.1"
DASHBOARD_PORT = 7373
ASSET_ROOT = Path(__file__).with_name("dashboard")
ONLINE_PROVIDERS = {"claude", "codex", "kiro", "groq", "gemini", "opencode"}
MAX_PROMPT_CHARS = 20_000
DASHBOARD_JOB_TIMEOUT = 45
# The local model costs no quota — waiting longer for it is free. This
# desktop's Ollama is VRAM-constrained to one concurrent request (`ollama
# ps` shows `-np 1`), so a second local call queues behind whatever's
# already running; a 45s deadline shared with online providers was firing
# spuriously on nothing more than ordinary contention (reproduced live:
# `dame`'s bare TUI shift failed with "timed out" while another local
# call was in flight, even though the model itself answers in ~3s once
# it actually gets a turn).
DASHBOARD_LOCAL_TIMEOUT = 120
DASHBOARD_BUILD_TIMEOUT = 120
# Dame's own agent loop bounds itself (12 steps, 60s per run/delegate), so
# this is a display timeout for the dashboard's elapsed/timeout meter, not
# an enforced cutoff on the background thread.
DASHBOARD_AGENT_TIMEOUT = 300


class DashboardState:
    def __init__(self, settings: Settings, repository: Path) -> None:
        self.settings = settings
        self.repository = repository
        self.token = secrets.token_urlsafe(32)
        self.jobs: dict[str, dict[str, Any]] = {}
        self.jobs_lock = threading.Lock()
        self.cached_nodes: tuple[float, list[dict[str, str]]] = (0.0, [])
        self.cached_server: tuple[float, dict[str, Any]] = (0.0, {})

    def public_state(self) -> dict[str, Any]:
        stats = collect()
        evidence = inspect_repository(self.repository)
        return {
            "dame": {
                "safety": self.settings.safety,
                "autonomy": self.settings.autonomy,
                "intelligence": self.settings.intelligence,
            },
            "machine": {
                "cpu_pct": stats.cpu_pct,
                "ram_used_gb": stats.ram_used_gb,
                "ram_total_gb": stats.ram_total_gb,
                "ram_pct": stats.ram_pct,
                "gpu_name": stats.gpu_name,
                "gpu_pct": stats.gpu_pct,
                "gpu_mem_used_mb": stats.gpu_mem_used_mb,
                "gpu_mem_total_mb": stats.gpu_mem_total_mb,
                "gpu_temp_c": stats.gpu_temp_c,
                "ollama_running": stats.ollama_running,
            },
            "providers": [asdict(provider) for provider in registry(self.settings.intelligence)],
            "repository": {
                "branch": evidence.branch,
                "commit": evidence.commit,
                "dirty_paths": list(evidence.changed_paths),
                "components": list(evidence.components),
            },
        }

    def nodes(self) -> dict[str, Any]:
        now = time.monotonic()
        timestamp, cached = self.cached_nodes
        if now - timestamp > 15:
            cached = [asdict(check) for check in inspect_kingdom()]
            self.cached_nodes = (now, cached)
        return {"nodes": cached, "server": self.server_stats()}

    def server_stats(self) -> dict[str, Any]:
        now = time.monotonic()
        timestamp, cached = self.cached_server
        if now - timestamp <= 20:
            return cached
        host = os.environ.get("DAME_KINGDOM_SSH", "macksie-server")
        command = (
            "awk '{print $1}' /proc/uptime; "
            "awk '/MemTotal/{t=$2}/MemAvailable/{a=$2}END{print t,a}' /proc/meminfo; "
            "awk '{print $1,$2,$3}' /proc/loadavg; df -Pk / | tail -1"
        )
        try:
            result = subprocess.run(
                ["ssh", host, command],
                text=True,
                capture_output=True,
                timeout=8,
                check=False,
            )
            lines = result.stdout.strip().splitlines()
            if result.returncode != 0 or len(lines) < 4:
                raise OSError(result.stderr.strip() or "server snapshot unavailable")
            total_kb, available_kb = (int(value) for value in lines[1].split())
            disk = lines[3].split()
            cached = {
                "state": "online",
                "label": "Macksie Server",
                "uptime_seconds": int(float(lines[0])),
                "ram_used_gb": (total_kb - available_kb) / 1024 / 1024,
                "ram_total_gb": total_kb / 1024 / 1024,
                "load": [float(value) for value in lines[2].split()],
                "disk_used_pct": disk[4] if len(disk) >= 5 else "unknown",
            }
        except (OSError, ValueError, subprocess.SubprocessError) as error:
            cached = {"state": "offline", "label": "Macksie Server", "detail": str(error)}
        self.cached_server = (now, cached)
        return cached

    def check_health(self) -> dict[str, Any]:
        """Actually ping every probeable provider right now and report the
        real result — separate from `public_state()`'s `configured` flag,
        which only means the CLI is installed, not that it can answer.
        Deliberately only runs when a lord explicitly asks (POST, token
        required) rather than on the dashboard's normal poll cycle, since
        probing costs real quota on every online provider.
        """
        results = check_all(PROBEABLE_PROVIDERS)
        return {
            "results": [
                {
                    "name": result.name,
                    "status": result.status,
                    "detail": result.detail,
                    "model": result.model,
                }
                for result in results
            ]
        }

    def create_job(self, payload: dict[str, Any]) -> str:
        provider = str(payload.get("provider", "")).lower()
        prompt = str(payload.get("prompt", "")).strip()
        allow_tools = bool(payload.get("allow_tools", False))
        work_mode = str(payload.get("work_mode", "")).lower()
        if provider not in {"dame", "agent", *ONLINE_PROVIDERS}:
            raise ValueError("Unknown council member")
        if not prompt or len(prompt) > MAX_PROMPT_CHARS:
            raise ValueError("Prompt must contain 1 to 20,000 characters")
        if provider in ONLINE_PROVIDERS and self.settings.safety == "safe":
            raise PermissionError("Safe mode keeps this request on the workstation")
        if allow_tools and provider != "kiro":
            raise ValueError("This tool switch applies only to Kiro shifts")
        if allow_tools and self.settings.autonomy == "advise":
            raise PermissionError("Advise authority does not permit tool-enabled shifts")
        if work_mode:
            if provider != "opencode" or work_mode not in {"plan", "build", "review"}:
                raise ValueError("Work mode requires OpenCode plan, build, or review")
            if self.settings.autonomy == "advise":
                raise PermissionError("Advise authority does not permit implementation")
        job_id = uuid.uuid4().hex
        with self.jobs_lock:
            self.jobs[job_id] = {
                "id": job_id, "provider": provider, "status": "working",
                "answer": "", "model": "", "error": "",
                "started_at": time.monotonic(), "finished_at": None,
                "timeout_seconds": (
                    DASHBOARD_BUILD_TIMEOUT
                    if provider == "opencode"
                    else DASHBOARD_AGENT_TIMEOUT
                    if provider == "agent"
                    else DASHBOARD_LOCAL_TIMEOUT
                    if provider == "dame"
                    else DASHBOARD_JOB_TIMEOUT
                ),
            }
        threading.Thread(
            target=self._run_job,
            args=(job_id, provider, prompt, allow_tools, work_mode),
            daemon=True,
        ).start()
        return job_id

    def _run_job(
        self,
        job_id: str,
        provider: str,
        prompt: str,
        allow_tools: bool,
        work_mode: str,
    ) -> None:
        try:
            envelope = (
                f"{context_block()}\n\nDASHBOARD REQUEST FROM MAXWELL\n{prompt}\n\n"
                "Return a direct answer and distinguish completed work from advice."
            )
            if provider == "opencode":
                envelope = create_work_envelope(
                    prompt,
                    self.repository,
                    mode=work_mode or "plan",
                )
                answer, model = execute_work(
                    envelope, timeout=DASHBOARD_BUILD_TIMEOUT
                )
            elif provider == "dame":
                answer, model = ask_local(
                    prompt,
                    mode=self.settings.intelligence,
                    timeout=DASHBOARD_LOCAL_TIMEOUT,
                )
            elif provider == "agent":
                answer = run_agent(prompt, self.settings, repo_root=self.repository)
                model = "dame agent (tool loop)"
            elif provider == "claude":
                answer, model = ask_claude_cli(
                    envelope, timeout=DASHBOARD_JOB_TIMEOUT
                )
            elif provider == "codex":
                answer, model = ask_codex_read_only(
                    envelope, timeout=DASHBOARD_JOB_TIMEOUT
                )
            elif provider == "groq":
                answer, model = ask_groq(
                    envelope, timeout=DASHBOARD_JOB_TIMEOUT
                )
            elif provider == "gemini":
                answer, model = ask_gemini_llm(
                    envelope, timeout=DASHBOARD_JOB_TIMEOUT
                )
            else:
                answer, model = ask_kiro_cli(
                    envelope,
                    allow_tools=allow_tools,
                    timeout=DASHBOARD_JOB_TIMEOUT,
                )
            failed = "request failed:" in answer.lower()
            update = {
                "status": "failed" if failed else "complete",
                "answer": "" if failed else answer,
                "model": model,
                "error": answer if failed else "",
                "finished_at": time.monotonic(),
            }
        except Exception as error:  # noqa: BLE001
            update = {
                "status": "failed",
                "error": str(error),
                "finished_at": time.monotonic(),
            }
        with self.jobs_lock:
            if self.jobs[job_id]["status"] == "working":
                self.jobs[job_id].update(update)

    def job(self, job_id: str) -> dict[str, Any] | None:
        with self.jobs_lock:
            job = self.jobs.get(job_id)
            if not job:
                return None
            result = dict(job)
            finished = result.get("finished_at") or time.monotonic()
            result["elapsed_seconds"] = max(
                0.0, finished - result["started_at"]
            )
            return result

    def cancel_jobs(self, job_ids: list[str] | None = None) -> int:
        """Cancel dashboard work and terminate its active CLI process groups."""

        targets = set(job_ids) if job_ids is not None else None
        cancelled = 0
        now = time.monotonic()
        with self.jobs_lock:
            for job_id, job in self.jobs.items():
                if targets is not None and job_id not in targets:
                    continue
                if job["status"] != "working":
                    continue
                job.update(
                    status="cancelled",
                    error="Cancelled by Maxwell",
                    finished_at=now,
                )
                cancelled += 1
        cancel_active_provider_processes()
        return cancelled


def handler_factory(state: DashboardState) -> type[BaseHTTPRequestHandler]:
    class DashboardHandler(BaseHTTPRequestHandler):
        server_version = "DameDashboard/0.1"

        def log_message(self, _format: str, *_args: object) -> None:
            return

        def _json(self, value: Any, status: HTTPStatus = HTTPStatus.OK) -> None:
            body = json.dumps(value).encode()
            self.send_response(status)
            self.send_header("Content-Type", "application/json; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.send_header("X-Content-Type-Options", "nosniff")
            self.end_headers()
            try:
                self.wfile.write(body)
            except BrokenPipeError:
                return

        def _asset(self, name: str, content_type: str) -> None:
            body = (ASSET_ROOT / name).read_bytes()
            if name == "index.html":
                body = body.replace(b"__DAME_TOKEN__", state.token.encode())
            self.send_response(HTTPStatus.OK)
            self.send_header("Content-Type", content_type)
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.send_header(
                "Content-Security-Policy",
                "default-src 'self'; style-src 'self'; script-src 'self'; "
                "img-src 'self' data:; connect-src 'self'; frame-ancestors 'none'",
            )
            self.send_header("X-Frame-Options", "DENY")
            self.send_header("X-Content-Type-Options", "nosniff")
            self.end_headers()
            try:
                self.wfile.write(body)
            except BrokenPipeError:
                return

        def do_GET(self) -> None:  # noqa: N802
            path = urlparse(self.path).path
            try:
                if path == "/":
                    self._asset("index.html", "text/html; charset=utf-8")
                elif path == "/styles.css":
                    self._asset("styles.css", "text/css; charset=utf-8")
                elif path == "/app.js":
                    self._asset("app.js", "text/javascript; charset=utf-8")
                elif path == "/api/state":
                    self._json(state.public_state())
                elif path == "/api/nodes":
                    self._json(state.nodes())
                elif path.startswith("/api/jobs/"):
                    job = state.job(path.rsplit("/", 1)[-1])
                    self._json(
                        job or {"error": "Unknown job"},
                        HTTPStatus.OK if job else HTTPStatus.NOT_FOUND,
                    )
                else:
                    self._json({"error": "Not found"}, HTTPStatus.NOT_FOUND)
            except Exception as error:  # noqa: BLE001
                self._json({"error": str(error)}, HTTPStatus.INTERNAL_SERVER_ERROR)

        def do_POST(self) -> None:  # noqa: N802
            if self.headers.get("X-Dame-Token") != state.token:
                self._json({"error": "Invalid dashboard token"}, HTTPStatus.FORBIDDEN)
                return
            path = urlparse(self.path).path
            if path == "/api/health":
                try:
                    self._json(state.check_health())
                except Exception as error:  # noqa: BLE001
                    self._json({"error": str(error)}, HTTPStatus.INTERNAL_SERVER_ERROR)
                return
            if path != "/api/jobs":
                self._json({"error": "Not found"}, HTTPStatus.NOT_FOUND)
                return
            try:
                length = int(self.headers.get("Content-Length", "0"))
                if length <= 0 or length > 32_000:
                    raise ValueError("Invalid request size")
                payload = json.loads(self.rfile.read(length))
                self._json({"job_id": state.create_job(payload)}, HTTPStatus.ACCEPTED)
            except PermissionError as error:
                self._json({"error": str(error)}, HTTPStatus.FORBIDDEN)
            except (TypeError, ValueError, json.JSONDecodeError) as error:
                self._json({"error": str(error)}, HTTPStatus.BAD_REQUEST)

    return DashboardHandler


def serve_dashboard(
    settings: Settings | None = None,
    repository: Path | None = None,
    *,
    open_browser: bool = True,
    port: int = DASHBOARD_PORT,
) -> None:
    state = DashboardState(settings or load_settings(), repository or Path.home() / "macksie")
    try:
        server = ThreadingHTTPServer((DASHBOARD_HOST, port), handler_factory(state))
    except OSError as error:
        if error.errno == errno.EADDRINUSE:
            url = f"http://{DASHBOARD_HOST}:{port}/"
            print(f"Dame's dashboard is already holding court at {url}")
            if open_browser:
                webbrowser.open(url)
            return
        raise
    url = f"http://{DASHBOARD_HOST}:{server.server_port}/"
    print(f"Dame's dashboard is holding court at {url}")
    print("Press Ctrl+C to close the court.")
    if open_browser:
        threading.Timer(0.4, webbrowser.open, args=(url,)).start()
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        print()
    finally:
        server.server_close()
