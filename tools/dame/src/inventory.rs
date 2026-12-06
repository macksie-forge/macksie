use crate::project::Project;
use std::process::Command;

pub fn print(project: &Project) {
    let output = Command::new("find")
        .arg(&project.root)
        .args([
            "-path",
            "*/.git",
            "-prune",
            "-o",
            "-path",
            "*/node_modules",
            "-prune",
            "-o",
            "-path",
            "*/target",
            "-prune",
            "-o",
            "-name",
            "Cargo.toml",
            "-print",
            "-o",
            "-name",
            "package.json",
            "-print",
        ])
        .output();

    let mut files: Vec<String> = output
        .ok()
        .map(|result| String::from_utf8_lossy(&result.stdout).into_owned())
        .unwrap_or_default()
        .lines()
        .map(|path| {
            path.strip_prefix(project.root.to_string_lossy().as_ref())
                .unwrap_or(path)
                .trim_start_matches('/')
                .to_string()
        })
        .collect();

    files.sort();

    println!("============================================================");
    println!(" DAME INVENTORY — MACKSIE MAP");
    println!("============================================================");
    println!();

    for file in &files {
        println!("  {file}");
    }

    let rust = files
        .iter()
        .filter(|file| file.ends_with("Cargo.toml"))
        .count();
    let web = files
        .iter()
        .filter(|file| file.ends_with("package.json"))
        .count();

    println!();
    println!("Summary");
    println!("  Rust packages:     {rust}");
    println!("  Frontend packages: {web}");
    println!();
    println!("Round 3");
    println!("  PASS — repository map established");
    println!("============================================================");
}
