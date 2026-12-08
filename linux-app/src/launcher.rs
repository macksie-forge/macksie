//! The ALL-APPS face's bridge (space 30): every application
//! installed on this computer, in one place — and the road that
//! opens one.
//!
//! Enumeration follows the freedesktop menu rules as the desks
//! actually lay them down: the standard `applications` folders
//! (the member's own first, then the flatpak export folders, then
//! the system folders), each `.desktop` file parsed for its
//! [Desktop Entry] group, only `Type=Application` entries that are
//! not `NoDisplay` or `Hidden`, de-duplicated by desktop-file id
//! with the earlier (more personal) folder winning, and the whole
//! list in alphabetical order. The face is search-first; this
//! bridge only enumerates, resolves icons, and launches.
//!
//! Launching never builds a shell string. The preferred road is
//! `gio launch <desktop-file>` (GLib reads the entry itself and
//! starts the app detached, in its own session); `gtk-launch
//! <id>` is the second road. Only when neither tool stands on the
//! machine does this bridge parse the entry's Exec line itself —
//! quoted arguments respected, freedesktop field codes dropped or
//! expanded — and spawn it directly under `setsid`, still as an
//! argv array, never through a shell. Either way the launched app
//! is detached: it survives Macksie closing.
//!
//! Icons are resolved the XDG way as far as a webview face
//! reasonably can: an absolute Icon path stands as itself; a theme
//! name is looked up in the icon theme folders (hicolor first,
//! largest size first, then every other installed theme, then
//! /usr/share/pixmaps). A found icon crosses to the face as a data
//! URI, so the face shows the real mark; an entry whose icon
//! cannot be found or read answers `icon: null`, and the face
//! draws its honest fallback tile — the app's initial — never a
//! broken-image glyph.

use base64::Engine;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// One installed application, as the enumeration keeps it.
#[derive(Debug, Clone, PartialEq)]
struct DesktopEntry {
    id: String,
    name: String,
    icon: Option<String>,
    exec: Option<String>,
    path: PathBuf,
}

/// The `applications` folders in winning order: the first folder
/// to carry a desktop-file id owns it. The member's own folders
/// come before the system's, and each flatpak export folder rides
/// beside the data folder it belongs to.
fn application_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut push = |p: PathBuf| {
        if !out.contains(&p) {
            out.push(p);
        }
    };
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        push(PathBuf::from(xdg).join("applications"));
    } else if let Some(home) = std::env::var_os("HOME") {
        push(
            PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("applications"),
        );
    }
    if let Some(home) = std::env::var_os("HOME") {
        push(
            PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("flatpak")
                .join("exports")
                .join("share")
                .join("applications"),
        );
    }
    if let Some(dirs) = std::env::var_os("XDG_DATA_DIRS").filter(|v| !v.is_empty()) {
        for dir in std::env::split_paths(&dirs) {
            push(dir.join("applications"));
        }
    }
    push(PathBuf::from("/usr/local/share/applications"));
    push(PathBuf::from("/usr/share/applications"));
    push(PathBuf::from("/var/lib/flatpak/exports/share/applications"));
    out
}

/// Parse one `.desktop` file's text. Answers None for anything
/// that is not a launchable application entry: another Type, a
/// NoDisplay or Hidden entry, or an entry with no name. Only the
/// [Desktop Entry] group speaks; localized keys (Name[xx]) are
/// skipped — the plain Name is the one the face shows.
fn parse_desktop_entry(text: &str, path: &Path, id: &str) -> Option<DesktopEntry> {
    let mut in_entry = false;
    let mut name: Option<String> = None;
    let mut icon: Option<String> = None;
    let mut exec: Option<String> = None;
    let mut kind: Option<String> = None;
    let mut no_display = false;
    let mut hidden = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.contains('[') {
            continue; // a localized variant; the plain key stands
        }
        let value = value.trim().to_string();
        match key {
            "Name" => name = Some(value),
            "Icon" => icon = Some(value),
            "Exec" => exec = Some(value),
            "Type" => kind = Some(value),
            "NoDisplay" => no_display = value.eq_ignore_ascii_case("true"),
            "Hidden" => hidden = value.eq_ignore_ascii_case("true"),
            _ => {}
        }
    }
    if kind.as_deref() != Some("Application") || no_display || hidden {
        return None;
    }
    let name = name.filter(|n| !n.is_empty())?;
    Some(DesktopEntry {
        id: id.to_string(),
        name,
        icon: icon.filter(|i| !i.is_empty()),
        exec: exec.filter(|e| !e.is_empty()),
        path: path.to_path_buf(),
    })
}

