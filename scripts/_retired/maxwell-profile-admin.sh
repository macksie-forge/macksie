#!/usr/bin/env bash

PORT=8096
SERVER="${MACKSIE_SERVER:-macksie-server}"
URL="http://127.0.0.1:${PORT}/admin"

if ! ss -ltn 2>/dev/null |
    awk '{print $4}' |
    grep -qE "[:.]${PORT}$"
then
    ssh \
        -fN \
        -o ExitOnForwardFailure=yes \
        -o ServerAliveInterval=30 \
        -o ServerAliveCountMax=3 \
        -L "${PORT}:127.0.0.1:${PORT}" \
        "$SERVER" || exit 1
fi

xdg-open "$URL" >/dev/null 2>&1 &
echo "Private profile editor: $URL"
