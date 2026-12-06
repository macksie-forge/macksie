#!/usr/bin/env bash
# uninstall-node.sh — Remove or purge the Macksie node installation.
#
# Two modes:
#   REMOVE  — Remove binary, services, CLI. Preserve identity and state.
#   PURGE   — Remove everything including configuration, state, and identity.
#
# Must be run as root (or with sudo).
#
# Usage:
#   sudo ./uninstall-node.sh [--purge] [--dry-run] [--root PATH] [--yes]

set -euo pipefail

NODE_USER="macksie-node"
STATE_DIR="/var/lib/macksie-node"
LOG_DIR="/var/log/macksie-node"
PREFIX="/usr/local"

PURGE=false
DRY_RUN=false
ROOT_PREFIX=""
AUTO_YES=false

usage() {
    cat <<'EOF'
Usage: sudo ./uninstall-node.sh [OPTIONS]

Remove the Macksie node installation.

Modes:
  (default)         Remove software only — preserve identity and state
  --purge           Remove everything including identity, config, and state

Options:
  --purge           Remove all state, config, and identity material
  --dry-run         Show what would be done without making changes
  --root PATH       Alternate root prefix for testing
  --yes             Skip confirmation prompts
  --help            Show this help message

Examples:
  # Preview removal
  sudo ./uninstall-node.sh --dry-run

  # Remove software, keep state
  sudo ./uninstall-node.sh

  # Complete purge (requires typed confirmation)
  sudo ./uninstall-node.sh --purge
EOF
    exit 1
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --purge)    PURGE=true; shift ;;
        --dry-run)  DRY_RUN=true; shift ;;
        --root)     ROOT_PREFIX="$2"; shift 2 ;;
        --yes)      AUTO_YES=true; shift ;;
        --help|-h)  usage ;;
        *)          echo "Unknown option: $1"; usage ;;
    esac
done

# Compute effective paths
EFFECTIVE_STATE_DIR="${ROOT_PREFIX}${STATE_DIR}"
EFFECTIVE_LOG_DIR="${ROOT_PREFIX}${LOG_DIR}"
EFFECTIVE_BIN_DIR="${ROOT_PREFIX}${PREFIX}/bin"
EFFECTIVE_LIB_DIR="${ROOT_PREFIX}${PREFIX}/lib/macksie-node"
EFFECTIVE_SYSTEMD_DIR="${ROOT_PREFIX}/etc/systemd/system"

run_or_dry() {
    if [[ "$DRY_RUN" == true ]]; then
        echo "  [dry-run] $*"
        return 0
    fi
    "$@"
}

# ─── Display target ────────────────────────────────────────────────────────

if [[ "$PURGE" == true ]]; then
    echo "=== MACKSIE NODE PURGE ==="
    echo ""
    echo "This will PERMANENTLY remove:"
    echo "  - Binary:          ${EFFECTIVE_BIN_DIR}/macksie-core"
    echo "  - CLI:             ${EFFECTIVE_BIN_DIR}/macksie-node"
    echo "  - Unclaimed srv:   ${EFFECTIVE_LIB_DIR}/unclaimed-server"
    echo "  - Service files:   ${EFFECTIVE_SYSTEMD_DIR}/macksie-core.service"
    echo "                     ${EFFECTIVE_SYSTEMD_DIR}/macksie-node-unclaimed.service"
    echo "                     ${EFFECTIVE_SYSTEMD_DIR}/macksie-node-bootstrap.service"
    echo "  - State directory: $EFFECTIVE_STATE_DIR"
    echo "  - Log directory:   $EFFECTIVE_LOG_DIR"
    echo ""
    echo "ALL IDENTITY, KEYS, VAULT DATA, AND CONFIGURATION WILL BE LOST."
    echo ""
