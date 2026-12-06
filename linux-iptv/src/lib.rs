//! Macksie native Linux IPTV core — Phase 1 foundation.
//!
//! Pure-Rust ports of the website engine (`macksie-engine-024/src/tv.rs`):
//! M3U parsing, Xtream portal helpers, XMLTV EPG helpers.
//! Deliberate divergence: the server's `acceptable()` blocks private/LAN
//! addresses (SSRF guard). A desktop acts on the user's own provider address,
//! so [`m3u::desktop_absolute`] / [`xtream::server_base`] accept http(s)
//! including private hosts and localhost, still rejecting non-http(s) and
//! credentials embedded in the URL.

pub mod epg;
pub mod m3u;
pub mod secret;
pub mod store;
pub mod xtream;

pub use epg::{epg_now_next, parse_programs, xmltv_time, Program};
pub use m3u::{is_playlist, parse_m3u, ChannelDraft};
pub use xtream::{
    api_url, catalog_rows, container_ext, fetch_catalog, fetch_episodes, parse_episodes,
    parse_short_epg, portal_from_fields, provider_ok, server_base, stream_url, Creds,
    XtreamCatalog,
};

/// `~/.local/share/macksie-iptv`, honoring `XDG_DATA_HOME`.
pub fn data_dir() -> std::path::PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::env::var_os("HOME")
                .map(|h| std::path::PathBuf::from(h).join(".local/share"))
                .unwrap_or_else(|| std::path::PathBuf::from("/tmp"))
        })
        .join("macksie-iptv")
}

pub fn open_db() -> Result<rusqlite::Connection, String> {
    store::open(&data_dir().join("iptv.db")).map_err(|e| format!("open db: {e}"))
}

/// Parse + store an M3U body (already fetched or read from disk).
/// `kind` is `m3u-url`, `m3u-file` or `m3u-text`. Returns `(playlist_id, channels)`.
pub fn import_m3u_text(
    name: &str,
    kind: &str,
    source_url: &str,
    body: &str,
    base: &str,
    epg_xml: Option<&str>,
) -> Result<(i64, usize), String> {
    let channels = if kind == "m3u-file" || kind == "m3u-text" {
        m3u::parse_m3u_desktop(body, base)
    } else {
        parse_m3u(body, base)
    };
    if channels.is_empty() {
        return Err("no channels parsed (empty or blocked addresses)".into());
    }
    let conn = open_db()?;
    let id = store::insert_playlist(
        &conn,
        &store::NewPlaylist {
            name: name.to_owned(),
            kind: kind.to_owned(),
            url: source_url.to_owned(),
            epg_url: String::new(),
            username: String::new(),
        },
    )
    .map_err(|e| format!("insert playlist: {e}"))?;
    let count = store::insert_channels(&conn, id, &channels)
        .map_err(|e| format!("insert channels: {e}"))?;
    if let Some(xml) = epg_xml {
        let programs = parse_programs(xml);
        if !programs.is_empty() {
            store::upsert_epg(&conn, id, &programs).map_err(|e| format!("epg: {e}"))?;
        }
    }
    crate::secret::store_secret(id, name, "").map_err(|e| format!("secret service: {e}"))?;
    Ok((id, count))
}

/// Re-fetch an `m3u-url` playlist and replace its channels (favorites kept).
pub async fn refresh_m3u_url_playlist(id: i64) -> Result<usize, String> {
    let conn = open_db()?;
    let playlists = store::list_playlists(&conn).map_err(|e| format!("db: {e}"))?;
    let playlist = playlists
        .into_iter()
        .find(|p| p.id == id)
        .ok_or("playlist not found")?;
    if playlist.kind != "m3u-url" {
        return Err("only M3U URL playlists refresh this way".into());
    }
    let response = reqwest::get(&playlist.url)
        .await
        .map_err(|e| format!("fetch {}: {e}", playlist.url))?;
    let base = response.url().to_string();
    let bytes = response.bytes().await.map_err(|e| format!("read: {e}"))?;
    if !is_playlist("", &bytes) {
        return Err("URL did not return an M3U playlist".into());
    }
    let body = String::from_utf8_lossy(&bytes);
    let channels = parse_m3u(&body, &base);
    if channels.is_empty() {
        return Err("no channels parsed on refresh".into());
    }
    let count = store::replace_channels(&conn, id, &channels).map_err(|e| format!("db: {e}"))?;
    store::touch_refreshed(&conn, id).map_err(|e| format!("db: {e}"))?;
    Ok(count)
}

