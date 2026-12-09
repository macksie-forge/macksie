# HANDS — INTEGRATION: Deskflow fork data plane + B1 trust-crate seeding

**What this sheet is:** the verified data-plane facts for the Deskflow
fork (DESIGN.md amendment: the fork is the KVM engine; B1 is the trust
plane) and the concrete plan for seeding Deskflow's trusted-fingerprint
databases from Macksie device trust, so his own machines never prompt
each other. Design and verified facts only — nothing here was paired,
launched, or dialog-tested. Written 2026-12-01.

**Sources, all read in-tree:** Deskflow source at
`/mnt/STORAGE/Macksie/deskflow` (CMake version 1.27.0, HEAD
`554230c8f`, branch state "continuous"); the B1 crate at
`kits/hands/` in this repo; `linux-app/src/device_key.rs`;
`core/src/accounts.rs` + `core/src/routes/accounts.rs`. Machine facts
from DESIGN §1, spot-checked on megadesk by `rpm -q` (see §2 note).

---

## 1. How Deskflow 1.27 moves input, per session type (FACT, from source)

### 1.1 Wayland — one class pair for both roles

`ServerApp::createComputer()` / `ClientApp::createComputer()`
(`src/lib/deskflow/ServerApp.cpp`, `ClientApp.cpp`) pick the platform
computer by session: `deskflow::platform::isWayland()` →
`EiComputer(isPrimary, events, usePortal=true)`; otherwise X11 →
`XWindowsComputer`. There is no separate "Wayland server class" and
"Wayland client class" — `EiComputer` (`src/lib/platform/EiComputer.cpp`)
is both, split by `isPrimary`:

- **Host / capture (primary):** `EiComputer(true)` constructs
  `PortalInputCapture` (`src/lib/platform/PortalInputCapture.cpp`,
  libportal `XdpPortal` / `XdpInputCaptureSession`).
  `PortalInputCapture::initSession()` branches on the portal's own
  InputCapture version (`xdp_portal_get_input_capture_version_sync`):
  - version 0/1 → legacy `xdp_portal_create_input_capture_session`
    (capabilities KEYBOARD|POINTER), **no persistence, no restore
    token** — this is the 1.26-era behaviour shape: consent dialog
    on every start.
  - version ≥2 → `xdp_portal_create_input_capture_session2_sync`,
    then, in order: `xdp_session_request_clipboard` (clipboard rides
    this session), `xdp_input_capture_session_set_session_persistence
    (…, XDP_INPUT_CAPTURE_SESSION_PERSISTENCE_PERSISTENT)`,
    `xdp_input_capture_session_set_restore_token(…)` with the token
    read from Settings key `server/xdpRestoreToken`, then
    `xdp_input_capture_session_start(…, KEYBOARD|POINTER)`.
    On start-finish, the *new* token
    (`xdp_input_capture_session_get_restore_token`) is written back
    to the same Settings key — tokens rotate every start, exactly
    the single-use pattern DESIGN §7.5 describes.
  After start: `setupSession()` → zones →
  `xdp_input_capture_session_set_pointer_barriers` for the layout
  edges → `enable()`. `Activated` / `Deactivated` / `ZonesChanged`
  signals drive crossing; on activation the session's EIS fd is
  handed to `EiComputer`, which runs **libei in receiver mode**
  (`ei_new_receiver`, `ei_setup_backend_fd`) and consumes the
  physical devices' events (motion, button, scroll, keyboard via
  `ei_event_*` getters in `EiComputer::handleEvent`-family code).
