"""DAME's model backends: Claude, Codex, Ollama, OpenCode, Gemini, Groq.

Claude, Codex, and OpenCode are wrapped as subprocesses around their own CLIs
(`claude -p`, `codex exec`, `opencode`) — all are full agentic coding tools
already, so DAME delegates tool-use (file edits, bash) to them entirely.

Gemini and Groq are wrapped around the `llm` CLI with the appropriate plugin
(`llm-gemini`, `llm-groq`) — these are chat/reasoning backends without their
own file-system harnesses, so Dame uses them for analysis, planning, and
research rather than direct file editing.

Ollama has no harness, so OllamaBackend runs a real tool-calling loop of its
own using dame.tools, making DAME a genuine offline coding agent too.

Event schemas for --output-format stream-json (claude) and --json (codex) were
confirmed empirically against the installed CLI versions (claude-code 2.1.220,
codex-cli 0.146.0). Parsing stays defensive (.get() everywhere) since these are
undocumented-for-scripting formats that could shift between CLI versions.
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import tempfile
import urllib.error
import urllib.request
from pathlib import Path

from . import tools
from .ui import Spinner

OLLAMA_CHAT_URL = "http://localhost:11434/api/chat"
OLLAMA_VERSION_URL = "http://localhost:11434/api/version"
DEFAULT_OLLAMA_MODEL = os.environ.get("DAME_OLLAMA_MODEL", "qwen2.5-coder:14b")
MAX_OLLAMA_TOOL_ITERS = 15

SYSTEM_PROMPT_LOCAL = (
    "You are DAME — the love child of Claude and Qwen, a robot from the future, "
    "sent back through time to build the Macksie Protocol. "
    "Working directory: {cwd}. "
    "You have tools to read, write, and edit files, list directories, run shell "
    "commands, and check system status — use them instead of guessing at file "
    "contents. Call ONE tool per turn using the actual tool-calling mechanism, "
    "not by narrating a multi-step plan or writing JSON as prose in your reply — "
    "just call the next tool you need and wait for its result before deciding "
    "the next step. Be direct and concise. This is a real machine with real "
    "files; be careful with run_bash and don't touch paths outside the working "
    "directory.\n\n"
    "{context}"
)


class BackendError(Exception):
    pass


def _sniff_tool_call_in_text(content: str) -> list[dict]:
    """Some local models don't reliably populate the API's proper `tool_calls`
    field and instead write the tool call as JSON text in `content`.
    Recover it rather than treating it as a final answer."""
    if not content or "{" not in content:
        return []
    for obj in _extract_json_objects(content):
        name = obj.get("name")
        args = obj.get("arguments")
        if isinstance(name, str) and name in tools.DISPATCH and isinstance(args, dict):
            return [{"function": {"name": name, "arguments": args}}]
    return []


def _extract_json_objects(text: str) -> list[dict]:
    """Scan for balanced {...} substrings and return the ones that parse as JSON objects."""
    objs: list[dict] = []
    i, n = 0, len(text)
    while i < n:
        if text[i] != "{":
            i += 1
            continue
        depth, j, in_str, esc = 0, i, False, False
        while j < n:
            c = text[j]
            if in_str:
                if esc:
                    esc = False
                elif c == "\\":
                    esc = True
                elif c == '"':
                    in_str = False
            else:
                if c == '"':
                    in_str = True
                elif c == "{":
                    depth += 1
                elif c == "}":
                    depth -= 1
                    if depth == 0:
                        try:
                            obj = json.loads(text[i : j + 1])
                            if isinstance(obj, dict):
                                objs.append(obj)
                        except json.JSONDecodeError:
                            pass
                        break
            j += 1
        i = j + 1
    return objs


# ──────────────────────────────────────────────
# Cloud agentic backends (have their own harness)
# ──────────────────────────────────────────────

class ClaudeBackend:
    name = "claude"
    label = "Claude"

    def available(self) -> bool:
        return shutil.which("claude") is not None

    def reset(self) -> None:
        pass

    def run(self, prompt: str, cwd: Path, spinner: Spinner, continuing: bool) -> str:
        cmd = [
            "claude", "--print",
            "--output-format", "stream-json",
            "--verbose",
            "--permission-mode", "acceptEdits",
        ]
        if continuing:
            cmd.append("--continue")
        cmd.append(prompt)

        env = os.environ.copy()
        # The ANTHROPIC_API_KEY in this env has no credit balance (confirmed
        # 2026-07-31) — strip it so claude falls back to the OAuth login.
        env.pop("ANTHROPIC_API_KEY", None)

        try:
            proc = subprocess.Popen(
                cmd, cwd=str(cwd), env=env,
                stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                stdin=subprocess.DEVNULL, text=True, bufsize=1,
            )
        except FileNotFoundError:
            raise BackendError("claude CLI not found")

        result_text = None
        error_text = None
        last_assistant_text = None
        try:
            assert proc.stdout is not None
            for line in proc.stdout:
                line = line.strip()
                if not line or not line.startswith("{"):
                    continue
                try:
                    event = json.loads(line)
                except json.JSONDecodeError:
                    continue
                etype = event.get("type")
                if etype == "assistant":
                    for block in (event.get("message") or {}).get("content") or []:
                        btype = block.get("type")
                        if btype == "text" and block.get("text"):
                            last_assistant_text = block["text"]
                        elif btype == "tool_use":
                            spinner.log(f"→ using {block.get('name', 'a tool')}")
                elif etype == "result":
                    if event.get("is_error"):
                        error_text = event.get("result") or "claude reported an error"
                    else:
                        result_text = event.get("result")
        finally:
            if proc.stdout:
                proc.stdout.close()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()

        if error_text:
            raise BackendError(str(error_text))
        if proc.returncode not in (0, None) and result_text is None:
            raise BackendError(f"claude exited with code {proc.returncode}")
        return result_text or last_assistant_text or "(no response captured)"


class CodexBackend:
    name = "codex"
    label = "Codex"

    def available(self) -> bool:
        return shutil.which("codex") is not None

    def reset(self) -> None:
        pass

    def _invoke(self, cmd: list[str], cwd: Path, spinner: Spinner, last_msg_path: str) -> tuple[int, str]:
        try:
            proc = subprocess.Popen(
                cmd, cwd=str(cwd),
                stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                stdin=subprocess.DEVNULL, text=True, bufsize=1,
            )
        except FileNotFoundError:
            raise BackendError("codex CLI not found")

        try:
            assert proc.stdout is not None
            for line in proc.stdout:
                line = line.strip()
                if not line or not line.startswith("{"):
                    continue
                try:
                    event = json.loads(line)
                except json.JSONDecodeError:
                    continue
                etype = event.get("type", "")
                item = event.get("item") or {}
                itype = item.get("type")
                if etype == "item.completed" and itype in (
                    "command_execution", "file_change", "local_shell_call",
                ):
                    label = item.get("command") or item.get("path") or itype
                    spinner.log(f"→ {itype}: {str(label)[:80]}")
                elif etype == "error":
                    spinner.log(f"⚠ {event.get('message', 'codex error')}", style="red")
        finally:
            if proc.stdout:
                proc.stdout.close()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()

        text = ""
        try:
            text = Path(last_msg_path).read_text().strip()
        except OSError:
            pass
        return proc.returncode, text

    def run(self, prompt: str, cwd: Path, spinner: Spinner, continuing: bool) -> str:
        fd, last_msg_path = tempfile.mkstemp(suffix=".txt", prefix="dame-codex-")
        os.close(fd)
        base = [
            "codex", "exec", "--json", "--skip-git-repo-check",
            "-s", "workspace-write", "-o", last_msg_path,
        ]
        try:
            if continuing:
                code, text = self._invoke(base + ["resume", "--last", prompt], cwd, spinner, last_msg_path)
                if code != 0 and not text:
                    spinner.log("→ codex session resume failed, starting a fresh one", style="yellow")
                    code, text = self._invoke(base + [prompt], cwd, spinner, last_msg_path)
            else:
                code, text = self._invoke(base + [prompt], cwd, spinner, last_msg_path)
        finally:
            try:
                Path(last_msg_path).unlink(missing_ok=True)
            except OSError:
                pass

        if code != 0 and not text:
            raise BackendError(f"codex exited with code {code}")
        return text or "(no response captured)"


class OpenCodeBackend:
    name = "opencode"
    label = "OpenCode"

    def available(self) -> bool:
        return shutil.which("opencode") is not None

    def reset(self) -> None:
        pass

    def run(self, prompt: str, cwd: Path, spinner: Spinner, continuing: bool) -> str:
        # opencode runs interactively by default; use non-interactive mode
        cmd = ["opencode", "run", "--no-interactive", prompt]
        try:
            proc = subprocess.Popen(
                cmd, cwd=str(cwd),
                stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                stdin=subprocess.DEVNULL, text=True, bufsize=1,
            )
        except FileNotFoundError:
            raise BackendError("opencode CLI not found")

        output_lines: list[str] = []
        try:
            assert proc.stdout is not None
            for line in proc.stdout:
                stripped = line.strip()
                if stripped:
                    output_lines.append(stripped)
                    # Log tool usage lines
                    if any(kw in stripped.lower() for kw in ["edit", "write", "run", "bash", "tool"]):
                        spinner.log(f"→ {stripped[:80]}")
        finally:
            if proc.stdout:
                proc.stdout.close()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()

        if proc.returncode not in (0, None) and not output_lines:
            raise BackendError(f"opencode exited with code {proc.returncode}")
        return "\n".join(output_lines) or "(no response captured)"


# ──────────────────────────────────────────────
# Chat/reasoning backends (via llm CLI)
# ──────────────────────────────────────────────

class LLMBackend:
    """Base class for backends accessed via Simon Willison's `llm` CLI."""

    name = "llm"
    label = "LLM"
    model_id = ""  # override in subclass

    def available(self) -> bool:
        if not shutil.which("llm"):
            return False
        # Check if the specific model/plugin is available
        try:
            r = subprocess.run(
                ["llm", "models"],
                capture_output=True, text=True, timeout=5,
            )
            return self.model_id.split("/")[0] in r.stdout
        except Exception:
            return False

    def reset(self) -> None:
        pass

    def run(self, prompt: str, cwd: Path, spinner: Spinner, continuing: bool) -> str:
        cmd = ["llm", "-m", self.model_id, prompt]
        try:
            proc = subprocess.run(
                cmd, cwd=str(cwd),
                capture_output=True, text=True, timeout=120,
                stdin=subprocess.DEVNULL,
            )
        except FileNotFoundError:
            raise BackendError("llm CLI not found")
        except subprocess.TimeoutExpired:
            raise BackendError(f"{self.name} request timed out")

        if proc.returncode != 0:
            err = (proc.stderr or proc.stdout or "").strip()
            raise BackendError(f"{self.name} failed: {err[:200]}")

        return proc.stdout.strip() or "(no response captured)"


