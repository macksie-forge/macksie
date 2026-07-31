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


def mesh_peers(cwd: Path) -> str:
    from . import protocol as proto
    peers = proto.get_mesh_peers()
    if not peers:
        return "No mesh peers discovered. This node is local only."
    lines = [f"{len(peers)} mesh peer(s):"]
    for p in peers:
        lines.append(f"  {p.get('identity', '?')} @ {p.get('address', '?')} (device: {p.get('device_id', '?')[:8]}…)")
    return "\n".join(lines)


DISPATCH = {
    "read_file": lambda cwd, a: read_file(cwd, a["path"]),
    "write_file": lambda cwd, a: write_file(cwd, a["path"], a["content"]),
    "edit_file": lambda cwd, a: edit_file(cwd, a["path"], a["search"], a["replace"]),
    "list_dir": lambda cwd, a: list_dir(cwd, a.get("path", ".")),
    "run_bash": lambda cwd, a: run_bash(cwd, a["command"]),
    "system_status": lambda cwd, a: system_status(cwd),
    "protocol_status": lambda cwd, a: protocol_status(cwd),
    "mesh_peers": lambda cwd, a: mesh_peers(cwd),
}


def call_tool(cwd: Path, name: str, args: dict) -> str:
    fn = DISPATCH.get(name)
    if fn is None:
        raise ToolError(f"unknown tool: {name}")
    return fn(cwd, args)
