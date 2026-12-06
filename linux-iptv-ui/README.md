# macksie-iptv-ui — native Linux IPTV interface

GTK4/libadwaita three-column UI with in-app libmpv playback, over the
[macksie-iptv](../linux-iptv) core. Tested against a real Xtream provider:
9,787 live + 59,179 movies + 13,406 series; real HLS playback verified
through the render path (H.264/AAC, 150 decoded frames into the GTK surface).

## Run

```sh
cd ~/macksie/linux-iptv-ui
cargo run --release
```

Video renders into GTK's own GL surface through mpv's render API
(`vo=libmpv`, no X11 window id, no separate player window) on both Wayland
and X11. MPV needs a numeric C locale; the app sets `LC_NUMERIC=C` itself.

## What is real

- Left: logo, search (filters with 200 ms debounce), TV / Movies / TV Shows /
  Favorites / History / Settings.
- Middle: playlist selector, per-category expanders with real channel counts;
  categories load only when opened, lists cap at 500 rows with an honest
  "showing first N of M" note, and every row shows its current/next programme
  TiviMate-style, so the 82k-entry catalog never freezes the UI.
- Main: in-app preview (double-click a channel or press Enter to play),
  now/next + description (XMLTV, with Xtream short-EPG gap fill), transport
  (play/pause — starts the selected channel, toggles while it plays, stop,
  prev, Ch±, fullscreen, volume, mute, aspect/audio/sub cycling, ● record),
  stream diagnostics, status line with loading spinner, error reporting, and
  3-attempt reconnect on live streams (retried from the main loop). Double-click,
  the fullscreen button, or Esc enters and leaves a focus mode where the sidebar
  hides and the interface follows.
- Guide section: interactive EPG timeline (channels vertical, 6-hour window
  horizontal, programmes at true start/end positions, red now-line, horizontal
  and vertical scroll, −3h/Now/+3h navigation). Click a programme for details;
  clicking one that is airing plays its channel immediately. "Fetch guide"
  downloads the full XMLTV guide (xmltv.php for Xtream, stored XMLTV URL for
  M3U). The timeline follows the channels loaded on the left.
- Channel logos in rows and the guide, fetched asynchronously and cached on
  disk (`~/.cache/macksie-iptv/logos`), capped so 80k-entry lists stay fast.
- Recording: ● captures the playing stream with ffmpeg (`-c copy` remux to
  `~/Videos/Macksie IPTV`), ■ stops and saves; the Recordings section lists,
  plays, and deletes captures. Independent of playback; needs system ffmpeg.
- Movies play with resume-from-position; series load real episode lists and
  play episodes. Favorites (☆) and watch history persist.
- Add playlists (M3U URL incl. optional XMLTV URL, M3U file, Xtream login with
  real catalog import), rename, remove (clears the Secret Service item too),
  reorder, manual refresh, and per-playlist auto-refresh intervals honored at
  startup.
- Passwords live only in the Secret Service (`secret-tool` CLI backend, no
  extra headers needed). SQLite holds catalog + EPG + positions only.

## Install a launcher (optional)

```sh
cargo build --release
sudo install -m755 target/release/macksie-iptv-ui /usr/local/bin/
install -Dm644 data/com.macksie.iptv.desktop ~/.local/share/applications/com.macksie.iptv.desktop
install -Dm644 data/com.macksie.iptv.svg ~/.local/share/icons/hicolor/scalable/apps/com.macksie.iptv.svg
update-desktop-database ~/.local/share/applications
```

## Not yet

Stalker portals. Everything else in the brief is built.
