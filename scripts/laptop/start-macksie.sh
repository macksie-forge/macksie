#!/usr/bin/env bash
# start-macksie.sh — Start the full Macksie stack on the laptop.
# Usage: ~/macksie-app/start-macksie.sh
set -euo pipefail

APP_DIR="$HOME/macksie-app"
CORE_BIN="$HOME/.local/bin/macksie-core"
PROFILE_DIR="$APP_DIR/profile"
CLOUDFLARED="$APP_DIR/cloudflared"
LOG_DIR="/tmp"

echo "Starting Macksie stack..."

# 1. Macksie Core
if curl -s http://127.0.0.1:7331/health >/dev/null 2>&1; then
    echo "  Core: already running"
else
    nohup "$CORE_BIN" > "$LOG_DIR/macksie-core.log" 2>&1 &
    echo "  Core: starting (PID $!)"
    for i in $(seq 1 10); do
        if curl -s http://127.0.0.1:7331/health >/dev/null 2>&1; then
            echo "  Core: ready"
            break
        fi
        sleep 1
    done
fi

# 2. Public Profile Server
if curl -s http://127.0.0.1:8080/healthz >/dev/null 2>&1; then
    echo "  Profile: already running"
else
    MACKSIE_PROFILE_DIR="$PROFILE_DIR" \
    MACKSIE_STATE_DIR="$HOME/.config/macksie" \
    MACKSIE_IDENTITY_FILE="$HOME/.config/macksie/identity.json" \
    MACKSIE_HOSTNAME=maxwell.macksie.com \
    MACKSIE_DISPLAY_NAME=Maxwell \
    MACKSIE_HANDLE=@macksie1984 \
    nohup python3 "$PROFILE_DIR/public-profile-server" > "$LOG_DIR/profile-server.log" 2>&1 &
    echo "  Profile: starting (PID $!)"
    sleep 2
fi

# 3. Cloudflare Tunnel
if pgrep -f "cloudflared tunnel" >/dev/null 2>&1; then
    echo "  Tunnel: already running"
else
    nohup "$CLOUDFLARED" tunnel --config "$HOME/.cloudflared/config.yml" run > "$LOG_DIR/cloudflared.log" 2>&1 &
    echo "  Tunnel: starting (PID $!)"
    sleep 3
fi

# 4. Tauri Desktop App
if pgrep -f "macksie-app/macksie" >/dev/null 2>&1; then
    echo "  App: already running"
else
    # Wait for Core to be fully ready (health + auth token) before launching
    for i in $(seq 1 15); do
        if curl -s http://127.0.0.1:7331/health >/dev/null 2>&1 && [ -f "$HOME/.config/macksie/auth-token" ]; then
            break
        fi
        sleep 1
    done
    DISPLAY=:0 nohup "$APP_DIR/macksie" > "$LOG_DIR/macksie-app.log" 2>&1 &
    echo "  App: starting (PID $!)"
fi

echo ""
echo "Macksie stack running."
echo "  Core:    http://127.0.0.1:7331"
echo "  Profile: http://127.0.0.1:8080"
echo "  Public:  https://maxwell.macksie.com"
