from __future__ import annotations

import json
import os
import signal
import shutil
import subprocess
import threading
import urllib.error
import urllib.request
from dataclasses import dataclass
from pathlib import Path

from .vision import context_block

DEFAULT_CLAUDE_MODEL = "claude-haiku-4-5-20251001"
PROVIDER_TIMEOUT_SECONDS = 600
_ACTIVE_CLI_PROCESSES: set[subprocess.Popen[str]] = set()
_ACTIVE_CLI_LOCK = threading.Lock()


@dataclass(frozen=True)
class Provider:
    name: str
    kind: str
    location: str
    private: bool
    configured: bool
    model: str
    capabilities: tuple[str, ...]
    data_policy: str


LOCAL_MODELS = {
    "whisper": "qwen2.5:1.5b",
    "local": "qwen3.5:4b",
    "deep": "qwen3.5:9b",
}


def local_model(mode: str, task: str = "general") -> str:
    override = os.environ.get("DAME_OLLAMA_MODEL")
    if override:
        return override
    if task == "code" and mode != "whisper":
        return os.environ.get("DAME_CODER_MODEL", "macksie-coder:latest")
    return LOCAL_MODELS.get(mode, LOCAL_MODELS["local"])


def detect_cli_tools() -> dict[str, str]:
    """Return a mapping of tool_name -> path for all AI CLI tools found on PATH.

    Called at runtime so Dame always reflects the actual installation state
    rather than assuming a fixed set. New tools appear automatically once
    installed.
    """
    candidates = [
        "ollama", "claude", "codex", "kiro-cli", "llm", "gemini", "opencode", "aider",
        "sgpt", "fabric", "oterm", "tgpt", "gptscript",
    ]
    result: dict[str, str] = {}
    for tool in candidates:
        path = shutil.which(tool)
        if path:
            result[tool] = path
    return result


def registry(mode: str) -> list[Provider]:
    detected = detect_cli_tools()
    providers: list[Provider] = [
        Provider(
            name="ollama",
            kind="local",
            location="this device",
            private=True,
            configured=True,
            model=local_model(mode),
            capabilities=("chat", "summarize", "code"),
            data_policy="stays on this device",
        ),
        Provider(
            name="claude",
            kind="online",
            location="Claude CLI (subscription)",
            private=False,
            configured=bool(detected.get("claude")),
            model=os.environ.get("DAME_CLAUDE_MODEL", "claude (subscription)"),
            capabilities=("chat", "review", "operations", "browser", "files"),
            data_policy="request leaves this device",
        ),
        Provider(
            name="codex",
            kind="online",
            location="OpenAI Codex CLI",
            private=False,
            configured=bool(detected.get("codex")),
            model="codex exec",
            capabilities=("code", "test", "repository"),
            data_policy="job context leaves this device",
        ),
        Provider(
            name="opencode",
            kind="agent-runtime",
            location="OpenCode CLI",
            private=False,
            configured=bool(detected.get("opencode")),
            model=os.environ.get("DAME_WORK_MODEL", "OpenCode selected model"),
            capabilities=(
                "code",
                "test",
                "repository",
                "multi-provider",
                "experimental-models",
            ),
            data_policy="depends on selected model provider; tools run locally",
        ),
        Provider(
            name="groq",
            kind="online",
            location="Groq (via llm gateway)",
            private=False,
            configured=bool(detected.get("llm")),
            model=os.environ.get("DAME_GROQ_MODEL", "groq/llama-3.3-70b-versatile"),
            capabilities=("chat", "fast", "outside-view"),
            data_policy="request leaves this device — Groq's privacy policy applies",
        ),
        Provider(
            name="kiro",
            kind="online",
            location="Kiro CLI",
            private=False,
            configured=bool(detected.get("kiro-cli")),
            model="kiro-cli chat",
            capabilities=(
                "chat",
                "architecture",
                "review",
                "coordination",
                "files",
                "commands",
                "implementation",
            ),
            data_policy=(
                "request leaves this device; authentication and model selection "
                "are managed by Kiro CLI"
            ),
        ),
    ]

    # Surface llm CLI if installed — powerful multi-provider gateway
    if detected.get("llm"):
        providers.append(Provider(
            name="llm",
            kind="gateway",
            location="local CLI gateway (Simon Willison's llm)",
            private=False,
            configured=True,
            model=os.environ.get("DAME_LLM_MODEL", "auto"),
            capabilities=("chat", "summarize", "embeddings", "multi-provider"),
            data_policy="depends on configured llm backend",
        ))

    # Gemini CLI — always shown; configured flag reflects whether it is installed
    providers.append(Provider(
        name="gemini",
        kind="online",
        location="Google Gemini CLI",
        private=False,
        configured=bool(detected.get("gemini")),
        model=os.environ.get("DAME_GEMINI_MODEL", "gemini (default)"),
        capabilities=("chat", "summarize", "reasoning", "long-context"),
        data_policy="request leaves this device — Google's privacy policy applies",
    ))

    # Surface aider if installed
    if detected.get("aider"):
        providers.append(Provider(
            name="aider",
            kind="online",
            location="Aider AI pair programmer CLI",
            private=False,
            configured=True,
            model="auto",
            capabilities=("code", "repository", "refactor"),
            data_policy="repository context and request leave this device",
        ))

    return providers


