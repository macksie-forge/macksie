# Task for Codex — Personal Node Architecture & Documentation

**From:** Qwen (lead engineer)  
**Date:** 2026-08-02  
**Branch:** `macksie-launch-runway`  
**Priority:** HIGH — v1.0 critical path  

---

You are the documentation and infrastructure engineer for this task.
Qwen is handling all Rust implementation (connector trait, hostname authorization, relay prototype, tests).
**Do not modify any `.rs` files.** Your lane is docs, deployment configs, and architecture documents.

## Context

Macksie is building a personal-node system where each identity (maxwell.macksie.com, scarlett.macksie.com) is served ONLY by that identity's authorized running node. No static fallbacks. No central hosting. When the node stops, the domain stops.

The core Rust implementation (connector trait, hostname auth, relay) is being built by Qwen in parallel. You handle everything else.

## Your Tasks (in order)

### Task 1: Update the Engineering Plan

Read `docs/V1_FINISH_LINE_ENGINEERING_PLAN.md`. Add a new major section titled:

**"PERSONAL NODE REACHABILITY AND RELAY NETWORK"**

Include these phases with dependencies, risks, acceptance criteria, and v1.0 boundaries:

**PHASE 1 — MAXWELL VM PROOF (v1.0 required)**
- Maxwell's node runs in a VM on megadesk (Dell OptiPlex 7010, Fedora 44, libvirt/QEMU)
- VM specs: 2 vCPU, 4GB RAM, 60GB disk, NAT networking, headless Linux
- Node serves local HTTP, Cloudflare Tunnel connector publishes it
- maxwell.macksie.com works ONLY while VM + node + connector are running
- Stopping the VM removes the public profile entirely
- No static fallback exists

**PHASE 2 — CONNECTOR ABSTRACTION (v1.0 required)**
- Cloudflare-specific behavior isolated behind `NodeConnector` trait
- Node identity and authorization don't depend on Cloudflare directly
- Same node can later use Macksie-native relay instead

**PHASE 3 — AUTOMATED NODE ENROLLMENT (v1.0 required)**
- Identity-authorized node registration
- Hostname authorization with signed claims
- Connector credential issuance, revocation, rotation
- Migration to new hardware
- Online/offline presence tracking
- Auditable lifecycle events

**PHASE 4 — MACKSIE INGRESS PROTOTYPE (post-1.0)**
- Shared ingress service with wildcard hostname routing
- Authenticated outbound node sessions
- In-memory development registry
- Strict hostname-to-identity authorization
- No profile persistence at ingress
- Offline nodes return unavailable

**PHASE 5 — REGIONAL RELAYS (post-1.0)**
- Multiple relay instances with consistent-hash routing
- Registry sharding, relay failover
- Abuse controls, privacy-preserving metrics
- Independently operated relay support

**PHASE 6 — MILLION-NODE READINESS (post-1.0)**
- Capacity modeling and load tests
- Regional deployment, multi-provider support
- Community relays, protocol documentation

Clearly label each phase as: v1.0 required | post-1.0 scaling | future

### Task 2: Write the Million-Node Architecture Document

Create `docs/architecture/PERSONAL_NODE_RELAY_NETWORK.md`

This must explain (with Mermaid diagrams where useful):

1. **Why one Cloudflare Tunnel per identity doesn't scale** — manual credential management, provider lock-in, no federation
2. **Why one giant shared tunnel is wrong** — breaks identity isolation, one credential serves all hostnames
3. **Why Macksie needs provider-neutral connectors** — Cloudflare today, Macksie relays tomorrow, community relays eventually
4. **Architecture overview:**
   ```
   identity.macksie.com → nearest ingress relay → live session registry → authorized node → response
   ```
5. **Wildcard DNS and hostname routing** — `*.macksie.com` resolves to ingress, ingress routes by Host header to authenticated session
6. **Authenticated outbound sessions** — nodes connect OUT to relays (no inbound ports needed), authenticate with signed identity + device key
7. **Session registry design** — in-memory for dev, distributed for prod, maps hostname → live connection
8. **Consistent-hash sharding** — identity hash determines which relay shard holds the session
9. **Regional relays** — geographic distribution, nearest-relay discovery via DNS or Directory
10. **Multi-relay connections** — nodes connect to 2+ relays for redundancy
11. **Relay federation** — independent operators running compatible relay software
12. **Revocation** — revoked node session terminated immediately, cannot reconnect
13. **Abuse prevention** — rate limits, DDoS boundaries, connection quotas per identity
14. **Privacy and metadata minimization** — relays see hostname + encrypted traffic, never profile content
15. **Offline behavior** — no live session = 502/503, no cached content, no fallback
16. **Failover** — node reconnects to backup relay within heartbeat interval
17. **Migration from Maxwell Cloudflare proof** — Phase 1 uses Cloudflare Tunnel as connector, later replaced by Macksie relay connector without changing identity or authorization
18. **Risks and mitigations** — single-relay failure, relay operator trust, DNS hijacking, session hijacking
19. **What's required for 1.0** — Phases 1-3 only
20. **What remains post-1.0** — Phases 4-6

