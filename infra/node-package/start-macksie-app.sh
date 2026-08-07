#!/usr/bin/env bash
# start-macksie-app.sh — Start Macksie. The app IS the node.
#
# The Tauri app embeds Macksie Core. When the app exits, everything stops.
# Profile server and cloudflared run as child processes — killed when the
# app exits. Close the tray = server stops = maxwell.macksie.com goes dark.
#
# Usage: ~/macksie-app/start-macksie-app.sh
set -uo pipefail

APP_DIR="$HOME/macksie-app"
PROFILE_DIR="$APP_DIR/profile"
CLOUDFLARED="$APP_DIR/cloudflared"
STATE_DIR="$HOME/.config/macksie"
LOG_DIR="/tmp"

CHILD_PIDS=()

cleanup() {
    echo ""
    echo "Shutting down Macksie..."
    for pid in "${CHILD_PIDS[@]}"; do
        if kill -0 "$pid" 2>/dev/null; then
            kill "$pid" 2>/dev/null
            wait "$pid" 2>/dev/null
        fi
    done
    # Clean up stale socket so next start is clean
    rm -f "$STATE_DIR/macksie-core.sock" 2>/dev/null
    echo "Macksie stopped."
}
trap cleanup EXIT INT TERM

echo "Starting Macksie..."

# 1. Kill any stale processes from a previous session
echo "  Cleaning stale processes..."
pkill -9 -f "macksie-core" 2>/dev/null || true
pkill -9 -f "public-profile-server" 2>/dev/null || true  
pkill -9 -f "cloudflared tunnel" 2>/dev/null || true
pkill -9 -f "macksie-app/macksie" 2>/dev/null || true

# 2. Remove stale socket (blocks Core from binding if left behind)
rm -f "$STATE_DIR/macksie-core.sock" 2>/dev/null

# 3. Delete stale auth token so Core generates a fresh one
#    that matches this Core instance.
rm -f "$STATE_DIR/auth-token" 2>/dev/null

sleep 1

# 4. Profile server (child process — dies when this script exits)
MACKSIE_PROFILE_DIR="$PROFILE_DIR" \
MACKSIE_STATE_DIR="$STATE_DIR" \
MACKSIE_IDENTITY_FILE="$STATE_DIR/identity.json" \
MACKSIE_HOSTNAME=maxwell.macksie.com \
MACKSIE_DISPLAY_NAME=Maxwell \
MACKSIE_HANDLE=@macksie1984 \
python3 "$PROFILE_DIR/public-profile-server" > "$LOG_DIR/profile-server.log" 2>&1 &
CHILD_PIDS+=($!)
echo "  Profile: started (PID ${CHILD_PIDS[-1]})"
sleep 2

# 5. Cloudflare tunnel (child process — dies when this script exits)
"$CLOUDFLARED" tunnel --config "$HOME/.cloudflared/config.yml" run > "$LOG_DIR/cloudflared.log" 2>&1 &
CHILD_PIDS+=($!)
echo "  Tunnel:  started (PID ${CHILD_PIDS[-1]})"
sleep 1

# 6. Tauri desktop app (foreground — when it exits, everything stops)
#    The app embeds Macksie Core. No Core is running yet, so the app
#    starts its own. Core lives and dies with the app.
echo "  App:     starting (foreground — close tray to stop everything)"
echo ""
echo "  Core:    http://127.0.0.1:7331  (embedded in app)"
echo "  Profile: http://127.0.0.1:8080"
echo "  Public:  https://maxwell.macksie.com"
echo ""

DISPLAY=:0 "$APP_DIR/macksie" > "$LOG_DIR/macksie-app.log" 2>&1

# App exited — cleanup trap kills children + removes stale socket
