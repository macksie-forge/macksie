#!/usr/bin/env bash

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# Extractor for canonical data
get_canonical() {
    node -e '
    const fs=require("fs");let s=fs.readFileSync("web/maxwell-profile/site/assets/wards-data.js","utf8");
    s=s.replace(/^\s*(const|let|var|export)\s+\w+\s*=/,"module.exports=");
    const m=s.match(/\[[\s\S]*\]/);const w=eval(m[0]);
    w.forEach(x=>console.log(`${x.name}|${x.statusLabel}|${x.tagline}`));
    '
}

# Extractor for frontend data
get_frontend() {
    node -e '
    const fs=require("fs");let s=fs.readFileSync("frontend/src/data/wards.js","utf8");
    const m=s.match(/export const WARDS = \[[\s\S]*?\];/);
    const wards_m=m[0].match(/\{[\s\S]*?\}/g);
    const wards = wards_m.map(x=>eval("(" + x + ")"));
    
    // Map status to label based on STATUS_LABEL object
    const labelMap_m=s.match(/export const STATUS_LABEL = \{[\s\S]*?\};/);
    // Remove "export const STATUS_LABEL =" and the final ";"
    const labelMapStr = labelMap_m[0].replace("export const STATUS_LABEL =","").replace(/;$/, "");
    const labelMap = eval("(" + labelMapStr + ")");
    
    wards.forEach(x => {
        console.log(`${x.name}|${labelMap[x.status]}|${x.tagline}`);
    });
    '
}

canonical_data=$(cd "$REPO_ROOT" && get_canonical)
frontend_data=$(cd "$REPO_ROOT" && get_frontend)

# Compare
mismatch=false
IFS=$'\n'
canonical_array=($canonical_data)
frontend_array=($frontend_data)

for i in "${!canonical_array[@]}"; do
    if [[ "${canonical_array[$i]}" != "${frontend_array[$i]}" ]]; then
        echo "Mismatch in Ward $((i+1)):"
        echo "  Canonical: ${canonical_array[$i]}"
        echo "  Frontend:  ${frontend_array[$i]}"
        mismatch=true
    fi
done

if [ "$mismatch" = true ]; then
    echo "Ward data mismatch detected."
    exit 1
else
    echo "Ward data matches."
    exit 0
fi
