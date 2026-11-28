//! `macksie-iptv` CLI — Phase 1 headless validation (no GUI yet).
//!
//! Thin wrapper over the `macksie-iptv` library. The GTK4 interface lives in
//! `../linux-iptv-ui`.

fn usage() -> &'static str {
    "usage:\n  macksie-iptv status\n  macksie-iptv import-m3u <name> <file|url> [--epg <xmltv-file|url>]\n  macksie-iptv xtream-login <name> <server> <username> <password>\n  macksie-iptv refresh <playlist-id>\n  macksie-iptv fetch-guide <playlist-id>\n"
}

#[tokio::main]
async fn main() {
    if let Err(message) = run().await {
        eprintln!("macksie-iptv: {message}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("status") => {
            let dir = macksie_iptv::data_dir();
            let db = dir.join("iptv.db");
            println!("data dir: {}", dir.display());
            println!(
                "database: {} ({})",
                db.display(),
                if db.exists() { "present" } else { "absent" }
            );
            if db.exists() {
                let conn = macksie_iptv::open_db()?;
                let playlists =
                    macksie_iptv::store::list_playlists(&conn).map_err(|e| format!("db: {e}"))?;
                println!("playlists: {}", playlists.len());
                for playlist in &playlists {
                    let count = macksie_iptv::store::list_channels(&conn, playlist.id, None, "")
                        .map(|rows| rows.len())
                        .unwrap_or(0);
                    println!("  {} [{}] {} channels", playlist.name, playlist.kind, count);
                }
            }
            println!(
                "secret service: secret-tool {}",
                if which_secret_tool() {
                    "available"
                } else {
                    "MISSING"
                }
            );
            println!("native UI: ../linux-iptv-ui (GTK4/libadwaita + libmpv)");
            Ok(())
        }
        Some("import-m3u") => {
            let name = args.next().ok_or("missing <name>")?;
            let source = args.next().ok_or("missing <file|url>")?;
            let mut epg_file: Option<String> = None;
            while let Some(flag) = args.next() {
                match flag.as_str() {
                    "--epg" => epg_file = Some(args.next().ok_or("missing --epg <file>")?),
                    _ => return Err(format!("unknown flag {flag}\n{usage}", usage = usage())),
                }
            }
            let epg_xml = match epg_file.as_deref() {
                None => None,
                Some(path) if path.starts_with("http://") || path.starts_with("https://") => {
                    let bytes = reqwest::get(path)
                        .await
                        .map_err(|e| format!("fetch epg: {e}"))?
                        .bytes()
                        .await
                        .map_err(|e| format!("read epg: {e}"))?;
                    Some(String::from_utf8_lossy(&bytes).into_owned())
                }
                Some(path) => {
                    Some(std::fs::read_to_string(path).map_err(|e| format!("read epg: {e}"))?)
                }
            };
            let (base, body, kind) =
                if source.starts_with("http://") || source.starts_with("https://") {
                    let response = reqwest::get(&source)
                        .await
                        .map_err(|e| format!("fetch {source}: {e}"))?;
                    let base = response.url().to_string();
                    let bytes = response.bytes().await.map_err(|e| format!("read: {e}"))?;
                    if !macksie_iptv::is_playlist("", &bytes) {
                        return Err("URL did not return an M3U playlist".into());
                    }
                    (
                        base,
                        String::from_utf8_lossy(&bytes).into_owned(),
                        "m3u-url",
                    )
                } else {
                    let text = std::fs::read_to_string(&source)
                        .map_err(|e| format!("read {source}: {e}"))?;
                    (
                        String::from("http://localhost/placeholder.m3u"),
                        text,
                        "m3u-file",
                    )
                };
            let (id, count) = macksie_iptv::import_m3u_text(
                &name,
                kind,
                &source,
                &body,
                &base,
                epg_xml.as_deref(),
            )?;
            println!("imported {count} channels into playlist {id} ({name})");
            Ok(())
        }
        Some("xtream-login") => {
            let name = args.next().ok_or("missing <name>")?;
            let server = args.next().ok_or("missing <server>")?;
            let username = args.next().ok_or("missing <username>")?;
            let password = args.next().ok_or("missing <password>")?;
            let portal = macksie_iptv::portal_from_fields(&server, &username, &password)
                .map_err(|e| format!("invalid Xtream login ({e})"))?;
            let catalog =
                macksie_iptv::fetch_catalog(&portal.bases[0], &portal.username, &portal.password)
                    .await?;
            let (id, count) = macksie_iptv::import_xtream_catalog(
                &name,
                &portal.bases[0],
                &portal.username,
                &portal.password,
                &catalog,
            )?;
            println!(
                "xtream playlist {id} ({name}): {} live, {} movies, {} series",
                catalog.live.len(),
                catalog.movies.len(),
                catalog.series.len()
            );
            let _ = count;
            Ok(())
        }
        Some("fetch-guide") => {
            let id: i64 = args
                .next()
                .ok_or("missing <playlist-id>")?
                .parse()
                .map_err(|_| "bad playlist id")?;
            let (stored, (mapped, total)) = macksie_iptv::import_provider_guide(id).await?;
            println!("guide: {stored} programmes, {mapped}/{total} channels mapped");
            Ok(())
        }
        Some("refresh") => {
            let id: i64 = args
                .next()
                .ok_or("missing <playlist-id>")?
                .parse()
                .map_err(|_| "bad playlist id")?;
            let conn = macksie_iptv::open_db()?;
            let kind = macksie_iptv::store::list_playlists(&conn)
                .map_err(|e| format!("db: {e}"))?
                .into_iter()
                .find(|p| p.id == id)
                .map(|p| p.kind)
                .unwrap_or_default();
            let count = if kind == "xtream" {
                macksie_iptv::refresh_xtream_playlist(id).await?
            } else {
                macksie_iptv::refresh_m3u_url_playlist(id).await?
            };
            println!("refreshed playlist {id}: {count} entries");
            Ok(())
        }
        _ => Err(usage().to_string()),
    }
}

fn which_secret_tool() -> bool {
    // secret-tool has no exit-0 version flag; probe PATH executability.
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&paths).any(|dir| dir.join("secret-tool").is_file())
}
