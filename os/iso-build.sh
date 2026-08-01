#!/usr/bin/env bash
#
# Macksie OS — bootable installer ISO builder.
#
# Produces a self-contained bootable x86-64 ISO from the Macksie kickstart:
# the kickstart AND the Macksie payload tarball are bundled on the media, so
# the ISO installs Macksie OS on a target machine with no network dependency
# beyond the Fedora package mirror (the installer pulls the base packages
# from dl.fedoraproject.org, exactly like the qcow2 build).
#
# Uses `mkksiso` (lorax-tools) inside a rootless podman container so no host
# packages need to be installed as root. Requires: podman, network to the
# registry, and the Fedora source ISO.
#
# Usage:
#   os/iso-build.sh --source-iso FEDORA_NETINST.iso \
#                   --payload payload.tar.gz --kickstart macksie-os.ks \
#                   --version V [--out DIR]
#
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="$HERE/images"
SOURCE_ISO=""
PAYLOAD=""
KS="$HERE/kickstart/macksie-os.ks"
VERSION="dev"
CONTAINER_IMAGE="${CONTAINER_IMAGE:-registry.fedoraproject.org/fedora:44}"
HOST_HTTP_PORT="${HOST_HTTP_PORT:-8080}"

GREEN="\033[1;32m"; YELLOW="\033[1;33m"; RED="\033[1;31m"; NC="\033[0m"
say()  { echo -e "${GREEN}[macksie-iso]${NC} $*"; }
die()  { echo -e "${RED}[macksie-iso] ERROR: $*${NC}" >&2; exit 1; }

while [ $# -gt 0 ]; do
    case "$1" in
        --source-iso) SOURCE_ISO="$2"; shift ;;
        --payload) PAYLOAD="$2"; shift ;;
        --kickstart) KS="$2"; shift ;;
        --version) VERSION="$2"; shift ;;
        --out) OUT="$2"; shift ;;
        -h|--help) die "usage: see header comments" ;;
        *) die "unknown argument: $1" ;;
    esac
    shift
done

[ -f "$SOURCE_ISO" ] || die "--source-iso not found: $SOURCE_ISO"
[ -f "$PAYLOAD" ] || die "--payload not found: $PAYLOAD"
[ -f "$KS" ] || die "--kickstart not found: $KS"
command -v podman >/dev/null 2>&1 || die "podman is required for the ISO build"

mkdir -p "$OUT"
WORK="$(mktemp -d /tmp/macksie-iso.XXXXXX)"
trap 'rm -rf "$WORK"' EXIT

# The ISO must be fully self-contained: embed the payload tarball on the
# media so the kickstart %post finds it at /run/install/source/. The build
# machine's HTTP payload server is NOT used for the ISO path.
cp "$PAYLOAD" "$WORK/macksie-os-payload.tar.gz"

say "preparing container with lorax-tools (first run pulls the image)..."
podman run --rm \
    --network=host \
    -v "$WORK:/work:Z" \
    -v "$SOURCE_ISO:/src.iso:ro,Z" \
    -v "$KS:/macksie-os.ks:ro,Z" \
    -v "$OUT:/out:Z" \
    "$CONTAINER_IMAGE" \
    bash -c '
        set -e
        command -v mkksiso >/dev/null 2>&1 || dnf -y install lorax-tools >/dev/null
        cd /work
        mkksiso \
            --add /work/macksie-os-payload.tar.gz \
            --ks /macksie-os.ks \
            /src.iso \
            /out/macksie-os-'"$VERSION"'.iso
    '

ISO="$OUT/macksie-os-$VERSION.iso"
[ -f "$ISO" ] || die "ISO build produced no output at $ISO"

cat > "$OUT/iso.json" <<EOF
{
  "iso": "$ISO",
  "iso_sha256": "$(sha256sum "$ISO" | cut -d" " -f1)",
  "os_version": "$VERSION",
  "payload_sha256": "$(sha256sum "$PAYLOAD" | cut -d" " -f1)",
  "built_at_unix": "$(date +%s)",
  "notes": "self-contained installer ISO: boot, it installs Macksie OS from the media"
}
EOF
say "installer ISO built: $ISO"
