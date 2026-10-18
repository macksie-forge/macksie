# Ward preview routing

The preview app is static and shared. Each `/wards/<slug>/` page gives crawlers
and direct visitors a Ward-specific title and description; the shared browser
app selects the matching Ward from the URL path or hostname. Its controls use
sample data and never claim to publish, upload, collect payments, or create an
account.

## Public hostnames

Add each of these as a custom hostname on the existing Macksie Cloudflare Pages
project, then let Pages provision HTTPS and the required DNS record:

- manor.macksie.com
- plaza.macksie.com
- herald.macksie.com
- portrait.macksie.com
- vault.macksie.com
- sanctuary.macksie.com
- beacon.macksie.com
- harp.macksie.com
- ivy.macksie.com
- treasury.macksie.com
- patronage.macksie.com
- faire.macksie.com
- guild.macksie.com
- melee.macksie.com
- sentinel.macksie.com
- chronicle.macksie.com
- forge.macksie.com
- court.macksie.com

Cloudflare requires every hostname to be attached to the Pages project as a
custom domain. If the DNS zone is managed by the same Cloudflare account, Pages
can create the matching record. Otherwise, each DNS record must point to the
project's `*.pages.dev` hostname. A CNAME alone is not enough; the hostname also
has to be registered on the Pages project.

Do not use a wildcard `*.macksie.com` route: personal identity hostnames such
as `maxwell.macksie.com` must continue to route to their owner's node. Keep the
Ward hostnames explicit and reserve them for the project site.

The hostname check in the main site's `index.html` sends Ward roots to their
matching `/wards/<slug>/` page when the host is attached to Pages. The Nginx
configuration also routes the explicit Ward hostnames directly when the
container deployment is used. The `/wards/` page remains the Ward directory.
