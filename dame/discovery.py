"""Dame Discovery — persistent model and tool research.

Dame actively tracks what AI models and CLI tools are installed, what's newly
available, and can autonomously research what she should add next. Results are
saved to disk so she builds knowledge over time rather than starting fresh each
run.

Commands:
  dame discover              — show current discovery state
  dame discover scan         — scan installed tools and models right now
  dame discover research     — ask Claude to research what's new (gated by safety/autonomy)
  dame discover apply        — act on the top recommendation (gated by safety/autonomy)
  dame discover log          — show full discovery history
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import time
from dataclasses import asdict, dataclass, field
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

from .config import data_home


# ---------------------------------------------------------------------------
# Known candidate tools — Dame will check whether they're installed and
# suggest ones that aren't. Extend this list as new tools emerge.
# ---------------------------------------------------------------------------

CANDIDATE_CLI_TOOLS: dict[str, dict[str, str]] = {
    "ollama": {
        "desc": "Local model runtime (core Dame dependency)",
        "install": "https://ollama.com",
        "priority": "critical",
    },
    "claude": {
        "desc": "Anthropic Claude Code CLI — ops, verification, browser tasks",
        "install": "npm install -g @anthropic-ai/claude-code",
        "priority": "high",
    },
    "codex": {
        "desc": "OpenAI Codex CLI — repository implementation and testing",
        "install": "npm install -g @openai/codex",
        "priority": "high",
    },
    "llm": {
        "desc": "Simon Willison's LLM CLI — unified interface to many models and APIs",
        "install": "pip install llm",
        "priority": "high",
    },
    "aider": {
        "desc": "AI pair programming CLI — excellent for repository work",
        "install": "pip install aider-chat",
        "priority": "medium",
    },
    "sgpt": {
        "desc": "Shell-GPT — quick shell AI queries and command generation",
        "install": "pip install shell-gpt",
        "priority": "medium",
    },
    "fabric": {
        "desc": "AI pattern CLI by Daniel Miessler — structured prompts for common tasks",
        "install": "pip install fabric-ai",
        "priority": "medium",
    },
    "oterm": {
        "desc": "Terminal UI for Ollama conversations",
        "install": "pip install oterm",
        "priority": "low",
    },
    "tgpt": {
        "desc": "ChatGPT in terminal without API key (uses free backends)",
        "install": "https://github.com/aandrew-me/tgpt",
        "priority": "low",
    },
    "gptscript": {
        "desc": "GPTScript — natural language scripting with AI tool calls",
        "install": "https://github.com/gptscript-ai/gptscript",
        "priority": "low",
    },
}

# Ollama model candidates Dame knows about and might suggest pulling.
# Format: model_tag -> {desc, size_hint, use_case, priority}
CANDIDATE_MODELS: dict[str, dict[str, str]] = {
    "qwen2.5:1.5b": {
        "desc": "Tiny fast local model (Dame whisper mode)",
        "size": "~1 GB",
        "use": "whisper/quick",
        "priority": "critical",
    },
    "qwen3.5:4b": {
        "desc": "Balanced local chat model (Dame local mode)",
        "size": "~3.4 GB",
        "use": "local/chat",
        "priority": "critical",
    },
    "qwen3.5:9b": {
        "desc": "Strong local reasoning model (Dame deep mode)",
        "size": "~6.6 GB",
        "use": "deep/analysis",
        "priority": "critical",
    },
    "qwen2.5-coder:3b": {
        "desc": "Compact code model",
        "size": "~1.9 GB",
        "use": "code",
        "priority": "high",
    },
    "qwen2.5-coder:7b": {
        "desc": "Better local code model — worth upgrading to from 3b",
        "size": "~4.7 GB",
        "use": "code",
        "priority": "medium",
    },
    "llama3.2:3b": {
        "desc": "Meta's compact fast model — good general alternative",
        "size": "~2 GB",
        "use": "chat/general",
        "priority": "medium",
    },
    "llama3.3:70b": {
        "desc": "Meta's large local model — for megadesk when GPU VRAM allows",
        "size": "~43 GB",
        "use": "deep/large",
        "priority": "low",
    },
    "phi4:14b": {
        "desc": "Microsoft Phi-4 — strong reasoning in a smaller package",
        "size": "~9 GB",
        "use": "deep/reasoning",
        "priority": "medium",
    },
    "mistral:7b": {
        "desc": "Mistral 7B — strong general model, good instruction following",
        "size": "~4.1 GB",
        "use": "chat/general",
        "priority": "medium",
    },
    "nomic-embed-text": {
        "desc": "Local text embeddings — for Dame's future semantic memory",
        "size": "~274 MB",
        "use": "embeddings",
        "priority": "medium",
    },
    "llava:7b": {
        "desc": "Multimodal vision+text model — analyse images locally",
        "size": "~4.7 GB",
        "use": "vision",
        "priority": "low",
    },
    "whisper": {
        "desc": "OpenAI Whisper via Ollama — local speech-to-text",
        "size": "~1.5 GB",
        "use": "speech",
        "priority": "low",
    },
}


# ---------------------------------------------------------------------------
# Data model
# ---------------------------------------------------------------------------

@dataclass
class ToolScan:
    tool: str
    installed: bool
    path: str
    version: str
    scanned_at: str


@dataclass
class ModelScan:
    model: str
    installed: bool
    size: str
    modified: str
    scanned_at: str


@dataclass
class ResearchEntry:
    researched_at: str
    summary: str
    recommendations: list[str]
    source: str  # "claude-cli", "local", "manual"
    model: str


@dataclass
class DiscoveryState:
    last_scan: str = ""
    last_research: str = ""
    tools: list[dict[str, Any]] = field(default_factory=list)
    models: list[dict[str, Any]] = field(default_factory=list)
    research_log: list[dict[str, Any]] = field(default_factory=list)
    # Top recommendation from latest research
    top_recommendation: str = ""


# ---------------------------------------------------------------------------
# Persistence
# ---------------------------------------------------------------------------

def _discovery_path() -> Path:
    return data_home() / "discovery.json"


def load_state() -> DiscoveryState:
    path = _discovery_path()
    try:
        raw = json.loads(path.read_text(encoding="utf-8"))
        state = DiscoveryState(
            last_scan=raw.get("last_scan", ""),
            last_research=raw.get("last_research", ""),
            tools=raw.get("tools", []),
            models=raw.get("models", []),
            research_log=raw.get("research_log", []),
            top_recommendation=raw.get("top_recommendation", ""),
        )
        return state
    except (OSError, ValueError, KeyError):
        return DiscoveryState()


def save_state(state: DiscoveryState) -> None:
    path = _discovery_path()
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(asdict(state), indent=2) + "\n", encoding="utf-8")
    tmp.replace(path)


# ---------------------------------------------------------------------------
# Scanning
# ---------------------------------------------------------------------------

def _ollama_version(binary: str) -> str:
    try:
        result = subprocess.run(
            [binary, "--version"],
            text=True, capture_output=True, timeout=5, check=False,
        )
        if result.returncode == 0:
            return result.stdout.strip().splitlines()[0][:60]
    except (OSError, subprocess.SubprocessError):
        pass
    return ""


def _cli_version(binary: str, path: str) -> str:
    """Try common version flags to get a version string."""
    for flag in ("--version", "-v", "version", "--ver"):
        try:
            result = subprocess.run(
                [path, flag],
                text=True, capture_output=True, timeout=5, check=False,
            )
            out = (result.stdout + result.stderr).strip()
            if out and result.returncode in (0, 1):
                return out.splitlines()[0][:80]
        except (OSError, subprocess.SubprocessError):
            pass
    return "installed"


def scan_tools() -> list[ToolScan]:
    """Scan for all candidate CLI tools and return their current state."""
    now = datetime.now(timezone.utc).isoformat(timespec="seconds")
    results: list[ToolScan] = []
    for tool in CANDIDATE_CLI_TOOLS:
        path = shutil.which(tool) or ""
        installed = bool(path)
        version = ""
        if installed:
            if tool == "ollama":
                version = _ollama_version(path)
            else:
                version = _cli_version(tool, path)
        results.append(ToolScan(
            tool=tool,
            installed=installed,
            path=path,
            version=version,
            scanned_at=now,
        ))
    return results


def scan_models() -> list[ModelScan]:
    """Scan installed Ollama models and compare against candidate list."""
    now = datetime.now(timezone.utc).isoformat(timespec="seconds")
    results: list[ModelScan] = []

    # Get installed models from ollama list
    installed: dict[str, dict[str, str]] = {}
    try:
        completed = subprocess.run(
            ["ollama", "list"],
            text=True, capture_output=True, timeout=15, check=False,
        )
        if completed.returncode == 0:
            for line in completed.stdout.splitlines()[1:]:
                parts = line.split()
                if len(parts) >= 3:
                    name = parts[0]
                    size = parts[2] + (" " + parts[3] if len(parts) > 3 else "")
                    modified = " ".join(parts[4:]) if len(parts) > 4 else ""
                    installed[name] = {"size": size, "modified": modified}
    except (OSError, subprocess.SubprocessError):
        pass

    # Emit a scan entry for every candidate
    for model, info in CANDIDATE_MODELS.items():
        inst_info = installed.get(model, {})
        results.append(ModelScan(
            model=model,
            installed=model in installed,
            size=inst_info.get("size", info.get("size", "")),
            modified=inst_info.get("modified", ""),
            scanned_at=now,
        ))

    # Also include any installed models NOT in candidates (user-added)
    for name, info in installed.items():
        if name not in CANDIDATE_MODELS:
            results.append(ModelScan(
                model=name,
                installed=True,
                size=info.get("size", ""),
                modified=info.get("modified", ""),
                scanned_at=now,
            ))

    return results


def run_scan() -> DiscoveryState:
    """Full scan — update tools and models in persistent state."""
    state = load_state()
    tools = scan_tools()
    models = scan_models()
    state.tools = [asdict(t) for t in tools]
    state.models = [asdict(m) for m in models]
    state.last_scan = datetime.now(timezone.utc).isoformat(timespec="seconds")
    save_state(state)
    return state


# ---------------------------------------------------------------------------
# Research
# ---------------------------------------------------------------------------

def _research_prompt(state: DiscoveryState) -> str:
    installed_tools = [t["tool"] for t in state.tools if t.get("installed")]
    missing_tools = [t["tool"] for t in state.tools if not t.get("installed")]
    installed_models = [m["model"] for m in state.models if m.get("installed")]
    missing_priority = [
        m["model"] for m in state.models
        if not m.get("installed") and CANDIDATE_MODELS.get(m["model"], {}).get("priority") in ("critical", "high")
    ]

    return f"""# Dame Provider and Model Research Quest