/// Every `.desktop` file under one applications folder, as
/// (path, desktop-file id) — the id is the path relative to the
/// folder with `/` read as `-`, the freedesktop rule.
fn desktop_files_in(dir: &Path, depth: usize, out: &mut Vec<(PathBuf, String)>) {
    if depth > 4 {
        return;
    }
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = read.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            desktop_files_in(&path, depth + 1, out);
        } else if path.extension().is_some_and(|e| e == "desktop")
            && let Ok(rel) = path.strip_prefix(dir)
        {
            let id = rel.to_string_lossy().replace('/', "-");
            out.push((path.clone(), id));
        }
    }
}

/// De-duplicate by desktop-file id: the entry whose folder stands
/// earlier in `dirs` wins, because the enumeration walks the
/// folders in winning order and keeps the first sighting.
fn dedupe_first_wins(entries: Vec<DesktopEntry>) -> Vec<DesktopEntry> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for entry in entries {
        if seen.insert(entry.id.clone()) {
            out.push(entry);
        }
    }
    out
}

/// Enumerate every launchable application in the given folders,
/// de-duplicated and alphabetical (case-insensitive, the drawer's
/// one order).
fn enumerate_in(dirs: &[PathBuf]) -> Vec<DesktopEntry> {
    let mut all = Vec::new();
    for dir in dirs {
        let mut files = Vec::new();
        desktop_files_in(dir, 0, &mut files);
        for (path, id) in files {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            if let Some(entry) = parse_desktop_entry(&text, &path, &id) {
                all.push(entry);
            }
        }
    }
    let mut out = dedupe_first_wins(all);
    out.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    out
}

/// The icon-theme roots, in lookup order: the member's own themes
/// first, then the system's.
fn icon_roots() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        out.push(home.join(".local").join("share").join("icons"));
        out.push(home.join(".icons"));
    }
    out.push(PathBuf::from("/usr/local/share/icons"));
    out.push(PathBuf::from("/usr/share/icons"));
    out
}

const ICON_EXTS: [&str; 3] = ["png", "svg", "xpm"];
const ICON_SIZES: [&str; 10] = [
    "512", "256", "192", "128", "96", "72", "64", "48", "32", "24",
];

/// Find one icon by theme name under the given roots. A name that
/// is itself a path stands or falls as that path. Theme folders
/// are tried hicolor first, then the rest in name order; inside a
/// theme, the scalable folder and then the sizes, largest first.
fn resolve_icon_in(name: &str, roots: &[PathBuf]) -> Option<PathBuf> {
    let as_path = Path::new(name);
    if as_path.is_absolute() || name.contains('/') {
        return as_path.exists().then(|| as_path.to_path_buf());
    }
    // A name may carry its extension; try it whole, then bare.
    let bare = ICON_EXTS
        .iter()
        .find_map(|ext| name.strip_suffix(&format!(".{ext}")))
        .unwrap_or(name);
    for root in roots {
        let mut themes: Vec<PathBuf> = Vec::new();
        if root.join("hicolor").is_dir() {
            themes.push(root.join("hicolor"));
        }
        if let Ok(read) = std::fs::read_dir(root) {
            let mut others: Vec<PathBuf> = read
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir() && p.file_name().is_some_and(|n| n != "hicolor"))
                .collect();
            others.sort();
            themes.extend(others);
        }
        for theme in &themes {
            for candidate in [
                theme
                    .join("scalable")
                    .join("apps")
                    .join(format!("{bare}.svg")),
                theme
                    .join("scalable")
                    .join("apps")
                    .join(format!("{bare}.png")),
            ] {
                if candidate.exists() {
                    return Some(candidate);
                }
            }
            for size in ICON_SIZES {
                for ext in ICON_EXTS {
                    let candidate = theme
                        .join(format!("{size}x{size}"))
                        .join("apps")
                        .join(format!("{bare}.{ext}"));
                    if candidate.exists() {
                        return Some(candidate);
                    }
                }
            }
        }
        // The pixmaps folder is the oldest fallback of all.
        let pixmaps = root.with_file_name("pixmaps");
        for ext in ICON_EXTS {
            let candidate = pixmaps.join(format!("{bare}.{ext}"));
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    None
}

/// One icon file as a data URI the face can show, or None when
/// the file is not a picture the webview can render (xpm is a
/// text format browsers do not draw) or is too large to carry.
fn icon_data_uri(path: &Path) -> Option<String> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "jpg" | "jpeg" => "image/jpeg",
        _ => return None,
    };
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() > 512 * 1024 {
        return None;
    }
    let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Some(format!("data:{mime};base64,{encoded}"))
}

