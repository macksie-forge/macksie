#!/usr/bin/env bash
#
# Macksie OS — image builder.
#
# Produces a minimal hardened Fedora-based bootable x86-64 image where Macksie
# is the operating system:
#   * a QEMU/KVM qcow2 image (default) built from os/kickstart/macksie-os.ks
#   * an optional bootable installer ISO (--iso) with the same kickstart and
#     the Macksie payload bundled on the media (self-contained install)
#
# Requires on the build host (see os/README.md):
#   * virt-install + libvirt (qemu:///system) with the default NAT network
#   * KVM (or TCG fallback), ~15 GB free disk, network to dl.fedoraproject.org
#   * a release build of macksie-core (built from ../core if missing)
#   * for --iso: a rootless podman container runtime (lorax-tools + mkksiso)
#
# Usage:
#   os/build.sh [--iso] [--acceptance] [--version V] [--out DIR]
#               [--vm-name NAME] [--keep-vm] [--skip-download] [--force]
#
# Flags:
#   --iso           also build the bootable installer ISO (podman + lorax)
#   --acceptance    lab mode: enable sshd + inject an acceptance SSH key so
#                   scripts/os-acceptance.sh can drive the VM
#   --version V     OS image version (default: date + short git rev)
#   --out DIR       build/output dir (default: os/images)
#   --vm-name NAME  libvirt domain name (default: macksie-os)
#   --keep-vm       leave the libvirt domain defined after install
#   --skip-download reuse an already-present Fedora netinst ISO
#   --force         destroy an existing VM/disk without prompting
#
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OS="$ROOT/os"
HERE="$(cd "$(dirname "$0")" && pwd)"

FEDORA_RELEASE="${FEDORA_RELEASE:-44}"
FEDORA_ISO_NAME="${FEDORA_ISO_NAME:-Fedora-Server-netinst-x86_64-44-1.7.iso}"
FEDORA_ISO_SHA256="${FEDORA_ISO_SHA256:-ae20c06bea746913cadea7d80463e13f4bf55bee4df2918111c921c674b70283}"
FEDORA_BASE_URL="${FEDORA_BASE_URL:-https://dl.fedoraproject.org/pub/fedora/linux/releases/$FEDORA_RELEASE/Server/x86_64/iso}"

ISO_CACHE="${ISO_CACHE:-/home/maxwell/vms/iso}"
OUT="${OUT:-$OS/images}"
VM_NAME="macksie-os"
VERSION=""
BUILD_ISO=0
ACCEPTANCE=0
KEEP_VM=0
SKIP_DOWNLOAD=0
FORCE=0
PAYLOAD_PORT="${PAYLOAD_PORT:-8080}"

GREEN="\033[1;32m"; YELLOW="\033[1;33m"; RED="\033[1;31m"; NC="\033[0m"
say()  { echo -e "${GREEN}[macksie-os]${NC} $*"; }
warn() { echo -e "${YELLOW}[macksie-os]${NC} $*"; }
die()  { echo -e "${RED}[macksie-os] ERROR: $*${NC}" >&2; exit 1; }

usage() { sed -n 's/^# *//p' "$0" | sed -n '/^Macksie OS/,/^$/p'; exit 0; }

while [ $# -gt 0 ]; do
    case "$1" in
        --iso) BUILD_ISO=1 ;;
        --acceptance) ACCEPTANCE=1 ;;
        --version) VERSION="$2"; shift ;;
        --out) OUT="$2"; shift ;;
        --vm-name) VM_NAME="$2"; shift ;;
        --keep-vm) KEEP_VM=1 ;;
        --skip-download) SKIP_DOWNLOAD=1 ;;
        --force) FORCE=1 ;;
        -h|--help) usage ;;
        *) die "unknown argument: $1 (see --help)" ;;
    esac
    shift
done

[ -d "$OUT" ] || mkdir -p "$OUT"

# ---- Version ---------------------------------------------------------------
GIT_REV="$(cd "$ROOT" && git rev-parse --short HEAD 2>/dev/null || echo dev)"
if [ -z "$VERSION" ]; then
    VERSION="$(date +%Y%m%d)-$(echo "$GIT_REV" | cut -c1-7)"
fi
say "building Macksie OS $VERSION"

# ---- Host tool checks --------------------------------------------------------
for tool in virt-install virsh curl jq python3 cargo; do
    command -v "$tool" >/dev/null 2>&1 || die "missing host tool: $tool"
done
virsh -c qemu:///system net-info default >/dev/null 2>&1 || die "libvirt default network is not available"
[ -e /dev/kvm ] && say "KVM available" || warn "no /dev/kvm — QEMU will use TCG (slow)"

