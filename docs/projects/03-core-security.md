# Project 3 — Core Security Hardening

**Window:** coder-3 · **Wave:** 2 · **Depends on:** P1 route split, P2 Kin surface
**Status:** IMPLEMENTED IN SOURCE; RUNTIME REVIEW OPEN — local bearer auth,
DNS-rebinding Host defense, private file modes, LAN write/topology closure,
rate limiting, pinned TLS, encrypted key envelope v3, hardened services, and
threat-model documentation are implemented. Normal-host TLS, platform key
provider instrumentation, and independent review remain release gates.

## Mission

Close the known gaps so the protocol is safe to run on the open internet and
on family hardware: no unauthenticated writes on either listener, no
plaintext keys at rest, hardened filesystem + service, TLS between nodes,
and a documented threat model. Fail closed everywhere.

## Where to look

- `docs/MACKSIE_BRIEFING_FOR_CLAUDE.md` (hard constraints), `docs/KIN_APP_V1.md`
  (three-permission rule), `docs/MACKSIE_ONE_APP_OS_V1.md` (recovery/keys),
  `core/src/config.rs`, `core/src/main.rs`, `core/src/server.rs` (after P1),
  `core/src/crypto.rs`, `deploy/macksie-core.service`.
- Known issues to fix (from the 2026-07-30 review): no auth on 127.0.0.1:7331;
  LAN router exposes unauthenticated pairing/approve/messages/federation;
  no TLS; plaintext `keys.json`; config dir 755; `core.json.bak-*` at 644;
  `RUST_BACKTRACE=1` in the service.

## File ownership

**Yours:** `core/src/auth.rs` (new), `core/src/config.rs`, `core/src/main.rs`,
auth middleware registration, config/state file layout
(`~/.config/macksie/`), `deploy/macksie-core.service`, `docs/SECURITY.md`.
**Not yours:** Kin/outbox semantics, Ward feature logic, mesh transport,
Android/desktop UI.

## The five steps

1. **Local API auth.** Bearer token generated first run, stored 0600 in
   `core.json`, required for writes on 127.0.0.1:7331, rotatable via CLI
   (`macksie-core token rotate`). Fail closed; health/read endpoints stay
   open where safe.
2. **LAN/Tailscale middleware.** Anonymous reads only where safe; all writes
   require token or signed device proof. Rate limits. No unauthenticated
   pairing/approve/message/federation on 7332. Keep mesh/UDP discovery
   working (P8).
3. **TLS for node interop.** rustls; self-signed + fingerprint pinning for LAN
   peers; optional real certs for internet peers. Encrypt `keys.json` at rest:
   OS keyring where available, passphrase-protected (`age`) otherwise, with a
   documented export/import path for recovery.
4. **Filesystem + service hardening.** `chmod 700 ~/.config/macksie`, 600 on
   every JSON, remove `core.json.bak-*`, drop `RUST_BACKTRACE=1`, add
   `ProtectSystem`/`PrivateTmp`/`NoNewPrivileges`/`ProtectHome` to the unit.
5. **Audit + tests.** Auth bypass attempts, token rotation, tampered state,
   replay, and a proof that storage vs access vs recovery permission buckets
   never collapse. Write `docs/SECURITY.md` with the threat model and a
   findings list (zero HIGH required at the end).

## Acceptance

No unauthenticated write reaches any route on either listener. `keys.json`
unreadable without passphrase/keyring. `SECURITY.md` documents the model and
lists zero HIGH findings. Existing tests (incl. P2's) still pass.

## Hand to the swarm

P7's recovery plane depends on your key-handling + guardian authorization.
P6's OS image adopts your hardened unit. P10's launch gate requires your
sign-off. Keep mesh discovery (P8) unbroken — coordinate with coder-8.
