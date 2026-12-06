# Macksie Git routing v1

## Deployment status

The first hosted wildcard route is active:

- Cloudflare proxies `*.macksie.com` to the Macksie origin.
- The origin uses a wildcard Cloudflare Origin CA certificate with strict
  origin verification.
- Nginx Proxy Manager forwards wildcard hosts to the isolated Git gateway on
  port `8098`.
- Exact hosts such as `maxwell.macksie.com` and `git.macksie.com` take
  precedence over the wildcard.
- Public checks verify personal profile and repository redirects, reserved-name
  rejection, and the existing exact routes.

## Product contract

- `macksie.com/git` is the public entrance for signup, discovery, and shared
  projects.
- `maxwell.macksie.com/git` is Maxwell's stable personal Git address.
- `{handle}.macksie.com/git` is every account's optional stable personal Git
  address.
- `git.macksie.com/{handle}` is the isolated shared Forgejo implementation used
  during the hosted first phase.

The stable personal URL belongs to the Macksie identity. Forgejo is an attached
module and must not become the canonical owner of the username.

## Namespace and provisioning

One registration transaction must reserve the Macksie handle before creating
attached services:

1. Validate a lowercase 3–20 character DNS label containing letters, digits,
   and single internal hyphens.
2. Reject infrastructure, founder-protected, impersonating, and previously
   reserved names.
3. Create the durable Macksie identity identifier and signed handle claim.
4. Provision or link the matching Forgejo account using a narrowly scoped
   service credential.
5. Mark Git available only after both sides agree on the same immutable
   Macksie identity ID and handle.
6. Roll back or quarantine a partial provisioning attempt rather than leaving
   two owners for one name.

Forgejo's independent public registration is temporary. Disable it when the
Macksie registration service can provision Forgejo safely. Do not allow the
same namespace to remain writable through two unrelated signup forms.

Handle changes create signed redirects and a cooldown; they do not change the
underlying identity. Deleting Git does not delete the Macksie identity.

## Routing

The first hosted phase uses a wildcard DNS record and wildcard TLS at the
Macksie gateway:

```text
*.macksie.com -> Macksie gateway
```

The gateway validates the host label and redirects exact `/git` paths to the
matching shared Forgejo profile. Specific hosts such as `maxwell`, `scarlett`,
`git`, `cloud`, `www`, and infrastructure modules take precedence over the
wildcard.

Browser routes may redirect to the shared forge. Authenticated Git clients
should initially use the clone URL Forgejo displays:

```text
https://git.macksie.com/{handle}/{repository}.git
```

Cross-host redirects can discard credentials, so do not promise authenticated
pushes through `{handle}.macksie.com/git` until the gateway natively implements
Git smart HTTP or routes directly to that person's node.

Later, the Directory can route `{handle}.macksie.com/git` to a self-hosted
Forgejo or another compatible service on the person's node. The public personal
URL remains stable when the implementation moves.

## Cloudflare boundary

The scalable route requires:

- A proxied wildcard DNS record for `*.macksie.com`.
- A wildcard certificate valid between Cloudflare and the origin, with strict
  origin verification.
- An Nginx Proxy Manager wildcard host forwarding to the Git gateway on port
  `8098`.
- Specific-host precedence for existing profile, forge, cloud, and main-site
  routes.

Do not use Flexible TLS. Do not place Cloudflare API credentials in Git,
container images, command output, or the Forgejo database. A token used for
DNS automation must be scoped to the Macksie zone and only the required DNS or
certificate operation.

## Security properties

- Unknown or invalid handles receive 404 rather than being provisioned by a
  request.
- The gateway has no database, account credentials, Docker socket, or access to
  user repositories.
- User-controlled Git content remains isolated on `git.macksie.com`.
- Child and private profile visibility does not automatically follow repository
  visibility; Scarlett's Git account remains protected by default.
- Actions, arbitrary hooks, packages, and browser uploads stay disabled until
  their separate threat models and quotas are implemented.
