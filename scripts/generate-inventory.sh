#!/usr/bin/env bash
# Generate a Markdown inventory of routes, capabilities, wards, state
# files, protocol versions, and test counts. Used by M-06 to catch
# prose drift against the actual code.
#
# Usage: scripts/generate-inventory.sh [output-path]
#   Default output: docs/GENERATED_INVENTORY.md
#
# Exit non-zero if the capability count in code disagrees with
# protocol/KIN.md. Exit 2 if a required tool is missing.

set -uo pipefail

cd "$(dirname "$0")/.."

OUTPUT_FILE="${1:-docs/GENERATED_INVENTORY.md}"
mkdir -p "$(dirname "$OUTPUT_FILE")"

for tool in node cargo grep sed awk jq; do
    command -v "$tool" >/dev/null 2>&1 || { echo "missing: $tool" >&2; exit 2; }
done

# Write to a temp file, then move atomically.
TMP_OUT=$(mktemp)
trap 'rm -f "$TMP_OUT"' EXIT

cat > "$TMP_OUT" <<EOF
# Generated Inventory

_Generated on $(date -u +%Y-%m-%dT%H:%M:%SZ) from commit $(git rev-parse --short HEAD)._

## Route Inventory

Every \`.route(...)\` registration in \`core/src/routes/*.rs\` and
\`core/src/server.rs\`.

| Method | Path | Source | Routers | Auth | Signed |
|--------|------|--------|---------|------|--------|
EOF

# Identify exempt paths + module-to-router mapping.
EXEMPT=$(sed -n '/fn is_auth_exempt/,/^}/p' core/src/server.rs \
    | grep -oE '"[^"]+"' | tr -d '"' || true)
LOCAL_MODS=$(sed -n '/fn build_local_router/,/^}/p' core/src/server.rs \
    | grep -oE 'routes::[a-z]+::router' \
    | sed 's|routes::\([a-z]*\)::router|\1|' || true)
LAN_MODS=$(sed -n '/fn build_lan_router/,/^}/p' core/src/server.rs \
    | grep -oE 'routes::[a-z]+::router' \
    | sed 's|routes::\([a-z]*\)::router|\1|' || true)

ROUTE_COUNT=0

# Helper: determine router membership for a module.
router_for() {
    local mod=$1 in_local=no in_lan=no m
    for m in $LOCAL_MODS; do [ "$m" = "$mod" ] && in_local=yes; done
    for m in $LAN_MODS;  do [ "$m" = "$mod" ] && in_lan=yes;  done
    if [ "$in_local" = yes ] && [ "$in_lan" = yes ]; then echo both
    elif [ "$in_local" = yes ]; then echo local
    elif [ "$in_lan"  = yes ]; then echo lan
    else echo "?"; fi
}

# Helper: auth mode for a path given its router membership.
auth_for() {
    local path=$1 routers=$2 ex
    if [ "$routers" = "lan" ]; then echo sig; return; fi
    for ex in $EXEMPT; do
        [ "$ex" = "$path" ] && { echo none; return; }
    done
    echo bearer
}

# Iterate each source file that declares routes.
for file in core/src/routes/*.rs core/src/server.rs; do
    [ -f "$file" ] || continue
    if [ "$file" = "core/src/server.rs" ]; then
        module=server
    else
        module=$(basename "$file" .rs)
        [ "$module" = "mod" ] && continue
    fi
    routers=$(router_for "$module")

    # Each .route(...) call — capture line number + content.
    while IFS= read -r match; do
        lineno=${match%%:*}
        rest=${match#*:}
        path=$(echo "$rest" | sed -E 's/.*\.route\("([^"]+)".*/\1/')
        methods=$(echo "$rest" \
            | grep -oE '\b(get|post|put|delete|patch|head|options)\(' \
            | sed 's/($//' \
            | awk '{print toupper($0)}' \
            | sort -u \
            | paste -sd, -)
        [ -z "$methods" ] && methods="?"

        auth=$(auth_for "$path" "$routers")

        signed=no
        if sed -n "$((lineno-2)),$((lineno+8))p" "$file" \
            | grep -qE 'Signed[A-Z][A-Za-z]+Request'; then
            signed=yes
        fi

        printf '| %s | `%s` | `%s:%s` | %s | %s | %s |\n' \
            "$methods" "$path" "$file" "$lineno" \
            "$routers" "$auth" "$signed" >> "$TMP_OUT"
        ROUTE_COUNT=$((ROUTE_COUNT + 1))
    done < <(grep -nE '\.route\("[^"]+"' "$file" || true)
done

cat >> "$TMP_OUT" <<EOF

_${ROUTE_COUNT} route registrations._

## Capability Inventory

EOF

CODE_CAPS=$(sed -n '/^pub enum Capability {/,/^}/p' core/src/kin.rs \
    | grep -cE '^\s+[A-Z][A-Za-z]+,' || echo 0)
# Count capability strings like `com.message.send` inside the ```fenced
# registry block of protocol/KIN.md. The block is the first ```text or
# ``` section in the file; each line inside is one capability.
SPEC_CAPS=$(awk '
    /^```/ { in_block = !in_block; next }
    in_block && /^[a-z]+\.[a-z.]+/ { count++ }
    END { print count+0 }
' protocol/KIN.md)

cat >> "$TMP_OUT" <<EOF
| Source | Count |
|--------|------:|
| \`core/src/kin.rs:enum Capability\` | ${CODE_CAPS} |
| \`protocol/KIN.md\` (registry list) | ${SPEC_CAPS} |

EOF

if [ "$CODE_CAPS" -ne "$SPEC_CAPS" ]; then
    echo "**MISMATCH** — code has ${CODE_CAPS}, spec has ${SPEC_CAPS}." >> "$TMP_OUT"
    echo "" >> "$TMP_OUT"
fi

echo "### Capabilities in code" >> "$TMP_OUT"
echo "" >> "$TMP_OUT"
echo '```' >> "$TMP_OUT"
sed -n '/^pub enum Capability {/,/^}/p' core/src/kin.rs \
    | grep -oE '^\s+[A-Z][A-Za-z]+' \
    | awk '{print $1}' >> "$TMP_OUT"
echo '```' >> "$TMP_OUT"
echo "" >> "$TMP_OUT"

# -----------------------------------------------------------------------------
# 3. Ward readiness matrix
# -----------------------------------------------------------------------------
cat >> "$TMP_OUT" <<'EOF'
## Ward Readiness Matrix

| Ward | Slug | Status | Backend | Desktop Render | Integration Tests |
|------|------|--------|---------|----------------|-------------------|
EOF

node -e '
const fs = require("fs");
const data = fs.readFileSync("web/maxwell-profile/site/assets/wards-data.js", "utf8");
const m = data.match(/const MACKSIE_WARDS\s*=\s*(\[[\s\S]*?\]);/);
if (!m) { console.error("could not find MACKSIE_WARDS"); process.exit(1); }
const wards = eval(m[1]);
const testFiles = fs.readdirSync("core/tests");
const appJs = fs.existsSync("linux-app/dist/app.js")
    ? fs.readFileSync("linux-app/dist/app.js", "utf8") : "";
for (const w of wards) {
    const slug = w.slug;
    const backend = (fs.existsSync(`core/src/${slug}.rs`) ||
                     fs.existsSync(`core/src/routes/${slug}.rs`)) ? "yes" : "no";
    const cap = slug.charAt(0).toUpperCase() + slug.slice(1);
    const desktop = new RegExp(`render${cap}\\b`).test(appJs) ? "yes" : "no";
    const tests = testFiles.some(f => f.includes(slug)) ||
                  testFiles.some(f => {
                      try { return fs.readFileSync(`core/tests/${f}`, "utf8").includes(slug); }
                      catch { return false; }
                  }) ? "yes" : "no";
    console.log(`| ${w.name} | ${slug} | ${w.statusLabel} | ${backend} | ${desktop} | ${tests} |`);
}
' >> "$TMP_OUT"
echo "" >> "$TMP_OUT"

# -----------------------------------------------------------------------------
# 4. State-file permission inventory
# -----------------------------------------------------------------------------
cat >> "$TMP_OUT" <<'EOF'
## State-File Permission Inventory

Every call site of `write_private_file` / `write_private_file_atomic`
(0600) and every `from_mode(0o700)` directory-mode call.

| Path | Mode | Source |
|------|------|--------|
EOF

grep -rnE 'write_private_file|write_private_file_atomic|from_mode\(0o7' core/src/ \
    | while IFS= read -r match; do
        file=${match%%:*}
        rest=${match#*:}
        lineno=${rest%%:*}
        line=${rest#*:}
        mode=0600
        echo "$line" | grep -q 'from_mode(0o7' && mode=0700
        path=$(echo "$line" | grep -oE '"[^"]+"' | head -1 | tr -d '"')
        [ -z "$path" ] && path="(runtime)"
        printf '| `%s` | %s | `%s:%s` |\n' "$path" "$mode" "$file" "$lineno"
    done | sort -u >> "$TMP_OUT"
echo "" >> "$TMP_OUT"

# -----------------------------------------------------------------------------
# 5. Protocol versions
# -----------------------------------------------------------------------------
cat >> "$TMP_OUT" <<'EOF'
## Protocol / Schema Versions

| Constant | Value | Source |
|----------|------:|--------|
EOF

grep -rnE 'KIN_PROTOCOL_VERSION\s*[=:]\s*[0-9]+|protocol_version:\s*[0-9]+' core/src/ \
    | while IFS= read -r match; do
        file=${match%%:*}
        rest=${match#*:}
        lineno=${rest%%:*}
        line=${rest#*:}
        value=$(echo "$line" | grep -oE '[0-9]+' | head -1)
        name=$(echo "$line" | grep -oE '[A-Z_]{3,}' | head -1)
        [ -z "$name" ] && name="protocol_version"
        printf '| `%s` | %s | `%s:%s` |\n' "$name" "$value" "$file" "$lineno"
    done | sort -u >> "$TMP_OUT"
echo "" >> "$TMP_OUT"

# -----------------------------------------------------------------------------
# 6. Test count
# -----------------------------------------------------------------------------
cat >> "$TMP_OUT" <<'EOF'
## Test Count

_Source: `cargo test --release`._

| Binary result line | Passed | Failed | Ignored |
|--------------------|-------:|-------:|--------:|
EOF

TEST_LOG=$(mktemp)
(cd core && cargo test --release 2>&1) | grep -E '^test result:' > "$TEST_LOG" || true
while IFS= read -r line; do
    p=$(echo "$line" | grep -oE '[0-9]+ passed' | awk '{print $1}')
    f=$(echo "$line" | grep -oE '[0-9]+ failed' | awk '{print $1}')
    i=$(echo "$line" | grep -oE '[0-9]+ ignored' | awk '{print $1}')
    printf '| (cargo test line) | %s | %s | %s |\n' "${p:-0}" "${f:-0}" "${i:-0}"
done < "$TEST_LOG" >> "$TMP_OUT"

TOTAL_PASSED=$(grep -oE '[0-9]+ passed' "$TEST_LOG" | awk '{s+=$1} END{print s+0}')
TOTAL_FAILED=$(grep -oE '[0-9]+ failed' "$TEST_LOG" | awk '{s+=$1} END{print s+0}')
TOTAL_IGNORED=$(grep -oE '[0-9]+ ignored' "$TEST_LOG" | awk '{s+=$1} END{print s+0}')
rm -f "$TEST_LOG"

cat >> "$TMP_OUT" <<EOF

**Totals:** ${TOTAL_PASSED} passed, ${TOTAL_FAILED} failed, ${TOTAL_IGNORED} ignored.
EOF

# Atomic write
mv "$TMP_OUT" "$OUTPUT_FILE"
trap - EXIT

echo "wrote $OUTPUT_FILE (${ROUTE_COUNT} routes, ${CODE_CAPS} capabilities, ${TOTAL_PASSED} tests passing)" >&2

if [ "$CODE_CAPS" -ne "$SPEC_CAPS" ]; then
    echo "capability count mismatch: code=$CODE_CAPS spec=$SPEC_CAPS" >&2
    exit 1
fi
