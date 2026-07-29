use crate::project::Project;
use std::{
    env,
    fmt::Write as FmtWrite,
    fs,
    io::Write as IoWrite,
    path::PathBuf,
    process::{Command, Stdio},
};

pub fn create(project: &Project, provider: &str, goal: &str) -> Result<PathBuf, String> {
    let provider_name = match provider {
        "claude" => "Claude",
        "ollama" | "local" => "Local Ollama AI",
        _ => "ChatGPT",
    };

    let status = project.git(&["status", "--short"]);
    let changes: Vec<&str> = status
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();

    let protected = if project.is_forge() {
        project
            .git(&["status", "--short", "--", "web/maxwell-profile"])
            .trim()
            .is_empty()
    } else {
        true
    };

    let mut prompt = String::new();

    writeln!(prompt, "BEGIN DAME PROMPT").unwrap();
    writeln!(prompt).unwrap();
    writeln!(prompt, "AI target: {provider_name}").unwrap();
    writeln!(prompt).unwrap();
    writeln!(
        prompt,
        "You are helping Maxwell develop and operate the Macksie platform."
    )
    .unwrap();
    writeln!(prompt).unwrap();

    writeln!(prompt, "REQUESTED GOAL").unwrap();
    writeln!(prompt, "{goal}").unwrap();
    writeln!(prompt).unwrap();

    writeln!(prompt, "CURRENT ENVIRONMENT").unwrap();
    writeln!(prompt, "- Role: {}", project.role_name()).unwrap();
    writeln!(prompt, "- Repository: {}", project.root.display()).unwrap();
    writeln!(
        prompt,
        "- Branch: {}",
        project.git(&["branch", "--show-current"])
    )
    .unwrap();
    writeln!(
        prompt,
        "- Commit: {}",
        project.git(&["log", "-1", "--oneline"])
    )
    .unwrap();
    writeln!(prompt, "- Working-tree entries: {}", changes.len()).unwrap();
    writeln!(
        prompt,
        "- Protected profile: {}",
        if protected { "SAFE" } else { "ATTENTION" }
    )
    .unwrap();

    if project.is_forge() {
        writeln!(
            prompt,
            "- Rust Core: {}",
            state(project.exists("core/macksie-core/Cargo.toml"))
        )
        .unwrap();
        writeln!(
            prompt,
            "- Frontend: {}",
            state(project.exists("frontend/package.json"))
        )
        .unwrap();
        writeln!(
            prompt,
            "- Website: {}",
            state(project.exists("web/index.html"))
        )
        .unwrap();
        writeln!(prompt, "- Plugins: {}", state(project.exists("plugins"))).unwrap();
    }

    if !changes.is_empty() {
        writeln!(prompt).unwrap();
        writeln!(prompt, "UNCOMMITTED PATHS").unwrap();

        for change in changes.iter().take(20) {
            writeln!(prompt, "- {change}").unwrap();
        }

        if changes.len() > 20 {
            writeln!(prompt, "- ...and {} more", changes.len() - 20).unwrap();
        }
    }

    writeln!(prompt).unwrap();
    writeln!(prompt, "OPERATING RULES").unwrap();
    writeln!(prompt, "- Preserve all existing uncommitted work.").unwrap();
    writeln!(
        prompt,
        "- Do not modify web/maxwell-profile unless the requested goal explicitly requires it."
    )
    .unwrap();
    writeln!(
        prompt,
        "- Inspect before changing, deleting, updating, or restarting anything."
    )
    .unwrap();
    writeln!(prompt, "- Prefer open-source and self-hosted solutions.").unwrap();
    writeln!(
        prompt,
        "- Do not commit, tag, push, or deploy unless explicitly requested."
    )
    .unwrap();
    writeln!(
        prompt,
        "- Make terminal output easy to return by saving it to /tmp/macksie-last-output.txt and copying it with wl-copy when available."
    )
    .unwrap();
    writeln!(
        prompt,
        "- Ask one concise question only when a missing answer creates genuine risk."
    )
    .unwrap();

    writeln!(prompt).unwrap();
    writeln!(prompt, "RESPONSE FORMAT").unwrap();
    writeln!(prompt, "1. One short description of the milestone.").unwrap();
    writeln!(prompt, "2. One safe, paste-ready terminal command block.").unwrap();
    writeln!(prompt, "3. No unnecessary explanation.").unwrap();
    writeln!(prompt).unwrap();
    writeln!(prompt, "END DAME PROMPT").unwrap();

    let home = env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    let directory = PathBuf::from(home).join(".macksie/prompts");
    fs::create_dir_all(&directory)
        .map_err(|error| format!("cannot create prompt directory: {error}"))?;

    let path = directory.join("dame-last-prompt.txt");
    fs::write(&path, &prompt).map_err(|error| format!("cannot save prompt: {error}"))?;

    let copied = copy_to_clipboard(&prompt);

    print!("{prompt}");
    println!();
    println!("Saved to: {}", path.display());

    if copied {
        println!("Prompt copied. Paste it into {provider_name}.");
    } else {
        println!("Clipboard unavailable. Open the saved prompt.");
    }

    Ok(path)
}

fn state(found: bool) -> &'static str {
    if found { "detected" } else { "missing" }
}

fn copy_to_clipboard(text: &str) -> bool {
    if env::var_os("DAME_NO_CLIPBOARD").is_some() {
        return false;
    }

    let Ok(mut child) = Command::new("wl-copy")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };

    let Some(mut stdin) = child.stdin.take() else {
        return false;
    };

    if stdin.write_all(text.as_bytes()).is_err() {
        return false;
    }

    drop(stdin);
    child.wait().is_ok_and(|status| status.success())
}
