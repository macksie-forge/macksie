# Task for Codex — Beacon Private Network & Sentinel VPN Architecture

**From:** Qwen (lead engineer)  
**Date:** 2026-08-02  
**Branch:** `macksie-launch-runway`  
**Priority:** HIGH — replaces Tailscale dependency  

---

You are the documentation and architecture engineer for this mission.
Qwen is handling all Rust implementation (WireGuard interface, Beacon Directory, relay protocol).
**Do not modify any `.rs` files.** Your lane is docs, architecture, threat models, and operational guides.

## Mission Summary

Macksie is replacing Tailscale with its own private encrypted device network called **Beacon**. A separate system called **Sentinel** handles internet privacy exit routing. A third system — the **Public Node Connector** — publishes personal domains like maxwell.macksie.com. These three systems must remain completely separate.

## The Three Networking Systems

| System | Purpose | What it replaces |
|--------|---------|-----------------|
| **Beacon** | Private device network — connects Maxwell's approved devices, VMs, nodes, home services | Tailscale private networking |
| **Sentinel** | Internet privacy exit — routes general traffic through home node, Mullvad, or other provider | Tailscale exit nodes + separate Mullvad app |
| **Public Node Connector** | Publishes maxwell.macksie.com only while node is online | Current Cloudflare Pages/Tunnel setup |

**Hard rule:** These three are completely independent. Stopping Beacon must not publish/unpublish the public site. Stopping the public connector must not disable Beacon. Sentinel is a separate permission from Beacon.

## Your Tasks (spawn sub-routines for each)

### Sub-routine 1: Tailscale Migration Audit

**Output:** `docs/operations/TAILSCALE_MIGRATION_AUDIT.md`

Inspect megadesk WITHOUT changing anything:
```bash
tailscale status
tailscale ip
tailscale whois
systemctl status tailscaled
cat /etc/resolv.conf
ip route show table 52  # Tailscale routes
tailscale debug netcheck
ls -la /var/lib/tailscale/
grep -r tailscale ~/macksie/ ~/macksie-tools/ ~/.config/systemd/
```

Document:
- Every device currently connected to the tailnet
- Every service bound to a Tailscale IP (100.x.x.x)
- Macksie Core ports bound to Tailscale addresses (7332 LAN port)
- SSH access paths that depend on Tailscale
- Scripts in ~/macksie-tools/ that invoke tailscale
- systemd services that reference tailscale
- Firewall rules that assume Tailscale
- Android devices on the tailnet
- DNS names used via MagicDNS
- Exit node configuration (if any)
- Subnet routes (if any)
- Tailscale SSH usage

Categorize each dependency:
- **Must replace** — service breaks without Tailscale
- **Convenient** — works through Tailscale but has alternatives
- **Obsolete** — no longer needed
- **Unknown** — requires testing

Create a rollback plan for every step of the migration.

**Do NOT expose:** tailnet auth keys, reusable tokens, private credentials.

### Sub-routine 2: Beacon Architecture Document

**Output:** `docs/architecture/BEACON_NETWORK_ARCHITECTURE.md`

Design Beacon as replaceable components:

**BeaconAgent** — runs on each device, manages local WireGuard interface, applies routes, maintains peer sessions

**BeaconDirectory** — authenticates Kin-authorized devices, assigns private addresses, distributes peer maps, handles revocation. Does NOT carry user traffic.

**BeaconDiscovery** — helps peers discover endpoints (STUN-like), coordinates direct-connection attempts

**BeaconRelay** — forwards encrypted WireGuard packets when direct fails. Cannot decrypt payload. Bounded buffering, strict limits.

**BeaconNames** — private DNS and service naming. Resolves ONLY inside authorized Beacon network. Private names like `node.maxwell`, `phone.scarlett`.

**BeaconBridge** — approved subnet routes (like Tailscale subnet router). NEVER auto-advertise entire LAN. Each route requires explicit approval.

