#!/usr/bin/env bash
# fix-state-perms.sh — Fix state directory permissions after upgrade.
# Run as: sudo bash scripts/fix-state-perms.sh
set -euo pipefail

if [[ $EUID -ne 0 ]]; then
    echo "ERROR: Run as root (sudo bash $0)"
    exit 1
fi

echo "Current permissions:"
ls -ld /var/lib/macksie-node
stat -c "%a" /var/lib/macksie-node

echo ""
echo "Setting /var/lib/macksie-node to mode 700..."
chmod 700 /var/lib/macksie-node

echo ""
echo "Updated permissions:"
ls -ld /var/lib/macksie-node
stat -c "%a" /var/lib/macksie-node

echo ""
echo "Re-running verification..."
bash /home/maxwell/macksie/infra/node-package/verify-package.sh
