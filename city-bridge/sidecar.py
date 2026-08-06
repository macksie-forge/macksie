#!/usr/bin/env python3
"""Macksie City Bridge Sidecar.

Mediates between Luanti Lua mods and the Macksie Keep.

Listens on localhost:7340. Holds the Bridge session token and
Ed25519 device key — Lua never touches either.

Usage:
    python3 sidecar.py                          # default: localhost:7340
    python3 sidecar.py --port 7340 --keep-url http://127.0.0.1:7331
"""

import argparse
import base64
import hashlib
import json
import os
import sys
import time
from pathlib import Path

import requests
from flask import Flask, jsonify, request as flask_request
from nacl.signing import SigningKey

# ---------------------------------------------------------------------------
# Configuration
# ---------------------------------------------------------------------------

DEFAULT_PORT = 7340
DEFAULT_KEEP_URL = "http://127.0.0.1:7331"
BRIDGE_VERSION = 0
GAME_NAME = "kingdom"

STATE_DIR = Path(os.environ.get(
    "MACKSIE_STATE_DIR",
    Path.home() / ".config" / "macksie"
))

app = Flask(__name__)

# ---------------------------------------------------------------------------
# State
# ---------------------------------------------------------------------------

class SidecarState:
    def __init__(self):
        self.keep_url = DEFAULT_KEEP_URL
        self.session_id = None
        self.identity = None
        self.device_id = None
        self.signing_key = None
        self.keep_connected = False
        self.last_error = None

state = SidecarState()

# ---------------------------------------------------------------------------
# Key and identity loading
# ---------------------------------------------------------------------------

def load_keys():
    """Load Ed25519 signing key from keys.json."""
    keys_path = STATE_DIR / "keys.json"
    if not keys_path.exists():
        print(f"ERROR: {keys_path} not found", file=sys.stderr)
        sys.exit(1)

    with open(keys_path) as f:
        data = json.load(f)

    private_key_b64 = data.get("private_key")
    if not private_key_b64:
        print("ERROR: no private_key in keys.json", file=sys.stderr)
        sys.exit(1)

    seed = base64.b64decode(private_key_b64)
    state.signing_key = SigningKey(seed)
    print(f"  Signing key loaded (public: {state.signing_key.verify_key.encode().hex()[:16]}...)")


def load_identity():
    """Load identity from identity.json."""
    path = STATE_DIR / "identity.json"
    if not path.exists():
        print(f"WARNING: {path} not found, using default")
        state.identity = "unknown@macksie.local"
        return

    with open(path) as f:
        data = json.load(f)

    state.identity = data.get("identity", "unknown@macksie.local")
    print(f"  Identity: {state.identity}")


def load_device_id():
    """Load device ID from device.json."""
    path = STATE_DIR / "device.json"
    if not path.exists():
        print(f"WARNING: {path} not found, using default")
        state.device_id = "unknown-device"
        return

    with open(path) as f:
        data = json.load(f)

    state.device_id = data.get("device_id", "unknown-device")
    print(f"  Device: {state.device_id}")


# ---------------------------------------------------------------------------
# Bridge operations
# ---------------------------------------------------------------------------

def sign_message(message_bytes):
    """Sign a message with the device Ed25519 key. Returns base64 signature."""
    signed = state.signing_key.sign(message_bytes)
    return base64.b64encode(signed.signature).decode("ascii")


def check_keep_health():
    """Check if the Keep is reachable and healthy."""
    try:
        r = requests.get(f"{state.keep_url}/health", timeout=3)
        state.keep_connected = r.status_code == 200
        return state.keep_connected
    except Exception as e:
        state.keep_connected = False
        state.last_error = str(e)
        return False


def open_bridge_session():
    """Open a Bridge session with the Keep using Ed25519 authentication."""
    if not state.signing_key or not state.identity or not state.device_id:
        return False, "keys/identity/device not loaded"

    now = int(time.time())
    fingerprint = f"sha256:city-bridge-{state.device_id}"

    # Build the proof payload (what gets signed)
    proof = {
        "identity": state.identity,
        "device_id": state.device_id,
        "device_fingerprint": fingerprint,
        "requested_at_unix": now,
    }
    proof_bytes = json.dumps(proof, separators=(",", ":"), sort_keys=True).encode("utf-8")
    signature = sign_message(proof_bytes)

    # Build the Bridge envelope
    envelope = {
        "bridge_version": BRIDGE_VERSION,
        "game": GAME_NAME,
        "payload": {
            "identity": state.identity,
            "device_id": state.device_id,
            "device_fingerprint": fingerprint,
            "requested_at_unix": now,
            "signature": signature,
        }
    }

    try:
        r = requests.post(
            f"{state.keep_url}/api/v1/bridge/session",
            json=envelope,
            timeout=5,
        )
        if r.status_code != 200:
            state.last_error = f"session request: {r.status_code} {r.text[:200]}"
            return False, state.last_error

        data = r.json()
        session_id = data.get("payload", {}).get("session_id")
        if not session_id:
            state.last_error = "no session_id in grant"
            return False, state.last_error

        state.session_id = session_id
        print(f"  Session opened: {session_id[:24]}...")
        return True, None

    except Exception as e:
        state.last_error = str(e)
        return False, str(e)


