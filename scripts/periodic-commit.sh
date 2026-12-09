#!/usr/bin/env bash
# Periodic commit-and-push. Every 30 minutes, if there are uncommitted
# changes or unpushed commits, commit with an auto-generated message and
# push to origin. Skips if the working tree is clean and up to date.
#
# Run: nohup bash /home/maxwell/macksie/scripts/periodic-commit.sh \
#            >> /tmp/periodic-commit.log 2>&1 &

set -euo pipefail

REPO="/home/maxwell/macksie"
INTERVAL_SECONDS=1800

cd "$REPO"

while true; do
    sleep "$INTERVAL_SECONDS"

    # Anything uncommitted?
    if [[ -n "$(git status --porcelain 2>/dev/null)" ]]; then
        # Stage only docs/, scripts/, art/, web/, macksie-games/ — never
        # touch core/src/, linux-app/, android/, core-ffi/. Those are
        # lanes owned by other agents and by Maxwell.
        git add docs/ scripts/ art/ web/ macksie-games/ 2>/dev/null || true

        if [[ -n "$(git diff --cached --name-only 2>/dev/null)" ]]; then
            # Summarize what is being committed.
            summary=$(git diff --cached --stat 2>/dev/null | tail -1)
            files=$(git diff --cached --name-only 2>/dev/null | wc -l)
            msg="auto(periodic): ${files} files — ${summary}"
            git commit -m "$msg" 2>&1 | tail -5
            echo "[periodic-commit] committed: $msg"
        fi
    fi

    # Anything unpushed?
    if [[ -n "$(git log origin/main..HEAD --oneline 2>/dev/null)" ]]; then
        count=$(git log origin/main..HEAD --oneline 2>/dev/null | wc -l)
        if git push origin main 2>&1 | tail -5; then
            echo "[periodic-commit] pushed ${count} commits"
        else
            echo "[periodic-commit] push failed"
        fi
    fi
done
