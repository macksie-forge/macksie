# Gameplan — read this first

**Written by:** Claude, 2026-08-01, at the end of a long session.
**Audience:** whichever AI or human picks this up next.

Read in this order: this file → `docs/OPERATIONS_LOG.md` (what was actually
done to the machines) → whichever design doc your task touches.

---

## The one rule

> **Nothing outranks data safety. The next milestone is "Restore Proven" and
> nothing new outranks it.**

The project is further along than the visible Wards suggest, and its real
risk is not a missing feature. It is that exciting work sits on top of an
untested recovery system. Two independent reviews reached that conclusion
today. Do not reopen it.

## The second rule

**Honest state over comforting UI.** Never show "safe", "synced", "secure"
or "backed up" when it is not proven. No fabricated data ever reaches a
screen — the concept boards in `/mnt/STORAGE/Macksie/Concepts/` are art
direction, not content. If a Ward has no backend, it shows an honest
explanation, not a mock-up.

This applies to your own reports too. Three agent reports today contained
claims that were not true. **If you did not run it, say you did not run it.**

---

## State as of this handoff

| | |
|---|---|
| Core | 278 tests passing, fmt + clippy clean |
| Directory | 31 tests passing (they had never compiled before today) |
| Readiness sweep | 27 passed, 0 failed, 0 gaps, 1 skipped |
| Android | `./gradlew assembleDebug` succeeds — 125 MB APK |
| Linux desktop | `.deb` builds |
| Commits today | ~47, tree clean |

**Verified working today, not assumed:** restore from the megadesk backup
(5/5 files byte-for-byte with permissions, including a 1.6 GB video);
`First Video` copied off the failing disk byte-for-byte; Harp Ward live
against a running Core; Directory serving its own TLS.

---

## Milestone A — Restore Proven (IN PROGRESS, finish this first)

- [x] Restore from megadesk repo, verified byte-for-byte with permissions
- [x] `restic check` — no errors
- [x] Unreadable file identified: `macksie/os/images/macksie-os-0.1.0.qcow2`,
      root-owned VM image, regenerable — **add to the exclude list**
- [ ] **Restore test from the server repository** (`/mnt/backup`) — not done
- [ ] **Encrypted offsite copy** — nothing survives the house today
- [ ] **Backup alerting that reaches a human.** `macksie-smart-check` has
      logged a failing disk to the journal nightly since 31 July and told
      nobody. A check nobody reads is not monitoring.
- [ ] **Nextcloud retirement runbook** written before anything is stopped

### Do not, under any circumstances

- Restart the Nextcloud desktop client on megadesk. It is **bidirectional**
  and was stalled since 31 July while ~345 GB of games were deleted locally.
  On resume it would propagate those deletions to the server and destroy the
  only other copy. It is stopped deliberately.
- Delete the 181 GB of Nextcloud trash. It is recoverable deleted files.
- Write to the failing server disk unnecessarily.
- Copy the raw backup key to unencrypted removable media.

### Known design flaw to fix, not inherit

**One restic password protects every repository.** One compromise reads
everything. Move to per-repository credentials or a deliberate key hierarchy.
The key currently lives on the server and on megadesk (deliberately, to avoid
a single point of failure) — that reduced one risk and left the other.

---

## Milestone B — Directory HTTPS production fix

The single highest-leverage task in the project. Behind it: the phone node,
the laptop node, Kin between two people, and federation on megadesk.

Diagnosis is complete. `directory.macksie.com` resolves via Cloudflare, the
wildcard cert covers it, TLS verifies — **nginx returns 404 because no proxy
host routes it.** The Directory is healthy on `127.0.0.1:7400`.

Two routes to fix it. The Directory now terminates its own TLS
(`DIRECTORY_TLS_CERT_PATH` / `DIRECTORY_TLS_KEY_PATH`), so nginx is no longer
required for it.

**LANDMINE — read before rebuilding anything.** `nodes/compose.yaml` sets
`directory_url` and `public_address` to `http://`. Today's Core refuses both.
The live Maxwell and Scarlett Cores work only because they run a pre-change
binary. **Rebuilding them breaks them.** Fix compose first, rebuild ONE
canary, verify, then the other. This is a production migration, not a routine
rebuild.

**Do not remove nginx yet.** It still terminates TLS for macksie.com itself.
Retire it after the Directory's own TLS and certificate renewal are proven.

---

## Milestone C — Real-device continuity

Closes the last sweep SKIP. Needs a **physical Android phone**, not a VM. One
identity across desktop and phone: separate device keys, sign and verify the
same Kin object, exchange through the Directory, offline and reconnect,
revoke a device, confirm the revoked device cannot silently resume authority,
export and restore.

Blocked on Milestone B.

---

## Milestone D — Honest operational Wards

~4,900 lines of finished, tested Rust have no HTTP routes, so no app can
reach them. **Harp was wired today and is the template** — see
`core/src/routes/harp.rs` and commit `1f5cc5a`.

Order matters:

1. **Sentinel** (`security_log.rs`, 581 lines) — security state should be
   inspectable before more is exposed. Never let "no detected problem"
   render as "secure".
