# Macksie OS — a minimal, hardened Fedora-based Linux distribution where
# Macksie is the operating system.
#
# Project 6 of the Macksie master plan. See docs/projects/06-macksie-os.md,
# docs/MACKSIE_ONE_APP_OS_V1.md ("Macksie OS for Linux", Proof 2) and
# docs/MASTER_PLAN_V1.md.

## What this tree is

```
os/
  build.sh                 build the qcow2 image (+ --iso) from the kickstart
  iso-build.sh             bootable self-contained installer ISO (podman/lorax)
  kickstart/macksie-os.ks  slim Fedora kickstart (kernel hardening, no bloat)
  etc/                     overlay staged into /etc of the image:
    systemd/system/          hardened macksie-core.service + firstboot/update/
                             recovery units + recovery target
    nftables.conf            default-deny inbound firewall (only 7332 + mesh
                             UDP + loopback + sshd)
    sysctl.d/99-macksie-hardening.conf
    dnf/dnf.conf             appliance dnf hardening
    sudoers.d/macksie-recovery   narrow NOPASSWD escape list for the kiosk user
    grub.d/10_macksie-recovery   boot-time "System Recovery" grub entry
    macksie/release-key.pub  OTA release public key (placeholder; the build
                             stages the real dev/production key)
    os-release.macksie       appliance os-release FRAGMENT (Fedora stays
                             authoritative in /etc/os-release)
  usr/local/sbin/          the OS plumbing:
    macksie-firstboot       first-boot wizard: identity create/import + key
                            backup + announce (macksie-firstboot.service)
    macksie-ensure-state    per-install TLS/systemd credential + state guard
    macksie-update          signed OTA: check/stage/apply/rollback/status
    macksie-recovery        full-screen recovery menu (boot-time + launcher escape)
    macksie-backup          encrypted identity export/import wrapper
    macksie-status          honest status incl. /api/v1/sanctuary/status
    macksie-announce        node announcement/discovery status (honest)
  usr/share/macksie/core.json   default OS Core config (TLS LAN 7332 + mesh)
  session/                 launcher session: minimal sway kiosk into the
                           dashboard at http://127.0.0.1:7331
  updates/                 OTA format, sign-update.sh, docs (os/updates/README.md)
  images/                  build output (gitignored)
```

## How the pieces work

1. **Minimal hardened image.** `os/kickstart/macksie-os.ks` installs a slim
   Fedora 44 base: root account locked, kiosk user `macksie`, no passwords,
   SELinux permissive pending a real policy module (systemd hardening +
   filesystem 0700/0600 + nftables do the enforcement in v1), kernel
   hardening via sysctl, dnf keepcache off, no GUI bloat (sway + firefox only).
2. **Core as the OS service.** `macksie-core.service` is the hardened copy of
   `deploy/macksie-core.service`: dedicated user, ProtectSystem=strict,
   PrivateTmp, NoNewPrivileges, MemoryDenyWriteExecute, restricted syscalls,
   only AF_UNIX/AF_INET/AF_INET6, RUST_BACKTRACE removed. A prerequisite
   oneshot creates unique per-install systemd key credentials and Ed25519 LAN
   TLS material before Core starts. OTA drop-ins can swap the Core binary
   without bypassing either credential.
3. **Launcher session.** Autologin on tty1 -> `macksie-session` -> sway ->
   firefox --kiosk at the local dashboard. `Mod4+Shift+R` is the explicit
   escape into recovery.
4. **Update + recovery.** Signed manifests verified with
   `/etc/macksie/release-key.pub`; slot layout under `/var/lib/macksie/slots`;
   `macksie-update check|stage|apply|rollback`; recovery screen reachable from
   grub or the launcher; encrypted identity export/import via `macksie-backup`;
   independent recovery-slot enrollment and replacement-device rebind; honest
   redundancy via `/api/v1/sanctuary/status`.
5. **VM acceptance.** `scripts/os-acceptance.sh` boots the image, waits for
   provisioning, then runs pairing / message / album-sync tests against a
   desktop Core node.

## Building (code-complete; needs a build machine with these)

- Host: Fedora/RHEL-class with `virt-install`, `virsh` (qemu:///system),
  `curl`, `jq`, `python3`, `cargo` (for the core release binary), KVM, and
  the libvirt `default` NAT network. ~15 GB free, network to
  dl.fedoraproject.org.
- `--iso` additionally needs a rootless `podman` (lorax-tools in a container).

```bash
# 1. build the qcow2 image (downloads the Fedora netinst ISO + base packages)
os/build.sh --version 0.1.0 --acceptance --force

# 2. (optional) build the self-contained installer ISO
os/build.sh --version 0.1.0 --acceptance --iso --force

# 3. run the VM acceptance suite against a desktop Core node
scripts/os-acceptance.sh --image os/images/macksie-os-*.qcow2
```

A full build downloads ~1.2 GB (netinst ISO) plus ~1.5-2 GB of packages and
takes on the order of 30-60 minutes on a decent machine. This host (megadesk)
has KVM + libvirt + podman and the netinst ISO is already cached, so the build
was attempted here; see `docs/projects/06-macksie-os.md` Status for what
actually completed.

## Hardened `macksie-core.service` (vs deploy/macksie-core.service)

| | deploy/ (desktop) | os/etc/systemd/system |
|---|---|---|
| user | caller | dedicated `macksie` |
| ProtectSystem | – | strict (+ ReadWritePaths for state/slots) |
| ProtectHome | – | read-only (+ ReadWritePaths state) |
| PrivateTmp | – | yes |
| NoNewPrivileges | – | yes |
| RUST_BACKTRACE | 1 | removed |
| syscalls/address families | – | @system-service, native arch, 3 families |
| ExecStart | %h/.local/bin | slot-aware (OTA-swappable) |

The `deploy/` unit is owned by P3 and is NOT modified by this project.

## Security notes / honest limits (v1)

- SELinux is **permissive**: no policy module exists yet for a user-spawned
  network service. Enforcing is the target; this is tracked as a known gap.
- sshd is **off** by default; it is enabled only when a build is made with
  `--acceptance` (lab harness) and an SSH public key is injected at build
  time (never a hardcoded secret).
- Rollback is software-slot only (no kernel A/B in v1); slots are not
  auto-GC'd.
- A restored/re-provisioned node cannot erase copies that already replicated
  elsewhere — every UI/script in this tree says so, per the honest-state rule.
- The per-install software credential protects `keys.json` at rest and enters
  Core through systemd's credential boundary. It is not represented as a TPM
  or hardware guarantee. The independent recovery passphrase must be moved off
  the device; keeping the handoff sheet beside the backup defeats recovery
  separation.
- LAN port 7332 is TLS-only on the OS image. The certificate is self-signed and
  pinned/verified through signed node metadata or the explicit pairing
  ceremony; acceptance never disables certificate verification.
