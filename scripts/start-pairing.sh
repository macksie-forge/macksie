#!/usr/bin/env bash

BASE_URL="${1:-http://127.0.0.1:7331}"

curl --fail --silent --show-error \
    --request POST \
    "$BASE_URL/api/v1/pairing/start" |
    python3 -m json.tool