# ---- Fedora netinst ISO -------------------------------------------------------
FEDORA_ISO="$ISO_CACHE/$FEDORA_ISO_NAME"
if [ ! -f "$FEDORA_ISO" ]; then
    if [ "$SKIP_DOWNLOAD" = "1" ]; then
        die "install ISO not found at $FEDORA_ISO (and --skip-download given)"
    fi
    mkdir -p "$ISO_CACHE"
    say "downloading $FEDORA_ISO_NAME (~1.2 GB)..."
    curl -fL --retry 3 -o "$FEDORA_ISO" "$FEDORA_BASE_URL/$FEDORA_ISO_NAME"
fi
ACTUAL_SHA="$(sha256sum "$FEDORA_ISO" | cut -d' ' -f1)"
if [ "$ACTUAL_SHA" != "$FEDORA_ISO_SHA256" ]; then
    die "install ISO checksum mismatch: got $ACTUAL_SHA want $FEDORA_ISO_SHA256"
fi
say "install ISO verified: $FEDORA_ISO"

# ---- macksie-core release binary ----------------------------------------------
CORE_BIN=""
if [ -x "$ROOT/core/target/release/macksie-core" ]; then
    CORE_BIN="$ROOT/core/target/release/macksie-core"
elif [ -x "$ROOT/core/target/x86_64-unknown-linux-gnu/release/macksie-core" ]; then
    CORE_BIN="$ROOT/core/target/x86_64-unknown-linux-gnu/release/macksie-core"
elif [ -x "$HERE/../core/target/release/macksie-core" ]; then
    CORE_BIN="$HERE/../core/target/release/macksie-core"
fi
if [ -z "$CORE_BIN" ]; then
    say "no macksie-core release build found — building (cargo build --release)..."
    (cd "$ROOT/core" && cargo build --release)
    CORE_BIN="$ROOT/core/target/release/macksie-core"
fi
say "bundling macksie-core from $CORE_BIN"
CORE_VERSION="$("$CORE_BIN" --version 2>/dev/null || echo "$CORE_BIN")"

# ---- Stage the Macksie payload overlay -----------------------------------------
STAGE="$OUT/stage"
rm -rf "$STAGE"
mkdir -p "$STAGE/etc" "$STAGE/usr/local/bin" "$STAGE/usr/local/sbin" \
         "$STAGE/usr/share/wayland-sessions" "$STAGE/var/lib/macksie"

cp -a "$OS/etc/." "$STAGE/etc/"
cp -a "$OS/usr/." "$STAGE/usr/"
# Launcher session assets map to their target locations.
install -m 0755 "$OS/session/macksie-session" "$STAGE/usr/local/sbin/macksie-session"
install -d "$STAGE/etc/macksie/sway"
install -m 0644 "$OS/session/sway/config" "$STAGE/etc/macksie/sway/config"
install -m 0644 "$OS/session/wayland-sessions/macksie.desktop" "$STAGE/usr/share/wayland-sessions/macksie.desktop"

# The core binary (installed binary + update slot layout see os/README.md).
install -m 0755 "$CORE_BIN" "$STAGE/usr/local/bin/macksie-core"

# Build metadata for honest status reporting.
cat > "$STAGE/var/lib/macksie/build.json" <<EOF
{
  "os_version": "$VERSION",
  "core_version": "$CORE_VERSION",
  "source_commit": "$GIT_REV",
  "fedora_release": "$FEDORA_RELEASE",
  "built_at_unix": "$(date +%s)",
  "hostname": "$(hostname)"
}
EOF
echo "$VERSION" > "$STAGE/etc/macksie/version"

# Acceptance SSH key (lab only, never a committed secret).
SSH_KEY="$OUT/acceptance_id_ed25519"
if [ "$ACCEPTANCE" = "1" ]; then
    if [ ! -f "$SSH_KEY" ]; then
        say "generating acceptance SSH key: $SSH_KEY"
        ssh-keygen -t ed25519 -N "" -f "$SSH_KEY" -C "macksie-os-acceptance" >/dev/null
    fi
    mkdir -p "$STAGE/root/.ssh"
    install -m 0644 "$SSH_KEY.pub" "$STAGE/root/.ssh/authorized_keys"
fi

# Update signing key: an ephemeral DEVELOPMENT key (never committed). Its
# public half is baked into the image as the OTA release key so the node can
# verify signed updates; the private half stays on this build machine for the
# acceptance suite to sign test payloads. Production uses the real Macksie
# release keypair (see os/updates/README.md).
SIGN_KEY="$OUT/acceptance_sign_key.pem"
if [ ! -f "$SIGN_KEY" ]; then
    say "generating development update signing key: $SIGN_KEY"
    openssl genpkey -algorithm Ed25519 -out "$SIGN_KEY" 2>/dev/null
    openssl pkey -in "$SIGN_KEY" -pubout -out "$SIGN_KEY.pub" 2>/dev/null
fi
install -m 0644 "$SIGN_KEY.pub" "$STAGE/etc/macksie/release-key.pub"

