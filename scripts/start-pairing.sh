#!/usr/bin/env bash

BASE_URL="${1:-http://127.0.0.1:7331}"
TOKEN="$(cat "${HOME}/.config/macksie/auth-token" 2>/dev/null)"

curl --fail --silent --show-error \
    --request POST \
    --header "Authorization: Bearer ${TOKEN}" \
    "$BASE_URL/api/v1/pairing/start" |
    python3 -m json.tool
