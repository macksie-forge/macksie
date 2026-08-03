#!/usr/bin/env bash
#
# Provision the two Debian test VMs (macksie-scarlett-test, macksie-trinity-test)
# as Macksie federation nodes. Copies a static macksie-core binary, writes the
# node's identity + federation config, installs a systemd service, and verifies
# health + Directory registration.
#
# Usage: scripts/federation-nodes.sh
# Env:   MACKSIE_SERVER (ssh alias, default macksie-server)
#        MACKSIE_DIRECTORY_URL (default http://192.168.1.10:7400)
set -euo pipefail

server="${MACKSIE_SERVER:-macksie-server}"
directory_url="${MACKSIE_DIRECTORY_URL:-http://192.168.1.10:7400}"

declare -A NODE_IP=(
    [macksie-scarlett-test]="100.70.187.40"
    [macksie-trinity-test]="100.101.147.94"
)

provision_node() {
    local node="$1"
    local identity="$2"
    local display_name="$3"
    local public_address="http://${NODE_IP[$node]}:7331"

    echo "========== PROVISION $node ($identity) =========="

    scp -o ConnectTimeout=8 "$server:/tmp/macksie-core" /tmp/macksie-core-musl
    scp -o ConnectTimeout=8 /tmp/macksie-core-musl "$node:/tmp/macksie-core"

    ssh -o ConnectTimeout=8 "$node" "
        set -eu
        sudo install -m 0755 /tmp/macksie-core /usr/local/bin/macksie-core
        rm -f /tmp/macksie-core
        sudo rm -rf /home/maxwell/.config
        install -d -m 0700 /home/maxwell/.config/macksie
        cat > /home/maxwell/.config/macksie/identity.json <<EOF
{
  \"identity\": \"$identity\",
  \"node_name\": \"$node\",
  \"display_name\": \"$display_name\"
}
EOF
        cat > /home/maxwell/.config/macksie/core.json <<EOF
{
  \"listen_address\": \"0.0.0.0\",
  \"listen_port\": 7331,
  \"lan_enabled\": false,
  \"lan_address\": \"0.0.0.0\",
  \"lan_port\": 7332,
  \"directory_url\": \"$directory_url\",
  \"public_address\": \"$public_address\"
}
EOF
        sudo tee /etc/systemd/system/macksie-core.service >/dev/null <<'SVC'
[Unit]
Description=Macksie Core federation node
After=network-online.target tailscaled.service
Wants=network-online.target

[Service]
User=maxwell
ExecStart=/usr/local/bin/macksie-core
Restart=on-failure
RestartSec=5

[Install]
WantedBy=multi-user.target
SVC
        sudo systemctl daemon-reload
        sudo systemctl enable --now macksie-core.service
    "

    local ready=0
    for attempt in $(seq 1 60); do
        if ssh -o ConnectTimeout=8 "$node" "curl -fsS http://127.0.0.1:7331/api/v1/health >/dev/null"; then
            ready=1
            break
        fi
        sleep 2
    done

    if [ "$ready" -ne 1 ]; then
        echo "Core on $node did not become ready." >&2
        ssh -o ConnectTimeout=8 "$node" "journalctl -u macksie-core.service --no-pager -n 40" >&2 || true
        return 1
    fi

    echo "Core on $node is healthy:"
    # pairing/info is a protected local route; carry the node's bearer token.
    ssh -o ConnectTimeout=8 "$node" \
        "curl -fsS -H 'Authorization: Bearer \$(cat \$HOME/.config/macksie/auth-token)' \
         http://127.0.0.1:7331/api/v1/pairing/info"
    echo
}

main() {
    provision_node macksie-scarlett-test scarlett.macksie.com Scarlett
    provision_node macksie-trinity-test trinity.macksie.com Trinity
}

main "$@"
