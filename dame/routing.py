"""Dame routing — maps a prompt to the right provider, mode, and task.

Rules:
- Safe mode: always Ollama, no exceptions.
- Explicit overrides in the prompt text take priority over everything else.
- Agent-aware: relay/Android/LAN/mesh topics go to Claude (active agent).
  Repository implementation goes to Codex. Ops/verification goes to Claude CLI.
  Everything else is local by default.
- Intelligence and authority are separate axes — routing never grants more
  autonomy, only picks the right brain.
"""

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


# --- Pattern banks ---

CODE_WORDS = re.compile(
    r"\b(code|debug|patch|implement|rust|python|kotlin|compile|test|refactor|"
    r"function|class|module|endpoint|api|struct|trait|build|fix|write)\b",
    re.IGNORECASE,
)

HARD_WORDS = re.compile(
    r"\b(architect|security|threat|design|hard|deep|carefully|compare|"
    r"analyse|analyze|explain|why|how does|summarize|evaluate)\b",
    re.IGNORECASE,
)

OPS_WORDS = re.compile(
    r"\b(deploy|server|browser|verify|reachable|health|online|restart|"
    r"kingdom|directory|running|uptime|nginx|docker|container|service|"
    r"systemd|port|firewall|ssh|certificate|tls)\b",
    re.IGNORECASE,
)

# Android/relay/LAN: Claude is the active agent on these
ANDROID_WORDS = re.compile(
    r"\b(android|apk|emulator|avd|adb|relay|lan mesh|"
    r"hotspot|local.network|mobile|paired device|pairing protocol|"
    r"bluetooth|wifi direct|peer.to.peer|p2p socket|tcp socket|udp socket|"
    r"websocket client|android studio|kotlin compose)\b",
    re.IGNORECASE,
)

RESEARCH_WORDS = re.compile(
    r"\b(discover|research|new model|new tool|what.s new|latest model|"
    r"find model|suggest model|what should|recommend|upgrade|better model|"
    r"scout|hunt)\b",
    re.IGNORECASE,
)

BOARD_WORDS = re.compile(
    r"\b(board|status|what.s (happening|going on|being built)|"
    r"what are (the agents|you all|they) (doing|working on)|"
    r"agent status|workstream|handoff)\b",
    re.IGNORECASE,
)


def route(prompt: str, settings: Settings) -> Route:
    text = prompt.lower()

    # Classify task type first
    if OPS_WORDS.search(prompt):
        task = "ops"
    elif ANDROID_WORDS.search(prompt):
        task = "android"
    elif CODE_WORDS.search(prompt):
        task = "code"
    elif RESEARCH_WORDS.search(prompt):
        task = "research"
    elif BOARD_WORDS.search(prompt):
        task = "board"
    else:
        task = "general"

    # --- Explicit offline/local overrides (safe in either mode) ---
    if "stay offline" in text or "no cloud" in text or "local only" in text:
        mode = "deep" if HARD_WORDS.search(prompt) else "local"
        return Route("ollama", mode, task, "explicit offline request")
    if "smallest brain" in text or "be dumber" in text or "whisper mode" in text:
        return Route("ollama", "whisper", task, "explicit lightweight request")
    if "think harder" in text or "be smarter" in text or "deep mode" in text:
        return Route("ollama", "deep", task, "explicit deeper local reasoning")

    # --- Safe mode: always local, even if the prompt names an online provider ---
    if settings.safety == "safe":
        mode = "deep" if HARD_WORDS.search(prompt) else "local"
        return Route("ollama", mode, task, "safe mode keeps every request on this device")

    # --- Explicit online provider overrides (only reached in regular mode) ---
    if re.search(r"\b(ask|use|have|get|tell|let)\s+claude\b", text):
        return Route("claude", "cloud", task, "explicit Claude delegation")
    if re.search(r"\b(ask|use|have|get|tell|let)\s+codex\b", text):
        return Route("codex", "cloud", task, "explicit Codex delegation")
    if re.search(r"\b(ask|use|have|get|tell|let)\s+kiro\b", text):
        return Route("kiro", "cloud", task, "explicit Kiro consultation")
    if re.search(r"\b(ask|use|have|get|tell|let)\s+llm\b", text):
        return Route("llm", "cloud", task, "explicit llm gateway request")
    if re.search(r"\b(ask|use|have|get|tell|let)\s+gemini\b", text):
        return Route("gemini", "cloud", task, "explicit Gemini request")
    if "ask claude" in text or "use claude" in text:
        return Route("claude", "cloud", task, "explicit Claude request")
    if "ask codex" in text or "use codex" in text:
        return Route("codex", "cloud", task, "explicit Codex handoff request")
    if "ask llm" in text or "use llm" in text:
        return Route("llm", "cloud", task, "explicit llm gateway request")
    if "ask gemini" in text or "use gemini" in text:
        return Route("gemini", "cloud", task, "explicit Gemini request")
    if "round table" in text or "roundtable" in text:
        return Route("roundtable", "roundtable", task, "explicit Round Table request")

    # --- Agent-aware routing ---
    # Android/relay/LAN topics: Claude is the active agent here
    if task == "android":
        return Route(
            "claude",
            "cloud",
            task,
            "Claude is the active Android/relay agent — routing there",
        )

    # Ops tasks: Claude CLI for real verification
    if task == "ops":
        return Route(
            "claude",
            "cloud",
            task,
            "regular mode delegates verifiable operations to Claude",
        )

    # Code tasks: Codex for repository implementation
    if task == "code":
        return Route(
            "codex",
            "cloud",
            task,
            "regular mode delegates repository implementation to Codex",
        )

    # Research: handled via discovery module, but if routed here use Claude
    if task == "research":
        return Route(
            "claude",
            "cloud",
            task,
            "research tasks sent to Claude for current-state awareness",
        )

    # --- Configured intelligence modes ---
    if settings.intelligence == "cloud":
        return Route("claude", "cloud", task, "configured cloud mode")
    if settings.intelligence == "roundtable":
        return Route("roundtable", "roundtable", task, "configured Round Table mode")

    # --- Local default ---
    mode = settings.intelligence
    if mode == "local" and HARD_WORDS.search(prompt):
        mode = "deep"
    return Route("ollama", mode, task, "local-first automatic routing")
