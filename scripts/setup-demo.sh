#!/usr/bin/env bash
# setup-demo.sh — boot two Keeps, link them with Kin, seed Vault photos.
# Prints connection info for the mock-bridge-client and any demo tooling.
#
# Creates two isolated Macksie Core instances ("demo-maxwell" and
# "demo-scarlett"), establishes a Kin relationship between them, uploads
# sample photos to Maxwell's Vault, and issues a PicAlbumRead grant from
# Maxwell to Scarlett. Writes all connection info to demo.env so other
# tools can pick up the running lab.
#
# Idempotent: refuses to run if a demo is already active.
#
# Usage:
#   scripts/setup-demo.sh
#   MACKSIE_DEMO_DIR=/tmp/my-demo scripts/setup-demo.sh
#
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CORE_BIN="$REPO_ROOT/core/target/release/macksie-core"

# ── idempotency guard ──────────────────────────────────────────────
DEMO_MARKER="/tmp/macksie-demo-active"
if [ -f "$DEMO_MARKER" ]; then
  existing_dir="$(cat "$DEMO_MARKER")"
  if [ -d "$existing_dir" ]; then
    echo "ERROR: a demo is already running at $existing_dir" >&2
    echo "  Tear it down first:  scripts/teardown-demo.sh $existing_dir" >&2
    exit 1
  fi
  rm -f "$DEMO_MARKER"
fi

# ── lab directory ──────────────────────────────────────────────────
LAB_DIR="${MACKSIE_DEMO_DIR:-$(mktemp -d -t macksie-demo-XXXXXX)}"
LAB_DIR="$(realpath -m "$LAB_DIR")"
mkdir -p "$LAB_DIR"
echo "$LAB_DIR" > "$DEMO_MARKER"

echo "==> Demo lab directory: $LAB_DIR"

# ── build if needed ────────────────────────────────────────────────
if [ ! -x "$CORE_BIN" ]; then
  echo "==> Building macksie-core (release)..."
  ( cd "$REPO_ROOT/core" && cargo build --release --quiet ) || {
    echo "ERROR: macksie-core failed to build" >&2
    rm -f "$DEMO_MARKER"
    exit 1
  }
fi

# ── helpers (modelled on prime-directive.sh) ───────────────────────

free_port() {
  python3 - <<'PY'
import socket
s = socket.socket()
s.bind(("127.0.0.1", 0))
print(s.getsockname()[1])
s.close()
PY
}

ensure_node_tls() {
  local state_dir="$1"
  local tls_dir="$state_dir/tls"
  mkdir -p "$tls_dir"
  if [ ! -s "$tls_dir/cert.pem" ] || [ ! -s "$tls_dir/key.pem" ]; then
    umask 077
    openssl req -x509 -newkey ed25519 -nodes -days 2 \
      -subj "/CN=localhost" \
      -addext "subjectAltName=DNS:localhost,IP:127.0.0.1" \
      -keyout "$tls_dir/key.pem" -out "$tls_dir/cert.pem" >/dev/null 2>&1
  fi
  chmod 0600 "$tls_dir/cert.pem" "$tls_dir/key.pem"
}

node_token() {
  local home="$1"
  cat "$home/.config/macksie/auth-token" 2>/dev/null
}

wait_for_health() {
  local port="$1" tries=0
  while [ "$tries" -lt 50 ]; do
    if curl -fsS --max-time 1 "http://127.0.0.1:$port/api/v1/health" >/dev/null 2>&1; then
      return 0
    fi
    tries=$((tries + 1))
    sleep 0.2
  done
  return 1
}

# ── spawn the two Keeps ───────────────────────────────────────────

MAXWELL_PORT="$(free_port)"
MAXWELL_LAN_PORT="$(free_port)"
SCARLETT_PORT="$(free_port)"
SCARLETT_LAN_PORT="$(free_port)"

MAXWELL_HOME="$LAB_DIR/node0"
SCARLETT_HOME="$LAB_DIR/node1"
MAXWELL_IDENTITY="demo-maxwell.macksie.com"
SCARLETT_IDENTITY="demo-scarlett.macksie.com"

