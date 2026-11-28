//! SQLite catalog cache. Schema deliberately mirrors the proven on-host
//! reference (`~/.iptvnator/databases/iptvnator.db`) restricted to Phase 1
//! scope (Xtream + M3U; Stalker deferred): playlists, categories, content
//! (live/movie/series), EPG channels + programs + mappings, favorites,
//! recently viewed, playback positions. No credentials stored here — those
//! live only in the Secret Service (see `secret.rs`).

use rusqlite::{params, Connection, OptionalExtension, Result};

pub const SCHEMA_VERSION: i64 = 1;

pub fn open(path: &std::path::Path) -> Result<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
                Some(format!("mkdir {}: {e}", parent.display())),
            )
        })?;
    }
    let conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")?;
    migrate(&conn)?;
    Ok(conn)
}

pub fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS playlists(
            id INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            kind TEXT NOT NULL CHECK(kind IN ('m3u-url','m3u-file','m3u-text','xtream')),
            url TEXT NOT NULL DEFAULT '',
            epg_url TEXT NOT NULL DEFAULT '',
            user_agent TEXT NOT NULL DEFAULT '',
            refresh_hours INTEGER NOT NULL DEFAULT 24,
            position INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL DEFAULT (strftime('%s','now'))
        );
        CREATE TABLE IF NOT EXISTS categories(
            id INTEGER PRIMARY KEY,
            playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
            category_id TEXT NOT NULL,
            name TEXT NOT NULL,
            kind TEXT NOT NULL DEFAULT 'live',
            UNIQUE(playlist_id, category_id, kind)
        );
        CREATE TABLE IF NOT EXISTS content(
            id INTEGER PRIMARY KEY,
            playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
            category_id TEXT NOT NULL DEFAULT '',
            title TEXT NOT NULL,
            kind TEXT NOT NULL CHECK(kind IN ('live','movie','series')),
            stream_id TEXT NOT NULL DEFAULT '',
            container TEXT NOT NULL DEFAULT '',
            stream_url TEXT NOT NULL DEFAULT '',
            logo TEXT NOT NULL DEFAULT '',
            tvg_id TEXT NOT NULL DEFAULT '',
            plot TEXT NOT NULL DEFAULT '',
            rating TEXT NOT NULL DEFAULT '',
            hidden INTEGER NOT NULL DEFAULT 0,
            favorite INTEGER NOT NULL DEFAULT 0,
            added_at INTEGER NOT NULL DEFAULT (strftime('%s','now'))
        );
        CREATE VIRTUAL TABLE IF NOT EXISTS content_fts USING fts5(title, plot);
        CREATE TABLE IF NOT EXISTS epg_channels(
            id TEXT PRIMARY KEY,
            playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
            logo TEXT NOT NULL DEFAULT ''
        );
        CREATE TABLE IF NOT EXISTS epg_programs(
            rowid INTEGER PRIMARY KEY,
            channel_id TEXT NOT NULL REFERENCES epg_channels(id) ON DELETE CASCADE,
            start INTEGER NOT NULL,
            stop INTEGER NOT NULL,
            title TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT ''
        );
        CREATE INDEX IF NOT EXISTS idx_epg_programs_channel_start ON epg_programs(channel_id, start);
        CREATE TABLE IF NOT EXISTS epg_channel_mappings(
            playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
            content_id INTEGER NOT NULL REFERENCES content(id) ON DELETE CASCADE,
            epg_channel_id TEXT NOT NULL,
            PRIMARY KEY(playlist_id, content_id)
        );
        CREATE TABLE IF NOT EXISTS favorites(
            content_id INTEGER PRIMARY KEY REFERENCES content(id) ON DELETE CASCADE,
            created_at INTEGER NOT NULL DEFAULT (strftime('%s','now'))
        );
        CREATE TABLE IF NOT EXISTS recently_viewed(
            content_id INTEGER PRIMARY KEY REFERENCES content(id) ON DELETE CASCADE,
            viewed_at INTEGER NOT NULL DEFAULT (strftime('%s','now'))
        );
        CREATE TABLE IF NOT EXISTS playback_positions(
            content_id INTEGER PRIMARY KEY REFERENCES content(id) ON DELETE CASCADE,
            position_ms INTEGER NOT NULL DEFAULT 0,
            duration_ms INTEGER NOT NULL DEFAULT 0,
            updated_at INTEGER NOT NULL DEFAULT (strftime('%s','now'))
        );
        CREATE TABLE IF NOT EXISTS episodes(
            id INTEGER PRIMARY KEY,
            content_id INTEGER NOT NULL REFERENCES content(id) ON DELETE CASCADE,
            season INTEGER NOT NULL DEFAULT 1,
            episode INTEGER NOT NULL DEFAULT 1,
            title TEXT NOT NULL DEFAULT '',
            stream_id TEXT NOT NULL DEFAULT '',
            container TEXT NOT NULL DEFAULT '',
            plot TEXT NOT NULL DEFAULT ''
        );
        CREATE INDEX IF NOT EXISTS idx_episodes_content ON episodes(content_id, season, episode);
        ",
    )?;
    // Lightweight migrations for DBs created before these columns.
    let _ = conn.execute(
        "ALTER TABLE playlists ADD COLUMN username TEXT NOT NULL DEFAULT ''",
        [],
    );
    let _ = conn.execute(
        "ALTER TABLE playlists ADD COLUMN refreshed_at INTEGER NOT NULL DEFAULT 0",
        [],
    );
    Ok(())
}

