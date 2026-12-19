#!/usr/bin/env bash
# =============================================================================
# MacksieOS drive tweak — "tweak it for either" (SSD or mechanical).
#
# Run in two places:
#   1. by Calamares (shellprocess, inside the target chroot) right after
#      the system is copied to disk;
#   2. by macksieos-firstboot.service on the installed system's first boot
#      (where systemctl can also *start* units, which a chroot cannot).
#
# What it does, based on whether the root disk is rotational (lsblk ROTA):
#   SSD / NVMe (ROTA=0) -> enable fstrim.timer (weekly TRIM)
#   mechanical  (ROTA=1) -> disable fstrim.timer (TRIM is meaningless)
#   either                -> make sure the zram swap config exists
# Fail-soft throughout: a tweak must never fail an install or a boot.
# =============================================================================
set -uo pipefail

log() { printf 'macksieos-drive-tweak: %s\n' "$*"; }

# --- Find the root disk -------------------------------------------------------
root_disk=""
root_src="$(findmnt -n -o SOURCE / 2>/dev/null | head -n1 || true)"
if [ -n "${root_src:-}" ] && [ -b "$root_src" ]; then
  root_disk="$(lsblk -n -o PKNAME "$root_src" 2>/dev/null | head -n1 || true)"
fi
if [ -z "${root_disk:-}" ]; then
  # Chroot fallback: findmnt cannot see the target's mounts there, so read
  # the root UUID out of the target's fstab and resolve it with blkid.
  root_uuid="$(awk '$2 == "/" && $1 ~ /^UUID=/ { sub(/^UUID=/, "", $1); print $1; exit }' /etc/fstab 2>/dev/null || true)"
  if [ -n "${root_uuid:-}" ]; then
    root_dev="$(blkid -U "$root_uuid" 2>/dev/null || true)"
    if [ -n "${root_dev:-}" ] && [ -b "$root_dev" ]; then
      root_disk="$(lsblk -n -o PKNAME "$root_dev" 2>/dev/null | head -n1 || true)"
      [ -z "${root_disk:-}" ] && root_disk="$(basename "$root_dev" | sed -E 's/p?[0-9]+$//')"
    fi
  fi
fi

rota=""
if [ -n "${root_disk:-}" ] && [ -b "/dev/${root_disk}" ]; then
  rota="$(lsblk -dn -o ROTA "/dev/${root_disk}" 2>/dev/null | head -n1 || true)"
fi

case "${rota:-}" in
  0)
    log "root disk ${root_disk} is solid-state — enabling fstrim.timer"
    systemctl enable fstrim.timer >/dev/null 2>&1 || true
    # --now only makes sense on a running system, not in a chroot.
    if [ -d /run/systemd/system ]; then
      systemctl start fstrim.timer >/dev/null 2>&1 || true
    fi
    ;;
  1)
    log "root disk ${root_disk} is mechanical — no TRIM"
    systemctl disable fstrim.timer >/dev/null 2>&1 || true
    if [ -d /run/systemd/system ]; then
      systemctl stop fstrim.timer >/dev/null 2>&1 || true
    fi
    ;;
  *)
    log "could not determine root-disk type — leaving fstrim as-is"
    ;;
esac

# --- ZRAM swap: present on both kinds of disk ---------------------------------
if [ ! -f /etc/systemd/zram-generator.conf ]; then
  install -d /etc/systemd
  cat > /etc/systemd/zram-generator.conf <<'EOF'
# MacksieOS: swap lives in compressed RAM (half of RAM, max 4 GiB).
[zram0]
zram-size = min(ram / 2, 4096)
compression-algorithm = zstd
swap-priority = 100
EOF
  log "wrote missing /etc/systemd/zram-generator.conf"
fi

exit 0
