#!/usr/bin/env bash
# =============================================================================
# Build the MacksieOS installer ISO.
#
# Runs on a Fedora host. The actual ISO build happens inside a
# privileged Podman container running the official Arch Linux image, so
# the host only needs Podman:
#
#     sudo dnf install -y podman
#
# Method (no fork of the upstream profile): copy the stock archiso
# "releng" profile out of the container image, apply this repo on top —
# packages.x86_64 replaces the profile's list, overlay/ merges into its
# airootfs, calamares/ lands in airootfs/etc/calamares — then run
# mkarchiso in the container. Output: out/macksieos-<date>-x86_64.iso
# and its .sha256.
#
# Idempotent: work/ is rebuilt from scratch every run (the pulled
# container image stays cached). Fail-loud: set -euo pipefail and every
# stage checks its result.
# =============================================================================
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WORK_DIR="${MACKSIEOS_WORK_DIR:-${REPO_DIR}/work}"
PROFILE_DIR="${WORK_DIR}/profile"
OUT_DIR="${REPO_DIR}/out"
IMAGE="docker.io/library/archlinux:latest"
DATE_TAG="$(date +%Y%m%d)"
ISO_NAME="macksieos-${DATE_TAG}-x86_64.iso"

die() { printf '\nERROR: %s\n' "$*" >&2; exit 1; }
log() { printf '\n==> %s\n' "$*"; }

# --- 0. Host requirements ------------------------------------------------------
log "0. Checking the build host"
if ! command -v podman >/dev/null 2>&1; then
  cat >&2 <<'EOF'

Podman is not installed on this host. Install it with the one sudo
command this build needs, then re-run this script:

    sudo dnf install -y podman

EOF
  exit 1
fi
[ -f "${REPO_DIR}/packages.x86_64" ] || die "packages.x86_64 missing next to this script"
[ -d "${REPO_DIR}/overlay" ]        || die "overlay/ missing next to this script"
[ -d "${REPO_DIR}/calamares" ]      || die "calamares/ missing next to this script"

# --- 1. Pull the Arch build image ------------------------------------------------
log "1. Pulling ${IMAGE}"
podman pull "$IMAGE"

# --- 2. Extract the stock releng profile ------------------------------------------
log "2. Assembling the profile in ${PROFILE_DIR}"
rm -rf "$WORK_DIR"
mkdir -p "$PROFILE_DIR" "$OUT_DIR"
podman run --rm -v "${WORK_DIR}:/work:Z" "$IMAGE" bash -euo pipefail -c '
  pacman -Sy --noconfirm archiso >/dev/null
  cp -a /usr/share/archiso/configs/releng/. /work/profile/
'
[ -f "${PROFILE_DIR}/profiledef.sh" ] || die "releng extraction failed: no profiledef.sh"
[ -d "${PROFILE_DIR}/airootfs" ]      || die "releng extraction failed: no airootfs/"

# --- 3. Apply the MacksieOS overlay -------------------------------------------------
log "3. Applying packages, overlay, and Calamares config"
cp "${REPO_DIR}/packages.x86_64" "${PROFILE_DIR}/packages.x86_64"
cp -a "${REPO_DIR}/overlay/." "${PROFILE_DIR}/airootfs/"
mkdir -p "${PROFILE_DIR}/airootfs/etc/calamares"
cp -a "${REPO_DIR}/calamares/." "${PROFILE_DIR}/airootfs/etc/calamares/"

# The Macksie app and Core: the freshest builds, when given (UI v2).
# MACKSIE_APP_BIN / MACKSIE_CORE_BIN point at the release binaries; the
# overlay's own copies are used otherwise. Never committed to git.
BIN_DIR="${PROFILE_DIR}/airootfs/home/maxwell/.local/bin"
mkdir -p "$BIN_DIR"
for pair in "MACKSIE_APP_BIN:macksie" "MACKSIE_CORE_BIN:macksie-core"; do
  var="${pair%%:*}"; name="${pair##*:}"; src="${!var:-}"
  if [ -n "$src" ]; then
    [ -x "$src" ] || die "$var=$src is not an executable file"
    install -m 0755 "$src" "${BIN_DIR}/${name}"
  fi
  [ -x "${BIN_DIR}/${name}" ] || die "No ${name} binary: set ${var} to the release build"
done

# Scripts must be executable in the image regardless of checkout state.
chmod +x "${PROFILE_DIR}/airootfs/usr/local/bin/"*.sh

