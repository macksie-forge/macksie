# Macksie OS — kickstart for a minimal hardened Fedora base.
#
# Builds a slim Fedora image where Macksie IS the operating system:
#   * minimal base (no desktop environment bloat)
#   * macksie-core installed as the always-on hardened system service
#   * first-boot provisioning wizard (identity create or import + key backup)
#   * light sway session that boots straight into the local dashboard (127.0.0.1:7331)
#   * signed OTA updates with rollback, recovery screen, honest sanctuary status
#
# Two ways to build:
#   1. os/build.sh (recommended) — feeds this kickstart to virt-install and
#      serves the Macksie payload tarball over HTTP during installation.
#   2. Installer ISO — the same kickstart is embedded in the ISO together
#      with the payload tarball (see os/build.sh --iso and os/updates/README.md);
#      the %post below falls back to /run/install/source/macksie-os-payload.tar.gz.
#
# The Macksie payload tarball (os/payload built by os/build.sh) is an overlay
# rootfs: it extracts to / and carries /etc, /usr/local/sbin, the hardened
# macksie-core.service, the session config, and the macksie-core release binary.
#
# Build-time variables injected by os/build.sh via kernel cmdline:
#   macksie.payload.url=...     URL of the payload tarball (HTTP path)
#   macksie.acceptance=1        enable sshd + inject acceptance key (lab only)
#   macksie.ssh.pubkey=...      acceptance SSH public key
#   macksie.version=...         OS image version string
#
# Hardened choices (all documented in os/README.md):
#   - root account locked, no default passwords
#   - SELinux permissive pending a proper Macksie policy module (see README)
#   - nftables default-deny inbound, only 7332 + mesh UDP + loopback + sshd(22)
#   - kernel hardening via sysctl (os/etc/sysctl.d/99-macksie-hardening.conf)
#   - systemd service hardening on macksie-core (os/etc/systemd/system/macksie-core.service)

#lang en_US.UTF-8
keyboard --vckeymap=us --xlayouts='us'
timezone --utc --nontp UTC

# The installation repository: anaconda reads the version from the netinst
# media; an explicit url makes the build reproducible across machines.
url --url="https://dl.fedoraproject.org/pub/fedora/linux/releases/44/Everything/x86_64/os/"

# SELinux policy is a real hardening layer, but the default policy has no
# domain for a user-spawned network service. Until Macksie ships its own
# policy module (docs/SECURITY.md, P3), run permissive so the lab image is
# usable while denials are still logged. Systemd hardening, filesystem 0700/
# 0600 perms, and nftables do the enforcement in v1.
selinux --permissive

# nftables owns the firewall; anaconda's firewalld is disabled.
firewall --disabled

services --enabled=NetworkManager,chronyd,nftables

# Plain partition layout: /boot 1G ext4, swap 2G, / rest xfs. No LVM in v1 —
# keeps the image slim and the update/rollback slot math simple.
zerombr
clearpart --all --initlabel
part /boot --fstype="ext4" --size=1024
part swap --size=2048
part / --fstype="xfs" --grow --size=8192

bootloader --location=mbr --timeout=5 --append="quiet loglevel=3 panic=30 oops=panic"

# Root account: no password, no login. The only interactive account is the
# kiosk user `macksie` (autologin into sway on tty1; sudo limited to the
# explicit recovery/update commands in /etc/sudoers.d/macksie-recovery).
rootpw --lock

# kdump pulls in extra memory + tooling we don't need on an appliance.
%addon com_redhat_kdump --disable
%end

# The kiosk user. No password (autologin + restricted sudo only).
# `seat`/`video`/`input` let sway drive the DRM/input stack under logind.
user --name=macksie --groups=wheel,seat,video,input --uid=1000 --gecos="Macksie" --homedir=/home/macksie --shell=/bin/bash

%packages --ignoremissing
@core
curl
jq
openssl
nftables
chrony
sudo
openssh-server
util-linux
tar
gzip
NetworkManager-wifi
wpa_supplicant
# Launcher session (minimal wayland kiosk). Browser is configurable; firefox
# is the default because it is fully offline-capable against localhost.
sway
firefox
mesa-dri-drivers
dejavu-sans-fonts
dbus-x11
%end

%post --log=/root/kickstart-post.log

set -e

# ---- Locate and extract the Macksie payload overlay -------------------------
PAYLOAD_URL=$(sed -n 's/.*macksie\.payload\.url=\([^ ]*\).*/\1/p' /proc/cmdline)
PAYLOAD_ISO=/run/install/source/macksie-os-payload.tar.gz
PAYLOAD_ACCEPTANCE=$(sed -n 's/.*macksie\.acceptance=\([0-9]*\).*/\1/p' /proc/cmdline)
PAYLOAD_SSHKEY=$(sed -n 's/.*macksie\.ssh\.pubkey=\([^ ]*\).*/\1/p' /proc/cmdline)
PAYLOAD_VERSION=$(sed -n 's/.*macksie\.version=\([^ ]*\).*/\1/p' /proc/cmdline)

if [ -n "$PAYLOAD_URL" ]; then
    echo "[macksie] fetching payload from $PAYLOAD_URL"
    curl -fsSL "$PAYLOAD_URL" -o /tmp/macksie-payload.tar.gz
