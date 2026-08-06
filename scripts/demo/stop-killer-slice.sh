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

# Kill Keep processes
for pid_var in DEMO_MAXWELL_PID DEMO_TRINITY_PID; do
  pid="${!pid_var:-}"
  if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
    echo "    Stopping PID $pid..."
    kill "$pid" 2>/dev/null || true
    # Wait up to 5 seconds
    tries=0
    while kill -0 "$pid" 2>/dev/null && [ "$tries" -lt 50 ]; do
      sleep 0.1; tries=$((tries+1))
    done
    # Force kill if still alive
    if kill -0 "$pid" 2>/dev/null; then
      kill -9 "$pid" 2>/dev/null || true
    fi
  fi
done

# Kill any sidecar processes
pkill -f "sidecar.py.*$LAB_DIR" 2>/dev/null || true

# Kill any Luanti processes started by the demo
if [ -f "$LAB_DIR/luanti.pid" ]; then
  pid=$(cat "$LAB_DIR/luanti.pid")
  if kill -0 "$pid" 2>/dev/null; then
    echo "    Stopping Luanti PID $pid..."
    kill "$pid" 2>/dev/null || true
  fi
fi

# Remove marker
rm -f "$DEMO_MARKER"

echo "==> Demo stopped. Lab directory preserved at: $LAB_DIR"
echo "    To destroy: rm -rf $LAB_DIR"
