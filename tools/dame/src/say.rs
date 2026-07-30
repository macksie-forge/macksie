use crate::project::Project;
use std::{
    env,
    path::PathBuf,
    process::{Command, Stdio},
};

pub fn create(project: &Project, message: &str) -> Result<PathBuf, String> {
    let macksie_root = env::var("MACKSIE_ROOT")
        .unwrap_or_else(|_| project.root.to_string_lossy().to_string());

    let mut child = Command::new("python3")
        .arg("-m")
        .arg("dame")
        .arg(message)
        .env("MACKSIE_ROOT", &macksie_root)
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| format!("Failed to launch Dame AI coordinator: {e}"))?;

    let status = child
        .wait()
        .map_err(|e| format!("Dame AI coordinator failed: {e}"))?;

    if !status.success() {
        let code = status.code().unwrap_or(-1);
        return Err(format!("Dame AI coordinator exited with code {code}"));
    }

    Ok(project.root.join("dame"))
}