# Payload tarball: absolute overlay paths, stripped on extract in the ks %post.
PAYLOAD_TGZ="$OUT/payload.tar.gz"
(cd "$STAGE" && tar czf "$PAYLOAD_TGZ" .)
PAYLOAD_SHA="$(sha256sum "$PAYLOAD_TGZ" | cut -d' ' -f1)"
say "payload staged ($PAYLOAD_TGZ, sha256 $PAYLOAD_SHA)"

# ---- Serve the payload during installation --------------------------------------
HTTP_PID=""
cleanup() {
    [ -n "$HTTP_PID" ] && kill "$HTTP_PID" 2>/dev/null || true
    rm -rf "$STAGE"
}
trap cleanup EXIT
python3 -m http.server "$PAYLOAD_PORT" --bind 0.0.0.0 --directory "$OUT" >/dev/null 2>&1 &
HTTP_PID=$!
sleep 1
PAYLOAD_URL="http://192.168.122.1:$PAYLOAD_PORT/payload.tar.gz"

# ---- Disk image ----------------------------------------------------------------
IMG="$OUT/macksie-os-$VERSION.qcow2"
say "image: $IMG"

if virsh -c qemu:///system list --all --name | grep -qx "$VM_NAME"; then
    [ "$FORCE" = "1" ] || die "VM '$VM_NAME' already exists (use --force to destroy it)"
    virsh -c qemu:///system destroy "$VM_NAME" 2>/dev/null || true
    virsh -c qemu:///system undefine "$VM_NAME" --remove-all-storage 2>/dev/null || true
fi
rm -f "$IMG"

KS_EXTRA="inst.text inst.ks=file:/macksie-os.ks"
KS_EXTRA="$KS_EXTRA macksie.payload.url=$PAYLOAD_URL"
KS_EXTRA="$KS_EXTRA macksie.version=$VERSION"
[ "$ACCEPTANCE" = "1" ] && KS_EXTRA="$KS_EXTRA macksie.acceptance=1"

say "starting unattended kickstart install (this downloads the Fedora base ~1-2 GB)..."
virt-install \
    --connect qemu:///system \
    --name "$VM_NAME" \
    --ram 3072 --vcpus 2 \
    --osinfo name=fedora-unknown \
    --disk path="$IMG",size=20,format=qcow2,bus=virtio \
    --network network=default,model=virtio \
    --graphics none --noautoconsole \
    --location "$FEDORA_ISO" \
    --initrd-inject "$OS/kickstart/macksie-os.ks" \
    --extra-args "$KS_EXTRA" \
    --wait -1 || die "virt-install failed (see /root/kickstart-post.log in the VM)"

# The kickstart ends with `reboot`; virt-install returns after the install
# shutdown/reboot. Shut the domain down so the qcow2 is a clean artifact.
say "install finished; powering the VM down to produce a clean artifact"
virsh -c qemu:///system shutdown "$VM_NAME" >/dev/null 2>&1 || true
for _ in $(seq 1 60); do
    state="$(virsh -c qemu:///system domstate "$VM_NAME" 2>/dev/null || echo unknown)"
    [ "$state" = "shut off" ] && break
    sleep 2
done
if [ "$state" != "shut off" ]; then
    warn "VM did not shut down cleanly; force destroying"
    virsh -c qemu:///system destroy "$VM_NAME" >/dev/null 2>&1 || true
fi

# ---- Output metadata ------------------------------------------------------------
META="$OUT/build.json"
cat > "$META" <<EOF
{
  "os_version": "$VERSION",
  "vm_name": "$VM_NAME",
  "qcow2": "$IMG",
  "qcow2_sha256": "$(sha256sum "$IMG" | cut -d' ' -f1)",
  "payload_sha256": "$PAYLOAD_SHA",
  "built_at_unix": "$(date +%s)",
  "acceptance_enabled": "$ACCEPTANCE",
  "notes": "qcow2 boots macksie-core as the hardened system service; first boot runs the provisioning wizard"
}
EOF
say "qcow2 built: $IMG"

if [ "$KEEP_VM" = "1" ]; then
    say "leaving libvirt domain '$VM_NAME' defined (--keep-vm)"
else
    virsh -c qemu:///system undefine "$VM_NAME" 2>/dev/null || true
fi

# ---- Optional bootable installer ISO -------------------------------------------
if [ "$BUILD_ISO" = "1" ]; then
    "$OS/iso-build.sh" \
        --source-iso "$FEDORA_ISO" \
        --payload "$PAYLOAD_TGZ" \
        --kickstart "$OS/kickstart/macksie-os.ks" \
        --version "$VERSION" \
        --out "$OUT" || warn "ISO build failed (see os/iso-build.sh); qcow2 remains usable"
fi

say "done. Artifacts in $OUT:"
ls -lh "$OUT"/macksie-os-* 2>/dev/null || true
say "next: scripts/os-acceptance.sh --image '$IMG' --vm-name '$VM_NAME'"
