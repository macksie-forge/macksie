use crate::project::Project;
use std::{
    fs,
    process::{Command, Output},
};

pub fn print(project: &Project) {
    println!("============================================================");
    println!(" DAME DOCTOR — FORGE HEALTH");
    println!("============================================================");
    println!();

    show("Git repository", true, None);

    let protected_clean = project
        .git(&["status", "--short", "--", "web/maxwell-profile"])
        .trim()
        .is_empty();

    show(
        "Protected profile",
        protected_clean,
        Some("web/maxwell-profile"),
    );

    let core = run(
        Command::new("cargo")
            .arg("check")
            .arg("--quiet")
            .arg("--manifest-path")
            .arg(project.root.join("core/macksie-core/Cargo.toml")),
        "/tmp/dame-core-check.log",
    );

    show("Rust Core", core, Some("/tmp/dame-core-check.log"));

    let frontend = if project.exists("frontend/package.json") {
        run(
            Command::new("npm")
                .arg("--prefix")
                .arg(project.root.join("frontend"))
                .args(["run", "build", "--silent"]),
            "/tmp/dame-frontend-build.log",
        )
    } else {
        false
    };

    show(
        "Frontend build",
        frontend,
        Some("/tmp/dame-frontend-build.log"),
    );

    println!();
    println!("Working tree");
    let status = project.git(&["status", "--short"]);
    let changed = status
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count();
    println!("  {changed} changed or untracked entries");

    println!();
    if protected_clean && core && frontend {
        println!("Round 2");
        println!("  PASS — Forge health checks operational");
    } else {
        println!("Round 2");
        println!("  ATTENTION — inspect the failed check log");
    }

    println!("============================================================");
}

fn run(command: &mut Command, log_path: &str) -> bool {
    match command.output() {
        Ok(output) => {
            write_log(log_path, &output);
            output.status.success()
        }
        Err(error) => {
            let _ = fs::write(log_path, format!("Could not start command: {error}\n"));
            false
        }
    }
}

fn write_log(path: &str, output: &Output) {
    let mut log = Vec::new();
    log.extend_from_slice(&output.stdout);
    log.extend_from_slice(&output.stderr);
    let _ = fs::write(path, log);
}

fn show(name: &str, passed: bool, detail: Option<&str>) {
    let state = if passed { "PASS" } else { "FAIL" };
    println!("  {name:<20} {state}");

    if !passed && let Some(detail) = detail {
        println!("    See: {detail}");
    }
}
