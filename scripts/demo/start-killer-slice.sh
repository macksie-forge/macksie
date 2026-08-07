#!/usr/bin/env bash
# start-killer-slice.sh — one-command startup for the killer demo vertical slice.
#
# Starts: Macksie Core (seeded) → Bridge sidecar → Maxwell City (Luanti) → browser fallback
#
# Usage:
#   scripts/demo/start-killer-slice.sh
#
# Stop:
#   scripts/demo/stop-killer-slice.sh
#
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRIPTS_DIR="$REPO_ROOT/scripts/demo"
LOG_DIR="${MACKSIE_DEMO_DIR:-/tmp}/killer-demo-logs"
mkdir -p "$LOG_DIR"

# ── idempotency ────────────────────────────────────────────────────
DEMO_MARKER="/tmp/macksie-killer-demo-active"
if [ -f "$DEMO_MARKER" ]; then
  existing_dir="$(cat "$DEMO_MARKER")"
  if [ -d "$existing_dir" ]; then
    echo "ERROR: killer demo already running at $existing_dir" >&2
    echo "  Stop first: scripts/demo/stop-killer-slice.sh" >&2
    exit 1
  fi
  rm -f "$DEMO_MARKER"
fi

echo "═══════════════════════════════════════════════════════════"
echo "  MACKSIE KILLER DEMO — VERTICAL SLICE"
echo "═══════════════════════════════════════════════════════════"
echo ""

# ── Step 1: verify dependencies ───────────────────────────────────
echo "[1/6] Checking dependencies..."

CORE_BIN="$REPO_ROOT/core/target/release/macksie-core"
if [ ! -x "$CORE_BIN" ]; then
  echo "    Building macksie-core (release)..."
  ( cd "$REPO_ROOT/core" && cargo build --release --quiet )
fi
echo "    ✓ macksie-core"

if ! python3 -c "import nacl.signing" 2>/dev/null; then
  echo "    ✗ PyNaCl required (pip install pynacl)" >&2
  exit 1
fi
echo "    ✓ PyNaCl"

if ! python3 -c "import flask" 2>/dev/null; then
  echo "    ✗ Flask required (pip install flask)" >&2
  exit 1
fi
echo "    ✓ Flask"

LUANTI_FLATPAK="org.luanti.luanti"
if flatpak info "$LUANTI_FLATPAK" >/dev/null 2>&1; then
  LUANTI_AVAILABLE=true
  echo "    ✓ Luanti (flatpak)"
else
  LUANTI_AVAILABLE=false
  echo "    ⚠ Luanti not installed — will skip game launch"
  echo "      Install: flatpak install flathub org.luanti.luanti"
fi

echo ""

# ── Step 2: seed demo state ───────────────────────────────────────
echo "[2/6] Seeding demo state..."
"$SCRIPTS_DIR/seed-killer-slice.sh"

# Source the demo environment
LAB_DIR="$(cat "$DEMO_MARKER")"
# shellcheck source=/dev/null
. "$LAB_DIR/demo.env"
echo ""

# ── Step 3: start Bridge sidecar ──────────────────────────────────
echo "[3/6] Starting Bridge sidecar..."

SIDECAR_LOG="$LOG_DIR/sidecar.log"
nohup env MACKSIE_STATE_DIR="$DEMO_MAXWELL_HOME/.config/macksie" \
  MACKSIE_DEMO_MANIFEST="$LAB_DIR/seed-manifest.json" \
  python3 "$REPO_ROOT/city-bridge/sidecar.py" \
    --port 7340 \
    --keep-url "http://127.0.0.1:$DEMO_MAXWELL_PORT" \
  > "$SIDECAR_LOG" 2>&1 &
SIDECAR_PID=$!
disown "$SIDECAR_PID" 2>/dev/null
echo "$SIDECAR_PID" > "$LAB_DIR/sidecar.pid"

# Wait for sidecar to be ready
tries=0
while [ "$tries" -lt 30 ]; do
  if curl -fsS --max-time 1 "http://127.0.0.1:7340/status" >/dev/null 2>&1; then
    break
  fi
  tries=$((tries+1)); sleep 0.3
done

if curl -fsS --max-time 1 "http://127.0.0.1:7340/status" >/dev/null 2>&1; then
  echo "    ✓ Sidecar ready on http://127.0.0.1:7340 (PID $SIDECAR_PID)"
else
  echo "    ✗ Sidecar failed to start. Check: $SIDECAR_LOG" >&2
fi
echo ""

# ── Step 4: install mods and launch Maxwell City ──────────────────
if [ "$LUANTI_AVAILABLE" = true ]; then
  echo "[4/6] Launching Maxwell City (Luanti)..."

  LUANTI_DATA="${LUANTI_USER_PATH:-$HOME/.var/app/org.luanti.luanti/data}"
  WORLD_DIR="$LUANTI_DATA/worlds/maxwell-city"
  MINETEST_MODS="$LUANTI_DATA/games/minetest_game/mods"

  # Delete old world to force fresh build with photo frames
  if [ -d "$WORLD_DIR" ]; then
    rm -rf "$WORLD_DIR"
  fi

  # Install/update mods
  for mod in macksie_core macksie_city macksie_media macksie_portal; do
    rm -rf "$MINETEST_MODS/$mod"
    cp -r "$REPO_ROOT/macksie_city/mods/$mod" "$MINETEST_MODS/"
  done

  # Create world config
  mkdir -p "$WORLD_DIR"
  cat > "$WORLD_DIR/world.mt" <<'EOF'
