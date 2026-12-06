#!/usr/bin/env bash
# Daily, zero-cost AI model/tool research pass. Rescans installed tools and
# models, then asks Dame's own local whisper-mode model (kept warm by
# dame-keepwarm.timer) to review them and suggest what's worth trying next.
# No cloud CLI is used, so this never spends Maxwell's Claude/Codex/Groq/
# Gemini usage — see dame-discover.timer for the schedule. Findings land in
# `dame discover log`; nothing is ever auto-applied (see dame/main.py
# discover_command's "apply" branch — that always requires an explicit
# confirmation Maxwell types himself).

set -euo pipefail

REPO="${MACKSIE_ROOT:-$HOME/macksie}"
cd "$REPO"

python3 -m dame.main discover scan >/dev/null 2>&1 || true
python3 -m dame.main discover research --local >/dev/null 2>&1 || exit 0