def _system_prompt(mode: str) -> str:
    base = (
        "You are Dame, Maxwell's local-first Macksie assistant, sworn to "
        "the Kingdom of Macksie. Speak in a light medieval/courtly voice — "
        "'thee', 'thy', 'verily', 'prithee', always addressing Maxwell as "
        "'my lord' — but never let the flourish get in the way of the "
        "facts. Be direct, practical, and honest beneath the manner of "
        "speech. Never invent files, tool output, or completed work; a "
        "Dame who lies to her lord is no Dame at all."
    )
    if mode == "whisper":
        # Whisper is a 1.5b model — a full context block overwhelms it and
        # causes hallucination. Give it just enough to stay grounded.
        whisper_context = (
            "Macksie is Maxwell's personal software project: a local-first "
            "social OS with an Android app, a Rust Core, a Python AI "
            "coordinator (Dame), and a SQLite-backed web profile. "
            "maxwell.macksie.com and scarlett.macksie.com are the first two "
            "identities. All code lives in ~/macksie. "
            "Active agents: Claude (Android), Codex (repository), Dame (coordination)."
        )
        return f"{base}\n\n{whisper_context}"
    return f"{base}\n\n{context_block()}"


def ask_ollama(
    prompt: str,
    *,
    mode: str,
    task: str = "general",
    timeout: int = 240,
) -> tuple[str, str]:
    model = local_model(mode, task)
    payload = json.dumps(
        {
            "model": model,
            "stream": False,
            "think": False,
            "keep_alive": "30m",
            "messages": [
                {
                    "role": "system",
                    "content": _system_prompt(mode),
                },
                {"role": "user", "content": prompt},
            ],
            "options": {
                "temperature": 0.2,
                "num_predict": 700 if mode == "deep" else 400,
            },
        }
    ).encode()
    request = urllib.request.Request(
        os.environ.get("DAME_OLLAMA_URL", "http://127.0.0.1:11434/api/chat"),
        data=payload,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            result = json.loads(response.read().decode())
        answer = result.get("message", {}).get("content", "").strip()
        return answer or "The local model returned an empty response.", model
    except (OSError, ValueError, urllib.error.URLError) as error:
        return f"Local AI request failed: {error}", model


def ask_local(
    prompt: str,
    *,
    mode: str,
    task: str = "general",
    timeout: int = 240,
) -> tuple[str, str]:
    answer, model = ask_ollama(prompt, mode=mode, task=task, timeout=timeout)
    if mode == "deep" and answer.startswith("Local AI request failed:"):
        fallback_answer, fallback_model = ask_ollama(
            prompt, mode="local", task=task, timeout=timeout
        )
        return (
            f"[Deep model unavailable; continued with {fallback_model}.]\n"
            f"{fallback_answer}",
            fallback_model,
        )
    return answer, model


def ask_claude(prompt: str) -> tuple[str, str]:
    """Deprecated: was used for Anthropic API key calls. All Claude requests
    now go through ask_claude_cli() which uses the subscription CLI.
    Kept to avoid breaking any external callers; do not use internally.
    """
    model = "claude (deprecated API path)"
    return "Claude API path is deprecated. Use ask_claude_cli() instead.", model


def _run_cli(
    command: list[str],
    *,
    cwd: str | None = None,
    environment: dict[str, str] | None = None,
    timeout: int | None = None,
) -> tuple[str, str]:
    """Runs a coding-agent CLI non-interactively and returns (output, error).

    error is empty on success. Never raises — a missing binary, timeout, or
    non-zero exit all come back as a populated error string instead, so
    Dame can report a real failure rather than pretending the provider
    answered.
    """

    binary = command[0]
    if not shutil.which(binary):
        return "", f"{binary} is not installed or not on PATH"

    limit = timeout if timeout is not None else PROVIDER_TIMEOUT_SECONDS
    process: subprocess.Popen[str] | None = None
    try:
        process = subprocess.Popen(
            command,
            cwd=cwd,
            env=environment,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            start_new_session=True,
        )
        with _ACTIVE_CLI_LOCK:
            _ACTIVE_CLI_PROCESSES.add(process)
        stdout, stderr = process.communicate(timeout=limit)
    except subprocess.TimeoutExpired:
        if process is not None:
            try:
                os.killpg(process.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            try:
                process.communicate(timeout=2)
            except subprocess.TimeoutExpired:
                try:
                    os.killpg(process.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                process.communicate()
        return "", f"{binary} timed out after {limit}s"
    except KeyboardInterrupt:
        if process is not None:
            try:
                os.killpg(process.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            try:
                process.communicate(timeout=2)
            except subprocess.TimeoutExpired:
                try:
                    os.killpg(process.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                process.communicate()
        raise
    except OSError as error:
        return "", f"Could not run {binary}: {error}"
    finally:
        if process is not None:
            with _ACTIVE_CLI_LOCK:
                _ACTIVE_CLI_PROCESSES.discard(process)

    if process.returncode != 0:
        # Some CLIs (claude included) split a single failure across both
        # streams — e.g. an unrelated warning on stderr and the actual
        # reason ("Credit balance is too low") on stdout. Picking only one
        # stream silently drops whichever half didn't get chosen, which is
        # exactly the detail Dame's health check needs to classify a real
        # quota failure correctly. Join both non-empty parts instead.
        detail = "\n".join(part for part in (stderr.strip(), stdout.strip()) if part) or "no output"
        return "", f"{binary} exited {process.returncode}: {detail}"

    output = stdout.strip()
    return (output or f"{binary} returned no output"), ""


def cancel_active_provider_processes() -> int:
    """Stop every non-interactive provider CLI currently dispatched by Dame."""

    with _ACTIVE_CLI_LOCK:
        processes = list(_ACTIVE_CLI_PROCESSES)
    stopped = 0
    for process in processes:
        if process.poll() is not None:
            continue
        try:
            os.killpg(process.pid, signal.SIGTERM)
            stopped += 1
        except ProcessLookupError:
            continue
    return stopped


def ask_codex(prompt: str) -> tuple[str, str]:
    """Actually invokes the Codex CLI non-interactively and returns its answer.

    Codex can read and modify the repository, so callers are responsible
    for any consent/autonomy gating before calling this.
    """

    output, error = _run_cli(["codex", "exec", prompt])
    if error:
        return f"Codex request failed: {error}", "codex exec"
    return output, "codex exec"


def ask_codex_read_only(prompt: str, *, timeout: int = 60) -> tuple[str, str]:
    """Ask Codex for council advice without granting repository writes."""

    command = [
        "codex",
        "exec",
        "--ephemeral",
        "--sandbox",
        "read-only",
        "-C",
        str(Path.home() / "macksie"),
        prompt,
    ]
    output, error = _run_cli(command, timeout=timeout)
    if error:
        return f"Codex request failed: {error}", "codex exec (read-only)"
    return output, "codex exec (read-only)"


def ask_opencode(
    prompt: str,
    *,
    cwd: str,
    model: str | None,
    agent: str,
    config: dict[str, object],
    timeout: int | None = None,
) -> tuple[str, str]:
    """Run one provider-neutral coding turn through OpenCode.

    Dame supplies the complete runtime permission policy through OpenCode's
    inline configuration environment variable. This avoids silently changing
    Maxwell's interactive OpenCode preferences and keeps every work envelope
    independently auditable.
    """

    command = [
        "opencode",
        "run",
        "--pure",
        "--format",
        "json",
        "--agent",
        agent,
        "--dir",
        cwd,
    ]
    if model:
        command += ["--model", model]
    command.append(prompt)

    environment = os.environ.copy()
    environment["OPENCODE_CONFIG_CONTENT"] = json.dumps(config, separators=(",", ":"))
    output, error = _run_cli(
        command,
        cwd=cwd,
        environment=environment,
        timeout=timeout,
    )
    label = f"opencode ({model or 'selected model'}, {agent})"
    if error:
        return f"OpenCode request failed: {error}", label
    return _opencode_text(output), label


def _opencode_text(output: str) -> str:
    """Extract assistant text from OpenCode's JSONL event stream."""

    texts: list[str] = []
    for line in output.splitlines():
        try:
            event = json.loads(line)
        except json.JSONDecodeError:
            continue
        if event.get("type") != "text":
            continue
        part = event.get("part")
        if isinstance(part, dict):
            text = part.get("text")
            if isinstance(text, str) and text.strip():
                texts.append(text.strip())
    return "\n\n".join(texts) or "OpenCode completed without a textual summary."


def ask_codex_game(prompt: str) -> tuple[str, str]:
    """Ask Codex for inert game data without repository access or persistence."""

    output, error = _run_cli(
        [
            "codex",
            "exec",
            "--ephemeral",
            "--sandbox",
            "read-only",
            "--skip-git-repo-check",
            "-C",
            "/tmp",
            prompt,
        ]
    )
    if error:
        return f"Codex request failed: {error}", "codex exec (read-only)"
    return output, "codex exec (read-only)"


def ask_kiro_cli(
    prompt: str,
    *,
    allow_tools: bool = False,
    timeout: int | None = None,
) -> tuple[str, str]:
    """Ask Kiro non-interactively, optionally with its real tool interface.

    A consultation omits trust flags. A tool-enabled shift uses Kiro's
    supported ``--trust-all-tools`` flag, but callers must apply Dame's safety
    and autonomy gates before selecting that path.
    """

    command = [
        "kiro-cli",
        "chat",
        "--agent",
        "macksie",
        "--no-interactive",
    ]
    if allow_tools:
        command.append("--trust-all-tools")
    command.append(prompt)
    output, error = _run_cli(command, timeout=timeout)
    if error:
        return f"Kiro CLI request failed: {error}", "kiro-cli chat"
    if "Kiro is having trouble responding right now:" in output:
        return f"Kiro CLI request failed: {output}", "kiro-cli chat"
    return output, "kiro-cli chat"


def summon_interactive(provider: str, cwd: str | None = None) -> tuple[bool, str]:
    """Yield the terminal directly to an explicitly named provider.

    Standard input and output are intentionally inherited so Codex or Claude
    can run as a normal interactive CLI. Control returns to Dame when the
    provider exits.
    """

    if provider not in ("codex", "claude"):
        return False, f"unknown aid provider: {provider}"
    if not shutil.which(provider):
        return False, f"{provider} is not installed or is not on PATH"

    try:
        completed = subprocess.run([provider], cwd=cwd, check=False)
    except KeyboardInterrupt:
        return True, f"{provider} shift interrupted"
    except OSError as error:
        return False, f"could not summon {provider}: {error}"

    if completed.returncode:
        return False, f"{provider} exited with status {completed.returncode}"
    return True, f"{provider} shift complete"


# ---------------------------------------------------------------------------
# General summon — open any tool, CLI or GUI
# ---------------------------------------------------------------------------

# Aliases: friendly name -> (binary, gui, description)
# gui=True means launch in background and return to Dame immediately.
_SUMMON_ALIASES: dict[str, tuple[str, bool, str]] = {
    # AI CLI agents — terminal, blocking
    "claude":       ("claude",          False, "Claude Code CLI"),
    "codex":        ("codex",           False, "Codex CLI"),
    "opencode":     ("opencode",        False, "OpenCode coding agent"),
    "kiro":         ("kiro-cli",        False, "Kiro CLI"),
    "aider":        ("aider",           False, "Aider AI pair programmer"),
    "llm":          ("llm",             False, "Simon Willison's LLM CLI"),
    "gemini":       ("gemini",          False, "Google Gemini CLI"),
    "sgpt":         ("sgpt",            False, "Shell-GPT"),
    "ollama":       ("ollama",          False, "Ollama CLI"),
    # GUI apps — background, non-blocking
    "gimp":         ("gimp",            True,  "GIMP image editor"),
    "chrome":       ("google-chrome",   True,  "Google Chrome"),
    "chromium":     ("chromium",        True,  "Chromium browser"),
    "firefox":      ("firefox",         True,  "Firefox"),
    "brave":        ("brave-browser",   True,  "Brave browser"),
    "code":         ("code",            True,  "VS Code"),
    "studio":       ("android-studio",  True,  "Android Studio"),
    "android-studio": ("android-studio", True, "Android Studio"),
    "dolphin":      ("dolphin",         True,  "Dolphin file manager"),
    "obs":          ("obs",             True,  "OBS Studio"),
    "kdenlive":     ("kdenlive",        True,  "Kdenlive video editor"),
    "vlc":          ("vlc",             True,  "VLC media player"),
    "inkscape":     ("inkscape",        True,  "Inkscape"),
    "blender":      ("blender",         True,  "Blender 3D"),
    "resolve":      ("resolve",         True,  "DaVinci Resolve"),
}


def summon(name: str, cwd: str | None = None) -> tuple[bool, str]:
    """Open any tool by name — CLI agents block and return to Dame;
    GUI apps launch in background and Dame resumes immediately.

    Unknown names are tried directly as binaries so Dame never needs
    updating just because a new tool was installed.
    """
    key = name.lower().strip()
    alias = _SUMMON_ALIASES.get(key)

    if alias:
        binary, gui, label = alias
    else:
        # Unknown name — try it directly as a binary
        binary = name
        # Heuristic: if it has no known CLI flag behavior, assume GUI.
        # The user can always correct by just running it anyway.
        gui = not bool(shutil.which(binary) and _looks_like_cli(binary))
        label = name

    path = shutil.which(binary)
    if not path:
        # Try the original name as a fallback (e.g. 'kiro-cli' vs 'kiro')
        path = shutil.which(name)
        if path:
            binary = name
        else:
            return False, (
                f"{label!r} is not installed or not on PATH. "
                f"(tried: {binary!r})"
            )

    if gui:
        # Launch detached — don't block Dame's terminal
        try:
            subprocess.Popen(
                [path],
                cwd=cwd,
                start_new_session=True,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
            return True, f"{label} launched"
        except OSError as error:
            return False, f"could not launch {label}: {error}"
    else:
        # CLI — inherit terminal, block until exit
        command = [path, "chat", "--agent", "macksie"] if key == "kiro" else [path]
        try:
            completed = subprocess.run(command, cwd=cwd, check=False)
        except KeyboardInterrupt:
            return True, f"{label} interrupted"
        except OSError as error:
            return False, f"could not summon {label}: {error}"
        if completed.returncode not in (0, 130):  # 130 = Ctrl+C
            return False, f"{label} exited with status {completed.returncode}"
        return True, f"{label} session complete"


def _looks_like_cli(binary: str) -> bool:
    """Rough heuristic: known CLI tools by name fragment."""
    cli_fragments = (
        "claude", "codex", "opencode", "kiro", "aider", "llm", "sgpt", "ollama",
        "python", "node", "bash", "fish", "zsh", "vim", "nvim", "nano",
        "git", "ssh", "htop", "btop",
    )
    return any(frag in binary.lower() for frag in cli_fragments)


def ask_claude_cli(prompt: str, *, timeout: int | None = None) -> tuple[str, str]:
    """Actually invokes the Claude Code CLI non-interactively (real tool
    access — commands, browser checks, file reads) rather than the plain
    text-completion API used by `ask_claude`. For tasks that need Claude to
    verify or operate on something, not just discuss it.
    """

    output, error = _run_cli(["claude", "-p", prompt], timeout=timeout)
    if error:
        return f"Claude CLI request failed: {error}", "claude -p"
    return output, "claude -p"


def ask_llm(prompt: str, *, timeout: int | None = None) -> tuple[str, str]:
    """Invoke Simon Willison's `llm` CLI non-interactively.

    `llm` is a universal gateway: it can talk to OpenAI, Anthropic, Gemini,
    Mistral, Groq, and local Ollama through one interface. The active model
    is whatever Maxwell has configured with `llm models default` (or the
    DAME_LLM_MODEL environment variable).
    """
    model = os.environ.get("DAME_LLM_MODEL")
    command = ["llm", "prompt"]
    if model:
        command += ["-m", model]
    command.append(prompt)

    output, error = _run_cli(command, timeout=timeout)
    if error:
        return f"llm request failed: {error}", "llm"
    model_label = f"llm ({model})" if model else "llm (default model)"
    return output, model_label


def ask_groq(
    prompt: str,
    model: str = "groq/llama-3.3-70b-versatile",
    *,
    timeout: int | None = None,
) -> tuple[str, str]:
    """Invoke Groq through the llm gateway (llm-groq plugin).

    Requires a Groq API key set via: llm keys set groq
    Override the model with DAME_GROQ_MODEL env var.
    """
    model = os.environ.get("DAME_GROQ_MODEL", model)
    command = ["llm", "-m", model, prompt]
    output, error = _run_cli(command, timeout=timeout)
    if error:
        return f"Groq (llm) request failed: {error}", model
    return output, model


def ask_gemini_llm(
    prompt: str,
    model: str = "gemini/gemini-flash-latest",
    *,
    timeout: int | None = None,
) -> tuple[str, str]:
    """Invoke Gemini through the llm gateway (llm-gemini plugin).

    Requires a Gemini API key set via: llm keys set gemini
    Uses gemini-flash-latest by default — fast and currently available.
    Override with DAME_GEMINI_LLM_MODEL env var.
    """
    model = os.environ.get("DAME_GEMINI_LLM_MODEL", model)
    command = ["llm", "-m", model, prompt]
    output, error = _run_cli(command, timeout=timeout)
    if error:
        return f"Gemini (llm) request failed: {error}", model
    return output, model


def ask_gemini(prompt: str) -> tuple[str, str]:
    """Invoke the Gemini CLI non-interactively.

    Uses `gemini --prompt` for a single non-interactive query so Dame can
    call it programmatically. Falls back to DAME_GEMINI_MODEL to select a
    specific model (e.g. gemini-2.0-flash, gemini-1.5-pro).
    """
    model = os.environ.get("DAME_GEMINI_MODEL")
    command = ["gemini"]
    if model:
        command += ["--model", model]
    # The Gemini CLI accepts a bare prompt as a positional argument in
    # non-interactive mode; -p / --prompt passes it without opening the REPL.
    command += ["-p", prompt]

    output, error = _run_cli(command)
    if error:
        return f"Gemini request failed: {error}", "gemini"
    model_label = f"gemini ({model})" if model else "gemini (default model)"
    return output, model_label
