# Macksie API — maxwell.macksie 0.1.0 (IT HAS BEGUN + First Six)

Versioned, API-first foundation. Zero dependencies (Node >= 20 standard library).

> 0.0.1 endpoints below are unchanged. The First Six Core (accounts,
> Universal Three, questions + Seals, threads, Pulse, search, Keeps,
> Dispatch, Foundry, Black Hole) is documented in
> [docs/FIRST-SIX.md](docs/FIRST-SIX.md) and discoverable at runtime via
> `GET /api/v1/docs` (`core` array). Auth: `Authorization: Bearer <Manor key>`
> (or `macksie_session` cookie; Manor keys expire after 30 days, rotate via
> `POST /api/v1/me/sessions/rotate`). Mutations persist to
> `data/macksie-core.json` (mode 0600, atomic write, schema-migrated) before
> any mail is attempted.
>
> 0.2.0 mail (see [docs/MAIL-REAL.md](docs/MAIL-REAL.md)): with `SMTP_HOST`
> set, transactional mail sends over SMTP with STARTTLS, AUTH, and optional
> DKIM-SHA256 signing (`DKIM_*`), with a persistent queue and bounded retry;
> without it, mail queues to `data/outbox/*.eml` and responses say `queued`,
> never `sent`. `/api/v1/dispatch/inbound` requires `MACKSIE_MTA_KEY` when
> configured, else stays an open simulator labelled `simulated: true`.
> New: `PUT /api/v1/me` (`notifyReplies`), `GET|DELETE /api/v1/me/sessions`,
> `POST /api/v1/me/sessions/rotate`, `GET /api/v1/onboarding/words`,
> `GET /api/v1/questions/mine`. Thread replies notify the author by email
> (opt-out) with the signed reply address for answering back.
>
> 0.3.0 metamorphosis (see [docs/METAMORPHOSIS.md](docs/METAMORPHOSIS.md)):
> deterministic butterfly configs at `GET|PUT /api/v1/me/butterfly`
> (character, ward, exactly three seals, motion/simple/darksideOptIn prefs);
> editable Dark Side gate at `GET|PUT /api/v1/butterfly/rule` (adult +
> matching combo + explicit opt-in; Soft never passes); Accords at
> `GET|POST /api/v1/accords` with `sources|perspectives|poll|votes`
> subpaths layered on threads (polls count respondents, settle nothing);
> living world at `GET /api/v1/world` (doorways, lights, buildings, books,
> first-reply guidance), `POST /api/v1/world/dismiss`, permission-filtered
> `GET /api/v1/events`, and `POST /api/v1/notifications/read`. Appearance
> storage is one versioned record per account and never touches mail,
> knowledge, conversations, work, or history.
>
> 0.5.0 living world (see [docs/LIVING-WORLD.md](docs/LIVING-WORLD.md)):
> immutable Genesis at `GET /api/v1/genesis` (hash-locked, no mutation
> route); versioned proposals at `GET|POST /api/v1/proposals`; Kin at
> `GET|POST /api/v1/kin`, `POST /api/v1/kin/:id/join|leave`,
> `PUT /api/v1/kin/:id/norms` (founder-recorded, display-only); Bridges at
> `GET|POST /api/v1/bridges`, `POST /api/v1/bridges/:id/accept` (mutual
> agreement); computed Fellowships at `GET /api/v1/fellowships`. The
> dynamic-debate `/api/v1/accords` endpoints are preserved unchanged.
> Retired surfaces: `/atrium.html`, `/kart.html` and `/realm.html` are
> not served — they answer the honest 404 by ruling (the Manor world is
> retired; pinned in test/world.test.js). Their files remain in the
> checkout as old-world material only.

## Endpoints

### `POST /api/v1/signup`
One documented endpoint for mailing-list signup and Fellowship interest.

```json
{
  "email": "you@example.com",
  "consent": true,
  "fellowshipInterest": false,
  "identity": "troll",
  "name": "optional",
  "message": "optional, Fellowship only",
  "place": "optional, Fellowship only"
}
```

