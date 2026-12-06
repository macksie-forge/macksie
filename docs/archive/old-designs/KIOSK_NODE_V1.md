# Kiosk node — a Macksie appliance without Macksie OS

**Written by:** Claude, 2026-08-01.

Target: an always-on laptop that boots straight into Macksie, fullscreen, as
the only thing on the screen. Dick's node.

This is deliberately **not** Macksie OS, which is now a separate project. It
is a normal Fedora install configured so the user never sees Fedora.

---

## Why this is worth doing first

- **An afternoon, not months.** Autostart plus fullscreen gets most of the
  feeling of a dedicated OS immediately.
- **It answers a question nothing else does.** Does the app survive being the
  only thing on a screen for weeks — no restarts, no desktop to fall back to,
  a real person using it daily? Every crash, leak, and stale state gets found.
- **It is a real second person.** Two of Maxwell's own devices exercise
  device-sync. Two *people* exercise Kin, which is the actual product.
- **It is reversible.** Alt-Tab away and it is a laptop again. Nothing is
  destroyed to try it.

Whatever survives this becomes the requirements list for Macksie OS. Whatever
breaks would have broken there too, but harder to debug.

---

## Build

### 1. Core as a service

```bash
sudo dpkg -i Macksie_0.0.1_amd64.deb   # or the Fedora equivalent
systemctl --user enable --now macksie-core.service
loginctl enable-linger dick             # keeps the service up without a login session
```

`enable-linger` is the part people miss. Without it the user service dies when
the session ends, and an "always on" node quietly stops being on.

### 2. The app, fullscreen, on boot

A desktop entry in `~/.config/autostart/` launching the Tauri app. In
`tauri.conf.json`, the window wants `"fullscreen": true` and
`"decorations": false`.

Also worth disabling: screen blanking, automatic sleep, and automatic
updates that reboot without asking.

### 3. Recovery hatch

**Leave one.** A key combination that reaches a terminal, and SSH enabled.
A kiosk you cannot get into is a brick the first time something goes wrong,
and it will.

---

## What this node is for

### It is Dick's

His identity, his Pocket, his data. Not a shared machine and not an
administrative appliance. `dick.macksie.com` already exists as a test
identity and there is a `macksie-dick-test` VM, so the identity work is
partly done.

### It is also Maxwell's third failure domain — without reading anything

This is the part worth being precise about, because it looks like a
contradiction and is not.

The charter separates three permissions that are usually conflated:

> Storage, content access, and recovery are three SEPARATE permissions.
> A backup-storage node never gets file keys.

`replicator.rs` implements exactly that: compress → encrypt with a fresh
per-object key → 2-of-3 erasure code → distribute **opaque fragments**. The
holder stores bytes it has no key for and cannot identify.

So Dick's laptop can hold a third of Maxwell's redundancy while being
cryptographically unable to read any of it. No trust is being extended, which
is what makes it a reasonable thing to ask of another person's machine.

It also fixes the arithmetic problem in `REDUNDANCY_PLAN.md`: three full
copies of 520 GB cost 1.5 TB, but 2-of-3 erasure coding costs about 780 GB
for the same tolerance.

---

## Order

1. Enable SSH so the machine can be reached at all — currently closed.
2. Measure its disk. The redundancy plan needs the number.
3. Install the `.deb`, Core running, `enable-linger` set.
4. Create `dick.macksie.com` properly, not as a test fixture.
5. Kin relationship between Maxwell and Dick — propose, accept, both sides
   converge. This is the first two-person test.
6. Kiosk: autostart, fullscreen, no blanking, recovery hatch.
7. Leave it running a week untouched. Log what breaks.
8. Only then: storage grant for erasure-coded fragments.

Step 7 is the one that produces the real findings, and it is the one it will
be tempting to skip.

---

## Prerequisite that blocks step 5

The Directory must serve HTTPS. Core now refuses a plain-HTTP
`directory_url`, which is why federation is currently disabled on megadesk.
Two nodes on different machines cannot form a Kin relationship until that is
fixed.

It blocks the phone too. It is the smallest task with the largest number of
things waiting behind it.