gameid = minetest
enable_damage = false
creative_mode = true
player_backend = sqlite3
mod_storage_backend = sqlite3
secure.trusted_mods = macksie_core
load_mod_macksie_core = true
load_mod_macksie_city = true
load_mod_macksie_media = true
load_mod_macksie_portal = true
EOF

  # Launch Luanti server
  LUANTI_LOG="$LOG_DIR/luanti.log"
  export LUANTI_USER_PATH="$LUANTI_DATA"
  setsid flatpak run \
    --env=LUANTI_USER_PATH="$LUANTI_DATA" \
    "$LUANTI_FLATPAK" \
    --gameid minetest \
    --world "$WORLD_DIR" \
    --server \
    --port 30000 \
    > "$LUANTI_LOG" 2>&1 &
  LUANTI_PID=$!
  disown "$LUANTI_PID" 2>/dev/null
  echo "$LUANTI_PID" > "$LAB_DIR/luanti.pid"

  # Wait for server to start
  tries=0
  while [ "$tries" -lt 30 ]; do
    if python3 -c "import socket; s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM); s.settimeout(1); s.sendto(b'',('127.0.0.1',30000)); exit(0)" 2>/dev/null; then
      break
    fi
    tries=$((tries+1)); sleep 1
  done

  echo "    ✓ Luanti server on port 30000 (PID $LUANTI_PID)"
  echo "    Connect: flatpak run $LUANTI_FLATPAK --go --address localhost --port 30000"
else
  echo "[4/6] Skipping Luanti (not installed)"
  LUANTI_PID=""
fi
echo ""

# ── Step 5: start Macksie Home browser fallback ──────────────────
echo "[5/6] Starting Macksie Home (browser fallback)..."

BROWSER_PORT=3000
DIST_DIR="$REPO_ROOT/linux-app/dist"
if [ -d "$DIST_DIR" ]; then
  BROWSER_LOG="$LOG_DIR/browser-server.log"
  nohup bash -c "cd '$DIST_DIR' && python3 -m http.server '$BROWSER_PORT'" > "$BROWSER_LOG" 2>&1 &
  BROWSER_PID=$!
  disown "$BROWSER_PID" 2>/dev/null
  echo "$BROWSER_PID" > "$LAB_DIR/browser.pid"
  sleep 0.5
  echo "    ✓ Macksie Home at http://localhost:$BROWSER_PORT (PID $BROWSER_PID)"
else
  echo "    ⚠ linux-app/dist/ not found — skipping browser fallback"
  BROWSER_PID=""
fi
echo ""

# ── Step 6: summary ───────────────────────────────────────────────
echo "[6/6] Summary"
echo ""

# Update demo.env with all PIDs
cat >> "$LAB_DIR/demo.env" <<EOF
DEMO_SIDECAR_PID=$SIDECAR_PID
DEMO_LUANTI_PID=${LUANTI_PID:-}
DEMO_BROWSER_PID=${BROWSER_PID:-}
DEMO_LOG_DIR=$LOG_DIR
EOF

echo "═══════════════════════════════════════════════════════════"
echo "  KILLER DEMO — RUNNING"
echo "═══════════════════════════════════════════════════════════"
echo ""
echo "  Processes:"
echo "    Maxwell Core:   PID $DEMO_MAXWELL_PID  http://127.0.0.1:$DEMO_MAXWELL_PORT"
echo "    Bridge Sidecar:  PID $SIDECAR_PID    http://127.0.0.1:7340"
[ -n "${LUANTI_PID:-}" ] && echo "    Luanti Server:   PID $LUANTI_PID    UDP :30000"
[ -n "${BROWSER_PID:-}" ] && echo "    Browser Home:    PID $BROWSER_PID    http://localhost:$BROWSER_PORT"
echo ""
echo "  Logs:              $LOG_DIR/"
echo "  Demo state:        $LAB_DIR/"
echo ""
echo "  EXPERIENCE THE DEMO:"
echo ""
if [ "$LUANTI_AVAILABLE" = true ]; then
  echo "  1. Open Luanti and connect to localhost:30000"
  echo "     flatpak run $LUANTI_FLATPAK --go --address localhost --port 30000"
  echo "  2. Walk to the Manor (east from Plaza)"
  echo "  3. Enter the dark obsidian building with gold trim"
  echo "  4. Right-click the photo frames on the north wall"
  echo "  5. See real gallery photos + Chronicle confirmation"
else
  echo "  Luanti not available. Open the browser fallback:"
  echo "  xdg-open http://localhost:$BROWSER_PORT"
fi
echo ""
echo "  Also try:"
echo "    http://localhost:$BROWSER_PORT  (Macksie Home dashboard)"
echo "    curl http://127.0.0.1:7340/photo-wall | python3 -m json.tool"
echo ""
echo "  STOP:  scripts/demo/stop-killer-slice.sh"
echo "═══════════════════════════════════════════════════════════"
