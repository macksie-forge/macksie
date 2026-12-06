use crate::{build, project::Project};
use std::{env, fs, path::PathBuf, process::Command};

pub fn run(project: &Project) -> bool {
    if !project.is_forge() {
        eprintln!("Release packaging must run on the Forge.");
        return false;
    }

    if !build::run(project) {
        return false;
    }

    let manifest = project.root.join("tools/dame/Cargo.toml");
    let built = Command::new("cargo")
        .args(["build", "--release", "--manifest-path"])
        .arg(&manifest)
        .status()
        .is_ok_and(|status| status.success());

    if !built {
        eprintln!("Release build failed.");
        return false;
    }

    match package(project) {
        Ok((archive, checksum)) => {
            println!();
            println!("============================================================");
            println!(" DAME RELEASE CANDIDATE");
            println!("============================================================");
            println!("  Version:  {}", env!("CARGO_PKG_VERSION"));
            println!("  Package:  {}", archive.display());
            println!("  SHA-256:  {checksum}");
            println!();
            println!("Round 9");
            println!("  PASS — release candidate packaged");
            println!("============================================================");
            true
        }
        Err(error) => {
            eprintln!("Packaging failed: {error}");
            false
        }
    }
}

fn package(project: &Project) -> Result<(PathBuf, String), String> {
    let version = env!("CARGO_PKG_VERSION");
    let architecture = env::consts::ARCH;
    let name = format!("dame-v{version}-linux-{architecture}");
    let staging = PathBuf::from("/tmp").join(&name);
    let dist = project.root.join("dist");
    let archive = dist.join(format!("{name}.tar.gz"));

    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|error| error.to_string())?;
    fs::create_dir_all(&dist).map_err(|error| error.to_string())?;

    fs::copy(
        project.root.join("tools/dame/target/release/dame"),
        staging.join("dame"),
    )
    .map_err(|error| error.to_string())?;

    fs::copy(
        project.root.join("tools/dame/README.md"),
        staging.join("README.md"),
    )
    .map_err(|error| error.to_string())?;

    fs::write(
        staging.join("MANIFEST.txt"),
        format!("name=dame\nversion={version}\narchitecture={architecture}\n"),
    )
    .map_err(|error| error.to_string())?;

    let status = Command::new("tar")
        .args(["-czf"])
        .arg(&archive)
        .arg("-C")
        .arg("/tmp")
        .arg(&name)
        .status()
        .map_err(|error| error.to_string())?;

    if !status.success() {
        return Err("tar failed".into());
    }

    let output = Command::new("sha256sum")
        .arg(&archive)
        .output()
        .map_err(|error| error.to_string())?;

    let checksum = String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .next()
        .unwrap_or("unavailable")
        .to_string();

    fs::write(
        PathBuf::from(format!("{}.sha256", archive.display())),
        format!("{checksum}  {}\n", archive.display()),
    )
    .map_err(|error| error.to_string())?;

    let _ = fs::remove_dir_all(staging);

    Ok((archive, checksum))
}
