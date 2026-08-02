#!/usr/bin/env bash

# Deploys web/macksie-home/site/ to the macksie.com landing page.
# Unlike maxwell-profile, this is a plain static bind-mount (no docker
# build/compose) served by the existing macksie-homepage container.

main() {
    ROOT="${MACKSIE_ROOT:-$HOME/macksie}/web/macksie-home/site"
    SERVER="${MACKSIE_SERVER:-macksie-server}"
    REMOTE="/storage/macksie-homepage"

    echo "========== DEPLOY MACKSIE.COM =========="

    if [ ! -f "$ROOT/index.html" ]; then
        echo "Missing site at $ROOT"
        return 1
    fi

    ssh "$SERVER" "
        mkdir -p '$REMOTE'
        find '$REMOTE' -mindepth 1 -maxdepth 1 -exec rm -rf {} +
    " || return 1

    tar -C "$ROOT" -cf - . |
        ssh "$SERVER" "tar -xf - -C '$REMOTE'" ||
        return 1

    ssh "$SERVER" "
        rm -f /storage/macksie-homepage-nginx.conf
        tee /storage/macksie-homepage-nginx.conf > /dev/null <<'NGINX'
server {
    listen 80;
    server_name _;

    root /usr/share/nginx/html;
    index index.html;

    charset utf-8;

    # All add_header directives live inside `location /` (never at server
    # level): nginx only inherits a parent add_header when a child block
    # defines none of its own, so the location-level Cache-Control was
    # silently dropping the CSP on every response. Keeping them together
    # here guarantees they are actually sent.
    location / {
        add_header X-Content-Type-Options \"nosniff\" always;
        add_header Referrer-Policy \"same-origin\" always;
        add_header X-Frame-Options \"DENY\" always;
        add_header Cache-Control \"no-cache\" always;
        # Self-hosted styles/scripts, but the webfont stylesheet is loaded
        # from Google Fonts (CSS allowed) and the font files from its CDN.
        add_header Content-Security-Policy
            \"default-src 'self'; img-src 'self' data:; style-src 'self' https://fonts.googleapis.com; font-src 'self' https://fonts.gstatic.com; script-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'\"
            always;
        try_files \$uri \$uri/ =404;
    }
}
NGINX
        docker restart macksie-homepage
    " || return 1

    echo
    echo "========== VERIFY =========="
    sleep 2

    ssh "$SERVER" "curl -fsS -o /dev/null -w 'HTTP %{http_code}\n' http://127.0.0.1:8090/"
}

main "$@"