#[derive(Debug, Clone)]
pub struct NewPlaylist {
    pub name: String,
    pub kind: String,
    pub url: String,
    pub epg_url: String,
    /// Non-secret Xtream login name (empty for M3U). Passwords never land here.
    pub username: String,
}

pub fn insert_playlist(conn: &Connection, playlist: &NewPlaylist) -> Result<i64> {
    conn.execute(
        "INSERT INTO playlists(name, kind, url, epg_url, username) VALUES(?, ?, ?, ?, ?)",
        params![
            playlist.name,
            playlist.kind,
            playlist.url,
            playlist.epg_url,
            playlist.username,
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

#[derive(Debug, Clone)]
pub struct PlaylistRow {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub url: String,
    pub epg_url: String,
    pub username: String,
    pub refresh_hours: i64,
    pub refreshed_at: i64,
}

pub fn list_playlists(conn: &Connection) -> Result<Vec<PlaylistRow>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, kind, url, epg_url, username, refresh_hours, refreshed_at FROM playlists ORDER BY position, id",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(PlaylistRow {
            id: row.get(0)?,
            name: row.get(1)?,
            kind: row.get(2)?,
            url: row.get(3)?,
            epg_url: row.get(4)?,
            username: row.get(5)?,
            refresh_hours: row.get(6)?,
            refreshed_at: row.get(7)?,
        })
    })?;
    rows.collect()
}

pub fn set_refresh_hours(conn: &Connection, playlist_id: i64, hours: i64) -> Result<()> {
    let hours = hours.clamp(0, 720);
    conn.execute(
        "UPDATE playlists SET refresh_hours = ? WHERE id = ?",
        params![hours, playlist_id],
    )?;
    Ok(())
}

pub fn rename_playlist(conn: &Connection, playlist_id: i64, name: &str) -> Result<()> {
    let name = name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err(rusqlite::Error::InvalidParameterName(
            "playlist name must be 1-80 chars".into(),
        ));
    }
    conn.execute(
        "UPDATE playlists SET name = ? WHERE id = ?",
        params![name, playlist_id],
    )?;
    Ok(())
}

pub fn delete_playlist(conn: &Connection, playlist_id: i64) -> Result<()> {
    conn.execute(
        "DELETE FROM epg_programs WHERE channel_id IN (SELECT id FROM epg_channels WHERE playlist_id = ?)",
        [playlist_id],
    )?;
    conn.execute(
        "DELETE FROM epg_channels WHERE playlist_id = ?",
        [playlist_id],
    )?;
    conn.execute(
        "DELETE FROM epg_channel_mappings WHERE playlist_id = ?",
        [playlist_id],
    )?;
    conn.execute("DELETE FROM content WHERE playlist_id = ?", [playlist_id])?;
    conn.execute("DELETE FROM playlists WHERE id = ?", [playlist_id])?;
    Ok(())
}

