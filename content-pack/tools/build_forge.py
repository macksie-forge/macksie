#!/usr/bin/env python3
"""Build the Forge manifest: real open-source projects, read from GitHub's
own repository records (name, description, upstream URL, license SPDX id).
Nothing is invented and no code is copied. A project whose record does not
carry a clear SPDX license is left out and logged. No stars, no ranks.
  python3 -I build_forge.py <pack-dir>
"""
import datetime, json, os, sys, time, urllib.request, urllib.error
TODAY = datetime.date.today().isoformat()
REPOS = """torvalds/linux git/git godotengine/godot neovim/neovim BurntSushi/ripgrep curl/curl FFmpeg/FFmpeg videolan/vlc
obsproject/obs-studio mastodon/mastodon nextcloud/server home-assistant/core jellyfin/jellyfin rust-lang/rust nodejs/node
golang/go audacity/audacity KDE/krita inkscape/inkscape libreoffice/core mpv-player/mpv syncthing/syncthing
keepassxreboot/keepassxc signalapp/Signal-Android element-hq/element-web matrix-org/synapse vuejs/core facebook/react
sveltejs/svelte django/django pallets/flask rails/rails tokio-rs/tokio tauri-apps/tauri openstreetmap/openstreetmap-website
organicmaps/organicmaps ArchiveBox/ArchiveBox kovidgoyal/calibre zulip/zulip sqlite/sqlite postgres/postgres
python/cpython mozilla/gecko-dev LibreTranslate/LibreTranslate kiwix/kiwix-desktop mumble-voip/mumble
immich-app/immich paperless-ngx/paperless-ngx""".split()
OK_SPDX = {"MIT","Apache-2.0","GPL-2.0","GPL-3.0","AGPL-3.0","LGPL-2.1","LGPL-3.0","MPL-2.0","BSD-2-Clause","BSD-3-Clause","Unlicense","ISC","CC0-1.0","0BSD"}

def get(u):
    req = urllib.request.Request(u, headers={"User-Agent": "macksie-content-pack-builder", "Accept": "application/vnd.github+json"})
    with urllib.request.urlopen(req, timeout=40) as r: return json.load(r)

pack = sys.argv[1]
items, left = [], []
for full in REPOS:
    time.sleep(1)
    try: d = get(f"https://api.github.com/repos/{full}")
    except urllib.error.HTTPError as e:
        left.append({"repo": full, "why": f"GitHub answered {e.code}"}); continue
    lic = (d.get("license") or {})
    spdx = lic.get("spdx_id")
    if spdx not in OK_SPDX:
        left.append({"repo": full, "why": f"GitHub's license record reads {spdx!r}, not a clear SPDX id — left out rather than guessed"}); continue
    items.append({"id": d["full_name"].lower().replace("/", "--"), "name": d["name"], "full_name": d["full_name"],
        "description": d.get("description") or "", "license": lic.get("name"), "license_spdx": spdx,
        "license_basis": f"GitHub's repository record lists the license as {spdx}",
        "source_url": d["html_url"], "homepage": d.get("homepage") or None, "language": d.get("language"),
        "visibility": "public", "listing_only": True, "source_name": "GitHub", "checked": TODAY, "file": None})
os.makedirs(os.path.join(pack, "forge"), exist_ok=True)
with open(os.path.join(pack, "forge", "manifest.json"), "w") as f:
    json.dump({"room": "forge", "built": TODAY, "note": "Listings of real upstream projects: a pointer and a license, no code copied, never a claim that Macksie hosts or wrote them.", "items": items, "left_out": left}, f, indent=1, ensure_ascii=False); f.write("\n")
print(len(items), "listed,", len(left), "left out")
