#!/usr/bin/env bash
# verify-public-profile.sh — Verify the public profile deployment.
#
# Checks local profile service, tunnel, public hostname, security,
# and that no secrets are exposed.

set -euo pipefail

PASS=0
FAIL=0

check() {
    local label="$1"; shift
    if "$@" >/dev/null 2>&1; then
        echo "  PASS  $label"; PASS=$((PASS + 1))
    else
        echo "  FAIL  $label"; FAIL=$((FAIL + 1))
    fi
}

echo "=== Public Profile Verification ==="
echo ""

# ── Local profile service ──────────────────────────────────────
echo "Local profile service:"

check "Profile service is active" \
    systemctl is-active macksie-node-public-profile.service

check "Profile endpoint responds" \
    curl -sf http://127.0.0.1:8080/

PROFILE_HTML=$(curl -sf http://127.0.0.1:8080/ 2>/dev/null || echo "")

check "Profile contains Maxwell" \
    echo "$PROFILE_HTML" | grep -q "Maxwell"

check "Profile contains Keeper of Macksie" \
    echo "$PROFILE_HTML" | grep -q "Keeper of Macksie"

check "Profile contains macksie1984" \
    echo "$PROFILE_HTML" | grep -q "macksie1984"

check "Profile contains tagline" \
    echo "$PROFILE_HTML" | grep -q "No overlords"

check "Profile contains Manor ward" \
    echo "$PROFILE_HTML" | grep -q "Manor"

check "Profile contains Treasury ward" \
    echo "$PROFILE_HTML" | grep -q "Treasury"

check "Profile has node status indicator" \
    echo "$PROFILE_HTML" | grep -q "NODE ONLINE"

check "Profile has no-cache headers" \
    curl -sfI http://127.0.0.1:8080/ | grep -qi "no-store"

echo ""

# ── Security: no secrets in HTML ───────────────────────────────
echo "Security:"

check "No bearer token in HTML" \
    bash -c "! echo '$PROFILE_HTML' | grep -qi 'bearer\|auth.token\|Authorization'"

check "No private key in HTML" \
    bash -c "! echo '$PROFILE_HTML' | grep -qi 'PRIVATE KEY\|signing_key\|exchange_private'"

check "No filesystem paths in HTML" \
    bash -c "! echo '$PROFILE_HTML' | grep -q '/var/lib\|/home/'"

check "No LAN addresses in HTML" \
    bash -c "! echo '$PROFILE_HTML' | grep -qE '192\.168\.|10\.\d+\.\d+\.\d+|172\.(1[6-9]|2\d|3[01])\.'"

check "No internal hostnames in HTML" \
    bash -c "! echo '$PROFILE_HTML' | grep -qi 'megadesk'"

echo ""

# ── Well-known endpoint ────────────────────────────────────────
echo "Well-known:"

WELL_KNOWN=$(curl -sf http://127.0.0.1:8080/.well-known/macksie-node 2>/dev/null || echo "")

check "Well-known responds" \
    test -n "$WELL_KNOWN"

check "Well-known has protocol field" \
    echo "$WELL_KNOWN" | grep -q '"protocol"'

check "Well-known marks hostname_proof as unimplemented" \
    echo "$WELL_KNOWN" | grep -q '"unimplemented"'

check "Well-known has no private info" \
    bash -c "! echo '$WELL_KNOWN' | grep -qi 'megadesk\|192\.168\|/var/lib\|bearer'"

echo ""

# ── Health endpoints ───────────────────────────────────────────
echo "Health:"

HEALTH=$(curl -sf http://127.0.0.1:8080/health 2>/dev/null || echo "")

check "Health responds" \
    test -n "$HEALTH"

check "Health reports service name" \
    echo "$HEALTH" | grep -q "macksie-public-profile"

check "Health reports node_online" \
    echo "$HEALTH" | grep -q "node_online"

HEALTHZ=$(curl -sf http://127.0.0.1:8080/healthz 2>/dev/null || echo "")

check "healthz responds" \
    test -n "$HEALTHZ"

check "healthz status is ok" \
    echo "$HEALTHZ" | grep -q '"status": "ok"'

check "healthz reports uptime" \
    echo "$HEALTHZ" | grep -q "uptime_seconds"

READYZ=$(curl -sf -o /dev/null -w "%{http_code}" http://127.0.0.1:8080/readyz 2>/dev/null || echo "000")

check "readyz responds (200 or 503)" \
    test "$READYZ" = "200" -o "$READYZ" = "503"

READYZ_BODY=$(curl -sf http://127.0.0.1:8080/readyz 2>/dev/null || \
    curl -s http://127.0.0.1:8080/readyz 2>/dev/null || echo "")

check "readyz has checks object" \
    echo "$READYZ_BODY" | grep -q '"checks"'

check "readyz reports node_claimed" \
    echo "$READYZ_BODY" | grep -q "node_claimed"

check "readyz reports core_reachable" \
    echo "$READYZ_BODY" | grep -q "core_reachable"

check "readyz reports identity_loadable" \
    echo "$READYZ_BODY" | grep -q "identity_loadable"

echo ""

# ── Core service still works ───────────────────────────────────
echo "Core service:"

check "Core health still works" \
    curl -sf http://127.0.0.1:7331/health

echo ""

# ── Tunnel ─────────────────────────────────────────────────────
echo "Tunnel:"

if command -v cloudflared &>/dev/null; then
    check "cloudflared is installed" \
        cloudflared --version

    check "Tunnel service is active" \
        systemctl is-active cloudflared-macksie.service

    if systemctl is-active -q cloudflared-macksie.service; then
        check "Public hostname responds (HTTPS)" \
            curl -sf https://maxwell.macksie.com/
    fi
else
    echo "  SKIP  cloudflared not installed"
fi

echo ""

# ── Systemd hardening ──────────────────────────────────────────
echo "Hardening:"

PROFILE_SERVICE="/etc/systemd/system/macksie-node-public-profile.service"
if [[ -f "$PROFILE_SERVICE" ]]; then
    check "Profile service has ProtectSystem=strict" \
        grep -q "^ProtectSystem=strict" "$PROFILE_SERVICE"
    check "Profile service has MemoryDenyWriteExecute=true" \
        grep -q "^MemoryDenyWriteExecute=true" "$PROFILE_SERVICE"
    check "Profile service has CapabilityBoundingSet=" \
        grep -q "^CapabilityBoundingSet=$" "$PROFILE_SERVICE"
    check "Profile service runs as macksie-node" \
        grep -q "^User=macksie-node" "$PROFILE_SERVICE"
fi

echo ""

# ── Summary ────────────────────────────────────────────────────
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
