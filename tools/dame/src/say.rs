use crate::{ask, project::Project};
use std::path::PathBuf;

pub fn create(project: &Project, message: &str) -> Result<PathBuf, String> {
    let (provider, goal) = route(message);
    ask::create(project, &provider, &goal)
}

fn route(message: &str) -> (String, String) {
    let lower = message.to_ascii_lowercase();

    let provider = if lower.contains("claude") {
        "claude"
    } else if lower.contains("ollama") || lower.contains("local ai") {
        "ollama"
    } else {
        "chatgpt"
    };

    let prefixes = [
        "hey dame, let's ask claude to",
        "hey dame, lets ask claude to",
        "hey dame, ask claude to",
        "let's ask claude to",
        "lets ask claude to",
        "ask claude to",
        "hey dame, let's ask chatgpt to",
        "hey dame, lets ask chatgpt to",
        "hey dame, ask chatgpt to",
        "let's ask chatgpt to",
        "lets ask chatgpt to",
        "ask chatgpt to",
        "hey dame, let's ask ollama to",
        "hey dame, lets ask ollama to",
        "hey dame, ask ollama to",
        "let's ask ollama to",
        "lets ask ollama to",
        "ask ollama to",
        "hey dame,",
        "hey dame",
        "dame,",
    ];

    let mut goal = message.trim().to_string();

    for prefix in prefixes {
        if let Some(cleaned) = strip_prefix_case_insensitive(&goal, prefix) {
            goal = cleaned;
            break;
        }
    }

    if goal.trim().is_empty() {
        goal = message.trim().to_string();
    }

    (provider.into(), goal)
}

fn strip_prefix_case_insensitive(text: &str, prefix: &str) -> Option<String> {
    let trimmed = text.trim_start();
    let lower = trimmed.to_ascii_lowercase();

    if lower.starts_with(prefix) {
        Some(
            trimmed[prefix.len()..]
                .trim_start_matches(|character: char| {
                    character.is_whitespace() || character == ',' || character == ':'
                })
                .to_string(),
        )
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::route;

    #[test]
    fn routes_claude_conversation() {
        let (provider, goal) = route("Hey Dame, let's ask Claude to review the server");

        assert_eq!(provider, "claude");
        assert_eq!(goal, "review the server");
    }

    #[test]
    fn defaults_to_chatgpt() {
        let (provider, goal) = route("Build the Drive app");

        assert_eq!(provider, "chatgpt");
        assert_eq!(goal, "Build the Drive app");
    }

    #[test]
    fn routes_local_ai() {
        let (provider, goal) = route("Ask Ollama to inspect Rust warnings");

        assert_eq!(provider, "ollama");
        assert_eq!(goal, "inspect Rust warnings");
    }
}
