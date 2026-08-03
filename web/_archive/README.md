# Archived Profile Sites

These directories contain the obsolete static profile sites that were
previously deployed to maxwell.macksie.com and scarlett.macksie.com.

## Why they were archived

1. **Personal domains must be served by authorized nodes only.**
   A centrally-hosted static profile violates the core Macksie rule:
   `maxwell.macksie.com` must serve content from Maxwell's running node,
   not from a central server.

2. **DNS records deleted.** Both `maxwell.macksie.com` and
   `scarlett.macksie.com` DNS records were removed during the
   stabilization pass (2026-08-02). These sites are unreachable.

3. **Catch-all nginx configs.** Both `nginx.conf` files used
   `server_name _` which would serve content for ANY hostname,
   including personal domains that should be node-only.

4. **Deployment scripts retired.** `scripts/deploy-maxwell-profile.sh`
   and `scripts/deploy-scarlett-profile.sh` have been moved to
   `scripts/_retired/`.

## What to do instead

- Canonical Ward data: `web/shared/wards-data.js`
- Marketing site: `web/macksie-com/` (deployed at macksie.com)
- Personal profiles: served by each identity's authorized Macksie node
  via the personal-node HTTP service and NodeConnector

## Do NOT

- Deploy these sites
- Restore the DNS records without a running authorized node
- Use `server_name _` in any nginx configuration
- Create centrally-hosted profile pages for any identity
