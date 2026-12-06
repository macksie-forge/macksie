# Generated Inventory

_Generated on 2026-08-02T02:26:00Z from commit 70f29d4._

## Route Inventory

Every `.route(...)` registration in `core/src/routes/*.rs` and
`core/src/server.rs`.

| Method | Path | Source | Routers | Auth | Signed |
|--------|------|--------|---------|------|--------|
| POST | `/api/v1/auth/rotate` | `core/src/routes/auth.rs:14` | local | bearer | no |
| GET,POST | `/api/v1/com/key` | `core/src/routes/com.rs:39` | local | bearer | no |
| GET | `/api/v1/com/key/{identity}` | `core/src/routes/com.rs:40` | local | bearer | no |
| POST | `/api/v1/com/encrypt` | `core/src/routes/com.rs:41` | local | bearer | no |
| POST | `/api/v1/com/decrypt` | `core/src/routes/com.rs:42` | local | bearer | no |
| POST | `/api/v1/com/send` | `core/src/routes/com.rs:43` | local | bearer | no |
| GET | `/api/v1/pairing/info` | `core/src/routes/com.rs:44` | local | bearer | no |
| POST | `/api/v1/pairing/start` | `core/src/routes/com.rs:45` | local | bearer | no |
| POST | `/api/v1/pairing/approve` | `core/src/routes/com.rs:50` | local | bearer | no |
| GET | `/api/v1/trusted-devices` | `core/src/routes/com.rs:51` | local | bearer | no |
| GET,POST | `/api/v1/messages` | `core/src/routes/com.rs:52` | local | bearer | no |
| POST | `/api/v1/federation/messages` | `core/src/routes/com.rs:53` | local | none | no |
| POST | `/api/v1/federation/send` | `core/src/routes/com.rs:54` | local | bearer | no |
| GET | `/api/v1/pairing/info` | `core/src/routes/com.rs:63` | local | bearer | no |
| POST | `/api/v1/pairing/approve` | `core/src/routes/com.rs:68` | local | bearer | no |
| POST | `/api/v1/messages` | `core/src/routes/com.rs:69` | local | bearer | no |
| POST | `/api/v1/federation/messages` | `core/src/routes/com.rs:70` | local | none | no |
| POST | `/api/v1/federation/send` | `core/src/routes/com.rs:71` | local | bearer | no |
| POST | `/api/v1/governance/votes` | `core/src/routes/governance.rs:28` | local | bearer | no |
| POST | `/api/v1/governance/blocks` | `core/src/routes/governance.rs:33` | local | bearer | no |
| GET | `/api/v1/governance/charters/{charter_id}` | `core/src/routes/governance.rs:42` | local | bearer | no |
| GET | `/api/v1/governance/appeals/{appeal_id}` | `core/src/routes/governance.rs:55` | local | bearer | no |
| GET,POST | `/api/v1/guilds` | `core/src/routes/guild.rs:19` | local | bearer | no |
| GET,POST | `/api/v1/harp/tracks` | `core/src/routes/harp.rs:31` | local | bearer | no |
| GET,POST | `/api/v1/harp/queue` | `core/src/routes/harp.rs:32` | local | bearer | no |
| POST | `/api/v1/federation/kin/pull` | `core/src/routes/kin.rs:49` | local | none | no |
| GET | `/api/v1/kin/delivery-status` | `core/src/routes/kin.rs:50` | local | bearer | no |
| POST | `/api/v1/kin/glass` | `core/src/routes/kin.rs:51` | local | bearer | no |
| GET | `/api/v1/kin/revocations` | `core/src/routes/kin.rs:60` | local | bearer | no |
| POST | `/api/v1/kin/relationships/end` | `core/src/routes/kin.rs:69` | local | bearer | no |
| POST | `/api/v1/federation/kin/pull` | `core/src/routes/kin.rs:138` | local | none | no |
| GET | `/api/v1/mesh/peers` | `core/src/routes/mesh.rs:21` | local | bearer | no |
| GET | `/api/v1/pic/albums/{album_id}` | `core/src/routes/pic.rs:27` | local | bearer | no |
| POST | `/api/v1/pic/albums/read` | `core/src/routes/pic.rs:28` | local | bearer | no |
| POST | `/api/v1/pic/albums/read-kin` | `core/src/routes/pic.rs:29` | local | bearer | no |
| GET | `/api/v1/pic/albums/test` | `core/src/routes/pic.rs:30` | local | bearer | no |
| POST | `/api/v1/pic/albums/read` | `core/src/routes/pic.rs:109` | local | bearer | no |
| POST | `/api/v1/pic/albums/read-kin` | `core/src/routes/pic.rs:110` | local | bearer | no |
| GET | `/api/v1/plaza/topics` | `core/src/routes/plaza.rs:49` | local | bearer | no |
| POST | `/api/v1/protocol/discover` | `core/src/routes/protocol.rs:26` | local | bearer | no |
| GET | `/api/v1/protocol/announce` | `core/src/routes/protocol.rs:36` | local | bearer | no |
| POST | `/api/v1/protocol/reconcile` | `core/src/routes/protocol.rs:37` | local | bearer | no |
| POST | `/api/v1/protocol/relay` | `core/src/routes/protocol.rs:38` | local | bearer | no |
| GET | `/api/v1/protocol/info` | `core/src/routes/protocol.rs:39` | local | bearer | no |
| GET | `/api/v1/sanctuary/status` | `core/src/routes/sanctuary.rs:44` | local | bearer | no |
| POST | `/api/v1/sync/pull` | `core/src/routes/sanctuary.rs:45` | local | bearer | no |
| GET | `/api/v1/files/{file_id}/content` | `core/src/routes/sanctuary.rs:50` | local | bearer | no |
| POST | `/api/v1/files/list` | `core/src/routes/sanctuary.rs:51` | local | bearer | no |
| POST | `/api/v1/files/upload` | `core/src/routes/sanctuary.rs:52` | local | bearer | no |
| POST | `/api/v1/files/download` | `core/src/routes/sanctuary.rs:53` | local | bearer | no |
| POST | `/api/v1/sync/pull` | `core/src/routes/sanctuary.rs:59` | local | bearer | no |
| POST | `/api/v1/files/list` | `core/src/routes/sanctuary.rs:60` | local | bearer | no |
| POST | `/api/v1/files/upload` | `core/src/routes/sanctuary.rs:61` | local | bearer | no |
| POST | `/api/v1/files/download` | `core/src/routes/sanctuary.rs:62` | local | bearer | no |
| GET | `/` | `core/src/routes/system.rs:39` | local | none | no |
| GET | `/health` | `core/src/routes/system.rs:40` | local | none | no |
| GET | `/identity` | `core/src/routes/system.rs:41` | local | bearer | no |
| GET | `/device` | `core/src/routes/system.rs:42` | local | bearer | no |
| GET | `/api/v1/health` | `core/src/routes/system.rs:43` | local | none | no |
| GET | `/api/v1/identity` | `core/src/routes/system.rs:44` | local | bearer | no |
| GET | `/api/v1/device` | `core/src/routes/system.rs:45` | local | bearer | no |
| GET | `/api/v1/network` | `core/src/routes/system.rs:46` | local | bearer | no |
| GET | `/api/v1/notifications` | `core/src/routes/system.rs:47` | local | bearer | no |
| GET | `/api/v1/calendar/pending` | `core/src/routes/system.rs:64` | local | bearer | no |
| GET | `/api/v1/calendar/bills` | `core/src/routes/system.rs:65` | local | bearer | no |
| GET | `/iptv` | `core/src/routes/system.rs:66` | local | none | no |
| POST | `/api/v1/iptv/catalog` | `core/src/routes/system.rs:67` | local | bearer | no |
| GET | `/` | `core/src/routes/system.rs:77` | local | none | no |
| GET | `/api/v1/health` | `core/src/routes/system.rs:78` | local | none | no |

