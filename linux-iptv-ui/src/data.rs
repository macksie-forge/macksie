//! Background jobs: database reads/writes and network imports run on plain
//! OS threads and post results back over `std::sync::mpsc`, so the GTK
//! main loop never blocks on playlists, EPG, or provider logins.

use macksie_iptv::store::{ChannelRow, PlaylistRow};
use std::sync::mpsc;

#[derive(Debug)]
pub enum JobResult {
    Playlists(Vec<PlaylistRow>),
    Channels {
        playlist_id: i64,
        categories: Vec<(String, i64)>,
    },
    Rows {
        rows: Vec<ChannelRow>,
        category: Option<String>,
        /// Full match count before the render cap.
        total: usize,
        playlist_id: i64,
    },
    NowNext {
        content_id: i64,
        now: String,
        next: String,
        desc: String,
    },
    Episodes {
        content_id: i64,
        episodes: Vec<macksie_iptv::store::EpisodeRow>,
    },
    Imported {
        name: String,
        count: usize,
    },
    Refreshed {
        playlist_id: i64,
        count: usize,
    },
    ShortEpg {
        content_id: i64,
        now: String,
        next: String,
    },
    GuideSpans {
        from: i64,
        spans: Vec<macksie_iptv::store::EpgSpan>,
    },
    GuideFetched {
        playlist_id: i64,
        programs: usize,
        mapped: i64,
        total: i64,
    },
    RowEpg {
        spans: Vec<macksie_iptv::store::EpgSpan>,
    },
    LogoReady {
        url: String,
        ok: bool,
    },
    Failed(String),
}

pub fn load_playlists(tx: mpsc::Sender<JobResult>) {
    spawn(tx, move || {
        let conn = macksie_iptv::open_db()?;
        let playlists =
            macksie_iptv::store::list_playlists(&conn).map_err(|e| format!("db: {e}"))?;
        Ok(JobResult::Playlists(playlists))
    });
}

pub fn load_channel_index(tx: mpsc::Sender<JobResult>, playlist_id: i64) {
    spawn(tx, move || {
        let conn = macksie_iptv::open_db()?;
        let categories = macksie_iptv::store::list_categories(&conn, playlist_id)
            .map_err(|e| format!("db: {e}"))?;
        Ok(JobResult::Channels {
            playlist_id,
            categories,
        })
    });
}

pub fn load_rows(
    tx: mpsc::Sender<JobResult>,
    playlist_id: i64,
    category: Option<String>,
    kind: Option<String>,
    search: String,
    favorites_only: bool,
    recent_only: bool,
) {
    spawn(tx, move || {
        let conn = macksie_iptv::open_db()?;
        let mut rows = if favorites_only {
            macksie_iptv::store::list_favorites(&conn, playlist_id)
        } else if recent_only {
            macksie_iptv::store::list_recent(&conn, playlist_id, 50)
        } else {
            macksie_iptv::store::list_channels(&conn, playlist_id, category.as_deref(), &search)
        }
        .map_err(|e| format!("db: {e}"))?;
        if let Some(kind) = kind {
            rows.retain(|row| row.kind == kind);
        }
        // Render cap: building tens of thousands of widgets on the main
        // thread freezes the UI. Counts still show real totals; search
        // narrows further.
        let total = rows.len();
        rows.truncate(500);
        Ok(JobResult::Rows {
            rows,
            category,
            total,
            playlist_id,
        })
    });
}

pub fn load_now_next(tx: mpsc::Sender<JobResult>, content_id: i64) {
    spawn(tx, move || {
        let conn = macksie_iptv::open_db()?;
        let moment = unix_now();
        let (now, next) = macksie_iptv::store::now_next(&conn, content_id, moment)
            .map_err(|e| format!("db: {e}"))?;
        let desc: String = conn
            .query_row(
                "SELECT p.description FROM epg_programs p
                     JOIN epg_channel_mappings m ON m.epg_channel_id = p.channel_id
                     WHERE m.content_id = ? AND p.start <= ? AND ? < p.stop
                     ORDER BY p.start LIMIT 1",
                rusqlite::params![content_id, moment, moment],
                |row| row.get(0),
            )
            .unwrap_or_default();
        Ok(JobResult::NowNext {
            content_id,
            now,
            next,
            desc,
        })
    });
}

