#!/usr/bin/env bash
set -euo pipefail

server="${MACKSIE_SERVER:-macksie-server}"
remote_dir="/home/maxwell/docker/macksie-forgejo"
source_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/deploy/forgejo"

ssh "$server" "
  set -eu
  install -d -m 0750 '$remote_dir' '$remote_dir/data'
  install -d -m 0700 '$remote_dir/secrets'
  if [ ! -s '$remote_dir/secrets/secret_key' ]; then
    umask 077
    openssl rand -hex 32 >'$remote_dir/secrets/secret_key'
  fi
  if [ ! -s '$remote_dir/secrets/internal_token' ]; then
    umask 077
    openssl rand -hex 64 >'$remote_dir/secrets/internal_token'
  fi
"
rsync -az --delete \
  --exclude data \
  --exclude secrets \
  "$source_dir/" "$server:$remote_dir/"
ssh "$server" "
  install -d -m 0750 \
    '$remote_dir/data/gitea/conf' \
    '$remote_dir/data/gitea/public/assets/css' \
    '$remote_dir/data/gitea/templates/custom'
  if [ ! -s '$remote_dir/data/gitea/conf/app.ini' ]; then
    install -m 0600 \
      '$remote_dir/app.ini' \
      '$remote_dir/data/gitea/conf/app.ini'
  fi
  install -m 0644 \
    '$remote_dir/custom/public/assets/css/macksie.css' \
    '$remote_dir/data/gitea/public/assets/css/macksie.css'
  install -m 0644 \
    '$remote_dir/custom/templates/custom/header.tmpl' \
    '$remote_dir/data/gitea/templates/custom/header.tmpl'
  rm -f '$remote_dir/data/gitea/public/assets/css/index.css'
  chmod 0600 \
    '$remote_dir/secrets/secret_key' \
    '$remote_dir/secrets/internal_token'
  cd '$remote_dir'
  docker compose up -d --force-recreate
"

for attempt in $(seq 1 30); do
  if ssh "$server" "curl -fsS http://127.0.0.1:8097/api/healthz >/dev/null"; then
    break
  fi
  if [[ "$attempt" -eq 30 ]]; then
    echo "Forgejo did not become healthy in time." >&2
    exit 1
  fi
  sleep 2
done

ssh "$server" '
  set -eu
  secret_dir="$HOME/.macksie-secrets"
  password_file="$secret_dir/forgejo-maxwell-initial-password"
  install -d -m 0700 "$secret_dir"
  forgejo="docker exec -u git macksie-forgejo forgejo --config /data/gitea/conf/app.ini"
  if ! $forgejo admin user list --admin 2>/dev/null |
      awk "NR > 1 {print \$2}" | grep -qx maxwell; then
    umask 077
    openssl rand -base64 36 >"$password_file"
    $forgejo admin user create \
      --username maxwell \
      --email maxwell@macksie.com \
      --password "$(cat "$password_file")" \
      --admin \
      --must-change-password
    chmod 0600 "$password_file"
  fi
'

echo "Forgejo is healthy on the server at port 8097."
echo "Public access still requires DNS and the HTTPS reverse-proxy route."
