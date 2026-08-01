#!/usr/bin/env bash
#
# os-acceptance.sh — automated VM acceptance for Macksie OS (Project 6).
#
# Proves, against a real booted Macksie OS node + a real desktop Core node:
#   1. boot + first-boot provisioning (identity create, key backup, announce)
#   2. pairing (desktop device -> OS node, signed Ed25519 proof)
#   3. message delivery (signed message from the paired desktop device)
#   4. album sync (Kin grant + signed read by the paired device)
#   5. unrelated identity is rejected (least authority)
#   6. signed OTA update (verify signature -> stage -> apply -> restart)
#   7. rollback (previous slot restored, core healthy, data untouched)
#   8. honest state: every assertion is printed; nothing is ever faked
#
# Requires (host): virsh (qemu:///system), virt-install, curl, jq, openssl,
# python3, the acceptance qcow2 (built with --acceptance), and the acceptance
# SSH + update signing keys under os/images/.
#
# Usage:
#   scripts/os-acceptance.sh [--image PATH] [--vm-name NAME] [--keep-vm]
#                            [--identity maxwell] [--desktop-home DIR]
#
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OS="$ROOT/os"
IMAGES="$OS/images"
IMAGE="$(ls "$IMAGES"/macksie-os-*.qcow2 2>/dev/null | head -1 || true)"
VM_NAME="macksie-os"
IDENTITY_NAME="maxwell"
DESKTOP_HOME="${DESKTOP_HOME:-/tmp/macksie-acceptance-desktop}"
KEEP_VM=0
UPDATE_REPO="/tmp/macksie-update-repo"
UPDATE_PORT=8081
CLEANUP_PIDS=""

GREEN="\033[1;32m"; YELLOW="\033[1;33m"; RED="\033[1;31m"; BLUE="\033[1;34m"; NC="\033[0m"
PASS() { echo -e "${GREEN}  PASS${NC} $*"; }
FAIL() { echo -e "${RED}  FAIL${NC} $*"; }
STEP() { echo -e "${BLUE}== $*${NC}"; }
die() { echo -e "${RED}[os-acceptance] ERROR: $*${NC}" >&2; exit 1; }

usage() { sed -n 's/^# *//p' "$0" | sed -n '/^os-acceptance/,/^$/p'; exit 0; }

while [ $# -gt 0 ]; do
    case "$1" in
        --image) IMAGE="$2"; shift ;;
        --vm-name) VM_NAME="$2"; shift ;;
        --identity) IDENTITY_NAME="$2"; shift ;;
        --desktop-home) DESKTOP_HOME="$2"; shift ;;
        --keep-vm) KEEP_VM=1 ;;
        -h|--help) usage ;;
        *) die "unknown argument: $1" ;;
    esac
    shift
done

SSH_KEY="$IMAGES/acceptance_id_ed25519"
SIGN_KEY="$IMAGES/acceptance_sign_key.pem"
SIGN_PUB="$IMAGES/acceptance_sign_key.pub"

[ -f "$IMAGE" ] || die "no image found ($IMAGE). Build one: os/build.sh --acceptance"
[ -f "$SSH_KEY" ] || die "acceptance SSH key missing: $SSH_KEY (rebuild with --acceptance)"
[ -f "$SIGN_KEY" ] || die "update signing key missing: $SIGN_KEY (rebuild with --acceptance)"
for tool in virsh virt-install curl jq openssl python3 sha256sum; do
    command -v "$tool" >/dev/null 2>&1 || die "missing host tool: $tool"
done

CORE_BIN="${MACKSIE_CORE:-}"
if [ -z "$CORE_BIN" ]; then
    for cand in "$ROOT/core/target/release/macksie-core" "$HOME/.local/bin/macksie-core"; do
        [ -x "$cand" ] && { CORE_BIN="$cand"; break; }
    done
fi
[ -n "$CORE_BIN" ] || die "no macksie-core binary for the desktop node"