start_keep() {
  local home="$1" port="$2" lan_port="$3" identity="$4" display_name="$5"
  mkdir -p "$home/.config/macksie"
  ensure_node_tls "$home/.config/macksie"

  cat >"$home/.config/macksie/core.json" <<JSON
{
  "listen_address": "127.0.0.1",
  "listen_port": $port,
  "lan_enabled": true,
  "lan_address": "127.0.0.1",
  "lan_port": $lan_port,
  "lan_tls_certificate_path": "tls/cert.pem",
  "lan_tls_private_key_path": "tls/key.pem",
  "mesh_enabled": false
}
JSON

  cat >"$home/.config/macksie/identity.json" <<JSON
{
  "identity": "$identity",
  "node_name": "$display_name",
  "display_name": "$display_name"
}
JSON

  ( HOME="$home" "$CORE_BIN" >"$home/core.log" 2>&1 ) &
  echo "$!"
}

echo "==> Starting Maxwell's Keep on port $MAXWELL_PORT..."
MAXWELL_PID="$(start_keep "$MAXWELL_HOME" "$MAXWELL_PORT" "$MAXWELL_LAN_PORT" "$MAXWELL_IDENTITY" "Maxwell")"

echo "==> Starting Scarlett's Keep on port $SCARLETT_PORT..."
SCARLETT_PID="$(start_keep "$SCARLETT_HOME" "$SCARLETT_PORT" "$SCARLETT_LAN_PORT" "$SCARLETT_IDENTITY" "Scarlett")"

echo "==> Waiting for both Keeps to become healthy..."
if ! wait_for_health "$MAXWELL_PORT"; then
  echo "ERROR: Maxwell's Keep never became healthy (see $MAXWELL_HOME/core.log)" >&2
  kill "$MAXWELL_PID" "$SCARLETT_PID" 2>/dev/null || true
  rm -f "$DEMO_MARKER"
  exit 1
fi
if ! wait_for_health "$SCARLETT_PORT"; then
  echo "ERROR: Scarlett's Keep never became healthy (see $SCARLETT_HOME/core.log)" >&2
  kill "$MAXWELL_PID" "$SCARLETT_PID" 2>/dev/null || true
  rm -f "$DEMO_MARKER"
  exit 1
fi
echo "    Both Keeps are healthy."

# ── read bearer tokens ────────────────────────────────────────────

MAXWELL_TOKEN="$(node_token "$MAXWELL_HOME")"
SCARLETT_TOKEN="$(node_token "$SCARLETT_HOME")"

maxwell_api() {
  curl -fsS --max-time 5 -H "Authorization: Bearer $MAXWELL_TOKEN" "$@" \
    "http://127.0.0.1:$MAXWELL_PORT$1" 2>/dev/null || true
}

scarlett_api() {
  curl -fsS --max-time 5 -H "Authorization: Bearer $SCARLETT_TOKEN" "$@" \
    "http://127.0.0.1:$SCARLETT_PORT$1" 2>/dev/null || true
}

# ── Kin relationship: Maxwell proposes, Scarlett accepts ──────────

echo "==> Establishing Kin relationship (Maxwell → Scarlett)..."

propose_response="$(curl -fsS --max-time 5 -X POST \
  -H 'content-type: application/json' \
  -H "Authorization: Bearer $MAXWELL_TOKEN" \
  -d "{\"recipient_identity\":\"$SCARLETT_IDENTITY\",\"proposer_label\":\"kin\"}" \
  "http://127.0.0.1:$MAXWELL_PORT/api/v1/kin/relationships" 2>&1)"

REL_ID="$(echo "$propose_response" | jq -r '.proposal.relationship_id // empty')"
if [ -z "$REL_ID" ]; then
  echo "ERROR: proposal failed — no relationship_id returned" >&2
  echo "  response: $(echo "$propose_response" | head -c 300)" >&2
  kill "$MAXWELL_PID" "$SCARLETT_PID" 2>/dev/null || true
  rm -f "$DEMO_MARKER"
  exit 1
fi
echo "    Proposal created: $REL_ID"

# Wait for the proposal to arrive at Scarlett's Keep
tries=0
while [ "$tries" -lt 20 ]; do
  count="$(curl -fsS --max-time 3 \
    -H "Authorization: Bearer $SCARLETT_TOKEN" \
    "http://127.0.0.1:$SCARLETT_PORT/api/v1/kin/relationships" 2>/dev/null \
    | jq -r 'length' 2>/dev/null || echo 0)"
  [ "${count:-0}" -gt 0 ] && break
  tries=$((tries + 1))
  sleep 0.3
