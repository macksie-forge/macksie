# Security Hardening Notes — 2026-08-01

**Author:** Qwen
**Status:** Proposed, not applied (live service restart required)

## What shipped today (already applied)

1. **Auth rate-limit** (commit `5bf93fc`):
   - 10 failures per 60-second sliding window
   - Returns 429 + `Retry-After` after threshold
   - `record_success()` resets counter
   - 6 tests covering all behaviors (commit `50857b8`)

2. **Filesystem perm tightening** (applied manually, not in git):
   - `~/.config/macksie/vault_files/` 755 → 700 (user uploads)
   - `~/.config/macksie/kin/` 755 → 700 (grants + revocations)
   - `~/.config/macksie/tls/` 755 → 700 (TLS key material)
   - `~/macksie/.macksie/` 755 → 700 (Dame state)
   - These directories were created before the code was hardened;
     `paths::ensure_private_state_dir()` now does 700 at creation.

## Code audit — already solid

- `core/src/paths.rs::write_private_file` → 0600 on every sensitive file
- `core/src/paths.rs::write_private_file_atomic` → 0600 via rename
- `core/src/paths.rs::ensure_private_state_dir` → 0700 on state dir
- All sensitive writers (auth.rs, identity.rs, config.rs, kin.rs,
  harp.rs, melee.rs, outbox.rs, mesh.rs) route through these helpers.
- `os/images/acceptance_sign_key.pem` is gitignored (never tracked).
- `~/.config/macksie/` and every `*.json` inside are 0600/0700.

## Proposed systemd hardening (not applied)

Current unit:
```ini
[Unit]
Description=Macksie Core Personal Network Service
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
ExecStart=%h/.local/bin/macksie-core
Restart=on-failure
RestartSec=2

[Install]
WantedBy=default.target
```

Proposed additions to `[Service]`:
```ini
# Defense-in-depth sandboxing
PrivateTmp=true
NoNewPrivileges=true
ProtectSystem=strict
ReadWritePaths=%h/.config/macksie %h/.local/share/macksie
ProtectKernelTunables=true
ProtectKernelModules=true
ProtectControlGroups=true
RestrictRealtime=true
RestrictSUIDSGID=true
MemoryDenyWriteExecute=true
LockPersonality=true
SystemCallArchitectures=native
```

**Trade-offs:**
- `ProtectHome=true` would block access to `~/macksie/` and `~/.config/macksie/`,
  so use `ReadWritePaths=` explicitly.
- `PrivateNetwork=true` would break LAN federation and mesh — leave out.
- `RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX` blocks raw sockets but
  may break UDP mesh; test before applying.
- `CapabilityBoundingSet=~CAP_NET_BIND_SERVICE` not needed (ports > 1024).

Apply with:
```bash
systemctl --user daemon-reload
systemctl --user restart macksie-core.service
```

## Residual risks (accepted)

- `keys.json` is 0600 but plaintext on disk — full-disk encryption (LUKS)
  is the proper mitigation. Not Macksie's responsibility.
- `core.json.bak-20260730202515` (130 bytes, pre-identity-neutral) —
  safe to delete but left alone per "preserve existing work" rule.
- `directory.json.lab-pollution-backup-20260801` — lab artifact,
  safe to delete but left for Maxwell to decide.

## Closed — H-02: bearer token no longer served to unauthenticated callers

**Was:** `GET /` on the local listener is auth-exempt, and the response
injected `window.MACKSIE_AUTH_TOKEN` into the dashboard page. Any process on
the host that could reach `127.0.0.1:7331` could read the response and take
the token — a different local Unix user, a background process, or anything
that got there first. Same-origin policy protects that value from a
cross-origin *page*; it protects nothing from a peer process.

**Now:** `core/src/routes/system.rs::local_root` renders the dashboard with
no token. The desktop application was already authenticating through the
Tauri `core_request` command (`linux-app/src/main.rs`), which reads
`<state-dir>/auth-token` at 0600 in Rust and attaches the bearer header
itself — the token never crosses into JavaScript — so no client change was
needed.

**Development access:** `macksie-core --dev-dashboard` mints a single-use
launch token, prints it as a URL, and expires it after 120 seconds.
`GET /?dev=<token>` redeems it exactly once. `AuthState::enable_dev_dashboard`
refuses unless `cfg!(debug_assertions)`, so a release binary cannot mint one
and therefore cannot serve a token to a page.