- **Guest / injection (secondary):** `EiComputer(false)` constructs
  `PortalRemoteDesktop` (`src/lib/platform/PortalRemoteDesktop.cpp`).
  `initSession()` calls `xdp_portal_create_remote_desktop_session_full
  (…, XDP_DEVICE_POINTER|XDP_DEVICE_KEYBOARD, XDP_OUTPUT_NONE,
  XDP_CURSOR_MODE_HIDDEN, XDP_PERSIST_MODE_PERSISTENT,
  restoreToken)` with the token from Settings key
  `client/xdpRestoreToken`. On session start
  (`handleSessionStarted`): the rotated token from
  `xdp_session_get_restore_token` is saved back to Settings, then
  `xdp_session_connect_to_eis(session)` — the code comments this
  itself: *"ConnectToEIS requires version 2 of the
  xdg-desktop-portal (and the same version in the impl.portal)"* —
  and the fd goes to `EiComputer`, which runs **libei in sender
  mode** (`ei_new_sender`) and injects with
  `ei_device_pointer_motion_absolute`, `ei_device_button_button`,
  `ei_device_keyboard_key`, `ei_device_scroll_discrete`, framed by
  `ei_device_frame`, under `ei_device_start_emulating(sequence)`.
  Clipboard rides this session too (`PortalClipboard`,
  `xdp_session_request_clipboard` before start). One sharp edge,
  in source: if the started session reports clipboard *not*
  enabled, the code **discards the restore token once** and
  reconnects to force a fresh consent (`client/xdpClipboardRetried`
  guard against looping) — a first-start dialog can therefore be
  about clipboard, not input, and a token can be thrown away by
  design. Compare DESIGN §6's hard rule (clipboard failure must
  never tear down input): upstream 1.27 does tear down and retry
  the *session* once for clipboard; the fork delta should watch
  this (see §5, step 6).
- **Restore tokens live in Deskflow's state file, not its config:**
  both `client/xdpRestoreToken` and `server/xdpRestoreToken` are in
  `Settings::m_stateKeys` (`src/lib/common/Settings.h/.cpp`), so
  `Settings::setValue` routes them to the QSettings *state* file —
  on megadesk: `~/.local/state/Deskflow.state` (INI), while the
  main config is `~/.config/Deskflow/Deskflow.conf`. The Hands
  panel must not expect tokens in `Deskflow.conf`, and must never
  write them itself — Deskflow owns and rotates them.

### 1.2 X11 — XWindowsComputer for both roles

`XWindowsComputer` (`src/lib/platform/XWindowsComputer.cpp`,
primary = server side, secondary = client side):

- **Capture (primary):** XInput2 raw events — `selectXIRawMotion()`
  does `XISelectEvents` on the root window for `XI_RawMotion` +
  `XI_RawKeyRelease` (XIAllMasterDevices), plus ordinary X event
  selection on its window; when the pointer crosses,
  `grabMouseAndKeyboard()` takes `XGrabKeyboard` + `XGrabPointer`
  (confined to its window) so local delivery stops — the grab is
  what suppresses the local desktop, exactly as DESIGN §4 says.
  **No XRecord anywhere in the tree** (grep-verified): capture is
  XI2-raw + grabs, not XRecord.
- **Injection (secondary):** the XTest extension, hard-required at
  build (`#error The XTest extension is required` if absent):
  `fakeInputBegin/End`, `XTestFakeMotionEvent` (absolute),
  `XTestFakeRelativeMotionEvent`, `XTestFakeButtonEvent`,
  `XTestFakeKeyEvent`; `XTestGrabControl` at init. Geometry via
  the X screen / RandR-backed code in the same class. Clipboard is
  the classic X selection machinery (`XWindowsClipboard`).

### 1.3 Build-time version floors (CMake, FACT)

Top-level `CMakeLists.txt`: `REQUIRED_LIBEI_VERSION 1.3`,
`REQUIRED_LIBPORTAL_VERSION 0.9.1`, Qt 6.7, OpenSSL 3.0.
`src/lib/platform/CMakeLists.txt` probes libportal symbols:
`xdp_input_capture_session_get_restore_token` →
`HAVE_LIBPORTAL_INPUTCAPTURE_RESTORE` (without it, the v1
no-persistence InputCapture path is compiled — silent downgrade,
dialogs return), `xdp_session_request_clipboard` →
`HAVE_LIBPORTAL_CLIPBOARD`. **The fork's build check must assert
`HAVE_LIBPORTAL_INPUTCAPTURE_RESTORE` is ON**, not just that the
build succeeded. Runtime floor for the no-dialog path: portal
InputCapture **v2** and RemoteDesktop **v2** (persistence +
ConnectToEIS), i.e. the DESIGN §1 stack.

---

