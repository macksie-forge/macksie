# Macksie One-App OS and Kinship Cloud

Status: architecture doctrine and implementation sequence
Date: 2026-07-29

## The proposition

Macksie is one lightweight app that becomes the backbone of a person's own
internet. The same protocol and identity can appear at different capability
levels:

1. **Macksie OS** — the complete experience. Macksie is the launcher, Core is
   always available, the owner controls updates and services, and optional
   modules attach without bloating the backbone.
2. **Macksie Companion** — a normal Android, iOS, Windows, macOS, or Linux app.
   It participates as fully as the host permits but does not claim background
   execution, hosting, discovery, or system control the host cannot provide.
3. **Macksie Beacon** — a tiny client or bridge for constrained and vintage
   devices. It can announce, discover, display status, and exchange bounded
   messages without pretending to be a secure full node.

The app is the product. Macksie OS is the freest environment in which that app
can exercise every capability.

The phrase **healthy virus** is a metaphor for voluntary network effects:
portable identity, easy invitations, mirrored open code, resilient discovery,
and consensual replication. Macksie never installs itself, persists, consumes
resources, or copies data without the device owner's informed permission.

## One shell, several hosts

### Stock Android

Ship the existing app first. Add a real `HOME` activity so the owner may choose
Macksie as the launcher without flashing the device. Keep ordinary app mode
fully supported. Device-owner and lock-task modes are optional, explicit
provisioning paths for dedicated devices, not tricks applied to ordinary
phones.

Android's documented lock-task mode can support a custom launcher and an
allowlisted set of apps. AOSP Generic System Images provide a pure AOSP base
that runs across compatible devices. These make a Macksie reference image
realistic, but hardware support, bootloader unlocking, verified boot, cellular
modems, cameras, and vendor firmware remain device-specific.

### Macksie OS for Android hardware

Do not start by creating a new kernel or Android fork. Build a narrow,
reproducible AOSP GSI/reference image containing:

- the Macksie launcher and embedded Core;
- Settings, emergency calling, camera, WebView, package installer, files, and
  accessibility as explicit system dependencies;
- no proprietary account requirement;
- signed over-the-air images with rollback;
- an obvious escape into system settings and recovery;
- per-capability permission pages written in ordinary language.

Support one or two reference devices completely before advertising a universal
ROM. A phone that cannot reliably call emergency services, suspend, charge,
use its modem, or receive security updates is a lab target, not a daily-driver
release.

### Macksie OS for Linux

Use an existing minimal distribution and kernel. The leading mobile path is a
small Alpine/postmarketOS image; the leading PC path is a minimal mainstream
Linux installation or image. Macksie supplies the login session, launcher,
Core service, update channel, recovery screen, and module adapters.

The initial Linux artifact should be:

- a QEMU/VM image used in continuous tests;
- a bootable x86-64 image for old PCs;
- a package/session that works on existing Linux;
- later, device images contributed upstream through postmarketOS rather than
  permanent private kernel forks.

### iPhone and iPad

iOS is a Companion, not a full Macksie OS. It can pair, sign, message, browse
the Vault, use Bonjour, connect to nearby nodes with the user's Local Network
permission, and perform bounded background transfers using permitted system
APIs. It cannot promise an always-running Core: iOS suspends most apps shortly
after backgrounding, and local-network access is explicitly permissioned.

The iOS app should therefore prefer a nearby owned Core, a home node, or an
explicit managed continuity node while keeping keys and canonical ownership
with the user.

### Modern Windows and macOS

Ship the same Companion/Core division used on Linux. Modern machines can run a
background Core service and the Profile OS dashboard. The UI may be native,
Tauri, or a localhost web surface, but the protocol and storage formats must
not depend on that shell.

### Windows 95 and Windows 98

Build a small Win32/Winsock client, not a backported modern browser and not a
full Core. Its first features:

- connect to a manually entered or UDP-discovered nearby Bridge;
- display identity and node status;
- read and send short text;
- show Beacon announcements;
- transfer tiny public files with hashes;
- export logs to disk.

Old Windows lacks a safe modern TLS and update baseline. It must not hold a
Bitcoin signer, an identity root, private family photos, or recovery shares.
A modern Bridge terminates current cryptography and issues a short-lived,
revocable session capability to the vintage client.

### Commodore 64

A genuine C64 client is feasible. cc65 targets the C64, and IP65 already
provides TCP, UDP, DHCP, DNS, HTTP, Telnet, TFTP, and drivers for several
6502-era Ethernet adapters. Contiki also historically supported the C64 with
RR-Net and ETH64 networking.