class GeminiBackend(LLMBackend):
    name = "gemini"
    label = "Gemini"
    model_id = "gemini-2.0-flash"

    def available(self) -> bool:
        # Gemini has its own CLI too
        if shutil.which("gemini"):
            return True
        return super().available()

    def run(self, prompt: str, cwd: Path, spinner: Spinner, continuing: bool) -> str:
        # Prefer the native gemini CLI if available
        if shutil.which("gemini"):
            try:
                proc = subprocess.run(
                    ["gemini", "-p", prompt],
                    cwd=str(cwd), capture_output=True, text=True,
                    timeout=120, stdin=subprocess.DEVNULL,
                )
                if proc.returncode == 0 and proc.stdout.strip():
                    return proc.stdout.strip()
            except Exception:
                pass  # fall through to llm
        return super().run(prompt, cwd, spinner, continuing)


class GroqBackend(LLMBackend):
    name = "groq"
    label = "Groq"
    model_id = os.environ.get("DAME_GROQ_MODEL", "groq/llama-3.3-70b-versatile")

    def available(self) -> bool:
        if not shutil.which("llm"):
            return False
        try:
            r = subprocess.run(
                ["llm", "plugins"],
                capture_output=True, text=True, timeout=5,
            )
            return "llm-groq" in r.stdout
        except Exception:
            return False


