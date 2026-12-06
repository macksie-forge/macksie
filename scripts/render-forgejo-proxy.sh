#!/usr/bin/env bash
set -euo pipefail

server="${MACKSIE_SERVER:-macksie-server}"

ssh "$server" 'docker exec -i nginx-proxy-manager sh -s' <<'REMOTE'
set -eu

proxy_dir=/data/nginx/proxy_host

cp "$proxy_dir/1.conf" "$proxy_dir/1.conf.before-forgejo"
cp "$proxy_dir/3.conf" "$proxy_dir/4.conf"

sed -i \
  -e 's/maxwell\.macksie\.com/git.macksie.com/g' \
  -e 's/set \$port           8095;/set \$port           8097;/' \
  -e 's/npm-12/npm-13/g' \
  -e 's/proxy-host-3/proxy-host-4/g' \
  "$proxy_dir/4.conf"

if ! grep -q 'location = /git' "$proxy_dir/1.conf"; then
  awk '
    BEGIN { added=0 }
    !added && /^  location \/ \{/ {
      print "  location = /git { return 302 https://git.macksie.com; }"
      print "  location = /git/ { return 302 https://git.macksie.com; }"
      print ""
      added=1
    }
    { print }
  ' "$proxy_dir/1.conf" >"$proxy_dir/1.conf.new"
  mv "$proxy_dir/1.conf.new" "$proxy_dir/1.conf"
fi

nginx -t
nginx -s reload
REMOTE