### Task 3: Write the Capacity Model

Create `docs/architecture/CAPACITY_MODEL.md`

Cover these planning assumptions (clearly marked as provisional):

| Metric | Assumption |
|--------|-----------|
| Registered identities | 1,000,000 |
| Simultaneous node sessions | 100,000 (10% online) |
| Requests per second | 10,000 |
| Memory per connected session | 2-4 KB (session metadata) |
| Heartbeat interval | 30 seconds |
| Heartbeat bandwidth per session | ~100 bytes/30s |
| Registry storage | ~400 MB (100K sessions × 4KB) |
| Relay CPU | TBD (model after nginx reverse proxy) |
| Network per relay | ~50 Mbps sustained |
| Regional distribution | 5-7 regions initially |
| Failure domain | Single region (max ~20K sessions affected) |
| Reconnect storm | 100K nodes reconnecting in 60s = ~1,667/sec |

Include calculations for:
- Total heartbeat bandwidth
- Registry memory at scale
- Relay count needed for 10K RPS
- Regional session distribution
- Time to detect offline node (heartbeat timeout)
- Time to propagate revocation across all relays

### Task 4: Create Maxwell VM Deployment Files

Create the following files under `infra/maxwell-node/`:

**`infra/maxwell-node/README.md`** — Complete deployment guide:
- VM prerequisites (libvirt, Fedora cloud image, 2 vCPU, 4GB RAM, 60GB disk)
- Node installation steps
- Connector installation (cloudflared)
- systemd service files
- Environment file layout (no secrets committed)
- Start/stop/restart/status/logs commands
- Credential rotation procedure
- Node revocation procedure
- Migration to replacement hardware
- Complete removal

**`infra/maxwell-node/maxwell-node.service`** — systemd unit for the personal-node web service

**`infra/maxwell-node/maxwell-connector.service`** — systemd unit for the Cloudflare Tunnel connector

**`infra/maxwell-node/maxwell-node.env.example`** — Environment variable template (no real secrets):
```
MACKSIE_IDENTITY=maxwell@macksie.com
MACKSIE_HOSTNAME=maxwell.macksie.com
MACKSIE_NODE_KEY_ID=<device-key-id>
MACKSIE_LISTEN_PORT=8090
CLOUDFLARE_TUNNEL_TOKEN=<from-cloudflare-dashboard>
```

**`infra/maxwell-node/vm-create.sh`** — Script to create the Maxwell VM using virt-install/libvirt

**`infra/maxwell-node/.gitignore`** — Exclude .env, secrets, keys, tunnel credentials

Do NOT commit any real credentials, tokens, or private keys.

### Task 5: Update the Roadmap Page

Update `web/macksie-com/roadmap/index.html` to include the new Personal Node workstream:
- Phase 1: Maxwell VM Proof (IN DEVELOPMENT)
- Phase 2: Connector Abstraction (IN DEVELOPMENT)
- Phase 3: Automated Node Enrollment (PLANNED)
- Phase 4: Macksie Ingress Prototype (POST-1.0)

## Constraints

- **Do NOT modify any `.rs` files** — Qwen handles all Rust code
- **Do NOT modify `web/macksie-com/styles.css`** — design system is stable
- **Do NOT modify `web/macksie-com/index.html`** — homepage is deployed
- Use `git add <specific files>` — never `git add -A`
- Commit in logical chunks with clear messages
- Push to branch `macksie-launch-runway` when done

## File Paths

- Engineering plan: `docs/V1_FINISH_LINE_ENGINEERING_PLAN.md`
- Architecture docs: `docs/architecture/` (create directory if needed)
- VM deployment: `infra/maxwell-node/` (create directory)
- Roadmap page: `web/macksie-com/roadmap/index.html`
- Existing Kin protocol: `docs/KIN_ARCHITECTURE.md`
- Existing identity design: `docs/IDENTITY_NEUTRAL_DESIGN.md`
- Existing vault design: `docs/ENCRYPTED_VAULT_DESIGN.md`

## Identity Examples

Use ONLY Maxwell and Scarlett in all examples, tests, and documentation:
- `maxwell@macksie.com` / `maxwell.macksie.com`
- `scarlett@macksie.com` / `scarlett.macksie.com`

Never use Dick, Dame, or any other identity in documentation.

## When Done

Push all commits to `macksie-launch-runway` and report:
- Files created/modified
- Commit hashes
- Any blockers encountered
