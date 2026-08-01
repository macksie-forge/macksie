# Project 8 — Beacon Discovery & Mesh

**Window:** coder-8 · **Wave:** 2 · **Depends on:** P1
**Status:** IN PROGRESS — Beacon v3 signed per-node relay ports and reusable
single-host discovery sockets are implemented; normal-host multi-Core sweep
evidence remains pending.

## Mission

Make nodes find each other without typing IP addresses, and make envelopes
flow over the mesh (UDP) when HTTP is down. Deliver Beacon v1 (signed,
expiring, minimally-revealing capability manifests) plus a discovery stack
that degrades gracefully, and a handshake/capability negotiation between
nodes.

## Where to look

- `core/src/mesh.rs` (721 lines; signed UDP broadcast peer discovery already
  works), `core/src/protocol.rs` (envelope types, `NodeManifest`,
  `WardCapability`, `WardStatus`), `core/src/server.rs` `/api/v1/mesh/peers`
  + `/api/v1/protocol/{announce,reconcile,relay,discover,info}`.
- Vision: `docs/MACKSIE_ONE_APP_OS_V1.md` → "Beacon: discovery that degrades
  gracefully" (preference order: paired address → mDNS/DNS-SD → BLE →
  Wi-Fi Aware → bounded UDP → Directory → QR/invitation).
- Specs: `protocol/` directory in-repo (`SYNC.md`, `FEDERATION.md`).

## File ownership

**Yours:** `core/src/mesh.rs`, `core/src/beacon.rs` (new), discovery/rendezvous
side of `directory/` (coordinate with coder-9), `protocol/BEACON.md` (new doc),
mesh tests.
**Not yours:** Kin grants/revocations, outbox, security token logic (P3),
Directory service ownership (P9), Wards.

## The five steps

1. **Beacon v1 manifest.** Small signed, expiring capability manifest:
   rotating unlinkable discovery id, public identity hint only if owner
   permits, supported transports + modules, endpoint candidates, expiry +
   nonce, signature. Rate-limited. (This is already 70% sketched in
   `protocol.rs` — formalize it as `beacon.rs`.)
2. **Discovery stack.** Paired-direct-address → mDNS/DNS-SD → bounded UDP →
   Directory → QR/base32 invitation. Implement the first three rungs now;
   leave BLE/Wi-Fi Aware as stubbed adapters. Graceful degradation at every
   rung; never treat discovery as authentication.
3. **Handshake.** Capability negotiation on first connect; protocol-version
   negotiation; endpoint update. (This is Dame's plan step 2 — it was never
   finished.)
4. **Relay over mesh UDP.** Finish wiring the relay handler into `mesh.rs`
   so envelopes flow over UDP, not only HTTP. Connection recovery; quarantine
   of equivocating peers.
5. **Multi-transport tests.** LAN discovery, Tailscale rendezvous, offline
   reconnect, Beacon rotation/privacy check, QR-code invitation.

## Acceptance

A fresh node is discoverable on the LAN by two independent methods and pairs
without typing an IP. Beacon identity rotates and expires; envelopes deliver
over the mesh while HTTP is down; P3's auth never breaks discovery (coordinate
early).

## Hand to the swarm

P6 boots into discovery from the OS image. P9's Directory is the internet
rung of your stack. P10 tests discovery as part of the interop matrix.
