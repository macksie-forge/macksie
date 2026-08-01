# Security Hardening Notes — 2026-08-01

**Author:** Qwen
**Status:** Proposed, not applied (live service restart required)

## What shipped today (already applied)

1. **Auth rate-limit** (commit `5bf93fc`):
   - 10 failures per 60-second sliding window
   - Returns 429 + `Retry-After` after threshold
   - `record_success()` resets counter
   - 6 tests covering all behaviors (commit `50857b8`)

2. **Filesystem perm tightening** (applied manually, not in git):
   - `~/.config/macksie/vault_files/` 755 → 700 (user uploads)
   - `~/.config/macksie/kin/` 755 → 700 (grants + revocations)
   - `~/.config/macksie/tls/` 755 → 700 (TLS key material)
   - `~/macksie/.macksie/` 755 → 700 (Dame state)
   - These directories were created before the code was hardened;
     `paths::ensure_private_state_dir()` now does 700 at creation.

## Code audit — already solid

- `core/src/paths.rs::write_private_file` → 0600 on every sensitive file
- `core/src/paths.rs::write_private_file_atomic` → 0600 via rename
- `core/src/paths.rs::ensure_private_state_dir` → 0700 on state dir
- All sensitive writers (auth.rs, identity.rs, config.rs, kin.rs,
  harp.rs, melee.rs, outbox.rs, mesh.rs) route through these helpers.
- `os/images/acceptance_sign_key.pem` is gitignored (never tracked).
- `~/.config/macksie/` and every `*.json` inside are 0600/0700.

## Proposed systemd hardening (not applied)

Current unit:
```ini
[Unit]
Description=Macksie Core Personal Network Service
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
ExecStart=%h/.local/bin/macksie-core
Restart=on-failure
RestartSec=2

[Install]
WantedBy=default.target
```

Proposed additions to `[Service]`:
```ini
# Defense-in-depth sandboxing
PrivateTmp=true
NoNewPrivileges=true
ProtectSystem=strict
ReadWritePaths=%h/.config/macksie %h/.local/share/macksie
ProtectKernelTunables=true
ProtectKernelModules=true
ProtectControlGroups=true
RestrictRealtime=true
RestrictSUIDSGID=true
MemoryDenyWriteExecute=true
LockPersonality=true
SystemCallArchitectures=native
```

**Trade-offs:**
- `ProtectHome=true` would block access to `~/macksie/` and `~/.config/macksie/`,
  so use `ReadWritePaths=` explicitly.
- `PrivateNetwork=true` would break LAN federation and mesh — leave out.
- `RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX` blocks raw sockets but
  may break UDP mesh; test before applying.
- `CapabilityBoundingSet=~CAP_NET_BIND_SERVICE` not needed (ports > 1024).

Apply with:
```bash
systemctl --user daemon-reload
systemctl --user restart macksie-core.service
```

## Residual risks (accepted)

- `keys.json` is 0600 but plaintext on disk — full-disk encryption (LUKS)
  is the proper mitigation. Not Macksie's responsibility.
- `core.json.bak-20260730202515` (130 bytes, pre-identity-neutral) —
  safe to delete but left alone per "preserve existing work" rule.
- `directory.json.lab-pollution-backup-20260801` — lab artifact,
  safe to delete but left for Maxwell to decide.

## Not yet addressed

- **No LAN auth middleware** (from AGENTS.md "MEDIUM"): LAN router is
  deliberately unauthenticated because federation + pairing use signatures
  and short codes. This is a design choice, not a gap.
- **No HTTP rate-limit on the LAN listener**: a hostile LAN peer could
  flood requests. Low priority — Ed25519 verification is fast and a
  hostile LAN peer is already a bigger problem than rate-limiting helps.
- **`/api/v1/com/key/{identity}` is not Kin-gated** (flagged by
  verification subagent, see `docs/GEMINI_SPEC_VERIFICATION.md`):
  Spec (COM.md §2.2) claims `com.key.read` capability is required, but
  `core/src/routes/com.rs:96` does `key_exchange.lookup(&identity)`
  with no capability check. Any bearer-token holder can enumerate keys
  for any identity. Proper fix requires threading caller identity into
  the handler and checking for an accepted grant from that identity to
  the target with `com.key.read` capability. Medium-risk gap — keys
  are intended to be shared (that's the point of key exchange), so the
  confidentiality impact is bounded; but enumeration lets an attacker
  learn which identities have published exchange keys.