`macksie64` should be a 40-column yellow-and-black program with:

- `BEACON` — list nearby Macksie nodes;
- `HERALD` — show short announcements;
- `COM` — exchange short text through a Bridge;
- `REALM` — show node health;
- `IDENT` — display the paired pseudonymous device label;
- joystick and keyboard navigation.

The C64 is a terminal to a Bridge. It never holds root identity or Bitcoin
keys, never receives private media, and never claims transport security it
cannot implement and update. An emulator is the first automated target; real
hardware and at least one IP65-supported adapter are the acceptance test.

## Beacon: discovery that degrades gracefully

Beacon is a protocol, not one radio technology. Every node publishes a small,
signed, expiring capability manifest:

- protocol version;
- rotating, unlinkable discovery identifier;
- public identity hint only when the owner permits it;
- supported transports and modules;
- endpoint candidates;
- expiry and nonce;
- signature or authenticated Bridge session proof.

Discovery layers, in preference order:

1. already paired direct address;
2. mDNS/DNS-SD on a local network;
3. Bluetooth Low Energy advertisement and rendezvous;
4. Wi-Fi Aware or platform peer-to-peer APIs;
5. bounded UDP discovery for legacy clients;
6. the Macksie Directory over the internet;
7. QR/base32 invitation, removable media, serial, modem, or packet-radio
   Bridge.

Discovery is not authentication. A discovered endpoint must still prove its
device or identity key. Beacon advertisements rotate to reduce passive
tracking, reveal the minimum capability information, expire quickly, and are
rate-limited. DNS-SD privacy requirements must be considered before placing
stable identity names in multicast records.

## Identity: sovereignty with an honest recovery choice

Losing the only key can mean losing an identity, just as losing a Bitcoin key
can mean losing spending authority. Macksie must make that an explicit choice,
not an accidental default:

- **Iron Key:** no social or managed recovery. Loss of all authorized keys
  ends control of the identity.
- **Kinship:** a threshold of chosen guardians can authorize recovery.
- **Continuity:** Kinship plus an optional paid or self-hosted recovery
  participant under a published policy.

The identity root should normally remain offline. Daily devices receive
rotatable device keys. Recovery does not reveal an old device key; it signs a
root-key rotation and revokes compromised devices.

The preferred future mechanism is threshold authorization, where guardians
cooperate without reconstructing a plaintext root key. RFC 9591 FROST includes
an Ed25519-compatible threshold ciphersuite, but its distributed key-generation
and operational ceremony require a separate reviewed design. The first
implementation may use encrypted recovery material and Shamir-style shares,
provided it has interoperable formats, test vectors, authenticated guardians,
rotation, expiry, and rehearsed recovery.

Guardians learn that they guard a recovery policy, not the user's files,
messages, Troll identity, Bitcoin balances, or other guardians unless the
owner explicitly reveals them.

## The Kinship Cloud

A person's mother, daughter, father, and close friends can form a private
resilience group without becoming a central company or learning one another's
data.

### Data plane

1. Encrypt every object locally with a fresh random data-encryption key.
2. Chunk and erasure-code the ciphertext.
3. Place opaque fragments only on nodes whose owners opted in with explicit
   disk, bandwidth, battery, time, and network quotas.
4. Ensure fragments span failure domains: not every copy in one house, on one
   provider, or under one administrator.
5. Prove possession periodically without downloading or exposing the object.
6. Repair redundancy after a node disappears.
7. Keep the encrypted manifest and deletion tombstones replicated.

No single storage volunteer receives the plaintext, filename, owner identity,
complete object, or enough fragments to reconstruct it.

### Recovery plane

The object keys are wrapped under the owner's recovery policy. Guardian shares
are for recovering the wrapping authority, not copies of every file key.
Recovery is a visible ceremony:

- the owner starts a recovery on a new device;
- guardians see the identity fingerprint, requested action, delay, and
  revocation consequences;
- the threshold authorizes a new device/root rotation;
- a cooling-off notification reaches every existing device and guardian;
- the old authorization is revoked;
- the new device retrieves encrypted manifests and reconstructs only the
  objects it is authorized to open.

The placement engine scores availability, independent failure domains,
capacity, recent proofs, power state, metered-network rules, and owner trust.
It never chooses placement solely by friendship or silently turns every friend
into a backup server.

## Bitcoin: coordinate custody, never absorb it

Bitcoin is recorded on the Bitcoin network. Macksie does not “store bitcoin”
in family cloud fragments; it can safely coordinate keys, policies, watch-only
state, descriptors, and partially signed transactions.

