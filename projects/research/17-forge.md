# 17 · Forge

## 1. What it is
Where software is made and published: your own code repositories, and the shop window for apps and add-ons.

## 2. How it works
- Core: `core/src/forge.rs`, `routes/forge.rs` (`/api/v1/forge/repos`, `/{owner}/{name}/tree|file|readme`). Real git over the Core's HTTP surface (smart-HTTP, stateless RPC, served by the system `git` binary). Ledger in `forge.json` (0600); bare repos under `forge-repos/<owner>/<name>.git`.
- Permissions: a private repo does not exist for anyone but the owner (one no-oracle answer for every road). A public repo is readable by any signed-in member; only the owner pushes or deletes.
- Git tokens: long-lived, scoped to Forge git transport only (cannot call other APIs), stored as SHA-256 only, shown once, optionally limited to named repos, revocable.
- GitHub (macksie-forge) stays the public mirror. A separate Forgejo deployment exists in `deploy/forgejo` (not read).
- The Wall (31) is the Forge's shop shelf; `forge publish` is the tool that lists a kit.

## 3. How it looks
- Desktop: `#/ward/forge` ("code and repos"). Porch: `public/forge.html`, `forge.js`, `test/forge.test.js`; the homepage says Macksie's own workshop and shop window. The Forge also appears as a door in the Manor (`realm.html`).

## 4. How it connects
- Wall (31) lists what Forge publishes; All Apps (30) shows installed kits; Workbench (18) holds a member's makings.
- Extension trust (sandbox, review, signing, rollback) is not built (plan doc).

## 5. Honest state
Built partial. Repo hosting and browsing work in the Core; the extension/distribution pipeline is explicitly missing, and the marketing copy was changed so it no longer claims it.

## 6. Gaps + smallest next step
- Gap: signing and review for kits.
- Smallest step: show each kit's source repo and commit on its Wall label.

## Law check
No ads or tracking. The open-source / local-first stance is served by clone-able repos.
