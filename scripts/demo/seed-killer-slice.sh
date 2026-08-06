#!/usr/bin/env bash
# seed-killer-slice.sh — seed the killer demo vertical slice.
#
# Creates two isolated Macksie Core instances (Maxwell + Trinity),
# establishes a Kin relationship, uploads gallery-worthy and private
# photos through the Bridge vault/save endpoint, and seeds Chronicle
# events so the Manor photo wall has real content.
#
# NO Scarlett identity is used anywhere. Trinity is an independent
# adult visitor.
#
# Usage:
#   scripts/demo/seed-killer-slice.sh
#   MACKSIE_DEMO_DIR=/tmp/my-demo scripts/demo/seed-killer-slice.sh
#
# Destroy:
#   scripts/demo/stop-killer-slice.sh
#
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
CORE_BIN="$REPO_ROOT/core/target/release/macksie-core"

# ── idempotency guard ──────────────────────────────────────────────
DEMO_MARKER="/tmp/macksie-killer-demo-active"
if [ -f "$DEMO_MARKER" ]; then
  existing_dir="$(cat "$DEMO_MARKER")"
  if [ -d "$existing_dir" ]; then
    echo "ERROR: a killer demo is already running at $existing_dir" >&2
    echo "  Tear it down first:  scripts/demo/stop-killer-slice.sh" >&2
    exit 1
  fi
  rm -f "$DEMO_MARKER"
fi

# ── lab directory ──────────────────────────────────────────────────
LAB_DIR="${MACKSIE_DEMO_DIR:-$(mktemp -d -t macksie-killer-XXXXXX)}"
LAB_DIR="$(realpath -m "$LAB_DIR")"
mkdir -p "$LAB_DIR"
echo "$LAB_DIR" > "$DEMO_MARKER"
echo "==> Demo lab: $LAB_DIR"

# ── build if needed ────────────────────────────────────────────────
if [ ! -x "$CORE_BIN" ]; then
  echo "==> Building macksie-core (release)..."
  ( cd "$REPO_ROOT/core" && cargo build --release --quiet ) || {
    echo "ERROR: build failed" >&2; rm -f "$DEMO_MARKER"; exit 1
  }
fi

# ── helpers ────────────────────────────────────────────────────────
free_port() {
  python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1]); s.close()'
}

ensure_tls() {
  local d="$1/tls"; mkdir -p "$d"
  if [ ! -s "$d/cert.pem" ]; then
    umask 077
    openssl req -x509 -newkey ed25519 -nodes -days 2 \
      -subj "/CN=localhost" \
      -addext "subjectAltName=DNS:localhost,IP:127.0.0.1" \
      -keyout "$d/key.pem" -out "$d/cert.pem" >/dev/null 2>&1
  fi
}

wait_health() {
  local port="$1" tries=0
  while [ "$tries" -lt 60 ]; do
    curl -fsS --max-time 1 "http://127.0.0.1:$port/api/v1/health" >/dev/null 2>&1 && return 0
    tries=$((tries+1)); sleep 0.3
  done
  return 1
}

start_keep() {
  local home="$1" port="$2" lan="$3" identity="$4" name="$5"
  mkdir -p "$home/.config/macksie"
  ensure_tls "$home/.config/macksie"
  cat >"$home/.config/macksie/core.json" <<JSON
{"listen_address":"127.0.0.1","listen_port":$port,"lan_enabled":true,"lan_address":"127.0.0.1","lan_port":$lan,"lan_tls_certificate_path":"tls/cert.pem","lan_tls_private_key_path":"tls/key.pem","mesh_enabled":false}
JSON
  cat >"$home/.config/macksie/identity.json" <<JSON
{"identity":"$identity","node_name":"$name","display_name":"$name"}
JSON
  ( HOME="$home" "$CORE_BIN" >"$home/core.log" 2>&1 ) &
  echo "$!"
}

# ── spawn Keeps ────────────────────────────────────────────────────
M_PORT=$(free_port); M_LAN=$(free_port)
T_PORT=$(free_port); T_LAN=$(free_port)
M_HOME="$LAB_DIR/maxwell"; T_HOME="$LAB_DIR/trinity"
M_ID="demo-maxwell.macksie.com"; T_ID="demo-trinity.macksie.com"

echo "==> Starting Maxwell's Keep on port $M_PORT..."
M_PID=$(start_keep "$M_HOME" "$M_PORT" "$M_LAN" "$M_ID" "Maxwell")

echo "==> Starting Trinity's Keep on port $T_PORT..."
T_PID=$(start_keep "$T_HOME" "$T_PORT" "$T_LAN" "$T_ID" "Trinity")

echo "==> Waiting for health..."
wait_health "$M_PORT" || { echo "ERROR: Maxwell never healthy" >&2; kill "$M_PID" "$T_PID" 2>/dev/null; rm -f "$DEMO_MARKER"; exit 1; }
wait_health "$T_PORT" || { echo "ERROR: Trinity never healthy" >&2; kill "$M_PID" "$T_PID" 2>/dev/null; rm -f "$DEMO_MARKER"; exit 1; }
echo "    Both Keeps healthy."

