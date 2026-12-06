# macksie-iptv — native Linux IPTV core (Phase 1 foundation)

Standalone crate. The website engine (`~/macksie-engine-024`) and the Tauri
shell (`~/macksie/linux-app`) are untouched.

## What works now (verified this session)

- M3U/M3U8 parsing ported from `tv.rs` (`parse_m3u`, `attr`, `extinf_name`,
  `is_playlist`): `cargo test` 12/12, clippy 0 warnings, `cargo fmt --check` clean.
- Xtream client ported (`server_base`, `portal_from_fields`, `api_url`,
  `stream_url`, `category_map`, `catalog_rows`, `parse_episodes`,
  `parse_short_epg`) plus live `fetch_catalog` / `fetch_episodes` against the
  user's own panel.
- XMLTV ported (`xmltv_time`, now/next join, full `parse_programs`) plus
  `fetch_xmltv` and per-playlist `import_provider_guide` (xmltv.php / epg_url).
- SQLite cache at `~/.local/share/macksie-iptv/iptv.db` (IPTVnator-proven
  tables, Xtream+M3U subset; Stalker deferred), with EPG window queries,
  favorites/recents/positions/episodes, and playlist management helpers.
- Secrets only in the Secret Service via `secret-tool` (round-trip verified).
  Nothing secret lands in SQLite.
- CLI: `status | import-m3u <name> <file|url> [--epg <file|url>] |
  xtream-login <name> <server> <user> <pass> | refresh <id> |
  fetch-guide <id>` — all real, verified against a live provider account
  (9,787 live + 59,179 movies + 13,406 series; 42,184 guide programmes).

## Divergence from the engine (deliberate)

The server's `acceptable()` blocks private/LAN hosts (SSRF guard). A desktop
acts on the user's own provider address, so `parse_m3u_desktop` /
`server_base` accept http(s) incl. LAN/loopback, still rejecting non-http(s)
and embedded credentials.

## Native UI: built

Headers installed (`sudo dnf install gtk4-devel libadwaita-devel mpv-devel
libsecret-devel`), and `../linux-iptv-ui` is built on this core: three-column
GTK4 UI, libmpv embed, real provider catalog tested (82k entries). The EPG
timeline grid is still ahead.
