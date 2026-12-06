#!/usr/bin/env bash
# Pings Ollama to keep Dame's default whisper-mode model (qwen2.5:1.5b) resident
# in memory, so ordinary conversation rarely pays the ~19s cold-load cost.
# Intentionally does NOT warm the heavier local/deep models (qwen3.5:4b/9b) —
# those are only used for explicit "think harder" requests where a slower
# first response is an acceptable tradeoff for not keeping ~4-7GB loaded
# around the clock. Run on a timer (see dame-keepwarm.timer); safe to run
# manually or skip entirely if Ollama isn't up.

set -euo pipefail

MODEL="${DAME_OLLAMA_MODEL:-qwen2.5:1.5b}"
URL="${DAME_OLLAMA_URL:-http://127.0.0.1:11434/api/generate}"

curl -fsS -m 10 -X POST "$URL" \
  -H "Content-Type: application/json" \
  -d "{\"model\":\"${MODEL}\",\"prompt\":\"\",\"keep_alive\":\"30m\"}" \
  >/dev/null 2>&1 || exit 0