pub fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Fetch missing Xtream short-EPG for one live channel and persist it.
pub fn fetch_short_epg(
    tx: mpsc::Sender<JobResult>,
    content_id: i64,
    playlist_id: i64,
    stream_id: String,
) {
    spawn(tx, move || {
        let conn = macksie_iptv::open_db()?;
        let playlists =
            macksie_iptv::store::list_playlists(&conn).map_err(|e| format!("db: {e}"))?;
        let playlist = playlists
            .into_iter()
            .find(|p| p.id == playlist_id)
            .ok_or("playlist gone")?;
        if playlist.kind != "xtream" || stream_id.is_empty() {
            return Err("no provider EPG for this channel".into());
        }
        let password = macksie_iptv::secret::lookup_secret(playlist_id)
            .map_err(|e| format!("secret service: {e}"))?
            .unwrap_or_default();
        if password.is_empty() {
            return Err("missing provider password".into());
        }
        let url = macksie_iptv::api_url(
            &playlist.url,
            &playlist.username,
            &password,
            Some("get_short_epg"),
            &[("stream_id", stream_id.as_str()), ("limit", "4")],
        )
        .map_err(|e| e.to_string())?;
        let rt = tokio_rt();
        let body = rt.block_on(async {
            reqwest::get(&url)
                .await
                .map_err(|e| format!("epg request: {e}"))?
                .bytes()
                .await
                .map_err(|e| format!("epg read: {e}"))
        })?;
        let moment = unix_now();
        let (now, next) = macksie_iptv::parse_short_epg(&body, moment);
        Ok(JobResult::ShortEpg {
            content_id,
            now,
            next,
        })
    });
}

/// Load (and cache) the episode list for one series row.
pub fn load_episodes(
    tx: mpsc::Sender<JobResult>,
    content_id: i64,
    playlist_id: i64,
    series_stream_id: String,
) {
    spawn(tx, move || {
        let conn = macksie_iptv::open_db()?;
        let cached = macksie_iptv::store::list_episodes(&conn, content_id)
            .map_err(|e| format!("db: {e}"))?;
        if !cached.is_empty() {
            return Ok(JobResult::Episodes {
                content_id,
                episodes: cached,
            });
        }
        let playlists =
            macksie_iptv::store::list_playlists(&conn).map_err(|e| format!("db: {e}"))?;
        let playlist = playlists
            .into_iter()
            .find(|p| p.id == playlist_id)
            .ok_or("playlist gone")?;
        if playlist.kind != "xtream" {
            return Err("episode lists need an Xtream playlist".into());
        }
        let password = macksie_iptv::secret::lookup_secret(playlist_id)
            .map_err(|e| format!("secret service: {e}"))?
            .unwrap_or_default();
        let rt = tokio_rt();
        let episodes = rt.block_on(macksie_iptv::fetch_episodes(
            &playlist.url,
            &playlist.username,
            &password,
            &series_stream_id,
        ))?;
        macksie_iptv::store::insert_episodes(&conn, content_id, &episodes)
            .map_err(|e| format!("db: {e}"))?;
        let episodes = macksie_iptv::store::list_episodes(&conn, content_id)
            .map_err(|e| format!("db: {e}"))?;
        Ok(JobResult::Episodes {
            content_id,
            episodes,
        })
    });
}

fn spawn<F>(tx: mpsc::Sender<JobResult>, job: F)
where
    F: FnOnce() -> Result<JobResult, String> + Send + 'static,
{
    std::thread::spawn(move || {
        let _ = tx.send(job().unwrap_or_else(JobResult::Failed));
    });
}

/// One shared runtime for all background network I/O. A runtime per job
/// exhausts file descriptors when hundreds of logo downloads run at once.
fn shared_rt() -> &'static tokio::runtime::Runtime {
    static RT: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(4)
            .enable_all()
            .build()
            .expect("tokio runtime")
    })
}

