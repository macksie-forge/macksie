#!/usr/bin/env bash
# verify-package.sh — Verify the canonical Macksie node package.
#
# Checks binary, service files, permissions, paths, and safety.
# Fails closed — any check failure aborts with non-zero exit.
#
# Usage:
#   ./verify-package.sh [--root PATH]

set -euo pipefail

ROOT_PREFIX=""
PASS=0
FAIL=0

usage() {
    echo "Usage: $0 [--root PATH]"
    echo ""
    echo "  --root PATH   Verify an alternate-root installation"
    exit 1
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --root) ROOT_PREFIX="$2"; shift 2 ;;
        --help|-h) usage ;;
        *) echo "Unknown option: $1"; usage ;;
    esac
done

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SELF="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/$(basename "${BASH_SOURCE[0]}")"

check() {
    local label="$1"
    shift
    if "$@" >/dev/null 2>&1; then
        echo "  PASS  $label"
        PASS=$((PASS + 1))
    else
        echo "  FAIL  $label"
        FAIL=$((FAIL + 1))
    fi
}

# check_absent: expects grep to find NOTHING (exit 1). If grep finds
# something (exit 0), the check fails. If grep finds nothing (exit 1),
# the || true makes the expression succeed, and the check passes.
check_absent() {
    local label="$1"
    shift
    if bash -c "$* || true" >/dev/null 2>&1; then
        # Command succeeded — which means grep found nothing (|| true kicked in)
        # OR grep found something and || true made it succeed. We can't tell.
        # Use a different approach: run grep separately.
        if bash -c "$*" >/dev/null 2>&1; then
            # grep found something — that's bad
            echo "  FAIL  $label"
            FAIL=$((FAIL + 1))
        else
            # grep found nothing — that's good
            echo "  PASS  $label"
            PASS=$((PASS + 1))
        fi
    else
        echo "  FAIL  $label"
        FAIL=$((FAIL + 1))
    fi
}

echo "=== Macksie Node Package Verification ==="
echo ""
echo "  Root prefix: ${ROOT_PREFIX:-/ (live)}"
echo ""

# ─── Binary checks ─────────────────────────────────────────────────────────

echo "Binary:"
check "Binary exists at expected path" \
    test -f "${ROOT_PREFIX}/usr/local/bin/macksie-core"

check "Binary is executable" \
    test -x "${ROOT_PREFIX}/usr/local/bin/macksie-core"

check "Binary is ELF format" \
    sh -c "file '${ROOT_PREFIX}/usr/local/bin/macksie-core' | grep -q ELF"

check "CLI script exists" \
    test -f "${ROOT_PREFIX}/usr/local/bin/macksie-node"

check "CLI script is executable" \
    test -x "${ROOT_PREFIX}/usr/local/bin/macksie-node"

check "Unclaimed server exists" \
    test -f "${ROOT_PREFIX}/usr/local/lib/macksie-node/unclaimed-server"

echo ""

# ─── Service file checks ──────────────────────────────────────────────────

echo "Systemd services:"
check "Claimed service file exists" \
    test -f "${ROOT_PREFIX}/etc/systemd/system/macksie-core.service"

check "Unclaimed service file exists" \
    test -f "${ROOT_PREFIX}/etc/systemd/system/macksie-node-unclaimed.service"

check "Bootstrap service file exists" \
    test -f "${ROOT_PREFIX}/etc/systemd/system/macksie-node-bootstrap.service"

if [[ -f "${ROOT_PREFIX}/etc/systemd/system/macksie-node-bootstrap.service" ]]; then
    check "Bootstrap service uses anti-condition (only when unclaimed)" \
        grep -q "^ConditionPathExists=!/var/lib/macksie-node/claimed" \
            "${ROOT_PREFIX}/etc/systemd/system/macksie-node-bootstrap.service"

    check "Bootstrap service uses User=macksie-node" \
        grep -q "^User=macksie-node" \
            "${ROOT_PREFIX}/etc/systemd/system/macksie-node-bootstrap.service"

    check "Bootstrap service has ProtectSystem=strict" \
        grep -q "^ProtectSystem=strict" \
            "${ROOT_PREFIX}/etc/systemd/system/macksie-node-bootstrap.service"

    check "Bootstrap service has MemoryDenyWriteExecute=true" \
        grep -q "^MemoryDenyWriteExecute=true" \
            "${ROOT_PREFIX}/etc/systemd/system/macksie-node-bootstrap.service"

    check "Bootstrap service has Restart=no" \
        grep -q "^Restart=no" \
            "${ROOT_PREFIX}/etc/systemd/system/macksie-node-bootstrap.service"
