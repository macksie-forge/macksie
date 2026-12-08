#!/usr/bin/env bash
# =============================================================================
# MacksieOS bootloader fallback — install GRUB's removable-media file.
#
# Run by Calamares (shellprocess, inside the target chroot) AFTER its
# bootloader module has done the normal install. Some firmware (certain
# HP machines especially) loses or ignores the NVRAM boot entry; the
# fallback file EFI/BOOT/BOOTX64.EFI is found by scanning the disk, so
# the machine boots either way. Mandatory, learned the hard way.
#
# Calamares' bootloader module also has installEFIFallback (enabled in
# calamares/modules/bootloader.conf) — this script is the belt to that
# braces, and it does not depend on that option existing.
#
# Fail-soft: exit 0 even on failure, so a fallback hiccup never fails an
# otherwise-good install. Errors are printed for the install log.
# =============================================================================
set -uo pipefail

log() { printf 'macksieos-bootloader-fallback: %s\n' "$*"; }

# --- Find the EFI system partition's mount point ------------------------------
esp=""
# 1) The target's fstab (written by Calamares before this runs) names it.
esp="$(awk '$3 ~ /^vfat$/ { print $2; exit }' /etc/fstab 2>/dev/null | sed 's/\\040/ /g' || true)"
# 2) Usual mount points, if actually a mounted vfat filesystem.
if [ -z "${esp:-}" ]; then
  for cand in /boot/efi /efi /boot; do
    if [ "$(findmnt -n -o FSTYPE "$cand" 2>/dev/null || true)" = "vfat" ]; then
      esp="$cand"
      break
    fi
  done
fi
# 3) Any mounted vfat filesystem.
if [ -z "${esp:-}" ]; then
  esp="$(findmnt -n -o TARGET -t vfat 2>/dev/null | head -n1 || true)"
fi

if [ -z "${esp:-}" ]; then
  log "no EFI system partition found — skipping (normal GRUB entry still installed)"
  exit 0
fi
log "EFI system partition mounted at ${esp}"

# The fallback file itself. --no-nvram: do not touch the entry list here.
grub-install --target=x86_64-efi --efi-directory="$esp" \
  --removable --no-nvram 2>&1 || log "WARNING: fallback grub-install failed"

# Refresh the normal entry and the config too (idempotent).
grub-install --target=x86_64-efi --efi-directory="$esp" \
  --bootloader-id=MacksieOS 2>&1 || log "WARNING: normal grub-install failed"
grub-mkconfig -o /boot/grub/grub.cfg 2>&1 || log "WARNING: grub-mkconfig failed"

exit 0
