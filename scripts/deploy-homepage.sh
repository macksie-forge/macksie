#!/usr/bin/env bash
set -euo pipefail

server="${MACKSIE_SERVER:-macksie-server}"
project_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

cd "$project_dir/frontend"
npm run build

remote_dir="$(ssh "$server" "mktemp -d /tmp/macksie-homepage-deploy.XXXXXX")"
trap 'ssh "$server" "rm -rf -- '"'"$remote_dir"'"'" >/dev/null 2>&1 || true' EXIT

rsync -az --delete "$project_dir/frontend/dist/" "$server:$remote_dir/"
ssh "$server" "
  docker run --rm \
    -v '$remote_dir:/source:ro' \
    -v /storage/macksie-homepage:/target \
    nginx:alpine \
    sh -c 'cp -a /source/. /target/'
  docker exec macksie-homepage nginx -t
  docker exec macksie-homepage nginx -s reload
"
