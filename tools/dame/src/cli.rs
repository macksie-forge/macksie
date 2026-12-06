#[derive(Debug, PartialEq)]
pub enum Command {
    Report,
    Doctor,
    Inventory,
    Status,
    Next,
    Build,
    Context,
    Release,
    Dashboard,
    Ask { provider: String, goal: String },
    Say { message: String },
    Relay { source: String },
    Flow,
    Help,
    Version,
}

pub fn parse(args: &[String]) -> Result<Command, String> {
    let Some(first) = args.first() else {
        return Ok(Command::Report);
    };

    match first.as_str() {
        "report" => Ok(Command::Report),
        "doctor" => Ok(Command::Doctor),
        "inventory" => Ok(Command::Inventory),
        "status" => Ok(Command::Status),
        "next" => Ok(Command::Next),
        "build" => Ok(Command::Build),
        "context" => Ok(Command::Context),
        "release" => Ok(Command::Release),
        "ask" => parse_ask(&args[1..]),
        "say" | "talk" => parse_say(&args[1..]),
        "relay" => Ok(Command::Relay {
            source: args.get(1).cloned().unwrap_or_else(|| "ai".into()),
        }),
        "dashboard" | "dash" | "statusboard" => Ok(Command::Dashboard),
        "flow" => Ok(Command::Flow),
        "help" | "-h" | "--help" => Ok(Command::Help),
        "version" | "-V" | "--version" => Ok(Command::Version),
        value => Err(format!("Unknown Dame command: {value}")),
    }
}

fn parse_ask(args: &[String]) -> Result<Command, String> {
    if args.is_empty() {
        return Err("Usage: dame ask [chatgpt|claude|ollama] \"goal\"".into());
    }

    let first = args[0].to_ascii_lowercase();
    let recognized = matches!(first.as_str(), "chatgpt" | "claude" | "ollama" | "local");

    let (provider, goal_parts) = if recognized {
        if args.len() < 2 {
            return Err("Tell Dame what the selected AI should do.".into());
        }

        (first, &args[1..])
    } else {
        ("chatgpt".into(), args)
    };

    Ok(Command::Ask {
        provider,
        goal: goal_parts.join(" "),
    })
}

fn parse_say(args: &[String]) -> Result<Command, String> {
    if args.is_empty() {
        return Err("Usage: dame say \"what you want to accomplish\"".into());
    }

    Ok(Command::Say {
        message: args.join(" "),
    })
}

pub fn help() -> &'static str {
    "Dame commands:\n\
     dame say \"build the Drive app\"\n\
     dame say \"ask Claude to review the server\"\n\
     dame relay claude\n\
     dame dashboard\n\
     dame flow\n\
     dame report\n\
     dame doctor\n\
     dame inventory\n\
     dame status\n\
     dame next\n\
     dame build\n\
     dame context\n\
     dame release\n\
     dame help\n\
     dame version\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_report() {
        assert_eq!(parse(&[]).unwrap(), Command::Report);
    }

    #[test]
    fn creates_natural_request() {
        assert_eq!(
            parse(&["say".into(), "build".into(), "Drive".into()]).unwrap(),
            Command::Say {
                message: "build Drive".into(),
            }
        );
    }

    #[test]
    fn creates_claude_relay() {
        assert_eq!(
            parse(&["relay".into(), "claude".into()]).unwrap(),
            Command::Relay {
                source: "claude".into(),
            }
        );
    }

    #[test]
    fn recognizes_flow() {
        assert_eq!(parse(&["flow".into()]).unwrap(), Command::Flow);
    }

    #[test]
    fn recognizes_dashboard_and_its_aliases() {
        for alias in ["dashboard", "dash", "statusboard"] {
            assert_eq!(parse(&[alias.into()]).unwrap(), Command::Dashboard);
        }
    }

    #[test]
    fn rejects_unknown_commands() {
        assert!(parse(&["unknown".into()]).is_err());
    }
}