## 2. Per-machine backend table

| Machine | Session | Capture path (when host) | Injection path (when guest) | Versions on the box | Gap |
|---|---|---|---|---|---|
| megadesk | KDE Plasma 6.8.3, Wayland | `EiComputer(true)` + `PortalInputCapture` v2 path (session2, PERSISTENT, restore token) → libei **receiver** | `EiComputer(false)` + `PortalRemoteDesktop` (PERSISTENT, restore token) → ConnectToEIS → libei **sender** | portal IC v2, RD v2 (DESIGN §1, live bus); libei 1.6.0, libportal 0.10.0, xdg-desktop-portal 1.22.1, portal-kde 6.8.3 (`rpm -q`, 2026-12-01) — all above floors | None known. Deskflow package on megadesk is already **1.27.0-1.fc44** (`rpm -q`) — DESIGN §1's "1.26.0 installed" is stale; the every-start dialog should already be fixed by the stock package, which the fork must not regress. |
| minidesk | KDE Plasma 6.8.3, Wayland (user scarlett) | Same as megadesk | Same as megadesk | Same as megadesk per DESIGN §1 (portal 1.22.1 / portal-kde 6.8.3 / libei 1.6.0) — **not re-spot-checked this pass** (megadesk-only access) | Deskflow **not installed** (DESIGN §1); desktop app not installed (standalone Core only) → trust seeding there has no app to ride yet; the fork package + a seeder run are part of its provisioning (§5). |
| tinydesk | XFCE, X11 (Xorg), mirrored 1280×1024 | `XWindowsComputer` primary: XI2 raw motion/key on root + `XGrabKeyboard`/`XGrabPointer` while crossed | `XWindowsComputer` secondary: **XTest** fake input (absolute/relative motion, button, key) | libXtst present (DESIGN §1); portal stack present but unused for input | No portal path needed or used. No restore-token concept — no consent dialogs exist on X11. Only gap: none for input; clipboard is X selections. |

Cross-machine note: roles are per-run, not per-machine — any of the
three can be host. The natural layout (DESIGN §2) is megadesk host,
minidesk + tinydesk guests, which exercises Wayland-capture→
Wayland-inject and Wayland-capture→X11-inject. The reverse
(tinydesk host) exercises XI2-capture→libei-inject and is in the
fork's supported matrix by construction.

---

## 3. Deskflow's trust store (FACT, from source + megadesk's live files)

### 3.1 The certificate

Each Deskflow install holds **one self-signed TLS certificate +
private key in a single PEM**: default path
`Settings::Security::Certificate` = `<settingsPath>/tls/<kAppId>.pem`,
on megadesk `~/.config/Deskflow/tls/deskflow.pem`.
`deskflow::generatePemSelfSignedCert` (`src/lib/net/SecureUtils.cpp`)
makes it: **RSA** (`EVP_RSA_gen`, key size from
`security/keySize`, default **2048**), CN=`Deskflow`, serial 1,
365-day validity, SHA-256 signature; PEM file contains the private
key then the cert. The GUI's `TlsUtility::isCertValid` *requires*
an RSA key of exactly the configured size — an ECDSA cert in that
file is rejected as invalid by the GUI layer. The same PEM is used
in both roles: a machine presents it as server (to clients) and as
client (to the server, `SecureSocket::secureConnect` loads it).

### 3.2 The fingerprint

`Fingerprint` (`src/lib/net/Fingerprint.{h,cpp}`) =
`QCryptographicHash` over the **DER encoding of the whole X.509
certificate** (`deskflow::sslCertFingerprint` → OpenSSL
`X509_digest`). The trusted form is SHA-256 (32 bytes). Database
line format (`Fingerprint::toDbLine` / `fromDbLine`):

```
v2:sha256:<64 lowercase hex chars>
```

(legacy v1 lines — colon-separated SHA-1 hex — are still parsed;
seeders write v2/sha256 only.) Verified against megadesk's live
cert: `openssl x509 -fingerprint -sha256` over
`~/.config/Deskflow/tls/deskflow.pem` gives the same digest shape
the DB stores.

### 3.3 The databases

