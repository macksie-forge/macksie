# Public site deployment

The deployable static artifact is generated from this directory:

```sh
npm run build
```

The build produces `build/`, the static directory configured for the Macksie Site project. It contains only the 18 public Ward previews, the Ward directory, supporting public pages, and the assets those pages use. It excludes Docker and Nginx configuration, internal routing notes, and source metadata.

The existing Site project is `macksie-public`. Publish source changes through the Sites source workflow so the deployed version is built from the matching source commit. After publishing, add `macksie.com`, `www.macksie.com`, and the 18 project-owned Ward hostnames listed in `wards/DOMAIN-ROUTING.md` as custom domains on that Site. Preserve personal identity subdomains for owner routing.

The shared root detects a Ward hostname and sends its root path to that Ward's public preview under `/wards/<ward>/`. The Ward pages also work from the main domain.
