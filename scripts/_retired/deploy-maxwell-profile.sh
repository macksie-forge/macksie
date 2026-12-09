#!/usr/bin/env bash

main() {
    ROOT="${MACKSIE_ROOT:-$HOME/macksie}/web/maxwell-profile"
    SERVER="${MACKSIE_SERVER:-macksie-server}"
    REMOTE="/home/maxwell/docker/maxwell-profile"

    echo "========== DEPLOY MAXWELL PROFILE =========="

    if [ ! -f "$ROOT/compose.yaml" ]; then
        echo "Missing profile project at $ROOT"
        return 1
    fi

    ssh "$SERVER" "
        mkdir -p '$REMOTE/data'

        find '$REMOTE' \
            -mindepth 1 \
            -maxdepth 1 \
            ! -name data \
            -exec rm -rf {} +
    " || return 1

    tar \
        -C "$ROOT" \
        --exclude='./data' \
        -cf - . |
        ssh "$SERVER" "tar -xf - -C '$REMOTE'" ||
        return 1

    ssh "$SERVER" "
        cd '$REMOTE' || exit 1

        if docker compose version >/dev/null 2>&1; then
            docker compose up -d --build
        else
            docker-compose up -d --build
        fi
    " || return 1

    READY=0

    for attempt in $(seq 1 40); do
        if ssh "$SERVER" "
            curl -fsS http://127.0.0.1:8095/api/status |
                grep -q 'macksie-profile-api'
        "
        then
            READY=1
            break
        fi

        sleep 1
    done

    if [ "$READY" -ne 1 ]; then
        echo "Profile service did not become ready."

        ssh "$SERVER" "
            docker ps -a \
                --filter name=maxwell-profile \
                --format 'table {{.Names}}\t{{.Status}}'

            echo
            docker logs --tail 100 maxwell-profile-api 2>&1 || true

            echo
            docker logs --tail 100 maxwell-profile 2>&1 || true
        "

        return 1
    fi

    echo
    echo "========== DEPLOYMENT VERIFIED =========="

    ssh "$SERVER" "
        docker ps \
            --filter name=maxwell-profile \
            --format 'table {{.Names}}\t{{.Status}}\t{{.Ports}}'

        echo
        echo 'API status:'
        curl -fsS http://127.0.0.1:8095/api/status

        echo
        echo
        echo 'Profile identity:'
        curl -fsS http://127.0.0.1:8095/api/profile |
            python3 -c '
import json
import sys

profile = json.load(sys.stdin)
print(profile[\"name\"])
print(profile[\"handle\"])
print(profile[\"status\"])
'
    "
}

main "$@"