`Settings::tlsTrustedServersDb()` / `tlsTrustedClientsDb()`
(`src/lib/common/Settings.cpp`):

| File | Who reads it | Meaning |
|---|---|---|
| `<settingsPath>/tls/trusted-servers` | the **client** core (`SecureSocket::secureConnect` → `verifyCertFingerprint(tlsTrustedServersDb())`) | "these server certs may drive me" |
| `<settingsPath>/tls/trusted-clients` | the **server** core, only at `SecurityLevel::PeerAuth` (`secureAccept` → `verifyCertFingerprint(tlsTrustedClientsDb())`) | "these client certs may connect to me" |

On megadesk today: `~/.config/Deskflow/tls/trusted-clients`
exists with exactly one `v2:sha256:…` line; `trusted-servers` does
not exist yet (megadesk has never run as a client). Format: plain
text, one fingerprint per line, no header, no per-peer names —
**the DB is an anonymous set of hashes; it does not record which
machine a line belongs to.** `settingsPath` is the directory of
the settings file: `$XDG_CONFIG_HOME/Deskflow/` (fallback
`~/.config/Deskflow/`); the per-user layout is what the seeder
must compute, per machine, for *that machine's desktop user*
(maxwell on megadesk/tinydesk, scarlett on minidesk).

### 3.4 When the prompt appears — and when it doesn't

Two independent checks, asymmetric by design:

- **Client → server (always on when TLS is on):**
  `secureConnect` *unconditionally* calls
  `verifyCertFingerprint(tlsTrustedServersDb())` after the TLS
  handshake. `verifyCertFingerprint`
  (`src/lib/net/SecureSocket.cpp`) computes the peer's SHA-256,
  **always** sends `ipcSendToClient("peerFingerprint", …)` to the
  GUI, then reads the DB file fresh and returns
  `db.isTrusted(sha256)`. Empty/missing DB → not trusted → the
  core disconnects. In the GUI, `MainWindow::handlePeerFingerprint`
  re-reads the same DB: if trusted, it silently returns (no
  dialog); if not, a **client first stops its core**, shows
  `FingerprintDialog`, and on Accept appends the fingerprint via
  `FingerprintDatabase::addTrusted` + `write` and restarts the
  core. On the server side the dialog does not stop the server.
- **Server → client (only at PeerAuth):** `ServerApp` sets
  `securityLevel = PeerAuth` only when **both**
  `security/tlsEnabled` **and** `security/checkPeerFingerprints`
  are true; otherwise the level is `Encrypted` and
  `secureAccept` **never checks the client fingerprint at all**.
  Seeding `trusted-clients` without also provisioning those two
  settings true is a no-op — the provisioning step (§5) must set
  them in `Deskflow.conf` (`[security] tlsEnabled=true`,
  `checkPeerFingerprints=true` in QSettings INI spelling).

Consequences for seeding: (a) the core re-reads the DB file on
**every** connection attempt — seeded lines take effect without
restarting the core; (b) the GUI also re-reads per event, so a
seeded peer never reaches the dialog; (c) an *unseeded* peer still
prompts (client side) or is refused at PeerAuth (server side,
after the GUI gets its chance to prompt) — the fail-closed
behaviour §4.4 relies on is upstream's own.

---

## 4. Trust seeding: from Macksie device keys to Deskflow fingerprints

### 4.0 The honest blocker, stated first

**A Deskflow fingerprint cannot be derived from a Macksie device
key.** The fingerprint is SHA-256 over an **RSA-2048 self-signed
X.509 cert** that Deskflow generates itself (§3.1–3.2); the
Macksie device key is **ECDSA P-256** (SPKI base64, 91 bytes:
26-byte header + 65-byte point — `linux-app/src/device_key.rs`,
mirrored byte-for-byte in B1 `keys.rs`). There is no mathematical
path from one to the other, and upstream's GUI rejects non-RSA
certs. So "derive the fingerprint from the device key" is
replaced by the sound construction in §4.1: **the device key
authenticates the *distribution* of each machine's Deskflow
fingerprint.** The trust root stays exactly DESIGN §5's — the
account's device list — and the Deskflow cert becomes a
device-key-attested attribute of each machine, like its name.