_69 route registrations._

## Capability Inventory

| Source | Count |
|--------|------:|
| `core/src/kin.rs:enum Capability` | 10 |
| `protocol/KIN.md` (registry list) | 10 |

### Capabilities in code

```
ComMessageSend
ComMessageReceive
ComKeyRead
PresenceRead
PicAlbumRead
PicAlbumContribute
FilesResourceRead
BackupFragmentStore
BackupRestoreAssist
RecoveryGuardianParticipate
```

## Ward Readiness Matrix

| Ward | Slug | Status | Backend | Desktop Render | Integration Tests |
|------|------|--------|---------|----------------|-------------------|
| Manor | manor | LIVE | no | yes | no |
| Plaza | plaza | LIVE | yes | no | yes |
| Herald | herald | IN DEVELOPMENT | no | no | no |
| Portrait | portrait | IN DEVELOPMENT | no | yes | no |
| Court | court | IN DEVELOPMENT | no | no | no |
| Vault | vault | IN DEVELOPMENT | no | yes | no |
| Sanctuary | sanctuary | IN DEVELOPMENT | yes | no | no |
| Beacon | beacon | IN DEVELOPMENT | no | no | yes |
| Harp | harp | IN DEVELOPMENT | yes | no | no |
| Ivy | ivy | COMING SOON | no | no | no |
| Treasury | treasury | COMING SOON | no | no | no |
| Patronage | patronage | COMING SOON | no | no | no |
| Faire | faire | COMING SOON | no | no | no |
| Guild | guild | IN DEVELOPMENT | yes | no | no |
| Melee | melee | IN DEVELOPMENT | yes | no | no |
| Sentinel | sentinel | IN DEVELOPMENT | no | no | no |
| Chronicle | chronicle | IN DEVELOPMENT | no | no | no |
| Forge | forge | INTEGRATION IN DEVELOPMENT | no | no | yes |

