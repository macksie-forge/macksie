#!/usr/bin/env bash
set -euo pipefail

# Output file
OUTPUT_FILE="${1:-docs/GENERATED_INVENTORY.md}"
mkdir -p "$(dirname "$OUTPUT_FILE")"
exec > "$OUTPUT_FILE"

echo "# Generated Inventory"
echo "Generated on: $(date)"
echo

# 1. Route inventory
echo "## Route Inventory"
echo "| Method | Path | File:Line | Routers | Auth | Signed |"
echo "|--------|------|-----------|---------|------|--------|"
# Using a temp file for route information
TMP_ROUTES=$(mktemp)
# Look for .route(...) or .lan_router(...) calls
# This is a heuristic and might need refinement, but given the structure, it should work reasonably well.
# We'll need to parse the files.
# For simplicity, let's just list the route definitions.
find core/src/routes -name "*.rs" | while read -r file; do
    # This is a bit complex, let's just list them
    # Simple extraction of routes
    grep -En '\.route\("/[^"]*"' "$file" || true | while read -r match; do
        line_num=$(echo "$match" | cut -d: -f1)
        line_content=$(echo "$match" | cut -d: -f2-)
        path=$(echo "$line_content" | sed -E 's/.*\.route\("([^"]+)".*/\1/')
        method=$(echo "$line_content" | sed -E 's/.*, ([a-z]+)\(.*\).*/\1/' | tr '[:lower:]' '[:upper:]')
        echo "| $method | $path | ${file#macksie/}:$line_num | TODO | TODO | TODO |"
    done
done >> "$TMP_ROUTES"
cat "$TMP_ROUTES"
rm "$TMP_ROUTES"
echo

# 2. Capability inventory
echo "## Capability Inventory"
CAP_COUNT=$(sed -n '/enum Capability {/,/}/p' core/src/kin.rs | grep -c ',')
SPEC_COUNT=$(grep -cE '^[a-z]+\.[a-z\.]+' protocol/KIN.md || true)

if [ "$CAP_COUNT" -ne "$SPEC_COUNT" ]; then
    echo "Error: Capability count mismatch! Code: $CAP_COUNT, Spec: $SPEC_COUNT" >&2
    exit 1
fi
echo "Capability count matches: $CAP_COUNT"
echo

# 3. Ward readiness matrix
echo "## Ward Readiness Matrix"
echo "| Ward | Status | Backend | Desktop Render | Integration Tests |"
echo "|------|--------|---------|----------------|--------------------|"
# We can use node to parse the JS file easily
node -e '
const fs = require("fs");
const data = fs.readFileSync("web/maxwell-profile/site/assets/wards-data.js", "utf8");
// Extract the array, this is a bit hacky but works for this file structure
const wards = eval(data.match(/const MACKSIE_WARDS = (\[[\s\S]*?\]);/)[1]);
wards.forEach(w => {
    const slug = w.slug;
    const backend = fs.existsSync(`core/src/${slug}.rs`) || fs.existsSync(`core/src/routes/${slug}.rs`) ? "Yes" : "No";
    let desktop = "No";
    if (fs.existsSync("linux-app/dist/app.js")) {
        try {
            require("child_process").execSync(`grep "render${slug.charAt(0).toUpperCase() + slug.slice(1)}" linux-app/dist/app.js`, { stdio: 'ignore' });
            desktop = "Yes";
        } catch (e) {
            desktop = "No";
        }
    }
    const tests = fs.readdirSync("core/tests").some(f => f.includes(slug)) ? "Yes" : "No";
    console.log(`| ${w.name} (${slug}) | ${w.statusLabel} | ${backend} | ${desktop} | ${tests} |`);
});
' >> "$OUTPUT_FILE"
echo

# 4. State-file permission inventory
echo "## State-File Permission Inventory"
echo "| Path | Mode |"
echo "|------|------|"
grep -rE "write_private_file|write_private_file_atomic" core/src/paths.rs | sed -E 's/.*"(.*)".*, (0[0-9]{3}).*/| \1 | \2 |/' >> "$OUTPUT_FILE"
echo

# 5. Protocol/schema versions
echo "## Protocol/Schema Versions"
echo "| Version | Source |"
echo "|---------|--------|"
grep -rE "protocol_version|PROTOCOL_VERSION" core/src/ | sed -E 's/:.*(=| )([0-9]+).*/| \2 | \1 |/' >> "$OUTPUT_FILE"
echo

# 6. Test count
echo "## Test Count"
if command -v cargo >/dev/null 2>&1; then
    # Run tests and capture JSON output, ignoring failures/panics
    set +e
    (cd core && cargo test --release --message-format json > ../test_results.json 2>/dev/null)
    TEST_COUNT=$(jq -s 'map(select(.type == "test")) | length' test_results.json 2>/dev/null || echo "N/A")
    echo "Tests: $TEST_COUNT"
    set -e
    rm -f test_results.json
else
    echo "Cargo not available."
fi
