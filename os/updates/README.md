# Macksie OS update + recovery design (v1)

This tree implements step 4 of the Project 6 brief: **signed OTA updates with
rollback, a recovery screen, encrypted identity export/import, and honest
redundancy reporting**.

## Principles

- **Fail-closed verification.** A node will not download, stage, or apply an
  update whose `manifest.json` does not carry a valid Ed25519 signature from
  the release key baked into the image at `/etc/macksie/release-key.pub`.
- **Slots, not a single mutable binary.** Payloads are extracted into
  `/var/lib/macksie/slots/<version>/`; the active slot is selected by a
  systemd drop-in (`macksie-core.service.d/slot.conf`) pointing
  `ExecStart` at that slot's binary. Identity and data live *outside* the
  slots (`/home/macksie/.config/macksie`, `/var/lib/macksie`), so update and
  rollback never touch user data.
- **Honest state.** `macksie-update status`, `macksie-status`, the recovery
  screen and the dashboard report exactly what Core reports via
  `/api/v1/sanctuary/status` and `/api/v1/kin/delivery-status`. Nothing is
  declared "synced" or "restored" unless the API says so, and the UI is
  explicit that a downloaded copy can never be erased remotely.

## The update channel

A channel is a directory (or http(s) URL) containing:

```
manifest.json     signed metadata: version, payload, payload_sha256, size
manifest.sig      raw 64-byte Ed25519 signature over manifest.json bytes
<version>/payload.tar.gz   the payload (sha256 must match manifest)
```

Payload layout (extracted at the slot root):

```
usr/local/bin/macksie-core   optional: new core binary (swaps the service)
post-install.sh              optional: root hook run at apply
version                      slot version metadata
release-notes.md             shown by macksie-update status
```

## Signing (build side, offline)

```bash
openssl genpkey -algorithm Ed25519 -out release-signing-key.pem
openssl pkey -in release-signing-key.pem -pubout -out release-key.pub

# assemble a payload tarball, then:
os/updates/sign-update.sh \
    --key release-signing-key.pem \
    --payload payload.tar.gz \
    --version 0.2.0 \
    --repo /var/lib/macksie/update-repo
```

`os/build.sh` generates an ephemeral **development** keypair under
`os/images/` (gitignored) and stages its public key into the image, so a lab
build can be updated end-to-end. A production build replaces
`os/etc/macksie/release-key.pub` (the committed file is a documented
placeholder) with the real Macksie release public key. The private key is
held offline and must never be committed.

## Node-side commands (all fail closed)

```
macksie-update check        # fetch+verify manifest, report if update exists
macksie-update stage        # verify signature, download, verify sha256, extract
macksie-update apply        # activate slot, swap drop-in, restart core
macksie-update rollback     # return to the previous slot (data untouched)
macksie-update status       # JSON: os_version, active slot, staged, sanctuary
```

A `macksie-update.timer` checks daily; `macksie-update.service` applies a
staged update. The recovery screen wraps all of the above.

## Recovery screen

`/usr/local/sbin/macksie-recovery` — full-screen menu on tty1 with: return to
Macksie, stage+apply update, roll back, encrypted identity backup/restore
(`macksie-backup`), honest status + `/api/v1/sanctuary/status`, provision
again (factory reset of identity state), rescue shell, reboot, power off.

Reachable two ways — both explicit escapes:

1. **Boot time:** grub menu entry *"Macksie OS — System Recovery"*
   (`/etc/grub.d/10_macksie-recovery` → `systemd.unit=macksie-recovery.target`).
2. **From the launcher:** `Mod4+Shift+R` runs `sudo macksie-recovery`
   (allowed by the narrow sudoers rule in `/etc/sudoers.d/macksie-recovery`).

## Honest redundancy reporting

`/api/v1/sanctuary/status` reports the sibling nodes this Core has registered
with the Directory. `macksie-status` and the recovery screen surface it
verbatim. If it says 0 siblings, the UI says 0 siblings — it never claims a
backup exists when none has been verified.

## Known v1 limits (honest)

- Rollback switches software slots; it does not A/B the kernel or
  bootloader. A kernel-level update is future work.
- Slots are not garbage-collected automatically (manual `rm -rf
  /var/lib/macksie/slots/<version>`).
- Update verification uses the system `openssl` Ed25519 path; no hardware
  root of trust yet.
