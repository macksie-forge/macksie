# Maxwell's Macksie Profile

Public frontend for `maxwell.macksie.com`, backed by a real (if intentionally
small) persistent API.

## Current architecture

- Static HTML, CSS and vanilla JavaScript frontend (`site/`) — no build step
- `backend/app.py`: stdlib-only Python (`http.server` + `sqlite3`), no
  third-party dependencies, matching the alpine base image
- SQLite database at `/data/macksie.db` (the mounted `./data` volume, so it
  survives redeploys via `scripts/deploy-maxwell-profile.sh`)
- Session-cookie auth (`hashlib.scrypt` password hashing, no third-party
  auth/JWT library) gates posting to the Wall and editing profile fields
- Nginx container on server port `8095`, proxying `/api/*` to the API
  container over the docker network
- No WordPress, no analytics, no third-party assets

## API surface in this stack

- `GET/PATCH /api/profile` — public identity fields and profile modules (auth
  required to write)
- `GET/POST /api/posts` — the Wall (auth required to post; `visibility` is
  `public`/`friends`/`private`, though "friends" has no effect until a real
  friend relationship exists)
- `GET/POST /api/guestbook` — public, unauthenticated signing
- `POST /api/auth/login`, `/logout`, `/me`, `/change-password`

`/admin` (reachable via `scripts/maxwell-profile-admin.sh`, an SSH tunnel to
the server's `127.0.0.1:8096`) is a small login-gated editor for the profile
identity fields only — it does not yet expose module editing and does not post
to the Wall. Authenticated API clients may PATCH `modules` as an array of
objects containing `name`, `description`, and `status`.

## Multi-tenant schema, single-tenant deployment

The `users` table is keyed by `handle` and the code has no hardcoded
assumption that `maxwell` is the only possible value — but each *deployment*
of this stack is still meant to seed and serve exactly one identity, sharing
nothing at the container or database level with any other identity's copy.
Scarlett's profile (`web/scarlett-profile/`) is a second copy of this exact
stack, its own containers, its own SQLite database, its own admin password —
not a second row inserted into this database. This matches how Core is
already split into separate `macksie-core-maxwell`/`macksie-core-scarlett`
containers rather than one Core serving two identities (see
`project-macksie` notes): no identity's data lives in another identity's
database, ever, even when it's the same parent running both.

## Not yet built

Comments, friendships/Top Friends, photo albums with per-photo permissions,
private messages, notifications, theming, and parental controls are the
next phases — see the `project-macksie-vision` notes for the full roadmap.
