#!/bin/bash
# launch.sh — Start the Maxwell City Luanti server.
#
# Usage: ./launch.sh
#
# Requires:
#   - Luanti 5.9+ installed (flatpak: org.luanti.luanti)
#   - Minetest Game installed in Luanti games directory
#   - Macksie mods copied to minetest_game/mods/
#
# The server listens on port 30000. Connect with:
#   flatpak run org.luanti.luanti --go --address localhost --port 30000

set -euo pipefail

LUANTI_DATA="${LUANTI_USER_PATH:-$HOME/.var/app/org.luanti.luanti/data}"
WORLD_DIR="$LUANTI_DATA/worlds/maxwell-city"
GAME_ID="minetest"
PORT=30000

# Ensure the world exists
if [ ! -d "$WORLD_DIR" ]; then
    mkdir -p "$WORLD_DIR"
    cat > "$WORLD_DIR/world.mt" << 'EOF'
gameid = minetest
enable_damage = false
creative_mode = true
player_backend = sqlite3
load_mod_macksie_core = true
load_mod_macksie_city = true
load_mod_macksie_media = true
load_mod_macksie_portal = true
EOF
    echo "Created world at $WORLD_DIR"
fi

# Ensure mods are installed
MINETEST_MODS="$LUANTI_DATA/games/minetest_game/mods"
for mod in macksie_core macksie_city macksie_media macksie_portal; do
    if [ ! -d "$MINETEST_MODS/$mod" ]; then
        SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
        cp -r "$SCRIPT_DIR/mods/$mod" "$MINETEST_MODS/"
        echo "Installed $mod"
    fi
done

# Launch
echo "Starting Maxwell City server on port $PORT..."
echo "Connect with: flatpak run org.luanti.luanti --go --address localhost --port $PORT"
echo ""

export LUANTI_USER_PATH="$LUANTI_DATA"
flatpak run \
    --env=LUANTI_USER_PATH="$LUANTI_DATA" \
    org.luanti.luanti \
    --gameid "$GAME_ID" \
    --world "$WORLD_DIR" \
    --server \
    --port "$PORT"
