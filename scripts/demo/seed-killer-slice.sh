#!/usr/bin/env bash
# seed-killer-slice.sh — seed the killer demo vertical slice.
#
# Starts one Macksie Core instance (Maxwell), opens a Bridge session
# with real Ed25519 authentication, uploads gallery-worthy and private
# photos through the Bridge vault/save endpoint, and seeds Chronicle
# events so the Manor photo wall has real content.
#
# NO Scarlett identity is used anywhere. Trinity is referenced in
# Chronicle seed events as a fictional adult visitor but does not
# run a separate Keep for this slice.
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

# ── spawn Maxwell's Keep ──────────────────────────────────────────
M_PORT=$(free_port); M_LAN=$(free_port)
M_HOME="$LAB_DIR/maxwell"
M_ID="demo-maxwell.macksie.com"

mkdir -p "$M_HOME/.config/macksie"
ensure_tls "$M_HOME/.config/macksie"
cat >"$M_HOME/.config/macksie/core.json" <<JSON
{"listen_address":"127.0.0.1","listen_port":$M_PORT,"lan_enabled":true,"lan_address":"127.0.0.1","lan_port":$M_LAN,"lan_tls_certificate_path":"tls/cert.pem","lan_tls_private_key_path":"tls/key.pem","mesh_enabled":false}
JSON
cat >"$M_HOME/.config/macksie/identity.json" <<JSON
{"identity":"$M_ID","node_name":"Maxwell","display_name":"Maxwell"}
JSON

echo "==> Starting Maxwell's Keep on port $M_PORT..."
( HOME="$M_HOME" nohup "$CORE_BIN" >"$M_HOME/core.log" 2>&1 ) &
M_PID=$!
disown $M_PID

wait_health "$M_PORT" || {
  echo "ERROR: Maxwell's Keep never became healthy" >&2
  echo "  Log: $M_HOME/core.log" >&2
  kill "$M_PID" 2>/dev/null; rm -f "$DEMO_MARKER"; exit 1
}
echo "    Keep healthy (PID $M_PID)"

M_TOKEN=$(cat "$M_HOME/.config/macksie/auth-token")

# ── Bridge session + photo seeding + Chronicle (Python) ──────────
echo "==> Opening Bridge session and seeding photos + Chronicle..."

python3 - "$M_HOME" "$M_PORT" "$M_TOKEN" "$LAB_DIR" <<'PYEOF'
import base64, hashlib, json, os, sys, time, struct, zlib
from pathlib import Path
import requests
from nacl.signing import SigningKey

home, port, token, lab = sys.argv[1], int(sys.argv[2]), sys.argv[3], sys.argv[4]
keep_url = f"http://127.0.0.1:{port}"
headers = {"Authorization": f"Bearer {token}"}

# Load device keys
with open(Path(home) / ".config/macksie/keys.json") as f:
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
}), headers=headers, timeout=5)
resp.raise_for_status()
session_id = resp.json()["payload"]["session_id"]
print(f"    Bridge session: {session_id[:24]}...")

# Generate sample photos (small colored PNGs)
def make_png(r, g, b, size=64):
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
    ("private-draft.png",      make_png(128, 128, 128), False, "Private Draft Notes"),
]

now = int(time.time())
uploaded = []
gallery_ids = []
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
            "uploaded_at_unix": now,
            "signature": "demo-seed",
        }, session_id), headers=headers, timeout=10)
    resp.raise_for_status()
    file_id = resp.json()["payload"]["file_id"]
    uploaded.append({"file_id": file_id, "file_name": fname,
                     "gallery_worthy": gallery, "title": title})
    if gallery:
        gallery_ids.append(file_id)
    tag = "GALLERY" if gallery else "PRIVATE"
    print(f"    [{tag}] {fname} → {file_id[:16]}...")

# Verify photos were uploaded
resp = requests.post(f"{keep_url}/api/v1/bridge/vault/load",
    json=bridge_envelope({"limit": 50}, session_id), headers=headers, timeout=5)
resp.raise_for_status()
all_photos = resp.json().get("payload", [])
print(f"    Vault: {len(all_photos)} photos uploaded ({len(gallery_ids)} gallery-worthy)")
assert len(all_photos) == 3, f"Expected 3 photos in vault, got {len(all_photos)}"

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
        }, session_id), headers=headers, timeout=5)
    resp.raise_for_status()
    print(f"    [CHRONICLE] {title}")

# Write seed manifest
manifest = {
    "identity": identity,
    "device_id": device_id,
    "session_id": session_id,
    "photos": uploaded,
    "gallery_file_ids": gallery_ids,
    "gallery_count": len(gallery_ids),
    "chronicle_events": [e[0] for e in events],
}
manifest_path = os.path.join(lab, "seed-manifest.json")
with open(manifest_path, "w") as f:
    json.dump(manifest, f, indent=2)

print(f"    All seeding complete. Gallery IDs: {len(gallery_ids)}")
PYEOF

echo ""

# ── write demo.env ─────────────────────────────────────────────────
cat > "$LAB_DIR/demo.env" <<EOF
DEMO_LAB_DIR=$LAB_DIR
DEMO_MAXWELL_PORT=$M_PORT
DEMO_MAXWELL_IDENTITY=$M_ID
DEMO_MAXWELL_HOME=$M_HOME
DEMO_MAXWELL_TOKEN=$M_TOKEN
DEMO_MAXWELL_PID=$M_PID
DEMO_MARKER=$DEMO_MARKER
EOF

echo ""
echo "═══════════════════════════════════════════════════════════"
echo "  Killer Demo Slice — Seeded and Ready"
echo "═══════════════════════════════════════════════════════════"
echo ""
echo "  Lab:            $LAB_DIR"
echo "  Maxwell Core:   http://127.0.0.1:$M_PORT  (PID $M_PID)"
echo "  Photos:         2 gallery-worthy + 1 private"
echo "  Chronicle:      4 seed events"
echo ""
echo "  Start full demo: scripts/demo/start-killer-slice.sh"
echo "  Stop:            scripts/demo/stop-killer-slice.sh"
echo "═══════════════════════════════════════════════════════════"