fi

if [[ -f "${ROOT_PREFIX}/etc/systemd/system/macksie-core.service" ]]; then
    check "Claimed service uses User=macksie-node" \
        grep -q "^User=macksie-node" "${ROOT_PREFIX}/etc/systemd/system/macksie-core.service"

    check "Claimed service uses ProtectSystem=strict" \
        grep -q "^ProtectSystem=strict" "${ROOT_PREFIX}/etc/systemd/system/macksie-core.service"

    check "Claimed service has CapabilityBoundingSet=" \
        grep -q "^CapabilityBoundingSet=$" "${ROOT_PREFIX}/etc/systemd/system/macksie-core.service"

    check "Claimed service has NoNewPrivileges=true" \
        grep -q "^NoNewPrivileges=true" "${ROOT_PREFIX}/etc/systemd/system/macksie-core.service"

    check "Claimed service has PrivateTmp=true" \
        grep -q "^PrivateTmp=true" "${ROOT_PREFIX}/etc/systemd/system/macksie-core.service"

    check "Claimed service has ProtectHome=true" \
        grep -q "^ProtectHome=true" "${ROOT_PREFIX}/etc/systemd/system/macksie-core.service"

    check "Claimed service has StateDirectory=macksie-node" \
        grep -q "^StateDirectory=macksie-node" "${ROOT_PREFIX}/etc/systemd/system/macksie-core.service"

    check "Claimed service has RestrictAddressFamilies" \
        grep -q "^RestrictAddressFamilies=" "${ROOT_PREFIX}/etc/systemd/system/macksie-core.service"

    check "Claimed service has UMask=0077" \
        grep -q "^UMask=0077" "${ROOT_PREFIX}/etc/systemd/system/macksie-core.service"

    check "Claimed service has RestartSec" \
        grep -q "^RestartSec=" "${ROOT_PREFIX}/etc/systemd/system/macksie-core.service"
fi

echo ""

# ─── Directory and permission checks ───────────────────────────────────────

echo "Directories and permissions:"
check "State directory exists" \
    test -d "${ROOT_PREFIX}/var/lib/macksie-node"

if [[ -d "${ROOT_PREFIX}/var/lib/macksie-node" ]]; then
    check "State directory is mode 700" \
        sh -c "test \$(stat -c %a '${ROOT_PREFIX}/var/lib/macksie-node') = 700"
fi

check "Log directory exists" \
    test -d "${ROOT_PREFIX}/var/log/macksie-node"

check "Config subdirectory exists" \
    test -d "${ROOT_PREFIX}/var/lib/macksie-node/.config/macksie"

check "Data subdirectory exists" \
    test -d "${ROOT_PREFIX}/var/lib/macksie-node/.local/share/macksie"

echo ""

# ─── Security checks ───────────────────────────────────────────────────────

echo "Security:"

# For package-file checks, search only the infra/node-package/ directory
# (not .md docs that discuss what should NOT be there)
if ! grep -rl 'BEGIN.*PRIVATE KEY' "${SCRIPT_DIR}/" --include='*.sh' --include='*.service' 2>/dev/null | grep -v "$SELF" | grep -v '.git' | grep -v target | grep -q .; then
    echo "  PASS  No private keys in package scripts/services"
    PASS=$((PASS + 1))
else
    echo "  FAIL  No private keys in package scripts/services"
    FAIL=$((FAIL + 1))
fi

if ! grep -rlE 'CLOUDFLARE(_[A-Z]+)*_(TOKEN|KEY|SECRET)|CF_API_(TOKEN|KEY)' "${SCRIPT_DIR}/" --include='*.sh' --include='*.service' 2>/dev/null | grep -v "$SELF" | grep -v '.git' | grep -v target | grep -q .; then
    echo "  PASS  No Cloudflare tokens in package scripts/services"
    PASS=$((PASS + 1))
else
    echo "  FAIL  No Cloudflare tokens in package scripts/services"
    FAIL=$((FAIL + 1))
fi