done

if [ "${count:-0}" -eq 0 ]; then
  echo "ERROR: proposal never arrived at Scarlett's Keep" >&2
  kill "$MAXWELL_PID" "$SCARLETT_PID" 2>/dev/null || true
  rm -f "$DEMO_MARKER"
  exit 1
fi

# Scarlett accepts
accept_response="$(curl -fsS --max-time 5 -X POST \
  -H 'content-type: application/json' \
  -H "Authorization: Bearer $SCARLETT_TOKEN" \
  -d "{\"relationship_id\":\"$REL_ID\",\"responder_label\":\"scarlett\",\"accepted\":true}" \
  "http://127.0.0.1:$SCARLETT_PORT/api/v1/kin/relationships/respond" 2>&1)"

decision="$(echo "$accept_response" | jq -r '.response.decision // empty')"
if [ "$decision" != "Accepted" ]; then
  echo "ERROR: Scarlett did not accept the relationship" >&2
  echo "  response: $(echo "$accept_response" | head -c 300)" >&2
  kill "$MAXWELL_PID" "$SCARLETT_PID" 2>/dev/null || true
  rm -f "$DEMO_MARKER"
  exit 1
fi
echo "    Relationship accepted."

# Wait for both to converge on Active
echo "==> Waiting for Kin convergence..."
s0="none" s1="none" tries=0
while [ "$tries" -lt 30 ]; do
  s0="$(curl -fsS --max-time 3 -H "Authorization: Bearer $MAXWELL_TOKEN" \
    "http://127.0.0.1:$MAXWELL_PORT/api/v1/kin/relationships" 2>/dev/null \
    | jq -r '.[0].state // "none"' 2>/dev/null || echo "none")"
  s1="$(curl -fsS --max-time 3 -H "Authorization: Bearer $SCARLETT_TOKEN" \
    "http://127.0.0.1:$SCARLETT_PORT/api/v1/kin/relationships" 2>/dev/null \
    | jq -r '.[0].state // "none"' 2>/dev/null || echo "none")"
  [ "$s0" = "Active" ] && [ "$s1" = "Active" ] && break
  tries=$((tries + 1))
  sleep 0.5
done

if [ "$s0" = "Active" ] && [ "$s1" = "Active" ]; then
  echo "    Both nodes converged on Active."
else
  echo "WARNING: Kin convergence incomplete (Maxwell=$s0, Scarlett=$s1)" >&2
  echo "    Continuing anyway — the relationship may converge shortly." >&2
fi

# ── upload sample photos to Maxwell's Vault ───────────────────────

echo "==> Uploading sample photos to Maxwell's Vault..."

# Small test images (not real PNGs — the Vault doesn't validate format)
PHOTO1_B64="$(echo -n 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==' | base64 -w0 2>/dev/null || echo 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==')"
PHOTO2_B64="$(echo -n 'iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAEUlEQVR42mP4z8BQz4AEGBgAAB4ABAAB/lMnBAAAAABJRU5ErkJggg==' | base64 -w0 2>/dev/null || echo 'iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAEUlEQVR42mP4z8BQz4AEGBgAAB4ABAAB/lMnBAAAAABJRU5ErkJggg==')"

upload_response1="$(curl -fsS --max-time 5 -X POST \
  -H 'content-type: application/json' \
  -H "Authorization: Bearer $MAXWELL_TOKEN" \
  -d "{\"file_name\":\"demo-sunset.png\",\"content_type\":\"image/png\",\"visibility\":\"private\",\"content_base64\":\"$PHOTO1_B64\"}" \
  "http://127.0.0.1:$MAXWELL_PORT/api/v1/files" 2>&1)"

FILE_ID1="$(echo "$upload_response1" | jq -r '.file_id // empty')"
if [ -n "$FILE_ID1" ]; then
  echo "    Uploaded demo-sunset.png ($FILE_ID1)"
else
  echo "WARNING: first photo upload failed: $(echo "$upload_response1" | head -c 200)" >&2
fi

