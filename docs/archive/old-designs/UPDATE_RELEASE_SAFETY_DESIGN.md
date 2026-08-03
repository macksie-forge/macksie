# Update and Release Safety (M-08)

**Author:** Qwen
**Date:** 2026-08-01
**Status:** Design draft for review
**Depends on:** H-10 (CI + release artifacts)

---

## 1. Problem statement

Today, `macksie-core` is built locally with `cargo build --release`
and copied to `~/.local/bin/` by hand. There is:

- No signed update metadata.
- No staged rollout channel.
- No migration preflight before a new binary touches the state dir.
- No automatic local backup before migration.
- No one-click rollback.

For a v1.0 that runs Maxwell's daily driver + Scarlett's protected
identity + Dick's first-external-node laptop, that is not acceptable.
A bad update could corrupt the continuity ledger, lose private Vault
object keys, or fork the Kin graph.

v1.0 must ship updates that are **signed, staged, preflight-checked,
locally backed up, and rollback-capable**.

---

## 2. Update metadata format (v1)

Every release publishes `update.json` alongside the binary artifacts:

```json
{
  "protocol_version": 1,
  "channel": "stable",
  "version": "0.1.0",
  "release_date_unix": 1754121600,
  "commit": "abc123...full sha",
  "build_profile": "release",
  "build_host": "macksie-builder",
  "artifacts": [
    {
      "name": "macksie-core-linux-x86_64",
      "url": "https://releases.macksie.com/0.1.0/macksie-core-linux-x86_64",
      "sha256": "<hex>",
      "size_bytes": 12345678,
      "signatures": {
        "ed25519_release_key": "<base64>"
      }
    },
    {
      "name": "macksie-desktop-linux-amd64.AppImage",
      "url": "...",
      "sha256": "...",
      "size_bytes": 98765432,
      "signatures": { "ed25519_release_key": "..." }
    },
    {
      "name": "macksie-android-arm64-v8a.apk",
      "url": "...",
      "sha256": "...",
      "size_bytes": 55555555,
      "signatures": { "ed25519_release_key": "...", "android_play_key": "..." }
    }
  ],
  "sbom_url": "https://releases.macksie.com/0.1.0/sbom.spdx.json",
  "migration": {
    "from_state_version": 3,
    "to_state_version": 4,
    "steps": [
      { "name": "kin-ledger-v3-to-v4", "rollback_safe": true },
      { "name": "vault-index-add-content-encryption", "rollback_safe": false }
    ],
    "preflight": [
      "verify-disk-space-gte-2x-state-dir",
      "verify-no-active-sync",
      "verify-local-backup-created"
    ]
  },
  "rollout": {
    "stage_pct": [1, 5, 25, 100],
    "min_days_between_stages": 1
  },
  "signature": "<Ed25519 over canonical JSON of everything above>"
}
```

The client fetches `update.json`, verifies the signature against a
pinned release public key (learned at first install), then verifies
each artifact's SHA-256 against the metadata before applying.

---

## 3. Staged channels

| Channel | Audience | Rollout policy |
|---|---|---|
| `canary` | Maxwell's megadesk only | every commit to main that passes CI |
| `preview` | Maxwell + Dick | weekly if canary is stable for 7 days |
| `stable` | all users | monthly if preview is stable for 14 days |

Clients subscribe to exactly one channel. Channel choice is a config
setting with `stable` as the default. Scarlett's node is on `stable`
by default; Maxwell's is on `canary`; Dick's is on `preview`.

A client on `stable` will never see a `canary` or `preview` release.
The release server enforces this by channel-scoping the `update.json`
endpoint.

---

## 4. Preflight checklist (runs before migration)

Every update attempt executes these checks in order. Any failure
aborts the update with a clear, honest error:

1. **Signature validity**: `update.json` is signed by the pinned
   release key.
2. **Artifact integrity**: every downloaded artifact's SHA-256 matches
   the metadata.
3. **Migration compatibility**: the binary's `from_state_version`
   matches the current state dir's version; `to_state_version` is
   exactly one step forward (no skipping migrations).
4. **Disk space**: at least 2× the state dir size is free (so a
   local backup can be created).
