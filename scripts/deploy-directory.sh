#!/usr/bin/env bash

main() {
    ROOT="${MACKSIE_ROOT:-$HOME/macksie}/directory"
    SERVER="${MACKSIE_SERVER:-macksie-server}"
    REMOTE="/home/maxwell/docker/macksie-directory"

    echo "========== DEPLOY MACKSIE DIRECTORY =========="

    if [ ! -f "$ROOT/compose.yaml" ]; then
        echo "Missing directory project at $ROOT"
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
        --exclude='./target' \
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

    for attempt in $(seq 1 60); do
        if ssh "$SERVER" "
            curl -fsS http://127.0.0.1:7400/api/v1/health |
                grep -q 'macksie-directory'
        "
        then
            READY=1
            break
        fi

        sleep 2
    done

    if [ "$READY" -ne 1 ]; then
        echo "Directory service did not become ready."

        ssh "$SERVER" "
            docker ps -a \
                --filter name=macksie-directory \
                --format 'table {{.Names}}\t{{.Status}}'

            echo
            docker logs --tail 100 macksie-directory 2>&1 || true
        "

        return 1
    fi

    echo
    echo "========== DEPLOYMENT VERIFIED =========="

    ssh "$SERVER" "
        docker ps \
            --filter name=macksie-directory \
            --format 'table {{.Names}}\t{{.Status}}\t{{.Ports}}'

        echo
        echo 'Directory health:'
        curl -fsS http://127.0.0.1:7400/api/v1/health
        echo
    "
}

main "$@"
