#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

if rg -n -i '\bdame\b' \
  "$repo_root/core" \
  "$repo_root/core-ffi" \
  "$repo_root/directory" \
  "$repo_root/android" \
  "$repo_root/linux-app" \
  "$repo_root/os" \
  --glob '!target/**' \
  --glob '!build/**'; then
  echo "Dame boundary violation: Core/protocol runtime surfaces must not reference Dame." >&2
  exit 1
fi

if rg -n -i 'dame\.(job|service|identity)|Dame remains.*coordinator|Dame owns security' \
  "$repo_root/docs/KIN_ARCHITECTURE.md" \
  "$repo_root/docs/MACKSIE_PROTOCOL_V1.md" \
  "$repo_root/docs/KIN_APP_V1.md" \
  "$repo_root/docs/KIN_CONTINUITY_LEDGER_V1.md"; then
  echo "Dame boundary violation: protocol specifications grant Dame a named role." >&2
  exit 1
fi

echo "Dame boundary clean: no Core/runtime coupling or named Kin authority."