fn shared_client() -> &'static reqwest::Client {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(20))
            .user_agent("macksie-iptv/0.1")
            .build()
            .expect("http client")
    })
}

/// At most this many logo downloads in flight at once.
fn logo_semaphore() -> &'static tokio::sync::Semaphore {
    static SEM: std::sync::OnceLock<tokio::sync::Semaphore> = std::sync::OnceLock::new();
    SEM.get_or_init(|| tokio::sync::Semaphore::new(8))
}

fn tokio_rt() -> tokio::runtime::Handle {
    shared_rt().handle().clone()
}

/// Import an M3U URL in the background (real fetch, real parse, real store).
/// An optional XMLTV URL is fetched and stored as the playlist's guide too.
pub fn import_m3u_url(
    tx: mpsc::Sender<JobResult>,
    name: String,
    url: String,
    epg_url: Option<String>,
) {
    spawn(tx, move || {
        let rt = tokio_rt();
        rt.block_on(async {
            let response = reqwest::get(&url)
                .await
                .map_err(|e| format!("fetch: {e}"))?;
            let base = response.url().to_string();
            let bytes = response.bytes().await.map_err(|e| format!("read: {e}"))?;
            if !macksie_iptv::is_playlist("", &bytes) {
                return Err("URL did not return an M3U playlist".to_string());
            }
            let body = String::from_utf8_lossy(&bytes);
            let (id, count) =
                macksie_iptv::import_m3u_text(&name, "m3u-url", &url, &body, &base, None)?;
            if let Some(epg) = epg_url.filter(|u| !u.trim().is_empty()) {
                let xml = macksie_iptv::xtream::fetch_xmltv(&epg).await?;
                let conn = macksie_iptv::open_db()?;
                macksie_iptv::store::set_epg_url(&conn, id, &epg)
                    .map_err(|e| format!("db: {e}"))?;
                macksie_iptv::import_xmltv_text(id, &xml)?;
            }
            Ok(JobResult::Imported { name, count })
        })
    });
}

/// Import a local M3U file in the background.
pub fn import_m3u_file(tx: mpsc::Sender<JobResult>, name: String, path: String) {
    spawn(tx, move || {
        let body = std::fs::read_to_string(&path).map_err(|e| format!("read file: {e}"))?;
        macksie_iptv::import_m3u_text(
            &name,
            "m3u-file",
            &path,
            &body,
            "http://localhost/placeholder.m3u",
            None,
        )
        .map(|(_, count)| JobResult::Imported { name, count })
    });
}

/// Full Xtream login + catalog import in the background.
pub fn import_xtream(
    tx: mpsc::Sender<JobResult>,
    name: String,
    server: String,
    username: String,
    password: String,
) {
    spawn(tx, move || {
        let portal = macksie_iptv::portal_from_fields(&server, &username, &password)
            .map_err(|e| format!("login details: {e}"))?;
        let rt = tokio_rt();
        let (catalog, base, user, pass) = rt.block_on(async {
            let catalog =
                macksie_iptv::fetch_catalog(&portal.bases[0], &portal.username, &portal.password)
                    .await?;
            Ok::<_, String>((
                catalog,
                portal.bases[0].clone(),
                portal.username.clone(),
                portal.password.clone(),
            ))
        })?;
        let count = catalog.live.len() + catalog.movies.len() + catalog.series.len();
        macksie_iptv::import_xtream_catalog(&name, &base, &user, &pass, &catalog)?;
        Ok(JobResult::Imported { name, count })
    });
}

/// Stored programmes for explicit channel ids (timeline follows loaded rows).
pub fn load_guide_spans(tx: mpsc::Sender<JobResult>, content_ids: Vec<i64>, from: i64, hours: i64) {
    spawn(tx, move || {
        let conn = macksie_iptv::open_db()?;
        let to = from + hours * 3600;
        let spans = macksie_iptv::store::epg_window(&conn, &content_ids, from, to)
            .map_err(|e| format!("db: {e}"))?;
        Ok(JobResult::GuideSpans { from, spans })
    });
}