(Two alternatives, both rejected for v1: patching the fork to
accept an ECDSA cert generated from the device key — touches
`SecureUtils`, `TlsUtility`, cert loading, and upstream-merge
surface for cosmetic purity; and pre-generating every machine's
RSA cert centrally and shipping private keys around — private
keys must never travel. §6 keeps the first as a named option if
the founder ever wants one-key purity.)

### 4.1 The attestation

Each machine, once it has (a) a Macksie device key and (b) a
Deskflow cert, forms:

```
attestation = "macksie-hands-fp-v1\n" + device_id + "\n" + fp_hex_lower
signature   = device_sign_b64(attestation)        // ECDSA P-256/SHA-256, DER, b64
```

where `device_id` is the Core's own derived id
(`dev-` + first 12 hex of SHA-256 of the SPKI base64 string —
`core/src/accounts.rs::device_id_for_key`) and `fp_hex_lower` is
the SHA-256 of its Deskflow cert DER, lowercase hex (the DB
line's third field). A receiver accepts an attestation only if:
the signing key is the SPKI the Core device list holds for that
`device_id`, the device is `class = "desktop"` and not revoked,
and `verify_signature_b64(spki, attestation, signature)` passes
(B1 `keys.rs` already implements exactly this verify, Core-shaped).

### 4.2 Where attestations travel — no new Core roads

DESIGN §2 says Core gains no new roads in v1, and none are
needed. Two carriers, in preference order:

1. **Over the B1 transport itself.** B1's handshake
   (`transport.rs::connect`/`accept`) is already mutually
   authenticated by device key against a `TrustSet` built from
   the Core device list. After the handshake, peers exchange one
   new frame carrying `{device_id, fp_hex, signature}`; each side
   verifies (§4.1) and seeds the other (§4.3). This is
   self-bootstrapping: any two account machines that can run a
   B1 handshake can cross-seed Deskflow, including headless
   minidesk via the `macksie-hands` runner.
2. **Desktop-app local seeding for the machine it runs on** is
   *not* sufficient alone (a machine cannot seed a peer's DB by
   writing its own), so the app panel's job is: fetch the device
   list, build B1 config/trust, trigger the exchange, and report
   per-peer seeded/not-seeded in plain words. Direct file writes
   happen only to the *local* machine's Deskflow DBs, only with
   fingerprints that arrived over an authenticated channel (1) or
   were computed from the *local* cert.

A future Core road (a `deskflow_fp` field on the device record,
set at join/refresh, read via the existing
`GET /api/v1/accounts/devices`) would make seeding one fetch
instead of an exchange; it is a clean v2 step and is listed in
§6, not assumed here.

### 4.3 The seeding write, exactly

For a verified peer fingerprint `fp` (64 lowercase hex):

- If this machine can be a **guest** of that peer (the peer may
  host): ensure line `v2:sha256:<fp>` is present in
  `~/.config/Deskflow/tls/trusted-servers` (per-user path, §3.3).
- If this machine can be a **host** for that peer (the peer may
  be driven): ensure the same line in
  `~/.config/Deskflow/tls/trusted-clients`.
- With his three-machine, any-role layout, seed **both files on
  every machine with both other machines' fingerprints** (own
  fingerprint excluded — a machine never connects to itself; if
  present it is harmless but the seeder does not write it).
- Write rules: preserve existing lines verbatim and in order
  (a line he trusted by hand through the dialog is his and
  stays); append only missing lines; de-duplicate exact lines;
  write atomically (temp file in the same directory + rename);
  create `tls/` if absent; match the permissions Deskflow itself
  leaves (files are 0644 in practice — fingerprints are public
  hashes, not secrets; do **not** put private material in these
  files, ever). Never delete a line automatically (§4.4).
- Also provision, once, in the local `Deskflow.conf`:
  `security/tlsEnabled=true`, `security/checkPeerFingerprints=true`
  (§3.4), and the server screen layout / client server-address
  the panel already owns — that half is panel config work, not
  trust work, but first connection needs both.
