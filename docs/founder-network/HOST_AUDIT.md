# Founder Network Host Audit

**Date:** 2026-08-02
**Auditor:** Qwen (automated, verified by Maxwell)
**Purpose:** Determine virtualization readiness of all three physical hosts before provisioning founder nodes.

---

## Summary

| Host | Role | KVM | Libvirt | RAM Avail | Storage Avail | Verdict |
|------|------|-----|---------|-----------|---------------|---------|
| megadesk | Maxwell node host | ✅ | ✅ | ~10 GB | 112 GB SSD / 1.5 TB HDD | **READY** |
| macksie-server | Scarlett node host | ❌ | ❌ | ~5.2 GB | 71 GB / 1.8 TB / 433 GB | **BLOCKED** |
| laptop | Trinity node host | ✅ | ❌ | ~2.2 GB | 44 GB eMMC | **BLOCKED** |

**Bottom line:** Only megadesk is ready to host VMs today. The home server lacks KVM and libvirt entirely. The laptop lacks libvirt and has insufficient RAM for VM hosting.

**Safe path:** Build all three founder VMs on megadesk first (Phase 2–4 proof of concept), then migrate Scarlett's node to the home server and Trinity's node to the laptop once those hosts are prepared.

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

### Blockers

1. **No KVM support** — `/dev/kvm` does not exist. The AMD A4-5000 has SVM capability but KVM modules are not loaded. This may be a BIOS setting (AMD-V disabled) or missing `kvm-amd` module.
2. **No libvirt** — Not installed. Would need `apt install libvirt-daemon-system qemu-kvm`.
3. **Low RAM** — 6.7 GB total with only ~5.2 GB available. Hosting a 2 GB VM would leave 3.2 GB for the host, which is tight given Docker is already running.

### Resolution Path

To make this host VM-ready:
1. Check BIOS for AMD-V/SVM enablement
2. `sudo modprobe kvm-amd` and verify `/dev/kvm` appears
3. `sudo apt install libvirt-daemon-system qemu-kvm virtinst`
4. Consider whether 6.7 GB RAM is sufficient for both Docker services and a VM

**Alternative:** Run Scarlett's node as a Docker container instead of a VM. This is lighter weight and may be more appropriate for this hardware.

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

### Blockers

1. **Low RAM** — 3.6 GB total. A 2 GB VM leaves only 1.6 GB for the host. The Xfce desktop + Macksie Core already uses 1.4 GB. This is insufficient for VM hosting.
2. **No libvirt** — Not installed.
3. **No Tailscale** — Not installed (needed for private networking).
4. **Intermittent connectivity** — Laptop sleeps and travels.

### Resolution Path

The laptop is better suited as a **direct Macksie node** (which it already is — macksie-core is running) rather than a VM host. Trinity's node may run as:
- The existing bare-metal Macksie Core installation on the laptop, OR
- A lightweight VM/container if RAM is upgraded

For the founder network proof of concept, Trinity's VM should be hosted on megadesk and migrated to the laptop later.

---

## Recommendations

### Phase 1 (Proof of Concept — all on megadesk)

Build all three founder VMs on megadesk:

| VM | vCPU | RAM | Disk | Storage Location |
|----|------|-----|------|------------------|
| macksie-maxwell | 2 | 2 GB | 30 GB qcow2 | `/home/maxwell/vms/images/` |
| macksie-scarlett | 2 | 2 GB | 30 GB qcow2 | `/home/maxwell/vms/images/` |
| macksie-trinity | 2 | 2 GB | 30 GB qcow2 | `/home/maxwell/vms/images/` |

Total: 6 GB RAM, 90 GB disk — within megadesk's capacity.

### Phase 2 (Migration — when hosts are ready)

1. **Scarlett → macksie-server:** After KVM/libvirt installation on the home server (or Docker container alternative)
2. **Trinity → laptop:** After RAM upgrade or as direct bare-metal Macksie node

### WireGuard Installation Required

All three hosts need WireGuard:
- megadesk: `sudo dnf install wireguard-tools`
- macksie-server: `sudo apt install wireguard-tools`
- laptop: `sudo dnf install wireguard-tools`

### Rollback

- Tag `backup-before-repository-cleanup` marks the pre-cleanup state
- No VMs are created or destroyed during documentation phase
- Existing test VMs (`macksie-scarlett-test`, `macksie-dick-test`) are preserved until founder VMs are proven