/// Disk cache for channel logos (`~/.cache/macksie-iptv/logos/<sha256>`).
pub fn logo_cache_dir() -> std::path::PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::env::var_os("HOME")
                .map(|h| std::path::PathBuf::from(h).join(".cache"))
                .unwrap_or_else(|| std::path::PathBuf::from("/tmp"))
        })
        .join("macksie-iptv")
        .join("logos")
}

pub fn logo_path(url: &str) -> std::path::PathBuf {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(url.as_bytes());
    logo_cache_dir().join(format!("{:x}", hasher.finalize()))
}

const MAX_LOGO_BYTES: usize = 2 * 1024 * 1024;

/// Download one logo into the cache (no-op when already cached).
pub fn request_logo(tx: mpsc::Sender<JobResult>, url: String) {
    spawn(tx, move || {
        let path = logo_path(&url);
        if path.is_file() {
            return Ok(JobResult::LogoReady { url, ok: true });
        }
        let rt = tokio_rt();
        let ok = rt.block_on(async {
            let _permit = logo_semaphore().acquire().await.map_err(|_| ())?;
            let response = shared_client().get(&url).send().await.map_err(|_| ())?;
            if !response.status().is_success() {
                return Err(());
            }
            let is_image = response
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|t| t.to_ascii_lowercase().starts_with("image/"));
            if !is_image {
                return Err(());
            }
            let bytes = response.bytes().await.map_err(|_| ())?;
            if bytes.len() > MAX_LOGO_BYTES || bytes.is_empty() {
                return Err(());
            }
            std::fs::create_dir_all(path.parent().expect("cache parent")).map_err(|_| ())?;
            std::fs::write(&path, &bytes).map_err(|_| ())?;
            Ok::<_, ()>(())
        });
        Ok(JobResult::LogoReady {
            url,
            ok: ok.is_ok(),
        })
    });
}

/// Now/next programmes for the rows currently on screen (TiviMate-style
/// row subtitles), one windowed query for the whole visible set.
pub fn load_row_epg(tx: mpsc::Sender<JobResult>, content_ids: Vec<i64>) {
    spawn(tx, move || {
        let conn = macksie_iptv::open_db()?;
        let moment = unix_now();
        let mut ids = content_ids;
        ids.truncate(500);
        let spans = macksie_iptv::store::epg_window(&conn, &ids, moment - 3600, moment + 6 * 3600)
            .map_err(|e| format!("db: {e}"))?;
        Ok(JobResult::RowEpg { spans })
    });
}

/// Full XMLTV guide import (xmltv.php for Xtream, stored epg_url for M3U).
pub fn fetch_guide(tx: mpsc::Sender<JobResult>, playlist_id: i64) {
    spawn(tx, move || {
        let rt = tokio_rt();
        let (programs, (mapped, total)) =
            rt.block_on(macksie_iptv::import_provider_guide(playlist_id))?;
        Ok(JobResult::GuideFetched {
            playlist_id,
            programs,
            mapped,
            total,
        })
    });
}

/// Refresh a playlist in the background: M3U URL re-fetch, or full Xtream
/// catalog re-fetch (password comes from the Secret Service).
pub fn refresh_playlist(tx: mpsc::Sender<JobResult>, playlist_id: i64) {
    spawn(tx, move || {
        let conn = macksie_iptv::open_db()?;
        let kind = macksie_iptv::store::list_playlists(&conn)
            .map_err(|e| format!("db: {e}"))?
            .into_iter()
            .find(|p| p.id == playlist_id)
            .map(|p| p.kind)
            .unwrap_or_default();
        let rt = tokio_rt();
        let count = if kind == "xtream" {
            rt.block_on(macksie_iptv::refresh_xtream_playlist(playlist_id))?
        } else {
            rt.block_on(macksie_iptv::refresh_m3u_url_playlist(playlist_id))?
        };
        Ok(JobResult::Refreshed { playlist_id, count })
    });
}