M_TOKEN=$(cat "$M_HOME/.config/macksie/auth-token")
T_TOKEN=$(cat "$T_HOME/.config/macksie/auth-token")

# ── Kin relationship ──────────────────────────────────────────────
echo "==> Establishing Kin relationship (Maxwell → Trinity)..."

propose=$(curl -fsS --max-time 5 -X POST \
  -H 'content-type: application/json' \
  -H "Authorization: Bearer $M_TOKEN" \
  -d "{\"recipient_identity\":\"$T_ID\",\"proposer_label\":\"friend\"}" \
  "http://127.0.0.1:$M_PORT/api/v1/kin/relationships" 2>&1)

REL_ID=$(echo "$propose" | jq -r '.proposal.relationship_id // empty')
[ -z "$REL_ID" ] && { echo "ERROR: proposal failed" >&2; kill "$M_PID" "$T_PID" 2>/dev/null; rm -f "$DEMO_MARKER"; exit 1; }

# Wait for proposal to arrive at Trinity
tries=0
while [ "$tries" -lt 25 ]; do
  count=$(curl -fsS --max-time 3 -H "Authorization: Bearer $T_TOKEN" \
    "http://127.0.0.1:$T_PORT/api/v1/kin/relationships" 2>/dev/null | jq -r 'length' 2>/dev/null || echo 0)
  [ "${count:-0}" -gt 0 ] && break
  tries=$((tries+1)); sleep 0.3
done

accept=$(curl -fsS --max-time 5 -X POST \
  -H 'content-type: application/json' \
  -H "Authorization: Bearer $T_TOKEN" \
  -d "{\"relationship_id\":\"$REL_ID\",\"responder_label\":\"trinity\",\"accepted\":true}" \
  "http://127.0.0.1:$T_PORT/api/v1/kin/relationships/respond" 2>&1)

echo "    Relationship accepted."

# Wait for convergence
echo "==> Waiting for Kin convergence..."
tries=0
while [ "$tries" -lt 30 ]; do
  s0=$(curl -fsS --max-time 3 -H "Authorization: Bearer $M_TOKEN" "http://127.0.0.1:$M_PORT/api/v1/kin/relationships" 2>/dev/null | jq -r '.[0].state // "none"' 2>/dev/null || echo "none")
  s1=$(curl -fsS --max-time 3 -H "Authorization: Bearer $T_TOKEN" "http://127.0.0.1:$T_PORT/api/v1/kin/relationships" 2>/dev/null | jq -r '.[0].state // "none"' 2>/dev/null || echo "none")
  [ "$s0" = "Active" ] && [ "$s1" = "Active" ] && break
  tries=$((tries+1)); sleep 0.5
done
echo "    Converged: Maxwell=$s0, Trinity=$s1"

# ── Bridge session + photo seeding (Python) ───────────────────────
echo "==> Opening Bridge session and seeding photos + Chronicle..."

python3 - "$M_HOME" "$M_PORT" "$LAB_DIR" <<'PYEOF'
import base64, hashlib, json, os, sys, time
from pathlib import Path
import requests
from nacl.signing import SigningKey

home, port, lab = sys.argv[1], int(sys.argv[2]), sys.argv[3]
keep_url = f"http://127.0.0.1:{port}"

# Load device keys
keys_path = Path(home) / ".config/macksie/keys.json"
with open(keys_path) as f:
    key_data = json.load(f)
seed = base64.b64decode(key_data["private_key"])
sk = SigningKey(seed)

# Load identity + device
with open(Path(home) / ".config/macksie/identity.json") as f:
    identity = json.load(f)["identity"]
with open(Path(home) / ".config/macksie/device.json") as f:
    device_id = json.load(f)["device_id"]

def sign_proof(proof_dict):
    proof_bytes = json.dumps(proof_dict, separators=(",", ":"), sort_keys=True).encode()
    return base64.b64encode(sk.sign(proof_bytes).signature).decode()

def bridge_envelope(payload, session_id=None):
    env = {"bridge_version": 0, "game": "kingdom", "payload": payload}
    if session_id:
        env["session_id"] = session_id
    return env

# Open Bridge session
now = int(time.time())
fingerprint = f"sha256:demo-seed-{device_id}"
proof = {"identity": identity, "device_id": device_id,
         "device_fingerprint": fingerprint, "requested_at_unix": now}
signature = sign_proof(proof)

resp = requests.post(f"{keep_url}/api/v1/bridge/session", json=bridge_envelope({
    "identity": identity, "device_id": device_id,
    "device_fingerprint": fingerprint,
    "requested_at_unix": now, "signature": signature,
}), timeout=5)
resp.raise_for_status()
session_id = resp.json()["payload"]["session_id"]
print(f"    Bridge session: {session_id[:24]}...")