**Covered by:** `core/tests/http_token_bootstrap.rs` (7 tests), plus the
inverted assertions in `core/tests/http_auth.rs` and
`core/tests/http_health.rs`.

## Closed — H-02 follow-up: the desktop app no longer trusts a TCP guess

**Was:** `core_already_running()` did a bare TCP connect to
`127.0.0.1:7331` and, if anything answered, reused it as Core;
`core_json_request` then sent the real bearer token in an `Authorization`
header to that socket. Any local process that bound the port before the
desktop application started collected the token on the first request.
Nothing authenticated the *server* to the client.

**Now:** Core opens a second listener on `<state-dir>/macksie-core.sock`
(`core/src/socket.rs`), created at 0600 inside the already-0700 state
directory. Every accepted connection is gated on kernel-attested peer
credentials and refused with 403 unless the peer uid owns the socket
(`server.rs::require_owner_uid`). The bearer token and the rate limit still
apply on top — the socket narrows *who may knock*, it does not replace
authentication.

The desktop application picks its transport per request
(`linux-app/src/transport.rs`): the first candidate socket that exists, is
a socket, is mode 0600, and is owned by this uid. Anything else is refused
with a message naming the fault. TCP is reachable only with
`MACKSIE_FORCE_TCP=1`; there is no implicit fallback, so an impostor on the
port gets an honest error instead of the token.

**Why a socket rather than the challenge/response originally proposed:**
that design had the client HMAC a server-supplied nonce with the token.
It proves the *client* holds the token — which the bearer header already
proves — and tells the client nothing about the server, so an impostor
could answer "valid" and collect the token on the next request. A socket
makes the question moot: identity is a property of the channel, attested
by the kernel, and an impostor cannot create the node at all.

**No `unsafe`, no `libc`:** tokio's `UnixStream::peer_cred` wraps
`SO_PEERCRED`, and the app reads its own uid from `stat(/proc/self)`.

**Covered by:** `core/tests/http_socket.rs` (5), `core/src/socket.rs` unit
tests (2), and `linux-app/src/transport.rs` unit tests (7).

**Residual:** `core_already_running()` still probes TCP to decide whether to
start an embedded Core. A squatter on the port can therefore stop the app
from starting its own Core — but the result is a missing socket and an
honest error, not a leaked token. Worth switching to a socket-presence
check; not urgent.

## M-02 — Hostile-LAN audit (PARTIAL, 2026-08-01)

The LAN listener carries 30 route registrations across 8 modules. It sits
behind no bearer token by design: federation and pairing authenticate by
Ed25519 signature and short-lived code. Every route therefore has to hold on
its own against a peer that can send packets to the port.

**Global properties (verified):**

- **Rate limiting** — `core/src/rate_limit.rs`. Per `(source IP, class)`,
  60-second window, capped at 4096 tracked sources. Classes and allowances:
  `Pairing` 20, `Upload` 30, `Federation` 120, `General` 240.
  `classify_path` assigns a class to *every* path, so **no LAN route is
  `unbounded`**.
- **Body cap** — `DefaultBodyLimit::max(70 MiB)` on the whole LAN router
  (`server.rs::build_lan_router`). No per-route override exists, so every
  row's max-body is 70 MiB.

### Audited routes

| Route | Data class | Rate class | Replay protection | Evidence |
|---|---|---|---|---|
| `GET /` | public | General | n/a (no state) | `system.rs::lan_root`, serves LAN page, no token (H-02) |
| `GET /api/v1/health` | public | General | n/a | `system.rs::health` |
| `POST /api/v1/sync/pull` | signed | General | nonce (sig cache + freshness) | `sanctuary.rs:93` |
| `POST /api/v1/files/list` | signed | General | nonce | `files.rs::accept_signed_request:256` |
| `POST /api/v1/files/upload` | signed | Upload | nonce | same |
| `POST /api/v1/files/download` | signed | General | nonce | same |
| `POST /api/v1/melee/sessions/announce` | signed | General | nonce | `melee.rs::accept_signed_request:198` |
| `POST /api/v1/melee/sessions/list` | signed | General | nonce | same |
| `POST /api/v1/federation/kin/grants` | signed | Federation | nonce (`grant_id` uniqueness, permanent) | `kin.rs::accept_grant:465` |
| `POST /api/v1/federation/kin/revocations` | signed | Federation | nonce (`revocation_id` uniqueness) | `kin.rs::accept_revocation:521` |
| `POST /api/v1/federation/send` | paired | Federation | signature-only | `com.rs:411` — sender must be a trusted paired device |
| `GET /api/v1/plaza/topics` | public | General | n/a (read-only) | `plaza.rs:49` |
| `GET /api/v1/plaza/topics/{id}/posts` | public | General | n/a | `plaza.rs:51` |
| `GET /api/v1/plaza/posts/{id}/comments` | public | General | n/a | `plaza.rs:55` |
| `POST /api/v1/pic/albums/read` | signed | General | timestamp (5 min) | `pic.rs:181` |
| `POST /api/v1/pic/albums/read-kin` | signed | General | timestamp (5 min) | `pic.rs:212` |

