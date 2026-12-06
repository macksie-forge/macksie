use crate::project::Project;
use std::{
    env, fs,
    io::{self, IsTerminal, Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
};

pub fn create(project: &Project, source: &str) -> Result<PathBuf, String> {
    let response = read_response()?;
    let home = env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    let base = PathBuf::from(home).join(".macksie");

    fs::create_dir_all(base.join("conversations"))
        .map_err(|error| format!("cannot create conversation directory: {error}"))?;
    fs::create_dir_all(base.join("prompts"))
        .map_err(|error| format!("cannot create prompt directory: {error}"))?;

    fs::write(base.join("conversations/last-ai-response.txt"), &response)
        .map_err(|error| format!("cannot save AI response: {error}"))?;

    let original = fs::read_to_string(base.join("prompts/dame-last-prompt.txt"))
        .unwrap_or_else(|_| "Original Dame request unavailable.".into());

    let prompt = format!(
        r#"BEGIN DAME RELAY PROMPT

AI target: ChatGPT
Response source: {source}

You are the senior coordinator for the Macksie project.

ORIGINAL DAME REQUEST
{original}

RESPONSE FROM {source_upper}
{response}

CURRENT REPOSITORY
- Role: {role}
- Path: {path}
- Commit: {commit}
- Working-tree entries: {changes}
- Protected profile: {protected}

YOUR TASK
- Review the response for correctness, safety, and relevance.
- Preserve all existing uncommitted work.
- Do not modify web/maxwell-profile unless explicitly required.
- Convert the useful parts into the next safe Macksie milestone.
- Do not commit, push, deploy, update, delete, or restart anything unless the request requires it.
- Return one short milestone description and one paste-ready terminal block.
- Save terminal output to /tmp/macksie-last-output.txt and copy it with wl-copy when available.
- Avoid unnecessary explanation.

END DAME RELAY PROMPT
"#,
        source_upper = source.to_uppercase(),
        role = project.role_name(),
        path = project.root.display(),
        commit = project.git(&["log", "-1", "--oneline"]),
        changes = project
            .git(&["status", "--short"])
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count(),
        protected = if project
            .git(&["status", "--short", "--", "web/maxwell-profile"])
            .trim()
            .is_empty()
        {
            "SAFE"
        } else {
            "ATTENTION"
        },
    );

    let path = base.join("prompts/dame-relay-prompt.txt");
    fs::write(&path, &prompt).map_err(|error| format!("cannot save relay prompt: {error}"))?;

    print!("{prompt}");
    println!("Saved to: {}", path.display());

    if copy_to_clipboard(&prompt) {
        println!("Relay prompt copied. Paste it into ChatGPT.");
    } else {
        println!("Clipboard unavailable. Open the saved relay prompt.");
    }

    Ok(path)
}

fn read_response() -> Result<String, String> {
    if let Ok(response) = env::var("DAME_RESPONSE") {
        if !response.trim().is_empty() {
            return Ok(response);
        }
    }

    if let Ok(output) = Command::new("wl-paste").arg("--no-newline").output() {
        let text = String::from_utf8_lossy(&output.stdout).to_string();

        if output.status.success() && !text.trim().is_empty() {
            return Ok(text);
        }
    }

    if io::stdin().is_terminal() {
        return Err("Copy the AI response, then run: dame relay claude".into());
    }

    let mut text = String::new();
    io::stdin()
        .read_to_string(&mut text)
        .map_err(|error| format!("cannot read response: {error}"))?;

    if text.trim().is_empty() {
        Err("The AI response was empty.".into())
    } else {
        Ok(text)
    }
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

    stdin.write_all(text.as_bytes()).is_ok() && child.wait().is_ok_and(|status| status.success())
}
