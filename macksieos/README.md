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

Under the hood it is Arch Linux + LXQt, kept deliberately light but
full-featured (founder order 2026-12-07): LibreOffice, VLC,
and CUPS printing (driverless) are IN. Firefox, Moonlight (game
streaming), Syncthing, Deskflow (keyboard/mouse sharing), Tailscale,
and the Macksie desktop app's runtime are in.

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
- **Macksie is the face.** The desktop app and Macksie Core are baked
  into the image (`~/.local/bin/macksie`, `~/.local/bin/macksie-core`,
  re-baked 2026-12-13 from the live binaries: macksie sha256
  `5c77a210…42f59a6`, macksie-core `3bea5825…e61351`). Core is an
  enabled user service (`macksie-core.service`, `127.0.0.1:7331`) and
  the app starts from `~/.config/autostart/macksie-app.desktop`, so the
  first thing on screen is Macksie. It works as a troll out of the box:
  no account is needed before the desktop works. Flathub is added as a
  flatpak remote on first boot; RetroDECK and other games are plumbing
  underneath Macksie.

Machine-specific extras (a particular monitor setup, a printer queue,
a second data drive) are **not** in this universal image. They layer on
after install, per machine.

## The look — the OS wears the desktop app's design

MacksieOS mirrors the Macksie desktop app's design system (the
Midnight Garden tokens in the Core tree's `linux-app/dist/styles.css`
and `dist/shared/palette.css`), so the operating system and the app
feel like one thing. The tokens:

| Role | Value | Where it is used |
|---|---|---|
| Window / card white | `#FFFFFF` | panel, windows, menus |
| Ink text | `#0A0A10` | text; Calamares sidebar |
| Quiet text | `#54505F` | secondary text |
| Accent purple | `#5E2B97` | selection, focus, active titlebar, Calamares highlight |
| Accent, darker | `#4B2078` | hover / pressed, visited |
| Deep purple | `#3B1A66` / `#2A1050` / `#120A1F` | greeter tone, wallpaper stage |
| True black | `#050308` | greeter and desktop background |
| Lavender wash | `#F5F0FC` / `#F3EEFA` | alternate rows, wallpaper disc |
| Lavender hairlines | `#DCCFF0` / `#CFC5DF` / `#E8E3F0` | borders, separators |
| Error / OK | `#B3261E` / `#1E7B34` | status text only |
| Brass | `#9A7B24` / `#6F560F` / `#F1E3AE` | **butterfly/Xu artwork only, never chrome** |

The interface font is **Inter**, the app's own body font (with
Georgia kept as the display serif in the app itself). Where each
piece of the look lives:

- **Wallpaper** — `overlay/usr/share/macksieos/wallpaper.svg`:
  the app's own Xu butterfly mark (extracted from the app shell's
  `--xu-mark` artwork; also shipped standalone as
  `xu-butterfly.svg` beside it), centred on a lavender disc over
  a true-black stage. The build renders the SVG to `wallpaper.png`;
  `pcmanfm-qt`'s settings (`overlay/home/maxwell/.config/pcmanfm-qt/`)
  point at the PNG and fall back to true black.
- **LXQt theme** — `overlay/usr/share/lxqt/themes/macksieos/`:
  per-component stylesheets (`lxqt-panel.qss`,
  `lxqt-notificationd.qss`, `lxqt-runner.qss`) in the tokens above.
  The live user's `~/.config/lxqt/lxqt.conf` selects the theme,
  the Papirus icon theme, and the Inter font; `panel.conf` puts
  one white panel along the bottom; `session.conf` names
  Openbox as the window manager.
- **Qt colour scheme** — the same tokens as a KDE-style scheme:
  `overlay/home/maxwell/.local/share/color-schemes/MacksieOS.colors`,
  inlined again in `overlay/home/maxwell/.config/kdeglobals` for
  applications that read it there. Purple is the selection and
  focus colour; brass is deliberately absent.
- **Window frames** — an Openbox theme at
  `overlay/usr/share/themes/MacksieOS/openbox-3/themerc`: purple
  active titlebar with white text, lavender inactive titlebar,
  white menus with a purple selection. The user's
  `~/.config/openbox/lxqt-rc.xml` selects it.
- **Sign-in** — the LightDM GTK greeter
  (`overlay/etc/lightdm/lightdm-gtk-greeter.conf`) sits on true
  black (`#050308`) with Inter, echoing the app's sign-in.
- **Installer** — Calamares already wears the purple branding in
  `calamares/branding/macksieos/`.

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

**Which machine builds.** The canonical scaffold is the minidesk
original; the founder's build command is run there:
`cd /mnt/sdb/build/macksieos-iso && sudo ./build-macksieos-iso.sh`.
This megadesk copy (`/mnt/STORAGE/macksieos-iso`) is the standing
staging copy; the coordinator reconciles it into the minidesk original
before the build. Do not build from this copy.

The build runs on a Fedora host, inside a privileged Podman container
running the official Arch Linux image (the build host needs no Arch
tools of its own). The one thing the host needs is Podman — the
founder's single sudo command:

```sh
sudo dnf install -y podman
```

Then, from the scaffold folder on the build machine:

```sh
sudo ./build-macksieos-iso.sh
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
- The Macksie Core and desktop-app binaries are already baked in
  (`~/.local/bin/macksie-core`, `~/.local/bin/macksie`), with their
  service and autostart entries; later updates replace those files.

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
- The wallpaper render step: render
  `overlay/usr/share/macksieos/wallpaper.svg` to `wallpaper.png`
  (1920×1080, e.g. `rsvg-convert -w 1920`) into the same directory
  of the image. (pcmanfm-qt may accept the SVG directly if the Qt
  SVG image plugin is present in the build — the PNG is the safe
  path, and the paper `BgColor` covers any gap.)
- The LXQt theme details: that the installed LXQt version reads
  `lxqt-panel.qss` / `lxqt-notificationd.qss` / `lxqt-runner.qss`
  from `/usr/share/lxqt/themes/macksieos/`, the widget names those
  stylesheets target, the `panel.conf` key spellings (position,
  custom background/font colours), and that `lxqt.conf` is where
  the theme/font selection is honoured.
- Which colour-scheme source the installed Qt stack honours under
  LXQt (the `.colors` file, `kdeglobals`, or the LXQt palette) —
  the values agree everywhere, so this is about pruning, not fixing.
- The partial Openbox `lxqt-rc.xml`: if the installed Openbox wants
  a complete config, copy the stock `/etc/xdg/openbox/rc.xml` and
  change only the theme name and fonts, as the file's own comment
  describes.

None of these change the design; they are the checklist for the first
build-and-VM-test pass.
