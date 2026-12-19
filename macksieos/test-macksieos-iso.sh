#!/usr/bin/env bash
# =============================================================================
# Smoke-test the MacksieOS ISO in QEMU with UEFI (OVMF) firmware.
#
# Usage: ./test-macksieos-iso.sh [path-to.iso]
#   Default ISO: the newest out/*.iso built by build-macksieos-iso.sh.
#
# The VM gets 4 GiB RAM, the ISO as CD-ROM, and a scratch 24 GiB disk
# (out/test-disk.qcow2, created once and kept between runs, so a second
# boot can start the *installed* system: just run the script again and
# pick the disk in the firmware boot menu, or run with NOISO=1).
#
# Host packages (Fedora): qemu-system-x86 and edk2-ovmf —
#     sudo dnf install -y qemu-system-x86 edk2-ovmf
# =============================================================================
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OUT_DIR="${REPO_DIR}/out"
DISK="${OUT_DIR}/test-disk.qcow2"
RAM_MB=4096

die() { printf '\nERROR: %s\n' "$*" >&2; exit 1; }

command -v qemu-system-x86_64 >/dev/null 2>&1 || {
  echo "qemu-system-x86_64 not found. Install the test tools with:" >&2
  echo "    sudo dnf install -y qemu-system-x86 edk2-ovmf" >&2
  exit 1
}

# VERIFY-AT-BUILD: OVMF paths below are Fedora's edk2-ovmf layout
# (/usr/share/edk2/ovmf/). Older/alternate layouts to try if these are
# missing: /usr/share/OVMF/OVMF_CODE.fd and /usr/share/qemu/firmware/.
OVMF_CODE="/usr/share/edk2/ovmf/OVMF_CODE_4M.fd"
OVMF_VARS_TEMPLATE="/usr/share/edk2/ovmf/OVMF_VARS_4M.fd"
[ -r "$OVMF_CODE" ]          || die "OVMF firmware not found at ${OVMF_CODE} (see VERIFY note)"
[ -r "$OVMF_VARS_TEMPLATE" ] || die "OVMF vars template not found at ${OVMF_VARS_TEMPLATE} (see VERIFY note)"

ISO="${1:-}"
if [ -z "$ISO" ]; then
  ISO="$(ls -1t "${OUT_DIR}"/*.iso 2>/dev/null | head -n1 || true)"
fi
if [ "${NOISO:-0}" != "1" ]; then
  [ -n "$ISO" ] && [ -f "$ISO" ] || die "no ISO given and none found in ${OUT_DIR} — build first"
fi

mkdir -p "$OUT_DIR"
if [ ! -f "$DISK" ]; then
  echo "Creating scratch disk ${DISK} (24 GiB)"
  qemu-img create -f qcow2 "$DISK" 24G >/dev/null
fi

# Writable copy of the UEFI variables (the template is read-only).
VARS="${OUT_DIR}/test-OVMF_VARS.fd"
[ -f "$VARS" ] || cp "$OVMF_VARS_TEMPLATE" "$VARS"

KVM_ARGS=()
if [ -w /dev/kvm ]; then
  KVM_ARGS=(-enable-kvm -cpu host)
else
  echo "Note: /dev/kvm not available — the VM will be slow (software emulation)."
  KVM_ARGS=(-cpu max)
fi

QEMU_ARGS=(
  qemu-system-x86_64
  -machine q35,smm=on
  -m "$RAM_MB"
  -smp 2
  "${KVM_ARGS[@]}"
  -global driver=cfi.pflash01,property=secure,value=on
  -drive "if=pflash,format=raw,unit=0,readonly=on,file=${OVMF_CODE}"
  -drive "if=pflash,format=raw,unit=1,file=${VARS}"
  -drive "file=${DISK},format=qcow2,if=virtio"
  -netdev "user,id=net0,hostfwd=tcp::2222-:22"
  -device virtio-net-pci,netdev=net0
  -display gtk
  -boot menu=on
)
if [ "${NOISO:-0}" != "1" ]; then
  QEMU_ARGS+=(
    -drive "file=${ISO},media=cdrom,readonly=on"
    -boot order=d
  )
  echo "Booting live ISO: ${ISO}"
else
  echo "Booting the installed disk only (NOISO=1)."
fi
echo "Disk: ${DISK}    (SSH, once installed and booted: ssh -p 2222 maxwell@localhost)"
exec "${QEMU_ARGS[@]}"