**Grant resurrection — checked, does not occur.** Revocation keeps the grant
in `grants` and adds its ID to `revoked_grants`; a replayed grant is refused
with "Kin grant ID already exists", and `authorize` consults `revoked_grants`.
A captured grant cannot be replayed to undo a revocation.

### Finding: `POST /api/v1/protocol/relay` is an unauthenticated fan-out

`protocol.rs:241` → `mesh.rs::process_relay_envelope:165`. Any LAN peer can
post an envelope that is not addressed to this Core, and this Core will then
send it to **every** peer in its mesh table — one inbound request becomes N
outbound HTTP requests, each with a 3-second timeout. The inbound envelope's
signature is not verified before forwarding, and there is no seen-envelope
cache at this hop.

Loops are bounded: `build_relay` refuses once the TTL is spent or this node
is already in the trace. So this is amplification and resource abuse, not
infinite recursion. At the `General` allowance of 240/minute per source, one
peer can drive 240·N outbound requests per minute.

**Not fixed — needs a decision that is not mine to make.** The contained fix
is an envelope-ID dedupe cache plus moving relay into a stricter rate class,
but whether an unauthenticated peer should be able to use this Core as a
relay *at all* is a protocol question (`protocol/RELAY.md`), and the mesh
design may intend exactly this for store-and-forward. Flagged, not improvised.

### Not yet audited (14 of 30 routes)

`GET /api/v1/pairing/info`, `GET /api/v1/pairing/challenge/{code}`,
`POST /api/v1/pairing/approve`, `POST /api/v1/messages`,
`POST /api/v1/federation/messages`, the four remaining Kin federation routes
(`proposals`, `responses`, `endings`, `pull`),
`GET /api/v1/plaza/troll-score/{identity}`,
`GET /api/v1/protocol/announce`, `POST /api/v1/protocol/reconcile`,
`GET /api/v1/protocol/info`.

The Kin four almost certainly follow the same Directory-resolved-key pattern
as `grants` and `revocations`, but that was not read, so it is not claimed.
`plaza/troll-score/{identity}` is worth a close look: it appears to return a
moderation score for an arbitrary identity to an unauthenticated LAN peer,
which would be metadata disclosure of the kind §3.4 of the plan is about.

`GET /api/v1/pairing/info` is the route §3.4 already flags as revealing
identity metadata before trust; it is that task's subject, not this one's.

## Not yet addressed


- **No LAN auth middleware** (from AGENTS.md "MEDIUM"): LAN router is
  deliberately unauthenticated because federation + pairing use signatures
  and short codes. This is a design choice, not a gap.
- **No HTTP rate-limit on the LAN listener**: a hostile LAN peer could
  flood requests. Low priority — Ed25519 verification is fast and a
  hostile LAN peer is already a bigger problem than rate-limiting helps.
- **`/api/v1/com/key/{identity}` is not Kin-gated** (flagged by
  verification subagent, see `docs/GEMINI_SPEC_VERIFICATION.md`):
  Spec (COM.md §2.2) claims `com.key.read` capability is required, but
  `core/src/routes/com.rs:96` does `key_exchange.lookup(&identity)`
  with no capability check. Any bearer-token holder can enumerate keys
  for any identity. Proper fix requires threading caller identity into
  the handler and checking for an accepted grant from that identity to
  the target with `com.key.read` capability. Medium-risk gap — keys
  are intended to be shared (that's the point of key exchange), so the
  confidentiality impact is bounded; but enumeration lets an attacker
  learn which identities have published exchange keys.