/// Swap display order with the nearest neighbor in `direction` (-1 up, +1 down).
pub fn move_playlist(conn: &Connection, playlist_id: i64, direction: i64) -> Result<bool> {
    let mut stmt = conn.prepare("SELECT id FROM playlists ORDER BY position, id")?;
    let ids: Vec<i64> = stmt
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    let Some(index) = ids.iter().position(|id| *id == playlist_id) else {
        return Ok(false);
    };
    let target = index as i64 + direction.signum();
    if target < 0 || target >= ids.len() as i64 {
        return Ok(false);
    }
    let other = ids[target as usize];
    let position_of = |id: i64| -> Result<i64> {
        conn.query_row("SELECT position FROM playlists WHERE id = ?", [id], |row| {
            row.get(0)
        })
    };
    let (pa, pb) = (position_of(playlist_id)?, position_of(other)?);
    conn.execute(
        "UPDATE playlists SET position = ? WHERE id = ?",
        params![pb, playlist_id],
    )?;
    conn.execute(
        "UPDATE playlists SET position = ? WHERE id = ?",
        params![pa, other],
    )?;
    Ok(true)
}

pub fn set_epg_url(conn: &Connection, playlist_id: i64, epg_url: &str) -> Result<()> {
    let epg_url = epg_url.trim();
    if epg_url.len() > 2000 {
        return Err(rusqlite::Error::InvalidParameterName(
            "epg url too long".into(),
        ));
    }
    conn.execute(
        "UPDATE playlists SET epg_url = ? WHERE id = ?",
        params![epg_url, playlist_id],
    )?;
    Ok(())
}

pub fn touch_refreshed(conn: &Connection, playlist_id: i64) -> Result<()> {
    conn.execute(
        "UPDATE playlists SET refreshed_at = strftime('%s','now') WHERE id = ?",
        [playlist_id],
    )?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct ChannelRow {
    pub id: i64,
    pub title: String,
    pub category: String,
    pub kind: String,
    pub stream_url: String,
    pub logo: String,
    pub tvg_id: String,
    pub plot: String,
    pub rating: String,
    pub stream_id: String,
    pub container: String,
    pub favorite: bool,
}

/// Channels for one playlist, optionally filtered by category and/or search.
/// `search` matches title or plot; empty means no filter.
pub fn list_channels(
    conn: &Connection,
    playlist_id: i64,
    category: Option<&str>,
    search: &str,
) -> Result<Vec<ChannelRow>> {
    let search = format!("%{}%", search.replace(['%', '_'], ""));
    let mut stmt = conn.prepare(
        "SELECT id, title, category_id, kind, stream_url, logo, tvg_id, plot, rating, stream_id, container, favorite
         FROM content WHERE playlist_id = ?
         AND (? = '' OR category_id = ?)
         AND (? = '%%' OR title LIKE ? ESCAPE '\\' OR plot LIKE ? ESCAPE '\\')
         ORDER BY category_id, title",
    )?;
    let cat = category.unwrap_or("");
    let rows = stmt.query_map(
        params![playlist_id, cat, cat, search, search, search],
        |row| {
            Ok(ChannelRow {
                id: row.get(0)?,
                title: row.get(1)?,
                category: row.get(2)?,
                kind: row.get(3)?,
                stream_url: row.get(4)?,
                logo: row.get(5)?,
                tvg_id: row.get(6)?,
                plot: row.get(7)?,
                rating: row.get(8)?,
                stream_id: row.get(9)?,
                container: row.get(10)?,
                favorite: row.get::<_, i64>(11)? != 0,
            })
        },
    )?;
    rows.collect()
}

/// `(category, channel count)` for one playlist, in first-seen order.
pub fn list_categories(conn: &Connection, playlist_id: i64) -> Result<Vec<(String, i64)>> {
    let mut stmt = conn.prepare(
        "SELECT category_id, COUNT(*) FROM content WHERE playlist_id = ? GROUP BY category_id ORDER BY MIN(id)",
    )?;
    let rows = stmt.query_map([playlist_id], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
    })?;
    rows.collect()
}

/// Bulk-insert channels. Group goes into `category_id` for M3U and Xtream alike.
pub fn insert_channels(
    conn: &Connection,
    playlist_id: i64,
    channels: &[crate::m3u::ChannelDraft],
) -> Result<usize> {
    let tx = conn.unchecked_transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO content(playlist_id, category_id, title, kind, stream_url, logo, tvg_id, plot, rating, stream_id, container)
             VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )?;
        for channel in channels {
            stmt.execute(params![
                playlist_id,
                channel.group,
                channel.name,
                channel.section,
                channel.stream_url,
                channel.logo,
                channel.tvg_id,
                channel.plot,
                channel.rating,
                channel.stream_id,
                channel.container,
            ])?;
        }
    }
    tx.commit()?;
    Ok(channels.len())
}

