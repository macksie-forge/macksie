#!/bin/bash
# Build the MacksieOS USB image as root (archiso needs real mounts).
# Run:  ssh -t scarlett@minidesk.local sudo bash /mnt/sdb/build/macksieos-iso/build-as-root.sh
set -euo pipefail
[ "$(id -u)" = 0 ] || { echo "Run this with sudo."; exit 1; }
cd /mnt/sdb/build/macksieos-iso
export MACKSIEOS_WORK_DIR=/mnt/sdb/build/macksieos-iso/work-root-20261219
export MACKSIE_APP_BIN=/mnt/sdb/build/desk-target/release/macksie
export MACKSIE_CORE_BIN=/mnt/sdb/build/hands-cargo-target/release/macksie-core
LOG=/mnt/sdb/build/macksieos-build-root.log
echo "Building in the background; log: $LOG"
setsid nohup nice bash ./build-macksieos-iso.sh > "$LOG" 2>&1 < /dev/null &
sleep 2
# Hand the results back to scarlett so later builds need no root to clean up.
( while kill -0 $! 2>/dev/null; do sleep 20; done; chown -R scarlett:scarlett out "$MACKSIEOS_WORK_DIR" work 2>/dev/null || true ) > /dev/null 2>&1 &
disown -a
echo "Started. You can close this window."