You are researching current AI CLI tools and models for Dame, Macksie's
local-first AI coordinator running on a Fedora Linux desktop (megadesk)
with an NVIDIA GPU.

## Current installation state

Installed CLI tools: {', '.join(installed_tools) or 'none detected'}
Missing candidate tools: {', '.join(missing_tools) or 'none'}
Installed Ollama models: {', '.join(installed_models) or 'none'}
High-priority missing models: {', '.join(missing_priority) or 'none'}
Last scan: {state.last_scan or 'never'}

## Research questions

1. What AI CLI tools have been released or significantly updated recently that
   Dame should know about? Focus on tools that run locally or have strong
   privacy postures. Check official sources.
2. What new Ollama-compatible models are worth downloading for this hardware
   profile? Check ollama.com/library for new or updated entries.
3. Are any of the installed tools or models outdated or superseded?
4. What is the single most valuable addition Dame could make right now, given
   her role as a local-first coordinator for a personal social OS?

## Rules (strictly enforced)

- This is a READ-ONLY research Quest. Do not install, download, run, sign up,
  or change anything on this system.
- Do not send repository code, private data, conversations, or secrets.
- Distinguish free, open-weight, free-tier, trial, and paid precisely.
- Include source URLs and the date you checked them.
- Be honest about uncertainty; do not invent release dates or capabilities.

