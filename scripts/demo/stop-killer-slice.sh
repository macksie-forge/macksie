#!/usr/bin/env bash
# stop-killer-slice.sh — stop all killer demo processes and clean up.
#
# Usage:
#   scripts/demo/stop-killer-slice.sh
#   scripts/demo/stop-killer-slice.sh /tmp/macksie-killer-XXXXXX
#
set -euo pipefail

DEMO_MARKER="/tmp/macksie-killer-demo-active"

# Determine lab dir
if [ -n "${1:-}" ]; then
  LAB_DIR="$1"
elif [ -f "$DEMO_MARKER" ]; then
  LAB_DIR="$(cat "$DEMO_MARKER")"
else
  echo "No active killer demo found. Pass the lab directory explicitly." >&2
  exit 1
fi

if [ ! -d "$LAB_DIR" ]; then
  echo "Lab directory $LAB_DIR does not exist." >&2
  rm -f "$DEMO_MARKER"
  exit 0
fi

echo "==> Stopping killer demo at $LAB_DIR"

# Source demo.env if it exists
if [ -f "$LAB_DIR/demo.env" ]; then
  # shellcheck source=/dev/null
  . "$LAB_DIR/demo.env"
fi

# stop_pid <pid> <label> — terminate, wait up to 5s, then force kill.
stop_pid() {
  local pid="$1" label="$2" tries=0
  [ -n "$pid" ] || return 0
  kill -0 "$pid" 2>/dev/null || return 0
  echo "    Stopping $label PID $pid..."
  kill "$pid" 2>/dev/null || true
  while kill -0 "$pid" 2>/dev/null && [ "$tries" -lt 50 ]; do
    sleep 0.1; tries=$((tries+1))
  done
  if kill -0 "$pid" 2>/dev/null; then
    kill -9 "$pid" 2>/dev/null || true
  fi
}

# Kill Keep processes
for pid_var in DEMO_MAXWELL_PID DEMO_TRINITY_PID; do
  stop_pid "${!pid_var:-}" "Keep"
done

# Kill the browser host and sidecar by recorded PID first.
for pid_file in browser.pid sidecar.pid luanti.pid; do
  [ -f "$LAB_DIR/$pid_file" ] || continue
  stop_pid "$(cat "$LAB_DIR/$pid_file" 2>/dev/null)" "${pid_file%.pid}"
done

# The recorded PIDs are not always the surviving process: the sidecar is
# re-forked by Flask's reloader, and Luanti is launched through
# `setsid flatpak run`, so $! is the wrapper rather than the real child.
# Sweep for the orphans by their actual command lines. Both patterns are
# specific to this demo so a Luanti client the user started by hand, or an
# unrelated http.server, is left alone.
pkill -f "python3 .*city-bridge/sidecar\.py" 2>/dev/null || true
pkill -f "luanti.*--server.*--port 30000" 2>/dev/null || true

# Remove marker
rm -f "$DEMO_MARKER"

echo "==> Demo stopped. Lab directory preserved at: $LAB_DIR"
echo "    To destroy: rm -rf $LAB_DIR"
