#!/usr/bin/env bash
# stop-macksie.sh — Stop the full Macksie stack on the laptop.
# Usage: ~/macksie-app/stop-macksie.sh
set -uo pipefail

echo "Stopping Macksie stack..."

# Stop in reverse order: app → tunnel → profile → core

# 1. Tauri Desktop App
if pgrep -f "macksie-app/macksie" >/dev/null 2>&1; then
    pkill -f "macksie-app/macksie"
    echo "  App: stopped"
else
    echo "  App: not running"
fi

# 2. Cloudflare Tunnel
if pgrep -f "cloudflared tunnel" >/dev/null 2>&1; then
    pkill -f "cloudflared tunnel"
    echo "  Tunnel: stopped"
else
    echo "  Tunnel: not running"
fi

# 3. Public Profile Server
if pgrep -f "public-profile-server" >/dev/null 2>&1; then
    pkill -f "public-profile-server"
    echo "  Profile: stopped"
else
    echo "  Profile: not running"
fi

# 4. Macksie Core
if pgrep -f "macksie-core" >/dev/null 2>&1; then
    pkill -f "macksie-core"
    echo "  Core: stopped"
else
    echo "  Core: not running"
fi

echo ""
echo "Macksie stack stopped."