## Output format

Provide exactly:

FINDINGS
[2-4 factual findings about new tools or models]

OUTDATED
[anything currently installed that is superseded or has a better version]

TOP RECOMMENDATION
[one specific, actionable thing: "run: ollama pull X" or "install: Y via Z"]

RATIONALE
[why this recommendation is the highest-value move for Dame right now]
"""


def record_research(summary: str, recommendations: list[str], source: str, model: str) -> None:
    state = load_state()
    entry = ResearchEntry(
        researched_at=datetime.now(timezone.utc).isoformat(timespec="seconds"),
        summary=summary,
        recommendations=recommendations,
        source=source,
        model=model,
    )
    state.research_log.append(asdict(entry))
    # Keep last 20 research entries
    state.research_log = state.research_log[-20:]
    if recommendations:
        state.top_recommendation = recommendations[0]
    state.last_research = entry.researched_at
    save_state(state)


def extract_top_recommendation(text: str) -> list[str]:
    """Pull the TOP RECOMMENDATION section out of a research response."""
    recs = []
    in_section = False
    for line in text.splitlines():
        if "TOP RECOMMENDATION" in line.upper():
            in_section = True
            continue
        if in_section:
            if line.strip().isupper() and len(line.strip()) > 3:
                break  # hit next section heading
            if line.strip():
                recs.append(line.strip())
    return recs[:3]


# ---------------------------------------------------------------------------
# Apply top recommendation
# ---------------------------------------------------------------------------

def apply_recommendation(recommendation: str) -> tuple[bool, str]:
    """Attempt to apply a recommendation like 'ollama pull X'.

    Only safe, allowlisted operations are executed. Returns (success, detail).
    """
    text = recommendation.strip()

    # Only allow: ollama pull <model>
    if text.startswith("ollama pull "):
        parts = text.split()
        if len(parts) == 3:
            model_tag = parts[2]
            # Validate model tag (no shell metacharacters)
            if not _safe_model_tag(model_tag):
                return False, f"model tag looks unsafe, refusing: {model_tag!r}"
            try:
                result = subprocess.run(
                    ["ollama", "pull", model_tag],
                    text=True, capture_output=True, timeout=600, check=False,
                )
                if result.returncode == 0:
                    return True, f"Pulled {model_tag} successfully."
                return False, f"ollama pull failed: {result.stderr.strip()}"
            except (OSError, subprocess.SubprocessError) as error:
                return False, f"ollama pull error: {error}"

    return False, (
        "Dame can only apply 'ollama pull <model>' automatically. "
        "Other recommendations require manual action."
    )


def _safe_model_tag(tag: str) -> bool:
    """Validate an Ollama model tag has no shell-dangerous characters."""
    import re
    return bool(re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9:._/-]{0,99}", tag))


# ---------------------------------------------------------------------------
# Rendering
# ---------------------------------------------------------------------------

def render_state(state: DiscoveryState) -> str:
    lines = ["Dame Discovery State", "==================="]
    lines.append(f"Last scan:     {state.last_scan or 'never'}")
    lines.append(f"Last research: {state.last_research or 'never'}")

    if state.top_recommendation:
        lines.append(f"Top pick:      {state.top_recommendation}")

    lines.append("")
    lines.append("CLI Tools:")
    if state.tools:
        for t in state.tools:
            icon = "✓" if t.get("installed") else "·"
            meta = CANDIDATE_CLI_TOOLS.get(t["tool"], {})
            priority = meta.get("priority", "")
            version = t.get("version", "")
            hint = f" [{priority}]" if priority and not t.get("installed") else ""
            ver_str = f"  {version}" if version else ""
            lines.append(f"  {icon} {t['tool']:<16}{ver_str}{hint}")
    else:
        lines.append("  (no scan yet — run `dame discover scan`)")

    lines.append("")
    lines.append("Ollama Models:")
    installed_models = [m for m in state.models if m.get("installed")]
    missing_priority = [
        m for m in state.models
        if not m.get("installed")
        and CANDIDATE_MODELS.get(m["model"], {}).get("priority") in ("critical", "high", "medium")
    ]
    if installed_models:
        for m in installed_models:
            lines.append(f"  ✓ {m['model']:<30} {m.get('size', '')}")
    if missing_priority:
        lines.append("  Suggested additions:")
        for m in missing_priority[:5]:
            meta = CANDIDATE_MODELS.get(m["model"], {})
            lines.append(
                f"  · {m['model']:<30} {meta.get('size', ''):<10}  {meta.get('desc', '')}"
            )
    if not installed_models and not missing_priority:
        lines.append("  (no scan yet — run `dame discover scan`)")

    if state.research_log:
        lines.append("")
        latest = state.research_log[-1]
        lines.append(f"Latest research ({latest.get('researched_at', '')[:10]}):")
        for rec in latest.get("recommendations", [])[:3]:
            lines.append(f"  → {rec}")

    return "\n".join(lines)


def render_log(state: DiscoveryState) -> str:
    if not state.research_log:
        return "No research history yet. Run `dame discover research` to start."
    lines = ["Dame Discovery Log", "=================="]
    for entry in reversed(state.research_log):
        lines.append(f"\n[{entry.get('researched_at', '')[:19]}] via {entry.get('source', '?')}")
        lines.append(entry.get("summary", "")[:400])
        for rec in entry.get("recommendations", []):
            lines.append(f"  → {rec}")
    return "\n".join(lines)
