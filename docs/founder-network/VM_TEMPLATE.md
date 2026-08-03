# VM Template — Identity-Free Node Image

**Status: DESIGN ONLY** — No template image exists yet. This document specifies
what the template will include, what it must exclude, and how to clone it safely.

---

## Purpose

One reusable, identity-free VM template is built once and cloned for each
founder node. The template contains everything needed to run Macksie Core but
nothing that identifies a specific person, device, or relationship. Each clone
generates its own identity, keys, and configuration on first boot.

The template is the foundation of the founder network build process (Phase 1).
It ensures that no private key, identity, or configuration artifact is
accidentally copied between nodes.

---

## What the Template Includes

### Base System

- Minimal Debian 12 (Bookworm) installation
- Standard security updates applied at build time
- `cloud-init` or equivalent first-boot provisioning
- SSH server configured (key-only authentication, no password)
- Firewall rules (UFW or iptables): deny all inbound except SSH and Macksie ports

### Macksie Node Binaries

- `macksie-core` binary (release build, current version at template creation time)
- Systemd service unit: `macksie-core.service`
  - `After=network-online.target`
  - `Restart=on-failure`
  - `WantedBy=multi-user.target`
  - Hardened with sandbox directives (see `docs/M01_SYSTEMD_SANDBOX_DESIGN.md`)
- Service disabled by default — enabled during first-boot enrollment

### Logging and Health

- `journald` configured with rate limiting and persistent storage
- Health check endpoint: `http://127.0.0.1:7331/healthz`
- Health check script: `/usr/local/bin/macksie-healthcheck`
  - Checks service status, disk usage, memory, network connectivity
  - Reports to stdout; does not phone home

### Update Hooks

- `/usr/local/bin/macksie-update` — fetches and verifies signed binary updates
- Systemd timer: `macksie-update.timer` (daily, randomized delay)
- Update verification: signature check against known release key before install

### Backup Hooks

- `/usr/local/bin/macksie-backup` — exports encrypted identity/config archive
- Systemd timer: `macksie-backup.timer` (daily)
- Backup destination: configurable (local path or remote mount)
- Backup content: `~/.config/macksie/` (keys, identity, device, core config)
- Backup encryption: AES-256-GCM with a backup-specific key

### First-Boot Enrollment

- `/usr/local/bin/macksie-enroll` — first-boot script that:
  1. Generates Ed25519 identity keypair locally
  2. Generates Ed25519 node signing key
  3. Generates networking key (for Beacon/mesh)
  4. Creates `identity.json`, `keys.json`, `device.json`, `core.json`
  5. Signs hostname authorization for the assigned personal domain
  6. Enables and starts `macksie-core.service`
  7. Disables itself (one-shot service)
- Enrollment is interactive or driven by cloud-init user-data
- No enrollment data leaves the VM until the operator explicitly registers

---

## What the Template Must NOT Include

These items must be verified absent from the template image before any clone:

| Forbidden Item | Why |
|----------------|-----|
| Any identity (`identity.json`) | Identity is generated per-node on first boot |
| Any private key (`keys.json` with private material) | Keys are generated locally, never copied |
| Any recovery secret or Shamir share | Recovery is configured by the user post-enrollment |
| Any tunnel token (Cloudflare, Tailscale, WireGuard) | Tunnel credentials are provisioned per-node |
| Any address authorization (signed hostname grant) | Authorization is issued per-identity, per-host |
| Copied machine IDs (`/etc/machine-id`) | Must be regenerated per clone |
| User data or home directory contents | No personal files in the template |
| Runtime logs (`/var/log/`) | Template ships clean, no prior log history |
| Production databases or state directories | No pre-existing Macksie state |
| SSH host keys | Regenerated per clone |
| Baked-in passwords or credentials | Zero secrets in the template |

---

## Safe Cloning Process

These ten steps must be followed in order for each founder node:

### Step 1 — Create Clean Template

Build the base image from a fresh Debian 12 install. Install Macksie Core,
systemd units, health checks, update hooks, and backup hooks. Run the
enrollment script in dry-run mode to verify it works without writing state.

### Step 2 — Verify No Identity

```bash
# Inside the template VM
test ! -f ~/.config/macksie/identity.json
test ! -f ~/.config/macksie/keys.json
test ! -f ~/.config/macksie/device.json
test ! -f ~/.config/macksie/core.json
ls -la ~/.config/macksie/ 2>/dev/null  # should not exist or be empty
```

### Step 3 — Verify No Private Keys

```bash
# Search entire filesystem for private key material
find / -name "*.pem" -o -name "*.key" -o -name "keys.json" 2>/dev/null
# Should return nothing
```

