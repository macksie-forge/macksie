#!/usr/bin/env bash
# install-node.sh — Install the canonical Macksie node package on a Linux host.
#
# Creates a dedicated system user, installs the binary, systemd services,
# management CLI, and unclaimed health server. The node starts in UNCLAIMED
# state — no identity, no keys, no personal data.
#
# Must be run as root (or with sudo).
#
# Usage:
#   sudo ./install-node.sh [OPTIONS]
#
# Options:
#   --binary PATH       Path to macksie-core binary (required)
#   --root PATH         Alternate root prefix for testing (e.g. /tmp/test-install)
#   --upgrade           Allow overwriting an existing installation
#   --no-enable         Install but do not enable services
#   --no-start          Install but do not start services
#   --dry-run           Show what would be done without making changes
#   --help              Show this help message

set -euo pipefail

BINARY_PATH=""
ROOT_PREFIX=""
NODE_USER="macksie-node"
NODE_GROUP="macksie-node"
STATE_DIR="/var/lib/macksie-node"
LOG_DIR="/var/log/macksie-node"
PREFIX="/usr/local"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

UPGRADE=false
NO_ENABLE=false
NO_START=false
DRY_RUN=false

usage() {
    cat <<'EOF'
Usage: sudo ./install-node.sh [OPTIONS]

Install the canonical Macksie bare-metal node package.

Options:
  --binary PATH       Path to pre-built macksie-core binary (required)
  --root PATH         Alternate root prefix for testing (sets DESTDIR-style paths)
  --upgrade           Allow overwriting an existing installation
  --no-enable         Install but do not enable systemd services
  --no-start          Install but do not start services
  --dry-run           Show what would be done without making changes
  --help              Show this help message

Examples:
  # Dry-run to verify what would happen
  sudo ./install-node.sh --binary /path/to/macksie-core --dry-run

  # Test install to alternate root
  sudo ./install-node.sh --binary /path/to/macksie-core --root /tmp/test-node

  # Production install
  sudo ./install-node.sh --binary /path/to/macksie-core

  # Upgrade existing installation
  sudo ./install-node.sh --binary /path/to/macksie-core --upgrade
EOF
    exit 1
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --binary)    BINARY_PATH="$2"; shift 2 ;;
        --root)      ROOT_PREFIX="$2"; shift 2 ;;
        --upgrade)   UPGRADE=true; shift ;;
        --no-enable) NO_ENABLE=true; shift ;;
        --no-start)  NO_START=true; shift ;;
        --dry-run)   DRY_RUN=true; shift ;;
        --help|-h)   usage ;;
        *)           echo "Unknown option: $1"; usage ;;
    esac
done

# Validate binary path
if [[ -z "$BINARY_PATH" ]]; then
    echo "ERROR: --binary PATH is required."
    echo ""
    usage
fi

if [[ ! -f "$BINARY_PATH" ]]; then
    echo "ERROR: Binary not found at: $BINARY_PATH"
    exit 1
fi

if [[ ! -x "$BINARY_PATH" ]]; then
    echo "ERROR: Binary is not executable: $BINARY_PATH"
    exit 1
fi

# Verify it looks like a real binary (basic ELF check)
if ! file "$BINARY_PATH" | grep -q "ELF"; then
    echo "ERROR: File does not appear to be a Linux ELF binary: $BINARY_PATH"
    echo "  $(file "$BINARY_PATH")"
    exit 1
fi

# Must be root (unless dry-run with root prefix testing)
if [[ "$DRY_RUN" == false && $EUID -ne 0 ]]; then
    echo "ERROR: This script must be run as root (or with sudo)."
    exit 1
fi

# Compute effective paths with root prefix
EFFECTIVE_STATE_DIR="${ROOT_PREFIX}${STATE_DIR}"
EFFECTIVE_LOG_DIR="${ROOT_PREFIX}${LOG_DIR}"
EFFECTIVE_BIN_DIR="${ROOT_PREFIX}${PREFIX}/bin"
EFFECTIVE_LIB_DIR="${ROOT_PREFIX}${PREFIX}/lib/macksie-node"
EFFECTIVE_SYSTEMD_DIR="${ROOT_PREFIX}/etc/systemd/system"

# Check for existing installation
EXISTING_INSTALL=false
if [[ -f "${EFFECTIVE_BIN_DIR}/macksie-core" ]]; then
    EXISTING_INSTALL=true
fi

if [[ "$EXISTING_INSTALL" == true && "$UPGRADE" == false ]]; then
    echo "ERROR: An existing installation was found at ${EFFECTIVE_BIN_DIR}/macksie-core"
    echo ""
    echo "To upgrade, use: --upgrade"
    echo "To do a fresh install, remove the existing installation first."
    exit 1
