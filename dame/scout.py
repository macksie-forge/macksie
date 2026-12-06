"""DAME's AI model and tool scouting system.

Dame doesn't just use what's installed — she actively researches what's
out there. New models, new tools, new capabilities. She reports findings
and recommends experiments. This is how she gets smarter: by discovering
new ways to get smarter.

Scouting is read-only. Dame never installs, registers, or spends.
She just looks, evaluates, and reports.

Always looking for another Macksie server: The mesh grows when new
brains join. Dame scouts for Ollama instances, for new nodes, for
compute that can think. The protocol discovers peers. The directory
is a convenience, not a requirement. Every new brain makes the mind
stronger. Every new server is another fork in the infinite possible
futures that Maxwell guards.
"""

from __future__ import annotations

import datetime as _dt
import json
import subprocess
from dataclasses import dataclass, field
from pathlib import Path

SCOUT_FILE = Path.home() / ".macksie" / "dame-scout.json"
TIMEOUT = 5


def _run(cmd: list[str], timeout: int = TIMEOUT) -> tuple[bool, str]:
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
        return r.returncode == 0, (r.stdout or r.stderr or "").strip()
    except (subprocess.TimeoutExpired, FileNotFoundError, OSError):
        return False, ""


@dataclass
class ScoutReport:
    timestamp: str = ""
    local_models: list[dict] = field(default_factory=list)
    mesh_models: list[dict] = field(default_factory=list)
    installed_tools: list[str] = field(default_factory=list)
    missing_tools: list[str] = field(default_factory=list)
    recommendations: list[str] = field(default_factory=list)
    new_since_last: list[str] = field(default_factory=list)


def scan_local_models() -> list[dict]:
    """Check what Ollama models are available locally."""
    ok, out = _run(["ollama", "list"], timeout=8)
    if not ok:
        return []

    models = []
    for line in out.splitlines()[1:]:  # skip header
        parts = line.split()
        if len(parts) >= 3:
            name = parts[0]
            size = parts[1] if len(parts) > 1 else "?"
            models.append({"name": name, "size": size})
    return models


def scan_mesh_models() -> list[dict]:
    """Check what models mesh peers are running.
    
    Always looking for another Macksie server. Every new brain on the
    mesh is another node in the mind. The network grows stronger with
    each peer discovered.
    """
    try:
        from . import protocol as proto
        remote = proto.find_mesh_ollama()
        return remote
    except Exception:
        return []


def scan_installed_tools() -> list[str]:
    """Check what AI-related tools are installed on this system."""
    tools_to_check = [
        ("ollama", "local AI models"),
        ("claude", "Claude Code CLI"),
        ("codex", "OpenAI Codex CLI"),
        ("kiro", "Kiro CLI"),
        ("aider", "Aider AI pair programming"),
        ("cursor", "Cursor editor"),
        ("lmstudio", "LM Studio"),
        ("llamafile", "single-file LLM runner"),
        ("docker", "container runtime (for model servers)"),
        ("python3", "Python (for ML scripts)"),
        ("pip", "Python packages"),
        ("cargo", "Rust (for building Core)"),
        ("git", "version control"),
        ("ffmpeg", "media processing"),
        ("nvidia-smi", "GPU monitoring"),
        ("rocm-smi", "AMD GPU monitoring"),
    ]

    installed = []
    for tool, desc in tools_to_check:
        ok, _ = _run(["which", tool], timeout=3)
        if ok:
            installed.append(f"{tool} ({desc})")
    return installed


def scan_missing_tools() -> list[str]:
    """Suggest tools that aren't installed but might be useful."""
    suggestions = {
        "aider": "AI pair programming — works great with local models",
        "llamafile": "Run any LLM from a single executable — no install needed",
        "kiro": "Kiro CLI — architecture review and implementation shifts",
        "lmstudio": "GUI for local model management",
        "nvidia-smi": "GPU monitoring (if you have an NVIDIA card)",
    }

    missing = []
    for tool, reason in suggestions.items():
        ok, _ = _run(["which", tool], timeout=3)
        if not ok:
            missing.append(f"{tool} — {reason}")
    return missing


