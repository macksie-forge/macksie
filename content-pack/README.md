# Content pack (staged — nothing here is loaded live)

A license-verified staging pack for Muse to load after merge. One folder per room, each with a `manifest.json`;
every item records `license`, `license_basis` and `source_url` (original seed copy is CC0 and says so).
Small public-domain texts are downloaded under `texts/` with byte size + sha256; films, recordings and Forge
entries are manifest-only (canonical source URL recorded, nothing bulk-downloaded). Items whose license could
not be stated plainly are in `left_out`, not in `items`.

Check offline: `node --test content-pack/verify.test.js`. Rebuild tools: `tools/` (Python, network needed).
Tally Daily Questions are dated 2026-12-15 onward, one per day, and must be posted on their own date.
No counts, ranks or engagement numbers appear anywhere in the pack.
