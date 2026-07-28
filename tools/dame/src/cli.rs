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
    Help,
    Version,
}

pub fn parse(args: &[String]) -> Result<Command, String> {
    match args.first().map(String::as_str) {
        None | Some("report") => Ok(Command::Report),
        Some("doctor") => Ok(Command::Doctor),
        Some("inventory") => Ok(Command::Inventory),
        Some("status") => Ok(Command::Status),
        Some("next") => Ok(Command::Next),
        Some("build") => Ok(Command::Build),
        Some("context") => Ok(Command::Context),
        Some("release") => Ok(Command::Release),
        Some("help" | "-h" | "--help") => Ok(Command::Help),
        Some("version" | "-V" | "--version") => Ok(Command::Version),
        Some(value) => Err(format!("Unknown Dame command: {value}")),
    }
}

pub fn help() -> &'static str {
    "Dame commands:\n\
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
    fn recognizes_commands() {
        assert_eq!(parse(&["doctor".into()]).unwrap(), Command::Doctor);
        assert_eq!(parse(&["release".into()]).unwrap(), Command::Release);
    }

    #[test]
    fn rejects_unknown_commands() {
        assert!(parse(&["unknown".into()]).is_err());
    }
}
