#!/usr/bin/env bash
# start-macksie-app.sh — Start Macksie. The app IS the node.
#
# Startup order matters: Core starts first and generates the auth token.
# The profile server reads that token on startup. If the profile server
# starts before Core, it gets 401 on every proxy request.
#
# The Tauri app detects Core is already running on 7331 and reuses it.
# When the app exits, the cleanup trap kills Core, profile, and cloudflared.
# Close the tray = everything stops = maxwell.macksie.com goes dark.
#
# Usage: ~/macksie-app/start-macksie-app.sh
set -uo pipefail

APP_DIR="$HOME/macksie-app"
PROFILE_DIR="$APP_DIR/profile"
CLOUDFLARED="$APP_DIR/cloudflared"
CORE_BIN="$HOME/.local/bin/macksie-core"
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

# 4. Start Core standalone (background — generates auth token before
#    the profile server needs it). The Tauri app will detect Core is
#    already running on 7331 and reuse it.
"$CORE_BIN" > "$LOG_DIR/macksie-core.log" 2>&1 &
CHILD_PIDS+=($!)
CORE_PID=${CHILD_PIDS[-1]}
echo "  Core:    started (PID $CORE_PID)"

# 5. Wait for Core to be healthy AND auth-token file to appear.
#    Profile server reads auth-token at startup — it must exist first.
echo "  Core:    waiting for health check + auth token..."
WAIT_MAX=30
WAITED=0
while [ "$WAITED" -lt "$WAIT_MAX" ]; do
    # Check Core is still alive
    if ! kill -0 "$CORE_PID" 2>/dev/null; then
        echo "  Core:    FAILED — process exited (see $LOG_DIR/macksie-core.log)"
        exit 1
    fi
    # Check health endpoint AND auth-token file
    if curl -sf http://127.0.0.1:7331/health > /dev/null 2>&1 && [ -f "$STATE_DIR/auth-token" ]; then
        echo "  Core:    healthy + auth token ready (${WAITED}s)"
        break
    fi
    sleep 1
    WAITED=$((WAITED + 1))
done
if [ "$WAITED" -ge "$WAIT_MAX" ]; then
    echo "  Core:    FAILED — not healthy after ${WAIT_MAX}s (see $LOG_DIR/macksie-core.log)"
    exit 1
fi

# 6. Profile server (child process — reads fresh auth token from disk)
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

# 7. Cloudflare tunnel (child process — dies when this script exits)
"$CLOUDFLARED" tunnel --config "$HOME/.cloudflared/config.yml" run > "$LOG_DIR/cloudflared.log" 2>&1 &
CHILD_PIDS+=($!)
echo "  Tunnel:  started (PID ${CHILD_PIDS[-1]})"
sleep 1

# 8. Tauri desktop app (foreground — when it exits, everything stops)
#    Core is already running on 7331; the app detects it and reuses it.
echo "  App:     starting (foreground — close tray to stop everything)"
echo ""
echo "  Core:    http://127.0.0.1:7331  (standalone, PID $CORE_PID)"
echo "  Profile: http://127.0.0.1:8080"
echo "  Public:  https://maxwell.macksie.com"
echo ""

DISPLAY=:0 "$APP_DIR/macksie" > "$LOG_DIR/macksie-app.log" 2>&1

# App exited — cleanup trap kills Core, profile, cloudflared + removes stale socket
