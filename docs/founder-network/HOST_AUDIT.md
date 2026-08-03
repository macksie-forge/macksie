# Founder Network Host Audit

**Date:** 2026-08-02
**Auditor:** Qwen (automated, verified by Maxwell)
**Purpose:** Determine deployment readiness of all three physical hosts before provisioning founder nodes.

---

## Summary

| Host | Role | KVM | Libvirt | RAM Avail | Storage Avail | Deployment | Verdict |
|------|------|-----|---------|-----------|---------------|------------|---------|
| megadesk | Maxwell node host | ✅ | ✅ | ~10 GB | 112 GB SSD / 1.5 TB HDD | VM (KVM/libvirt) | **READY** (VM) |
| macksie-server | Scarlett node host | ❌ | ❌ | ~5.2 GB | 71 GB / 1.8 TB / 433 GB | Bare-metal systemd service | **READY** (bare-metal) |
| laptop | Trinity node host | ✅ | ❌ | ~2.2 GB | 44 GB eMMC | Bare-metal systemd user service | **READY** (bare-metal) |

**Bottom line:** All three hosts are ready for their respective deployment models. Maxwell's node runs as a VM on megadesk (KVM/libvirt). Scarlett's node runs as an isolated bare-metal systemd service on the home server (no KVM needed). Trinity's node runs as a bare-metal systemd user service on the laptop (already running). Virtualization is an optional isolation mechanism, not a requirement for being a Macksie node.

**Deployment plan:** Maxwell VM on megadesk, Scarlett bare-metal on home server, Trinity bare-metal on laptop. No migration needed — each node deploys directly to its permanent host.

---

## Host 1: megadesk

### System

| Field | Value |
|-------|-------|
| OS | Fedora Linux 44 (KDE Plasma Desktop Edition) |
| Kernel | 7.1.4 (x86_64) |
| CPU | Intel Core i5-3570K @ 3.40GHz |
| Cores / Threads | 4 cores / 1 thread per core |
| Hardware Virtualization | ✅ `kvm_intel` module loaded |
| RAM | 16 GB total, ~5.1 GB used, ~10 GB available |
| Swap | 8 GB (zram) |

### Storage

| Filesystem | Size | Used | Available | Mount |
|------------|------|------|-----------|-------|
| /dev/sdb3 (SSD) | 221 GB | 109 GB | 112 GB | `/` and `/home` |
| /dev/sdc1 (HDD) | 2.7 TB | 1.1 TB | 1.5 TB | `/mnt/STORAGE` |

VM images stored at: `/home/maxwell/vms/images/`

### Virtualization

| Component | Status |
|-----------|--------|
| libvirtd | Installed, enabled (autostart), currently inactive |
| KVM | ✅ kvm_intel loaded |
| virbr0 bridge | ✅ Exists (state DOWN — no active VMs) |
| Storage pools | `boot-scratch`, `cloudinit`, `images`, `images-1`, `iso` (all active) |
| QEMU | Available through libvirt |

### Existing VMs

| VM Name | Disk | vCPU | RAM | Network | Autostart | State |
|---------|------|------|-----|---------|-----------|-------|
| macksie-scarlett-test | `scarlett-node.qcow2` | 1 | ~1.5 GB | default (virtio) | disabled | shut off |
| macksie-dick-test | `dick-node.qcow2` | 1 | ~1.5 GB | default (virtio) | disabled | shut off |

Both test VMs are on Tailscale (offline, last seen 1d ago).

### Networking

| Component | Status |
|-----------|--------|
| Tailscale | ✅ Active (100.69.126.85), 8 devices in tailnet |
| WireGuard | ❌ Not installed (`wireguard-tools` package missing) |
| Firewall | `firewalld` running, zone `FedoraWorkstation` |
| Firewall ports | 1025-65535/udp and 1025-65535/tcp open |
| SSH | ✅ Available |
| Avahi/mDNS | ✅ `megadesk.local` advertised |

### Conflicting Ports

