#!/bin/sh
set -eu

: "${MACKSIE_IDENTITY:?MACKSIE_IDENTITY is required}"
: "${MACKSIE_DISPLAY_NAME:?MACKSIE_DISPLAY_NAME is required}"
: "${MACKSIE_PUBLIC_ADDRESS:?MACKSIE_PUBLIC_ADDRESS is required}"
: "${MACKSIE_DIRECTORY_URL:?MACKSIE_DIRECTORY_URL is required}"

config_directory="$HOME/.config/macksie"
mkdir -p "$config_directory"

if [ ! -f "$config_directory/identity.json" ]; then
    cat > "$config_directory/identity.json" <<EOF
{
  "identity": "$MACKSIE_IDENTITY",
  "node_name": "${MACKSIE_NODE_NAME:-home-node}",
  "display_name": "$MACKSIE_DISPLAY_NAME"
}
EOF
fi

cat > "$config_directory/core.json" <<EOF
{
  "listen_address": "0.0.0.0",
  "listen_port": 7331,
  "lan_enabled": false,
  "lan_address": "0.0.0.0",
  "lan_port": 7332,
  "directory_url": "$MACKSIE_DIRECTORY_URL",
  "public_address": "$MACKSIE_PUBLIC_ADDRESS"
}
EOF

exec /usr/local/bin/macksie-core