- Cert precondition: if `tls/deskflow.pem` is missing, let
  Deskflow's own generator make it (first GUI run, or the fork's
  `TlsUtility::generateCertificate` path) — the seeder must
  **never overwrite an existing PEM**: a regenerated cert is a
  new fingerprint and invalidates every seeded line for that
  machine on every peer (that is upstream's own warning text:
  "all clients must trust the new fingerprint").

### 4.4 Failure modes — fail closed, in plain words

| Case | Behaviour |
|---|---|
| Key rotation / device re-join (new device key, new `device_id`) | The old device record is revoked or superseded; attestations from the old key no longer verify against the live device list → no new seeding. **Stale Deskflow lines are not auto-removed** (the DB has no names; the seeder cannot prove which line was his rotated machine vs. one he trusted by hand). The panel lists "a computer's key changed" and offers a founder-confirmed cleanup that removes exactly the lines the seeder itself wrote and recorded (seeder keeps its own ledger, §5 step 3). Until then the stale line is inert unless that machine's *Deskflow cert* also stayed the same — see next row. |
| Machine reinstalled, Deskflow cert regenerated, device key kept | New fingerprint ≠ seeded fingerprint → peers prompt/refuse, correctly. The machine re-attests over B1 (its device key still verifies) and peers append the new line; the old line becomes stale (cleanup as above). No silent trust: the new cert is trusted only because the *device key* vouched for it over an authenticated channel. |
| Machine reinstalled, both keys regenerated | It is a new device: it must re-join the account through the existing device-join flow first (DESIGN §5 bootstrap honesty). Hands does not pair it. |
| Unknown peer appears (no device record, bad signature, revoked device) | B1 handshake refuses in plain words (`transport.rs` already does: "its key is not one this computer trusts"); nothing is written to any Deskflow file; if it knocks on Deskflow's port directly, upstream behaviour stands — client side prompts, server side at PeerAuth refuses after the prompt path. **Never silently trust is upstream's default and the seeder adds no bypass.** |
| Core unreachable / device list stale | Seeding uses the last fetched device list only if the panel marks it as such; revocation freshness is bounded by fetch time. The exchange carrier (§4.2.1) re-verifies signatures live, but revocation is only as fresh as the list — named risk, §6. |
| Two machines claim the same name | `TrustSet::contains` binds name→SPKI; a name collision with a different key fails the B1 handshake. Deskflow screen names come from the same panel config, so the collision surfaces in Hands before Deskflow starts. |
| Seeder run while Deskflow core is running | Safe for the core (DB re-read per connection, §3.4). Race with an *open* fingerprint dialog for the same peer: the dialog holds its own DB snapshot; if the founder accepts it too, `addTrusted` de-dupes. Seeder should still run while Deskflow is stopped for the *first* provisioning, to keep the story simple. |

### 4.5 Does B1's API suffice? — mostly; four additions needed

**What exists and is directly reusable** (surveyed in-tree):

- `keys`: trait `KeySource { spki_b64, sign_b64 }`;
  `SecretServiceKey` (production, Secret Service
  `macksie-desktop` / `device-key-pkcs8` — the desktop app's very
  key); `FileKey` (lab door); pure fns `generate_device_keypair`,
  `device_public_key_spki_b64`, `device_sign_b64`,
  `verify_signature_b64`, `decode_b64_lenient`.
- `transport`: `TrustSet { by_name, extra_pinned, from_peers,
  contains, merge_extra }`; `connect` / `accept` mutually
  authenticated handshakes (Hello + transcript signature +
  ephemeral ECDH P-256 → HKDF-SHA256 → ChaCha20-Poly1305 per
  direction); `SecureStream { send, recv, peer_name }`.
- `config`: `HandsConfig` / `Peer { name, address, port,
  spki_b64, device_id }` / `Role`, 0600 save, restore-token map;
  `service::build_trust` (config peers + lab trust file),
  `service::run`, `service::production_key`.
- `proto::Frame` — the frame set the attestation frame joins.
- `backend` traits (`CaptureBackend`/`InjectBackend`) and
  `engine`/`proto` input parts: **superseded by the fork** per
  the DESIGN amendment; they stay in the crate's history, the
  integration does not build on them.