- `email` — required, server-side validated, lower-cased, max 254 chars.
- `consent` — explicit mailing-list opt-in. Stored with timestamp. List signup is
  double opt-in: status stays `pending` until `/confirm?token=…` is visited.
- `fellowshipInterest` — fully separate from `consent`. Records an expression of
  interest only; it never grants Round Table or Fellowship membership.
- `place` — optional, Fellowship only: a place the petitioner hopes wakes.
  Trimmed, max 80 chars, recorded on the Fellowship application only — a
  mailing-list-only signup records no place. It is the petition's pressure
  valve: the place may be named in public aggregate (see
  `GET /api/v1/scroll/hands`), the petitioner never is.
- `identity` — optional `knight` | `dame` | `troll`, stored only when provided.
  The three are equal identities — not ranks, professions, or gender classes.
  Identity never affects Fellowship eligibility, Architect potential, or
  governing authority; Troll only carries stronger public anonymity defaults.
  Troll carries the strongest public anonymity defaults.
- At least one of `consent` / `fellowshipInterest` must be true (else `422`).
- Duplicates: confirmed list addresses return `already-confirmed`; repeat
  Fellowship interest returns `already-recorded`. No duplicate rows are created.
- Abuse protection: honeypot field (`website`), per-IP rate limiting
  (5/min, 10/hour → `429`), 16 KB body cap, IP stored only as SHA-256 hash.
- Records persist to disk **before** any email is attempted. Mail failure can
  never lose a signup. Without SMTP configured, mail queues to `data/outbox/*.eml`.

Responses: `201 { ok, version, list, fellowship, message }` · `400` unreadable
body · `422 { ok:false, error }` · `429` rate limited.

### `GET /api/v1/scroll/hands`
The raised hands of the Scroll. Fellowship petitioners may name a place;
members see that a hand is raised in a place — a count in a named place,
never a person.

```json
{ "ok": true, "hands": [{ "place": "Robesonia", "count": 2 }] }
```

- Built from Fellowship applications whose `place` is non-empty after
  trimming, grouped by normalized name (trim, lower-case, whitespace runs
  collapsed to one space). The display `place` is the first-seen trimmed
  original in the group.
- Sorted by `count` descending, then `place` ascending.
- Each entry carries exactly `{ place, count }` — no email, no name, no
  message, no IP hash, no timestamps. A hand is a count in a named place,
  never a petitioner exposed.
- Any other method → `405 { ok:false, error }`.

### `GET /api/v1/health`
`{ ok, version, project, subscribers }` — confirmed count only, never addresses.

### `GET /api/v1/docs`
Machine-readable copy of this document's endpoint list.

### `GET /confirm?token=…` · `GET /unsubscribe?token=…`
Token-based, no login. Confirmation tokens expire in 48 hours. Unsubscribe is
permanent until the address signs up again.

### Legacy (kept working)
`POST /api/subscribe`, `POST /api/interest`, `GET /api/health`.

## Storage
- `data/subscribers.json` (mode 0600, atomic write) — list records.
- `data/applications.json` (mode 0600, atomic write) — Fellowship/interest records.
- `data/outbox/*.eml` — queued mail when SMTP is unconfigured.
Override the directory with `MACKSIE_DATA_DIR`. On production this lives in
`~/macksie-entrance/data/` on the OVH host and is never mixed with the existing
Macksie server database (`~/macksie-server/data/macksie.db`, untouched).

## Future boundaries (not built in 0.0.1)
Clean seams for the Glances system — portable, embeddable views:
- **Foundry** — creation/building glance.
- **Commons** — shared public space glance.
- **Fellowship** — Round Table / council glance (governance itself is future work;
  0.0.1 stores interest only, with equal standing, contribution-based
  eligibility, council voting, and no crowns or inherited seats as the model).
- **Manor** — the future home environment.

No email is sent unsolicited; no third-party tracking is used anywhere.
Sending real mail still needs: a working `hello@macksie.com` mailbox check,
SMTP credentials in the server environment, and an SPF/DKIM/DMARC review.
