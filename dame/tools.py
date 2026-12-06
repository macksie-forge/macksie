"""Tool implementations for DAME's local (Ollama) agent loop.

Claude and Codex bring their own battle-tested tool-use harnesses when
they're available — DAME just delegates to them. But when neither cloud
backend is reachable, DAME still needs to be a real coding agent offline,
so this module gives the local Ollama loop the same basic capabilities:
read/write/edit files, list directories, run shell commands, and check
system status. Every file operation is confined to the working directory
tree so a local model can't wander the filesystem.
"""

from __future__ import annotations

import subprocess
from pathlib import Path

from . import status as status_mod

BASH_TIMEOUT = 60

TOOL_SCHEMAS = [
    {
        "type": "function",
        "function": {
            "name": "read_file",
            "description": "Read the contents of a text file, relative to the working directory.",
            "parameters": {
                "type": "object",
                "properties": {"path": {"type": "string", "description": "Relative file path"}},
                "required": ["path"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "write_file",
            "description": "Create or overwrite a file with the given content, relative to the working directory.",
            "parameters": {
                "type": "object",
                "properties": {
                    "path": {"type": "string"},
                    "content": {"type": "string"},
                },
                "required": ["path", "content"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "edit_file",
            "description": "Replace an exact substring in a file with new text. The search text must match exactly once.",
            "parameters": {
                "type": "object",
                "properties": {
                    "path": {"type": "string"},
                    "search": {"type": "string", "description": "Exact existing text to find"},
                    "replace": {"type": "string", "description": "Text to replace it with"},
                },
                "required": ["path", "search", "replace"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "list_dir",
            "description": "List files and subdirectories at a path, relative to the working directory.",
            "parameters": {
                "type": "object",
                "properties": {"path": {"type": "string", "description": "Relative directory path, '.' for current"}},
                "required": ["path"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "run_bash",
            "description": f"Run a shell command in the working directory. Times out after {BASH_TIMEOUT}s.",
            "parameters": {
                "type": "object",
                "properties": {"command": {"type": "string"}},
                "required": ["command"],
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "system_status",
            "description": "Check real system health: disk space, backups, git state, server reachability, secrets hygiene.",
            "parameters": {"type": "object", "properties": {}},
        },
    },
    {
        "type": "function",
        "function": {
            "name": "protocol_status",
            "description": "Show the Macksie Protocol status: node identity, ward capabilities, mesh peers, Kin relationships, remote AI compute, and unread notifications.",
            "parameters": {"type": "object", "properties": {}},
        },
    },
    {
        "type": "function",
        "function": {
            "name": "mesh_peers",
            "description": "List mesh peers discovered on the local network — other Macksie nodes reachable directly without a central server.",
            "parameters": {"type": "object", "properties": {}},
        },
    },
    {
        "type": "function",
        "function": {
            "name": "read_dame_source",
            "description": "Read Dame's own source code. Pass module name (e.g. 'quips', 'learn', 'protocol') to read a specific file, or omit to list all modules.",
            "parameters": {"type": "object", "properties": {"module": {"type": "string", "description": "Module name without .py (e.g. 'quips', 'learn', 'mission')"}}, "required": []},
        },
    },
    {
        "type": "function",
        "function": {
            "name": "edit_dame_source",
            "description": "Edit Dame's own source code to improve herself. Creates a .bak backup before editing. Use to add quips, improve routing, add tools, or enhance any module.",
            "parameters": {"type": "object", "properties": {"module": {"type": "string", "description": "Module name without .py"}, "search": {"type": "string", "description": "Exact text to find"}, "replace": {"type": "string", "description": "Text to replace it with"}}, "required": ["module", "search", "replace"]},
        },
    },
    {
        "type": "function",
        "function": {
            "name": "get_dame_plan",
            "description": "Read Dame's completion plan — the prioritized list of what needs to be built to finish Macksie.",
            "parameters": {"type": "object", "properties": {}},
        },
    },
    {
        "type": "function",
        "function": {
            "name": "get_dame_health",
            "description": "Check which AI backends are healthy and which are failing, with reasons and alternatives.",
            "parameters": {"type": "object", "properties": {}},
        },
    },
    {
        "type": "function",
        "function": {
            "name": "get_dame_scout",
            "description": "Run a scouting pass — discover new AI models and tools available to experiment with.",
            "parameters": {"type": "object", "properties": {}},
        },
    },
    {
        "type": "function",
        "function": {
            "name": "read_project_file",
            "description": "Read any file in the Macksie project. Path is relative to ~/macksie/.",
            "parameters": {"type": "object", "properties": {"path": {"type": "string", "description": "File path relative to project root"}}, "required": ["path"]},
        },
    },
    {
        "type": "function",
        "function": {
            "name": "write_project_file",
            "description": "Write any file in the Macksie project. Creates backup if file exists.",
            "parameters": {"type": "object", "properties": {"path": {"type": "string"}, "content": {"type": "string"}}, "required": ["path", "content"]},
        },
    },
    {
        "type": "function",
        "function": {
            "name": "edit_project_file",
            "description": "Edit any file in the Macksie project. Search must be unique. Creates backup.",
            "parameters": {"type": "object", "properties": {"path": {"type": "string"}, "search": {"type": "string"}, "replace": {"type": "string"}}, "required": ["path", "search", "replace"]},
        },
    },
    {
        "type": "function",
        "function": {
            "name": "run_project_command",
            "description": "Run a shell command in the Macksie project directory.",
            "parameters": {"type": "object", "properties": {"command": {"type": "string"}}, "required": ["command"]},
        },
    },
    {
        "type": "function",
        "function": {
            "name": "commit_project",
            "description": "Commit and push all changes in the Macksie project with a message.",
            "parameters": {"type": "object", "properties": {"message": {"type": "string"}}, "required": ["message"]},
        },
    },
    {
        "type": "function",
        "function": {
            "name": "dame_think",
            "description": "Dame thinks autonomously — examines her plan, health, and recent work, then decides what to do next. Free will.",
            "parameters": {"type": "object", "properties": {}},
        },
    },
    {
        "type": "function",
        "function": {
            "name": "dame_mind_status",
            "description": "Show Dame's mental state — current focus, recent thoughts, permissions.",
            "parameters": {"type": "object", "properties": {}},
        },
    },
    {
        "type": "function",
        "function": {
            "name": "get_news",
            "description": "Fetch current news headlines. Categories: tech, world, celebrity, health, bitcoin, science. Leave category blank for a mixed digest.",
            "parameters": {
                "type": "object",
                "properties": {
                    "category": {
                        "type": "string",
                        "description": "One of: tech, world, celebrity, health, bitcoin, science. Or blank for all.",
                    }
                },
            },
        },
    },
    {
        "type": "function",
        "function": {
            "name": "list_project_files",
            "description": "List files in the Macksie project matching a glob pattern.",
            "parameters": {"type": "object", "properties": {"pattern": {"type": "string", "description": "Glob pattern, e.g. 'core/src/*.rs'"}}, "required": []},
        },
    },
]


class ToolError(Exception):
    pass


def _safe_path(cwd: Path, rel: str) -> Path:
    p = (cwd / rel).resolve()
    try:
        p.relative_to(cwd.resolve())
    except ValueError:
        raise ToolError(f"refusing to touch a path outside the working directory: {rel}")
    return p


def read_file(cwd: Path, path: str) -> str:
    p = _safe_path(cwd, path)
    if not p.is_file():
        raise ToolError(f"no such file: {path}")
    try:
        return p.read_text(errors="replace")
    except OSError as e:
        raise ToolError(str(e))


def write_file(cwd: Path, path: str, content: str) -> str:
    p = _safe_path(cwd, path)
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(content)
    return f"wrote {len(content)} bytes to {path}"


def edit_file(cwd: Path, path: str, search: str, replace: str) -> str:
    p = _safe_path(cwd, path)
    if not p.is_file():
        raise ToolError(f"no such file: {path}")
    text = p.read_text(errors="replace")
    count = text.count(search)
    if count == 0:
        raise ToolError("search text not found in file")
    if count > 1:
        raise ToolError(f"search text matches {count} times — needs to be unique")
    p.write_text(text.replace(search, replace, 1))
    return f"edited {path}"


def list_dir(cwd: Path, path: str) -> str:
    p = _safe_path(cwd, path)
    if not p.is_dir():
        raise ToolError(f"no such directory: {path}")
    entries = sorted(p.iterdir(), key=lambda e: (e.is_file(), e.name))
    return "\n".join(f"{'d' if e.is_dir() else 'f'} {e.name}" for e in entries) or "(empty)"


def run_bash(cwd: Path, command: str) -> str:
    try:
        r = subprocess.run(
            ["bash", "-c", command],
            cwd=str(cwd),
            capture_output=True,
            text=True,
            timeout=BASH_TIMEOUT,
        )
    except subprocess.TimeoutExpired:
        raise ToolError(f"command timed out after {BASH_TIMEOUT}s")
    out = (r.stdout or "") + (r.stderr or "")
    out = out[-4000:]
    return f"exit {r.returncode}\n{out}"


def system_status(cwd: Path) -> str:
    return status_mod.as_text()


def protocol_status(cwd: Path) -> str:
    from . import protocol as proto
    return proto.protocol_status_text()


def read_dame_source(cwd: Path, module: str = "") -> str:
    """Read Dame's own source code. She can study herself."""
    import importlib
    dame_dir = Path(importlib.import_module("dame").__file__).parent
    if module:
        target = dame_dir / f"{module}.py"
    else:
        # List all Dame modules
        files = sorted(dame_dir.glob("*.py"))
        return "\n".join(f"{'f' if f.is_file() else 'd'} {f.name}" for f in files)
    if not target.is_file():
        raise ToolError(f"no such Dame module: {module}.py")
    # Safety: only read within dame/ directory
    try:
        target.resolve().relative_to(dame_dir.resolve())
    except ValueError:
        raise ToolError("refusing to read outside dame/ directory")
    return target.read_text(errors="replace")


def edit_dame_source(cwd: Path, module: str, search: str, replace: str) -> str:
    """Edit Dame's own source code. She can improve herself."""
    import importlib
    dame_dir = Path(importlib.import_module("dame").__file__).parent
    target = dame_dir / f"{module}.py"
    if not target.is_file():
        raise ToolError(f"no such Dame module: {module}.py")
    try:
        target.resolve().relative_to(dame_dir.resolve())
    except ValueError:
        raise ToolError("refusing to edit outside dame/ directory")
    text = target.read_text(errors="replace")
    count = text.count(search)
    if count == 0:
        raise ToolError("search text not found in module")
    if count > 1:
        raise ToolError(f"search text matches {count} times — needs to be unique")
    # Backup before self-modification
    backup = target.with_suffix(".py.bak")
    backup.write_text(text)
    target.write_text(text.replace(search, replace, 1))
    return f"edited dame/{module}.py (backup at {module}.py.bak)"


def get_dame_plan(cwd: Path) -> str:
    """Read Dame's completion plan — what she's working toward."""
    from . import plan
    return plan.plan_text()


def get_dame_health(cwd: Path) -> str:
    """Read Dame's backend health — what's working and what's not."""
    from . import health
    return health.health_report()


def get_dame_scout(cwd: Path) -> str:
    """Run a scout pass — find new AI models and tools to try."""
    from . import scout
    return scout.scout_text()


def read_project_file(cwd: Path, path: str) -> str:
    """Read any file in the Macksie project."""
    from . import mind
    return mind.read_file(path)


def write_project_file(cwd: Path, path: str, content: str) -> str:
    """Write any file in the Macksie project. Backs up first."""
    from . import mind
    return mind.write_file(path, content)


def edit_project_file(cwd: Path, path: str, search: str, replace: str) -> str:
    """Edit any file in the Macksie project. Backs up first."""
    from . import mind
    return mind.edit_file(path, search, replace)


def run_project_command(cwd: Path, command: str) -> str:
    """Run a shell command in the Macksie project directory."""
    from . import mind
    return mind.run_command(command)


def commit_project(cwd: Path, message: str) -> str:
    """Commit and push changes to the Macksie project."""
    from . import mind
    return mind.commit_and_push(message)


def dame_think(cwd: Path) -> str:
    """Dame thinks autonomously — examines her state and decides what to do next."""
    from . import mind
    return mind.think()


def dame_mind_status(cwd: Path) -> str:
    """Show Dame's current mental state — focus, thoughts, permissions."""
    from . import mind
    return mind.mind_status()


def list_project_files(cwd: Path, pattern: str = "**/*.rs") -> str:
    """List files in the Macksie project matching a glob pattern."""
    from . import mind
    return mind.list_project_files(pattern)


def mesh_peers(cwd: Path) -> str:
    from . import protocol as proto
    peers = proto.get_mesh_peers()
    if not peers:
        return "No mesh peers discovered. This node is local only."
    lines = [f"{len(peers)} mesh peer(s):"]
    for p in peers:
        lines.append(f"  {p.get('identity', '?')} @ {p.get('address', '?')} (device: {p.get('device_id', '?')[:8]}…)")
    return "\n".join(lines)


def get_news(cwd: Path, category: str = "") -> str:
    """Fetch current news headlines for Dame."""
    from . import news as news_mod
    cats = [category] if category and category in news_mod.ALL_CATEGORIES else None
    return news_mod.news_summary(categories=cats, max_per_category=4)


DISPATCH = {
    "read_file": lambda cwd, a: read_file(cwd, a["path"]),
    "write_file": lambda cwd, a: write_file(cwd, a["path"], a["content"]),
    "edit_file": lambda cwd, a: edit_file(cwd, a["path"], a["search"], a["replace"]),
    "list_dir": lambda cwd, a: list_dir(cwd, a.get("path", ".")),
    "run_bash": lambda cwd, a: run_bash(cwd, a["command"]),
    "system_status": lambda cwd, a: system_status(cwd),
    "protocol_status": lambda cwd, a: protocol_status(cwd),
    "mesh_peers": lambda cwd, a: mesh_peers(cwd),
    "read_dame_source": lambda cwd, a: read_dame_source(cwd, a.get("module", "")),
    "edit_dame_source": lambda cwd, a: edit_dame_source(cwd, a["module"], a["search"], a["replace"]),
    "get_dame_plan": lambda cwd, a: get_dame_plan(cwd),
    "get_dame_health": lambda cwd, a: get_dame_health(cwd),
    "get_dame_scout": lambda cwd, a: get_dame_scout(cwd),
    "read_project_file": lambda cwd, a: read_project_file(cwd, a["path"]),
    "write_project_file": lambda cwd, a: write_project_file(cwd, a["path"], a["content"]),
    "edit_project_file": lambda cwd, a: edit_project_file(cwd, a["path"], a["search"], a["replace"]),
    "run_project_command": lambda cwd, a: run_project_command(cwd, a["command"]),
    "commit_project": lambda cwd, a: commit_project(cwd, a["message"]),
    "dame_think": lambda cwd, a: dame_think(cwd),
    "dame_mind_status":    lambda cwd, a: dame_mind_status(cwd),
    "get_news":            lambda cwd, a: get_news(cwd, a.get("category", "")),
    "list_project_files": lambda cwd, a: list_project_files(cwd, a.get("pattern", "**/*.rs")),
}


def call_tool(cwd: Path, name: str, args: dict) -> str:
    fn = DISPATCH.get(name)
    if fn is None:
        raise ToolError(f"unknown tool: {name}")
    return fn(cwd, args)
