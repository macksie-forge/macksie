# Storage organization — seven devices, one scheme

**Written by:** Claude, 2026-08-01. Verified against both machines today.

Principle: **every piece of data lives in a named place, and every named
place has exactly one job.** Where something is should answer why it is
there.

---

## The rule that decides everything

> **Nothing that matters exists in only one place.**

Right now three things break that rule. They are the whole to-do list:

1. `First Video` (146 GB) — only on the failing server disk. *Copy running.*
2. megadesk `/mnt/STORAGE` (888 GB) — **no backup at all.** The restic repo
   living on that disk backs up the *server*, not megadesk.
3. `~/.macksie-secrets/backup.key` — one copy, one disk, one building.
   Without it every restic repo is permanently unreadable.

---

## megadesk — the node

### `sdb` · 223 GB SSD · `/` and `/home`

**Job: the operating system and work in progress. Nothing irreplaceable.**

Currently 70% full, and most of that should not be there:

| Item | Size | What it is | Action |
|---|---|---|---|
| `~/*.mp4` | **44 GB** | screen recordings | **move** to `/mnt/STORAGE/Recordings` |
| `macksie/core/target` | 17 GB | Rust build output | regenerable — clean when needed |
| `macksie/linux-app/target` | 7.8 GB | Tauri build output | regenerable |
| `macksie/core-ffi` | 6.5 GB | Android FFI build output | regenerable |
| `Android` | 7.6 GB | SDK | keep — it is a tool |
| `Downloads` | 6.6 GB | mixed | review by hand |

Recordings are **data** and get moved, never deleted. Build output is **not
data** — it is a cache that a rebuild recreates, and it is the only thing
here safe to remove outright.

Doing both takes the SSD from 70% to roughly 38%.

### `sda` · 931 GB Seagate · `/mnt/macksie-storage`

**Currently empty. Job: megadesk's own backup.**

This is the answer to gap 2 above. A restic repo here backs up
`/mnt/STORAGE` and `/home`. The server's 967 GB compressed to 623 GB in
restic, so megadesk's 888 GB should fit in 870 GB comfortably.

Later, when the node stops being an experiment, this is also the natural home
for the Macksie node's own data store.

### `sdc` · 2.7 TB Hitachi · `/mnt/STORAGE`

**Job: the live library, and the server's backup.**

```
/mnt/STORAGE/
  Documents/     1.8 GB
  Games/         146 GB
  Movies/         75 GB
  Music/          14 GB
  Pictures/       21 GB
  Videos/        8.6 GB
  Macksie/       146 GB   ← First Video landing here now
  Recordings/       —     ← new, for the 44 GB from home
  restic-storage/ 623 GB  ← the server's backup, not megadesk's
```

1.7 TB free. Room for everything planned.

---

## macksie-server — shrinking to just the domain

### `sdb` · 111 GB Samsung SSD · `/`

**Job: OS, nginx, the Directory, the containers.** This is the entire
long-term role of this machine.

### `sda` · 1.8 TB WDC · `/storage` — **FAILING**

77 reallocated sectors, 8 pending, 7 unreadable. SMART still says "PASSED",
which is why nothing warned you.

**Job: nothing, as soon as possible.** Once `First Video` has landed and been
verified, this disk holds no unique data and can be retired. Until then it is
still the live Nextcloud store, so it stays powered and untouched.

Contents worth knowing:

| | |
|---|---|
| Nextcloud files | ~772 GB |
| **Trash** | **181 GB** |
| Old versions | 14 GB |

A fifth of it is deleted files. **Leave the trash alone** — it is recoverable
data and we are not deleting anything.

### `sdd` · 931 GB HGST · `/mnt/backup`

**Job: the server's local restic repository.** 382 GB used. Keep as is.

### `sde` · 118 GB USB · `/mnt/emergency`

**Job: the grab-and-run set.** Identity, keys, `~/git` bare repos, SSH keys,
systemd units — about 500 MB. Hourly. Plus plaintext `RECOVERY.md` readable
on any machine without restic, without the server, and without a password.

---

## Where each kind of thing lives

| Data | Primary | Backup | Third |
|---|---|---|---|
| Identity and keys | megadesk `~/.config/macksie` | USB emergency | server restic |
| Macksie source | `~/macksie` | GitHub + server `~/git` | USB emergency |
| Photos, Music, Movies | megadesk `/mnt/STORAGE` | `/mnt/macksie-storage` | — |
| First Video | megadesk `/mnt/STORAGE/Macksie` | `/mnt/macksie-storage` | server (until retired) |
| Screen recordings | megadesk `/mnt/STORAGE/Recordings` | `/mnt/macksie-storage` | — |
| Server config | server `/etc` | USB emergency | megadesk restic |
| Build output | wherever | **none, deliberately** | — |

---

## Backup schedule

| Job | Source | Destination | When |
|---|---|---|---|
| `macksie-emergency-backup` | server irreplaceables | USB | hourly |
| `macksie-backup-local` | server `/storage` | server `/mnt/backup` | daily |
| `macksie-backup-remote` | server `/storage` | megadesk `/mnt/STORAGE` | daily |
| **`megadesk-backup`** | `/mnt/STORAGE` + `/home` | `/mnt/macksie-storage` | **daily — to build** |

The last row does not exist yet and is the largest remaining hole.

---

## Naming

Keep it boring and consistent, because the point of a scheme is that you can
guess where something is a year from now:

- Top-level folders are plural nouns: `Documents`, `Movies`, `Recordings`.
- No spaces in anything created from here on. `First Video` keeps its name
  because renaming it now would break the sync comparison; new things use
  `first-video`.
- Backup repositories are `<what-they-back-up>-restic`, not `restic-storage`.
  Renaming the existing one is cosmetic and can wait.

---

## Order of operations

1. `First Video` lands and is verified against the server. **In progress.**
2. Move the 44 GB of recordings off the SSD.
3. Build the megadesk restic repository on the empty Seagate.
4. Run the three staged server scripts — backup fix, USB setup, USB timer.
5. Verify a real restore from each repository. **A backup you have never
   restored is a rumour.**
6. Only then: decommission Nextcloud, and retire the failing disk.

The Nextcloud client stays stopped throughout, so a stalled two-way sync
cannot propagate deletions in either direction.
