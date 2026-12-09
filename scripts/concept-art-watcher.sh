#!/usr/bin/env bash
# Concept-art watcher — polls /mnt/STORAGE/Macksie/Concepts/ every 5 min,
# logs new files and their dominant palettes to
# /home/maxwell/macksie/art/concept-palette-log.jsonl.
#
# Does NOT auto-edit docs/MACKSIE_SHARED_PALETTE.md. Proposes only.
# The palette document is curated by hand.
#
# Run: nohup bash /home/maxwell/macksie/scripts/concept-art-watcher.sh \
#            >> /tmp/concept-art-watcher.log 2>&1 &

set -euo pipefail

WATCH_DIR="/mnt/STORAGE/Macksie/Concepts"
REPO="/home/maxwell/macksie"
LOG="$REPO/art/concept-palette-log.jsonl"
SEEN_FILE="/tmp/concept-art-watcher-seen.txt"
POLL_SECONDS=300

mkdir -p "$(dirname "$LOG")"
touch "$SEEN_FILE" "$LOG"

extract_palette() {
    local file="$1"
    convert "$file" -resize 200x200 -depth 8 +dither -colors 6 \
        -format "%c" histogram:info: 2>/dev/null \
        | sort -rn | head -6 \
        | awk '{print $2}' \
        | jq -R . | jq -s .
}

while true; do
    # Files present now.
    mapfile -t current < <(ls -1 "$WATCH_DIR" 2>/dev/null | sort)

    # New files = current minus seen.
    for f in "${current[@]}"; do
        if ! grep -qxF "$f" "$SEEN_FILE" 2>/dev/null; then
            echo "$f" >> "$SEEN_FILE"
            full="$WATCH_DIR/$f"
            if [[ -f "$full" ]]; then
                palette=$(extract_palette "$full" 2>/dev/null || echo "[]")
                mtime=$(stat -c %Y "$full" 2>/dev/null || echo 0)
                jq -n \
                    --arg file "$f" \
                    --argjson palette "$palette" \
                    --argjson mtime "$mtime" \
                    --arg detected "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
                    '{file: $file, mtime_unix: $mtime, detected_at: $detected, palette: $palette}' \
                    >> "$LOG"
                echo "[concept-art-watcher] NEW: $f"
            fi
        fi
    done

    sleep "$POLL_SECONDS"
done
