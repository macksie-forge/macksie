# MacksieOS — the universal installer USB

MacksieOS is a super-lightweight Linux desktop built for the
[Macksie](https://github.com/macksie-forge/macksie) project. This folder
(it lives at the top level of the Macksie repo as `macksieos/`) builds
**one live USB stick** that installs MacksieOS on any UEFI computer:

1. Boot the USB. You land straight in a live MacksieOS LXQt desktop —
   what you see is exactly what gets installed.
2. Double-click **Install MacksieOS** on the desktop. The graphical
   installer (Calamares) asks for only three things:
   - the **target disk** (guided erase — it uses the whole disk),
   - the **computer name** (hostname),
   - **your password** (for the user `maxwell`, created for you).
3. Everything else is automatic: timezone (America/Chicago), keyboard
   (US), GRUB bootloader, services, firewall, branding.
4. Reboot. The installed system autologins into the same LXQt desktop.

Under the hood it is Arch Linux + LXQt, kept deliberately small: no
office suite, no VLC (mpv covers video), no printing stack. Firefox,
Moonlight (game streaming), Syncthing, Deskflow (keyboard/mouse
sharing), Tailscale, and the Macksie desktop app's runtime are in.

## How the install works

- **Install source = the live system itself.** Calamares copies the
  running live filesystem to the target disk (the `unpackfs` module), so
  the live session is a truthful preview of the installed system.
- **Bootloader, twice over.** GRUB is installed the normal way (an NVRAM
  boot entry) *and* as the removable-media fallback file
  (`EFI/BOOT/BOOTX64.EFI`). Some firmware — certain HP machines in
  particular — loses or ignores NVRAM entries; the fallback file is
  found by scanning the disk, so the machine boots either way. This is a
  hard requirement, learned the hard way.
- **SSD or spinning disk — the installer tweaks for either.** During
  install (a Calamares `shellprocess` step) and again on first boot (a
  oneshot systemd service), the system checks whether its root disk is
  rotational (`lsblk` ROTA):
  - SSD/NVMe → weekly TRIM is enabled (`fstrim.timer`).
  - Mechanical disk → no TRIM.
  - Both → swap is compressed RAM (zram, half of RAM up to 4 GiB, zstd);
    no swap file wearing out a disk.
- **First boot finishes the job** (`macksieos-firstboot.service`):
  home-directory ownership, the `mdns_minimal` entry in
  `/etc/nsswitch.conf` (so `*.local` names resolve), ufw firewall rules
  (quiet by default; SSH, Syncthing and Deskflow open only to the local
  network and the tailnet), the maintainer SSH public key in
  `~/.ssh/authorized_keys`, and linger so user services (Syncthing,
  Macksie Core) run before anyone logs in.
- **Fred TV** (the Flatpak `dev.fredol.open-tv`) is installed per-user
  on first login by a small user service. It is fail-soft: if the
  network is not up yet it simply tries again next login.
- **Macksie Core** ships as an enabled user service
  (`macksie-core.service`, serving on `127.0.0.1:7331`) whose binary is
  delivered separately after install — the unit waits quietly until
  the binary lands in `~/.local/bin/`. The Macksie desktop app has a
  matching autostart entry.

Machine-specific extras (a particular monitor setup, a printer queue,
a second data drive) are **not** in this universal image. They layer on
after install, per machine.

## What's in this folder

| Path | What it is |
|---|---|
| `packages.x86_64` | The full package list. Live system = installed system; live-only packages are marked in comments. |
| `overlay/` | Files copied verbatim into the live filesystem (`airootfs`): os-release, LightDM autologin, systemd units, first-boot scripts, user config, branding. |
| `calamares/` | The installer configuration: `settings.conf`, per-module configs in `modules/`, and the purple branding in `branding/macksieos/`. At build time this is copied to `/etc/calamares` in the live system. |
| `build-macksieos-iso.sh` | Builds the ISO (see below). |
| `test-macksieos-iso.sh` | Boots the ISO in QEMU with UEFI firmware for a smoke test. |
| `out/` | Build output: the `.iso` and its `.sha256` (git-ignored). |

The build does **not** fork the stock Arch ISO profile. At build time
it copies the stock `releng` profile from the `archiso` package, then
applies this folder on top: our package list replaces the profile's,
`overlay/` merges into its `airootfs`, and `calamares/` is added.

## Build it

The build runs on a Fedora host, inside a privileged Podman container
running the official Arch Linux image (the build host needs no Arch
tools of its own). The one thing the host needs is Podman — the
founder's single sudo command:

```sh
sudo dnf install -y podman
```

Then, from this folder:

```sh
./build-macksieos-iso.sh
```

The script checks for Podman (and prints the command above if it is
missing), pulls the Arch image, assembles the profile, runs
`mkarchiso` in the privileged container, and leaves
`out/macksieos-<date>-x86_64.iso` plus its SHA-256 in `out/`.
It is idempotent (the work directory is rebuilt from scratch each run)
and fail-loud (any failed step stops the build with an error).

## Test it in a VM first

Still on the Fedora host (one more optional package set, only for
testing):

```sh
sudo dnf install -y qemu-system-x86 edk2-ovmf
./test-macksieos-iso.sh
```

This starts QEMU with OVMF (UEFI) firmware, 4 GiB RAM, the ISO as a
CD-ROM, and a scratch 24 GiB virtual disk (`out/test-disk.qcow2`,
created on first run and kept between runs). Boot the live desktop,
run the installer onto the virtual disk, then boot the virtual disk
(remove the ISO or pick the disk in the boot menu) and confirm the
installed system comes up on its own — including with the NVRAM entry
deleted, which is the fallback-file test.

## Write the USB

Write the ISO to a USB stick with any raw-image writer. With `dd`
(double-check the device — this erases it):

```sh
sudo dd if=out/macksieos-<date>-x86_64.iso of=/dev/sdX bs=4M status=progress oflag=sync
```

Boot the target machine from the stick (UEFI mode), and follow
"How the install works" above.

## After install, per machine

- Run `tailscale up` once to join the machine to the tailnet.
- Pair Syncthing and Deskflow with the other machines.
- Drop in the Macksie Core and desktop-app binaries
  (`~/.local/bin/macksie-core`, `~/.local/bin/macksie`); their service
  and autostart entries are already in place.

## Known items to verify at first build

A few configuration details follow the documented upstream formats but
can only be confirmed against the live tools at build/VM-test time.
They are marked `# VERIFY-AT-BUILD` in the files themselves:

- How the current `releng` profile creates its live user, and pruning
  its live-only leftovers (the build script lists the known ones).
- Whether Calamares' `users` module accepts the pre-set username
  quietly when the user already exists in the copied live filesystem.
- The exact OVMF firmware paths on the Fedora test host.
- The Calamares `shellprocess` per-command `chroot` flag spelling.

None of these change the design; they are the checklist for the first
build-and-VM-test pass.
