#!/usr/bin/env bash
# remove-tunnel.sh — Remove the Cloudflare tunnel and public profile services.
#
# Does NOT delete the tunnel from Cloudflare (requires credentials).
# Only removes local service files and stops services.

set -euo pipefail

echo "=== Removing Public Profile Services ==="
echo ""

if [[ $EUID -ne 0 ]]; then
    echo "ERROR: This script must be run as root (sudo)."
    exit 1
fi

echo "[1/4] Stopping services"
systemctl stop cloudflared-macksie.service 2>/dev/null || true
systemctl stop macksie-node-public-profile.service 2>/dev/null || true

echo "[2/4] Disabling services"
systemctl disable cloudflared-macksie.service 2>/dev/null || true
systemctl disable macksie-node-public-profile.service 2>/dev/null || true

echo "[3/4] Removing service files"
rm -f /etc/systemd/system/cloudflared-macksie.service
rm -f /etc/systemd/system/macksie-node-public-profile.service
rm -f /usr/local/lib/macksie-node/public-profile-server
rm -rf /usr/local/lib/macksie-node/public-profile
systemctl daemon-reload

echo "[4/4] Summary"
echo ""
echo "Local services removed."
echo ""
echo "To also delete the tunnel from Cloudflare (requires credentials):"
echo "  cloudflared tunnel delete macksie-megadesk"
echo ""
echo "To also remove cloudflared:"
echo "  rm -f /usr/local/bin/cloudflared"
echo ""
echo "To remove tunnel credentials:"
echo "  rm -rf /var/lib/macksie-node/.cloudflared"
echo ""
echo "Done."
