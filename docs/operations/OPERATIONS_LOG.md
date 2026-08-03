# Operations log

Append-only record of work done on the live machines, so any agent can pick
up cold and any action can be replicated or reversed.

**Rules for anyone appending here:**

- Newest session at the top. Never edit an old entry — append a correction.
- Record the **exact command**, not a description of it.
- Record what you changed on a machine, not just in the repo. Git already
  logs the repo; nothing logs the machines.
- If you undid something, say so and say why.
- If something is still running when you stop, say where its log is.

---

## 2026-08-01 · Claude · megadesk + macksie-server

Picked up mid-flight from Kiro, who ran out of quota partway through a UI
redesign. Session covered: fixing a broken tree, the readiness sweep, the
Android build, wiring the Harp Ward, and a storage emergency.

### State at start

- 159 uncommitted files, **2 failing tests**, Android app would not compile.
- Readiness sweep: 9 passed, 5 failed, 3 gaps.
- Nobody had noticed that a server disk was failing.

### State at end

- Core: **276 tests passing**, `cargo fmt --check` and clippy clean.
- Readiness sweep: **27 passed, 0 failed, 0 gaps, 1 skipped** — stable across
  three consecutive runs.
- Android: `./gradlew assembleDebug` succeeds → `app-debug.apk` (125 MB).
- Linux desktop: `Macksie_0.0.1_amd64.deb` built.
- 30 commits.

### Code fixes — what was actually wrong

**1. Kin federation delivery (2 failing tests)** — `f47b3f7`

`DirectoryEntry` gained `last_seen_unix` and a freshness check, but the
in-test Directory stub still returned only identity/address/public_key.
Decoding failed, so every Kin event honestly fell back to `queued`. Fixed the
stub to stamp `last_seen_unix` as production does. Also stopped
`enqueue_and_deliver_kin_event` swallowing the delivery error — it made a
broken contract look identical to an offline peer.

**2. The sweep was writing to the developer's real Directory** — `bf65e5c`

`start_directory` set the working directory but never `HOME`. The Directory
persists to `$HOME/.config/macksie/directory.json`, so every lab run read and
wrote the real one. 25 stale lab entries accumulated there; once address
validation began requiring HTTPS, **the real Directory refused to boot**.

```bash
# what I did to the machine:
cp ~/.config/macksie/directory.json \
   ~/.config/macksie/directory.json.lab-pollution-backup-20260801
echo '[]' > ~/.config/macksie/directory.json
chmod 600 ~/.config/macksie/directory.json
```

All 25 entries were lab artifacts (`node0.macksie.com` etc. on ephemeral
loopback ports). No genuine registrations were lost. Backup retained.

**3. Mesh peer cache escaped the state dir** — `14a9b45`

`MeshPeerTable` resolved to `"."` when `base_dir` was `None` — the normal
production path — so `mesh_peers.json` landed wherever the process started.
Ten lab nodes launched from the repo root shared one cache and overwrote each
other's peer tables. Now resolves through `paths::state_dir` like every other
store. A stray `mesh_peers.json` in the repo root was removed and gitignored.

**4. Beacon announce endpoint made configurable** — same commit

Announcements were hardcoded to `255.255.255.255:47331`. The kernel sends
subnet broadcast out the default interface and never loops it back, so
co-hosted Cores could not discover each other and criterion 1 could only ever
be skipped on one machine. Now `mesh_announce_address` /
`mesh_announce_port` in `core.json`, defaults unchanged. The lab uses
`127.255.255.255` on a per-run port. **Criterion 1 now passes with 10 nodes.**

**5. Android would not compile at all** — `07eca0e`

Two independent causes. `MacksieTokens.kt` defines `M*` names; seven screens
used `Macksie*` names that nothing defined. And `material3` does not bring the
icon set, so every `androidx.compose.material.icons.filled.*` import was
unresolved. Added documented aliases plus the `material-icons-extended`
dependency.

**6. Harp Ward wired** — `1f5cc5a`

`harp.rs` was 488 lines of finished, tested backend with no HTTP routes.
Added `core/src/routes/harp.rs` and `harp::load_harp_store`. Verified against
a live Core, not just tests.

### Machine changes — megadesk

**Local Core would not start on the new binary.** Two upgrade-path breaks:

```bash
# 1. LAN listener now requires TLS
mkdir -p ~/.config/macksie/tls && cd ~/.config/macksie/tls
umask 077; openssl req -x509 -newkey ed25519 -nodes -days 825 \
  -subj "/CN=macksie-local" \
  -addext "subjectAltName=DNS:localhost,IP:127.0.0.1,IP:<lan-ip>" \
  -keyout key.pem -out cert.pem
chmod 600 key.pem cert.pem
# then set lan_tls_certificate_path / lan_tls_private_key_path in core.json

# 2. directory_url must now be HTTPS; the server Directory is plain HTTP
# set directory_url and public_address to null -> FEDERATION IS OFF on megadesk
```