upload_response2="$(curl -fsS --max-time 5 -X POST \
  -H 'content-type: application/json' \
  -H "Authorization: Bearer $MAXWELL_TOKEN" \
  -d "{\"file_name\":\"demo-portrait.png\",\"content_type\":\"image/png\",\"visibility\":\"private\",\"content_base64\":\"$PHOTO2_B64\"}" \
  "http://127.0.0.1:$MAXWELL_PORT/api/v1/files" 2>&1)"

FILE_ID2="$(echo "$upload_response2" | jq -r '.file_id // empty')"
if [ -n "$FILE_ID2" ]; then
  echo "    Uploaded demo-portrait.png ($FILE_ID2)"
else
  echo "WARNING: second photo upload failed: $(echo "$upload_response2" | head -c 200)" >&2
fi

# ── issue Kin grant: Maxwell → Scarlett (PicAlbumRead) ───────────

echo "==> Issuing Kin grant (Maxwell → Scarlett: PicAlbumRead)..."

grant_response="$(curl -fsS --max-time 5 -X POST \
  -H 'content-type: application/json' \
  -H "Authorization: Bearer $MAXWELL_TOKEN" \
  -d "{\"audience_identity\":\"$SCARLETT_IDENTITY\",\"capability\":\"PicAlbumRead\",\"resource_id\":\"pic.album/family\",\"constraints\":{}}" \
  "http://127.0.0.1:$MAXWELL_PORT/api/v1/kin/grants" 2>&1)"

GRANT_ID="$(echo "$grant_response" | jq -r '.grant.grant_id // empty')"
if [ -n "$GRANT_ID" ]; then
  echo "    Grant issued: $GRANT_ID"
else
  echo "WARNING: grant issuance failed: $(echo "$grant_response" | head -c 200)" >&2
fi

# ── write demo.env ────────────────────────────────────────────────

cat > "$LAB_DIR/demo.env" <<EOF
DEMO_LAB_DIR=$LAB_DIR
DEMO_MAXWELL_PORT=$MAXWELL_PORT
DEMO_SCARLETT_PORT=$SCARLETT_PORT
DEMO_MAXWELL_IDENTITY=$MAXWELL_IDENTITY
DEMO_SCARLETT_IDENTITY=$SCARLETT_IDENTITY
DEMO_MAXWELL_HOME=$MAXWELL_HOME
DEMO_SCARLETT_HOME=$SCARLETT_HOME
DEMO_MAXWELL_TOKEN=$MAXWELL_TOKEN
DEMO_SCARLETT_TOKEN=$SCARLETT_TOKEN
DEMO_MAXWELL_SESSION=
DEMO_SCARLETT_SESSION=
DEMO_MAXWELL_PID=$MAXWELL_PID
DEMO_SCARLETT_PID=$SCARLETT_PID
DEMO_RELATIONSHIP_ID=$REL_ID
DEMO_GRANT_ID=${GRANT_ID:-}
DEMO_FILE_ID_SUNSET=${FILE_ID1:-}
DEMO_FILE_ID_PORTRAIT=${FILE_ID2:-}
EOF

echo ""
echo "═══════════════════════════════════════════════════════════"
echo "  Macksie Demo Environment Ready"
echo "═══════════════════════════════════════════════════════════"
echo ""
echo "  Lab directory:   $LAB_DIR"
echo "  demo.env:        $LAB_DIR/demo.env"
echo ""
echo "  Maxwell:"
echo "    Keep:     http://127.0.0.1:$MAXWELL_PORT"
echo "    Identity: $MAXWELL_IDENTITY"
echo "    PID:      $MAXWELL_PID"
echo ""
echo "  Scarlett:"
echo "    Keep:     http://127.0.0.1:$SCARLETT_PORT"
echo "    Identity: $SCARLETT_IDENTITY"
echo "    PID:      $SCARLETT_PID"
echo ""
echo "  Kin:       Active relationship ($REL_ID)"
echo "  Grant:     PicAlbumRead (Maxwell → Scarlett)"
echo "  Vault:     2 sample photos uploaded to Maxwell"
echo ""
echo "  Bridge sessions are NOT opened by this script."
echo "  Use mock-bridge-client or the Tauri app to connect."
echo ""
echo "  To tear down:  scripts/teardown-demo.sh"
echo "═══════════════════════════════════════════════════════════"
