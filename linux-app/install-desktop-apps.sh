#!/bin/bash
# Adds each Macksie space app (docs/APPS-PLAN.md) to the desktop menu:
# Ivy, Talk, Plaza, Harp, Herald, Library, Vault, Melee, Mail. Each runs
# the same program as its own app: `macksie --app <name>`.
# Usage: install-desktop-apps.sh [path-to-macksie-binary]
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
bin="${1:-$HOME/.local/bin/macksie}"
apps_dir="$HOME/.local/share/applications"
icons_dir="$HOME/.local/share/icons/hicolor/scalable/apps"
mkdir -p "$apps_dir" "$icons_dir"
while IFS='|' read -r name title generic comment categories; do
  [ -n "$name" ] || continue
  install -m 644 "$here/icons/apps/macksie-$name.svg" "$icons_dir/macksie-$name.svg"
  cat > "$apps_dir/macksie-$name.desktop" <<DESK
[Desktop Entry]
Type=Application
Name=$title
GenericName=$generic
Comment=$comment
Exec=$bin --app $name
Icon=macksie-$name
StartupWMClass=macksie-$name
Categories=$categories
Terminal=false
DESK
done <<'LIST'
ivy|Ivy|Short videos|Watch and make short videos. Part of Macksie.|AudioVideo;Video;Network;
talk|Talk|Messages and calls|Messages, voice notes and calls with your Kin. Part of Macksie.|Network;Chat;InstantMessaging;
plaza|Plaza|Social feed|Post, share and talk. You choose who sees each post. Part of Macksie.|Network;
harp|Harp|Music and podcasts|Your music, every podcast, and the shows you make. Part of Macksie.|AudioVideo;Audio;Player;
herald|Herald|News|The news from every source you choose, and the Soapbox. Part of Macksie.|Network;News;
library|Library|Books|Free books to read and keep. Part of Macksie.|Office;Viewer;
vault|Vault|Photos and files|Your photos and files, kept at home. Part of Macksie.|Graphics;Photography;
melee|Melee|Games|Every game you own, the Arcade, and online games. Part of Macksie.|Game;
mail|Mail|Email|Your macksie.com email. Part of Macksie.|Network;Email;
LIST
update-desktop-database "$apps_dir" 2>/dev/null || true
gtk-update-icon-cache -q "$HOME/.local/share/icons/hicolor" 2>/dev/null || true
echo "Macksie apps added to the menu."
