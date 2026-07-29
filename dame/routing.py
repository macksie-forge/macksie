from __future__ import annotations

import re
from dataclasses import dataclass

from .config import Settings


@dataclass(frozen=True)
class Route:
    provider: str
    mode: str
    task: str
    reason: str


CODE_WORDS = re.compile(
    r"\b(code|debug|patch|implement|rust|python|kotlin|android|compile|test)\b",
    re.IGNORECASE,
)
HARD_WORDS = re.compile(
    r"\b(architect|security|threat|design|hard|deep|carefully|compare)\b",
    re.IGNORECASE,
)
OPS_WORDS = re.compile(
    r"\b(deploy|server|browser|verify|reachable|health|online|restart|"
    r"kingdom|directory|running|uptime)\b",
    re.IGNORECASE,
)


def route(prompt: str, settings: Settings) -> Route:
    text = prompt.lower()
    if OPS_WORDS.search(prompt):
        task = "ops"
    elif CODE_WORDS.search(prompt):
        task = "code"
    else:
        task = "general"

    if "stay offline" in text or "no cloud" in text:
        return Route("ollama", "deep" if HARD_WORDS.search(prompt) else "local", task, "explicit offline request")
    if "smallest brain" in text or "be dumber" in text or "whisper mode" in text:
        return Route("ollama", "whisper", task, "explicit lightweight request")
    if "think harder" in text or "be smarter" in text or "deep mode" in text:
        return Route("ollama", "deep", task, "explicit deeper local reasoning")
    if settings.safety == "safe":
        return Route(
            "ollama",
            "deep" if HARD_WORDS.search(prompt) else "local",
            task,
            "safe mode keeps every request on this device",
        )
    if "ask claude" in text or "use claude" in text:
        return Route("claude", "cloud", task, "explicit Claude request")
    if "ask codex" in text or "use codex" in text:
        return Route("codex", "cloud", task, "explicit Codex handoff request")

    if task == "ops":
        return Route(
            "claude",
            "cloud",
            task,
            "regular mode delegates verifiable operations to Claude",
        )

    if task == "code":
        return Route(
            "codex",
            "cloud",
            task,
            "regular mode delegates repository implementation to Codex",
        )

    if settings.intelligence == "cloud":
        return Route("claude", "cloud", task, "configured cloud mode")
    if settings.intelligence == "roundtable":
        return Route("roundtable", "roundtable", task, "configured Round Table mode")

    mode = settings.intelligence
    if mode == "local" and HARD_WORDS.search(prompt):
        mode = "deep"
    return Route("ollama", mode, task, "local-first automatic routing")
