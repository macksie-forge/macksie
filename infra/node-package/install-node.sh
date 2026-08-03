#!/usr/bin/env bash
# install-node.sh — Install the Macksie node package on a Linux host.
#
# Creates a dedicated system user, installs the binary, systemd services,
# and unclaimed health server. The node starts in UNCLAIMED state — no
# identity, no keys, no personal data.
#
# Must be run as root (or with sudo).
#
# Usage: sudo ./install-node.sh [--binary PATH] [--prefix /usr/local]

set -euo pipefail

BINARY_PATH=""
PREFIX="/usr/local"
NODE_USER="macksie-node"
NODE_GROUP="macksie-node"
STATE_DIR="/var/lib/macksie-node"
LOG_DIR="/var/log/macksie-node"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

usage() {
    echo "Usage: $0 [--binary PATH] [--prefix /usr/local]"
    echo ""
    echo "  --binary PATH   Path to macksie-core binary (default: build from source)"
    echo "  --prefix PATH   Installation prefix (default: /usr/local)"
    exit 1
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --binary) BINARY_PATH="$2"; shift 2 ;;
        --prefix) PREFIX="$2"; shift 2 ;;
        --help|-h) usage ;;
        *) echo "Unknown option: $1"; usage ;;
    esac
done

# Must be root
if [[ $EUID -ne 0 ]]; then
    echo "ERROR: This script must be run as root (or with sudo)."
    exit 1
fi

echo "=== Macksie Node Package Installer ==="
echo "  Prefix:     $PREFIX"
echo "  User:       $NODE_USER"
echo "  State dir:  $STATE_DIR"
echo "  Log dir:    $LOG_DIR"
echo ""

# 1. Create system user and group
if ! id "$NODE_USER" &>/dev/null; then
    echo "[1/6] Creating system user: $NODE_USER"
    useradd --system --create-home --home-dir "$STATE_DIR" \
        --shell /usr/sbin/nologin "$NODE_USER"
else
    echo "[1/6] System user $NODE_USER already exists — skipping"
fi

# 2. Create directories
echo "[2/6] Creating directories"
mkdir -p "$STATE_DIR/.config/macksie"
mkdir -p "$STATE_DIR/.local/share/macksie"
mkdir -p "$LOG_DIR"
mkdir -p "$PREFIX/bin"
mkdir -p "$PREFIX/lib/macksie-node"
chmod 700 "$STATE_DIR/.config/macksie"
chmod 700 "$STATE_DIR/.local/share/macksie"
chown -R "$NODE_USER:$NODE_GROUP" "$STATE_DIR" "$LOG_DIR"

# 3. Install binary
if [[ -n "$BINARY_PATH" ]]; then
    if [[ ! -f "$BINARY_PATH" ]]; then
        echo "ERROR: Binary not found at $BINARY_PATH"
        exit 1
    fi
    echo "[3/6] Installing binary from $BINARY_PATH"
    install -m 755 -o root -g root "$BINARY_PATH" "$PREFIX/bin/macksie-core"
else
    # Build from source
    REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
    if [[ ! -f "$REPO_ROOT/core/Cargo.toml" ]]; then
        echo "ERROR: Cannot find core/Cargo.toml. Use --binary to specify a pre-built binary."
        exit 1
    fi
    echo "[3/6] Building macksie-core from source"
    (cd "$REPO_ROOT/core" && cargo build --release)
    install -m 755 -o root -g root "$REPO_ROOT/core/target/release/macksie-core" \
        "$PREFIX/bin/macksie-core"
fi

# 4. Install unclaimed health server and management command
echo "[4/6] Installing support scripts"
install -m 755 -o root -g root "$SCRIPT_DIR/unclaimed-server" \
    "$PREFIX/lib/macksie-node/unclaimed-server"
install -m 755 -o root -g root "$SCRIPT_DIR/macksie-node" \
    "$PREFIX/bin/macksie-node"

# 5. Install systemd services
echo "[5/6] Installing systemd services"
install -m 644 -o root -g root "$SCRIPT_DIR/macksie-core.service" \
    /etc/systemd/system/macksie-core.service
install -m 644 -o root -g root "$SCRIPT_DIR/macksie-node-unclaimed.service" \
    /etc/systemd/system/macksie-node-unclaimed.service

# 6. Enable services (unclaimed will start, claimed will wait for ConditionPathExists)
echo "[6/6] Enabling services"
systemctl daemon-reload
systemctl enable macksie-core.service
systemctl enable macksie-node-unclaimed.service
systemctl start macksie-node-unclaimed.service

# Write unclaimed marker (explicit — no claimed file means unclaimed)
if [[ ! -f "$STATE_DIR/claimed" ]]; then
    echo ""
    echo "=== NODE UNCLAIMED ==="
    echo "  Health check: curl http://127.0.0.1:7331/health"
    echo "  Claim:        sudo macksie-node claim"
    echo "  Status:       systemctl status macksie-node-unclaimed"
    echo "  Logs:         journalctl -u macksie-node-unclaimed -f"
    echo ""
    echo "No identity, keys, or personal data have been created."
fi