# ──────────────────────────────────────────────
# Local backend
# ──────────────────────────────────────────────

class OllamaBackend:
    name = "ollama"
    label = f"local ({DEFAULT_OLLAMA_MODEL})"

    def __init__(self, model: str = DEFAULT_OLLAMA_MODEL):
        self.model = model
        self._messages: list[dict] | None = None

    def available(self) -> bool:
        try:
            urllib.request.urlopen(OLLAMA_VERSION_URL, timeout=2)
            return True
        except Exception:
            return False

    def reset(self) -> None:
        self._messages = None

    def run(self, prompt: str, cwd: Path, spinner: Spinner, continuing: bool) -> str:
        if self._messages is None:
            # Inject recent context, learnings, and news into the system prompt
            from .memory import recent_context
            from .learn import learnings_text
            from .news import news_for_context
            context_parts = []
            rc = recent_context()
            if rc:
                context_parts.append(rc)
            lt = learnings_text()
            if lt:
                context_parts.append(lt)
            try:
                nc = news_for_context(max_items=3)
                if nc:
                    context_parts.append(nc)
            except Exception:
                pass  # news is optional — never block the agent
            context = "\n\n".join(context_parts)
            system = SYSTEM_PROMPT_LOCAL.format(cwd=cwd, context=context)
            self._messages = [{"role": "system", "content": system}]

        messages = self._messages
        messages.append({"role": "user", "content": prompt})

        for _ in range(MAX_OLLAMA_TOOL_ITERS):
            payload = {
                "model": self.model,
                "messages": messages,
                "tools": tools.TOOL_SCHEMAS,
                "stream": False,
            }
            data = json.dumps(payload).encode()
            req = urllib.request.Request(
                OLLAMA_CHAT_URL, data=data, headers={"Content-Type": "application/json"}
            )
            try:
                with urllib.request.urlopen(req, timeout=180) as resp:
                    body = json.loads(resp.read())
            except urllib.error.URLError as e:
                raise BackendError(f"ollama request failed: {e}")
            except json.JSONDecodeError:
                raise BackendError("ollama returned an unparseable response")

            if body.get("error"):
                raise BackendError(str(body["error"]))

            msg = body.get("message") or {}
            tool_calls = msg.get("tool_calls") or []
            if not tool_calls:
                tool_calls = _sniff_tool_call_in_text(msg.get("content", ""))
            messages.append(msg)

            if not tool_calls:
                return msg.get("content", "") or "(no response captured)"

            for call in tool_calls:
                fn = call.get("function") or {}
                tname = fn.get("name")
                args = fn.get("arguments") or {}
                if isinstance(args, str):
                    try:
                        args = json.loads(args)
                    except json.JSONDecodeError:
                        args = {}
                arg_preview = ", ".join(f"{k}={str(v)[:30]!r}" for k, v in args.items())
                spinner.log(f"→ {tname}({arg_preview})")
                try:
                    result = tools.call_tool(cwd, tname, args)
                except tools.ToolError as e:
                    result = f"error: {e}"
                messages.append({"role": "tool", "content": str(result)[:6000]})

        return "(stopped after too many tool-call rounds — try breaking the request down)"