**Tests:** 23 `#[test]`s in the crate — keys 4 (SPKI shape incl.
the Core's pinned test vector, sign/verify right-and-wrong
key/bytes, garbage refusal, FileKey round-trip + 0600), config 3
(round-trip + 0600, defaults, port default 7339), proto 3
(round-trip, length framing, junk refusal), engine 10 (crossing
geometry — superseded lane, still passing tests for a retired
engine), transport 3 (mutual success + ordered frames, AEAD
tamper refusal, wrong-key refusal). **Not run this pass:**
megadesk load was 14.69 / 12.10 / 8.74 when checked (rule was
< ~6); coverage above is from reading the test sources.

**Additions needed (all in B1 / panel glue, none in Core):**

1. **`deskflow` module (new):** PEM/DER fingerprint computation
   (read `tls/deskflow.pem`, extract the X.509 DER, SHA-256,
   lowercase hex — B1 has no X.509 or SHA-256 exposure today;
   `ring::digest::SHA256` is already a transitive use in
   `transport.rs`, so no new dependency family), DB path
   discovery per user, and the §4.3 read/append/atomic-write.
   Note `config::write_0600` is `pub(crate)` — the DB writer
   needs its own writer anyway (0644, atomic rename).
2. **Attestation type + frame:** the §4.1 signed-bytes
   constructor, a `Frame::DeskflowAttestation { device_id,
   fp_hex, signature }` variant (or a small JSON control frame),
   and the verify-and-seed handler in `service.rs`.
3. **Device-list adapter:** a pure function mapping a
   `GET /api/v1/accounts/devices` response
   (`{devices: [{id, key, class, name, added_at, added_by,
   last_seen_at, revoked, current}]}` — `core/src/routes/
   accounts.rs::device_view`) to `Vec<Peer>` / `TrustSet`
   (filter `class == "desktop" && !revoked`; `key` is the SPKI
   base64, field-for-field what `Peer.spki_b64` and
   `TrustSet::by_name` already hold). Fetching itself stays the
   desktop app's job (it holds the session); B1 takes the JSON.
4. **Seeder ledger:** a small record (in `hands.json` or a
   sibling file) of which DB lines the seeder wrote, per machine
   fingerprint + attesting device_id + date — the only safe
   basis for the §4.4 cleanup offer, since the DB itself is
   anonymous.

No changes to B1's crypto, handshake, or key mirroring are
needed; `keys.rs` and `transport.rs` are sufficient as-is.

---

## 5. Integration sequence (next build stage, in order)

1. **Fork hygiene (fork lane, prerequisite):** confirm the fork
   builds with `HAVE_LIBPORTAL_INPUTCAPTURE_RESTORE` ON (§1.3);
   record base (1.27.0, HEAD `554230c8f`) in DESIGN §11. No
   behaviour changes yet.
2. **B1 `deskflow` module** (§4.5.1) with unit tests: fingerprint
   of a fixture PEM (cross-checked against `openssl x509
   -fingerprint -sha256`), DB append/dedupe/preserve-unknown-lines,
   path discovery. Pure file work — testable headless.
3. **Attestation + ledger** (§4.5.2, §4.5.4): frame, signed-bytes
   fn mirroring the Core's join-grant style, verify handler,
   ledger read/write. Tests: right key seeds, wrong key / revoked
   / tampered fp refused, own-fingerprint not self-seeded.