Hard rules:

- Bitcoin spending keys are never derived from a Macksie identity key.
- Identity recovery can never automatically recover or spend bitcoin.
- Online AI never receives a seed, private key, share, passphrase, or signing
  request with unverified outputs.
- The Commons never stores plaintext seeds or automatically scattered seed
  fragments.
- Vintage clients and Bridges are watch-only.

Recommended layers:

1. **Pocket wallet:** small daily amount on a supported wallet/hardware signer.
2. **Family treasury:** independent keys held on separate hardware devices,
   using a reviewed 2-of-3 or 3-of-5 descriptor multisig policy.
3. **Recovery metadata:** the output descriptor, wallet policy, key
   fingerprints, derivation paths, creation height, and recovery instructions
   are redundantly stored because keys alone may not reconstruct the wallet.
4. **Transaction courier:** Macksie transports BIP 174 PSBTs between watch-only
   coordinators and offline signers. Every signer independently displays and
   confirms destination and amount.

Independent multisig keys are usually a better family model than giving
several relatives pieces of one seed: no one guardian has the wallet, a lost
participant need not destroy access, and spending policy exists on-chain.
For a compatible single-master-secret backup, SLIP-0039 defines threshold and
two-level group shares; it should be offered only through audited,
interoperable wallet tooling and offline ceremonies, not invented anew inside
Macksie.

Macksie may replicate public/watch-only descriptors and encrypted recovery
documents widely. It should not implement novel Bitcoin cryptography or
custody until testnet/signet recovery drills, independent review, hardware
wallet interoperability, and destructive-loss tests all pass.

## Implementation sequence

### Proof 1 — one app, two modes

- Make Macksie a selectable Android launcher while preserving normal app mode.
- Keep Core embeddable and foreground-service behavior honest.
- Add a capability screen that says exactly what this host can do.
- Define and test the Beacon v1 signed manifest.

### Proof 2 — Macksie OS laboratory

- Build a minimal x86-64 Linux VM image that boots directly to Macksie.
- Build one AOSP GSI/reference-device image.
- Automate boot, pairing, message, file, update, rollback, and recovery tests
  in VMs/emulators.

### Proof 3 — Kinship recovery

- Model Maxwell as owner and use polished fictional guardian-node labels in
  fixtures; never place real family relationships or secrets in public tests.
- Implement device revocation and root rotation before social recovery.
- Run a 3-of-5 simulated recovery, including one offline guardian and one
  malicious/replayed approval.
- Scatter an encrypted test object across opted-in nodes, remove a node, repair
  it, rotate recovery authority, and recover without exposing plaintext to a
  storage host.

### Proof 4 — companions and antiquities

- iOS Companion with Bonjour/local-network permission and bounded background
  transfer.
- Modern desktop Companion/Core packages.
- Windows 95/98 Bridge client in a VM.
- C64 program under VICE, followed by real hardware.

### Proof 5 — Bitcoin coordinator on signet

- Watch-only descriptor import/export.
- Hardware-wallet and PSBT courier interoperability.
- Family multisig ceremony on signet.
- Loss and recovery drills with independently verified outputs.
- No mainnet custody feature until an external security review.

## Research anchors

- Android dedicated/custom launcher:
  <https://developer.android.com/work/dpc/dedicated-devices/lock-task-mode>
- AOSP Generic System Images:
  <https://developer.android.com/topic/generic-system-image>
- postmarketOS architecture:
  <https://postmarketos.org/>
- Apple local-network privacy and background limitations:
  <https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy>
- Multicast DNS and DNS-SD:
  <https://www.rfc-editor.org/info/rfc6762/> and
  <https://www.rfc-editor.org/rfc/rfc8882.pdf>
- cc65 IP65:
  <https://cc65.github.io/ip65/>
- cc65 C64 target:
  <https://cc65.github.io/doc/c64.html>
- BIP 32 HD wallets:
  <https://bips.dev/32/>
- BIP 174 PSBT:
  <https://bips.dev/174/>
- BIP 380 output descriptors:
  <https://bips.dev/380/>
- BIP 388 wallet policies:
  <https://bips.dev/388/>
- BIP 129 secure multisig setup:
  <https://bips.dev/129/>
- SLIP-0039 threshold mnemonic shares:
  <https://github.com/satoshilabs/slips/blob/master/slip-0039.md>
- RFC 9591 FROST threshold signatures:
  <https://www.rfc-editor.org/info/rfc9591/>
