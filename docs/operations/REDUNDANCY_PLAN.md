# Surviving drive and machine failure

**Written by:** Claude, 2026-08-01. Numbers measured today, not estimated.

Target, as asked: **lose two or three drives and lose nothing. Lose the
server, megadesk, or the laptop entirely and lose nothing.**

That is achievable. It is a capacity problem with a specific answer, so here
is the arithmetic before the plan.

---

## What actually has to be protected

| | Size |
|---|---|
| megadesk `/mnt/STORAGE`, excluding the server's restic repo | 277 GB |
| `First Video`, once the copy lands | 146 GB |
| megadesk `/home`, excluding build output | 98 GB |
| **Protected set** | **≈ 520 GB** |

Deliberately **not** protected:

- Build output — `target/`, `node_modules/`, `app/build/`. Regenerable.
- The 623 GB `restic-storage` repo on megadesk. It is a *derivative* of the
  server; backing up a backup wastes a terabyte.
- The 345 GB of games deleted on purpose.
- Nextcloud's 181 GB trash — kept for now, but it is deleted files, not the
  primary set.

520 GB is a very manageable number. That is the good news.

---

## Failure domains, which is what actually matters

Two drives in one machine are **not** two failure domains. One power supply,
one motherboard, one room, one spilled drink. Counting them separately is how
people end up surprised.

| Domain | Drives |
|---|---|
| **megadesk** | 223 GB SSD · 931 GB Seagate · 2.7 TB Hitachi |
| **macksie-server** | 111 GB SSD · 1.8 TB WDC *(failing)* · 931 GB HGST · 118 GB USB |
| **laptop** | unknown — not yet measured |
| **the house** | all of the above |

The last row is the one people forget. Fire, theft, or a flood takes every
drive you own at once, and no amount of local redundancy helps.

---

## Plan A — three copies, two machines. Do this now.

| Copy | Where | Holds |
|---|---|---|
| Live | megadesk Hitachi 2.7 TB | the working data |
| Backup 1 | megadesk Seagate 931 GB *(empty)* | restic of live |
| Backup 2 | server HGST 931 GB | restic of live |

520 GB compresses and deduplicates to roughly 350 GB in restic — measured
from the existing repo, where the server's 967 GB became 623 GB. The server's
HGST has 488 GB free, so it fits, with room that will get tight over time.

**Survives:**

- **Any two drives.** Any two of the three can die.
- **megadesk entirely** — the server holds a full copy.
- **The server entirely** — megadesk holds two.

**Does not survive:** the house. And three specific drive failures, if they
happen to be exactly those three.

## Plan B — add the laptop. Third machine, third domain.

Once the laptop is reachable, it becomes a third full copy. Then any *three*
drives can fail, provided they are not all three copies, and any single
machine can be lost entirely.

I need its disk size to size this properly. SSH is currently closed on it.

## Plan C — offsite. The only answer to fire.

Three options, in order of how likely they are to actually happen:

1. **Rotate the emergency USB.** It is 118 GB — too small for 520 GB, but it
   holds the irreplaceable ~500 MB. Keep a second stick at work or a
   relative's house and swap them monthly. Cheap, and covers what cannot be
   re-obtained.
2. **A drive at another address.** A 1 TB disk in a drawer at a family
   member's house, updated when you visit. Unglamorous and effective.
3. **A friend's Macksie node.** Which is the whole point of the next section.

---

## What Macksie already has, unused

`core/src/replicator.rs` and `core/src/continuity.rs` — 1,630 lines,
tested, passing — already implement exactly this problem:

> compress → encrypt with a fresh key → **2-of-3 erasure code** → distribute
> opaque fragments to peers

The three-peer drill passes today as part of the readiness sweep: fragment,
replicate to two peers, take one offline, mutate, restore, prove repair, no
resurrection, identical Merkle roots across all three.

Two things about that matter here:

**It is more efficient than copying.** Three full copies of 520 GB costs
1.5 TB. A 2-of-3 erasure code costs about 780 GB for the same tolerance —
any one of three fragment-holders can vanish and everything reconstructs.

**The peers hold fragments, not files.** A storage peer cannot read what it
stores; it never receives object keys. That is what makes "keep a copy at
your sister's house" a thing you can actually ask someone to do.

This is the durable answer, and it is already written. It needs wiring to
real storage rather than test fixtures — which is Sanctuary Ward's job, and
sits in step 7 of the product plan.

---

## Honest limits

- **RAID is not a backup and is not in this plan.** It survives a drive, not
  a deletion, not ransomware, not a mistake. Restic snapshots survive all
  four.
- **Restic snapshots are not instant.** A daily job means up to 24 hours of
  new work is single-copy. Hourly for the small irreplaceable set closes most
  of that.
- **A backup you have never restored is a rumour.** Every restore path in
  this document must be tested once, deliberately, before it counts. This has
  never been done here.
- **520 GB grows.** `First Video` alone was 146 GB. Recheck the arithmetic
  when the protected set passes 700 GB, because the server's HGST runs out
  first.

---

## Order of work

1. `First Video` lands, verified against 146 GB. *In progress.*
2. Move the 44 GB of recordings off the SSD to `/mnt/STORAGE/Recordings`.
3. **Build the megadesk restic repo on the empty Seagate.** Largest hole.
4. Run the three staged server scripts.
5. Add a megadesk → server HGST restic job. Second machine covered.
6. **Test one real restore from each repository.**
7. Measure the laptop, add it as the third domain.
8. Decide offsite: rotated USB, a drive elsewhere, or a peer's node.
9. Later: wire `replicator.rs` to real storage and let Sanctuary do this
   natively, at 1.5× instead of 3×.

Steps 1 to 6 get to "two drives or one machine can die". Step 7 gets to
three. Step 8 is the only one that survives the house.