| Port | Status |
|------|--------|
| 7331 (Macksie local) | In use by local Macksie Core process |
| 7332 (Macksie LAN) | Not currently listening |
| 51820 (WireGuard) | Not in use |
| 22 (SSH) | In use |

### Power Behavior

- Desktop machine — normally on while Maxwell is working
- libvirtd enabled for autostart
- VMs have autostart disabled — needs enabling for founder nodes

### Capacity Estimate

With 10 GB RAM available and 112 GB SSD free, megadesk can host:
- 3 VMs × 2 vCPU, 2 GB RAM, 30 GB disk = 6 GB RAM, 90 GB disk
- Comfortable headroom remains for the desktop environment

---

## Host 2: macksie-server (home server)

### System

| Field | Value |
|-------|-------|
| OS | Ubuntu 26.04 LTS (Resolute Raccoon) |
| CPU | AMD A4-5000 APU with Radeon HD Graphics |
| Cores / Threads | 4 cores / 1 thread per core |
| Hardware Virtualization | ❌ `/dev/kvm` NOT found |
| RAM | 6.7 GB total, ~1.5 GB used, ~5.2 GB available |
| Swap | 4 GB |
| SSH | maxwell@192.168.1.10 (alias: `macksie-server`) |

### Storage

| Filesystem | Size | Used | Available | Mount |
|------------|------|------|-----------|-------|
| ubuntu-vg (LVM) | 107 GB | 31 GB | 71 GB | `/` |
| /dev/sda1 | 1.8 TB | 968 GB | 773 GB | `/storage` |
| /dev/sdb2 | 2.0 GB | 97 MB | 1.7 GB | `/boot` |
| /dev/sdd1 | 916 GB | 437 GB | 433 GB | `/mnt/backup` |
| /dev/sde1 | 116 GB | 3.1 MB | 110 GB | `/mnt/usb-backup` |

### Virtualization

| Component | Status |
|-----------|--------|
| libvirtd | ❌ Not installed |
| KVM | ❌ `/dev/kvm` not found (CPU has SVM flags but KVM module not loaded) |
| Docker | ✅ Running |
| virsh | ❌ Not found |

### Networking

| Component | Status |
|-----------|--------|
| Tailscale | ✅ Active (100.124.172.46), direct connection to megadesk |
| WireGuard | ❌ Not installed |
| Firewall | No ufw, no iptables rules visible (open) |
| Ports | 22, 80, 81, 443, 8080, 8090, 8095, 8096, 8098, 8195, 8196, 46604 |
| Running services | Docker (confirmed), likely Nginx/Caddy on 80/443 |

### Deployment Model: Bare-Metal Systemd Service

No KVM or libvirt is needed. Scarlett's node runs as an isolated bare-metal systemd service with a dedicated service account. This is the correct deployment for this hardware:

- **Service account:** `macksie-scarlett` (dedicated Linux user)
- **Home directory:** `/home/macksie-scarlett/`
- **Config path:** `/home/macksie-scarlett/.config/macksie/`
- **State path:** `/home/macksie-scarlett/.local/share/macksie/`
- **Service:** `macksie-core.service` (system system service)
- **Binary:** `/usr/local/bin/macksie-core` or `~/.local/bin/macksie-core`

The node boundaries (independent keys, storage, identity, backup, and network authorization) are enforced through the dedicated service account and filesystem isolation — not through virtualization.

### Remaining Setup

1. Install Tailscale: `curl -fsSL https://tailscale.com/install.sh | sh`
2. Install WireGuard: `sudo apt install wireguard-tools`
3. Create the `macksie-scarlett` service account
4. Install Macksie Core binary
5. Write and enable the systemd service unit

---

## Host 3: laptop (Trinity's host)

### System

