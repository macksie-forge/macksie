#!/usr/bin/env bash
# =============================================================================
# MacksieOS — first-boot setup (installed systems only).
#
# Runs once, as root, via macksieos-firstboot.service, before LightDM.
# Idempotent and fail-soft section by section: a failure is logged, never
# fatal. Finishes by stamping /var/lib/macksieos/firstboot-done.
#
# It must NEVER do its work in the live session: the live filesystem is
# what Calamares copies to disk, so a stamp (or any state) created live
# would be inherited by every install. Section 0 guards that.
# =============================================================================
set -uo pipefail

USER_NAME="maxwell"
USER_HOME="/home/maxwell"
HATCH_PUBKEY="ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIEu1TJDhDdfva3VuppNaqZtOrLuWR04Rv2tPFzu73BV/ hatch"
LAN_CIDR="192.168.1.0/24"
TAILNET_CIDR="100.64.0.0/10"
STAMP="/var/lib/macksieos/firstboot-done"

log() { printf '\n==> %s\n' "$*"; }
warn() { printf '\n!! %s\n' "$*" >&2; }

# -----------------------------------------------------------------------------
log "0. Guards"
# Live-session guard: archiso leaves /run/archiso behind and 'archiso' on
# the kernel command line. If either is present, do nothing at all.
if [ -d /run/archiso ] || grep -qw archiso /proc/cmdline 2>/dev/null; then
  echo "Live session detected — first-boot setup does not run here."
  exit 0
fi
if [ -f "$STAMP" ]; then
  echo "First-boot setup already done ($STAMP)."
  exit 0
fi
if [ "$(id -u)" -ne 0 ]; then
  echo "Run as root (the systemd service does)." >&2
  exit 1
fi
if ! id "$USER_NAME" >/dev/null 2>&1; then
  warn "User '$USER_NAME' does not exist — skipping first-boot setup."
  exit 0
fi

# -----------------------------------------------------------------------------
log "1. Home directory ownership"
# The image overlay ships home files root-owned; hand them to the user.
chown -R "${USER_NAME}:${USER_NAME}" "$USER_HOME" || warn "chown of $USER_HOME failed"
install -d -o "$USER_NAME" -g "$USER_NAME" "${USER_HOME}/.local/bin"

# -----------------------------------------------------------------------------
log "2. Groups"
groupadd -f autologin
usermod -aG wheel "$USER_NAME"     || true
usermod -aG autologin "$USER_NAME" || true
usermod -aG lp "$USER_NAME"        || true   # Blueman pairing (Arch practice)

# -----------------------------------------------------------------------------
log "3. SSH key (maintainer access)"
install -d -m 700 -o "$USER_NAME" -g "$USER_NAME" "${USER_HOME}/.ssh"
touch "${USER_HOME}/.ssh/authorized_keys"
if ! grep -qxF "$HATCH_PUBKEY" "${USER_HOME}/.ssh/authorized_keys"; then
  echo "$HATCH_PUBKEY" >> "${USER_HOME}/.ssh/authorized_keys"
fi
chmod 600 "${USER_HOME}/.ssh/authorized_keys"
chown "${USER_NAME}:${USER_NAME}" "${USER_HOME}/.ssh/authorized_keys"

# -----------------------------------------------------------------------------
log "4. Drive tweak (SSD vs mechanical)"
/usr/local/bin/macksieos-drive-tweak.sh || warn "drive tweak reported a problem"

# -----------------------------------------------------------------------------
log "5. Name resolution for .local (mDNS)"
if ! grep -q 'mdns' /etc/nsswitch.conf; then
  cp -a /etc/nsswitch.conf /etc/nsswitch.conf.bak-macksieos
  sed -i -E 's/^(hosts:.*files)/\1 mdns_minimal [NOTFOUND=return]/' /etc/nsswitch.conf
fi

# -----------------------------------------------------------------------------
log "6. Firewall (ufw): quiet by default, open only to LAN + tailnet"
if command -v ufw >/dev/null 2>&1; then
  ufw default deny incoming  >/dev/null 2>&1 || true
  ufw default allow outgoing >/dev/null 2>&1 || true
  for net in "$LAN_CIDR" "$TAILNET_CIDR"; do
    ufw allow from "$net" to any port 22 proto tcp comment 'SSH'                >/dev/null 2>&1 || true
    ufw allow from "$net" to any port 22000 comment 'Syncthing sync'            >/dev/null 2>&1 || true
    ufw allow from "$net" to any port 21027 proto udp comment 'Syncthing discovery' >/dev/null 2>&1 || true
    ufw allow from "$net" to any port 24800 proto tcp comment 'Deskflow'        >/dev/null 2>&1 || true
  done
  ufw --force enable >/dev/null 2>&1 || warn "ufw enable failed"
fi

# -----------------------------------------------------------------------------
log "7. Services and clocks"
systemctl enable systemd-timesyncd.service >/dev/null 2>&1 || true
timedatectl set-ntp true >/dev/null 2>&1 || true
rfkill unblock all >/dev/null 2>&1 || true
# Linger: user services (Syncthing, Macksie Core) run without a login.
loginctl enable-linger "$USER_NAME" >/dev/null 2>&1 || true

# -----------------------------------------------------------------------------
log "8. Flatpak shelves (store plumbing under the Macksie app)"
# Flathub is the shelf Macksie hands out flatpaks from. Without a
# remote configured, flatpak can install nothing at all.
if command -v flatpak >/dev/null 2>&1; then
  flatpak remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo >/dev/null 2>&1 || warn "flathub remote-add failed"
fi

# -----------------------------------------------------------------------------
log "9. Done"
install -d /var/lib/macksieos
touch "$STAMP"
systemctl disable macksieos-firstboot.service >/dev/null 2>&1 || true
echo "MacksieOS first-boot setup complete."