else
    echo "=== MACKSIE NODE REMOVAL ==="
    echo ""
    echo "This will remove:"
    echo "  - Binary:          ${EFFECTIVE_BIN_DIR}/macksie-core"
    echo "  - CLI:             ${EFFECTIVE_BIN_DIR}/macksie-node"
    echo "  - Unclaimed srv:   ${EFFECTIVE_LIB_DIR}/unclaimed-server"
    echo "  - Service files:   ${EFFECTIVE_SYSTEMD_DIR}/macksie-core.service"
    echo "                     ${EFFECTIVE_SYSTEMD_DIR}/macksie-node-unclaimed.service"
    echo "                     ${EFFECTIVE_SYSTEMD_DIR}/macksie-node-bootstrap.service"
    echo ""
    echo "This will PRESERVE:"
    echo "  - State directory: $EFFECTIVE_STATE_DIR"
    echo "  - Log directory:   $EFFECTIVE_LOG_DIR"
    echo "  - Identity material and keys"
    echo ""
fi

# ─── Confirmation ──────────────────────────────────────────────────────────

if [[ "$AUTO_YES" == false && "$DRY_RUN" == false ]]; then
    if [[ "$PURGE" == true ]]; then
        echo "Type 'PURGE' to confirm complete removal:"
        read -r response
        if [[ "$response" != "PURGE" ]]; then
            echo "Cancelled."
            exit 0
        fi
    else
        read -r -p "Proceed with removal? [y/N] " response
        if [[ "$response" != "y" && "$response" != "Y" ]]; then
            echo "Cancelled."
            exit 0
        fi
    fi
fi

# ─── Stop services ─────────────────────────────────────────────────────────

echo ""
echo "[1/4] Stopping services"

run_or_dry systemctl stop macksie-core.service 2>/dev/null || true
run_or_dry systemctl stop macksie-node-unclaimed.service 2>/dev/null || true
run_or_dry systemctl stop macksie-node-bootstrap.service 2>/dev/null || true

# ─── Disable and remove service files ──────────────────────────────────────

echo "[2/4] Removing service files"

run_or_dry systemctl disable macksie-core.service 2>/dev/null || true
run_or_dry systemctl disable macksie-node-unclaimed.service 2>/dev/null || true
run_or_dry systemctl disable macksie-node-bootstrap.service 2>/dev/null || true
run_or_dry rm -f "${EFFECTIVE_SYSTEMD_DIR}/macksie-core.service"
run_or_dry rm -f "${EFFECTIVE_SYSTEMD_DIR}/macksie-node-unclaimed.service"
run_or_dry rm -f "${EFFECTIVE_SYSTEMD_DIR}/macksie-node-bootstrap.service"
run_or_dry rm -f "${EFFECTIVE_SYSTEMD_DIR}/macksie-core.service.d/"*.conf

if [[ "$DRY_RUN" == false ]]; then
    systemctl daemon-reload
fi
echo "  Removed service files"

# ─── Remove binaries ───────────────────────────────────────────────────────

echo "[3/4] Removing binaries"

run_or_dry rm -f "${EFFECTIVE_BIN_DIR}/macksie-core"
run_or_dry rm -f "${EFFECTIVE_BIN_DIR}/macksie-core.prev"
run_or_dry rm -f "${EFFECTIVE_BIN_DIR}/macksie-node"
run_or_dry rm -rf "${EFFECTIVE_LIB_DIR}"
echo "  Removed binaries and support files"

# ─── Remove state (purge only) ─────────────────────────────────────────────

echo "[4/4] Final cleanup"

if [[ "$PURGE" == true ]]; then
    run_or_dry rm -rf "$EFFECTIVE_STATE_DIR"
    run_or_dry rm -rf "$EFFECTIVE_LOG_DIR"
    echo "  Removed state and log directories"
fi

# Remove the service user only if no state directories remain
if [[ "$PURGE" == true ]]; then
    if id "$NODE_USER" &>/dev/null; then
        run_or_dry userdel "$NODE_USER" 2>/dev/null || true
        echo "  Removed service user: $NODE_USER"
    fi
fi

echo ""
if [[ "$PURGE" == true ]]; then
    echo "=== NODE COMPLETELY REMOVED ==="
else
    echo "=== NODE SOFTWARE REMOVED (state preserved) ==="
    echo ""
    echo "  State preserved at: $EFFECTIVE_STATE_DIR"
    echo "  To reinstall: sudo ./install-node.sh --binary /path/to/macksie-core --upgrade"
    echo "  To completely remove: sudo ./uninstall-node.sh --purge"
fi
echo ""