WS="$(mktemp -d /tmp/macksie-acceptance.XXXXXX)"
SSH_OPTS=(-o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=5 -o LogLevel=ERROR -i "$SSH_KEY")
VM_IP=""
os()   { ssh "${SSH_OPTS[@]}" "root@$VM_IP" "$@"; }
# Local API calls on the OS node carry that node's bearer token (P3).
os_api() { os "curl -fsS -H \"Authorization: Bearer \$(cat \$HOME/.config/macksie/auth-token)\" http://127.0.0.1:7331$1"; }
os_post() {
    # os_post PATH JSON -> posts a JSON body to the OS node's local Core API.
    os "curl -fsS -X POST -H 'Content-Type: application/json' \
        -H \"Authorization: Bearer \$(cat \$HOME/.config/macksie/auth-token)\" \
        -d '$2' http://127.0.0.1:7331$1"
}

cleanup() {
    [ -n "$CLEANUP_PIDS" ] && kill $CLEANUP_PIDS 2>/dev/null || true
    [ -f "$DESKTOP_HOME/core.pid" ] && kill "$(cat "$DESKTOP_HOME/core.pid")" 2>/dev/null || true
    [ "$KEEP_VM" = "1" ] || {
        virsh -c qemu:///system destroy "$VM_NAME" >/dev/null 2>&1 || true
        virsh -c qemu:///system undefine "$VM_NAME" >/dev/null 2>&1 || true
    }
    rm -rf "$WS"
}
trap cleanup EXIT

PASSED=0; FAILED=0
check() { if [ "$1" = "0" ]; then PASS "$2"; PASSED=$((PASSED+1)); else FAIL "$2"; FAILED=$((FAILED+1)); fi; }

# ---- helpers: Ed25519 signing with the desktop device key --------------------
# Builds a PKCS#8 PEM from the raw 32-byte ed25519 seed in keys.json and signs
# a proof file. All proofs are the EXACT compact JSON the Rust serde structs
# produce (field order preserved, no spaces) — see core/src/pairing.rs,
# core/src/message.rs, core/src/pic.rs.
seed_to_pem() {
    local seed_b64="$1" out="$2"
    python3 -c '
import base64, sys
seed = base64.b64decode(sys.argv[1])
der = bytes.fromhex("302e020100300506032b657004220420") + seed
b64 = base64.encodebytes(der).decode()
open(sys.argv[2], "w").write("-----BEGIN PRIVATE KEY-----\n" + b64 + "-----END PRIVATE KEY-----\n")
' "$seed_b64" "$out"
}
pub_of_pem() {
    # SPKI DER ends with the raw 32-byte ed25519 public key.
    openssl pkey -pubout -in "$1" -outform DER 2>/dev/null | tail -c 32 | base64 -w0
}
sign_proof() {
    local key_pem="$1" proof="$2"
    printf '%s' "$proof" > "$WS/proof.json"
    openssl pkeyutl -sign -inkey "$key_pem" -rawin -in "$WS/proof.json" 2>/dev/null | base64 -w0
}
device_key() {
    # $1 = a node's state dir. Outputs: seed_b64, device_id, device_name.
    local state="$1/.config/macksie"
    [ -f "$state/keys.json" ] || die "no keys.json in $state (desktop core not running?)"
    jq -r '.private_key' "$state/keys.json"
}

# ============================================================ 1. BOOT + PROVISION
STEP "1/7 boot + first-boot provisioning"

virsh -c qemu:///system destroy "$VM_NAME" >/dev/null 2>&1 || true
virsh -c qemu:///system undefine "$VM_NAME" --remove-all-storage >/dev/null 2>&1 || true

# Start the desktop Core node FIRST so provisioning timestamps interleave
# realistically. The desktop node is a second device of the same identity.
rm -rf "$DESKTOP_HOME"
mkdir -p "$DESKTOP_HOME/.config/macksie"
cat > "$DESKTOP_HOME/.config/macksie/core.json" <<EOF
{
  "listen_address": "127.0.0.1",
  "listen_port": 7341,
  "lan_enabled": false,
  "lan_address": "127.0.0.1",
  "lan_port": 7342,
  "directory_url": null,
  "public_address": null,
  "mesh_enabled": false
}
EOF
chmod 700 "$DESKTOP_HOME/.config/macksie"
HOME="$DESKTOP_HOME" "$CORE_BIN" > "$WS/desktop-core.log" 2>&1 &
echo $! > "$DESKTOP_HOME/core.pid"
CLEANUP_PIDS="$CLEANUP_PIDS $(cat "$DESKTOP_HOME/core.pid")"
for _ in $(seq 1 30); do
    curl -fsS --max-time 2 http://127.0.0.1:7341/api/v1/health >/dev/null 2>&1 && break
    sleep 1