fi

echo "=== Macksie Node Package Installer ==="
echo ""
echo "  Binary:     $BINARY_PATH"
echo "  Prefix:     $PREFIX"
echo "  Root:       ${ROOT_PREFIX:-/ (live)}"
echo "  User:       $NODE_USER"
echo "  State dir:  $STATE_DIR"
echo "  Log dir:    $LOG_DIR"
echo "  Upgrade:    $UPGRADE"
echo "  Dry run:    $DRY_RUN"
echo ""

if [[ "$EXISTING_INSTALL" == true ]]; then
    echo "  Mode: UPGRADE — existing installation detected"
    echo ""
fi

# ─── Helper functions ───────────────────────────────────────────────────────

run_or_dry() {
    if [[ "$DRY_RUN" == true ]]; then
        echo "  [dry-run] $*"
        return 0
    fi
    "$@"
}

echo "Target paths:"
echo "  Binary:         ${EFFECTIVE_BIN_DIR}/macksie-core"
echo "  CLI:            ${EFFECTIVE_BIN_DIR}/macksie-node"
echo "  Unclaimed srv:  ${EFFECTIVE_LIB_DIR}/unclaimed-server"
echo "  Service (claimed):     ${EFFECTIVE_SYSTEMD_DIR}/macksie-core.service"
echo "  Service (unclaimed):   ${EFFECTIVE_SYSTEMD_DIR}/macksie-node-unclaimed.service"
echo "  Service (bootstrap):   ${EFFECTIVE_SYSTEMD_DIR}/macksie-node-bootstrap.service"
echo "  Service (profile):     ${EFFECTIVE_SYSTEMD_DIR}/macksie-node-public-profile.service"
echo "  Profile server:        ${EFFECTIVE_LIB_DIR}/public-profile-server"
echo "  Profile HTML:          ${EFFECTIVE_LIB_DIR}/public-profile/"
echo "  State:          $EFFECTIVE_STATE_DIR"
echo "  Logs:           $EFFECTIVE_LOG_DIR"
echo ""

# ─── Step 1: Create system user ────────────────────────────────────────────

echo "[1/7] Creating system user"

if id "$NODE_USER" &>/dev/null; then
    echo "  System user $NODE_USER already exists — skipping"
else
    if [[ "$DRY_RUN" == true ]]; then
        echo "  [dry-run] Would create system user: $NODE_USER"
    else
        useradd --system --no-create-home --shell /usr/sbin/nologin "$NODE_USER" || true
        echo "  Created system user: $NODE_USER"
    fi
fi

# ─── Step 2: Create directories ────────────────────────────────────────────

echo "[2/7] Creating directories"

run_or_dry mkdir -p "$EFFECTIVE_STATE_DIR/.config/macksie"
run_or_dry mkdir -p "$EFFECTIVE_STATE_DIR/.local/share/macksie"
run_or_dry mkdir -p "$EFFECTIVE_LOG_DIR"
run_or_dry mkdir -p "$EFFECTIVE_BIN_DIR"
run_or_dry mkdir -p "$EFFECTIVE_LIB_DIR"
run_or_dry mkdir -p "$EFFECTIVE_STATE_DIR"

if [[ "$DRY_RUN" == false ]]; then
    chmod 700 "$EFFECTIVE_STATE_DIR"
    chown -R "$NODE_USER:$NODE_GROUP" "$EFFECTIVE_STATE_DIR" "$EFFECTIVE_LOG_DIR"
    echo "  Created and secured directories"
else
    echo "  [dry-run] Would create and secure directories"
fi

# ─── Step 3: Install binary ────────────────────────────────────────────────

echo "[3/7] Installing binary"

if [[ "$UPGRADE" == true && -f "${EFFECTIVE_BIN_DIR}/macksie-core" ]]; then
    # Create backup of old binary
    BACKUP_PATH="${EFFECTIVE_BIN_DIR}/macksie-core.prev"
    if [[ "$DRY_RUN" == true ]]; then
        echo "  [dry-run] Would backup existing binary to $BACKUP_PATH"
    else
        cp "${EFFECTIVE_BIN_DIR}/macksie-core" "$BACKUP_PATH"
        echo "  Backed up existing binary to $BACKUP_PATH"
    fi
fi

run_or_dry install -m 755 -o root -g root "$BINARY_PATH" "${EFFECTIVE_BIN_DIR}/macksie-core"

# ─── Step 4: Install support scripts ───────────────────────────────────────

echo "[4/7] Installing support scripts"