# Generate sample photos (small colored PNGs)
def make_png(r, g, b, size=64):
    """Minimal valid PNG with a solid color."""
    import struct, zlib
    def chunk(ctype, data):
        c = ctype + data
        return struct.pack(">I", len(data)) + c + struct.pack(">I", zlib.crc32(c) & 0xffffffff)
    raw = b""
    for _ in range(size):
        raw += b"\x00" + bytes([r, g, b]) * size
    return (b"\x89PNG\r\n\x1a\n" +
            chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0)) +
            chunk(b"IDAT", zlib.compress(raw)) +
            chunk(b"IEND", b""))

photos = [
    ("manor-sunset.png",      make_png(255, 140, 50),  True,  "Sunset from the Manor"),
    ("kingdom-landscape.png",  make_png(34, 139, 34),   True,  "Kingdom Forest Panorama"),
    ("private-notes.png",      make_png(128, 128, 128), False, "Private Draft Notes"),
]

now = int(time.time())
uploaded = []
for fname, png_bytes, gallery, title in photos:
    content_hash = f"sha256:{hashlib.sha256(png_bytes).hexdigest()}"
    resp = requests.post(f"{keep_url}/api/v1/bridge/vault/save",
        json=bridge_envelope({
            "file_name": fname,
            "content_type": "image/png",
            "content_base64": base64.b64encode(png_bytes).decode(),
            "content_hash": content_hash,
            "visibility": "private",
            "gallery_worthy": gallery,
        }, session_id), timeout=10)
    resp.raise_for_status()
    file_id = resp.json()["payload"]["file_id"]
    uploaded.append({"file_id": file_id, "file_name": fname,
                     "gallery_worthy": gallery, "title": title})
    tag = "GALLERY" if gallery else "PRIVATE"
    print(f"    [{tag}] {fname} → {file_id[:16]}...")

# Seed Chronicle events
events = [
    ("chronicle-seed-001", "kingdom.manor.entered",
     "Entered the Manor for the first time", now - 3600),
    ("chronicle-seed-002", "kingdom.photo.uploaded",
     f"Uploaded {uploaded[0]['title']} to Vault", now - 1800),
    ("chronicle-seed-003", "kingdom.photo.uploaded",
     f"Uploaded {uploaded[1]['title']} to Vault", now - 1200),
    ("chronicle-seed-004", "social.friend.added",
     "Added Trinity as a Macksie friend", now - 600),
]

for eid, etype, title, ts in events:
    resp = requests.post(f"{keep_url}/api/v1/bridge/chronicle/publish",
        json=bridge_envelope({
            "event_id": eid, "event_type": etype, "title": title,
            "occurred_at_unix": ts, "payload_hash": "sha256:seed",
            "visibility": "public", "tags": ["demo-seed"],
            "participants": [], "signature": "demo-seed",
        }, session_id), timeout=5)
    resp.raise_for_status()
    print(f"    [CHRONICLE] {title}")

# Write seed manifest
manifest = {
    "identity": identity,
    "device_id": device_id,
    "session_id": session_id,
    "photos": uploaded,
    "chronicle_events": [e[0] for e in events],
}
manifest_path = os.path.join(lab, "seed-manifest.json")
with open(manifest_path, "w") as f:
    json.dump(manifest, f, indent=2)
print(f"    Manifest: {manifest_path}")
PYEOF

echo ""

# ── write demo.env ─────────────────────────────────────────────────
cat > "$LAB_DIR/demo.env" <<EOF
DEMO_LAB_DIR=$LAB_DIR
DEMO_MAXWELL_PORT=$M_PORT
DEMO_TRINITY_PORT=$T_PORT
DEMO_MAXWELL_IDENTITY=$M_ID
DEMO_TRINITY_IDENTITY=$T_ID
DEMO_MAXWELL_HOME=$M_HOME
DEMO_TRINITY_HOME=$T_HOME
DEMO_MAXWELL_TOKEN=$M_TOKEN
DEMO_TRINITY_TOKEN=$T_TOKEN
DEMO_MAXWELL_PID=$M_PID
DEMO_TRINITY_PID=$T_PID
DEMO_RELATIONSHIP_ID=$REL_ID
DEMO_MARKER=$DEMO_MARKER
EOF

echo ""
echo "═══════════════════════════════════════════════════════════"
echo "  Killer Demo Slice — Seeded and Ready"
echo "═══════════════════════════════════════════════════════════"
echo ""
echo "  Lab:            $LAB_DIR"
echo "  demo.env:       $LAB_DIR/demo.env"
echo "  seed-manifest:  $LAB_DIR/seed-manifest.json"
echo ""
echo "  Maxwell:        http://127.0.0.1:$M_PORT  (PID $M_PID)"
echo "  Trinity:        http://127.0.0.1:$T_PORT  (PID $T_PID)"
echo ""
echo "  Kin:            Active ($REL_ID)"
echo "  Photos:         2 gallery-worthy + 1 private"
echo "  Chronicle:      4 seed events"
echo ""
echo "  Start the demo: scripts/demo/start-killer-slice.sh"
echo "  Stop the demo:  scripts/demo/stop-killer-slice.sh"
echo "═══════════════════════════════════════════════════════════"
