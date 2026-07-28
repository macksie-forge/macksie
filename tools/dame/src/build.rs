use crate::project::Project;
use std::{
    fs,
    process::{Command, Output},
};

pub fn run(project: &Project) -> bool {
    println!("============================================================");
    println!(" DAME BUILD — UNIFIED FORGE VALIDATION");
    println!("============================================================");
    println!();

    let protected = project
        .git(&["status", "--short", "--", "web/maxwell-profile"])
        .trim()
        .is_empty();

    let checks = [
        ("Protected profile", protected, None),
        (
            "Dame format",
            execute(
                Command::new("cargo")
                    .args(["fmt", "--manifest-path"])
                    .arg(project.root.join("tools/dame/Cargo.toml"))
                    .arg("--check"),
                "/tmp/dame-build-dame-format.log",
            ),
            Some("/tmp/dame-build-dame-format.log"),
        ),
        (
            "Dame check",
            execute(
                Command::new("cargo")
                    .args(["check", "--quiet", "--manifest-path"])
                    .arg(project.root.join("tools/dame/Cargo.toml")),
                "/tmp/dame-build-dame-check.log",
            ),
            Some("/tmp/dame-build-dame-check.log"),
        ),
        (
            "Dame tests",
            execute(
                Command::new("cargo")
                    .args(["test", "--quiet", "--manifest-path"])
                    .arg(project.root.join("tools/dame/Cargo.toml")),
                "/tmp/dame-build-dame-tests.log",
            ),
            Some("/tmp/dame-build-dame-tests.log"),
        ),
        (
            "Core format",
            execute(
                Command::new("cargo")
                    .args(["fmt", "--manifest-path"])
                    .arg(project.root.join("core/Cargo.toml"))
                    .arg("--check"),
                "/tmp/dame-build-core-format.log",
            ),
            Some("/tmp/dame-build-core-format.log"),
        ),
        (
            "Core check",
            execute(
                Command::new("cargo")
                    .args(["check", "--quiet", "--manifest-path"])
                    .arg(project.root.join("core/Cargo.toml")),
                "/tmp/dame-build-core-check.log",
            ),
            Some("/tmp/dame-build-core-check.log"),
        ),
        (
            "Core tests",
            execute(
                Command::new("cargo")
                    .args(["test", "--quiet", "--manifest-path"])
                    .arg(project.root.join("core/Cargo.toml")),
                "/tmp/dame-build-core-tests.log",
            ),
            Some("/tmp/dame-build-core-tests.log"),
        ),
        (
            "Frontend build",
            execute(
                Command::new("npm")
                    .arg("--prefix")
                    .arg(project.root.join("frontend"))
                    .args(["run", "build", "--silent"]),
                "/tmp/dame-build-frontend.log",
            ),
            Some("/tmp/dame-build-frontend.log"),
        ),
    ];

    let mut passed = true;

    for (name, success, log) in checks {
        println!("  {name:<22} {}", if success { "PASS" } else { "FAIL" });

        if !success {
            passed = false;

            if let Some(log) = log {
                println!("    See: {log}");
            }
        }
    }

    println!();
    println!("Round 6");

    if passed {
        println!("  PASS — unified Forge build operational");
    } else {
        println!("  ATTENTION — one or more Forge checks failed");
    }

    println!("============================================================");

    passed
}

fn execute(command: &mut Command, log_path: &str) -> bool {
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