elif [ -f "$PAYLOAD_ISO" ]; then
    echo "[macksie] payload found on install media"
    cp "$PAYLOAD_ISO" /tmp/macksie-payload.tar.gz
else
    echo "[macksie] ERROR: no payload source (macksie.payload.url= or media tarball)"
    exit 1
fi

# Overlay extract: os/build.sh produces a tarball whose paths are absolute
# (/etc/..., /usr/local/..., /var/lib/...). Strip the leading slash.
mkdir -p /tmp/macksie-overlay
tar xzf /tmp/macksie-payload.tar.gz -C /tmp/macksie-overlay
(cd /tmp/macksie-overlay && tar cpf - .) | tar xpf - -C /

# ---- Release key / version --------------------------------------------------
[ -n "$PAYLOAD_VERSION" ] && echo "$PAYLOAD_VERSION" > /etc/macksie/version
echo "[macksie] OS version: $(cat /etc/macksie/version 2>/dev/null || echo unknown)"

# ---- User provisioning ------------------------------------------------------
# Macksie state lives in /home/macksie/.config/macksie and /var/lib/macksie.
install -d -o macksie -g macksie -m 0700 /home/macksie/.config
install -d -o macksie -g macksie -m 0700 /home/macksie/.config/macksie
install -d -o macksie -g macksie -m 0700 /var/lib/macksie
install -d -o macksie -g macksie -m 0700 /var/lib/macksie/backups
install -d -o macksie -g macksie -m 0700 /var/lib/macksie/updates
install -d -o macksie -g macksie -m 0700 /var/lib/macksie/slots
# Default core config is only a template; the real one is created at first boot.
if [ -f /usr/share/macksie/core.json ]; then
    cp /usr/share/macksie/core.json /home/macksie/.config/macksie/core.json
    chown macksie:macksie /home/macksie/.config/macksie/core.json
    chmod 600 /home/macksie/.config/macksie/core.json
fi

# ---- Services ----------------------------------------------------------------
systemctl enable macksie-core.service
systemctl enable macksie-credentials.service
systemctl enable macksie-firstboot.service
systemctl enable macksie-update.timer

# ---- Permission hygiene on overlay files ---------------------------------------
chown root:root /etc/sudoers.d/macksie-recovery 2>/dev/null || true
chmod 0440 /etc/sudoers.d/macksie-recovery 2>/dev/null || true
chmod 0644 /etc/nftables.conf /etc/sysctl.d/99-macksie-hardening.conf 2>/dev/null || true
chmod 0644 /etc/systemd/system/macksie-*.service /etc/systemd/system/macksie-*.target 2>/dev/null || true
chmod 0755 /etc/grub.d/10_macksie-recovery 2>/dev/null || true

# ---- Boot menu with the explicit recovery escape --------------------------------
# Regenerate grub so the "Macksie OS — System Recovery" entry from
# /etc/grub.d/10_macksie-recovery lands in the menu.
if [ -x /sbin/grub2-mkconfig ] || [ -x /usr/sbin/grub2-mkconfig ]; then
    grub2-mkconfig -o /boot/grub2/grub.cfg >/dev/null 2>&1 || true
fi

# ---- Session / autologin -----------------------------------------------------
# Autologin the kiosk user on tty1; the bash profile execs the sway session.
mkdir -p /etc/systemd/system/getty@tty1.service.d
cat > /etc/systemd/system/getty@tty1.service.d/macksie-autologin.conf <<'EOF'
[Service]
ExecStart=
ExecStart=-/usr/sbin/agetty --autologin macksie --noclear tty1 38400
EOF
cat > /home/macksie/.bash_profile <<'EOF'
[ -z "$WAYLAND_DISPLAY" ] && [ "$(tty)" = /dev/tty1 ] && exec /usr/local/sbin/macksie-session
EOF
chown macksie:macksie /home/macksie/.bash_profile

# ---- Acceptance / lab harness ------------------------------------------------
# sshd is OFF in the production image. When os/build.sh --acceptance or the
# VM acceptance suite needs a management channel, a build-time SSH key is
# injected (never a hardcoded secret) and sshd is enabled for the lab only.
if [ "$PAYLOAD_ACCEPTANCE" = "1" ] && [ -n "$PAYLOAD_SSHKEY" ]; then
    echo "[macksie] acceptance mode: enabling sshd with injected key"
    install -d -m 0700 /root/.ssh
    echo "$PAYLOAD_SSHKEY" > /root/.ssh/authorized_keys
    chmod 600 /root/.ssh/authorized_keys
    systemctl enable sshd
    # sshd may only run while acceptance is enabled; drop a marker.
    touch /var/lib/macksie/acceptance-enabled
fi

# ---- First-boot marker management -------------------------------------------
# The provisioning wizard is a oneshot guarded by this marker; on the very
# first boot it creates/imports identity, backs up keys and announces.
touch /var/lib/macksie/firstboot-pending
chown macksie:macksie /var/lib/macksie/firstboot-pending 2>/dev/null || true

echo "[macksie] %post complete"
%end

%post --nochroot --log=/root/kickstart-post-outer.log
# Nothing outer-stage needed in v1; the network payload is fetched in-chroot
# so the image is self-contained once built.
echo "[macksie] outer %post complete"
%end

reboot
