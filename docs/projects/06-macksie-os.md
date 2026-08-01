# Project 6 — Macksie OS (Linux ISO)

**Window:** coder-6 · **Wave:** 1 · **Depends on:** P1
**Status:** PENDING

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
   (`/api/v1/sanctuary/status`).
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
