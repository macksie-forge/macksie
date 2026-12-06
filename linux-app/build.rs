fn main() {
    if std::env::var("PROFILE").as_deref() == Ok("release")
        && !std::path::Path::new("dist/ui/index.html").is_file()
    {
        panic!(
            "Desktop Ward assets are missing. Run npm --prefix ../frontend ci and npm --prefix ../frontend run build:desktop before a release build."
        );
    }
    tauri_build::build()
}