4. **Device-list adapter** (§4.5.3) + `service` wiring: after a
   B1 handshake completes, exchange attestations and seed both
   local DBs; log in plain words ("minidesk's Deskflow key is now
   trusted here").
5. **Panel provisioning (desktop app):** the Sync-face Hands
   section (DESIGN §9) gains, behind its existing on/off words:
   fetch device list → build Hands config → ensure local Deskflow
   cert exists (via Deskflow's own generator; never overwrite) →
   set `tlsEnabled` + `checkPeerFingerprints` + layout/address
   config → run/trigger the B1 exchange per peer → show per-peer
   seeded state. Minidesk, which has no desktop app yet, is
   provisioned by the `macksie-hands` runner + a founder-run
   seeding pass; nothing about its trust is weaker, only more
   manual.
6. **Fork delta watch-list (only if evidence demands):** the
   RemoteDesktop clipboard-retry token discard (§1.1) vs. DESIGN
   §6's never-tear-down rule — observe in the first test; patch
   only if it produces a dialog or a dropped session on his
   stack. No other fork changes are planned for trust: seeding
   is entirely out-of-fork glue, which is the point.
7. **What a founder-present first test looks like (described,
   not performed):** Deskflow stopped on both machines → panel
   provisions megadesk (host) and the runner provisions
   minidesk → founder starts the fork build on both → pointer
   slides megadesk→minidesk and back, a known sentence is typed
   on minidesk, clipboard crosses both ways → founder stops and
   restarts both cores and crosses again: **no fingerprint
   dialog, no portal consent dialog** (restore tokens doing
   their work) → founder then deletes one seeded line by hand
   and reconnects: the dialog/refusal **must** come back, proving
   trust was seeded, not disabled. Tinydesk joins the same walk
   as X11 guest last. Screenshots + the typed file are the
   evidence, per DESIGN §10.

---

## 6. Open questions / risks (honest list)

- **Minidesk versions not re-verified this pass** — DESIGN §1
  says identical to megadesk; the §2 table trusts that for
  minidesk only. One `rpm -q` + portal-version check on minidesk
  closes it.
- **DESIGN §1 staleness:** megadesk's Deskflow package is already
  1.27.0 (`rpm -q deskflow` → `deskflow-1.27.0-1.fc44`), not
  1.26.0. If the stock 1.27 already ended the every-start dialog,
  the fork's remaining value is the Macksie integration itself —
  worth the founder knowing before the fork lane invests.
- **Revocation freshness:** seeding trusts the device list as of
  last fetch (§4.4). A device revoked while a peer is offline
  keeps its seeded Deskflow lines until the cleanup flow runs —
  Deskflow lines, once written, are standing trust. Mitigation
  is the ledger + cleanup offer, not auto-deletion; whether the
  founder wants revocation to also strip lines automatically is
  his call, unmade.
- **Anonymous DB:** upstream's DB cannot say which line is which
  machine. The seeder ledger (§4.5.4) is a new source of truth
  that can itself go stale (hand-edits, restored backups). If
  ledger and DB disagree, the DB wins for behaviour and the
  panel must say so plainly.
- **Cert expiry:** Deskflow certs live 365 days from generation
  (`generatePemSelfSignedCert`). Megadesk's PEM dates from
  2025-09-22 — expiry lands ~2026-09-22, after which TLS itself
  may fail regardless of seeded fingerprints (OpenSSL chain
  verification is bypassed by `verifyIgnoreCertCallback`, but
  handshake validity checks are a separate question — **not
  verified in source this pass**). Panel should surface cert
  age; renewal = new fingerprint = re-seed everywhere.
- **`checkPeerFingerprints` default:** not confirmed in source
  this pass (no explicit default found in `Settings.cpp`'s
  `defaultValue`); provisioning sets it explicitly (§4.3), but
  any founder hand-run of stock Deskflow before provisioning
  may run server-side `Encrypted`-only. Panel provisioning must
  land before first cross-connection, or the first connection
  teaches nothing about PeerAuth.
- **Clipboard-retry token discard** (§1.1): on a backend that
  never reports clipboard-enabled, 1.27 discards the RD restore
  token once per `xdpClipboardRetried` cycle — worst case is an
  occasional extra consent dialog on the guest, contradicting
  the no-dialog goal through no fault of seeding. Needs the
  §5.7 observation.
- **One-key purity (deferred option):** making Deskflow present
  a cert *derived from* the ECDSA device key would need fork
  surgery in `SecureUtils`/`TlsUtility`/`SecureSocket` cert
  loading and a permanent upstream-merge burden. Not planned;
  recorded so the §4.0 substitution is a decision, not an
  oversight.
- **State-file tokens and multi-user machines:** restore tokens
  sit in `~/.local/state/Deskflow.state` in cleartext INI
  (upstream's choice). Hands neither reads nor writes them;
  noted because DESIGN §9 puts Hands' own tokens in a 0600 file
  — the fork's tokens are only as protected as the home dir.