### Step 4 — Verify No Hostname Authorization

```bash
# Check for signed hostname grants
test ! -f ~/.config/macksie/kin/hostname_auth.json
grep -r "macksie.com" ~/.config/macksie/ 2>/dev/null
# Should return nothing
```

### Step 5 — Verify No Tunnel Credentials

```bash
# Check for Cloudflare, Tailscale, WireGuard configs
test ! -f /etc/cloudflared/*
test ! -f /var/lib/tailscale/*
test ! -f /etc/wireguard/*
```

### Step 6 — Clone the Template

```bash
# From the host
virt-clone --original macksie-template \
           --name macksie-<founder> \
           --file /home/maxwell/vms/images/macksie-<founder>.qcow2
```

### Step 7 — Regenerate Machine IDs

```bash
# Inside the cloned VM, before first boot
rm -f /etc/machine-id
systemd-machine-id-setup
ssh-keygen -A  # regenerate SSH host keys
```

### Step 8 — Generate Identity

```bash
# Run enrollment — generates identity, keys, node authorization
sudo /usr/local/bin/macksie-enroll \
  --name <founder-name> \
  --domain <founder>.macksie.com
```

### Step 9 — Generate Independent Keys

Enrollment generates all keys locally:
- Ed25519 identity signing key (never leaves the node)
- Ed25519 node key (for inter-node protocol messages)
- X25519 exchange key (for E2EE key agreement)
- Networking key (for Beacon mesh discovery)

All keys are encrypted at rest with the platform secret store.

### Step 10 — Authorize Correct Identity and Hostname

- The node signs a hostname authorization binding its identity public key
  to `<founder>.macksie.com`.
- The authorization is submitted to the address registry (when built).
- Other nodes verify the authorization through the Kin protocol.

---

## Suggested Resources

| Resource | Allocation | Notes |
|----------|------------|-------|
| vCPU | 2 | Macksie Core is lightweight; 2 cores handle concurrent requests |
| RAM | 2–4 GB | 2 GB minimum; 4 GB if Vault grows or Ward data is substantial |
| System disk | 30–50 GB | qcow2 thin-provisioned; holds OS + binary + config |
| Data disk | Separate where practical | Encrypted; holds Vault files and user data |
| Network | virtio | Bridged or NAT with port forwarding |
| Display | None (headless) | VMs are managed via SSH and systemd |

### Port Assignments (inside VM)

| Port | Service | Exposure |
|------|---------|----------|
| 7331 | Macksie local API | Loopback only |
| 7332 | Macksie LAN API | Bridged to host LAN |
| 22 | SSH | Key-only, restricted source IPs |

---

## Verification Commands

These commands verify a cloned node is correctly provisioned. They are
conceptual — they do not work yet because no VMs exist.

```bash
# Verify identity was generated
test -f ~/.config/macksie/identity.json
jq '.canonical_name' ~/.config/macksie/identity.json

# Verify keys are present and encrypted
test -f ~/.config/macksie/keys.json
jq '.signing_key.public' ~/.config/macksie/keys.json

# Verify hostname authorization
test -f ~/.config/macksie/kin/hostname_auth.json
jq '.hostname' ~/.config/macksie/kin/hostname_auth.json

# Verify Macksie Core is running
systemctl is-active macksie-core

# Verify health check
curl -s http://127.0.0.1:7331/healthz | jq '.status'

# Verify machine ID is unique
cat /etc/machine-id

# Verify no template identity leaked
test "$(jq -r '.canonical_name' ~/.config/macksie/identity.json)" = "<expected-name>"
```

---

## Template Lifecycle

1. **Build** — create from fresh Debian 12 install, install Macksie, verify clean.
2. **Freeze** — shut down, mark as template in libvirt (`virsh dumpxml` → save XML).
3. **Clone** — one clone per founder (Maxwell, Scarlett, Trinity).
4. **Update** — when a new Macksie Core version ships, rebuild the template
   from scratch (do not update in place). Old clones continue running with
   their own update hooks.
5. **Deprecate** — old templates are deleted after all clones have been
   rebuilt or confirmed stable on the new version.

---

## Rollback

If a clone fails during enrollment or produces an invalid state:

1. Destroy the clone: `virsh destroy macksie-<founder> && virsh undefine macksie-<founder>`
2. Delete the disk: `rm /home/maxwell/vms/images/macksie-<founder>.qcow2`
3. Re-clone from the template and repeat enrollment.

The template itself is never modified by the cloning process.

---

*Last updated: 2026-08-02 · Status: DESIGN ONLY*
