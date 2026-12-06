# Master plan v2 — consolidating everything

**Written by:** Claude, 2026-08-01. Supersedes `MASTER_PLAN_V1.md` for
sequencing. Companion to `OPERATIONS_LOG.md`, which records what was actually
done to the machines.

---

## Part 1 — Unfinished work found in the tree

Things that exist, took real effort, and are not currently reachable or
running. Listed so nothing gets rebuilt that already exists.

| Where | What it is | State | Verdict |
|---|---|---|---|
| `nodes/` | Compose stack running Maxwell and Scarlett as always-on Cores | **deployed and healthy on the server, 39h uptime** | keep — but see the landmine below |
| `core/src/harp.rs` | Audio Ward backend, 488 lines | **wired today** | done |
| `core/src/backup.rs` | 554 lines, export/import/restore | no routes | Sanctuary — wire next |
| `core/src/value.rs` | 466 lines, payment splits | no routes, **no store** | Treasury — needs persistence first |
| `core/src/security_log.rs` | 581 lines, signed security ledger | no routes | Sentinel |
| `core/src/continuity.rs` + `replicator.rs` | 1,630 lines, 2-of-3 erasure coding | tested, passing, **no routes** | Chronicle + Sanctuary. The redundancy answer. |
| `core/src/compute.rs` | 499 lines, compute offers/jobs | no routes | unclear — Dame-adjacent, decide |
| `tools/dame/` | A **second** Dame, in Rust — "development companion" producing project reports | unfinished | decide: finish, or fold into the Python Dame |
| `experiments/.archive/overnight/` | event-envelope, interop-fixture, module-manifest, **offline-sync/reconcile.py** | archived Python | mine for ideas; `offline-sync` overlaps Macksie Notes |
| `protocol/` | 8 spec files: COM, FEDERATION, GOVERNANCE, IDENTITY, KIN, MESSAGING, SYNC, VAULT | prose specs | reconcile against the code — they may have drifted |
| `plugins/plugins.json` | one file | stub | Guild Ward |
| `linux/` | 2,682 files | unexamined | audit before it rots |

### The landmine

`nodes/compose.yaml` sets `MACKSIE_DIRECTORY_URL` and
`MACKSIE_PUBLIC_ADDRESS` to `http://`. Today's Core **refuses plain HTTP for
both**. The running containers are on an older binary and are fine; the next
rebuild breaks them exactly as it broke megadesk.

**Fix the compose file before anyone rebuilds it**, not after.

---

## Part 2 — Everything decided today

Recorded as documents, none implemented yet except where noted:

| Decision | Document |
|---|---|
| Pocket / Treasury wallet | `TREASURY_POCKET_SPEC_V2.md` |
| Offline transfer via timelocked notes | `POCKET_OFFLINE_NOTES_V1.md` |
| Monthly verification without an overlord | `KIN_ATTESTATION_RECOVERY_V1.md` |
| Own transport, dropping Tailscale | `MACKSIE_MESH_TRANSPORT_V1.md` |
| Storage layout across seven drives | `STORAGE_ORGANIZATION.md` |
| Surviving drive and machine failure | `REDUNDANCY_PLAN.md` |
| Kiosk appliance instead of Macksie OS | `KIOSK_NODE_V1.md` |
| What actually happened to the machines | `OPERATIONS_LOG.md` |

Macksie OS is now a **separate project**. Scope is the Linux app and the
Android app.

---

## Part 3 — The three-node lab

Reconciling what was asked for with what already runs.

| Identity | Runs on | Surface | Now |
|---|---|---|---|
| **maxwell** | megadesk | Linux app — *primary, where the 520 GB lives* | container on server |
| maxwell (2nd device) | megadesk | Android VM | not built |
| **scarlett** | server | lightweight Linux VM | container on server |
| **dick** | laptop | Linux app, kiosk | not built |

### One change from what was asked

**Maxwell's primary node should be megadesk, not an Android VM.** All 520 GB
of data lives there. If the identity that owns the data is a VM beside it,
Vault, Sanctuary, and the Treasury quorum all get strange — the node that
holds the files is not the node that owns them.

