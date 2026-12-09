#!/usr/bin/env bash
# upgrade-live-node.sh — Upgrade the live unclaimed MegaDesk node to canonical package.
#
# Run as: sudo bash scripts/upgrade-live-node.sh
#
# This script:
#   1. Creates a timestamped backup of current service files and binary
#   2. Builds the release binary (if needed)
#   3. Runs the canonical installer in upgrade mode
#   4. Reloads systemd and restarts the unclaimed service
#   5. Verifies health, hardening, and package checks
#   6. Reports results
#
# Does NOT claim an identity. Does NOT reboot. Does NOT modify networking.

set -euo pipefail

REPO="/home/maxwell/macksie"
BINARY="$REPO/target/release/macksie-core"
BACKUP_BASE="/home/maxwell/macksie-backup"
PASS=0
FAIL=0

log() { echo ""; echo "=== $* ==="; echo ""; }
check() {
    local label="$1"; shift
    if "$@" >/dev/null 2>&1; then
        echo "  PASS  $label"; PASS=$((PASS + 1))
    else
        echo "  FAIL  $label"; FAIL=$((FAIL + 1))
    fi
}

# ─── 0. Preflight ──────────────────────────────────────────────────────────

log "0. PREFLIGHT"

if [[ $EUID -ne 0 ]]; then
    echo "ERROR: This script must be run as root (sudo bash $0)"
    exit 1
fi

echo "  Branch:     $(cd "$REPO" && git branch --show-current)"
echo "  HEAD:       $(cd "$REPO" && git rev-parse --short HEAD)"
echo "  Git status: $(cd "$REPO" && git status --short | wc -l) uncommitted files"
echo ""

# Check unclaimed state
if [[ -f /var/lib/macksie-node/claimed ]]; then
    echo "ERROR: Node appears CLAIMED. Aborting."
    exit 1
fi
echo "  Node state: UNCLAIMED (no claimed marker)"

# Check no identity
if [[ -f /var/lib/macksie-node/.config/macksie/identity.json ]]; then
    echo "  WARNING: identity.json exists (will not be modified)"
else
    echo "  identity.json: absent"
fi

if [[ -f /var/lib/macksie-node/.config/macksie/keys.json ]]; then
    echo "  WARNING: keys.json exists (will not be modified)"
else
    echo "  keys.json: absent"
fi

echo ""

# ─── 1. Backup ─────────────────────────────────────────────────────────────

log "1. BACKUP"

BACKUP_DIR="${BACKUP_BASE}-$(date +%Y%m%d-%H%M%S)"
mkdir -p "$BACKUP_DIR"

for src in \
    /etc/systemd/system/macksie-core.service \
    /etc/systemd/system/macksie-node-unclaimed.service \
    /usr/local/bin/macksie-core \
    /usr/local/bin/macksie-node; do
    if [[ -f "$src" ]]; then
        cp -a "$src" "$BACKUP_DIR/"
        echo "  Backed up: $src"
    else
        echo "  SKIP (not found): $src"
    fi
done

