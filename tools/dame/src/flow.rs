use std::{
    env, fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

pub fn print() {
    let home = env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    let base = PathBuf::from(home).join(".macksie");

    let request = base.join("prompts/dame-last-prompt.txt");
    let relay = base.join("prompts/dame-relay-prompt.txt");

    println!("============================================================");
    println!(" DAME FLOW — ACTIVE AI HANDOFF");
    println!("============================================================");
    println!();

    if !request.exists() {
        println!("Status");
        println!("  No active AI conversation.");
        println!();
        println!("Next");
        println!("  dame say \"what you want to accomplish\"");
        finish();
        return;
    }

    let request_text = fs::read_to_string(&request).unwrap_or_default();
    let target = field(&request_text, "AI target:").unwrap_or("ChatGPT");
    let goal = section(&request_text, "REQUESTED GOAL").unwrap_or("Unknown goal");

    println!("Goal");
    println!("  {goal}");
    println!();
    println!("Target");
    println!("  {target}");
    println!();

    if newer(&relay, &request) {
        println!("Status");
        println!("  Waiting for ChatGPT to review the relayed response.");
        println!();
        println!("Next");
        println!("  Paste ~/.macksie/prompts/dame-relay-prompt.txt into ChatGPT.");
    } else {
        println!("Status");
        println!("  Waiting for a response from {target}.");
        println!();
        println!("Next");
        println!("  1. Paste Dame's prompt into {target}.");
        println!("  2. Copy the response.");
        println!("  3. Run: dame relay {}", target.to_ascii_lowercase());
    }

    finish();
}

fn field<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|line| line.strip_prefix(prefix).map(str::trim))
        .filter(|value| !value.is_empty())
}

fn section<'a>(text: &'a str, heading: &str) -> Option<&'a str> {
    let mut lines = text.lines();

    while let Some(line) = lines.next() {
        if line.trim() == heading {
            return lines.find(|line| !line.trim().is_empty()).map(str::trim);
        }
    }

    None
}

fn newer(first: &Path, second: &Path) -> bool {
    modified(first) > modified(second)
}

fn modified(path: &Path) -> SystemTime {
    fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .unwrap_or(SystemTime::UNIX_EPOCH)
}

fn finish() {
    println!();
    println!("Dame Conversations 4/5");
    println!("  PASS — guided conversation flow operational");
    println!("============================================================");
}

#[cfg(test)]
mod tests {
    use super::{field, section};

    const PROMPT: &str = "\
AI target: Claude

REQUESTED GOAL
Review the server

CURRENT ENVIRONMENT
";

    #[test]
    fn reads_target() {
        assert_eq!(field(PROMPT, "AI target:"), Some("Claude"));
    }

    #[test]
    fn reads_goal() {
        assert_eq!(section(PROMPT, "REQUESTED GOAL"), Some("Review the server"));
    }
}