/// Parse an Exec line into an argv array — never a shell string.
/// Double quotes group, backslash escapes inside and outside
/// them, and the freedesktop field codes are handled: %f %F %u %U
/// (files/URLs this face does not pass) and %d %D %n %N %v %m are
/// dropped, %i (the entry's icon as --icon <name>) and %c (the
/// entry's name) and %k (the entry's own path) expand, and %%
/// stands as one literal %.
fn parse_exec(exec: &str, name: &str, icon: Option<&str>, desktop_path: &Path) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut started = false;
    let mut quoted = false;
    let mut chars = exec.chars().peekable();
    let push_current = |args: &mut Vec<String>, current: &mut String, started: &mut bool| {
        if *started {
            args.push(std::mem::take(current));
            *started = false;
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            '\\' => {
                if let Some(next) = chars.next() {
                    current.push(next);
                    started = true;
                }
            }
            '%' => {
                match chars.next() {
                    Some('%') => {
                        current.push('%');
                        started = true;
                    }
                    Some('i') => {
                        push_current(&mut args, &mut current, &mut started);
                        if let Some(icon) = icon {
                            args.push("--icon".to_string());
                            args.push(icon.to_string());
                        }
                    }
                    Some('c') => {
                        current.push_str(name);
                        started = true;
                    }
                    Some('k') => {
                        current.push_str(&desktop_path.to_string_lossy());
                        started = true;
                    }
                    Some(_) => { /* a field code with nothing to carry: dropped */ }
                    None => {}
                }
            }
            c if c.is_whitespace() && !quoted => {
                push_current(&mut args, &mut current, &mut started);
            }
            c => {
                current.push(c);
                started = true;
            }
        }
    }
    push_current(&mut args, &mut current, &mut started);
    args
}

/// True when `path` names a `.desktop` file standing inside one
/// of the applications folders — the launch road opens nothing
/// else, so a face (or anything speaking in its name) cannot aim
/// the launcher at an arbitrary file.
fn launchable_path(path: &Path, dirs: &[PathBuf]) -> bool {
    if path.extension().is_none_or(|e| e != "desktop") {
        return false;
    }
    let Ok(canon) = path.canonicalize() else {
        return false;
    };
    dirs.iter().any(|dir| {
        dir.canonicalize()
            .is_ok_and(|base| canon.starts_with(&base))
    })
}

fn which(tool: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    std::env::split_paths(&path_var)
        .map(|dir| dir.join(tool))
        .find(|candidate| candidate.exists())
}