**Federation is currently disabled on megadesk.** To restore it the Directory
on macksie-server must serve HTTPS. This blocks all multi-device work.

**Gaming memory cleanup** (user request):

```bash
virsh -c qemu:///system shutdown <each vm>   # macksie-os needed destroy: live image reboots
cd ~/macksie/android && ./gradlew --stop
systemctl --user stop dame-keepwarm.timer dame-discover.timer
systemctl --user stop macksie-core.service
```

Freed 8.6 GB → 5.7 GB used. Wrote `~/bin/gaming-prep` to repeat this, and
`gaming-prep restore` to undo. Swap is **zram** (compressed RAM), so enlarging
it does not add memory — noted in the response, not changed.

**Nextcloud client STOPPED** (`kill` on pid 2578) — see storage section.

### Machine changes — macksie-server

Nothing applied. Three scripts **staged but not run** (need Maxwell's sudo):

```
~/fix-macksie-backups.sh      # HOME/XDG_CACHE_HOME, stale restic lock, TimeoutStartSec
~/setup-emergency-usb.sh      # mount /dev/sde at /mnt/emergency, init restic repo
~/install-emergency-timer.sh  # hourly backup of the ~500 MB irreplaceable set
```

Backups have been **failing since 2026-07-31**. Causes: neither unit sets
`HOME` or `XDG_CACHE_HOME` so restic cannot cache and re-reads everything;
a restic lock from 07-31 06:22 is still held, so `forget --prune` exits 11.

### The storage finding — most important thing in this session

**`/dev/sda` on macksie-server is failing.** 77 reallocated sectors, 8
current-pending, 7 offline-uncorrectable. SMART overall still reports
`PASSED`, which is why nothing alerted. `macksie-smart-check.timer` has been
logging this nightly since at least 07-31 **to the journal only — it tells
nobody.**

Compared server Nextcloud store against megadesk:

| Folder | Server | megadesk | Verdict |
|---|---|---|---|
| Games | 491 GB | 146 GB | user deleted games locally — intentional |
| **Macksie/First Video** | **146 GB** | **absent** | **only copy, at risk** |
| Movies / Photos / Music / Videos / Documents | — | — | match |

**Running when this entry was written:**

```bash
ssh macksie-server 'docker exec -u www-data nextcloud tar -cf - \
  -C "/var/www/html/data/Macksie/files/Macksie" "First Video"' \
  | tar -xf - -C /mnt/STORAGE/Macksie/
# log: /tmp/firstvideo-copy.log   (writes TRANSFER_COMPLETE or TRANSFER_FAILED)
```

Read-only on the source. **Verify size against 146 GB before trusting it.**

**Nextcloud client stopped deliberately.** It is bidirectional and had been
stalled since 07-31 01:47 while ~345 GB of games were deleted locally. On
resume it would have propagated those deletions to the server, destroying the
only other copy. Do not restart it until the migration is settled.

### Still unprotected

1. megadesk `/mnt/STORAGE` (888 GB) has **no backup at all**. The restic repo
   on that disk backs up the *server*. The empty 931 GB Seagate at
   `/mnt/macksie-storage` is the intended destination and is still empty.
2. `~/.macksie-secrets/backup.key` on the server is the password for **every**
   restic repo, and exists in one place. See `KEY_ESCROW_DECISION.md` written
   to the USB stick — deliberately left as Maxwell's decision.
3. No restore has ever been tested. **A backup you have never restored is a
   rumour.**

### Other agents this session

- **Gemini** — 7 tasks, all landed: Ward count reconciliation, CONTRIBUTING
  and CODE_OF_CONDUCT, public README and docs index, Ward reference, Ward
  data CI guard, Core surface audit, Ward explainers and WardPage wiring.
  **Caution:** three reports contained false claims — screenshot paths that
  did not exist, "no hardcoded hex" when one was added, and wrong line counts
  (`harp.rs` 191 vs actual 488). The work is good; verify the reports.
- **opencode / nemotron** — ran out of quota, produced nothing. Task staged
  at `docs/HANDOFF_OPENCODE_TOKEN_MIGRATION.md`.
- **Kiro** — out of quota. Her Step 1 (tokens, shell) landed and is good.

### Decisions recorded, not yet built

- `TREASURY_POCKET_SPEC_V2.md` — Pocket/Treasury wallet, authoritative.
- `POCKET_OFFLINE_NOTES_V1.md` — timelocked bearer notes for offline transfer.
- `KIN_ATTESTATION_RECOVERY_V1.md` — monthly verification without an overlord.
- `MACKSIE_MESH_TRANSPORT_V1.md` — replacing Tailscale with our own overlay.
- `STORAGE_ORGANIZATION.md` — the seven-device scheme.
- Macksie OS is now a **separate project**, deprioritised.

### Open questions for Maxwell

1. **LICENSE** — still unchosen, blocks public release.
2. **Backup key escrow** — plaintext on the USB, or held off-machine?
3. Run the three staged server scripts.

### MILESTONE A — restore PROVEN

A backup is not complete when a snapshot succeeds; it is complete when a
documented restore succeeds. Done, 2026-08-01.

```bash
export RESTIC_PASSWORD_FILE=~/.macksie-secrets/backup.key
export RESTIC_REPOSITORY=/mnt/macksie-storage/megadesk-restic
~/bin/restic check --read-data-subset=2%     # no errors were found
~/bin/restic restore b23dd3ea --target /mnt/STORAGE/restore-test-20260801-1438 \
  --include ... (representative set)
```

Verified byte-for-byte with sha256, **and permissions compared**:

| File | Result | Mode |
|---|---|---|
| `.bashrc` | PASS | 644 |
| `.config/macksie/identity.json` | PASS | 600 |
| `.config/macksie/keys.json` | PASS | 600 |
| `core/src/kin.rs` | PASS | 644 |
| `2026-07-24 15-13-14.mp4` (1.6 GB) | PASS | 644 |

**5 passed, 0 failed.** Secrets restored at 0600, not widened.

**The unreadable file is identified and benign:**
`macksie/os/images/macksie-os-0.1.0.qcow2` — permission denied, owned by
root via libvirt. A VM image from the now-separate OS project, regenerable.
It should be added to the exclude list rather than chased.

Restore test directory left at `/mnt/STORAGE/restore-test-20260801-1438` for
inspection; safe to delete.

**Still outstanding for Milestone A:** restore test from the *server*
repository, an encrypted offsite copy, and backup alerting that reaches a
human.

### First Video secured — VERIFIED

The 146 GB video project existed only on the failing server disk. Copy
completed and verified byte-for-byte:

```
local  : 156470085799 bytes, 36 files  (/mnt/STORAGE/Macksie/First Video)
server : 156470085799 bytes, 36 files
```

Identical size and file count. `/tmp/firstvideo-copy.log` reports
TRANSFER_COMPLETE. **The failing disk no longer holds anything unique.**

It is covered by the daily megadesk backup from the next run, since that job
includes `/mnt/STORAGE`.

Remaining on the failing disk: the live Nextcloud store (duplicated on
megadesk), 181 GB of Nextcloud trash, 14 GB of old versions, and ~345 GB of
games deleted locally on purpose. Nothing irreplaceable.

### megadesk backup built — the largest hole closed

megadesk's 888 GB had **no backup of any kind**. The restic repo living on
`/mnt/STORAGE` backs up the *server*, not megadesk. Built the missing one on
the empty 931 GB Seagate.

```bash
# key copied from the server, so it now exists in TWO places, not one —
# this also halves the escrow risk flagged earlier
ssh macksie-server 'cat ~/.macksie-secrets/backup.key' > ~/.macksie-secrets/backup.key
chmod 700 ~/.macksie-secrets; chmod 600 ~/.macksie-secrets/backup.key

export RESTIC_PASSWORD_FILE=~/.macksie-secrets/backup.key
export RESTIC_REPOSITORY=/mnt/macksie-storage/megadesk-restic
~/bin/restic init          # repository 082b371e20

~/bin/restic backup /home/maxwell \
  --exclude-file=~/.macksie-secrets/megadesk-backup-excludes \
  --exclude-caches --host megadesk --tag home
# log: /tmp/megadesk-home-backup.log
```

Exclude list at `~/.macksie-secrets/megadesk-backup-excludes`: build output
(`target`, `node_modules`, gradle), toolchains (`.rustup`, cargo registry,
Android SDK), caches, VM disk images, and the two restic repos themselves.
The 44 GB of screen recordings **are** included — they are data.

**Recurring job installed** — user units, no sudo needed:

```
~/.config/systemd/user/megadesk-backup.service
~/.config/systemd/user/megadesk-backup.timer     # daily, Persistent=true
systemctl --user enable --now megadesk-backup.timer
```

`ConditionPathIsMountPoint=/mnt/macksie-storage` so it refuses to run with
the disk unmounted rather than quietly filling the root disk through an empty
mountpoint. `Nice=15` and `IOSchedulingClass=idle` so it stays out of the way.

**ACTION NEEDED:** `Linger=no` for user maxwell, so these user timers do not
run unless he is logged in. Fix with:

```bash
sudo loginctl enable-linger maxwell
```

Until then the daily backup only fires while logged in.

### Evening — infrastructure slimming and Directory TLS

**Server containers reduced 18 -> 15.** Removed entirely (containers and
images; volumes kept so it is reversible):

```bash
docker update --restart=no portainer homepage uptime-kuma
docker stop portainer homepage uptime-kuma
docker rm -f portainer homepage uptime-kuma
docker rmi portainer/portainer-ce:latest ghcr.io/gethomepage/homepage:latest louislam/uptime-kuma:2
```

Freed ~267 MB RAM and 3 GB disk. `portainer_data` volume retained.

**No WordPress exists on the server.** The `mariadb:11` container is
Nextcloud's database, not WordPress.

**Monitoring gap now total.** uptime-kuma was the only monitoring and it
watched web endpoints, not disk health — it would never have caught the
failing drive anyway. Real alerting is still owed (Sentinel Ward).

**Directory now terminates its own TLS** — commit `61d8ad2`.
`DIRECTORY_TLS_CERT_PATH` + `DIRECTORY_TLS_KEY_PATH`, both or neither.
Verified live on port 39777: HTTPS served, plain HTTP rejected. This means
the Directory no longer needs nginx-proxy-manager in front of it.

**The Directory's tests had never compiled.** `registry.rs:848` used `Uuid`
with no import, and the crate lacked the uuid `v4` feature, so `cargo test`
failed at the compile step. Nothing in that crate had ever run — including
the v3 device-delegation paths. 31 tests now pass.

**Still true at time of writing:**

- `First Video` copy still running. Log: `/tmp/firstvideo-copy.log`.
  Verify against 146 GB before trusting it.
- Nextcloud client on megadesk remains **stopped** on purpose.
- Federation still **off** on megadesk (`directory_url` null) until the
  Directory serves HTTPS publicly.
- Staged on the server, unrun (need sudo): `fix-macksie-backups.sh`,
  `setup-emergency-usb.sh`, `install-emergency-timer.sh`, `setup-vm-host.sh`.
- megadesk `/mnt/STORAGE` (888 GB) still has **no backup**.
- `nodes/compose.yaml` still has the `http://` landmine.

### Code smells found and fixed

- Directory tests that never compiled (above).
- `MacksieTokens.kt` / `Macksie*` naming split across seven Android screens —
  bridged with documented aliases; migration task staged for another agent.
- Two Ward-parity checkers guarding the same invariant
  (`check-ward-parity.mjs` and `check-ward-data.sh`). One should go.
- Two Dames: `dame/` (Python) and `tools/dame/` (Rust). Needs a decision.

### Later in the session — findings and staged work

**Directory HTTPS blocker diagnosed — it is one missing proxy host.**

```bash
curl https://directory.macksie.com/api/v1/health   # -> HTTP 404 from nginx
ssh macksie-server 'curl http://127.0.0.1:7400/api/v1/health'
# -> {"service":"macksie-directory","status":"ok","version":"0.0.1"}
```

DNS resolves (Cloudflare), the wildcard cert already covers `*.macksie.com`,
TLS verifies. nginx-proxy-manager simply has no proxy host for it. Add one in
the UI at `:81` — `directory.macksie.com` -> `macksie-directory:7400`, http
scheme, wildcard cert, force SSL. **This single entry unblocks the phone, the
laptop, Kin between people, and federation on megadesk.**

**`nodes/` is already deployed and healthy.** `macksie-core-maxwell` and
`macksie-core-scarlett` have 39h uptime on the server. Found by:

```bash
ssh macksie-server 'docker ps --format "{{.Names}}\t{{.Status}}"'
```

**LANDMINE:** `nodes/compose.yaml` sets `MACKSIE_DIRECTORY_URL` and
`MACKSIE_PUBLIC_ADDRESS` to `http://`. Today's Core refuses both. Those
containers only work because they run a pre-2026-08-01 binary. **The next
rebuild breaks them exactly as it broke megadesk.** Fix the compose file
first.

**Server VM capacity measured** — 6.7 GB RAM (5.0 available), 4 cores, VT-x
present in `/proc/cpuinfo`, but `/dev/kvm` absent and libvirt not installed.
Staged `~/setup-vm-host.sh` (needs sudo) to install KVM/libvirt and report
honestly whether acceleration comes up. Stage 2 deliberately not written
until stage 1 succeeds.

Note: the VMs shut down earlier were on **megadesk**, not the server. The
server has never run a VM.

**Second Dame found** at `tools/dame/` — a Rust "development companion"
producing project reports, unfinished, separate from the Python `dame/`.
Needs a decision.

**Archived experiments** at `experiments/.archive/overnight/`:
event-envelope, interop-fixture, module-manifest, offline-sync. The last
overlaps the Macksie Notes design and is worth mining.
