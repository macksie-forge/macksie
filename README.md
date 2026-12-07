# Macksie — maxwell.macksie 0.2.0 · IT HAS BEGUN

The simplest beautiful entrance: black and deep charcoal, minimal
retrofuturistic atmosphere, blue / amber / green accents, no navigation
header, no dashboard, no deck, no crown, no fake statistics.

**Opening:** MACKSIE — *Do no evil.* — Welcome. Choose your own adventure.
Three equal, freely chosen identities: **KNIGHT · DAME · TROLL**
(Troll carries the strongest public anonymity defaults; identities are
never tied to sex or gender.)

**After choosing:** IT HAS BEGUN. Earn your place at the Round Table —
(1) Join the mailing list, (2) Request Fellowship membership,
(3) Explore as a guest (enters the existing Macksie world, untouched).

The Round Table is Macksie's human governance council: equal standing,
membership never automatic, contribution can establish eligibility for
consideration, admission by the council's voting rules, no crowns and no
inherited seats. 0.0.1 records interest only — it never claims anyone is
a member.

## Run locally

```sh
cd ~/macksie-landing
node server.js        # http://127.0.0.1:4173
npm test
```

Exact start command above; open http://127.0.0.1:4173 in a browser.
The Manor is retired: `/realm.html` answers the honest 404 by ruling (pinned in test/world.test.js). Accounts, words, questions and threads live in the API (`/api/v1/…`) and the app.
Zero dependencies, no build step (Node >= 20). Env: see `.env.example`.
Mail: without `SMTP_HOST`, mail simulates into `data/outbox/`; with it,
transactional mail really sends (STARTTLS, AUTH, DKIM) — runbook:
[docs/MAIL-REAL.md](docs/MAIL-REAL.md). Automated campaigns stay off.
API: see [API.md](API.md) (`POST /api/v1/signup`, double opt-in, token
unsubscribe, rate limiting, honeypot, records saved before any email).

## Production (macksie.com)

Runs on OVH as user service `macksie-entrance` in front of the existing
Rust server: the entrance owns `/`, its assets and `/api/*`; every other
path proxies to the Rust world on `127.0.0.1:8083`, which keeps all
accounts and data. Signup records live only in
`~/macksie-entrance/data/` on OVH. Rollback: stop `macksie-entrance`,
restore `MACKSIE_BIND=127.0.0.1:8081` in the `macksie` unit, restart it.

Mail: no external email service is configured yet, so confirmations queue
to `data/outbox/*.eml` honestly instead of pretending to send. Before real
sending: verify the `hello@macksie.com` mailbox, set `SMTP_*` env, check
SPF/DKIM/DMARC, run one external subscribe → confirm round trip.