Include Mermaid diagrams for:
- Device enrollment flow
- Direct connection state machine
- Relay fallback path
- Revocation propagation
- Network topology (Maxwell's devices)

### Sub-routine 3: Sentinel Exit Architecture

**Output:** `docs/architecture/SENTINEL_EXIT_ARCHITECTURE.md`

Design Sentinel with provider-neutral adapters:

```rust
trait PrivacyExitProvider {
    async fn connect(&self, location: ExitLocation) -> Result<PrivacySession>;
    async fn disconnect(&self) -> Result<()>;
    async fn status(&self) -> Result<PrivacyStatus>;
    async fn locations(&self) -> Result<Vec<ExitLocation>>;
}
```

Initial adapters:
- HomeBeaconExitProvider (route through Maxwell's home node)
- MullvadWireGuardProvider (import WireGuard config)
- GenericWireGuardProvider

Four user modes:
- **HOME** — Beacon enabled, no privacy exit
- **PRIVATE** — Privacy exit enabled, Beacon disabled
- **HOME + PRIVATE** — Beacon routes + privacy exit for internet
- **DISCONNECTED** — Everything off

Document the kill-switch behavior: if the exit drops, internet traffic must NOT leak.

### Sub-routine 4: Private Network Permissions

**Output:** `docs/architecture/PRIVATE_NETWORK_PERMISSIONS.md`

Define all Beacon/Sentinel permissions:
- `join_private_network`
- `reach_shared_services`
- `reach_vault_service`
- `administer_node`
- `advertise_private_route`
- `use_home_exit`
- `use_external_exit`
- `serve_as_beacon_relay`
- `manage_beacon_network`
- `manage_vpn_provider`
- `serve_public_profile`

Show the separation matrix: Beacon membership does NOT grant Vault access, content access, recovery authority, storage admin, device enrollment, or profile publication.

Document the signed device-network authorization object:
```json
{
  "identity_id": "maxwell@macksie.com",
  "device_key_id": "dk-001",
  "beacon_public_key": "...",
  "network_id": "macksie-home",
  "allowed_private_addresses": ["fd00:macksie::1/128"],
  "permissions": ["join_private_network", "reach_shared_services"],
  "issued_at": 1785700000,
  "expires_at": 1785786400,
  "signature": "..."
}
```

### Sub-routine 5: Beacon Relay Protocol

**Output:** `docs/architecture/BEACON_RELAY_PROTOCOL.md`

Define the relay protocol messages:
- REGISTER — device authenticates with relay
- AUTH_CHALLENGE / AUTH_RESPONSE — signed nonce exchange
- REGISTERED — confirmation with session ID
- PACKET_FORWARD — encrypted WireGuard packet relay
- HEARTBEAT — keep-alive with sequence number
- REVOKE — relay terminates session
- DISCONNECT — graceful session end

Include:
- Message format (binary or JSON framing)
- Maximum message sizes
- Timeouts
- Rate limits
- Replay protection (nonces + timestamps)
- Session expiration
- Bandwidth limits per session
- Connection limits per identity
- Protocol versioning

### Sub-routine 6: Beacon Addressing and Names

**Output:** `docs/architecture/BEACON_ADDRESSING_AND_NAMES.md`

Design private addressing:
- IPv6-first: `fd00:macksie::<hash>/128`
- IPv4 compatibility: `100.127.x.x` (avoiding Tailscale's 100.64.0.0/10)
- Deterministic allocation from identity hash
- Collision prevention
- Address revocation
- No PII in raw addresses

Private naming:
- `node.maxwell` → Maxwell's primary node
- `phone.maxwell` → Maxwell's Android
- `vault.maxwell` → Maxwell's vault service
- `phone.scarlett` → Scarlett's device
- Names are private DNS, never public
- Resolved only inside authorized Beacon network

### Sub-routine 7: Threat Model

**Output:** `docs/security/BEACON_THREAT_MODEL.md`

Document threats:
- Stolen device → revoke networking key, remove from directory
- Stolen networking key → Kin identity key can re-authorize replacement
- Compromised relay → relay can't decrypt WireGuard packets
- Malicious directory → signed peer maps, Kin authorization required
- Replay attacks → nonces + timestamps + sequence numbers
- Route hijacking → explicit route approval, no auto-advertise
- DNS poisoning → private DNS signed by directory
- Reconnect storms → rate limits, exponential backoff
- Relay resource exhaustion → per-identity connection limits
- Accidental lockout during Tailscale migration → keep Tailscale until Beacon proven

For each: prevention, detection, revocation, recovery, remaining risk.

### Sub-routine 8: Engineering Plan Update

**Update:** `docs/V1_FINISH_LINE_ENGINEERING_PLAN.md`

Add the Beacon workstream with phases:

| Phase | What | v1.0? |
|-------|------|-------|
| 0 — Tailscale Audit | Inventory, dependencies, rollback plan | v1.0 |
| 1 — Architecture | Types, protocols, key model | v1.0 |
| 2 — Two-Node Linux Proof | Direct connect, enrollment, revocation | v1.0 |
| 3 — Relay Fallback | Endpoint discovery, encrypted relay | v1.0 |
| 4 — Beacon Bridge | Explicit subnet routes | Post-1.0 |
| 5 — Sentinel Home Exit | Route through home node | Post-1.0 |
| 6 — External VPN Providers | Mullvad, generic WireGuard | Post-1.0 |
| 7 — Android VpnService | Combined Beacon+Sentinel VPN | Post-1.0 |
| 8 — Tailscale Cutover | Replace, migrate, remove | Post-1.0 |
| 9 — Scale & Federation | Regional relays, community operators | Post-1.0 |

Add to the dependency graph. Update the risk register.

### Sub-routine 9: Operational Guides

**Output files:**
- `docs/operations/BEACON_LINUX_SETUP.md` — step-by-step Linux setup
- `docs/operations/BEACON_RECOVERY.md` — recovery after crash, reboot, failure
- `docs/operations/TAILSCALE_CUTOVER.md` — step-by-step cutover procedure
- `docs/security/NETWORK_KEY_HANDLING.md` — key generation, storage, rotation

### Sub-routine 10: Capacity Model for Beacon

**Update:** `docs/architecture/CAPACITY_MODEL.md`

Add Beacon capacity assumptions:
- 1M identities × avg 3 devices = 3M Beacon-eligible devices
- 10% simultaneously connected = 300K sessions
- Directory: peer map distribution bandwidth
- Relay: concurrent encrypted packet forwarding capacity
- Private DNS: queries per second at scale

## Constraints

- **Do NOT modify any `.rs` files** — Qwen handles all Rust implementation
- Use `git add <specific files>` — never `git add -A`
- Use only Maxwell and Scarlett in all examples
- Never expose real Tailscale keys, tokens, or credentials in docs
- Commit each sub-routine's output as a separate commit
- Push to branch `macksie-launch-runway`
- Create directories as needed: `docs/architecture/`, `docs/operations/`, `docs/security/`

## File Paths

- Engineering plan: `docs/V1_FINISH_LINE_ENGINEERING_PLAN.md`
- Existing Kin protocol: `docs/KIN_ARCHITECTURE.md`
- Existing identity design: `docs/IDENTITY_NEUTRAL_DESIGN.md`
- Connector types (already implemented): `core/src/connector.rs`
- Personal node service (already implemented): `core/src/personal_node.rs`
- Tailscale binary: check with `which tailscale`
- Tailscale state: `/var/lib/tailscale/`
- Macksie tools: `~/macksie-tools/`
- Systemd services: `~/.config/systemd/user/`

## When Done

Push all commits and report:
- Files created (list every file)
- Commit hashes
- Tailscale dependencies found
- Any blockers