# Render the desktop wallpaper PNG from its SVG source (pcmanfm-qt's
# settings name /usr/share/macksieos/wallpaper.png; SVG through its
# raster pipeline is unreliable, per the 2026-12-08 research pass).
# Warn-only: if rendering fails, the desktop falls back to the true-black
# background colour (#050308) the same settings file carries.
log "3b. Rendering the wallpaper PNG"
if podman run --rm -v "${PROFILE_DIR}:/profile:Z" "$IMAGE" bash -euo pipefail -c '
  pacman -Sy --noconfirm librsvg >/dev/null
  rsvg-convert -o /profile/airootfs/usr/share/macksieos/wallpaper.png \
    /profile/airootfs/usr/share/macksieos/wallpaper.svg
'; then
  ls -lh "${PROFILE_DIR}/airootfs/usr/share/macksieos/wallpaper.png"
else
  printf '\nWARNING: wallpaper rendering failed — desktop will use the plain black background.\n' >&2
fi

# Prune known live-only leftovers of the stock releng profile that would
# fight this design (its own tty1 autologin is for a different live user
# and a different login path — MacksieOS autologins via LightDM).
# VERIFY-AT-BUILD: these paths are from the current releng profile;
# confirm against the extracted copy in work/profile before trusting
# this list, and extend it if the profile grows new live-only units.
rm -f "${PROFILE_DIR}/airootfs/etc/systemd/system/getty@tty1.service.d/autologin.conf"

# Rename the ISO in profiledef.sh (documented profiledef variables).
# VERIFY-AT-BUILD: sed patterns assume the stock releng spellings
# iso_name="archlinux", iso_label="ARCH_...", iso_application="...".
sed -i \
  -e 's/^iso_name=.*/iso_name="macksieos"/' \
  -e 's/^iso_label=.*/iso_label="MACKSIEOS"/' \
  -e 's/^iso_application=.*/iso_application="MacksieOS installer"/' \
  -e 's/^iso_publisher=.*/iso_publisher="Macksie"/' \
  "${PROFILE_DIR}/profiledef.sh"
grep -q 'iso_name="macksieos"' "${PROFILE_DIR}/profiledef.sh" \
  || die "profiledef.sh patch did not take — check the VERIFY note above"

# MacksieOS is UEFI-only by design (the package list carries no syslinux),
# so drop the stock profile's BIOS bootmode — mkarchiso validates every
# declared bootmode's packages and aborts when syslinux is absent.
# The stock array spans TWO lines:
#   bootmodes=('bios.syslinux'
#              'uefi.systemd-boot')
# so rewrite line 1 and delete the orphaned continuation line, then
# syntax-check the whole file (a grep alone passed a broken patch once).
sed -i \
  -e "s/^bootmodes=('bios.syslinux'$/bootmodes=('uefi.systemd-boot')/" \
  -e "/^[[:space:]]*'uefi.systemd-boot')$/d" \
  "${PROFILE_DIR}/profiledef.sh"
grep -q "bootmodes=('uefi.systemd-boot')" "${PROFILE_DIR}/profiledef.sh" \
  || die "bootmodes patch did not take — check the stock profiledef spelling"
bash -n "${PROFILE_DIR}/profiledef.sh" \
  || die "profiledef.sh is not valid bash after patching"

# --- 4. Build ---------------------------------------------------------------------------------
log "4. Running mkarchiso (privileged container — this takes a while)"
podman run --privileged --rm \
  -v "${PROFILE_DIR}:/profile:ro,Z" \
  -v "${OUT_DIR}:/out:Z" \
  "$IMAGE" bash -euo pipefail -c '
    pacman -Syu --noconfirm archiso >/dev/null
    mkarchiso -v -w /tmp/mkarchiso-work -o /out /profile
  '

# --- 5. Collect the result -----------------------------------------------------------------------
log "5. Collecting the ISO"
built_iso="$(ls -1 "${OUT_DIR}"/*.iso 2>/dev/null | head -n1 || true)"
[ -n "$built_iso" ] || die "mkarchiso finished but no .iso appeared in ${OUT_DIR}"
final_iso="${OUT_DIR}/${ISO_NAME}"
if [ "$built_iso" != "$final_iso" ]; then
  mv -f "$built_iso" "$final_iso"
fi
( cd "$OUT_DIR" && sha256sum "$(basename "$final_iso")" > "$(basename "$final_iso").sha256" )

log "DONE"
ls -lh "$final_iso" "${final_iso}.sha256"
cat <<EOF

  ISO:     ${final_iso}
  SHA-256: ${final_iso}.sha256

  Next: smoke-test it with ./test-macksieos-iso.sh before writing a USB.
EOF
