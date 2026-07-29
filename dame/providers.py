from __future__ import annotations

import json
import os
import urllib.error
import urllib.request
from dataclasses import dataclass


@dataclass(frozen=True)
class Provider:
    name: str
    location: str
    private: bool
    configured: bool
    model: str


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
            location="this device",
            private=True,
            configured=True,
            model=local_model(mode),
        ),
        Provider(
            name="claude",
            location="Anthropic cloud",
            private=False,
            configured=bool(
                os.environ.get("ANTHROPIC_API_KEY")
                and os.environ.get("DAME_CLAUDE_MODEL")
            ),
            model=os.environ.get("DAME_CLAUDE_MODEL", "configured Claude model"),
        ),
        Provider(
            name="codex",
            location="OpenAI/Codex handoff",
            private=False,
            configured=False,
            model="handoff only",
        ),
    ]


def ask_ollama(prompt: str, *, mode: str, task: str = "general") -> tuple[str, str]:
    model = local_model(mode, task)
    payload = json.dumps(
        {
            "model": model,
            "stream": False,
            "keep_alive": "30m",
            "messages": [
                {
                    "role": "system",
                    "content": (
                        "You are Dame, Maxwell's local-first Macksie assistant. "
                        "Be direct, practical, concise, and honest. Never invent "
                        "files, tool output, or completed work."
                    ),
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
    model = os.environ.get("DAME_CLAUDE_MODEL", "")
    if not api_key:
        return "Claude is not configured: ANTHROPIC_API_KEY is missing.", model
    if not model:
        return "Claude is not configured: DAME_CLAUDE_MODEL is missing.", model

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
