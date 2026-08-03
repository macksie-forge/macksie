# Storage, data migration, and the road to a Macksie node

**Written by:** Claude, 2026-08-01. Facts verified on both machines today.

---

## The finding that matters

**The 2 TB drive in macksie-server is genuinely failing. You were right.**

`/dev/sda` — WDC WD20EARS, mounted at `/storage`:

| SMART attribute | Raw value | Meaning |
|---|---|---|
| Reallocated_Sector_Ct | **77** | 77 sectors already died and were remapped |
| Current_Pending_Sector | **8** | 8 sectors failing right now, awaiting remap |
| Offline_Uncorrectable | **7** | 7 sectors unreadable — data there is already gone |

SMART's overall verdict still says "PASSED", which is why nothing alerted
you. That headline is close to useless — it only trips when a drive is
minutes from death. The attributes above are what matter, and a drive with
pending *and* uncorrectable sectors is actively shedding data.

**All 967 GB of your Nextcloud data is on that disk.** It is the only copy
that is live.

### Why this is not an emergency

There is a **623 GB restic backup on megadesk**, at
`/mnt/STORAGE/restic-storage`, with a snapshot from **08:57 today**. Your
data is not hanging by one thread. But that backup pipeline is currently
degraded (see below), so the safety margin is shrinking, not growing.

---

## What you actually have

Seven devices. Here is the truth of them, not the recollection:

### megadesk

| Device | Size | Model | Now | Free |
|---|---|---|---|---|
| `sdb` | 223 GB SSD | PNY CS900 | `/` and `/home` (btrfs) | 68 GB (70% full) |
| `sda` | 931 GB HDD | Seagate ST1000DM003 | `/mnt/macksie-storage` | **870 GB — essentially empty** |
| `sdc` | 2.7 TB HDD | Hitachi HUA723030ALA640 | `/mnt/STORAGE` | 1.7 TB free |

Note: your SSD is 223 GB, not 128 GB, and the big drive is 3 TB, not 2 TB.

### macksie-server

| Device | Size | Model | Now | Free |
|---|---|---|---|---|
| `sdb` | 111 GB SSD | Samsung 840 | OS | — |
| `sda` | 1.8 TB HDD | WDC WD20EARS | `/storage` — **FAILING** | 773 GB |
| `sdd` | 931 GB HDD | HGST | `/mnt/backup` | 488 GB |
| `sde` | 118 GB USB | DUO LINK | unmounted | all |

---

## Target layout

The principle: **the failing disk holds nothing irreplaceable, and megadesk
becomes the node.** The server's job shrinks until it only keeps
`macksie.com` reachable.

### megadesk — the Macksie node

- **223 GB SSD** — OS and `/home`. Keep it lean; it is 70% full already.
- **931 GB Seagate (empty today)** — **this becomes the Macksie node's data
  store.** Your Nextcloud data lands here, and later this is what
  `maxwell.macksie.com` actually serves. It is empty precisely because it has
  been waiting for this.
- **2.7 TB Hitachi** — backups and media. Already holds the 623 GB restic
  repo. Room for the node's snapshots too.

### macksie-server — eventually just the domain

- **111 GB SSD** — OS, nginx, the Directory. That is the whole future job.
- **1.8 TB WDC** — **retire it.** Move data off, then stop trusting it.
  Acceptable last use: scratch space you would not miss.
- **931 GB HGST** — local backup, as now.
- **118 GB USB** — emergency recovery set (~500 MB of irreplaceable things).

### Why not just move a drive into the server?

Because the direction of travel is *away* from the server. Every hour spent
making the server a better file host is spent on the thing you are trying to
retire. megadesk is where the node lives, so that is where the data should
land.

---

## Nextcloud → Macksie migration

967 GB, one user (`Macksie`), living in `/storage/nextcloud-data` on the
failing disk, served by a Docker container.

The migration is deliberately boring, because the data matters more than
elegance:

1. **Get a verified backup first.** Never move data whose only copy is on a
   dying disk.
2. **Copy, do not move.** The source stays until the destination is proven.
3. **Re-point Nextcloud at the new location** — it keeps working exactly as
   it does now, just on healthy storage. Nothing about your daily use
   changes.
4. **Only then** import into Macksie's Vault Ward, once Vault can actually
   hold it.
5. **Only then** decommission the failing disk.

Step 3 is the one that buys safety. Steps 4 and 5 can wait months.

**Nextcloud is not the enemy here.** It should keep running until Macksie
can genuinely replace it. Turning it off early means losing sync on your
phone and laptop in exchange for nothing.

---

## The dedicated phone

A phone running Macksie permanently is a real node, and it changes what
"online" means for `maxwell.macksie.com`. Two things must be true first:

- The Android app has to survive being backgrounded for days. Right now it
  compiles; that is all that is proven.
- The Directory has to serve HTTPS, because Core refuses plain HTTP now.
  This is what currently blocks federation on your machine.

---

## Health monitoring gap

`macksie-smart-check.timer` runs daily and has been faithfully logging that
your disk is dying since at least 31 July. **Nothing told you.** It writes to
the journal and stops there.

A check nobody reads is not monitoring. This needs to reach you — a
notification, an email, anything. Sentinel Ward is exactly the right home for
it once it exists.

---

## Real hardware instead of VMs

Better idea, and not just for convenience. The **one remaining gap** in the
readiness sweep is exactly this:

> SKIP — identical RUNTIME behavior across surfaces not proven by this
> script. That is the real Step 10 interop lab: an OS node, a desktop app and
> a phone on one identity, grants flowing every direction.

Three always-on machines closes it for real, in a way ten VMs on one host
never could:

| Machine | Role | Surface |
|---|---|---|
| megadesk | primary node, owns the data | Macksie OS eventually, Linux app now |
| laptop | second node, always on | Linux desktop app |
| phone | third node, always on | Android app over wireless ADB |

Static IPs on the phone and laptop make this a permanent lab rather than
something rebuilt every session. Wireless ADB means the phone stays testable
without being plugged in.

This also gives Beacon something true to show: three real devices on one LAN,
discovered by signed announcement with no IP typed anywhere. That is the
feature working, not a simulation of it.

**VMs are not wasted** — they stay useful for testing Macksie OS installs
destructively, which you should never do to a machine you rely on. But the
interop proof should run on the real three.

### What each machine needs

- **Phone** — the debug APK, developer options, wireless ADB, static DHCP
  reservation. Foreground service must survive doze; that is unproven.
- **Laptop** — the `.deb`, a static reservation, and a Core that starts on
  boot.
- **megadesk** — already there.

All three need the Directory on HTTPS before they can federate, because Core
now refuses a plain-HTTP `directory_url`. That single blocker gates the whole
lab.
