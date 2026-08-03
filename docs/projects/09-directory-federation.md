# Project 9 — Directory, Federation & Public Infrastructure

**Window:** coder-9 · **Wave:** 1 · **Depends on:** P1 (to run locally)
**Status:** PENDING

## Mission

Make the network real beyond one machine: a live Directory rendezvous service,
hardened cross-identity federation, public routing + certs for the family
sites, Forgejo mail, automated deploys, and a public repo + docs for the
release.

## Where to look

- `directory/` — Rust rendezvous service (Cargo.toml, `src/registry.rs`,
  `src/server.rs`, Dockerfile, compose.yaml) — exists but not yet wired
  end-to-end into federation.
- `core/src/federation.rs` — cross-identity relay (kin + messages), resolves
  keys via the Directory.
- `deploy/` — forgejo (git.macksie.com), git-gateway, homepage; `scripts/`
  deploy-*.sh; live sites at `web/maxwell-profile`, `web/scarlett-profile`,
  `web/macksie-home`.
- Remote host `macksie-server` (192.168.1.10, Ubuntu; ssh alias `macksie-server`)
  runs nginx-proxy-manager (80/443/81), Forgejo, Tailscale. Test VMs:
  `macksie-scarlett-test`, `macksie-trinity-test` (libvirt on megadesk, currently
  off).
- Docs: `docs/GIT_ROUTING_V1.md`, `docs/PUBLIC_CODE_RELEASE.md`,
  `protocol/FEDERATION.md`, `protocol/SYNC.md`.

## File ownership

**Yours:** `directory/`, `deploy/`, web deploy scripts + DNS/cert/Forgejo
config on `macksie-server`, `scripts/deploy-*`, public docs/repo prep.
**Not yours:** `core/` authorization logic (consume the HTTP API only),
`core/src/mesh.rs` (P8), Wards, `os/` (P6).

## The five steps

1. **Directory rendezvous live.** Signed announcements, identity hints +
   endpoint candidates, no Kin graph, no message content, rate-limited,
   DDoS-tolerant. Deploy via `scripts/deploy-directory.sh`.
2. **Federation hardening.** Relay envelopes (com, kin, beacon) with quotas,
   spam bounds, backoff; delay-tolerant delivery; integration tests across the
   three real nodes (maxwell / scarlett / trinity). Bring up the two test VMs
   (`virsh -c qemu:///system start macksie-scarlett-test macksie-trinity-test`)
   and wire them into the mesh.
3. **Public surface.** Route `scarlett.macksie.com` through nginx-proxy-manager
   with a real cert; DNS records; Forgejo outbound mail for signup/recovery/
   2FA on `git.macksie.com`.
4. **Deploy matrix + monitoring.** Automate maxwell-profile, scarlett-profile,
   macksie-home, directory deploys; health checks; access logs; alert on
   outage.
5. **Public repo + docs.** Mirror `maxwell/macksie` on `git.macksie.com`;
   license, contribution guide, public project docs; verify no secrets remain
   in the repo before closing.

## Acceptance

A fresh identity can find and reach another identity through the Directory
without a shared server. scarlett.macksie.com is public with a valid cert.
Forgejo mail works (signup/recovery/2FA). All deploys are scripted. No secrets
in the repo.

## Hand to the swarm

P8 uses your Directory as the internet discovery rung. P10's interop lab runs
against your deployed nodes + Directory. P6's OS image needs the public node
addresses your infra provides.