def bridge_call(endpoint, payload=None):
    """Make an authenticated Bridge call to the Keep.

    Wraps the payload in a Bridge envelope with the active session_id.
    Returns (response_data, error_string).
    """
    if not state.session_id:
        return None, "no active session"

    envelope = {
        "bridge_version": BRIDGE_VERSION,
        "session_id": state.session_id,
        "game": GAME_NAME,
        "payload": payload or {},
    }

    try:
        r = requests.post(
            f"{state.keep_url}/api/v1/bridge/{endpoint}",
            json=envelope,
            timeout=10,
        )
        if r.status_code != 200:
            return None, f"{r.status_code}: {r.text[:500]}"
        return r.json(), None
    except Exception as e:
        return None, str(e)


# ---------------------------------------------------------------------------
# HTTP endpoints (for Luanti Lua mods)
# ---------------------------------------------------------------------------

@app.route("/status", methods=["GET"])
def get_status():
    """Return sidecar status. Lua mods poll this to check connection."""
    return jsonify({
        "status": "ok",
        "bridge_connected": state.keep_connected,
        "session_active": state.session_id is not None,
        "identity": state.identity,
        "device_id": state.device_id,
        "keep_url": state.keep_url,
        "sidecar_url": f"http://127.0.0.1:{DEFAULT_PORT}",
    })


@app.route("/session/open", methods=["POST"])
def session_open():
    """Open a Bridge session. Called when a player joins the world."""
    if state.session_id:
        return jsonify({
            "status": "granted",
            "session_id": state.session_id,
            "identity": state.identity,
        })

    if not check_keep_health():
        return jsonify({
            "status": "denied",
            "reason": f"Keep not reachable at {state.keep_url}",
        }), 502

    ok, err = open_bridge_session()
    if ok:
        return jsonify({
            "status": "granted",
            "session_id": state.session_id,
            "identity": state.identity,
        })
    else:
        return jsonify({
            "status": "denied",
            "reason": err,
        }), 403


@app.route("/session/close", methods=["POST"])
def session_close():
    """Close the Bridge session."""
    state.session_id = None
    print("  Session closed by client")
    return jsonify({"status": "closed"})


@app.route("/bridge/<path:endpoint>", methods=["POST"])
def bridge_proxy(endpoint):
    """Proxy a Bridge call to the Keep with session authentication."""
    body = flask_request.get_json(silent=True) or {}
    payload = body.get("payload", {})

    # Auto-inject identity for endpoints that require it
    if endpoint in ("portrait", "chronicle/read") and "identity" not in payload:
        payload["identity"] = state.identity

    data, err = bridge_call(endpoint, payload)
    if err:
        # If session expired, try reopening
        if "session" in err.lower() and "not found" in err.lower():
            print(f"  Session expired, reopening...")
            ok, reopen_err = open_bridge_session()
            if ok:
                data, err = bridge_call(endpoint, payload)

    if err:
        return jsonify({"error": err}), 502

    # Flatten the response for Lua — extract the payload
    response_payload = data.get("payload", data)
    return jsonify(response_payload)