2. **Sanctuary** (`backup.rs`, 554 lines) — must distinguish configured /
   attempted / completed / verified / **restore-tested**. Those are five
   different states and conflating them is the exact lie this project exists
   to avoid.
3. **Chronicle continuity** (`continuity.rs` + `replicator.rs`, 1,630 lines,
   2-of-3 erasure coding) — behind an experimental flag. First production use
   protects a small test collection, never the only copy of anything.
4. **`compute.rs`** — not until it serves a concrete workflow.
5. **`value.rs` LAST.** Money code needs persistence design, threat
   modelling, test networks and independent review. It has no store yet.

---

## Milestone E — First independent user

One trusted adult who is not Maxwell and is not a child account. They install
from a documented package, create their own identity, understand where keys
live, pair a second device, exchange one real object, restart both, take one
offline and reconnect, revoke a device, export and restore, and report a
problem usefully.

**Screens may be plain.** Reliability and understandable state beat visual
completeness at this stage. Do not gate this on polish.

Only after this does the roadmap reopen to Wallet, Arcade and Mesh.

---

## Frozen — deliberately, not abandoned

Designs are written and good. **Do not build them yet:** the 3D Arcade world,
Macksie OS, the full 18 Wards, replacing Tailscale with Mesh, removing nginx
now, a general privacy VPN, offline Bitcoin bearer Notes, cash gateways,
Lightning, generalised AI compute, and elaborate multi-party recovery UX.

Relevant docs, all committed: `TREASURY_POCKET_SPEC_V2.md`,
`POCKET_OFFLINE_NOTES_V1.md`, `KIN_ATTESTATION_RECOVERY_V1.md`,
`MACKSIE_MESH_TRANSPORT_V1.md`, `ARCADE_V1.md`,
`ARCADE_WORLD_BOUNDARY_V1.md`, `REDUNDANCY_PLAN.md`,
`STORAGE_ORGANIZATION.md`, `TEN_STEPS_TO_A_PRODUCT.md`, `MASTER_PLAN_V2.md`.

The mistake would be shipping any of them before one independent adult can
use Kin successfully.

---

## Open work in flight

**Offline identity recovery** — Maxwell's requirement: *a USB stick in your
pocket, no nodes online, recover your account; data may be lost, that is what
email recovery is for.* This separates identity recovery (small, must work
offline, ~50 KB) from data recovery (large, needs backups). The USB carries
an **encrypted** recovery package; decryption material arrives separately via
email recovery. Neither alone is enough.

First blocker removed today: identity creation no longer forces
`{username}.macksie.com`. New identities are `.macksie.local` starters per
`protocol/IDENTITY.md`, so a Core can mint one with no Directory and nobody's
permission. Design not yet written.

**Continuity Log** — `docs/KIN_CONTINUITY_LOG_V1.md`. macksie.com keeps an
append-only, public, hash-chained log of self-signed identity events (key
epochs, revocations, recovery). It is how a recovered identity gets
*recognised* again after the USB restores their keys. **Maxwell's explicit
decision: macksie.com is a witness with no control.** The operator cannot
forge (entries are self-signed), cannot rewrite (hash chain), cannot suppress
undetectably (anyone may mirror), and cannot recover anyone (holds no key
material). The protocol must never *require* it — anyone may run one. Ordered
after Milestones A-C.

**Protocol drift audit** — Gemini has produced findings for 5 of 8 specs and
is finishing COM, KIN and VAULT into `docs/PROTOCOL_DRIFT_AUDIT.md`. One
finding is already fixed (identity domain). Verify her citations; her first
ranking was inverted.

**Staged on the server, needing sudo, unrun:**
`fix-macksie-backups.sh`, `setup-emergency-usb.sh`,
`install-emergency-timer.sh`, `setup-vm-host.sh`.

---

## Working with the agents

Delegate: isolated implementation, test generation, route wiring, build
repair, documentation, audits, parity checks.

**Never delegate final authority for:** custody or recovery policy,
production key handling, release signing, destructive storage operations,
deleting the only known copy of anything, production migrations without
rollback, licensing, child-safety policy, financial transaction design, or
claims that Macksie is safe, secure or recoverable.

Every agent task must state allowed files, forbidden files, required tests,
expected observable result, and whether production state may be touched.
Write it as a `docs/HANDOFF_*.md` and have the agent write its report into
the same file. **Read the diff, not the summary.**

Gemini appears to hang on tasks requiring internet lookups — keep her local.

---

## Still Maxwell's decisions

1. **LICENSE** — unchosen, blocks public release. Must be a human decision
   after checking dependency compatibility.
2. **Backup key escrow** — how the recovery secret is held.
3. **Offsite strategy** — nothing currently survives a fire.
4. Two Ward-parity checkers guard one invariant; one should go.
5. Two Dame implementations (Python `dame/`, Rust `tools/dame/`); pick one.

---

## If you read nothing else

Finish Restore Proven. Fix Directory HTTPS. Prove one identity on two real
devices. Put it in one independent adult's hands. Everything else gets easier
to prioritise once somebody other than Maxwell is using it.
