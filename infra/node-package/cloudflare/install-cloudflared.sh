#!/usr/bin/env bash
# install-cloudflared.sh — Install cloudflared on a Fedora/RHEL system.
#
# Must be run as root (sudo).
# Does NOT create a tunnel or login — those require interactive credentials.

set -euo pipefail

CLOUDFLARED_URL="https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-linux-amd64"
INSTALL_PATH="/usr/local/bin/cloudflared"

if [[ $EUID -ne 0 ]]; then
    echo "ERROR: This script must be run as root (sudo)."
    exit 1
fi

if command -v cloudflared &>/dev/null; then
    echo "cloudflared is already installed:"
    cloudflared --version
    exit 0
fi

echo "=== Installing cloudflared ==="
echo "  Source: $CLOUDFLARED_URL"
echo "  Target: $INSTALL_PATH"
echo ""

curl -fsSL "$CLOUDFLARED_URL" -o "$INSTALL_PATH"
chmod 755 "$INSTALL_PATH"

echo ""
echo "Installed:"
cloudflared --version

echo ""
echo "=== Next Steps (requires your Cloudflare account) ==="
echo ""
echo "  1. Login (opens browser):"
echo "     cloudflared tunnel login"
echo ""
echo "  2. Create tunnel:"
echo "     cloudflared tunnel create macksie-megadesk"
echo ""
echo "  3. Copy config and replace UUID:"
echo "     mkdir -p /var/lib/macksie-node/.cloudflared"
echo "     cp infra/node-package/cloudflare/config.yml /var/lib/macksie-node/.cloudflared/config.yml"
echo "     # Edit <TUNNEL_UUID> in config.yml to match step 2 output"
echo ""
echo "  4. Route DNS:"
echo "     cloudflared tunnel route dns macksie-megadesk maxwell.macksie.com"
echo ""
echo "  5. Set ownership:"
echo "     chown -R macksie-node:macksie-node /var/lib/macksie-node/.cloudflared"
echo "     chmod 700 /var/lib/macksie-node/.cloudflared"
echo "     chmod 600 /var/lib/macksie-node/.cloudflared/*.json"
echo ""
echo "  6. Install and start services:"
echo "     sudo cp infra/node-package/cloudflare/cloudflared-macksie.service /etc/systemd/system/"
echo "     sudo cp infra/node-package/macksie-node-public-profile.service /etc/systemd/system/"
echo "     sudo systemctl daemon-reload"
echo "     sudo systemctl enable --now macksie-node-public-profile.service"
echo "     sudo systemctl enable --now cloudflared-macksie.service"