@app.route("/photo-wall", methods=["GET"])
def photo_wall():
    """Return normalized photo-wall records for the Manor display.

    Queries the Keep's vault/gallery endpoint through the Bridge
    session and returns records suitable for Luanti photo frames.
    Private photos are excluded by the Keep — only gallery-worthy
    photos are returned.

    Lua mods call: GET http://127.0.0.1:7340/photo-wall
    """
    if not state.session_id:
        # Try to open a session
        if not check_keep_health():
            return jsonify({
                "status": "offline",
                "reason": "Macksie Core is not reachable",
                "photos": [],
            }), 503

        ok, err = open_bridge_session()
        if not ok:
            return jsonify({
                "status": "denied",
                "reason": err,
                "photos": [],
            }), 403

    data, err = bridge_call("vault/load", {"limit": 20})
    if err:
        # Session expired — try reopening
        if "session" in err.lower() and "not found" in err.lower():
            ok, reopen_err = open_bridge_session()
            if ok:
                data, err = bridge_call("vault/load", {"limit": 20})

    if err:
        return jsonify({
            "status": "error",
            "reason": err,
            "photos": [],
        }), 502

    # Normalize Bridge response into photo-wall records.
    # Filter: only gallery-worthy photos appear on the Manor wall.
    # Read gallery file IDs from the seed manifest if available.
    gallery_ids = None
    manifest_path = os.environ.get("MACKSIE_DEMO_MANIFEST", "")
    if manifest_path and os.path.exists(manifest_path):
        try:
            with open(manifest_path) as f:
                manifest = json.load(f)
            gallery_ids = set(manifest.get("gallery_file_ids", []))
        except Exception:
            pass

    raw_photos = data.get("payload", [])
    photos = []
    for p in raw_photos:
        # Filter: if manifest gallery IDs are available, use them.
        # Otherwise fall back to the gallery_worthy field from the Keep.
        if gallery_ids is not None:
            if p.get("file_id", "") not in gallery_ids:
                continue
        elif not p.get("gallery_worthy", False):
            continue
        photos.append({
            "file_id": p.get("file_id", ""),
            "file_name": p.get("file_name", "Untitled"),
            "content_type": p.get("content_type", "image/png"),
            "size_bytes": p.get("size_bytes", 0),
            "gallery_worthy": p.get("gallery_worthy", False),
            "uploaded_at_unix": p.get("uploaded_at_unix", 0),
            "creator": state.identity,
        })

    return jsonify({
        "status": "ok",
        "identity": state.identity,
        "photo_count": len(photos),
        "photos": photos,
    })


@app.route("/photo-wall/interact", methods=["POST"])
def photo_wall_interact():
    """Publish a Chronicle event when a player interacts with a photo.

    Lua mods POST: {"file_id": "...", "file_name": "...", "action": "viewed"}
    """
    body = flask_request.get_json(silent=True) or {}
    file_id = body.get("file_id", "unknown")
    file_name = body.get("file_name", "Untitled")
    action = body.get("action", "viewed")

    if not state.session_id:
        return jsonify({"status": "error", "reason": "no active session"}), 403

    import time as _time
    event_id = f"photo-{action}-{file_id}-{int(_time.time())}"
    title = f"{action.capitalize()} '{file_name}' on the Manor wall"

    data, err = bridge_call("chronicle/publish", {
        "event_id": event_id,
        "event_type": f"kingdom.photo.{action}",
        "title": title,
        "occurred_at_unix": int(_time.time()),
        "payload_hash": f"sha256:{file_id}",
        "visibility": "public",
        "tags": ["photo-wall", "killer-demo"],
        "participants": [],
        "signature": "city-sidecar",
    })

    if err:
        return jsonify({"status": "error", "reason": err}), 502

    return jsonify({
        "status": "ok",
        "event_id": event_id,
        "title": title,
    })


# ---------------------------------------------------------------------------
# Health check loop (background thread)
# ---------------------------------------------------------------------------

def health_loop():
    """Periodically check Keep health and reopen session if needed."""
    while True:
        time.sleep(10)
        was_connected = state.keep_connected
        check_keep_health()

        if state.keep_connected and not state.session_id:
            print("  Keep reconnected, opening session...")
            ok, err = open_bridge_session()
            if not ok:
                print(f"  Session reopen failed: {err}")

        if not state.keep_connected and was_connected:
            print("  Keep disconnected")
            state.session_id = None


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------

def main():
    parser = argparse.ArgumentParser(description="Macksie City Bridge Sidecar")
    parser.add_argument("--port", type=int, default=DEFAULT_PORT)
    parser.add_argument("--keep-url", default=DEFAULT_KEEP_URL)
    args = parser.parse_args()

    state.keep_url = args.keep_url

    print("MACKSIE CITY BRIDGE SIDECAR")
    print("===========================")
    print(f"  Keep: {state.keep_url}")
    print(f"  Sidecar: http://127.0.0.1:{args.port}")
    print(f"  State: {STATE_DIR}")
    print()

    # Load keys and identity
    load_keys()
    load_identity()
    load_device_id()
    print()

    # Check Keep health
    if check_keep_health():
        print(f"  Keep health: OK")
        ok, err = open_bridge_session()
        if ok:
            print(f"  Bridge session: GRANTED")
        else:
            print(f"  Bridge session: FAILED ({err})")
    else:
        print(f"  Keep health: UNREACHABLE")
        print(f"  Will retry when Keep comes online")
    print()

    # Start health check in background thread
    import threading
    t = threading.Thread(target=health_loop, daemon=True)
    t.start()

    # Start Flask server
    print(f"  Listening on http://127.0.0.1:{args.port}")
    print(f"  Luanti mods can connect to the sidecar")
    print()
    app.run(host="127.0.0.1", port=args.port, debug=False)


if __name__ == "__main__":
    main()