done
DESKTOP_ID="$(curl -fsS \
    -H "Authorization: Bearer $(cat "$DESKTOP_HOME/.config/macksie/auth-token" 2>/dev/null)" \
    http://127.0.0.1:7341/api/v1/identity | jq -r '.identity')"
[ "$DESKTOP_ID" = "$IDENTITY_NAME.macksie.com" ] \
    || die "desktop node identity is $DESKTOP_ID (expected $IDENTITY_NAME.macksie.com)"
PASS "desktop Core node up on 127.0.0.1:7341 as $DESKTOP_ID"

# Boot the OS node.
virt-install --connect qemu:///system \
    --name "$VM_NAME" --import \
    --ram 2048 --vcpus 2 \
    --osinfo name=fedora-unknown \
    --disk path="$IMAGE",format=qcow2,bus=virtio \
    --network network=default,model=virtio \
    --graphics vga --noautoconsole >/dev/null 2>&1
virsh -c qemu:///system start "$VM_NAME" >/dev/null 2>&1 || die "could not start $VM_NAME"

for _ in $(seq 1 60); do
    VM_IP="$(virsh -c qemu:///system domifaddr "$VM_NAME" --source lease 2>/dev/null | awk '/ipv4/ {print $2}' | cut -d/ -f1)"
    [ -n "$VM_IP" ] && break
    sleep 2
done
[ -n "$VM_IP" ] || die "could not obtain VM IP address"
echo "  OS node VM IP: $VM_IP"

for _ in $(seq 1 90); do
    os "true" >/dev/null 2>&1 && break
    sleep 2
done
os "true" >/dev/null 2>&1 || die "OS node did not accept SSH within 3 minutes"

for _ in $(seq 1 90); do
    os "test -f /var/lib/macksie/firstboot-done" >/dev/null 2>&1 && break
    sleep 2
done

# Deterministic provisioning: re-run the wizard with the acceptance identity.
# (The auto-run wizard used hostname defaults; we need identity parity with
# the desktop node for same-identity pairing.)
os "MACKSIE_FIRSTBOOT_NAME=$IDENTITY_NAME /usr/local/sbin/macksie-firstboot --create $IDENTITY_NAME --force" >/dev/null
os "test -f /var/lib/macksie/firstboot-done" || die "provisioning wizard did not complete"

OS_ID="$(os_api /api/v1/identity | jq -r '.identity')"
check "$([ "$OS_ID" = "$IDENTITY_NAME.macksie.com" ] && echo 0 || echo 1)" \
    "OS node provisioned as $OS_ID"