/// Replace a playlist's channels, keeping favorites matched by (title, url).
pub fn replace_channels(
    conn: &Connection,
    playlist_id: i64,
    channels: &[crate::m3u::ChannelDraft],
) -> Result<usize> {
    let saved: Vec<(String, String)> = conn
        .prepare("SELECT title, stream_url FROM content WHERE playlist_id = ? AND favorite != 0")?
        .query_map([playlist_id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    conn.execute("DELETE FROM content WHERE playlist_id = ?", [playlist_id])?;
    let count = insert_channels(conn, playlist_id, channels)?;
    if !saved.is_empty() {
        let tx = conn.unchecked_transaction()?;
        {
            let mut stmt = tx.prepare(
                "UPDATE content SET favorite = 1 WHERE playlist_id = ? AND title = ? AND stream_url = ?",
            )?;
            for (title, url) in &saved {
                stmt.execute(params![playlist_id, title, url])?;
            }
        }
        tx.commit()?;
    }
    Ok(count)
}

/// Store XMLTV programmes: channels, listings, and content mappings by tvg_id.
pub fn upsert_epg(
    conn: &Connection,
    playlist_id: i64,
    programs: &[crate::epg::Program],
) -> Result<usize> {
    let tx = conn.unchecked_transaction()?;
    {
        let mut ins_channel =
            tx.prepare("INSERT OR IGNORE INTO epg_channels(id, playlist_id) VALUES(?, ?)")?;
        for program in programs {
            ins_channel.execute(params![program.channel, playlist_id])?;
        }
        tx.execute(
            "DELETE FROM epg_programs WHERE channel_id IN (SELECT id FROM epg_channels WHERE playlist_id = ?)",
            [playlist_id],
        )?;
        let mut ins_program = tx.prepare(
            "INSERT INTO epg_programs(channel_id, start, stop, title, description) VALUES(?, ?, ?, ?, ?)",
        )?;
        for program in programs {
            ins_program.execute(params![
                program.channel,
                program.start,
                program.stop,
                program.title,
                program.desc,
            ])?;
        }
        tx.execute(
            "DELETE FROM epg_channel_mappings WHERE playlist_id = ?",
            [playlist_id],
        )?;
        tx.execute(
            "INSERT INTO epg_channel_mappings(playlist_id, content_id, epg_channel_id)
             SELECT ?, id, tvg_id FROM content WHERE playlist_id = ? AND tvg_id != ''",
            params![playlist_id, playlist_id],
        )?;
    }
    tx.commit()?;
    Ok(programs.len())
}

/// `(now, next)` titles for one channel from stored XMLTV data.
pub fn now_next(conn: &Connection, content_id: i64, moment: i64) -> Result<(String, String)> {
    let row: Option<(String, i64, i64)> = conn
        .query_row(
            "SELECT p.title, p.start, p.stop FROM epg_programs p
             JOIN epg_channel_mappings m ON m.epg_channel_id = p.channel_id
             WHERE m.content_id = ? AND p.start <= ? AND ? < p.stop
             ORDER BY p.start LIMIT 1",
            params![content_id, moment, moment],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    let now_title = row.map(|r| r.0).unwrap_or_default();
    let next_title: Option<String> = conn
        .query_row(
            "SELECT p.title FROM epg_programs p
             JOIN epg_channel_mappings m ON m.epg_channel_id = p.channel_id
             WHERE m.content_id = ? AND p.start > ? ORDER BY p.start LIMIT 1",
            params![content_id, moment],
            |row| row.get(0),
        )
        .optional()?;
    Ok((now_title, next_title.unwrap_or_default()))
}

pub fn set_favorite(conn: &Connection, content_id: i64, favorite: bool) -> Result<()> {
    conn.execute(
        "UPDATE content SET favorite = ? WHERE id = ?",
        params![i64::from(favorite), content_id],
    )?;
    if favorite {
        conn.execute(
            "INSERT OR IGNORE INTO favorites(content_id) VALUES(?)",
            [content_id],
        )?;
    } else {
        conn.execute("DELETE FROM favorites WHERE content_id = ?", [content_id])?;
    }
    Ok(())
}

pub fn list_favorites(conn: &Connection, playlist_id: i64) -> Result<Vec<ChannelRow>> {
    let mut stmt = conn.prepare(
        "SELECT id, title, category_id, kind, stream_url, logo, tvg_id, plot, rating, stream_id, container, favorite
         FROM content WHERE playlist_id = ? AND favorite != 0 ORDER BY title",
    )?;
    let rows = stmt.query_map([playlist_id], |row| {
        Ok(ChannelRow {
            id: row.get(0)?,
            title: row.get(1)?,
            category: row.get(2)?,
            kind: row.get(3)?,
            stream_url: row.get(4)?,
            logo: row.get(5)?,
            tvg_id: row.get(6)?,
            plot: row.get(7)?,
            rating: row.get(8)?,
            stream_id: row.get(9)?,
            container: row.get(10)?,
            favorite: row.get::<_, i64>(11)? != 0,
        })
    })?;
    rows.collect()
}

pub fn mark_watched(conn: &Connection, content_id: i64) -> Result<()> {
    conn.execute(
        "INSERT INTO recently_viewed(content_id, viewed_at) VALUES(?, strftime('%s','now'))
         ON CONFLICT(content_id) DO UPDATE SET viewed_at = strftime('%s','now')",
        [content_id],
    )?;
    Ok(())
}

pub fn list_recent(conn: &Connection, playlist_id: i64, limit: i64) -> Result<Vec<ChannelRow>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.title, c.category_id, c.kind, c.stream_url, c.logo, c.tvg_id, c.plot, c.rating, c.stream_id, c.container, c.favorite
         FROM content c JOIN recently_viewed r ON r.content_id = c.id
         WHERE c.playlist_id = ? ORDER BY r.viewed_at DESC LIMIT ?",
    )?;
    let rows = stmt.query_map(params![playlist_id, limit], |row| {
        Ok(ChannelRow {
            id: row.get(0)?,
            title: row.get(1)?,
            category: row.get(2)?,
            kind: row.get(3)?,
            stream_url: row.get(4)?,
            logo: row.get(5)?,
            tvg_id: row.get(6)?,
            plot: row.get(7)?,
            rating: row.get(8)?,
            stream_id: row.get(9)?,
            container: row.get(10)?,
            favorite: row.get::<_, i64>(11)? != 0,
        })
    })?;
    rows.collect()
}

pub fn save_position(
    conn: &Connection,
    content_id: i64,
    position_ms: i64,
    duration_ms: i64,
) -> Result<()> {
    conn.execute(
        "INSERT INTO playback_positions(content_id, position_ms, duration_ms, updated_at) VALUES(?, ?, ?, strftime('%s','now'))
         ON CONFLICT(content_id) DO UPDATE SET position_ms = excluded.position_ms, duration_ms = excluded.duration_ms, updated_at = strftime('%s','now')",
        params![content_id, position_ms, duration_ms],
    )?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct EpgSpan {
    pub content_id: i64,
    pub start: i64,
    pub stop: i64,
    pub title: String,
    pub desc: String,
}

/// All stored programmes overlapping `[from, to)` for the given channels.
pub fn epg_window(
    conn: &Connection,
    content_ids: &[i64],
    from: i64,
    to: i64,
) -> Result<Vec<EpgSpan>> {
    if content_ids.is_empty() {
        return Ok(Vec::new());
    }
    let placeholders = vec!["?"; content_ids.len()].join(",");
    let sql = format!(
        "SELECT m.content_id, p.start, p.stop, p.title, p.description
         FROM epg_programs p
         JOIN epg_channel_mappings m ON m.epg_channel_id = p.channel_id
         WHERE m.content_id IN ({placeholders}) AND p.stop > ? AND p.start < ?
         ORDER BY m.content_id, p.start"
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut ids: Vec<&dyn rusqlite::ToSql> = content_ids
        .iter()
        .map(|id| id as &dyn rusqlite::ToSql)
        .collect();
    ids.push(&from);
    ids.push(&to);
    let rows = stmt.query_map(ids.as_slice(), |row| {
        Ok(EpgSpan {
            content_id: row.get(0)?,
            start: row.get(1)?,
            stop: row.get(2)?,
            title: row.get(3)?,
            desc: row.get(4)?,
        })
    })?;
    rows.collect()
}

/// How many channels of a playlist have at least one stored programme.
pub fn epg_coverage(conn: &Connection, playlist_id: i64) -> Result<(i64, i64)> {
    let total: i64 = conn.query_row(
        "SELECT COUNT(*) FROM content WHERE playlist_id = ? AND tvg_id != ''",
        [playlist_id],
        |row| row.get(0),
    )?;
    let mapped: i64 = conn.query_row(
        "SELECT COUNT(DISTINCT m.content_id) FROM epg_channel_mappings m
         JOIN epg_programs p ON p.channel_id = m.epg_channel_id
         WHERE m.playlist_id = ?",
        [playlist_id],
        |row| row.get(0),
    )?;
    Ok((mapped, total))
}

pub fn load_position(conn: &Connection, content_id: i64) -> Result<(i64, i64)> {
    conn.query_row(
        "SELECT position_ms, duration_ms FROM playback_positions WHERE content_id = ?",
        [content_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .or(Ok((0, 0)))
}

pub fn insert_episodes(
    conn: &Connection,
    content_id: i64,
    episodes: &[(i64, i64, String, String, String, String)],
) -> Result<usize> {
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM episodes WHERE content_id = ?", [content_id])?;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO episodes(content_id, season, episode, title, stream_id, container, plot) VALUES(?, ?, ?, ?, ?, ?, ?)",
        )?;
        for (season, episode, title, stream_id, container, plot) in episodes {
            stmt.execute(params![
                content_id, season, episode, title, stream_id, container, plot
            ])?;
        }
    }
    tx.commit()?;
    Ok(episodes.len())
}

#[derive(Debug, Clone)]
pub struct EpisodeRow {
    pub id: i64,
    pub season: i64,
    pub episode: i64,
    pub title: String,
    pub stream_id: String,
    pub container: String,
    pub plot: String,
}

pub fn list_episodes(conn: &Connection, content_id: i64) -> Result<Vec<EpisodeRow>> {
    let mut stmt = conn.prepare(
        "SELECT id, season, episode, title, stream_id, container, plot FROM episodes WHERE content_id = ? ORDER BY season, episode",
    )?;
    let rows = stmt.query_map([content_id], |row| {
        Ok(EpisodeRow {
            id: row.get(0)?,
            season: row.get(1)?,
            episode: row.get(2)?,
            title: row.get(3)?,
            stream_id: row.get(4)?,
            container: row.get(5)?,
            plot: row.get(6)?,
        })
    })?;
    rows.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_and_inserts_playlist() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("iptv.db");
        let conn = open(&db).unwrap();
        let id = insert_playlist(
            &conn,
            &NewPlaylist {
                name: "demo".into(),
                kind: "m3u-url".into(),
                url: "http://example.com/list.m3u".into(),
                epg_url: "".into(),
                username: String::new(),
            },
        )
        .unwrap();
        assert!(id > 0);
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM playlists", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }

    fn draft(name: &str, tvg: &str) -> crate::m3u::ChannelDraft {
        crate::m3u::ChannelDraft {
            name: name.into(),
            group: "News".into(),
            stream_url: format!("http://example.com/{name}"),
            tvg_id: tvg.into(),
            section: "live".into(),
            ..Default::default()
        }
    }

    #[test]
    fn epg_round_trip_maps_by_tvg_id() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(&dir.path().join("iptv.db")).unwrap();
        let id = insert_playlist(
            &conn,
            &NewPlaylist {
                name: "p".into(),
                kind: "m3u-url".into(),
                url: "http://example.com/l.m3u".into(),
                epg_url: "".into(),
                username: String::new(),
            },
        )
        .unwrap();
        insert_channels(&conn, id, &[draft("CNN", "cnn"), draft("Other", "other")]).unwrap();
        let xml = r#"<tv>
<programme channel="cnn" start="20260101120000 +0000" stop="20260101130000 +0000"><title>Midday</title><desc>D</desc></programme>
<programme channel="cnn" start="20260101130000 +0000" stop="20260101140000 +0000"><title>Afternoon</title></programme>
</tv>"#;
        let programs = crate::epg::parse_programs(xml);
        upsert_epg(&conn, id, &programs).unwrap();
        let cnn: i64 = conn
            .query_row("SELECT id FROM content WHERE title = 'CNN'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(
            now_next(&conn, cnn, 1767268800 + 600).unwrap(),
            ("Midday".into(), "Afternoon".into())
        );
        let other: i64 = conn
            .query_row("SELECT id FROM content WHERE title = 'Other'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(
            now_next(&conn, other, 1767268800 + 600).unwrap(),
            (String::new(), String::new())
        );
    }

    #[test]
    fn favorites_survive_channel_replace() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(&dir.path().join("iptv.db")).unwrap();
        let id = insert_playlist(
            &conn,
            &NewPlaylist {
                name: "p".into(),
                kind: "m3u-url".into(),
                url: "http://example.com/l.m3u".into(),
                epg_url: "".into(),
                username: String::new(),
            },
        )
        .unwrap();
        insert_channels(&conn, id, &[draft("CNN", "cnn")]).unwrap();
        let cnn: i64 = conn
            .query_row("SELECT id FROM content WHERE title = 'CNN'", [], |r| {
                r.get(0)
            })
            .unwrap();
        set_favorite(&conn, cnn, true).unwrap();
        replace_channels(&conn, id, &[draft("CNN", "cnn"), draft("BBC", "bbc")]).unwrap();
        assert_eq!(list_favorites(&conn, id).unwrap().len(), 1);
        assert_eq!(list_channels(&conn, id, None, "bbc").unwrap().len(), 1);
        assert_eq!(list_channels(&conn, id, None, "").unwrap().len(), 2);
    }

    #[test]
    fn epg_window_returns_overlapping_spans() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(&dir.path().join("iptv.db")).unwrap();
        let id = insert_playlist(
            &conn,
            &NewPlaylist {
                name: "p".into(),
                kind: "xtream".into(),
                url: "http://example.com".into(),
                epg_url: "".into(),
                username: "u".into(),
            },
        )
        .unwrap();
        insert_channels(&conn, id, &[draft("CNN", "cnn"), draft("BBC", "bbc")]).unwrap();
        let xml = r#"<tv>
<programme channel="cnn" start="20260101120000 +0000" stop="20260101130000 +0000"><title>Midday</title><desc>D</desc></programme>
<programme channel="cnn" start="20260101130000 +0000" stop="20260101140000 +0000"><title>Afternoon</title></programme>
<programme channel="bbc" start="20260101120000 +0000" stop="20260101130000 +0000"><title>News</title></programme>
</tv>"#;
        let programs = crate::epg::parse_programs(xml);
        upsert_epg(&conn, id, &programs).unwrap();
        let ids: Vec<i64> = conn
            .prepare("SELECT id FROM content ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        // Window covering only the first hour: Midday + News.
        let spans = epg_window(&conn, &ids, 1767268800, 1767268800 + 3600).unwrap();
        assert_eq!(spans.len(), 2);
        assert!(spans
            .iter()
            .any(|s| s.title == "Midday" && !s.desc.is_empty()));
        // Empty id list returns nothing without touching SQL.
        assert!(epg_window(&conn, &[], 0, i64::MAX).unwrap().is_empty());
        let (mapped, total) = epg_coverage(&conn, id).unwrap();
        assert_eq!((mapped, total), (2, 2));
    }

    #[test]
    fn positions_and_recents_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let conn = open(&dir.path().join("iptv.db")).unwrap();
        let id = insert_playlist(
            &conn,
            &NewPlaylist {
                name: "p".into(),
                kind: "m3u-url".into(),
                url: "http://example.com/l.m3u".into(),
                epg_url: "".into(),
                username: String::new(),
            },
        )
        .unwrap();
        insert_channels(&conn, id, &[draft("CNN", "cnn")]).unwrap();
        let cnn: i64 = conn
            .query_row("SELECT id FROM content WHERE title = 'CNN'", [], |r| {
                r.get(0)
            })
            .unwrap();
        save_position(&conn, cnn, 61000, 3600000).unwrap();
        assert_eq!(load_position(&conn, cnn).unwrap(), (61000, 3600000));
        mark_watched(&conn, cnn).unwrap();
        assert_eq!(list_recent(&conn, id, 10).unwrap().len(), 1);
    }
}