## State-File Permission Inventory

Every call site of `write_private_file` / `write_private_file_atomic`
(0600) and every `from_mode(0o700)` directory-mode call.

| Path | Mode | Source |
|------|------|--------|
| `{backup_json}\n` | 0600 | `core/src/backup.rs:103` |
| `device.json` | 0600 | `core/src/backup.rs:156` |
| `identity.json` | 0600 | `core/src/backup.rs:155` |
| `loosen directory` | 0700 | `core/src/paths.rs:139` |
| `new-complete-value` | 0600 | `core/src/paths.rs:176` |
| `old` | 0600 | `core/src/paths.rs:174` |
| `private` | 0600 | `core/src/paths.rs:161` |
| `(runtime)` | 0600 | `core/src/backup.rs:157` |
| `(runtime)` | 0600 | `core/src/backup.rs:4` |
| `(runtime)` | 0600 | `core/src/config.rs:3` |
| `(runtime)` | 0600 | `core/src/crypto.rs:1163` |
| `(runtime)` | 0600 | `core/src/crypto.rs:1182` |
| `(runtime)` | 0600 | `core/src/crypto.rs:1319` |
| `(runtime)` | 0600 | `core/src/crypto.rs:3` |
| `(runtime)` | 0600 | `core/src/device.rs:3` |
| `(runtime)` | 0600 | `core/src/guild.rs:11` |
| `(runtime)` | 0600 | `core/src/guild.rs:313` |
| `(runtime)` | 0600 | `core/src/identity.rs:3` |
| `(runtime)` | 0600 | `core/src/mesh.rs:19` |
| `(runtime)` | 0600 | `core/src/mesh.rs:239` |
| `(runtime)` | 0600 | `core/src/paths.rs:14` |
| `(runtime)` | 0600 | `core/src/paths.rs:37` |
| `(runtime)` | 0600 | `core/src/pic.rs:128` |
| `(runtime)` | 0600 | `core/src/pic.rs:13` |
| `(runtime)` | 0700 | `core/src/paths.rs:91` |
| `(runtime)` | 0700 | `core/src/platform_secret.rs:217` |
| `(runtime)` | 0700 | `core/src/security_log.rs:164` |
| `{serialized}\n` | 0600 | `core/src/crypto.rs:709` |
| `{text}\n` | 0600 | `core/src/config.rs:147` |
| `{text}\n` | 0600 | `core/src/device.rs:55` |
| `{text}\n` | 0600 | `core/src/identity.rs:78` |

