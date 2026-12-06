# Project 6 — Macksie OS (Linux ISO)

**Window:** coder-6 · **Wave:** 1 · **Depends on:** P1
**Status:** IN PROGRESS — image tree hardened; clean rebuild and VM proof remain

## Mission

A minimal, hardened, bootable Linux distribution where Macksie *is* the
operating system: a slim Fedora base that boots into the Macksie dashboard,
runs `macksie-core` as the always-on hardened system service, and can pair/
sync with the desktop app and Android exactly like any other node. Deliverable:
a reproducible x86-64 ISO + a QEMU/VM image for the interop lab.

## Where to look

- Vision: `docs/MACKSIE_ONE_APP_OS_V1.md` → "Macksie OS for Linux" and
  Proof 2 (minimal x86-64 Linux VM image that boots directly to Macksie).
- `deploy/macksie-core.service` (existing unit — P3 will harden it; reuse
  their output if it lands first).
- Core API surface on 127.0.0.1:7331 (dashboard web surface served by Core).
- The web dashboard: `web/macksie-home/` (vanilla) or `frontend/` (React) —
  pick one to be the OS launcher UI, or serve the profile dashboard.

## File ownership

**Yours:** `os/` (new tree: kickstart, image build scripts, launcher config,
first-boot wizard), ISO/VM build scripts under `scripts/os-*`, `deploy/` OS
bits (not the core service unit unless P3 is done).
**Not yours:** `core/` logic, `android/`, `linux-app/`, `directory/`, web
site content.

## The five steps

1. **Minimal hardened image.** Kickstart a slim Fedora base: no GUI bloat,
   kernel hardening, no default passwords, `macksie-core` packaged/installed,
   first-boot provisioning wizard (identity create or import + key backup).
   Build bootable x86-64 ISO + QEMU image.
2. **Core as the OS service.** `macksie-core.service` (adopt P3's hardened
   unit when available); network setup (WiFi/ethernet + Tailscale); firewall
   opens only 7332; storage layout for `~/.config/macksie`.
3. **Launcher session.** A light session boots into the Macksie dashboard
   served by local Core. Owner provisions identity, pairs a device, announces
   the node over Beacon/mesh (P8). Escape into system recovery is explicit.
4. **Update + recovery.** Signed OTA updates with rollback; recovery screen;
   encrypted identity export/import; honest redundancy reporting
   (`/api/v1/continuity/status`, shared platform service).
5. **VM acceptance suite.** Automate: boot → first-boot provisioning →
   pairing → message → album sync between the OS node and a desktop node.
   Produce the ISO artifact for P10.

## Acceptance

A clean VM boots straight into Macksie, pairs with a desktop node, syncs Kin
events, survives an update + rollback, and the ISO is reproducible from a
script. The OS node is indistinguishable from any other Core node at the
protocol level.

## Hand to the swarm

P10 runs your ISO against desktop + Android. P8's discovery must work from the
OS image. Coordinate the launcher UI choice with coder-5 (desktop) so both
surfaces share visual language and honest-state labels.

## Current evidence — 2026-08-01

- Clean installs now generate a unique Ed25519 TLS certificate/key before
  Core starts; non-loopback LAN is HTTPS and the VM harness verifies it using
  the installed certificate and `macksie.local`, never `-k`.
- A per-install systemd credential creates/migrates v3 platform-wrapped device
  keys without baking a secret into the image or passing it as an argument.
- First boot enrolls an independent recovery slot before backup. Replacement
  import of v3 keys fails honestly unless the recovery passphrase rebinds the
  platform slot; storage, content access, backup decryption, and key recovery
  remain separate.
- Backup CLI path parsing, hidden/process-secret input, bearer-token location,
  and non-root `runuser` assumptions were repaired. Shell syntax, credential
  persistence, TLS key/certificate validity, and systemd unit verification pass.
- The checked-in qcow2 predates these changes. A clean image/ISO rebuild and
  `scripts/os-acceptance.sh` VM run remain required on a host with libvirt;
  this sandbox denies the libvirt socket with `EPERM`.