/// Launch one entry, detached, by the best road this machine
/// has. Answers the road taken, in plain words.
fn launch(path: &Path, dirs: &[PathBuf]) -> Result<String, String> {
    if !launchable_path(path, dirs) {
        return Err(
            "That is not an installed application's entry — the launcher opens nothing else."
                .to_string(),
        );
    }
    use std::os::unix::process::CommandExt;
    let detached = |command: &mut Command| {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0);
    };
    if let Some(gio) = which("gio") {
        let mut command = Command::new(&gio);
        command.arg("launch").arg(path);
        detached(&mut command);
        command
            .spawn()
            .map_err(|e| format!("The app could not be opened with gio: {e}"))?;
        return Ok("gio".to_string());
    }
    if let Some(gtk_launch) = which("gtk-launch") {
        let id = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut command = Command::new(&gtk_launch);
        command.arg(&id);
        detached(&mut command);
        command
            .spawn()
            .map_err(|e| format!("The app could not be opened with gtk-launch: {e}"))?;
        return Ok("gtk-launch".to_string());
    }
    // The last road: read the entry and spawn its Exec ourselves,
    // as an argv array under setsid — still never a shell string.
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("That application's entry could not be read: {e}"))?;
    let id = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let entry = parse_desktop_entry(&text, path, &id)
        .ok_or_else(|| "That entry is not a launchable application.".to_string())?;
    let exec = entry
        .exec
        .as_deref()
        .ok_or_else(|| "That application names no command to run.".to_string())?;
    let argv = parse_exec(exec, &entry.name, entry.icon.as_deref(), path);
    let (program, rest) = argv
        .split_first()
        .ok_or_else(|| "That application names no command to run.".to_string())?;
    let mut command = Command::new("setsid");
    command.arg(program).args(rest);
    detached(&mut command);
    command
        .spawn()
        .map_err(|e| format!("The app could not be opened: {e}"))?;
    Ok("exec".to_string())
}

/// The ALL-APPS enumeration: every installed application on this
/// computer, alphabetical, each with its icon as a data URI when
/// one can be found and read (null otherwise — the face draws
/// the initial tile).
#[tauri::command]
pub fn launcher_apps() -> Value {
    let dirs = application_dirs();
    let roots = icon_roots();
    let apps: Vec<Value> = enumerate_in(&dirs)
        .iter()
        .map(|entry| {
            let icon = entry
                .icon
                .as_deref()
                .and_then(|name| resolve_icon_in(name, &roots))
                .and_then(|path| icon_data_uri(&path));
            json!({
                "id": entry.id,
                "name": entry.name,
                "icon_name": entry.icon,
                "icon": icon,
                "path": entry.path.to_string_lossy(),
            })
        })
        .collect();
    json!({ "count": apps.len(), "apps": apps })
}

