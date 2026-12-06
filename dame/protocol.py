"""Macksie Protocol awareness for DAME.

Dame should know what she runs on. This module lets her:
  - Query the local Core's protocol info and node manifest
  - Discover mesh peers and other Macksie nodes
  - Find Ollama instances on the mesh for shared compute
  - Announce Dame as a protocol-aware service
  - Read the Macksie folklore and charter for context

Every function fails soft — Dame never crashes because the Core
is unreachable. She just reports what she can see.

Kin protocol: Trust between brains. Each node proves identity with
Ed25519 signatures. Relationships are signed capabilities. Grants and
revocations flow through the mesh. When Scarlett accepts Maxwell as
kin, both nodes update their ledgers. When access is revoked, both
nodes agree the future is closed. The protocol is the trust fabric
that lets the mind coordinate across infinite forks.
"""

from __future__ import annotations

import json
import subprocess
import urllib.request
import urllib.error
from dataclasses import dataclass, field
from pathlib import Path

CORE_URL = "http://127.0.0.1:7331"
TIMEOUT = 3


def _get_json(path: str) -> dict | list | None:
    """Fetch JSON from the local Core API. Returns None on any failure."""
    try:
        req = urllib.request.Request(f"{CORE_URL}{path}")
        with urllib.request.urlopen(req, timeout=TIMEOUT) as resp:
            return json.loads(resp.read().decode())
    except Exception:  # noqa: BLE001
        return None


@dataclass
class NodeInfo:
    identity: str = "unknown"
    device_id: str = "unknown"
    protocol_version: int = 0
    message_types: list[str] = field(default_factory=list)
    wards: list[dict] = field(default_factory=list)
    relay: bool = False
    storage_used: int = 0
    description: str = ""
    online: bool = False


def get_node_info() -> NodeInfo:
    """Query the local Core for protocol info and node manifest."""
    info = _get_json("/api/v1/protocol/info")
    if not info:
        return NodeInfo()

    announce = _get_json("/api/v1/protocol/announce")
    wards = []
    if announce and isinstance(announce, dict):
        payload = announce.get("payload", {})
        wards = payload.get("capabilities", [])

    return NodeInfo(
        identity=info.get("identity", "unknown"),
        device_id=info.get("device_id", "unknown"),
        protocol_version=info.get("version", 0),
        message_types=info.get("message_types", []),
        wards=wards,
        relay=False,
        description=info.get("description", ""),
        online=True,
    )


def get_mesh_peers() -> list[dict]:
    """Get mesh peers discovered on the local network.
    
    The brain is the node. Each device is a brain. The mesh is the mind.
    These are the other brains the network has found. Always looking for
    another Macksie server.
    """
    data = _get_json("/api/v1/mesh/peers")
    if isinstance(data, list):
        return data
    return []


def discover_nodes() -> list[dict]:
    """Use the protocol discover endpoint to find Macksie nodes."""
    data = _get_json("/api/v1/protocol/discover")
    if isinstance(data, list):
        return data
    return []


def find_mesh_ollama() -> list[dict]:
    """Look for Ollama instances on mesh peers.

    Probes each peer's address on port 11434 (Ollama's default)
    to see if they're running Ollama. Returns a list of available
    remote compute nodes.
    """
    peers = get_mesh_peers()
    available = []

    for peer in peers:
        address = peer.get("address", "")
        if not address:
            continue

        # Extract host from address (may be host:port format)
        host = address.split(":")[0] if ":" in address else address

        # Probe Ollama on the peer
        try:
            req = urllib.request.Request(f"http://{host}:11434/api/tags")
            with urllib.request.urlopen(req, timeout=2) as resp:
                models = json.loads(resp.read().decode())
                model_names = [m.get("name", "?") for m in models.get("models", [])]
                available.append({
                    "peer": peer.get("identity", "unknown"),
                    "device_id": peer.get("device_id", "unknown"),
                    "address": f"{host}:11434",
                    "models": model_names,
                })
        except Exception:  # noqa: BLE001
            continue

    return available


def get_relationships() -> list[dict]:
    """Get this node's Kin relationships.
    
    Kin is trust between brains. Maxwell trusts Scarlett. Scarlett trusts
    Maxwell. The grants are signed. The revocations are signed. Both nodes
    agree on the future — even if they're offline when the agreement is made.
    The continuity ledger remembers.
    """
    data = _get_json("/api/v1/kin/relationships")
    if isinstance(data, list):
        return data
    return []


def get_notifications(unread_only: bool = True) -> list[dict]:
    """Get notifications from the Core."""
    data = _get_json("/api/v1/notifications")
    if isinstance(data, list):
        if unread_only:
            return [n for n in data if not n.get("read", False)]
        return data
    return []


def get_identity() -> dict | None:
    """Get this node's identity."""
    return _get_json("/api/v1/identity")


def get_health() -> dict | None:
    """Check if the Core is healthy."""
    return _get_json("/api/v1/health")


def read_charter_summary() -> str:
    """Read a short summary of the Macksie Charter."""
    charter_path = Path.home() / "macksie" / "docs" / "MACKSIE_CHARTER.md"
    if charter_path.exists():
        try:
            text = charter_path.read_text(errors="ignore")
            # Return the first 500 chars as a summary
            return text[:500] + "..." if len(text) > 500 else text
        except OSError:
            pass
    return "Charter not available locally."


def read_protocol_summary() -> str:
    """Read a short summary of the Macksie Protocol spec."""
    spec_path = Path.home() / "macksie" / "docs" / "MACKSIE_PROTOCOL_V1.md"
    if spec_path.exists():
        try:
            text = spec_path.read_text(errors="ignore")
            return text[:500] + "..." if len(text) > 500 else text
        except OSError:
            pass
    return "Protocol spec not available locally."


def protocol_status_text() -> str:
    """Human-readable protocol status for the dashboard.
    
    The brain reports to itself. How many other brains are online?
    How many kin relationships are active? The mind is self-aware.
    """
    node = get_node_info()
    if not node.online:
        return "⚠ Macksie Core not reachable — protocol offline"

    lines = [
        f"Macksie Protocol v{node.protocol_version} — {node.identity}",
        f"  {len(node.message_types)} message types, {len(node.wards)} wards advertised",
    ]

    peers = get_mesh_peers()
    if peers:
        lines.append(f"  mesh peers: {len(peers)}")
        for p in peers[:3]:
            lines.append(f"    {p.get('identity', '?')} ({p.get('address', '?')})")
    else:
        lines.append("  mesh peers: none discovered")

    relationships = get_relationships()
    active = [r for r in relationships if r.get("state") == "Active"]
    lines.append(f"  kin relationships: {len(relationships)} ({len(active)} active)")

    remote_compute = find_mesh_ollama()
    if remote_compute:
        lines.append(f"  remote AI compute: {len(remote_compute)} node(s)")
        for rc in remote_compute[:3]:
            models_str = ", ".join(rc["models"][:3])
            lines.append(f"    {rc['peer']}: {models_str}")

    notifications = get_notifications(unread_only=True)
    if notifications:
        lines.append(f"  unread notifications: {len(notifications)}")

    return "\n".join(lines)
