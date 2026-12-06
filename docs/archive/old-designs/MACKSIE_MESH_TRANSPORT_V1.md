# Macksie Mesh — replacing Tailscale with the protocol's own transport

**Status:** design proposal, 2026-08-01.

Question asked: *can the Macksie protocol be a VPN in itself, that doesn't
show your ISP data, and works as its own network when connected?*

Short answer: **it can and should carry its own traffic between your nodes,
and that removes the Tailscale dependency entirely.** It should not try to be
a general-purpose privacy VPN, and the reason is worth understanding before
deciding.

---

## First, the good news

**Tailscale is not part of Macksie.** Verified today: zero references in
`core/src/` or `directory/src/`. The only `100.x` strings in the codebase are
test fixtures. Nextcloud syncs over `https://cloud.macksie.com`, not over
Tailscale either.

So Tailscale is operational convenience for remote administration, not
architecture. Removing it breaks nothing in the protocol. What it currently
does is give nodes a stable address to reach each other across NAT — and
that job does need replacing.

---

## Two different things, often confused

### A. An overlay for Macksie's own traffic

Your nodes find and reach each other, encrypted, wherever they are. Nothing
else on your machine routes through it.

**This is what Macksie needs, and most of it already exists.**

### B. A general-purpose privacy VPN

All your device's traffic — browsing, apps, everything — leaves through
somebody else's internet connection, so your ISP sees only an encrypted
tunnel.

**This is a different product**, and it is worth being blunt about what it
would cost.

---

## Why B is not the next step

To hide your traffic from your ISP, it has to come out somewhere else. That
somewhere is an **exit node**, and exit nodes are not a technical detail:

- Somebody pays for that bandwidth. All of it.
- Somebody's IP address is attached to other people's traffic, with the legal
  exposure that implies.
- Your ISP still sees that you are connected, when, and how much. Encrypted
  volume is still metadata. **A VPN moves who you trust; it does not remove
  trust from the system.**

It also contradicts a decision already made: *Maxwell is only responsible for
keeping macksie.com alive.* Running exit infrastructure is the opposite of
that.

If a privacy VPN is wanted later, it should be its own project with its own
economics — and honestly, Tor and mixnets already occupy that ground better
than a side feature would.

**Everything below is about A.**

---

## What already exists

| Piece | Status |
|---|---|
| Ed25519 device identity | done |
| Signed LAN discovery (Beacon v3) | done — 10 nodes verified today |
| Encrypted relay between nearby nodes | done — `mesh.rs` |
| Rendezvous service | done — `directory/` |
| TLS with certificate pinning | done — `tls.rs` |

Macksie already runs its own network **on a LAN**, with no Directory, no
internet, and no manual addressing. That is not a plan; the readiness sweep
proves it.

## What is missing

Exactly one thing: **two nodes on different networks, both behind NAT,
establishing a direct encrypted connection.** That is the job Tailscale is
currently doing.

The pieces needed:

### 1. Rendezvous — already have it

The Directory already knows each identity's current endpoint. It becomes the
signalling channel for connection setup. No new trusted party.

### 2. NAT traversal (STUN + hole punching)

Each node learns its own public address and port, publishes it to the
Directory, and both sides simultaneously send packets to punch a path open.
This works for the large majority of home connections.

### 3. Relay fallback

Some NATs (symmetric, carrier-grade) defeat hole punching. Those connections
need a relay that forwards **encrypted bytes it cannot read**.

This is the one part that costs someone bandwidth — but far less than a VPN
exit, because it only carries Macksie traffic and only for the minority of
connections that need it. A user's own always-on node can be their own relay.

### 4. Transport encryption

Use **WireGuard** (via `boringtun`, a Rust implementation) rather than
inventing one. It is small, audited, fast, and already the thing Tailscale
itself is built on.

**Keys for the tunnel must be separate from identity keys**, consistent with
the charter rule that already separates Bitcoin keys from identity keys. A
compromised transport key should not be a compromised identity.

---

## Honest properties

What this **does** give:

- Your nodes reach each other from anywhere, encrypted end to end.
- No company in the middle. No account with anyone.
- Works on a LAN with no internet at all, today.
- Your ISP sees encrypted packets to your other machines.

What it **does not** give:

- It does not hide your general browsing from your ISP. Only Macksie traffic
  is in the tunnel.
- It does not hide *that* you are running Macksie, or the volume.
- A relayed connection reveals to the relay operator that two identities are
  talking, and how much — not what. Direct connections avoid this. **Say so
  in the UI rather than implying otherwise.**

That last point is the honest-state rule applied to networking. "Encrypted"
must never be allowed to imply "invisible".

---

## Migration off Tailscale

1. Implement STUN and endpoint publication; keep Tailscale running.
2. Add hole punching; measure how often it succeeds on real connections.
3. Add relay fallback for the rest.
4. Move `public_address` off the `100.x` Tailscale address to the
   Macksie-discovered endpoint.
5. Turn Tailscale off and confirm the readiness sweep still passes across
   two real networks.

Step 5 is the test that matters, and it needs the laptop and phone on a
different network from megadesk to be meaningful.

---

## Where this sits

Below the wallet and below fixing the failing disk. It is architecturally
important and not currently blocking anything — Tailscale works, it is just a
dependency on a company, and the project's whole thesis is not depending on
companies.

Beacon Ward is its natural home in the interface: this is what Beacon is
*for*.