/// Re-fetch an Xtream playlist's full catalog and replace its channels.
pub async fn refresh_xtream_playlist(id: i64) -> Result<usize, String> {
    let conn = open_db()?;
    let playlists = store::list_playlists(&conn).map_err(|e| format!("db: {e}"))?;
    let playlist = playlists
        .into_iter()
        .find(|p| p.id == id)
        .ok_or("playlist not found")?;
    if playlist.kind != "xtream" {
        return Err("not an Xtream playlist".into());
    }
    let password = crate::secret::lookup_secret(id)
        .map_err(|e| format!("secret service: {e}"))?
        .unwrap_or_default();
    if password.is_empty() {
        return Err("missing provider password in Secret Service".into());
    }
    let catalog = fetch_catalog(&playlist.url, &playlist.username, &password).await?;
    let mut rows = Vec::new();
    rows.extend(catalog.live);
    rows.extend(catalog.movies);
    rows.extend(catalog.series);
    let count = store::replace_channels(&conn, id, &rows).map_err(|e| format!("db: {e}"))?;
    store::touch_refreshed(&conn, id).map_err(|e| format!("db: {e}"))?;
    Ok(count)
}

/// Fetch a playlist's full XMLTV guide and store it.
/// Xtream playlists pull `xmltv.php` from the user's own panel; M3U playlists
/// use their stored `epg_url`. Returns (programmes stored, (mapped, mappable)).
pub async fn import_provider_guide(id: i64) -> Result<(usize, (i64, i64)), String> {
    let conn = open_db()?;
    let playlists = store::list_playlists(&conn).map_err(|e| format!("db: {e}"))?;
    let playlist = playlists
        .into_iter()
        .find(|p| p.id == id)
        .ok_or("playlist not found")?;
    let url = if playlist.kind == "xtream" {
        let password = crate::secret::lookup_secret(id)
            .map_err(|e| format!("secret service: {e}"))?
            .unwrap_or_default();
        if password.is_empty() {
            return Err("missing provider password in Secret Service".into());
        }
        xtream::xmltv_url(&playlist.url, &playlist.username, &password)
            .map_err(|e| e.to_string())?
    } else if !playlist.epg_url.trim().is_empty() {
        playlist.epg_url.clone()
    } else {
        return Err("no guide source: set an XMLTV URL for this playlist".into());
    };
    let xml = xtream::fetch_xmltv(&url).await?;
    let programs = parse_programs(&xml);
    if programs.is_empty() {
        return Err("guide had no programmes".into());
    }
    let stored = store::upsert_epg(&conn, id, &programs).map_err(|e| format!("db: {e}"))?;
    let coverage = store::epg_coverage(&conn, id).map_err(|e| format!("db: {e}"))?;
    Ok((stored, coverage))
}

/// Store an XMLTV document fetched elsewhere (file, `--epg` URL).
pub fn import_xmltv_text(id: i64, xml: &str) -> Result<(usize, (i64, i64)), String> {
    let programs = parse_programs(xml);
    if programs.is_empty() {
        return Err("guide had no programmes".into());
    }
    let conn = open_db()?;
    let stored = store::upsert_epg(&conn, id, &programs).map_err(|e| format!("db: {e}"))?;
    let coverage = store::epg_coverage(&conn, id).map_err(|e| format!("db: {e}"))?;
    Ok((stored, coverage))
}

/// Store a fetched Xtream catalog. Password goes to the Secret Service only.
pub fn import_xtream_catalog(
    name: &str,
    base: &str,
    username: &str,
    password: &str,
    catalog: &XtreamCatalog,
) -> Result<(i64, usize), String> {
    let conn = open_db()?;
    let id = store::insert_playlist(
        &conn,
        &store::NewPlaylist {
            name: name.to_owned(),
            kind: "xtream".into(),
            url: base.to_owned(),
            epg_url: String::new(),
            username: username.to_owned(),
        },
    )
    .map_err(|e| format!("insert playlist: {e}"))?;
    let mut count = 0;
    for rows in [&catalog.live, &catalog.movies, &catalog.series] {
        if rows.is_empty() {
            continue;
        }
        count += store::insert_channels(&conn, id, rows).map_err(|e| format!("db: {e}"))?;
    }
    crate::secret::store_secret(id, name, password).map_err(|e| format!("secret service: {e}"))?;
    Ok((id, count))
}
