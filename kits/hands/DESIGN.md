# HANDS — one keyboard and mouse for all your computers, a Macksie desktop kit

**Commission (founder, 2026-12-01):** "build deskflow clone into macksie desktop apps."
One keyboard and mouse on one desk drive all three of his computers — slide the
pointer off the right edge of megadesk and it lands on minidesk; the keyboard
follows it. This sheet is the design, written before the code, at buildable depth.

**Status marks:** **FOUNDER-CANON** (his words/laws), **FACT** (verified on his
machines or cited), **MY-DESIGN** (the coordinator's design, for his red pen).

**License note (FACT + MY-DESIGN):** Deskflow is GPL. Nothing here copies
Deskflow source, protocol bytes, or text. The implementation is original Rust,
written from public protocol *concepts* (a server owns a screen layout; edges
cross; keys and absolute pointer positions travel) and from the published
xdg-desktop-portal / libei specifications. The wire protocol below is our own.


---

## AMENDMENT — 2026-12-01, founder direction: FORK FIRST (supersedes the clean-room plan below)

The founder's standing rule for reused open source: **prefer real forks over
clean-room rewrites wherever the license permits.** This sheet's original-code
plan is therefore superseded for the KVM data plane:

- **Forked:** the KVM engine itself (capture, injection, wire protocol,
  clipboard, screen geometry) is a proper fork of upstream Deskflow —
  license and attribution preserved in-tree, the `upstream` remote tracked,
  Macksie's changes a small delta on top. Canonical home: the Forge
  (locally: a bare repo beside the tree); GitHub is the public mirror,
  pushed when the founder clears it — never a blocker.
- **Still original, and why:** (a) the *trust plane* — pairing his machines
  by their Macksie device keys and seeding Deskflow's trusted-fingerprint
  databases so no fingerprint dialog ever appears between his own
  computers. Upstream has no Macksie identity concept; this is glue, and
  Lane B1's crate (device-key mirroring + mutually-authenticated encrypted
  transport) is exactly its foundation. (b) The desktop-app panel and
  config provisioning — Macksie app code by definition.
- **Superseded:** B1's original input wire protocol and crossing engine
  (proto.rs/engine.rs input frames) — Deskflow's own machinery replaces
  them; the design reasoning in §§2–8 below still records *why* the fork
  behaves as it does on his stack (portal v2 persistence, failure lessons)
  and now reads as the evaluation the fork was chosen from.
- Fork facts (upstream URL, license, base tag, delta list, merge process)
  are recorded in §11 when the fork lane reports.

---

## 1. What stands on his machines today (FACT, verified 2026-12-01)

| Machine | Session | Portal stack | Deskflow | Notes |
|---|---|---|---|---|
| megadesk | KDE Plasma 6.8.3, **Wayland** | xdg-desktop-portal 1.22.1, portal-kde 6.8.3, libei 1.6.0 | 1.26.0 installed | two 1600×900 outputs |
| minidesk | KDE Plasma 6.8.3, **Wayland** | same as megadesk | not installed | user scarlett; desktop app not installed (standalone Core only) |
| tinydesk | XFCE, **X11** (Xorg) | portal present but unused for input | 1.26.0 installed | libXtst present; mirrored 1280×1024 |

- On megadesk's live session bus, `org.freedesktop.portal.InputCapture`
  reports **version 2** and `org.freedesktop.portal.RemoteDesktop` reports
  **version 2** (checked directly, 2026-12-01). V2 is the version with
  session persistence (restore tokens) — see §4.
- `/dev/uinput` is **not** writable by his users on any machine
  (root:input 0660+ACL on the KDE desks, root-only on tinydesk; neither
  maxwell nor scarlett is in `input`). The portal path needs no group change.