/// Open one installed application from the drawer. `path` must
/// be one of the enumerated entries' own paths.
#[tauri::command]
pub fn launcher_launch(path: String) -> Result<Value, String> {
    let dirs = application_dirs();
    let via = launch(Path::new(&path), &dirs)?;
    Ok(json!({ "launched": true, "via": via }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(text: &str) -> Option<DesktopEntry> {
        parse_desktop_entry(text, Path::new("/x/app.desktop"), "app.desktop")
    }

    #[test]
    fn a_plain_application_entry_parses() {
        let parsed = entry(
            "[Desktop Entry]\nType=Application\nName=Calculator\nIcon=org.gnome.Calculator\nExec=gnome-calculator\n",
        )
        .expect("application entry");
        assert_eq!(parsed.name, "Calculator");
        assert_eq!(parsed.icon.as_deref(), Some("org.gnome.Calculator"));
        assert_eq!(parsed.exec.as_deref(), Some("gnome-calculator"));
    }

    #[test]
    fn nodisplay_hidden_and_other_types_are_skipped() {
        assert!(entry("[Desktop Entry]\nType=Application\nName=X\nNoDisplay=true\n").is_none());
        assert!(entry("[Desktop Entry]\nType=Application\nName=X\nHidden=true\n").is_none());
        assert!(entry("[Desktop Entry]\nType=Link\nName=X\n").is_none());
        assert!(entry("[Desktop Entry]\nName=X\n").is_none());
        assert!(entry("[Desktop Entry]\nType=Application\n").is_none());
    }

    #[test]
    fn only_the_desktop_entry_group_and_the_plain_name_speak() {
        let parsed = entry(
            "[Desktop Entry]\nType=Application\nName[fr]=Calculatrice\nName=Calculator\n\n[Desktop Action new]\nName=New Window\nExec=other\n",
        )
        .expect("application entry");
        assert_eq!(parsed.name, "Calculator");
        assert_eq!(parsed.exec, None);
    }

    #[test]
    fn dedupe_keeps_the_first_folders_entry() {
        let mk = |id: &str, name: &str| DesktopEntry {
            id: id.into(),
            name: name.into(),
            icon: None,
            exec: None,
            path: PathBuf::from(format!("/{name}/{id}")),
        };
        let out = dedupe_first_wins(vec![
            mk("a.desktop", "mine"),
            mk("a.desktop", "system"),
            mk("b.desktop", "other"),
        ]);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].name, "mine");
    }

    #[test]
    fn exec_parsing_respects_quotes_and_drops_field_codes() {
        let argv = parse_exec(
            "env FOO=1 \"/opt/My App/run\" --name \"a b\" %U %% %f",
            "My App",
            None,
            Path::new("/x/my.desktop"),
        );
        assert_eq!(
            argv,
            vec!["env", "FOO=1", "/opt/My App/run", "--name", "a b", "%"]
        );
    }

    #[test]
    fn exec_parsing_expands_name_icon_and_path_codes() {
        let argv = parse_exec(
            "run %i --title %c --from %k",
            "Calc",
            Some("calc-icon"),
            Path::new("/x/calc.desktop"),
        );
        assert_eq!(
            argv,
            vec![
                "run",
                "--icon",
                "calc-icon",
                "--title",
                "Calc",
                "--from",
                "/x/calc.desktop"
            ]
        );
    }

    #[test]
    fn enumeration_reads_a_folder_skips_the_hidden_and_sorts() {
        let base =
            std::env::temp_dir().join(format!("macksie-launcher-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(
            base.join("zeta.desktop"),
            "[Desktop Entry]\nType=Application\nName=Zeta\nExec=zeta\n",
        )
        .unwrap();
        std::fs::write(
            base.join("alpha.desktop"),
            "[Desktop Entry]\nType=Application\nName=alpha\nExec=alpha\n",
        )
        .unwrap();
        std::fs::write(
            base.join("ghost.desktop"),
            "[Desktop Entry]\nType=Application\nName=Ghost\nNoDisplay=true\n",
        )
        .unwrap();
        let apps = enumerate_in(std::slice::from_ref(&base));
        let names: Vec<&str> = apps.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, vec!["alpha", "Zeta"]);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn icon_lookup_finds_a_themed_icon_and_an_absolute_path() {
        let base =
            std::env::temp_dir().join(format!("macksie-launcher-icon-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let apps_dir = base.join("hicolor").join("48x48").join("apps");
        std::fs::create_dir_all(&apps_dir).unwrap();
        std::fs::write(apps_dir.join("calc.png"), b"png").unwrap();
        let found = resolve_icon_in("calc", std::slice::from_ref(&base)).expect("themed icon");
        assert!(found.ends_with("calc.png"));
        let loose = base.join("loose.png");
        std::fs::write(&loose, b"png").unwrap();
        assert_eq!(
            resolve_icon_in(&loose.to_string_lossy(), std::slice::from_ref(&base)),
            Some(loose.clone())
        );
        assert_eq!(
            resolve_icon_in("no-such-icon", std::slice::from_ref(&base)),
            None
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn the_launch_road_refuses_paths_outside_the_applications_folders() {
        let base =
            std::env::temp_dir().join(format!("macksie-launcher-gate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let inside = base.join("ok.desktop");
        std::fs::write(&inside, "[Desktop Entry]\nType=Application\nName=Ok\n").unwrap();
        let outside = std::env::temp_dir().join("not-an-app.desktop");
        std::fs::write(&outside, "x").unwrap();
        assert!(launchable_path(&inside, std::slice::from_ref(&base)));
        assert!(!launchable_path(&outside, std::slice::from_ref(&base)));
        assert!(!launchable_path(
            Path::new("/etc/passwd"),
            std::slice::from_ref(&base)
        ));
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_file(&outside);
    }
}
