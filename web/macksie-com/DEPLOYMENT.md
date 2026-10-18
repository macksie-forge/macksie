# Public site deployment

The deployable static artifact is generated from this directory:

```sh
npm run build
```

The build produces `build/`, the static directory configured for the Macksie Site project. It contains only the 18 public Ward previews, the Ward directory, supporting public pages, and the assets those pages use. It excludes Docker and Nginx configuration, internal routing notes, and source metadata.

For public hosting, use Cloudflare Pages Direct Upload. The build includes a Pages `_worker.js` that sends each Ward hostname to its own page at the edge, including when browser JavaScript is unavailable. Add `macksie.com`, `www.macksie.com`, and the 18 project-owned Ward hostnames listed in `wards/DOMAIN-ROUTING.md` as custom domains on the Pages project. Preserve personal identity subdomains for owner routing.

The shared root detects a Ward hostname and sends its root path to that Ward's public preview under `/wards/<ward>/`. The Ward pages also work from the main domain.
