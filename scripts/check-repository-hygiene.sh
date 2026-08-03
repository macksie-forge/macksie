#!/usr/bin/env bash
# Repository hygiene check — fails when it finds tracked junk.
# Run in CI and before every commit.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

FAILURES=0

fail() {
    echo "FAIL: $1"
    FAILURES=$((FAILURES + 1))
}

pass() {
    echo "  OK: $1"
}

echo "=== Repository Hygiene Check ==="
echo ""

# 1. No tracked cache directories
echo "--- Cache directories ---"
# Use precise patterns to avoid false positives on legitimate build files
for pattern in "node_modules/" "__pycache__/" "\.gradle/" "\.kotlin/" "^target/" "/target/"; do
    count=$(git ls-files | grep -cE "$pattern" || true)
    if [ "$count" -gt 0 ]; then
        fail "Found $count tracked files matching '$pattern'"
    else
        pass "No tracked '$pattern'"
    fi
done

# 2. No tracked runtime state
echo "--- Runtime state ---"
count=$(git ls-files | grep -cE "^mesh_peers\.json$" || true)
[ "$count" -gt 0 ] && fail "Found tracked mesh_peers.json" || pass "No tracked mesh_peers.json"
count=$(git ls-files | grep -cE "^\.macksie/" || true)
[ "$count" -gt 0 ] && fail "Found $count tracked .macksie/ files" || pass "No tracked .macksie/ files"
for pattern in "\.log$" "\.sqlite$" "\.sqlite3$" "\.db$"; do
    count=$(git ls-files | grep -cE "$pattern" || true)
    if [ "$count" -gt 0 ]; then
        fail "Found $count tracked files matching '$pattern'"
    else
        pass "No tracked '$pattern'"
    fi
done

# 3. No tracked secrets
echo "--- Secrets ---"
for pattern in "\.pem$" "\.key$" "\.p12$" "\.pfx$" "\.token$"; do
    count=$(git ls-files | grep -cE "$pattern" || true)
    if [ "$count" -gt 0 ]; then
        fail "Found $count tracked files matching '$pattern'"
    else
        pass "No tracked '$pattern'"
    fi
done
# Check for .env files but allow .env.example
env_count=$(git ls-files | grep -E "\.env$" || true)
if [ -n "$env_count" ]; then
    fail "Found tracked .env files: $env_count"
else
    pass "No tracked .env files"
fi

# 4. No tracked VM images
echo "--- VM and disk images ---"
for pattern in "\.qcow2$" "\.iso$" "\.img$" "\.raw$" "\.vmdk$" "\.ova$"; do
    count=$(git ls-files | grep -cE "$pattern" || true)
    if [ "$count" -gt 0 ]; then
        fail "Found $count tracked files matching '$pattern'"
    else
        pass "No tracked '$pattern'"
    fi
done

# 5. No tracked compiled binaries
echo "--- Compiled binaries ---"
for pattern in "\.so$" "\.dylib$" "\.dll$" "\.exe$" "\.apk$" "\.AppImage$"; do
    count=$(git ls-files | grep -cE "$pattern" || true)
    if [ "$count" -gt 0 ]; then
        fail "Found $count tracked files matching '$pattern'"
    else
        pass "No tracked '$pattern'"
    fi
done

# 6. No agent worktrees tracked
echo "--- Agent worktrees ---"
wt_count=$(git ls-files .claude/worktrees/ .qwen/worktrees/ 2>/dev/null | wc -l)
if [ "$wt_count" -gt 0 ]; then
    fail "Found $wt_count tracked agent worktree files"
else
    pass "No tracked agent worktrees"
fi

# 7. No files over 5MB tracked (except concept art and game assets)
echo "--- Large files (>5MB) ---"
large=$(git ls-files -z | xargs -0 -I{} sh -c 'size=$(stat -c%s "{}" 2>/dev/null); if [ "$size" -gt 5242880 ] 2>/dev/null; then echo "$size {}"; fi' | grep -v "concepts/" | grep -v "art/" | grep -v "kingdom-kart/" || true)
if [ -n "$large" ]; then
    fail "Found tracked files over 5MB:"
    echo "$large"
else
    pass "No tracked files over 5MB (excluding art assets)"
fi

# 8. No nested .git directories (excluding expected worktrees)
echo "--- Nested git repos ---"
nested=$(find . -name ".git" -not -path "./.git" -not -path "*/node_modules/*" -not -path "*/target/*" -not -path "./.claude/worktrees/*" -not -path "./.qwen/worktrees/*" 2>/dev/null || true)
if [ -n "$nested" ]; then
    fail "Found unexpected nested .git directories: $nested"
else
    pass "No unexpected nested .git directories"
fi

# 9. No broken symlinks
echo "--- Broken symlinks ---"
broken=$(find . -xtype l -not -path "*/node_modules/*" -not -path "*/target/*" 2>/dev/null || true)
if [ -n "$broken" ]; then
    fail "Found broken symlinks: $broken"
else
    pass "No broken symlinks"
fi

# 10. Static profile deployments retired
echo "--- Static profile deployments ---"
for script in "deploy-maxwell-profile" "deploy-scarlett-profile" "deploy-homepage" "deploy-macksie-home"; do
    if [ -f "scripts/$script.sh" ]; then
        fail "Active profile deploy script: scripts/$script.sh (should be in scripts/_retired/)"
    else
        pass "No active '$script' script"
    fi
done

# 11. Canonical Ward data source exists
echo "--- Canonical Ward data ---"
if [ -f "web/shared/wards-data.js" ]; then
    pass "Canonical Ward data exists at web/shared/wards-data.js"
else
    fail "Missing canonical Ward data at web/shared/wards-data.js"
fi

# 12. Implementation status exists
echo "--- Implementation status ---"
if [ -f "docs/IMPLEMENTATION_STATUS.md" ]; then
    pass "Implementation status exists"
else
    fail "Missing docs/IMPLEMENTATION_STATUS.md"
fi

# 13. Repository map exists
echo "--- Repository map ---"
if [ -f "docs/REPOSITORY_MAP.md" ]; then
    pass "Repository map exists"
else
    fail "Missing docs/REPOSITORY_MAP.md"
fi

echo ""
echo "================================"
if [ "$FAILURES" -gt 0 ]; then
    echo "FAILED: $FAILURES hygiene check(s) failed"
    exit 1
else
    echo "PASSED: All hygiene checks passed"
    exit 0
fi