- The desktop app (`linux-app`, Tauri) already holds a per-computer
  **ECDSA P-256 device key** in the Secret Service (`src/device_key.rs`,
  committed) and already speaks the Core's device-join protocol. The account's
  devices, with their public keys, are listed by the existing Core road
  `GET /api/v1/accounts/devices`. **Hands rides exactly this trust** — no new
  passwords, no new accounts.
- Deskflow 1.26 (his current tool) asks a consent dialog **on every start**
  on Wayland, because 1.26 predates portal session persistence (Deskflow's
  own fix landed in their 1.27). Removing that click is a headline reason
  this clone exists (FOUNDER-CANON by the commission's framing).

## 2. Shape of the thing (MY-DESIGN)

- **A kit, not Core.** The code lives in its own crate, `kits/hands/`
  (library `macksie-hands` + a small runner binary of the same name). The
  desktop app links the library and hosts the service in-process; the runner
  exists so the service can be proven (and later run) headless, with no
  window open. Core gains **no** new roads in v1.
- **Roles.** One machine is the **hands host** (server): its physical keyboard
  and mouse are the ones being shared; it owns the layout and every crossing
  decision. Every other machine is a **guest** (client): it injects what the
  host sends and reports its screen size. A machine's panel offers both
  roles in plain words; the founder's natural setup is megadesk = host.
- **Layout v1:** a single row of screens, left → right, each screen one
  rectangle (the machine's whole logical desktop — a multi-monitor machine
  is one wide rectangle; the portal reports the full geometry). Order is
  edited in the panel as a list of his computers ("minidesk is to the right
  of megadesk" is the row, shown as words and as a strip of boxes). Crossing
  maps proportionally along the shared edge, in **logical** coordinates
  everywhere (the fractional-scaling trap in §7 is what happens when this
  rule slips).
- **Focus:** the keyboard belongs to whichever screen the pointer is on.
  There is no separate focus switch in v1.
- **Getting control back:** slide back across the edge you came from.
  If the network drops or the guest disconnects mid-crossing, the host
  releases capture at once (dead-man rule, §7). The guest's own panel has a
  plain **Stop** that ends its side immediately.

## 3. Wire protocol (MY-DESIGN, original)

One TCP connection per host↔guest pair, initiated by the host, on the LAN or
tailnet only. Default port **7339** (nothing on his machines uses it; Core is
7331/7332, mesh 47331/47332, Deskflow 24800).

**Handshake (mutual, by device key):**
1. Both sides send `Hello{ name, device_key_id, spki, nonce, ecdh_pub }` —
   `spki` is the machine's Macksie device public key (SPKI base64, the Core's
   own format).
2. Each side checks the other's `spki` against its **trust set** (§5). An
   unknown key is refused, in plain words, on both screens.
3. Each side signs the handshake transcript (both hellos, in order) with its
   device key (ECDSA P-256/SHA-256, DER — the Core's exact signature shape,
   via `device_key.rs`'s own functions) and sends the signature.
4. Session keys: ephemeral ECDH P-256 shared secret → HKDF-SHA256 over the
   transcript hash → two ChaCha20-Poly1305 keys (one per direction). Frames
   are `u32` length + AEAD seal with a counter nonce. All crypto is `ring`
   (already a linux-app dependency).

**Frames after the handshake** (small binary structs, versioned):
`Geometry{w,h}` (guest→host, on connect and on change) · `Enter{x,y}` ·
`Leave` · `Motion{x,y}` (absolute, guest-screen logical coords) ·
`Button{code,down}` · `Axis{axis,discrete,continuous}` ·
`Key{evdev_code,down}` (evdev keycodes end-to-end: native for EI; X11 adds 8;
each frame also carries the keysym for backends that prefer it) ·
`ClipOffer{mime,len}` / `ClipData{bytes}` · `Ping`/`Pong` (latency + liveness,
1 s while crossed, 5 s idle) · `Bye`.

**Event rates:** motion is coalesced — the host sends the newest position at
most every 4 ms; buttons/keys/axis are never coalesced. A crossed session
that misses two pings is torn down (dead-man rule).

## 4. Session backends (FACT-shaped, per machine type)

**Wayland host (capture) — InputCapture portal v2 + libei (receiver).**
`CreateSession2` → `RequestClipboard` (before Start, §6) →
`Start{capabilities: KEYBOARD|POINTER, persist_mode: 2, restore_token?}` →
`ConnectToEIS` → `GetZones` → `SetPointerBarriers` on the outer boundary
edges that have a neighbour in the layout → `Enable`. On `Activated`
(barrier id + cursor position, which may sit *past* the edge — clamp it),
the EI stream (via `reis`, a passive context on the portal fd) carries the
physical devices' events; `start_emulating`'s sequence equals the
`activation_id`, tying stream to activation. While active, events are ours
*instead of* the local desktop's. On return-crossing, on disconnect, or on
any EI error: **`Release` + `Disable` first, questions later** (§7).
Barriers are rebuilt on `ZonesChanged`. Crates: `ashpd` (portal) + `reis`
(EI). Restore tokens are opaque strings — stored verbatim in a 0600 file,
rotated on every Start (they are single-use).

**Wayland guest (injection) — RemoteDesktop portal v2 + libei (sender).**
`CreateSession` → `SelectDevices{KEYBOARD|POINTER, persist_mode: 2,
restore_token?}` → `Start` → `ConnectToEIS` → `reis` sender context; the
compositor's advertised device regions define the absolute coordinate space
— recorded and cross-checked against the guest's logical desktop size.
With a stored token, later starts show **no dialog** (the founder's machines
are already his; the token *is* the standing consent, revocable in Plasma's
Application Permissions). Dialogs appear only on first start, on token
revocation, or if capabilities change.

**X11 host (capture) — x11rb.** XI2 raw motion/button/key events on the root
window for tracking; pointer position from the raw stream + `QueryPointer`.
On an edge hit: `GrabKeyboard` + `GrabPointer` (confined), forward events
from the grab; on return: ungrab and warp the pointer back inside. X11 raw
events alone don't suppress local delivery — the grab is what makes it a
KVM and not a keylogger-shaped listener, and the grab is held **only**
while crossed.

**X11 guest (injection) — x11rb XTest.** `fake_input` for motion (absolute),
buttons, keys (evdev+8), axis as buttons 4–7 / smooth where available.
Geometry from RandR. This is the easy pair and the reference implementation
for the event model.

**Fallback — /dev/uinput: NOT in v1.** It needs a group/udev change (his
hands), grants standing all-or-nothing injection rights to the whole user
session, and has no capture half. If a portal path ever proves impossible
on a machine he owns, the panel will say so in plain words and this sheet's
§8 names the exact one-line fix. Portals first.

## 5. Trust (FOUNDER-CANON shaped)

- A machine only ever talks to machines in its trust set. The trust set is
  the account's device list from the local Core (`GET
  /api/v1/accounts/devices`, `class = "desktop"`, not revoked) when the
  desktop app holds a session — the same list the app's own device-join
  approve/deny face already shows.
- Bootstrap honesty: on a computer that has not joined the account yet, the
  panel says **"Join this computer to your Macksie first"** and offers the
  existing join flow — Hands does not invent a second pairing ritual.
  (For lab proof, the crate accepts a pinned-key file with the same shape;
  that is a test harness door, not a product face.)
- Addresses: the panel pre-fills a peer's address from the mesh peer table /
  Syncthing's live connections when a name matches, and always allows typing
  an address (LAN IP or tailnet name). Connections are outbound from the
  host; guests listen only on the hands port, only on LAN/tailnet
  interfaces, and refuse non-trust-set keys at the handshake.
- Nothing in Hands is reachable from the public internet by design: bind
  addresses are the machine's LAN/tailnet addresses, and the handshake
  refuses unknown keys before any input frame is accepted.

## 6. Clipboard (v1: text)

Text only, following the pointer: when control crosses to a guest, the
host's current text selection goes with it; copying on the guest sends the
new text back on the next crossing (and live, while crossed, on change).
- Wayland: the **Clipboard portal** riding the same sessions —
  `RequestClipboard` before Start on the host's InputCapture session
  (access is valid while the session is active — exactly KVM focus
  semantics) and on the guest's RemoteDesktop session. **Hard rule learned
  from Deskflow's own bug history: a clipboard failure never invalidates
  or tears down the input session.** If `clipboard_enabled` comes back
  false, Hands runs input-only and the panel says "clipboard is off on
  that computer" in plain words.
- X11: XFixes selection-owner notifications + ICCCM selection requests
  via x11rb; Hands owns `CLIPBOARD` on the guest while it is the active
  screen.
- Size cap 1 MiB of text in v1; images/files are out (§8).

## 7. Failure lessons designed-in (from Deskflow's public bug history)

1. **EI disconnect ⇒ portal Release/Disable, synchronously.** A severed EI
   stream that leaves the capture session armed freezes the host's input.
2. **Portal frontend death (KDE bug 523515):** if xdg-desktop-portal dies
   mid-capture, KWin may keep diverting input into the dead channel. Hands
   watches its D-Bus connection; on portal disappearance it attempts
   Release on reconnect and the proof plan includes killing the portal
   mid-crossing to see what his stack actually does. The standing recovery
   (Meta+Shift+Escape) is printed in the panel's help words.
3. **Logical coordinates only.** Capture positions, EIS regions, and X11
   geometry are all kept in logical pixels; a mismatch between an EIS
   region's size and the logical output size is logged loudly (the
   "bouncing cursor" bug).
4. **Activation cursor positions can be outside the zones** (fast flicks) —
   always clamp into the virtual layout before mapping.
5. **Restore tokens are opaque** — never parse, never validate shape;
   store verbatim, rotate every Start, keep in a 0600 file.
6. **Sunshine coexistence:** Sunshine injects its own virtual input on the
   host while a game streams. Hands never grabs anything while the pointer
   is not crossing an edge, and a fullscreen Moonlight/Sunshine session
   confines the pointer itself, so crossings can't trigger mid-game. The
   proof plan streams Moonlight with Hands armed and reports what happens
   at the edges; if they fight, v1 ships with a plain-words "Hands pauses
   while a game is streaming" gate driven by pointer confinement, not by
   detecting Sunshine.

## 8. Out of v1 (named, not forgotten)

- Multi-row / stacked layouts (v1 is one row); per-monitor crossing inside
  one machine (a machine is one rectangle in v1).
- Clipboard images/files; drag-and-drop across screens; touch input.
- Windows/macOS guests. Audio. Lock-screen input (portals forbid it —
  correct behaviour, not a gap).
- /dev/uinput fallback (see §4) — the unblocking one-liner, if ever
  needed on a KDE desk, is `sudo usermod -aG input <user>` + re-login;
  it is **not** needed for the portal path and is not requested.
- Replacing his installed Deskflow — the clone proves itself alongside;
  removal is his call, later (standing order).

## 9. Where it lives in the app

- Panel: a new section **"Share keyboard and mouse"** inside the existing
  **Sync face** (`#/sync` in `linux-app/dist/app.js`) — already the
  per-machine devices face (Syncthing, backup, mesh peers). Plain words
  throughout: on/off for "Let my other computers be driven from here"
  (host) and "Let this computer be driven" (guest), the row of computers
  in order (move left/right buttons), per-computer address, clipboard
  on/off, and a status line that says what is happening right now
  ("Your mouse is on minidesk", "Waiting for megadesk").
- Service: a `hands` module hosted in the app process following the
  embedded-Core pattern (spawned in `setup()`, stopped on quit), with
  commands `hands_status`, `hands_set_config`, `hands_start`, `hands_stop`
  appended to the existing handler list. Settings rest in
  `~/.config/macksie/hands.json` (0600; holds layout, roles, addresses,
  clipboard choice, restore tokens) — the app's own state dir, beside
  `device.json`.
- The same crate builds the `macksie-hands` runner: identical service,
  terminal status output, for headless proof on machines where the desktop
  app itself is not installed yet (minidesk today).

## 10. Proof bar (what "works" means, on his real machines)

1. megadesk → minidesk (Wayland→Wayland): slide off megadesk's right edge,
   pointer appears on minidesk's left; type a known sentence into a file
   on minidesk; slide back. Screenshots + the file's contents are evidence.
2. megadesk → tinydesk (Wayland→X11): same walk, XTest guest.
3. Clipboard: copy text on megadesk, cross, paste on the guest (into the
   same evidence file); and back.
4. Latency: protocol ping numbers while crossed, reported plainly.
5. No-dialog second start: stop and restart the service on a Wayland
   machine — no consent dialog (restore token worked), or the report says
   exactly which dialog appeared and why.
6. Portal-death drill on megadesk: kill xdg-desktop-portal mid-crossing;
   input must come back (by our recovery or by Meta+Shift+Escape — either
   way, the observed behaviour goes in the report, not a hope).
7. Sunshine: Moonlight stream to megadesk with Hands armed — stream
   unaffected; no surprise crossings while the pointer is game-confined.
8. Deskflow untouched throughout: his installed Deskflow still works
   exactly as before (the clone binds a different port and its own
   config; nothing of Deskflow's is read or written).

*Sources: xdg-desktop-portal InputCapture / RemoteDesktop / Clipboard spec
pages (flatpak.github.io/xdg-desktop-portal); ashpd 0.13 docs & source;
reis 0.7 docs; x11rb docs (xtest/xinput/xfixes); Deskflow discussions
#7499, issues #8032/#8869/#8031, PRs #9415/#10124/#8503, release notes
1.27.0; KDE bug 523515 — full citations in the research lane's report,
2026-12-01.*

## 11. Fork facts (fork lane report, 2026-12-01)

- Upstream: https://github.com/deskflow/deskflow
- Base tag: v1.27.0 — tag object 90376dfaba2c28dd61c5d4453ae5641c6edec5a3, peeled commit 081f6478e654a112168879e67a41ce7d7e4ae3af ("Release: 1.27.0", 2026-10-01)
- Fork branch: `macksie`, created from tag v1.27.0 in /mnt/STORAGE/Macksie/deskflow
- Bare canonical repo (origin): /mnt/STORAGE/Macksie/deskflow.git — holds `macksie`, `master`, and tag `v1.27.0` (verified by `git ls-remote`, 2026-12-01)
- Remotes: `origin` = the bare repo above; `upstream` = https://github.com/deskflow/deskflow (tracked for fetch)
- License: GPL-2.0-only for the engine (root `LICENSE` = GPL v2, June 1991), with `LICENSES/` holding GPL-2.0-only, LGPL-2.1-only, MIT, and LicenseRef-OpenSSL-Exception texts, and per-path SPDX assignments in `REUSE.toml` (MIT for docs/config, LGPL-2.1-only for KDE Breeze icons, GPL-2.0-only WITH OpenSSL exception for GUI .ui files). License and attribution stay in-tree.
- Delta in the fork today: none in code — only `MACKSIE-FORK.md` at the repo root (commit fe49b734f4a039d64201b2111808ef09ac2091c5 on `macksie`). Trust-plane glue, the desktop-app panel, and config provisioning live outside the fork, in Macksie app/crate code.
- Proposed fork name (in MACKSIE-FORK.md, marked PROPOSED): HANDS — same name as the kit.
- Date: 2026-12-01. His installed Fedora Deskflow 1.26 was not touched.