5. **No active sync**: no sync loop is currently reconciling events
   (wait for the current tick to finish).
6. **Local backup created**: a verified, signed backup of the current
   state exists in `~/.local/share/macksie/backups/pre-migration-<version>-<timestamp>.tar.zst`.
7. **Rollback binary retained**: the previous-version binary is kept
   on disk at `~/.local/bin/macksie-core.rollback` until the new
   binary has successfully run for one sync cycle.

---

## 5. Local backup format

Identical to M-03's export format, with two additions:

- `backup_type: "pre-migration"` in the manifest
- `previous_binary_hash: "<sha256 of the binary that created this backup>"`

The backup is created by the current (about-to-be-replaced) binary,
not the new one, so it represents the exact state the rollback will
restore to.

---

## 6. Rollback procedure

If the new binary fails to start, panics, or produces continuity
errors on first run:

1. Stop the new binary (systemd `stop` or kill).
2. Replace the new binary with `macksie-core.rollback`.
3. Restore the state dir from the pre-migration backup:
   - verify the backup signature;
   - extract to a fresh temp dir;
   - atomically `rename` over the current state dir;
   - fsync.
4. Start the rollback binary.
5. Emit a structured log event: `update_rolled_back` with the
   reason and the versions involved.

If the new binary starts but the user explicitly invokes
`macksie-core rollback`:

1. Same flow, but skip step 1 (the new binary may still be running
   and serving requests).
2. Ask for interactive confirmation if on a TTY; otherwise require
   `--yes-i-want-to-rollback`.

Rollback is only possible while the pre-migration backup exists.
Backups are retained for 30 days by default, configurable.

---

## 7. Migration semantics

Every migration step is a pure function:

    (old_state, migration_input) -> Result<new_state, MigrationError>

Steps marked `rollback_safe: true` produce output that the old binary
can still read (forward-compatible format). Steps marked
`rollback_safe: false` are applied last and require the backup.

Migrations are applied in a single transaction: either every step
succeeds and the new state is written atomically, or the state dir
is left untouched.

**Never**:

- Mutate the state dir in place without a backup.
- Run migrations on a state dir that has uncommitted outbox entries.
- Delete the rollback binary before the first successful sync cycle.

---

## 8. Honest-state requirement

If an update is in progress and the network drops:

- The client reports `update_incomplete` with the stage it reached.
- No partial migration is left on disk.
- The user can retry or roll back; both paths are explicit.

If an update is available but the user declines:

- The client reports `update_available_not_applied` and continues
  running the current version.
- The client never auto-applies updates.

---

## 9. Acceptance criteria

- [ ] `update.json` format is documented and signed.
- [ ] Three channels exist with distinct audiences.
- [ ] Preflight checklist has at least 7 steps, all enforced.
- [ ] Local backup is created before every migration, verified,
      retained for 30 days.
- [ ] Rollback from a failed update restores the exact prior state
      within 30 seconds.
- [ ] Rollback from a user-initiated invocation works within 60
      seconds.
- [ ] The rollback binary is retained until the new binary completes
      one sync cycle.
- [ ] No partial migration is ever visible on disk.
- [ ] Honest-state reporting for incomplete, declined, and rolled-back
      updates.
- [ ] `scripts/prime-directive.sh 10` passes 27/27 after a simulated
      update + rollback cycle.

---

## 10. Threat model

| Attack | Mitigation |
|---|---|
| Compromised release server ships malicious binary | Pinned release key; signature verification fails |
| MITM swaps artifact during download | TLS pin + SHA-256 in signed metadata |
| Attacker replays an old `update.json` to downgrade | `release_date_unix` + monotonic version check |
| Attacker corrupts local backup to prevent rollback | Backup is signed by the current binary with the device key; verification fails on tamper |
| Malicious migration step leaks private data | Migration steps run in a sandboxed sub-process with no network access |
| Forced-update attacker pushes to all clients at once | Staged rollout caps blast radius to 1% / 5% / 25% / 100% |

---

## 11. Out of scope

- Automatic background updates (v1 is user-initiated only).
- Peer-to-peer binary distribution (v1 uses the release server).
- Differential / binary-delta updates (v1 ships full artifacts).
- Windows or macOS support (v1 is Linux + Android).