run_or_dry install -m 755 -o root -g root "$SCRIPT_DIR/unclaimed-server" \
    "${EFFECTIVE_LIB_DIR}/unclaimed-server"
run_or_dry install -m 755 -o root -g root "$SCRIPT_DIR/public-profile-server" \
    "${EFFECTIVE_LIB_DIR}/public-profile-server"
run_or_dry install -m 755 -o root -g root "$SCRIPT_DIR/macksie-node" \
    "${EFFECTIVE_BIN_DIR}/macksie-node"

# Install profile HTML assets
run_or_dry mkdir -p "${EFFECTIVE_LIB_DIR}/public-profile"
run_or_dry install -m 644 -o root -g root "$SCRIPT_DIR/public-profile/profile.html" \
    "${EFFECTIVE_LIB_DIR}/public-profile/profile.html"

# ─── Step 5: Install systemd services ──────────────────────────────────────

echo "[5/7] Installing systemd services"

run_or_dry install -m 644 -o root -g root "$SCRIPT_DIR/macksie-core.service" \
    "${EFFECTIVE_SYSTEMD_DIR}/macksie-core.service"
run_or_dry install -m 644 -o root -g root "$SCRIPT_DIR/macksie-node-unclaimed.service" \
    "${EFFECTIVE_SYSTEMD_DIR}/macksie-node-unclaimed.service"
run_or_dry install -m 644 -o root -g root "$SCRIPT_DIR/macksie-node-bootstrap.service" \
    "${EFFECTIVE_SYSTEMD_DIR}/macksie-node-bootstrap.service"
run_or_dry install -m 644 -o root -g root "$SCRIPT_DIR/macksie-node-public-profile.service" \
    "${EFFECTIVE_SYSTEMD_DIR}/macksie-node-public-profile.service"

# ─── Step 6: Enable and start services ─────────────────────────────────────

echo "[6/7] Configuring systemd"

if [[ "$DRY_RUN" == true ]]; then
    echo "  [dry-run] Would reload systemd daemon"
    echo "  [dry-run] Would enable macksie-core.service"
    echo "  [dry-run] Would enable macksie-node-unclaimed.service"
    if [[ "$NO_START" == false ]]; then
        echo "  [dry-run] Would start macksie-node-unclaimed.service"
    fi
else
    if [[ -n "$ROOT_PREFIX" ]]; then
        # Alternate root (packaging and CI): enable the units offline,
        # against the root only. The live systemd is never touched and
        # nothing is started - there is no running system under a root.
        if [[ "$NO_ENABLE" == false ]]; then
            systemctl --root="$ROOT_PREFIX" enable macksie-core.service
            systemctl --root="$ROOT_PREFIX" enable macksie-node-unclaimed.service
            systemctl --root="$ROOT_PREFIX" enable macksie-node-public-profile.service
        fi
    else
        systemctl daemon-reload
        if [[ "$NO_ENABLE" == false ]]; then
            systemctl enable macksie-core.service
            systemctl enable macksie-node-unclaimed.service
            systemctl enable macksie-node-public-profile.service
        fi
        if [[ "$NO_START" == false ]]; then
            systemctl start macksie-node-unclaimed.service
            # Start public profile if node is already claimed
            if [[ -f "${EFFECTIVE_STATE_DIR}/claimed" ]]; then
                systemctl start macksie-node-public-profile.service
            fi
        fi
    fi
    # Re-enforce state directory permissions - systemd's StateDirectory=
    # may reset mode to 755 when creating/managing the directory.
    chmod 700 "$EFFECTIVE_STATE_DIR"
    chown "$NODE_USER:$NODE_GROUP" "$EFFECTIVE_STATE_DIR"
fi

# ─── Step 7: Summary ───────────────────────────────────────────────────────

echo "[7/7] Installation complete"
echo ""

if [[ -f "${EFFECTIVE_STATE_DIR}/claimed" ]]; then
    echo "  State: CLAIMED"
else
    echo "  State: UNCLAIMED"
    echo ""
    echo "  The node is running in unclaimed state. No identity, keys, or"
    echo "  personal data have been created."
    echo ""
    echo "  Health check: curl http://127.0.0.1:7331/health"
    echo "  Claim:        sudo macksie-node claim"
    echo "  Status:       sudo macksie-node status"
    echo "  Logs:         sudo macksie-node logs"
fi

echo ""
echo "  Binary:     ${EFFECTIVE_BIN_DIR}/macksie-core"
echo "  CLI:        ${EFFECTIVE_BIN_DIR}/macksie-node"
echo "  State:      $EFFECTIVE_STATE_DIR"
echo ""
