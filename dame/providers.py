from __future__ import annotations

import json
import os
import shutil
import subprocess
import urllib.error
import urllib.request
from dataclasses import dataclass

from .vision import context_block

DEFAULT_CLAUDE_MODEL = "claude-haiku-4-5-20251001"
PROVIDER_TIMEOUT_SECONDS = 600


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


def registry(mode: str) -> list[Provider]:
    return [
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
            location="Anthropic cloud / Claude CLI",
            private=False,
            configured=bool(os.environ.get("ANTHROPIC_API_KEY")) or bool(shutil.which("claude")),
            model=os.environ.get("DAME_CLAUDE_MODEL", DEFAULT_CLAUDE_MODEL),
            capabilities=("chat", "review", "operations"),
            data_policy="request leaves this device",
        ),
        Provider(
            name="codex",
            kind="online",
            location="OpenAI Codex CLI",
            private=False,
            configured=bool(shutil.which("codex")),
            model="codex exec",
            capabilities=("code", "test", "repository"),
            data_policy="job context leaves this device",
        ),
    ]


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
        return base
    return f"{base}\n\n{context_block()}"


def ask_ollama(prompt: str, *, mode: str, task: str = "general") -> tuple[str, str]:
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
        with urllib.request.urlopen(request, timeout=240) as response:
            result = json.loads(response.read().decode())
        answer = result.get("message", {}).get("content", "").strip()
        return answer or "The local model returned an empty response.", model
    except (OSError, ValueError, urllib.error.URLError) as error:
        return f"Local AI request failed: {error}", model


def ask_local(prompt: str, *, mode: str, task: str = "general") -> tuple[str, str]:
    answer, model = ask_ollama(prompt, mode=mode, task=task)
    if mode == "deep" and answer.startswith("Local AI request failed:"):
        fallback_answer, fallback_model = ask_ollama(prompt, mode="local", task=task)
        return (
            f"[Deep model unavailable; continued with {fallback_model}.]\n"
            f"{fallback_answer}",
            fallback_model,
        )
    return answer, model


def ask_claude(prompt: str) -> tuple[str, str]:
    api_key = os.environ.get("ANTHROPIC_API_KEY")
    model = os.environ.get("DAME_CLAUDE_MODEL", DEFAULT_CLAUDE_MODEL)
    if not api_key:
        return "Claude is not configured: ANTHROPIC_API_KEY is missing.", model

    payload = json.dumps(
        {
            "model": model,
            "max_tokens": 1600,
            "messages": [{"role": "user", "content": prompt}],
        }
    ).encode()
    request = urllib.request.Request(
        "https://api.anthropic.com/v1/messages",
        data=payload,
        headers={
            "Content-Type": "application/json",
            "x-api-key": api_key,
            "anthropic-version": "2023-06-01",
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=120) as response:
            result = json.loads(response.read().decode())
        answer = "\n".join(
            part.get("text", "")
            for part in result.get("content", [])
            if part.get("type") == "text"
        ).strip()
        return answer or "Claude returned an empty response.", model
    except (OSError, ValueError, urllib.error.URLError) as error:
        return f"Claude request failed: {error}", model


def _run_cli(command: list[str]) -> tuple[str, str]:
    """Runs a coding-agent CLI non-interactively and returns (output, error).

    error is empty on success. Never raises — a missing binary, timeout, or
    non-zero exit all come back as a populated error string instead, so
    Dame can report a real failure rather than pretending the provider
    answered.
    """

    binary = command[0]
    if not shutil.which(binary):
        return "", f"{binary} is not installed or not on PATH"

    try:
        completed = subprocess.run(
            command,
            text=True,
            capture_output=True,
            timeout=PROVIDER_TIMEOUT_SECONDS,
            check=False,
        )
    except subprocess.TimeoutExpired:
        return "", f"{binary} timed out after {PROVIDER_TIMEOUT_SECONDS}s"
    except OSError as error:
        return "", f"Could not run {binary}: {error}"

    if completed.returncode != 0:
        detail = completed.stderr.strip() or completed.stdout.strip() or "no output"
        return "", f"{binary} exited {completed.returncode}: {detail}"

    output = completed.stdout.strip()
    return (output or f"{binary} returned no output"), ""


def ask_codex(prompt: str) -> tuple[str, str]:
    """Actually invokes the Codex CLI non-interactively and returns its answer.

    Codex can read and modify the repository, so callers are responsible
    for any consent/autonomy gating before calling this.
    """

    output, error = _run_cli(["codex", "exec", prompt])
    if error:
        return f"Codex request failed: {error}", "codex exec"
    return output, "codex exec"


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


def ask_claude_cli(prompt: str) -> tuple[str, str]:
    """Actually invokes the Claude Code CLI non-interactively (real tool
    access — commands, browser checks, file reads) rather than the plain
    text-completion API used by `ask_claude`. For tasks that need Claude to
    verify or operate on something, not just discuss it.
    """

    output, error = _run_cli(["claude", "-p", prompt])
    if error:
        return f"Claude CLI request failed: {error}", "claude -p"
    return output, "claude -p"
