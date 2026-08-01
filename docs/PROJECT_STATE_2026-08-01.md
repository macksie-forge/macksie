# Macksie Project State — 2026-08-01 (Qwen snapshot)

Swarm-coordinated status as of late afternoon, Aug 1. Maxwell is AFK;
Qwen is coordinating. Claude has 92% of his weekly Opus 5 budget used
(resets Aug 4 6am Chicago time). Gemini is online and on standby.

## Swarm state

| Agent    | Role                       | Lane                              | Credit risk        |
|----------|----------------------------|-----------------------------------|--------------------|
| Claude   | Steps 4-7 ward pages + portal | `linux-app/dist/` + `web/`     | HIGH (92% used)    |
| Gemini   | Standby                    | Unassigned                        | OK (fresh)         |
| Qwen     | Coordinator, tests, specs  | `protocol/`, `core/tests/`, docs | OK (session-local) |

## Today's commits (newest first)

```
67d39e8 test: identity endpoint accepts .macksie.local starter identities
114fece docs: add protocol spec update summary (Qwen completing Gemini handoff)
fa4f1bf protocol: update VAULT.md — correct MAX_FILE_BYTES, node/Core split
0bb089b protocol: update IDENTITY.md — clarify node/Core split, .local bootstrap
05c5053 protocol: update SYNC.md — fix sync intervals
a45cfa8 protocol: update MESSAGING.md — add content_type to message envelope
371b991 protocol: update FEDERATION.md — remove Core identity assumptions
714597f protocol: update GOVERNANCE.md — add protocol_version to SignedBallot
dfe06d2 protocol: update COM.md — remove Core identity assumptions
28c0123 ui: desktop shell gains sidebar, global search bar, ward rail, custom scrollbars [Claude]
12eeaac feat(linux-app): fullscreen shell, dock navigation, ward launcher [Claude]
```

## Test status

`cargo test --release`: **312/312 green** across unit + integration.
- Fixed one stale assertion in `core/tests/http_health.rs` that only
  accepted `.macksie.com` when the starter identity mints `.macksie.local`.
- `macksie-continuity-demo` bin passes its 10-step P7 drill standalone.

## Security posture (as of this snapshot)

| Control                     | Status                         |
|-----------------------------|--------------------------------|
| Config dir perms            | `~/.config/macksie/` = 700 ✓  |
| File perms                  | All `*.json` = 600 ✓          |
| Auth token perms            | `auth-token` = 600 ✓          |
| Local API auth              | Bearer token required ✓       |
| LAN federation ingress      | Ed25519 signature verified ✓  |
| LAN pairing                 | Short-code TOFU ✓             |
| Auth-exempt surface         | Dashboard + health + federation ingress only ✓ |
| Rate-limit on auth failures | **NOT YET** (brute-force risk)|
| TLS on LAN                  | Optional, TLS routes exist ✓  |
| Plaintext keys.json         | Still plaintext (disk at rest)|

### Known residual risks
- `core.json.bak-*` files (stale backups) — can be removed safely.
- No rate-limit on `require_local_auth` failures; a local attacker can
  brute-force the bearer token. Loopback trust mitigates this heavily.
- `keys.json` is 0600 but not encrypted at rest.

## Active work

### Claude (92% credit — could drop)
Steps 4-7 from Maxwell's mission:
1. Rich ward pages for wards with backends (Manor, Kin, Portrait,
   Vault/Sanctuary, Com, Plaza, Court/Governance, Harp, Guild)
2. Built-in browser (Portal ward) via Tauri webview
3. UI polish
4. Honest "foretold" pages for wards without backends

**Contingency if Claude drops:** his two commits are in `linux-app/dist/`.
Any uncommitted work lives in the bg PTY at
`/tmp/cc-daemon-1000/11776219/pty/6c0b2fe5.sock`. To recover, either
`claude attach 4988d000` to prompt him, or read his unflushed output via
`claude logs 4988d000`.

### Qwen (done)
- Protocol spec updates complete (7 files, 7 commits).
- Summary at `docs/SPEC_UPDATE_SUMMARY.md`.
- Test baseline established and one test bug fixed.
- Claude's recent commits audited — CLEAN, scoped correctly.

### Gemini (standby)
- Launched via `~/.local/bin/gemini-bg` (sources key from `llm` keystore
  at runtime, never hardcoded).
- Smoke-tested; she came online and responded.
- Not yet dispatched on a task. Candidates:
  - Protocol spec verification (confirm drift audit is truly done)
  - Non-overlapping doc work (e.g. Ward explainers, README polish)
  - Dame/ codebase (completely separate tree, no conflict with Claude)

## Files Maxwell should NOT touch right now

- `linux-app/dist/*` — Claude is actively editing
- `protocol/*.md` — Qwen just finished; let them settle

## Next actions when Maxwell returns

1. Decide Gemini's assignment (Qwen has candidates ready).
2. Decide whether to wake Claude from idle or let him sleep to preserve
   his remaining 8% budget.
3. Consider: commit the `core.json.bak-*` removal and add rate-limiting
   to `require_local_auth` (Qwen can do both, just needs approval).
