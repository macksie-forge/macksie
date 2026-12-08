#!/usr/bin/env bash
# =============================================================================
# MacksieOS: install Fred TV (Flatpak dev.fredol.open-tv) for this user.
# Run by the macksieos-fredtv.service user unit at login. Fail-soft: on
# any failure it exits quietly and tries again next login; on success it
# leaves a stamp file and never runs again.
# =============================================================================
set -uo pipefail

STAMP_DIR="${HOME}/.local/share/macksieos"
STAMP="${STAMP_DIR}/fredtv-done"
[ -f "$STAMP" ] && exit 0

if flatpak --user info dev.fredol.open-tv >/dev/null 2>&1; then
  install -d "$STAMP_DIR"
  touch "$STAMP"
  exit 0
fi

flatpak --user remote-add --if-not-exists flathub \
  https://dl.flathub.org/repo/flathub.flatpakrepo >/dev/null 2>&1 || exit 0

if flatpak --user install -y --noninteractive flathub dev.fredol.open-tv >/dev/null 2>&1; then
  install -d "$STAMP_DIR"
  touch "$STAMP"
fi
exit 0