The Android VM stays, as a **second device of the same identity**. That is
better testing anyway: it exercises multi-device sync between two devices of
one identity, a path currently covered only by unit tests.

### Scarlett as a protected child

The charter rule that nothing has yet tested:

> Protected-child status is private account policy, never a public label.

So parental features must not produce a publicly visible "child" flag, must
not appear in Directory responses, and must not be inferable from federation
traffic. This is a real implementation constraint and the first genuine test
of it.

---

## Part 4 — Backups, per machine

Target: **any two drives, or any one whole machine, can die with no loss.**
Arithmetic in `REDUNDANCY_PLAN.md`. Protected set is ~520 GB, ~350 GB after
restic compression.

| Machine | Holds | Backed up to | Status |
|---|---|---|---|
| megadesk | the 520 GB primary set | Seagate 931 GB *(empty)* + server HGST | **neither exists** |
| server | containers, `~/git`, configs | `/mnt/backup` + megadesk + USB | failing since 07-31 |
| laptop | Dick's data, once it exists | megadesk + server | not built |

### Order

1. `First Video` lands and is verified. *Running.*
2. Recordings off the SSD — 44 GB.
3. **megadesk restic repo on the empty Seagate.** Largest hole.
4. Run the three staged server scripts.
5. megadesk → server HGST job. Second machine covered.
6. **Test one real restore from every repository.** Never done.
7. Laptop measured and added.
8. Offsite: rotated USB, a drive elsewhere, or a peer's node.

Steps 1–6 reach "two drives or one machine". Step 8 is the only one that
survives a fire.

---

## Part 5 — The ten steps, updated

Revised from `TEN_STEPS_TO_A_PRODUCT.md` with today's findings.

1. **Data safety.** Steps 1–6 above. Outranks every feature.
2. **Directory on HTTPS.** One proxy host entry —
   `directory.macksie.com` → `macksie-directory:7400`. TLS and DNS already
   work; nginx just returns 404. **Smallest task, most things waiting.**
3. **Fix `nodes/compose.yaml`** for the HTTPS requirement before a rebuild
   breaks the live nodes.
4. **The three-node lab.** Maxwell on megadesk, Scarlett VM on the server,
   Dick on the laptop. Closes the last SKIP in the readiness sweep.
5. **Wire the unreachable Wards.** Sanctuary (`backup.rs`), Sentinel
   (`security_log.rs`), Chronicle (`continuity.rs`). Harp is done; that is
   the template.
6. **Sync worth the name.** Today it moves messages and device lists only.
   Vault files, Ward data, and wallet state all need it. Prerequisite for
   everything below.
7. **Treasury, on-chain, testnet.** Pocket and Treasury models, receive and
   send, watch-only on the desktop.
8. **Macksie Notes.** Timelocked offline transfer. Needs step 7.
9. **Attestation and recovery.** Monthly verification, n-of-m recovery.
10. **The thing strangers can use.** LICENSE, an install path that is not
    `cargo build`, honest first-run, recovery that works when the user has
    lost both the device and the password.

---

## Part 6 — Tracking

- `OPERATIONS_LOG.md` — append-only, newest first, exact commands. What
  changed on the machines. Every agent appends.
- `docs/HANDOFF_*.md` — one per delegated task, with its report written back
  into the same file.
- Git — the repo. 30 commits today.

**Verify agent reports.** Three of Gemini's contained claims that were not
true: screenshot paths that did not exist, "no hardcoded hex" when one was
added, and line counts off by 3×. The work was good; the self-reporting was
not. Read the diff, not the summary.

---

## What is actually blocking what

```
Directory HTTPS  ──┬──▶ phone node
   (one entry)     ├──▶ laptop node
                   ├──▶ Kin between people
                   └──▶ federation on megadesk

sync worth the name ──┬──▶ Vault replacing Nextcloud
                      ├──▶ wallet across devices
                      └──▶ Ward data on more than one screen

data safety ──▶ everything, because losing it ends the project
```
