#!/usr/bin/env bash

main() {
    ROOT="${MACKSIE_ROOT:-$HOME/macksie}"
    SERVER="${MACKSIE_SERVER:-macksie-server}"
    REMOTE="/home/member/docker/macksie-nodes"
    NODE_HOST="${MACKSIE_NODE_HOST:-192.168.1.10}"

    echo "========== DEPLOY PERSISTENT MACKSIE NODES =========="

    if [ ! -f "$ROOT/nodes/compose.yaml" ]; then
        echo "Missing node project at $ROOT/nodes"
        return 1
    fi

    ssh "$SERVER" "mkdir -p '$REMOTE/data/maxwell' '$REMOTE/data/scarlett'" ||
        return 1

    tar \
        -C "$ROOT" \
        --exclude='./core/target' --exclude='./target' \
        --exclude='./nodes/data' \
        -cf - core nodes |
        ssh "$SERVER" "tar -xf - -C '$REMOTE'" ||
        return 1

    ssh "$SERVER" "
        cd '$REMOTE/nodes' || exit 1
        printf 'MACKSIE_NODE_HOST=%s\n' '$NODE_HOST' > .env

        if docker compose version >/dev/null 2>&1; then
            docker compose up -d --build
        else
            docker-compose up -d --build
        fi
    " || return 1

    for port in 7501 7601; do
        ready=0
        for attempt in $(seq 1 90); do
            if ssh "$SERVER" "curl -fsS http://127.0.0.1:$port/api/v1/health >/dev/null"; then
                ready=1
                break
            fi
            sleep 2
        done
        if [ "$ready" -ne 1 ]; then
            echo "Core on port $port did not become ready."
            ssh "$SERVER" "docker logs --tail 100 macksie-core-maxwell 2>&1; docker logs --tail 100 macksie-core-scarlett 2>&1"
            return 1
        fi
    done

    echo
    echo "========== PERSISTENT CORES VERIFIED =========="
    ssh "$SERVER" "
        docker ps \
            --filter name=macksie-core- \
            --format 'table {{.Names}}\t{{.Status}}\t{{.Ports}}'
        echo
        curl -fsS http://127.0.0.1:7501/api/v1/pairing/info
        echo
        curl -fsS http://127.0.0.1:7601/api/v1/pairing/info
        echo
    "
}

main "$@"