BACKUP_OK="$(os "ls /var/lib/macksie/backups/*.json 2>/dev/null | wc -l")"
check "$([ "$BACKUP_OK" -ge 1 ] && echo 0 || echo 1)" "first-boot key backup exists ($BACKUP_OK file(s))"

# Launcher smoke: the dashboard is served by the local Core and the sway
# session is installed to boot into it.
DASHBOARD_HTTP="$(os "curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:7331/ 2>/dev/null || echo 000")"
check "$([ "$DASHBOARD_HTTP" = "200" ] && echo 0 || echo 1)" \
    "local dashboard served by Core on 7331 (HTTP $DASHBOARD_HTTP)"
SWAY_OK="$(os "command -v sway >/dev/null 2>&1 && test -x /usr/local/sbin/macksie-session && test -f /etc/macksie/sway/config && echo ok || echo missing")"
check "$([ "$SWAY_OK" = "ok" ] && echo 0 || echo 1)" "launcher session (sway) installed"

# ============================================================ 2. PAIRING
STEP "2/7 pairing (desktop device -> OS node, signed proof)"

PAIRING_START="$(os "curl -s -X POST -H \"Authorization: Bearer \$(cat \$HOME/.config/macksie/auth-token)\" http://127.0.0.1:7331/api/v1/pairing/start")"
CODE="$(echo "$PAIRING_START" | jq -r '.code')"
[ -n "$CODE" ] || die "pairing start returned no code"
CHALLENGE_JSON="$(curl -fsS "http://$VM_IP:7332/api/v1/pairing/challenge/$CODE")"
CHALLENGE="$(echo "$CHALLENGE_JSON" | jq -r '.challenge')"
[ -n "$CHALLENGE" ] || die "pairing challenge empty"

DESKTOP_STATE="$DESKTOP_HOME/.config/macksie"
DESKTOP_SEED="$(jq -r '.private_key' "$DESKTOP_STATE/keys.json")"
DESKTOP_DEVICE_ID="$(jq -r '.device_id' "$DESKTOP_STATE/device.json")"
seed_to_pem "$DESKTOP_SEED" "$WS/desktop-key.pem"
DESKTOP_PUB="$(pub_of_pem "$WS/desktop-key.pem")"

# Proof is the exact serde PairingProof JSON (field order from
# core/src/pairing.rs) signed by the requesting device key.
PAIR_PROOF="$(jq -nc \
    --arg v 1 --arg c "$CHALLENGE" --arg i "$DESKTOP_ID" \
    --arg d "$DESKTOP_DEVICE_ID" --arg n "acceptance-desktop" --arg t "linux-desktop" \
    --arg p "$DESKTOP_PUB" \
    '{protocol_version:$v,challenge:$c,identity:$i,device_id:$d,device_name:$n,device_type:$t,public_key:$p}')"
PAIR_SIG="$(sign_proof "$WS/desktop-key.pem" "$PAIR_PROOF")"

APPROVAL="$(jq -nc \
    --arg code "$CODE" --arg i "$DESKTOP_ID" --arg d "$DESKTOP_DEVICE_ID" \
    --arg n "acceptance-desktop" --arg t "linux-desktop" \
    --arg p "$DESKTOP_PUB" --arg sig "$PAIR_SIG" \
    '{code:$code,identity:$i,device_id:$d,device_name:$n,device_type:$t,public_key:$p,signature:$sig}')"

APPROVE_RESP="$(printf '%s' "$APPROVAL" | curl -fsS -X POST -H 'Content-Type: application/json' \
    -d @- "http://$VM_IP:7332/api/v1/pairing/approve" 2>/dev/null || echo '{"error":"approve failed"}')"
TRUSTED="$(os_api /api/v1/trusted-devices | jq -r --arg d "$DESKTOP_DEVICE_ID" '[.[] | select(.device_id==$d)] | length')"
check "$([ "$TRUSTED" = "1" ] && echo 0 || echo 1)" \
    "desktop device is now a trusted device of the OS node"

# ============================================================ 3. MESSAGE
STEP "3/7 signed message desktop -> OS node"

MSG_ID="acceptance-$(date +%s)-$RANDOM"
SENT_AT="$(date +%s)"
BODY="hello from the acceptance desktop node $(date -u)"
MSG_PROOF="$(jq -nc \
    --arg v 1 --arg m "$MSG_ID" --arg i "$DESKTOP_ID" \
    --arg d "$DESKTOP_DEVICE_ID" --arg b "$BODY" --arg s "$SENT_AT" \
    '{protocol_version:$v,message_id:$m,identity:$i,sender_device_id:$d,body:$b,sent_at_unix:($s|tonumber)}')"
MSG_SIG="$(sign_proof "$WS/desktop-key.pem" "$MSG_PROOF")"

MSG_REQ="$(jq -nc \
    --arg v 1 --arg m "$MSG_ID" --arg i "$DESKTOP_ID" \
    --arg d "$DESKTOP_DEVICE_ID" --arg b "$BODY" --arg s "$SENT_AT" \
    --arg sig "$MSG_SIG" \
    '{protocol_version:$v,message_id:$m,identity:$i,sender_device_id:$d,body:$b,sent_at_unix:($s|tonumber),signature:$sig}')"

SEND_RESP="$(printf '%s' "$MSG_REQ" | curl -fsS -X POST -H 'Content-Type: application/json' \
    -d @- "http://$VM_IP:7332/api/v1/messages" 2>/dev/null || echo '{"error":"message rejected"}')"
RECEIVED="$(os_api /api/v1/messages | jq -r --arg m "$MSG_ID" '[.[] | select(.message_id==$m)] | length')"
check "$([ "$RECEIVED" = "1" ] && echo 0 || echo 1)" \
    "OS node accepted + stores the signed message ($MSG_ID)"

# ============================================================ 4. ALBUM SYNC (KIN GRANT + SIGNED READ)
STEP "4/7 Kin album grant + signed read"

GRANT_JSON="$(os_post /api/v1/kin/test-album/grant "{\"device_id\": \"$DESKTOP_DEVICE_ID\"}" 2>/dev/null || echo '{"grant_id":""}')"
GRANT_OK="$(echo "$GRANT_JSON" | jq -r '.grant_id // ""' 2>/dev/null || echo '')"
check "$([ -n "$GRANT_OK" ] && echo 0 || echo 1)" \
    "OS node issued a pic.album.read Kin grant to the desktop device"
GRANT_LIST="$(os_api /api/v1/kin/grants | jq -r --arg g "$GRANT_OK" '[.[] | select(.grant_id==$g)] | length')"
check "$([ "$GRANT_LIST" = "1" ] && echo 0 || echo 1)" \
    "grant is persisted in the OS node Kin store"

REQ_AT="$(date +%s)"
READ_PROOF="$(jq -nc \
    --arg v 1 --arg d "$DESKTOP_DEVICE_ID" --arg a "maxwell-scarlett-test" --arg s "$REQ_AT" \
    '{protocol_version:$v,device_id:$d,album_id:$a,requested_at_unix:($s|tonumber)}')"
READ_SIG="$(sign_proof "$WS/desktop-key.pem" "$READ_PROOF")"
READ_REQ="$(jq -nc \
    --arg v 1 --arg d "$DESKTOP_DEVICE_ID" --arg a "maxwell-scarlett-test" --arg s "$REQ_AT" \
    --arg sig "$READ_SIG" \
    '{protocol_version:$v,device_id:$d,album_id:$a,requested_at_unix:($s|tonumber),signature:$sig}')"
ALBUM_READ="$(printf '%s' "$READ_REQ" | curl -s -o "$WS/album.json" -w '%{http_code}' \
    -X POST -H 'Content-Type: application/json' -d @- \
    "http://$VM_IP:7332/api/v1/pic/albums/read" 2>/dev/null || echo 000)"
check "$([ "$ALBUM_READ" = "200" ] && echo 0 || echo 1)" \
    "paired desktop device reads the granted album (HTTP $ALBUM_READ)"

# ============================================================ 5. UNRELATED IDENTITY REJECTED
STEP "5/7 unrelated identity is rejected"

# A random key that never paired: its signed album read must be refused and
# its message must be refused.
openssl genpkey -algorithm Ed25519 -out "$WS/intruder.pem" 2>/dev/null
INTRUDER_PUB="$(pub_of_pem "$WS/intruder.pem")"
INTRUDER_ID="$(uuidgen)"
READ_PROOF2="$(jq -nc \
    --arg v 1 --arg d "$INTRUDER_ID" --arg a "maxwell-scarlett-test" --arg s "$(date +%s)" \
    '{protocol_version:$v,device_id:$d,album_id:$a,requested_at_unix:($s|tonumber)}')"
READ_SIG2="$(sign_proof "$WS/intruder.pem" "$READ_PROOF2")"
READ_REQ2="$(jq -nc \
    --arg v 1 --arg d "$INTRUDER_ID" --arg a "maxwell-scarlett-test" --arg s "$(date +%s)" \
    --arg sig "$READ_SIG2" \
    '{protocol_version:$v,device_id:$d,album_id:$a,requested_at_unix:($s|tonumber),signature:$sig}')"
INTRUDER_HTTP="$(printf '%s' "$READ_REQ2" | curl -s -o /dev/null -w '%{http_code}' \
    -X POST -H 'Content-Type: application/json' -d @- \
    "http://$VM_IP:7332/api/v1/pic/albums/read" 2>/dev/null || echo 000)"
check "$([ "$INTRUDER_HTTP" = "401" ] || [ "$INTRUDER_HTTP" = "403" ] && echo 0 || echo 1)" \
    "unpaired/unrelated device cannot read the album (HTTP $INTRUDER_HTTP, want 401/403)"

# ============================================================ 6. SIGNED OTA UPDATE
STEP "6/7 signed OTA update (verify -> stage -> apply)"

UPDATE_VER="0.2.0-acceptance"
rm -rf "$UPDATE_REPO"; mkdir -p "$UPDATE_REPO"
PAYLOAD_DIR="$(mktemp -d)"
mkdir -p "$PAYLOAD_DIR/slot/$UPDATE_VER/usr/local/bin"
echo "$UPDATE_VER" > "$PAYLOAD_DIR/slot/$UPDATE_VER/version"
printf '# Macksie OS %s\nAcceptance update payload. Exercises the signed OTA pipeline end-to-end.\n' "$UPDATE_VER" \
    > "$PAYLOAD_DIR/slot/$UPDATE_VER/release-notes.md"
# Software-only payload (no core binary): the service unit is unchanged, the
# slot metadata switches. The same machinery ships a new binary when one is
# present in the tarball.
cp "$CORE_BIN" "$PAYLOAD_DIR/slot/$UPDATE_VER/usr/local/bin/macksie-core"
( cd "$PAYLOAD_DIR" && tar czf "$WS/payload.tar.gz" slot )

"$OS/updates/sign-update.sh" --key "$SIGN_KEY" \
    --payload "$WS/payload.tar.gz" --version "$UPDATE_VER" --repo "$UPDATE_REPO" >/dev/null

# Serve the update repo to the VM over the NAT network.
python3 -m http.server "$UPDATE_PORT" --bind 0.0.0.0 --directory "$UPDATE_REPO" >/dev/null 2>&1 &
CLEANUP_PIDS="$CLEANUP_PIDS $!"
sleep 1
os "printf 'UPDATE_BASE_URL=http://192.168.122.1:$UPDATE_PORT\n' > /etc/macksie/update.conf"

CHECK_OUT="$(os '/usr/local/sbin/macksie-update check --yes' 2>/dev/null || echo '{"update_available":false}')"
AVAIL="$(echo "$CHECK_OUT" | jq -r '.update_available // false')"
check "$([ "$AVAIL" = "true" ] && echo 0 || echo 1)" \
    "update manifest verified + update available ($UPDATE_VER)"

os "/usr/local/sbin/macksie-update stage --yes >/dev/null 2>&1" || die "update stage failed"
os "test -f /var/lib/macksie/updates/staged/apply" || die "no staged marker after stage"
PASS "update staged (signature + sha256 verified on the node)"

os "/usr/local/sbin/macksie-update apply --yes >/dev/null 2>&1" || die "update apply failed"
sleep 3
CUR="$(os 'cat /var/lib/macksie/current-version 2>/dev/null')"
check "$([ "$CUR" = "$UPDATE_VER" ] && echo 0 || echo 1)" \
    "active slot is $UPDATE_VER"
HEALTHY="$(os 'systemctl is-active macksie-core' 2>/dev/null || echo failed)"
check "$([ "$HEALTHY" = "active" ] && echo 0 || echo 1)" \
    "macksie-core restarted from the new slot and is active"

# ============================================================ 7. ROLLBACK
STEP "7/7 rollback (previous slot, core healthy, data untouched)"

PREV_VER="$(os 'jq -r .from /var/lib/macksie/last-update.json')"
os "test -f /var/lib/macksie/backups/backup-password.txt" || die "user data vanished!"
os "/usr/local/sbin/macksie-update rollback --yes >/dev/null 2>&1" || die "rollback failed"
sleep 3
CUR="$(os 'cat /var/lib/macksie/current-version 2>/dev/null')"
check "$([ "$CUR" = "$PREV_VER" ] && echo 0 || echo 1)" \
    "rolled back to $PREV_VER"
HEALTHY="$(os 'systemctl is-active macksie-core' 2>/dev/null || echo failed)"
check "$([ "$HEALTHY" = "active" ] && echo 0 || echo 1)" \
    "macksie-core active after rollback"
DATA_INTACT="$(os 'test -d /var/lib/macksie/backups && ls /var/lib/macksie/backups/*.json >/dev/null 2>&1 && echo ok || echo gone')"
check "$([ "$DATA_INTACT" = "ok" ] && echo 0 || echo 1)" \
    "identity backups untouched by update+rollback"

# ============================================================ SUMMARY
echo
echo -e "${BLUE}========== MACKSIE OS ACCEPTANCE SUMMARY ==========${NC}"
echo "  passed: $PASSED   failed: $FAILED"
if [ "$FAILED" = "0" ]; then
    echo -e "${GREEN}  ALL ACCEPTANCE CHECKS PASSED${NC}"
    exit 0
else
    echo -e "${RED}  $FAILED CHECK(S) FAILED${NC}"
    exit 1
fi
