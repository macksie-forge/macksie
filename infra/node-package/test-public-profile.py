#!/usr/bin/env python3
"""Verification tests for the Macksie public profile server.

Tests the seven required properties:
1. An unclaimed node does not serve a personal profile (readyz fails).
2. A claimed node can load its public identity.
3. /healthz reports process health.
4. /readyz fails safely when required profile state is unavailable.
5. /readyz succeeds when the claimed profile is available.
6. No private key material appears in public-profile responses.
7. The public profile remains tied to the local node state.

Runs as a standalone script with no external dependencies beyond stdlib.
Each test creates an isolated temporary environment so the live system
is never touched.

Usage:
    python3 test-public-profile.py
    python3 test-public-profile.py -v
"""

import json
import os
import signal
import subprocess
import sys
import tempfile
import time
import urllib.request
import urllib.error
from pathlib import Path

VERBOSE = "-v" in sys.argv

PASS = 0
FAIL = 0
SERVERS = []


def log(msg):
    if VERBOSE:
        print(f"  {msg}")


def check(label, condition):
    global PASS, FAIL
    if condition:
        print(f"  PASS  {label}")
        PASS += 1
    else:
        print(f"  FAIL  {label}")
        FAIL += 1


def find_free_port():
    """Find an available TCP port."""
    import socket
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def get(url, timeout=5):
    """HTTP GET, returns (status_code, headers, body_text)."""
    req = urllib.request.Request(url, method="GET")
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            return resp.status, dict(resp.headers), resp.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, dict(e.headers), e.read().decode()
    except Exception as e:
        return 0, {}, str(e)