## Protocol / Schema Versions

| Constant | Value | Source |
|----------|------:|--------|
| `protocol_version` | 1 | `core/src/com.rs:128` |
| `protocol_version` | 1 | `core/src/crypto.rs:920` |
| `protocol_version` | 1 | `core/src/federation.rs:240` |
| `protocol_version` | 1 | `core/src/federation.rs:421` |
| `protocol_version` | 1 | `core/src/federation.rs:432` |
| `protocol_version` | 1 | `core/src/federation.rs:47` |
| `protocol_version` | 1 | `core/src/federation.rs:838` |
| `protocol_version` | 1 | `core/src/federation.rs:916` |
| `protocol_version` | 1 | `core/src/federation.rs:949` |
| `protocol_version` | 1 | `core/src/files.rs:594` |
| `protocol_version` | 1 | `core/src/files.rs:623` |
| `protocol_version` | 1 | `core/src/governance.rs:375` |
| `protocol_version` | 1 | `core/src/governance.rs:457` |
| `protocol_version` | 1 | `core/src/governance.rs:604` |
| `protocol_version` | 1 | `core/src/governance.rs:645` |
| `protocol_version` | 1 | `core/src/melee.rs:440` |
| `protocol_version` | 1 | `core/src/melee.rs:471` |
| `protocol_version` | 1 | `core/src/mesh.rs:679` |
| `protocol_version` | 1 | `core/src/message.rs:199` |
| `protocol_version` | 1 | `core/src/message.rs:250` |
| `protocol_version` | 1 | `core/src/message.rs:411` |
| `protocol_version` | 1 | `core/src/message.rs:514` |
| `protocol_version` | 1 | `core/src/pairing.rs:174` |
| `protocol_version` | 1 | `core/src/pairing.rs:326` |
| `protocol_version` | 1 | `core/src/pic.rs:618` |
| `protocol_version` | 1 | `core/src/pic.rs:680` |
| `protocol_version` | 1 | `core/src/pic.rs:796` |
| `protocol_version` | 1 | `core/src/routes/com.rs:262` |
| `protocol_version` | 1 | `core/src/routes/harp.rs:184` |
| `protocol_version` | 1 | `core/src/server.rs:861` |
| `protocol_version` | 1 | `core/src/server.rs:883` |
| `protocol_version` | 1 | `core/src/server.rs:905` |
| `protocol_version` | 1 | `core/src/server.rs:928` |
| `protocol_version` | 1 | `core/src/sync.rs:104` |
| `protocol_version` | 1 | `core/src/sync.rs:318` |
| `protocol_version` | 1 | `core/src/sync.rs:63` |
| `protocol_version` | 3 | `core/src/mesh.rs:367` |

## Test Count

_Source: `cargo test --release`._

| Binary result line | Passed | Failed | Ignored |
|--------------------|-------:|-------:|--------:|
| (cargo test line) | 284 | 0 | 0 |
| (cargo test line) | 0 | 0 | 0 |
| (cargo test line) | 2 | 0 | 0 |
| (cargo test line) | 3 | 0 | 0 |
| (cargo test line) | 6 | 0 | 0 |
| (cargo test line) | 12 | 0 | 0 |
| (cargo test line) | 7 | 0 | 0 |
| (cargo test line) | 8 | 0 | 0 |
| (cargo test line) | 7 | 0 | 0 |
| (cargo test line) | 0 | 0 | 0 |

**Totals:** 329 passed, 0 failed, 0 ignored.