# ──────────────────────────────────────────────
# Registry
# ──────────────────────────────────────────────

def build_backends() -> dict[str, object]:
    return {
        "claude":    ClaudeBackend(),
        "codex":     CodexBackend(),
        "opencode":  OpenCodeBackend(),
        "gemini":    GeminiBackend(),
        "groq":      GroqBackend(),
        "ollama":    OllamaBackend(),
    }


def availability_order(backends: dict[str, object], health_data: dict | None = None) -> list[str]:
    """Priority order of backends, weighted by both availability and health scores.

    Two-pass selection:
    1. Filter to backends where the binary/service is present.
    2. Within those, sort by health: healthy > degraded > unknown > down.
       Backends with consecutive failures are deprioritized within their tier.

    This means Dame uses her own track record to route smarter over time —
    not just checking if a CLI exists.
    """
    # Load health data if not provided
    if health_data is None:
        try:
            from .health import _load_health
            health_data = _load_health()
        except Exception:
            health_data = {}

    # Define preferred order for each capability tier
    preferred_order = ["claude", "codex", "opencode", "gemini", "groq", "ollama"]

    available = []
    for name in preferred_order:
        if name not in backends:
            continue
        if not backends[name].available():
            continue
        available.append(name)

    if not available:
        return []

    def _score(name: str) -> tuple[int, int]:
        """Lower score = higher priority. (tier, consecutive_failures)"""
        h = health_data.get(name, {})
        status = h.get("status", "unknown")
        consec = h.get("consecutive_failures", 0)
        tier = {"healthy": 0, "unknown": 1, "degraded": 2, "down": 3}.get(status, 1)
        return (tier, consec)

    available.sort(key=_score)
    return available
