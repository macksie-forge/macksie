use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Forge,
    Castle,
}

pub struct Project {
    pub root: PathBuf,
    role: Role,
}

impl Project {
    pub fn discover() -> Result<Self, String> {
        if let Ok(path) = env::var("MACKSIE_ROOT") {
            if let Some(project) = Self::from_path(PathBuf::from(path)) {
                return Ok(project);
            }
        }

        let current =
            env::current_dir().map_err(|error| format!("cannot read directory: {error}"))?;

        if let Some(root) = Self::git_root(&current) {
            if let Some(project) = Self::from_path(root) {
                return Ok(project);
            }
        }

        if let Ok(home) = env::var("HOME") {
            let home = PathBuf::from(home);

            for path in [home.join("macksie"), home.join("git/macksie.git")] {
                if let Some(project) = Self::from_path(path) {
                    return Ok(project);
                }
            }
        }

        Err("Could not find a Macksie Forge or Castle.".into())
    }

    pub fn is_forge(&self) -> bool {
        self.role == Role::Forge
    }

    pub fn role_name(&self) -> &'static str {
        match self.role {
            Role::Forge => "Forge — development workstation",
            Role::Castle => "Castle — central Git server",
        }
    }

    pub fn git(&self, args: &[&str]) -> String {
        let mut command = Command::new("git");

        if self.is_forge() {
            command.arg("-C").arg(&self.root);
        } else {
            command.arg("--git-dir").arg(&self.root);
        }

        command
            .args(args)
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
            .unwrap_or_else(|| "unavailable".into())
    }

    pub fn exists(&self, path: &str) -> bool {
        self.is_forge() && self.root.join(path).exists()
    }

    fn from_path(root: PathBuf) -> Option<Self> {
        if root.join(".git").exists() && root.join("core").exists() && root.join("web").exists() {
            Some(Self {
                root,
                role: Role::Forge,
            })
        } else if root.join("HEAD").is_file()
            && root.join("objects").is_dir()
            && root.join("refs").is_dir()
        {
            Some(Self {
                root,
                role: Role::Castle,
            })
        } else {
            None
        }
    }

    fn git_root(start: &Path) -> Option<PathBuf> {
        let output = Command::new("git")
            .arg("-C")
            .arg(start)
            .args(["rev-parse", "--show-toplevel"])
            .output()
            .ok()?;

        output
            .status
            .success()
            .then(|| PathBuf::from(String::from_utf8_lossy(&output.stdout).trim()))
    }
}