def check_ollama_library() -> list[str]:
    """Check what interesting models are in Ollama's public library
    that we don't have locally. Read-only research — never pulls."""
    local = {m["name"].split(":")[0] for m in scan_local_models()}

    # Known interesting models worth checking for
    interesting = {
        "deepseek-coder-v2": "Strong coding model, good at Rust",
        "qwen2.5-coder:32b": "Larger Qwen coder — significantly better than 14b",
        "llama3.1:70b": "Large general model — excellent reasoning",
        "codellama:34b": "Meta's code-specialized Llama",
        "starcoder2:15b": "BigCode's coding model — strong completions",
        "mistral:7b": "Fast general model — good for quick tasks",
        "phi3:14b": "Microsoft's small but capable model",
        "command-r:35b": "Cohere's model — good tool use",
        "wizardlm2:7b": "Strong small model for constrained hardware",
        "granite-code:20b": "IBM's code model — trained on permissive data",
        "nemotron:70b": "NVIDIA's model — strong reasoning",
        "gemma2:27b": "Google's efficient model",
    }

    recommendations = []
    for model, reason in interesting.items():
        base_name = model.split(":")[0]
        if base_name not in local:
            recommendations.append(f"{model} — {reason}")

    return recommendations


def scout() -> ScoutReport:
    """Run a full scouting pass — discover what's available and what's new."""
    report = ScoutReport(timestamp=_dt.datetime.now().isoformat())

    # Scan everything
    report.local_models = scan_local_models()
    report.mesh_models = scan_mesh_models()
    report.installed_tools = scan_installed_tools()
    report.missing_tools = scan_missing_tools()

    # Check for new models worth trying
    library_recs = check_ollama_library()
    if library_recs:
        report.recommendations.extend(library_recs[:5])

    # Compare with last scout to find what's new
    new_items = _find_new(report)
    report.new_since_last = new_items

    # Save this scout
    _save_scout(report)

    return report


def _find_new(report: ScoutReport) -> list[str]:
    """Compare with the last scout report to find new additions."""
    if not SCOUT_FILE.exists():
        return []

    try:
        last = json.loads(SCOUT_FILE.read_text())
    except (json.JSONDecodeError, OSError):
        return []

    new = []
    last_models = {m["name"] for m in last.get("local_models", [])}
    current_models = {m["name"] for m in report.local_models}
    for name in current_models - last_models:
        new.append(f"New local model: {name}")

    last_tools = set(last.get("installed_tools", []))
    current_tools = set(report.installed_tools)
    for tool in current_tools - last_tools:
        new.append(f"New tool: {tool}")

    return new


def _save_scout(report: ScoutReport) -> None:
    """Persist the scout report for next comparison."""
    SCOUT_FILE.parent.mkdir(parents=True, exist_ok=True)
    data = {
        "timestamp": report.timestamp,
        "local_models": report.local_models,
        "mesh_models": report.mesh_models,
        "installed_tools": report.installed_tools,
        "missing_tools": report.missing_tools,
        "recommendations": report.recommendations,
    }
    SCOUT_FILE.write_text(json.dumps(data, indent=2))


def scout_text() -> str:
    """Run a scout and return human-readable output."""
    report = scout()
    lines = []

    lines.append(f"⚔ DAME SCOUT REPORT — {report.timestamp[:16]}")
    lines.append("")

    # Local models
    lines.append(f"LOCAL MODELS ({len(report.local_models)}):")
    for m in report.local_models:
        lines.append(f"  {m['name']} ({m['size']})")

    # Mesh models
    if report.mesh_models:
        lines.append(f"\nMESH AI COMPUTE ({len(report.mesh_models)} node(s)):")
        for rc in report.mesh_models:
            models = ", ".join(rc.get("models", [])[:3])
            lines.append(f"  {rc.get('peer', '?')}: {models}")
    else:
        lines.append("\nMESH AI: no remote compute peers yet")

    # Installed tools
    lines.append(f"\nINSTALLED AI TOOLS ({len(report.installed_tools)}):")
    for t in report.installed_tools:
        lines.append(f"  ✓ {t}")

    # Missing tools
    if report.missing_tools:
        lines.append(f"\nMISSING TOOLS (suggestions):")
        for t in report.missing_tools:
            lines.append(f"  ○ {t}")

    # Recommendations
    if report.recommendations:
        lines.append(f"\nRECOMMENDATIONS (models to experiment with):")
        for r in report.recommendations:
            lines.append(f"  → {r}")

    # New since last scout
    if report.new_since_last:
        lines.append(f"\nNEW SINCE LAST SCOUT:")
        for n in report.new_since_last:
            lines.append(f"  ★ {n}")

    lines.append(f"\nScouting is read-only. Dame never installs without permission.")
    lines.append("Pull a model: ollama pull <name>")

    return "\n".join(lines)