def start_profile_server(state_dir, profile_dir, port, claimed=True,
                          identity_data=None, core_health_port=None):
    """Start the profile server in a subprocess with isolated state."""
    env = os.environ.copy()
    env["MACKSIE_PROFILE_DIR"] = str(profile_dir)
    env["MACKSIE_STATE_DIR"] = str(state_dir)
    env["MACKSIE_PROFILE_PORT"] = str(port)
    env["MACKSIE_HOSTNAME"] = "test.macksie.com"
    env["MACKSIE_DISPLAY_NAME"] = "TestUser"
    env["MACKSIE_HANDLE"] = "@testuser"
    env["MACKSIE_IDENTITY_FILE"] = str(
        Path(state_dir) / ".config" / "macksie" / "identity.json"
    )

    if core_health_port:
        env["MACKSIE_CORE_HEALTH_URL"] = (
            f"http://127.0.0.1:{core_health_port}/health"
        )
    else:
        env["MACKSIE_CORE_HEALTH_URL"] = "http://127.0.0.1:1/health"

    if claimed:
        (Path(state_dir) / "claimed").touch()

    if identity_data:
        id_dir = Path(state_dir) / ".config" / "macksie"
        id_dir.mkdir(parents=True, exist_ok=True)
        (id_dir / "identity.json").write_text(json.dumps(identity_data))

    script_dir = Path(__file__).parent
    server_script = script_dir / "public-profile-server"

    proc = subprocess.Popen(
        [sys.executable, str(server_script)],
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    SERVERS.append(proc)

    # Wait for server to start
    for _ in range(30):
        time.sleep(0.1)
        try:
            req = urllib.request.Request(
                f"http://127.0.0.1:{port}/healthz", method="GET"
            )
            urllib.request.urlopen(req, timeout=1)
            return proc
        except Exception:
            continue

    raise RuntimeError(f"Profile server did not start on port {port}")


def start_mock_core(port):
    """Start a minimal mock Core health server."""
    script = f"""
import json
from http.server import HTTPServer, BaseHTTPRequestHandler

class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/health":
            body = json.dumps({{"status": "ok", "service": "macksie-core", "version": "test"}}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        else:
            self.send_error(404)
    def log_message(self, *args): pass

HTTPServer(("127.0.0.1", {port}), Handler).serve_forever()
"""
    proc = subprocess.Popen(
        [sys.executable, "-c", script],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    SERVERS.append(proc)

    for _ in range(30):
        time.sleep(0.1)
        try:
            urllib.request.urlopen(
                f"http://127.0.0.1:{port}/health", timeout=1
            )
            return proc
        except Exception:
            continue

    raise RuntimeError(f"Mock core did not start on port {port}")


def stop_all_servers():
    """Stop all started servers."""
    for proc in SERVERS:
        try:
            proc.send_signal(signal.SIGTERM)
            proc.wait(timeout=5)
        except Exception:
            try:
                proc.kill()
            except Exception:
                pass
    SERVERS.clear()


def make_profile_dir(tmpdir):
    """Create a minimal profile directory with a test template."""
    profile_dir = Path(tmpdir) / "public-profile"
    profile_dir.mkdir()
    template = """<!doctype html>
<html>
<head><title>{{DISPLAY_NAME}} — Keeper of Macksie</title></head>
<body>
<h1>{{DISPLAY_NAME}}</h1>
<div class="handle">{{HANDLE}}</div>
<div class="node-status">{{STATUS_TEXT}}</div>
<footer>Served from {{DISPLAY_NAME}}'s node · {{HOSTNAME}}</footer>
</body>
</html>"""
    (profile_dir / "profile.html").write_text(template)
    return profile_dir


# ── Test 1: Unclaimed node fails readyz ────────────────────────────────

def test_unclaimed_node_readyz_fails():
    print("\n1. Unclaimed node — /readyz should fail")
    port = find_free_port()
    core_port = find_free_port()

    with tempfile.TemporaryDirectory() as tmpdir:
        state_dir = Path(tmpdir) / "state"
        state_dir.mkdir()
        profile_dir = make_profile_dir(tmpdir)

        mock_core = start_mock_core(core_port)
        try:
            server = start_profile_server(
                state_dir, profile_dir, port,
                claimed=False, core_health_port=core_port
            )

            status, _, body = get(f"http://127.0.0.1:{port}/readyz")
            data = json.loads(body)

            check("readyz returns 503 for unclaimed node", status == 503)
            check("readyz status is 'not_ready'", data.get("status") == "not_ready")
            check("node_claimed is false",
                  data.get("checks", {}).get("node_claimed") is False)
        finally:
            stop_all_servers()


# ── Test 2: Claimed node loads identity ────────────────────────────────

def test_claimed_node_loads_identity():
    print("\n2. Claimed node — identity should be loadable")
    port = find_free_port()
    core_port = find_free_port()

    with tempfile.TemporaryDirectory() as tmpdir:
        state_dir = Path(tmpdir) / "state"
        state_dir.mkdir()
        profile_dir = make_profile_dir(tmpdir)

        identity = {"identity": "testuser.macksie.com", "type": "registered"}

        mock_core = start_mock_core(core_port)
        try:
            server = start_profile_server(
                state_dir, profile_dir, port,
                claimed=True, identity_data=identity,
                core_health_port=core_port
            )

            status, _, body = get(f"http://127.0.0.1:{port}/readyz")
            data = json.loads(body)

            check("readyz returns 200 for claimed node", status == 200)
            check("identity_loadable is true",
                  data.get("checks", {}).get("identity_loadable") is True)
            check("core_reachable is true",
                  data.get("checks", {}).get("core_reachable") is True)
            check("node_claimed is true",
                  data.get("checks", {}).get("node_claimed") is True)
        finally:
            stop_all_servers()


# ── Test 3: /healthz reports process health ────────────────────────────

def test_healthz_reports_health():
    print("\n3. /healthz — should confirm process is running")
    port = find_free_port()

    with tempfile.TemporaryDirectory() as tmpdir:
        state_dir = Path(tmpdir) / "state"
        state_dir.mkdir()
        profile_dir = make_profile_dir(tmpdir)

        try:
            server = start_profile_server(
                state_dir, profile_dir, port, claimed=False
            )

            status, headers, body = get(f"http://127.0.0.1:{port}/healthz")
            data = json.loads(body)

            check("healthz returns 200", status == 200)
            check("healthz status is 'ok'", data.get("status") == "ok")
            check("healthz reports service name",
                  data.get("service") == "macksie-public-profile")
            check("healthz reports uptime",
                  isinstance(data.get("uptime_seconds"), int))
            check("healthz has no-cache header",
                  "no-store" in headers.get("Cache-Control", ""))
        finally:
            stop_all_servers()


# ── Test 4: /readyz fails when Core unreachable ────────────────────────

def test_readyz_fails_when_core_unreachable():
    print("\n4. /readyz — should fail when Core is unreachable")
    port = find_free_port()

    with tempfile.TemporaryDirectory() as tmpdir:
        state_dir = Path(tmpdir) / "state"
        state_dir.mkdir()
        profile_dir = make_profile_dir(tmpdir)
        identity = {"identity": "testuser.macksie.com", "type": "registered"}

        try:
            # No mock core — Core is unreachable
            server = start_profile_server(
                state_dir, profile_dir, port,
                claimed=True, identity_data=identity,
                core_health_port=None
            )

            status, _, body = get(f"http://127.0.0.1:{port}/readyz")
            data = json.loads(body)

            check("readyz returns 503 when Core unreachable", status == 503)
            check("core_reachable is false",
                  data.get("checks", {}).get("core_reachable") is False)
            check("status is 'not_ready'",
                  data.get("status") == "not_ready")
        finally:
            stop_all_servers()


# ── Test 5: /readyz succeeds with all conditions met ───────────────────

def test_readyz_succeeds_when_ready():
    print("\n5. /readyz — should succeed when all conditions met")
    port = find_free_port()
    core_port = find_free_port()

    with tempfile.TemporaryDirectory() as tmpdir:
        state_dir = Path(tmpdir) / "state"
        state_dir.mkdir()
        profile_dir = make_profile_dir(tmpdir)
        identity = {"identity": "testuser.macksie.com", "type": "registered"}

        mock_core = start_mock_core(core_port)
        try:
            server = start_profile_server(
                state_dir, profile_dir, port,
                claimed=True, identity_data=identity,
                core_health_port=core_port
            )

            status, _, body = get(f"http://127.0.0.1:{port}/readyz")
            data = json.loads(body)

            check("readyz returns 200 when fully ready", status == 200)
            check("status is 'ready'", data.get("status") == "ready")
            checks = data.get("checks", {})
            check("all checks pass", all(checks.values()))
        finally:
            stop_all_servers()


# ── Test 6: No private key material in responses ───────────────────────

def test_no_secrets_in_responses():
    print("\n6. Security — no private key material in any response")
    port = find_free_port()
    core_port = find_free_port()

    with tempfile.TemporaryDirectory() as tmpdir:
        state_dir = Path(tmpdir) / "state"
        state_dir.mkdir()
        profile_dir = make_profile_dir(tmpdir)

        # Identity with sensitive-looking fields (only public fields)
        identity = {
            "identity": "testuser.macksie.com",
            "type": "registered",
            "signing_public_key": "pk-test-abc123",
        }

        mock_core = start_mock_core(core_port)
        try:
            server = start_profile_server(
                state_dir, profile_dir, port,
                claimed=True, identity_data=identity,
                core_health_port=core_port
            )

            # Check all public endpoints
            endpoints = ["/", "/health", "/healthz", "/readyz",
                         "/.well-known/macksie-node"]
            all_clean = True

            for ep in endpoints:
                _, _, body = get(f"http://127.0.0.1:{port}{ep}")
                forbidden = [
                    "PRIVATE KEY", "private_key", "signing_key",
                    "bearer", "auth-token", "/var/lib", "/home/",
                    "192.168.", "10.0.", "megadesk",
                ]
                for term in forbidden:
                    if term.lower() in body.lower():
                        check(f"{ep} does not contain '{term}'", False)
                        all_clean = False

            if all_clean:
                check("no private material in any public response", True)

            # Verify profile HTML uses injected display name, not hardcoded
            _, _, profile_body = get(f"http://127.0.0.1:{port}/")
            check("profile contains configured display name",
                  "TestUser" in profile_body)
            check("profile contains configured handle",
                  "@testuser" in profile_body)
            check("profile contains configured hostname",
                  "test.macksie.com" in profile_body)
        finally:
            stop_all_servers()


# ── Test 7: Profile tied to local node state ───────────────────────────

def test_profile_tied_to_node_state():
    print("\n7. Node binding — profile reflects local node state")
    port = find_free_port()
    core_port = find_free_port()

    with tempfile.TemporaryDirectory() as tmpdir:
        state_dir = Path(tmpdir) / "state"
        state_dir.mkdir()
        profile_dir = make_profile_dir(tmpdir)
        identity = {"identity": "testuser.macksie.com", "type": "registered"}

        mock_core = start_mock_core(core_port)
        try:
            server = start_profile_server(
                state_dir, profile_dir, port,
                claimed=True, identity_data=identity,
                core_health_port=core_port
            )

            # Profile should show NODE ONLINE when Core is up
            _, _, body = get(f"http://127.0.0.1:{port}/")
            check("profile shows NODE ONLINE when Core is up",
                  "NODE ONLINE" in body)

            # Kill the mock core
            mock_core.kill()
            mock_core.wait(timeout=3)
            time.sleep(0.5)

            # Profile should show NODE OFFLINE when Core is down
            _, _, body = get(f"http://127.0.0.1:{port}/")
            check("profile shows NODE OFFLINE when Core is down",
                  "NODE OFFLINE" in body)
        finally:
            stop_all_servers()


# ── Operator test: live system checks ──────────────────────────────────

def print_operator_checklist():
    """Print the manual operator checklist for reboot validation."""
    print("""

=== Operator Reboot Validation Checklist ===

These tests require the live system and cannot be fully automated.

1. BEFORE REBOOT:
   $ curl -s http://127.0.0.1:8080/healthz | python3 -m json.tool
   $ curl -s http://127.0.0.1:8080/readyz | python3 -m json.tool
   $ curl -s http://127.0.0.1:7331/health | python3 -m json.tool
   $ sudo systemctl status macksie-core
   $ sudo systemctl status macksie-node-public-profile
   $ sudo systemctl status cloudflared-macksie
   $ curl -sI https://maxwell.macksie.com/ | head -5

2. REBOOT:
   $ sudo reboot

3. AFTER REBOOT (wait 60s):
   $ curl -s http://127.0.0.1:8080/healthz | python3 -m json.tool
   $ curl -s http://127.0.0.1:8080/readyz | python3 -m json.tool
   $ curl -s http://127.0.0.1:7331/health | python3 -m json.tool
   $ sudo systemctl status macksie-core
   $ sudo systemctl status macksie-node-public-profile
   $ sudo systemctl status cloudflared-macksie
   $ curl -sI https://maxwell.macksie.com/ | head -5

4. VERIFY OWNERSHIP:
   - maxwell.macksie.com should return 502/521 while node is offline
   - maxwell.macksie.com should return 200 after node recovers
   - There is no cloud mirror or static fallback

5. LOG INSPECTION:
   $ sudo journalctl -u macksie-core -n 50 --no-pager
   $ sudo journalctl -u macksie-node-public-profile -n 50 --no-pager
   $ sudo journalctl -u cloudflared-macksie -n 50 --no-pager
""")


# ── Main ───────────────────────────────────────────────────────────────

if __name__ == "__main__":
    print("=== Public Profile Server Verification Tests ===")
    print(f"    Server: {Path(__file__).parent / 'public-profile-server'}")

    try:
        test_unclaimed_node_readyz_fails()
        test_claimed_node_loads_identity()
        test_healthz_reports_health()
        test_readyz_fails_when_core_unreachable()
        test_readyz_succeeds_when_ready()
        test_no_secrets_in_responses()
        test_profile_tied_to_node_state()
    except Exception as e:
        print(f"\n  ERROR  Unexpected failure: {e}")
        FAIL += 1
    finally:
        stop_all_servers()

    print_operator_checklist()

    total = PASS + FAIL
    print(f"=== Results ===")
    print(f"  Passed: {PASS}")
    print(f"  Failed: {FAIL}")
    print(f"  Total:  {total}")
    print()

    if FAIL > 0:
        print("VERIFICATION FAILED")
        sys.exit(1)
    else:
        print("VERIFICATION PASSED")
        sys.exit(0)