if ! grep -rl 'maxwell@macksie\.com\|scarlett@macksie\.com\|trinity@macksie\.com' "${SCRIPT_DIR}/" --include='*.sh' --include='*.service' 2>/dev/null | grep -v "$SELF" | grep -v '.git' | grep -v target | grep -q .; then
    echo "  PASS  No hard-coded founder identities in scripts/services"
    PASS=$((PASS + 1))
else
    echo "  FAIL  No hard-coded founder identities in scripts/services"
    FAIL=$((FAIL + 1))
fi

echo ""

# ─── Installer checks ─────────────────────────────────────────────────────

echo "Installer:"
check "Installer script is executable" \
    test -x "${SCRIPT_DIR}/install-node.sh"

check "Installer has set -euo pipefail" \
    grep -q "set -euo pipefail" "${SCRIPT_DIR}/install-node.sh"

check "Installer supports --dry-run" \
    grep -q "\-\-dry-run" "${SCRIPT_DIR}/install-node.sh"

check "Installer supports --root" \
    grep -q "\-\-root" "${SCRIPT_DIR}/install-node.sh"

check "Installer supports --upgrade" \
    grep -q "\-\-upgrade" "${SCRIPT_DIR}/install-node.sh"

check "Installer supports --no-enable" \
    grep -q "\-\-no-enable" "${SCRIPT_DIR}/install-node.sh"

check "Installer supports --no-start" \
    grep -q "\-\-no-start" "${SCRIPT_DIR}/install-node.sh"

check "Installer validates binary exists" \
    grep -q "Binary not found" "${SCRIPT_DIR}/install-node.sh"

check "Installer refuses empty binary" \
    grep -q "binary PATH is required" "${SCRIPT_DIR}/install-node.sh"

check "Installer checks for existing installation" \
    grep -q "existing installation" "${SCRIPT_DIR}/install-node.sh"

check "Installer backs up old binary on upgrade" \
    grep -q "macksie-core.prev" "${SCRIPT_DIR}/install-node.sh"

echo ""

# ─── Uninstaller checks ───────────────────────────────────────────────────

echo "Uninstaller:"
check "Uninstaller script exists" \
    test -f "${SCRIPT_DIR}/uninstall-node.sh"

check "Uninstaller has set -euo pipefail" \
    grep -q "set -euo pipefail" "${SCRIPT_DIR}/uninstall-node.sh"

check "Uninstaller supports --purge" \
    grep -q "\-\-purge" "${SCRIPT_DIR}/uninstall-node.sh"

check "Uninstaller supports --dry-run" \
    grep -q "\-\-dry-run" "${SCRIPT_DIR}/uninstall-node.sh"

check "Uninstaller requires typed confirmation for purge" \
    grep -q "PURGE" "${SCRIPT_DIR}/uninstall-node.sh"

check "Uninstaller preserves state by default" \
    grep -q "PRESERVE" "${SCRIPT_DIR}/uninstall-node.sh"

echo ""

# ─── Management CLI checks ────────────────────────────────────────────────

echo "Management CLI:"
check "CLI has set -euo pipefail" \
    grep -q "set -euo pipefail" "${SCRIPT_DIR}/macksie-node"

check "CLI has status command" \
    grep -q "status" "${SCRIPT_DIR}/macksie-node"

check "CLI has health command" \
    grep -q "health" "${SCRIPT_DIR}/macksie-node"

check "CLI has claim command" \
    grep -q "claim" "${SCRIPT_DIR}/macksie-node"

check "CLI claim uses bootstrap service" \
    grep -q "macksie-node-bootstrap" "${SCRIPT_DIR}/macksie-node"

check "CLI has remove command" \
    grep -q "remove" "${SCRIPT_DIR}/macksie-node"

check "CLI has purge command" \
    grep -q "purge" "${SCRIPT_DIR}/macksie-node"

echo ""

# ─── Summary ───────────────────────────────────────────────────────────────

TOTAL=$((PASS + FAIL))
echo "=== Results ==="
echo "  Passed: $PASS"
echo "  Failed: $FAIL"
echo "  Total:  $TOTAL"
echo ""

if [[ $FAIL -gt 0 ]]; then
    echo "VERIFICATION FAILED"
    exit 1
else
    echo "VERIFICATION PASSED"
    exit 0
fi
