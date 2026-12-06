use crate::project::Project;
use std::process::Command;

pub fn print(_project: &Project) {
    let health = api("/api/v1/health");
    let identity = api("/api/v1/identity");
    let device = api("/api/v1/device");
    let network = api("/api/v1/network");
    let trusted = api("/api/v1/trusted-devices");
    let messages = api("/api/v1/messages");
    let ballots = api("/api/v1/governance/ballots");
    let com_keys = api("/api/v1/com/key");

    println!("\x1b[38;5;220m\x1b[1m");
    println!("  ╔══════════════════════════════════════════════════╗");
    println!("  ║               MACKSIE CORE DASHBOARD             ║");
    println!("  ╚══════════════════════════════════════════════════╝");
    println!("\x1b[0m");

    // Health
    let status = field(&health, "status").unwrap_or("unknown");
    let status_color = if status == "ok" { "\x1b[38;5;82m" } else { "\x1b[38;5;196m" };
    println!("  \x1b[38;5;245mHealth:\x1b[0m     {status_color}{}\x1b[0m", status.to_uppercase());

    // Identity
    if let Some(id) = field(&identity, "identity") {
        let name = field(&identity, "display_name").unwrap_or(id);
        println!("  \x1b[38;5;245mIdentity:\x1b[0m   \x1b[38;5;220m{}\x1b[0m", id);
        println!("  \x1b[38;5;245mName:\x1b[0m       \x1b[1m{}\x1b[0m", name);
    }

    // Device
    if let Some(dn) = field(&device, "device_name") {
        let dt = field(&device, "device_type").unwrap_or("?");
        println!("  \x1b[38;5;245mDevice:\x1b[0m     {} \x1b[38;5;240m({})\x1b[0m", dn, dt);
    }

    // Network
    if let Some(lan) = field(&network, "lan_url") {
        println!("  \x1b[38;5;245mNetwork:\x1b[0m    \x1b[38;5;117m{}\x1b[0m", lan);
    }
    let local_url = field(&network, "local_url").unwrap_or("http://127.0.0.1:7331");
    println!("  \x1b[38;5;245mDashboard:\x1b[0m  \x1b[38;5;117m{}\x1b[0m", local_url);

    // Com keys
    let key_count = count_items(&com_keys);
    println!("  \x1b[38;5;245mE2EE Keys:\x1b[0m   {} published", key_count);

    // Trusted devices
    let device_count = count_items(&trusted);
    println!("  \x1b[38;5;245mTrusted:\x1b[0m     {} device(s)", device_count);

    // Messages
    let msg_count = count_items(&messages);
    let msg_color = if msg_count > 0 { "\x1b[38;5;82m" } else { "\x1b[38;5;240m" };
    println!("  \x1b[38;5;245mMessages:\x1b[0m    {}{}\x1b[0m", msg_color, msg_count);

    // Governance
    let ballot_count = count_items(&ballots);
    println!("  \x1b[38;5;245mBallots:\x1b[0m     {}", ballot_count);

    println!();
    println!("  \x1b[38;5;240m──────────────────────────────────────────\x1b[0m");

    // Recent messages
    if let Some(msgs) = parse_array(&messages) {
        let e2ee: Vec<&str> = msgs.iter()
            .filter(|m| m.contains("\"content_type\":\"application/vnd.macksie.e2ee\""))
            .copied()
            .collect();
        println!();
        println!("  \x1b[38;5;220mMessages ({})\x1b[0m", msgs.len());
        for msg in msgs.iter().rev().take(5) {
            let body = field(msg, "body").unwrap_or("?").to_string();
            let from = field(msg, "identity").unwrap_or("?").to_string();
            let ct = field(msg, "content_type").unwrap_or("text/plain").to_string();
            let icon = if ct == "application/vnd.macksie.e2ee" {
                "\x1b[38;5;220m🔒\x1b[0m"
            } else {
                "\x1b[38;5;240m💬\x1b[0m"
            };
            let preview = if body.len() > 60 { format!("{}…", &body[..60]) } else { body.clone() };
            println!("    {icon} \x1b[1m{:<30}\x1b[0m {}", from, preview);
        }
        if !e2ee.is_empty() {
            println!("  \x1b[38;5;220m  {} encrypted message(s)\x1b[0m", e2ee.len());
        }
    }

    // Com keys detail
    if let Some(keys) = parse_array(&com_keys) {
        println!();
        println!("  \x1b[38;5;220mExchange Keys\x1b[0m");
        for key in keys.iter().take(5) {
            let who = field(key, "identity").unwrap_or("?").to_string();
            let dev = field(key, "device_name").unwrap_or("").to_string();
            println!("    \x1b[38;5;117m{}\x1b[0m \x1b[38;5;240m{}\x1b[0m", who, dev);
        }
    }

    // Governance
    if let Some(bls) = parse_array(&ballots) {
        println!();
        println!("  \x1b[38;5;220mActive Ballots\x1b[0m");
        for b in bls.iter().take(3) {
            let title = field(b, "title").unwrap_or("?").to_string();
            let status = field(b, "status").unwrap_or("?").to_string();
            let sc = if status == "open" { "\x1b[38;5;82m" } else { "\x1b[38;5;240m" };
            println!("    {}{}\x1b[0m \x1b[38;5;240m{}\x1b[0m", sc, status.to_uppercase(), title);
        }
    }

    println!();
    println!("  \x1b[38;5;240m──────────────────────────────────────────\x1b[0m");
    println!("  \x1b[38;5;245mUsage:\x1b[0m  \x1b[38;5;117mdame say \"your goal\"\x1b[0m");
    println!("  \x1b[38;5;245m       \x1b[0m  \x1b[38;5;117mdame dashboard\x1b[0m");
    println!();
}

fn api(path: &str) -> String {
    let output = Command::new("curl")
        .arg("-sf")
        .arg(format!("http://127.0.0.1:7331{path}"))
        .output()
        .ok();

    match output {
        Some(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).to_string(),
        _ => String::new(),
    }
}

fn field<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let pattern = format!("\"{key}\":\"");
    let start = json.find(&pattern)?;
    let value_start = start + pattern.len();
    let end = json[value_start..].find('"')?;
    Some(&json[value_start..value_start + end])
}

fn count_items(json: &str) -> usize {
    if json.is_empty() { return 0; }
    let trimmed = json.trim();
    if trimmed == "[]" || trimmed == "null" { return 0; }
    trimmed.bytes().filter(|&b| b == b'{').count()
}

fn parse_array(json: &str) -> Option<Vec<&str>> {
    if json.is_empty() { return None; }
    let trimmed = json.trim();
    if !trimmed.starts_with('[') || trimmed == "[]" { return None; }

    let mut items = Vec::new();
    let mut depth = 0;
    let mut start = 1;

    for (i, byte) in trimmed.bytes().enumerate() {
        match byte {
            b'{' if depth == 0 => start = i,
            b'{' => depth += 1,
            b'}' => {
                if depth == 0 {
                    items.push(&trimmed[start..=i]);
                } else {
                    depth -= 1;
                }
            }
            _ => {}
        }
    }
    Some(items)
}
