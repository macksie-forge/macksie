#!/usr/bin/env bash
# teardown-demo.sh — stop demo Keeps and clean up the lab directory.
#
# Usage:
#   scripts/teardown-demo.sh              # finds the active demo via marker
#   scripts/teardown-demo.sh /tmp/macksie-demo-XXXXXX
#
set -euo pipefail

DEMO_MARKER="/tmp/macksie-demo-active"

# ── resolve the lab directory ─────────────────────────────────────
if [ $# -ge 1 ]; then
  LAB_DIR="$1"
elif [ -f "$DEMO_MARKER" ]; then
  LAB_DIR="$(cat "$DEMO_MARKER")"
else
  echo "ERROR: no lab directory specified and no active demo found." >&2
  echo "  Usage: scripts/teardown-demo.sh [lab-dir]" >&2
  exit 1
fi

LAB_DIR="$(realpath -m "$LAB_DIR")"

# Safety: refuse to delete anything that doesn't look like a demo lab
case "$LAB_DIR" in
  /tmp/macksie-demo-?*)
    ;;
  *)
    echo "ERROR: refusing to remove non-demo directory: $LAB_DIR" >&2
    echo "  Demo directories must match /tmp/macksie-demo-*" >&2
    exit 2
    ;;
esac

if [ ! -d "$LAB_DIR" ]; then
  echo "Lab directory does not exist: $LAB_DIR"
  rm -f "$DEMO_MARKER"
  exit 0
fi

# ── read demo.env if available ────────────────────────────────────
MAXWELL_PID=""
SCARLETT_PID=""

if [ -f "$LAB_DIR/demo.env" ]; then
  # shellcheck disable=SC1091
  source "$LAB_DIR/demo.env"
  MAXWELL_PID="${DEMO_MAXWELL_PID:-}"
  SCARLETT_PID="${DEMO_SCARLETT_PID:-}"
fi

# ── stop the Keeps ────────────────────────────────────────────────

stop_keep() {
  local pid="$1" name="$2"
  if [ -z "$pid" ]; then
    return
  fi
  if kill -0 "$pid" 2>/dev/null; then
    echo "==> Stopping $name (PID $pid)..."
    kill "$pid" 2>/dev/null || true
    # Wait up to 5 seconds for graceful exit
    local tries=0
    while [ "$tries" -lt 50 ]; do
      if ! kill -0 "$pid" 2>/dev/null; then
        break
      fi
      tries=$((tries + 1))
      sleep 0.1
    done
    # Force kill if still alive
    if kill -0 "$pid" 2>/dev/null; then
      echo "    $name did not exit gracefully, force-killing..."
      kill -9 "$pid" 2>/dev/null || true
    fi
    echo "    $name stopped."
  else
    echo "    $name (PID $pid) already stopped."
  fi
}

stop_keep "$MAXWELL_PID" "Maxwell's Keep"
stop_keep "$SCARLETT_PID" "Scarlett's Keep"

# ── remove the lab directory ──────────────────────────────────────

echo "==> Removing lab directory: $LAB_DIR"
rm -rf "$LAB_DIR"

# ── clean up the marker ──────────────────────────────────────────

if [ -f "$DEMO_MARKER" ]; then
  marker_dir="$(cat "$DEMO_MARKER")"
  if [ "$marker_dir" = "$LAB_DIR" ]; then
    rm -f "$DEMO_MARKER"
  fi
fi

echo "==> Demo environment torn down."
