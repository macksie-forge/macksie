#!/usr/bin/env bash
set -euo pipefail

server="${MACKSIE_SERVER:-macksie-server}"
remote_dir="/home/maxwell/docker/macksie-git-gateway"
source_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/deploy/git-gateway"

ssh "$server" "install -d -m 0750 '$remote_dir'"
rsync -az --delete "$source_dir/" "$server:$remote_dir/"
ssh "$server" "
  set -eu
  cd '$remote_dir'
  docker compose up -d --force-recreate
  for attempt in \$(seq 1 30); do
    if curl -fsS -H 'Host: route-probe.macksie.com' \
      http://127.0.0.1:8098/healthz >/dev/null; then
      exit 0
    fi
    sleep 1
  done
  docker logs --tail 100 macksie-git-gateway >&2
  exit 1
"
