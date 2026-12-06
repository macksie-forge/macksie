# Public site

Build the static website with:

```sh
npm run build
```

The output is `build/`. It includes the main public website, 18 standalone
Ward previews, and the supporting assets.

Each Ward has a public subdomain such as `herald.macksie.com` and
`vault.macksie.com`. Route only the 18 explicit Ward hostnames listed in
`wards/DOMAIN-ROUTING.md` to this site. All other identity subdomains continue
to route to the corresponding user's own node; do not use a wildcard route for
the website.

Visitors see the public preview at the Ward hostname. A person's connected
Ward experience stays on that person's identity node at
`<identity>.macksie.com/<ward>`, where the node-hosted frontend can use their
local Macksie state.
