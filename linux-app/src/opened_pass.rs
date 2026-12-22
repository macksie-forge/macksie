//! The pass the app was started with: opening a `.macksie-pass`
//! file with Macksie, or a `macksie://pass#…` link. The shell only
//! hands the text on; the window reads it and asks before using it.

use std::sync::atomic::{AtomicBool, Ordering};

/// A pass is under 1 KB; anything much bigger is not one.
const PASS_MAX_BYTES: u64 = 4096;

static HANDED_OVER: AtomicBool = AtomicBool::new(false);

fn pass_from_args(args: impl Iterator<Item = String>) -> Option<String> {
    for arg in args {
        if arg.starts_with("macksie://pass#") {
            return (arg.len() as u64 <= PASS_MAX_BYTES * 2).then_some(arg);
        }
        let path = std::path::Path::new(arg.strip_prefix("file://").unwrap_or(&arg));
        if path.extension().is_none_or(|ext| ext != "macksie-pass") {
            continue;
        }
        let meta = std::fs::metadata(path).ok()?;
        if !meta.is_file() || meta.len() > PASS_MAX_BYTES {
            return None;
        }
        return std::fs::read_to_string(path).ok();
    }
    None
}

/// Once per run, so a reloaded window does not ask again.
#[tauri::command]
pub fn opened_pass() -> Option<String> {
    if HANDED_OVER.swap(true, Ordering::SeqCst) {
        return None;
    }
    pass_from_args(std::env::args().skip(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> impl Iterator<Item = String> {
        list.iter()
            .map(|arg| arg.to_string())
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[test]
    fn a_pass_file_or_link_is_handed_on_and_nothing_else() {
        let dir = std::env::temp_dir().join(format!("macksie-pass-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let pass = dir.join("bo.macksie-pass");
        std::fs::write(&pass, "{\"v\":1}").expect("write");
        let other = dir.join("notes.txt");
        std::fs::write(&other, "secret").expect("write");
        let big = dir.join("big.macksie-pass");
        std::fs::write(&big, vec![b'x'; PASS_MAX_BYTES as usize + 1]).expect("write");

        let path = pass.to_string_lossy().to_string();
        assert_eq!(pass_from_args(args(&[&path])).as_deref(), Some("{\"v\":1}"));
        assert_eq!(
            pass_from_args(args(&["--flag", "macksie://pass#abc"])).as_deref(),
            Some("macksie://pass#abc")
        );
        assert_eq!(pass_from_args(args(&[&other.to_string_lossy()])), None);
        assert_eq!(pass_from_args(args(&[&big.to_string_lossy()])), None);
        assert_eq!(pass_from_args(args(&[])), None);
        std::fs::remove_dir_all(&dir).ok();
    }
}