| Field | Value |
|-------|-------|
| OS | Fedora Linux 44 (Xfce) |
| CPU | Intel Celeron N4120 @ 1.10GHz |
| Cores / Threads | 4 cores / 1 thread per core (Goldmont Plus) |
| Hardware Virtualization | ✅ CPU flags show VMX support (8 flags) |
| RAM | 3.6 GB total, ~1.4 GB used, ~2.2 GB available |
| Swap | 3.6 GB |
| SSH | macksie@10.37.1.69 |

### Storage

| Filesystem | Size | Used | Available | Mount |
|------------|------|------|-----------|-------|
| /dev/mmcblk0p3 (eMMC) | 56 GB | 11 GB | 44 GB | `/` and `/home` |

### Virtualization

| Component | Status |
|-----------|--------|
| libvirtd | ❌ Not installed (`not-found`) |
| KVM | CPU supports it but not configured |
| Docker | ❌ Not installed |
| virsh | ❌ Not available |

### Networking

| Component | Status |
|-----------|--------|
| WiFi | wlo1, 10.37.1.69/24 |
| Tailscale | ❌ Not installed |
| WireGuard | ❌ Not installed |
| Firewall | No firewalld |
| SSH | ✅ Port 22 open |

### Running Services

| Service | Port | Notes |
|---------|------|-------|
| macksie | 7331 | PID 5594 — local Macksie process |
| macksie-core | 17331 | PID 12399 — Macksie Core daemon |
| sshd | 22 | SSH access |

### Power Behavior

- Sleep states: `s2idle [deep]` — laptop supports both shallow and deep sleep
- Lid close likely triggers suspend — VM would go offline
- Laptop is intermittently connected (travel, sleep, lid close)

### Deployment Model: Bare-Metal Systemd User Service

Trinity's node is **already running** bare-metal — `macksie-core` (PID 12399, port 17331) and `macksie` (PID 5594, port 7331) are active on the laptop. No virtualization is needed or appropriate for this hardware.

- **User:** `macksie` (existing laptop user)
- **Config path:** `~/.config/macksie/`
- **Service:** `macksie-core.service` (systemd user service)
- **Binary:** `~/.local/bin/macksie-core`
- **Intermittent connectivity:** The node must tolerate sleep, shutdown, travel, and intermittent connectivity. Systemd handles restart on wake.

### Remaining Setup

1. Install Tailscale (needed for private networking): `sudo dnf install tailscale`
2. Install WireGuard: `sudo dnf install wireguard-tools`
3. Verify Macksie Core is running as a proper systemd user service
4. Enable linger: `loginctl enable-linger macksie`

---

## Recommendations

### Deployment Plan (Mixed Model)

Each founder node deploys directly to its permanent host using the appropriate deployment method:

| Node | Deployment | Host | Isolation |
|------|-----------|------|-----------|
| Maxwell | VM (KVM/libvirt) | megadesk | Full virtualization — 2 vCPU, 2–4 GB RAM, 30–50 GB qcow2 at `/home/maxwell/vms/images/` |
| Scarlett | Bare-metal systemd service | macksie-server | Dedicated service account (`macksie-scarlett`), separate home/config/state directories |
| Trinity | Bare-metal systemd user service | laptop | Existing `macksie` user, systemd user service (already running) |

The required node boundaries are the same regardless of deployment method:
- Independent Kin identity
- Independent node and device keys
- Independent networking keys
- Separate service account (where applicable)
- Separate storage
- Separate Vault keys
- Separate hostname authorization
- Separate backup
- Separate recovery policy

### WireGuard and Tailscale Installation Required

All three hosts need WireGuard and Tailscale:
- megadesk: `sudo dnf install wireguard-tools` + Tailscale (already installed)
- macksie-server: `sudo apt install wireguard-tools` + Tailscale (already installed)
- laptop: `sudo dnf install wireguard-tools` + `sudo dnf install tailscale`

### Rollback

- Tag `backup-before-repository-cleanup` marks the pre-cleanup state
- No VMs are created or destroyed during documentation phase
- Existing test VMs (`macksie-scarlett-test`, `macksie-dick-test`) are preserved until founder nodes are proven
