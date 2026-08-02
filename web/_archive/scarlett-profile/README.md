# Scarlett's Macksie Profile

Public frontend for `scarlett.macksie.com`, backed by a real (if intentionally
small) persistent API. This is a second, fully separate deployment of the
same stack as `web/maxwell-profile/` — see that directory's README for the
shared architecture notes. Nothing here shares a container, database, or
admin password with Maxwell's copy; see `project-macksie`'s "Multi-tenant
schema, single-tenant deployment" note for why.

## What's different from Maxwell's copy

- **Guestbook messages require approval before they're public.** Set via
  `GUESTBOOK_REQUIRES_APPROVAL=true` in `compose.yaml`. A stranger's message
  is stored but hidden until the logged-in owner approves it
  (`GET /api/guestbook/pending`, `POST /api/guestbook/<id>/approve` or
  `/reject`). Maxwell's copy leaves this off (default `false`) so its
  existing unmoderated behavior is unchanged.
- **Not indexed by search engines.** `robots.txt` disallows everything, every
  page carries `<meta name="robots" content="noindex, nofollow, noarchive">`,
  and nginx sends an `X-Robots-Tag` header on every response as a third,
  header-level backstop.
- **No public location or email.** `profile.json`'s `location` and `email`
  fields are blank by default; the public "Contact" link routes to
  `maxwell@macksie.com` (the parent) rather than exposing a child's own
  address.
- **No "who I'd like to meet" invitation to strangers** — that blurb (present
  on Maxwell's homepage, inviting contact from unknown builders/musicians/
  etc.) is deliberately not on this page.
- Deployed via `scripts/deploy-scarlett-profile.sh`, containers named
  `scarlett-profile`/`scarlett-profile-api`, server ports `8195`/`8196`
  (Maxwell's copy: `8095`/`8096`).

## Not yet built

Comments, friendships/Top Friends, photo albums with per-photo permissions,
private messages, notifications, and theming are still future phases for
both identities — see `project-macksie-vision`'s roadmap notes. Real
age-gated parental controls beyond what's listed above (e.g. reviewing
private messages, restricting who can be added as a trusted contact) don't
have anything to attach to yet, since DMs/friendships aren't built for either
identity — this pass only covers what's actually live today: the guestbook
and the public profile page.

## Public routing not yet wired up

This is deployed and reachable on the server's LAN/Tailscale network at
`http://<server>:8195`, but **not yet reachable from the public internet** —
that needs a new nginx-proxy-manager proxy host (for `scarlett.macksie.com`,
pointing at port `8195`) plus a real Let's Encrypt certificate issued through
NPM's own UI, which needs NPM admin credentials this session didn't have
access to. Confirm `scarlett.macksie.com` resolves where you expect
(it currently resolves via a wildcard through Cloudflare's proxy, unlike
`maxwell.macksie.com`/`git.macksie.com` which are grey-clouded straight to
the home IP) before wiring up the proxy host.
