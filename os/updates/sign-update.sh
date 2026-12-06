#!/usr/bin/env bash
#
# sign-update.sh — sign a Macksie OS update payload (build-machine side).
#
# Creates the manifest.json + manifest.sig pair that macksie-update on a
# Macksie OS node verifies against /etc/macksie/release-key.pub before it
# will stage or apply anything.
#
# Requires an Ed25519 signing keypair:
#   openssl genpkey -algorithm Ed25519 -out release-signing-key.pem
#   openssl pkey -in release-signing-key.pem -pubout -out release-key.pub
# The private key is an OFFLINE secret: never commit it. The public key is
# baked into the OS image (os/build.sh stages it at /etc/macksie/release-key.pub).
#
# Usage:
#   os/updates/sign-update.sh \
#       --key release-signing-key.pem \
#       --payload payload.tar.gz \
#       --version 0.2.0 \
#       --repo /path/to/update/repo \
#       [--notes "release notes"]
#
# Output (in --repo):
#   <version>/payload.tar.gz   the payload
#   manifest.json              signed metadata (version, payload, sha256, size)
#   manifest.sig               raw 64-byte Ed25519 signature over manifest.json
#
# Payload layout (what the node extracts into /var/lib/macksie/slots/<version>/):
#   usr/local/bin/macksie-core   optional new core binary (updates the service)
#   post-install.sh              optional root hook run at apply
#   version, release-notes.md    metadata shown by macksie-update status
set -euo pipefail

KEY=""
PAYLOAD=""
VERSION=""
REPO=""
NOTES=""

die() { echo "ERROR: $*" >&2; exit 1; }

while [ $# -gt 0 ]; do
    case "$1" in
        --key) KEY="$2"; shift ;;
        --payload) PAYLOAD="$2"; shift ;;
        --version) VERSION="$2"; shift ;;
        --repo) REPO="$2"; shift ;;
        --notes) NOTES="$2"; shift ;;
        *) die "unknown argument: $1" ;;
    esac
    shift
done

[ -f "$KEY" ] || die "--key PEM private key not found: $KEY"
[ -f "$PAYLOAD" ] || die "--payload tarball not found: $PAYLOAD"
[ -n "$VERSION" ] || die "--version is required"
[ -n "$REPO" ] || die "--repo (output dir) is required"

mkdir -p "$REPO/$VERSION"
cp "$PAYLOAD" "$REPO/$VERSION/payload.tar.gz"

SHA="$(sha256sum "$PAYLOAD" | cut -d' ' -f1)"
SIZE="$(stat -c %s "$PAYLOAD")"

cat > "$REPO/manifest.json" <<EOF
{
  "version": "$VERSION",
  "payload": "$VERSION/payload.tar.gz",
  "payload_sha256": "$SHA",
  "payload_size": $SIZE,
  "issued_at_unix": "$(date +%s)"
}
EOF

# Raw 64-byte Ed25519 signature over the manifest bytes.
openssl pkeyutl -sign \
    -inkey "$KEY" \
    -rawin -in "$REPO/manifest.json" \
    -out "$REPO/manifest.sig"

echo "signed update $VERSION"
echo "  manifest:   $REPO/manifest.json"
echo "  signature:  $REPO/manifest.sig ($(stat -c %s "$REPO/manifest.sig") bytes)"
echo "  payload:    $REPO/$VERSION/payload.tar.gz (sha256 $SHA)"
echo
echo "Serve this repo (http:// or file://) and point macksie-update's"
echo "UPDATE_BASE_URL at it. The node verifies manifest.sig against the"
echo "release key baked into the image before downloading anything."
