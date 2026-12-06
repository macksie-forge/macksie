#!/usr/bin/env bash
set -euo pipefail

server="${MACKSIE_SERVER:-macksie-server}"
project_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

cd "$project_dir/frontend"
npm run build

remote_dir="$(ssh "$server" "mktemp -d /tmp/macksie-homepage-deploy.XXXXXX")"
trap 'ssh "$server" "rm -rf -- '"'"$remote_dir"'"'" >/dev/null 2>&1 || true' EXIT

rsync -az --delete "$project_dir/frontend/dist/" "$server:$remote_dir/site/"
rsync -az "$project_dir/deploy/homepage/nginx.conf" "$server:$remote_dir/nginx.conf"
ssh "$server" "
  docker run --rm \
    -v '$remote_dir/site:/source:ro' \
    -v /storage/macksie-homepage:/target \
    nginx:alpine \
    sh -c 'cp -a /source/. /target/'
  docker run --rm \
    -v '$remote_dir/nginx.conf:/source/nginx.conf:ro' \
    -v /storage:/target \
    nginx:alpine \
    sh -c 'cp /source/nginx.conf /target/macksie-homepage-nginx.conf'
  docker run --rm \
    -v '$remote_dir/nginx.conf:/etc/nginx/conf.d/default.conf:ro' \
    nginx:alpine \
    nginx -t
  docker restart macksie-homepage
  docker exec macksie-homepage nginx -t
"
