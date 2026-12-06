# Macksie City — Manual Smoke Test

Use this checklist to verify the Maxwell City skeleton loads and
behaves correctly.

## Prerequisites

- Luanti 5.9+ installed
- `macksie-city/` copied to `~/.minetest/games/` or `~/.luanti/games/`
- A world created with `gameid = macksie_city`

## Test 1: Package loads without error

```bash
luanti --gameid macksie_city --worldname maxwell-city
```

**Expected:** Game launches, player spawns at origin. No Lua errors
in the console or debug log.

## Test 2: All six locations register

Walk to each location and verify it exists:

| # | Location | Approximate Position | What to look for |
|---|----------|---------------------|-----------------|
| 1 | Arrival Plaza | (0, 1, 0) | Cobblestone floor, arrival sign |
| 2 | Maxwell Manor | (20, 1, 0) | Stone brick platform, marker |
| 3 | Portrait Studio | (-20, 1, 0) | Wood platform, portrait frame |
| 4 | Vault Gallery | (0, 1, -20) | Obsidian floor, gallery walls |
| 5 | Chronicle Museum | (0, 1, 20) | Sandstone floor, pedestal |
| 6 | Melee Arcade | (20, 1, 20) | Steel floor, cabinet, portal |

**Expected:** Each location has a distinct floor material and
interactive node. Right-clicking the node shows the location's
information message.

## Test 3: Status HUD renders

**Expected:** Top-right corner shows:
"Macksie City — Bridge Disconnected" (red text)

## Test 4: Bridge-disconnected state handled

Right-click any interactive node (Manor marker, Portrait frame,
etc.) while the Bridge is disconnected.

**Expected:** Each location shows an honest message explaining that
Bridge is required and the city is in offline mode. No fake data
is displayed. No errors.

## Test 5: Chat command works

```
/macksie_status
```

**Expected:** Shows Bridge: DISCONNECTED, Session: INACTIVE,
Identity: (none), Sidecar URL.

## Test 6: Malformed configuration fails clearly

Set an invalid sidecar URL:
```
# In luanti.conf or world config:
macksie.sidecar_url = http://invalid-host:9999
```

**Expected:** HUD shows "Bridge Disconnected". No crash. Right-click
messages show "Bridge session required". No silent failures.

## Test 7: No external process launched

**Expected:** No external processes are spawned by any mod. The
game does not attempt to execute shell commands. Verify by
monitoring the process list.

## Test 8: No Core secrets required

**Expected:** The game launches without any Macksie configuration
files. No `keys.json`, `identity.json`, or `core.json` is read by
Lua mods. All secrets are held by the sidecar process.

## Test 9: Existing Macksie test suite remains green

```bash
cd ~/macksie/core && cargo test
```

**Expected:** All tests pass. The city skeleton is purely additive
— no Rust code is modified.

## Test 10: No copyrighted or unlicensed assets

```bash
find macksie-city/textures/ -type f
```

**Expected:** Either empty (using Luanti built-in textures) or
only CC0/CC-BY licensed files with attribution in LICENSE.md.