echo ""
echo "  Backup directory: $BACKUP_DIR"
echo ""
echo "  Ownership and permissions (pre-upgrade):"
ls -la "$BACKUP_DIR/"
echo ""
echo "  Checksums:"
sha256sum "$BACKUP_DIR"/* 2>/dev/null || echo "  (no files to checksum)"

echo "$BACKUP_DIR" > /tmp/macksie-backup-path.txt

# ─── 2. Build ──────────────────────────────────────────────────────────────

log "2. BUILD"

if [[ -x "$BINARY" ]]; then
    echo "  Release binary exists: $BINARY"
    echo "  Size: $(du -h "$BINARY" | cut -f1)"
    echo "  SHA256: $(sha256sum "$BINARY" | cut -d' ' -f1)"
else
    echo "  Building release binary..."
    cd "$REPO"
    sudo -u maxwell cargo build --release -p macksie-core 2>&1 | tail -5
fi

# ─── 3. Dry run ────────────────────────────────────────────────────────────

log "3. DRY RUN"

cd "$REPO"
bash infra/node-package/install-node.sh --binary "$BINARY" --dry-run --upgrade 2>&1

echo ""
echo "  Dry run complete. Proceeding with live upgrade..."

# ─── 4. Live upgrade ───────────────────────────────────────────────────────

log "4. LIVE UPGRADE"

bash infra/node-package/install-node.sh --binary "$BINARY" --upgrade 2>&1

# ─── 5. Verify ─────────────────────────────────────────────────────────────

log "5. VERIFY LIVE INSTALLATION"

echo "--- systemctl daemon-reload ---"
systemctl daemon-reload

echo ""
echo "--- macksie-node-unclaimed.service status ---"
systemctl restart macksie-node-unclaimed.service 2>&1 || true
sleep 2
systemctl status macksie-node-unclaimed.service --no-pager 2>&1 | head -15

echo ""
echo "--- Health check ---"
sleep 2
HEALTH=$(curl --fail --silent http://127.0.0.1:7331/health 2>&1) || HEALTH="FAILED"
echo "  $HEALTH"

echo ""
echo "--- Package verification ---"
bash "$REPO/infra/node-package/verify-package.sh" 2>&1

echo ""
echo "--- Service hardening checks ---"
for setting in \
    "CapabilityBoundingSet=" \
    "RestrictAddressFamilies=" \
    "UMask=0077" \
    "ProtectSystem=strict" \
    "NoNewPrivileges=true" \
    "MemoryDenyWriteExecute=true"; do
    if grep -q "^${setting}" /etc/systemd/system/macksie-core.service 2>/dev/null; then
        echo "  PASS  $setting (claimed service)"
    else
        echo "  FAIL  $setting (claimed service)"
    fi
    if grep -q "^${setting}" /etc/systemd/system/macksie-node-unclaimed.service 2>/dev/null; then
        echo "  PASS  $setting (unclaimed service)"
    else
        echo "  FAIL  $setting (unclaimed service)"
    fi
done

echo ""
echo "--- Listener check ---"
ss -ltnp 2>/dev/null | grep 7331 || echo "  (no listener found on 7331)"

echo ""
echo "--- Identity safety ---"
if [[ -f /var/lib/macksie-node/.config/macksie/identity.json ]]; then
    echo "  WARNING: identity.json exists"
else
    echo "  PASS  No identity.json"
fi
if [[ -f /var/lib/macksie-node/.config/macksie/keys.json ]]; then
    echo "  WARNING: keys.json exists"
else
    echo "  PASS  No keys.json"
fi
if [[ -f /var/lib/macksie-node/claimed ]]; then
    echo "  FAIL  Claimed marker exists"
else
    echo "  PASS  No claimed marker"
fi

# ─── 6. MemoryDenyWriteExecute observation ─────────────────────────────────

log "6. MEMORYDENYWRITEEXECUTE OBSERVATION"

echo "  Service running under MemoryDenyWriteExecute=true"
echo "  Waiting 60 seconds to observe stability..."
echo ""

sleep 60

echo ""
echo "--- Service status after 60s ---"
systemctl status macksie-node-unclaimed.service --no-pager 2>&1 | head -10

echo ""
echo "--- Health check after 60s ---"
HEALTH2=$(curl --fail --silent http://127.0.0.1:7331/health 2>&1) || HEALTH2="FAILED"
echo "  $HEALTH2"

echo ""
echo "--- Journal (last 2 minutes) ---"
journalctl -u macksie-node-unclaimed.service --since "2 minutes ago" --no-pager 2>&1 | tail -20

MDWE_RESULT="UNKNOWN"
if systemctl is-active --quiet macksie-node-unclaimed.service && [[ "$HEALTH2" != "FAILED" ]]; then
    MDWE_RESULT="PASS — service healthy under MemoryDenyWriteExecute=true"
else
    MDWE_RESULT="FAIL — service not healthy"
fi

# ─── 7. Summary ────────────────────────────────────────────────────────────

log "UPGRADE SUMMARY"

echo "  Backup:           $BACKUP_DIR"
echo "  Binary:           $BINARY"
echo "  Health:           $HEALTH2"
echo "  MemoryDenyWrite:  $MDWE_RESULT"
echo "  Claimed:          NO"
echo "  Reboot:           NO"
echo ""
echo "  Rollback command:"
echo "    sudo cp $BACKUP_DIR/macksie-core.service /etc/systemd/system/"
echo "    sudo cp $BACKUP_DIR/macksie-node-unclaimed.service /etc/systemd/system/"
echo "    sudo cp $BACKUP_DIR/macksie-core /usr/local/bin/"
echo "    sudo cp $BACKUP_DIR/macksie-node /usr/local/bin/"
echo "    sudo systemctl daemon-reload"
echo "    sudo systemctl restart macksie-node-unclaimed.service"
echo ""
echo "=== UPGRADE COMPLETE ==="
