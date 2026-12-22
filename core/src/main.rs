use macksie_core::{backup, crypto, error::AppResult, federation::FederationClient, identity};
use std::{
    io::{self, Write},
    path::PathBuf,
    process::{Command, Stdio},
};
use zeroize::Zeroizing;

const BACKUP_PASSPHRASE_ENV: &str = "MACKSIE_BACKUP_PASSPHRASE";
const KEY_RECOVERY_PASSPHRASE_ENV: &str = "MACKSIE_KEY_RECOVERY_PASSPHRASE";

#[tokio::main]
async fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();

    // Tools that read the Core's state open its device key first, so they
    // can read sealed state (and keep what they write sealed). `keys` works
    // on the key file itself, and the server opens it in `start`.
    let tool = arguments.first().map(String::as_str);
    if matches!(
        tool,
        Some(
            "federate"
                | "backup"
                | "accounts"
                | "mail"
                | "member-backup"
                | "seeds"
                | "bank"
                | "split"
                | "nav"
                | "forge"
        )
    ) {
        if let Err(error) = macksie_core::open_state_for_tool(None) {
            eprintln!("Note: the device key did not open ({error}); sealed state cannot be read.");
        }
    }

    let result = match arguments.first().map(String::as_str) {
        Some("federate") => run_federate_command(&arguments[1..]).await,
        Some("backup") => run_backup_command(&arguments[1..]),
        Some("keys") => run_keys_command(&arguments[1..]),
        Some("accounts") => run_accounts_command(&arguments[1..]),
        Some("mail") => run_mail_command(&arguments[1..]),
        Some("member-backup") => run_member_backup_command(&arguments[1..]),
        Some("seeds") => run_seeds_command(&arguments[1..]),
        Some("bank") => run_bank_command(&arguments[1..]),
        Some("split") => run_split_command(&arguments[1..]),
        Some("nav") => run_nav_command(&arguments[1..]),
        Some("forge") => run_forge_command(&arguments[1..]),
        _ => run_standalone(&arguments).await,
    };

    if let Err(error) = result {
        eprintln!("Macksie Core failed: {error}");
        std::process::exit(1);
    }
}

/// A new file only its owner can read. An existing file is left
/// alone.
fn create_private_file(path: &std::path::Path) -> AppResult<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt as _;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| format!("Could not create {}: {error}", path.display()))
}

fn accounts_words(error: macksie_core::accounts::AccountsError) -> String {
    use macksie_core::accounts::AccountsError;
    match error {
        AccountsError::Policy(message)
        | AccountsError::Forbidden(message)
        | AccountsError::Internal(message) => message,
        AccountsError::Rejected => "Not accepted.".to_string(),
        AccountsError::Throttled {
            retry_after_seconds,
        } => {
            format!("Too many attempts. Wait {retry_after_seconds} seconds.")
        }
        AccountsError::Disabled => "This door is closed for now.".to_string(),
    }
}

fn run_accounts_command(arguments: &[String]) -> AppResult<()> {
    let store = macksie_core::accounts::load_accounts_store(None)?;
    let now = macksie_core::accounts::now_seconds();
    let name = arguments.get(1).map(String::as_str);
    let need_name = |usage: &str| -> AppResult<&str> { name.ok_or_else(|| usage.to_string()) };
    match arguments.first().map(String::as_str) {
        Some("seed") => {
            let name = need_name("Usage: macksie-core accounts seed <name>")?;
            if store.seed_account(name, now)? {
                let code = store.issue_code(name, now)?;
                println!("Account '{name}' seeded (pending activation).");
                println!("Activation code - single-use, expires in 72 h, hand it over in person:");
                println!("{code}");
            } else {
                println!("Account '{name}' already exists; nothing seeded.");
            }
            Ok(())
        }
        Some("issue-code") => {
            let name = need_name("Usage: macksie-core accounts issue-code <name>")?;
            let code = store.issue_code(name, now)?;
            println!("Fresh activation code for '{name}' - single-use, expires in 72 h:");
            println!("{code}");
            Ok(())
        }
        Some("reset") => {
            let name = need_name("Usage: macksie-core accounts reset <name>")?;
            let code = store.reset_account(name, now)?;
            println!("Account '{name}' reset: sessions revoked, password wiped, pending activation.");
            println!("Fresh activation code - single-use, expires in 72 h:");
            println!("{code}");
            Ok(())
        }
        Some("pass") => {
            let name = need_name("Usage: macksie-core accounts pass <name> [--out <file>]")?;
            let out = match (arguments.get(2).map(String::as_str), arguments.get(3)) {
                (Some("--out"), Some(path)) => std::path::PathBuf::from(path),
                (None, _) => std::path::PathBuf::from(format!("{name}.macksie-pass")),
                _ => return Err("Usage: macksie-core accounts pass <name> [--out <file>]".to_string()),
            };
            let node = macksie_core::config::load_core_config(None)
                .ok()
                .and_then(|config| config.door_address)
                .unwrap_or_default();
            // The file is opened before the pass is made, so a bad
            // path never leaves an earlier pass dead for nothing.
            let mut file = create_private_file(&out)?;
            let pass = match store.issue_pass(name, None, &node, now) {
                Ok(pass) => pass,
                Err(error) => {
                    let _ = std::fs::remove_file(&out);
                    return Err(accounts_words(error));
                }
            };
            let body = serde_json::to_vec_pretty(&pass)
                .map_err(|error| format!("Could not write the pass: {error}"))?;
            std::io::Write::write_all(&mut file, &body)
                .map_err(|error| format!("Could not write {}: {error}", out.display()))?;
            println!("Pass for '{}' written to {}.", pass.seat, out.display());
            println!("Pass id {} - works once, until {} (unix time).", pass.pass_id, pass.expires);
            println!("The file is the key to the seat. Hand it over, then delete your copy.");
            Ok(())
        }
        Some("passes") => {
            for row in store.passes(None, now) {
                println!("{}\t{}\t{}\t{}", row.pass_id, row.seat, row.status, row.expires);
            }
            Ok(())
        }
        Some("pass-revoke") => {
            let pass_id = need_name("Usage: macksie-core accounts pass-revoke <pass_id>")?;
            store.revoke_pass(pass_id, None, now).map_err(accounts_words)?;
            println!("Pass {pass_id} taken back.");
            Ok(())
        }
        Some("short-code") => {
            let pass_id = need_name("Usage: macksie-core accounts short-code <pass_id>")?;
            let code = store.add_short_code(pass_id, None, now).map_err(accounts_words)?;
            println!("Short code - works once, for 24 h, with the seat name:");
            println!("{code}");
            Ok(())
        }
        Some("rearm") => {
            let name = need_name("Usage: macksie-core accounts rearm <name>")?;
            store.rearm(name, now)?;
            println!("Account '{name}' re-armed: failure throttle cleared.");
            Ok(())
        }
        Some("revoke-all") => {
            let name = need_name("Usage: macksie-core accounts revoke-all <name>")?;
            store.revoke_all_families(name, now)?;
            println!("All sessions for '{name}' revoked.");
            Ok(())
        }
        Some("founding") => {
            let name = need_name("Usage: macksie-core accounts founding <name>")?;
            if store.mark_founding(name, now)? {
                println!("Account '{name}' marked founding: its invites have no number.");
            } else {
                println!("Account '{name}' is already founding; nothing changed.");
            }
            Ok(())
        }
        Some("bridge-secret") => {
            // The bridge word, set by the founder's hand only, read
            // from stdin — piped from the passwords file, never in
            // argv, a log, or this tool's output (the mail pattern).
            let mut line = String::new();
            io::stdin()
                .read_line(&mut line)
                .map_err(|error| format!("Could not read the bridge word from stdin: {error}"))?;
            if line.trim().is_empty() {
                return Err("No bridge word arrived on stdin; nothing set.".to_string());
            }
            store.set_bridge_word(&line)?;
            println!("The bridge word is set. Claims the entrance seals with the same word can now be redeemed here.");
            Ok(())
        }
        Some("claims") => {
            println!(
                "Bridge word: {}",
                if store.bridge_word_set() {
                    "set"
                } else {
                    "NOT SET - no claim can be read here"
                }
            );
            let spent = store.spent_claims();
            if spent.is_empty() {
                println!("No claims spent yet.");
            }
            for (claim_id, account, redeemed_at) in spent {
                println!("{claim_id}\t{account}\tspent at {redeemed_at}");
            }
            Ok(())
        }
        Some("claim-redeem") => {
            let name = need_name("Usage: macksie-core accounts claim-redeem <name>  (the claim rides stdin)")?;
            let mut line = String::new();
            io::stdin()
                .read_line(&mut line)
                .map_err(|error| format!("Could not read the claim from stdin: {error}"))?;
            let token = line.trim();
            if token.is_empty() {
                return Err("No claim arrived on stdin; nothing redeemed.".to_string());
            }
            let carried = store.redeem_claim(name, token, now).map_err(|error| match error {
                macksie_core::accounts::AccountsError::Policy(message) => message,
                macksie_core::accounts::AccountsError::Rejected => {
                    "Name or claim not accepted.".to_string()
                }
                macksie_core::accounts::AccountsError::Throttled { retry_after_seconds } => {
                    format!("Too many attempts. Wait {retry_after_seconds} seconds.")
                }
                macksie_core::accounts::AccountsError::Disabled => {
                    "This door is closed for now.".to_string()
                }
                macksie_core::accounts::AccountsError::Internal(message) => message,
                macksie_core::accounts::AccountsError::Forbidden(message) => message,
            })?;
            println!(
                "'{name}' carries the road: mask '{}', standing {} at the grant, granted by {}, claim {}.",
                carried.mask, carried.standing, carried.granted_by, carried.claim_id
            );
            Ok(())
        }
        Some("backup-holder") => {
            let name = need_name("Usage: macksie-core accounts backup-holder <name>")?;
            match store.backup_holder(name) {
                Some(holder) => println!("{name}'s sealed backup is held by {holder}."),
                None => println!("No backup holder recorded for '{name}'."),
            }
            Ok(())
        }
        Some("set-backup-holder") => {
            let member =
                need_name("Usage: macksie-core accounts set-backup-holder <member> <holder>")?;
            let holder = arguments.get(2).ok_or_else(|| {
                "Usage: macksie-core accounts set-backup-holder <member> <holder>".to_string()
            })?;
            if store.set_backup_holder(member, holder, now)? {
                println!("Recorded: {holder} holds {member}'s sealed backup.");
            } else {
                println!(
                    "Already recorded: {holder} holds {member}'s sealed backup; nothing changed."
                );
            }
            Ok(())
        }
        Some("hunt-duty") => {
            let name = need_name("Usage: macksie-core accounts hunt-duty <name>")?;
            if store.set_hunt_duty(name, true, now)? {
                println!("Account '{name}' holds Hunt duty: their quarantine mark acts at once, under their name.");
            } else {
                println!("Account '{name}' already holds Hunt duty; nothing changed.");
            }
            Ok(())
        }
        Some("hunt-duty-off") => {
            let name = need_name("Usage: macksie-core accounts hunt-duty-off <name>")?;
            if store.set_hunt_duty(name, false, now)? {
                println!("Hunt duty lifted from '{name}'.");
            } else {
                println!("Account '{name}' did not hold Hunt duty; nothing changed.");
            }
            Ok(())
        }
        Some("family") => {
            let name = need_name("Usage: macksie-core accounts family <name>")?;
            if store.set_family(name, true, now)? {
                println!("Account '{name}' is marked family: the bond roads and Meet are closed to it.");
            } else {
                println!("Account '{name}' was already marked family; nothing changed.");
            }
            Ok(())
        }
        Some("family-off") => {
            let name = need_name("Usage: macksie-core accounts family-off <name>")?;
            if store.set_family(name, false, now)? {
                println!("Family mark lifted from '{name}'.");
            } else {
                println!("Account '{name}' was not marked family; nothing changed.");
            }
            Ok(())
        }
        Some("devices") => {
            let name = need_name("Usage: macksie-core accounts devices <name>")?;
            let devices = store.devices(name);
            if devices.is_empty() {
                println!("No devices stand on '{name}'.");
            }
            for device in devices {
                println!(
                    "{}\t{}\t{}\tadded by {}\tlast seen {}{}",
                    device.id,
                    device.class.label(),
                    device.name,
                    device.added_by,
                    device.last_seen_at,
                    if device.revoked { "\trevoked" } else { "" }
                );
            }
            Ok(())
        }
        Some("revoke-device") => {
            let name = need_name("Usage: macksie-core accounts revoke-device <name> <device-id>")?;
            let device_id = arguments.get(2).ok_or_else(|| {
                "Usage: macksie-core accounts revoke-device <name> <device-id>".to_string()
            })?;
            store
                .revoke_device(name, device_id, "cli", now)
                .map_err(|error| match error {
                    macksie_core::accounts::AccountsError::Policy(message) => message,
                    _ => "That revocation was not accepted.".to_string(),
                })?;
            println!("Device '{device_id}' revoked from '{name}': its sessions are dead.");
            Ok(())
        }
        Some("list") => {
            let accounts = store.list_accounts();
            if accounts.is_empty() {
                println!("No accounts.");
            }
            for (name, state, has_password) in accounts {
                println!(
                    "{name}\t{state}\tpassword: {}",
                    if has_password { "set" } else { "unset" }
                );
            }
            Ok(())
        }
        _ => Err("Usage: macksie-core accounts <seed|issue-code|reset|rearm|revoke-all|founding|backup-holder|set-backup-holder|bridge-secret|claims|claim-redeem|hunt-duty|hunt-duty-off|family|family-off|devices|revoke-device|list> [name]".to_string()),
    }
}

/// The Forge's shelf tool (KIT-WALL.md §4.4): publish a kit
/// to this node's Wall, or read the Wall as it stands. The
/// CLI works against whatever state dir the binary resolves —
/// a lab HOME exactly as the live one — and never speaks to a
/// running service.
fn run_forge_command(arguments: &[String]) -> AppResult<()> {
    match arguments.first().map(String::as_str) {
        Some("publish") => {
            let recipe_dir = arguments
                .get(1)
                .ok_or_else(|| "Usage: macksie-core forge publish <recipe-dir>".to_string())?;
            let store = macksie_core::wall::load_wall_store(None)?;
            let now = macksie_core::accounts::now_seconds();
            let line =
                macksie_core::wall::publish_recipe(&store, std::path::Path::new(recipe_dir), now)?;
            println!("{line}");
            Ok(())
        }
        Some("list") => {
            let store = macksie_core::wall::load_wall_store(None)?;
            for line in macksie_core::wall::list_lines(&store)? {
                println!("{line}");
            }
            Ok(())
        }
        _ => Err("Usage: macksie-core forge <publish <recipe-dir>|list>".to_string()),
    }
}

fn run_mail_command(arguments: &[String]) -> AppResult<()> {
    // The mail keys are tied by the founder's hand only. `set` reads
    // the password from stdin — it is piped from the passwords file
    // and never appears in argv, a log, or this tool's output.
    let store = macksie_core::mail::load_mail_store(None)?;
    let name = arguments.get(1).map(String::as_str);
    let need_name = |usage: &str| -> AppResult<&str> { name.ok_or_else(|| usage.to_string()) };
    match arguments.first().map(String::as_str) {
        Some("set") => {
            let name = need_name("Usage: macksie-core mail set <name>  (password on stdin)")?;
            // The name must be a real account; a key tied to a ghost
            // would only ever answer "not set" in disguise.
            let accounts = macksie_core::accounts::load_accounts_store(None)?;
            if !accounts.list_accounts().iter().any(|(n, _, _)| n == name) {
                return Err(format!("No account named '{name}' to tie mail to."));
            }
            let mut line = String::new();
            io::stdin()
                .read_line(&mut line)
                .map_err(|error| format!("Could not read the password from stdin: {error}"))?;
            let password = line.trim_end_matches(['\r', '\n']);
            if password.is_empty() {
                return Err("No password arrived on stdin; nothing tied.".to_string());
            }
            store.set(name, password)?;
            let address = macksie_core::mail::mail_address(name)?;
            println!("Mail tied to '{name}' ({address}).");
            Ok(())
        }
        Some("clear") => {
            let name = need_name("Usage: macksie-core mail clear <name>")?;
            if store.clear(name)? {
                println!("Mail untied from '{name}'.");
            } else {
                println!("'{name}' had no mail tied; nothing changed.");
            }
            Ok(())
        }
        Some("list") => {
            let members = store.members();
            if members.is_empty() {
                println!("No mail is tied to any member.");
            }
            for member in members {
                let address = macksie_core::mail::mail_address(&member)?;
                println!("{member}\t{address}\tkey: tied");
            }
            Ok(())
        }
        _ => Err("Usage: macksie-core mail <set|clear|list> [name]".to_string()),
    }
}

fn run_seeds_command(arguments: &[String]) -> AppResult<()> {
    let store = macksie_core::seeds::load_seeds_store(None)?;
    let now = macksie_core::accounts::now_seconds();
    match arguments.first().map(String::as_str) {
        Some("plant") => {
            // The founder plants on the inviter's behalf (at N=2 the
            // founder is the inviter's hands); both names must be real
            // accounts, the same check the HTTP route makes.
            let (Some(inviter), Some(invitee), Some(drafts_path)) = (
                arguments.get(1).map(String::as_str),
                arguments.get(2).map(String::as_str),
                arguments.get(3).map(String::as_str),
            ) else {
                return Err(
                    "Usage: macksie-core seeds plant <inviter> <invitee> <drafts.json>".to_string(),
                );
            };
            let accounts = macksie_core::accounts::load_accounts_store(None)?;
            let names: Vec<String> = accounts
                .list_accounts()
                .into_iter()
                .map(|(name, _, _)| name)
                .collect();
            for name in [inviter, invitee] {
                if !names.iter().any(|known| known == name) {
                    return Err(format!(
                        "No account named '{name}' - seed the account before planting"
                    ));
                }
            }
            let text = std::fs::read_to_string(drafts_path)
                .map_err(|error| format!("Could not read {drafts_path}: {error}"))?;
            let drafts: Vec<macksie_core::seeds::SeedDraft> = serde_json::from_str(&text)
                .map_err(|error| format!("{drafts_path} is not a seed drafts file: {error}"))?;
            let set = store.plant(inviter, invitee, drafts, now)?;
            println!(
                "Planted {} seeds: {inviter} -> {invitee} (set {}).",
                set.seeds.len(),
                set.set_id
            );
            Ok(())
        }
        Some("entry-state") => {
            let member = arguments
                .get(1)
                .map(String::as_str)
                .ok_or_else(|| "Usage: macksie-core seeds entry-state <member>".to_string())?;
            let label = match store.entry_state(member)? {
                macksie_core::seeds::EntryState::Unseeded => "unseeded",
                macksie_core::seeds::EntryState::Seeded => "seeded",
                macksie_core::seeds::EntryState::Entered => "entered",
            };
            let counts = match store.pending_for(member)? {
                Some(set) => Some((set.answered_count(), set.seeds.len())),
                None => store
                    .completed_for(member)?
                    .map(|set| (set.answered_count(), set.seeds.len())),
            };
            match counts {
                Some((answered, total)) => {
                    println!("{member}: {label} ({answered}/{total} answered)")
                }
                None => println!("{member}: {label}"),
            }
            Ok(())
        }
        Some("pending") => {
            let member = arguments
                .get(1)
                .map(String::as_str)
                .ok_or_else(|| "Usage: macksie-core seeds pending <member>".to_string())?;
            match store.pending_for(member)? {
                Some(set) => {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&set).map_err(|error| error.to_string())?
                    );
                    Ok(())
                }
                None => Err(format!("No open set of seeds waits for {member}")),
            }
        }
        _ => Err("Usage: macksie-core seeds <plant|entry-state|pending> [args]".to_string()),
    }
}

const RECOVERY_CODE_ENV: &str = "MACKSIE_BACKUP_RECOVERY_CODE";

fn run_member_backup_command(arguments: &[String]) -> AppResult<()> {
    use macksie_core::member_backup;
    match arguments.first().map(String::as_str) {
        Some("setup") => {
            let reset = arguments.iter().any(|a| a == "--reset");
            match member_backup::setup_backup(None, reset)? {
                Some(code) => {
                    println!("Member backup is set up.");
                    println!();
                    println!("Your recovery code — shown ONCE, never stored in plain words:");
                    println!();
                    println!("    {code}");
                    println!();
                    println!("Write it down with two more facts: your backup holder's");
                    println!("address and your pairing token. Those three written facts");
                    println!("are the whole way back if every device you own dies.");
                    println!("Lose the code and lose every device, and no one — not the");
                    println!("holder, not the founder — can open your boxes. That is the");
                    println!("price of the holder never being able to read them.");
                }
                None => println!("Member backup was already set up; the recovery code cannot be shown again. Use --reset to start over (old boxes become unreadable)."),
            }
            Ok(())
        }
        Some("set-holder") => {
            let address = arguments.get(1).ok_or_else(|| {
                "Usage: macksie-core member-backup set-holder <http://host:port> <token>".to_string()
            })?;
            let token = arguments.get(2).ok_or_else(|| {
                "Usage: macksie-core member-backup set-holder <http://host:port> <token>".to_string()
            })?;
            member_backup::set_holder(None, address, token)?;
            println!("Backup holder set to {address}; member backup is on.");
            Ok(())
        }
        Some("run") => {
            let report = member_backup::run_backup(None)?;
            println!(
                "Snapshot {} — {} files, {} chunks",
                report.snapshot_id, report.files, report.chunks_total
            );
            println!(
                "Sent {} chunks ({} bytes) this run",
                report.chunks_sent, report.bytes_sent
            );
            if report.complete {
                println!("Backup complete: the holder has this whole world, sealed.");
            } else {
                println!(
                    "Trickle limit reached: {} chunks ({} bytes) deferred to a later run",
                    report.chunks_deferred, report.bytes_deferred
                );
            }
            Ok(())
        }
        Some("restore") => {
            let force = arguments.iter().any(|a| a == "--force");
            let holder = arguments.get(1).ok_or_else(|| {
                "Usage: macksie-core member-backup restore <http://host:port> <token> [--force]".to_string()
            })?;
            let token = arguments.get(2).ok_or_else(|| {
                "Usage: macksie-core member-backup restore <http://host:port> <token> [--force]".to_string()
            })?;
            let code = match std::env::var(RECOVERY_CODE_ENV) {
                Ok(value) if !value.is_empty() => Zeroizing::new(value),
                _ => read_hidden_secret("Recovery code")?,
            };
            let manifest = member_backup::restore_backup(None, holder, token, code.as_str(), force)?;
            println!(
                "Restored snapshot {} — {} files, member {}",
                manifest.snapshot_id,
                manifest.files.len(),
                manifest.member
            );
            println!("This world is whole again. The backup key is back in place; runs can resume.");
            Ok(())
        }
        Some("pair") => {
            let member = arguments.get(1).ok_or_else(|| {
                "Usage: macksie-core member-backup pair <member>".to_string()
            })?;
            let token = member_backup::pair_member(None, member)?;
            println!("Pairing token for {member} — shown ONCE:");
            println!();
            println!("    {token}");
            println!();
            println!("Give it to {member} out of band; they set it with `member-backup set-holder`.");
            Ok(())
        }
        Some("serve") => member_backup::serve_holder(None),
        Some("held") => {
            let held = member_backup::list_held(None)?;
            if held.is_empty() {
                println!("Holding no one's boxes.");
            }
            for (member, snapshots, bytes) in held {
                println!("{member}: {snapshots} snapshots, {bytes} bytes held");
            }
            Ok(())
        }
        _ => Err("Usage: macksie-core member-backup <setup|set-holder|run|restore|pair|serve|held> [args]".to_string()),
    }
}

fn run_keys_command(arguments: &[String]) -> AppResult<()> {
    match arguments.first().map(String::as_str) {
        Some("protect") => {
            crypto::protect_device_keys_with_platform_store(None)?;
            println!("Device keys are protected by the Linux credential store.");
            Ok(())
        }
        Some("recovery-enable") => {
            let recovery = read_key_recovery_secret(true)?;
            crypto::enable_device_key_recovery(None, recovery.as_str())?;
            println!("Independent device-key recovery is enabled.");
            Ok(())
        }
        Some("recover") => {
            let recovery = read_key_recovery_secret(false)?;
            crypto::recover_device_keys_to_platform_store(None, recovery.as_str())?;
            println!("Device keys were rebound to this Linux credential store.");
            Ok(())
        }
        _ => Err("Usage: macksie-core keys <protect|recovery-enable|recover>\n\nprotect provisions platform protection; recovery-enable adds an independent recovery slot; recover rebinds a restored v3 key file to this host. Secrets are read from hidden terminal input.".to_string()),
    }
}

async fn run_standalone(arguments: &[String]) -> AppResult<()> {
    let dev_dashboard = arguments
        .iter()
        .any(|argument| argument == "--dev-dashboard");

    let handle = if dev_dashboard {
        let handle = macksie_core::start_with_dev_dashboard(None, "linux-desktop").await?;
        if let Some(launch) = handle.dev_launch_token() {
            println!(
                "Dev dashboard: http://127.0.0.1:7331/?dev={launch}\n\
                 This link works once and expires in two minutes."
            );
        }
        handle
    } else {
        macksie_core::start(None, "linux-desktop").await?
    };

    wait_for_shutdown_signal().await;

    println!("Shutting down…");

    handle.stop().await
}

async fn wait_for_shutdown_signal() {
    let ctrl_c = tokio::signal::ctrl_c();

    let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .expect("install SIGTERM handler");

    tokio::select! {
        _ = ctrl_c => {}
        _ = sigterm.recv() => {}
    }
}

/// One-shot CLI mode: `macksie-core federate <to-identity> <message>`.
/// Sends a single federated message using this Core's own identity and
/// signing key, without starting the HTTP server. Useful for manually
/// testing cross-identity relay end-to-end.
async fn run_federate_command(arguments: &[String]) -> AppResult<()> {
    let to_identity = arguments
        .first()
        .ok_or_else(|| "Usage: macksie-core federate <to-identity> <message>".to_string())?;

    if arguments.len() < 2 {
        return Err("Usage: macksie-core federate <to-identity> <message>".to_string());
    }

    let message = arguments[1..].join(" ");

    let identity = identity::load_identity(None)?;
    let device_keys = crypto::load_device_keys(None)?;
    let config = macksie_core::config::load_core_config(None)?;

    let directory_url = config
        .directory_url
        .ok_or_else(|| "directory_url must be set in core.json to federate".to_string())?;

    let client = FederationClient::new(directory_url);

    client
        .send(&identity.identity, to_identity, &message, &device_keys)
        .await?;

    println!(
        "Sent federated message from {} to {to_identity}",
        identity.identity
    );
    Ok(())
}

fn run_backup_command(arguments: &[String]) -> AppResult<()> {
    let subcommand = arguments.first().map(String::as_str);

    match subcommand {
        Some("export") => {
            let identity = identity::load_identity(None)?;
            let default_path = format!("macksie-backup-{}.json", identity.identity);
            let output_path = backup_export_path(arguments, &default_path);
            let password = read_backup_password(true)?;

            let backup = backup::export_backup(None, password.as_str(), &output_path)?;

            println!("Backup exported for identity: {}", backup.identity);
            println!("Written to: {}", output_path.display());
            println!(
                "Store this file somewhere safe — it contains your encrypted device signing key."
            );
            Ok(())
        }
        Some("import") => {
            let (backup_path, force) = backup_import_options(arguments)?;
            if !backup_path.exists() {
                return Err(format!("Backup file not found: {}", backup_path.display()));
            }

            // Warn if keys already exist at the default location.
            if let Ok(home) = std::env::var("HOME") {
                let keys_path = PathBuf::from(home)
                    .join(".config")
                    .join("macksie")
                    .join("keys.json");
                if keys_path.exists() && !force {
                    return Err(format!(
                        "keys.json already exists at {}.\n\
                         Importing will OVERWRITE your current device signing key.\n\
                         Re-run with --force to proceed: macksie-core backup import {} --force",
                        keys_path.display(),
                        backup_path.display()
                    ));
                }
            }

            let password = read_backup_password(false)?;
            let (backup_info, bundle) =
                backup::import_backup_file(&backup_path, password.as_str())?;

            println!("Backup loaded for identity: {}", backup_info.identity);

            backup::restore_from_backup(None, &bundle, force)?;

            println!("Identity restored: {}", backup_info.identity);
            println!(
                "All three state files (identity, keys, device) written to ~/.config/macksie/"
            );
            Ok(())
        }
        _ => Err("Usage: macksie-core backup <export|import>\n\
             \n\
             Commands:\n\
             \x20 export [output-path]  Create an encrypted backup of your identity\n\
             \x20 import <file> [--force] Restore identity from an encrypted backup\n\
             \nPasswords are read from a hidden terminal prompt, never command arguments."
            .to_string()),
    }
}

fn backup_export_path(arguments: &[String], default_path: &str) -> PathBuf {
    arguments
        .get(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(default_path))
}

fn backup_import_options(arguments: &[String]) -> AppResult<(PathBuf, bool)> {
    let backup_path = arguments
        .get(1)
        .ok_or_else(|| "Usage: macksie-core backup import <backup-file> [--force]".to_string())?;
    let force = arguments[2..].iter().any(|argument| argument == "--force");
    Ok((PathBuf::from(backup_path), force))
}

fn read_backup_password(confirm: bool) -> AppResult<Zeroizing<String>> {
    if let Ok(password) = std::env::var(BACKUP_PASSPHRASE_ENV) {
        if password.is_empty() {
            return Err(format!("{BACKUP_PASSPHRASE_ENV} must not be empty"));
        }
        return Ok(Zeroizing::new(password));
    }
    let password = Zeroizing::new(
        read_hidden_line("Backup password: ")
            .map_err(|error| format!("Could not read backup password: {error}"))?,
    );
    if password.is_empty() {
        return Err("Backup password must not be empty".to_string());
    }
    if confirm {
        let repeated = Zeroizing::new(
            read_hidden_line("Confirm backup password: ")
                .map_err(|error| format!("Could not confirm backup password: {error}"))?,
        );
        if password.as_str() != repeated.as_str() {
            return Err("Backup passwords did not match".to_string());
        }
    }
    Ok(password)
}

fn read_key_recovery_secret(confirm: bool) -> AppResult<Zeroizing<String>> {
    if let Ok(value) = std::env::var(KEY_RECOVERY_PASSPHRASE_ENV) {
        if value.is_empty() {
            return Err(format!("{KEY_RECOVERY_PASSPHRASE_ENV} must not be empty"));
        }
        return Ok(Zeroizing::new(value));
    }
    if confirm {
        read_confirmed_hidden_secret("Recovery passphrase")
    } else {
        read_hidden_secret("Recovery passphrase")
    }
}

fn read_hidden_secret(label: &str) -> AppResult<Zeroizing<String>> {
    let value = Zeroizing::new(
        read_hidden_line(&format!("{label}: "))
            .map_err(|error| format!("Could not read {label}: {error}"))?,
    );
    if value.is_empty() {
        return Err(format!("{label} must not be empty"));
    }
    Ok(value)
}

fn read_confirmed_hidden_secret(label: &str) -> AppResult<Zeroizing<String>> {
    let first = read_hidden_secret(label)?;
    let repeated = read_hidden_secret(&format!("Confirm {label}"))?;
    if first.as_str() != repeated.as_str() {
        return Err(format!("{label} values did not match"));
    }
    Ok(first)
}

struct TerminalEchoGuard;

impl Drop for TerminalEchoGuard {
    fn drop(&mut self) {
        let _ = Command::new("stty")
            .arg("echo")
            .stdin(Stdio::inherit())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        eprintln!();
    }
}

fn read_hidden_line(prompt: &str) -> io::Result<String> {
    eprint!("{prompt}");
    io::stderr().flush()?;
    let disabled = Command::new("stty")
        .arg("-echo")
        .stdin(Stdio::inherit())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if !disabled.success() {
        return Err(io::Error::other(
            "terminal echo control is unavailable; use the documented process secret provider where supported",
        ));
    }
    let _echo_guard = TerminalEchoGuard;
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    while line.ends_with(['\r', '\n']) {
        line.pop();
    }
    Ok(line)
}

/// THE BANK's founder verbs (TREASURY-WALLET.md Addendum B.2):
/// `bank set-address <bc1q…>` plants the treasury's public
/// address in core.json — the founder's planting moment, done
/// from his own shell — and `bank status` reads the watcher's
/// world back. The address is public information (it is printed
/// on the Bank's page for the whole world); no secret ever
/// rides this verb.
/// The Road's bench: where the founder reads the region asks
/// members left from their phones, and marks the ones answered
/// by hand. Building a pack stays a bench act (build-pack.sh);
/// this is only the reading and the marking.
fn run_nav_command(arguments: &[String]) -> AppResult<()> {
    let store = macksie_core::nav::load_nav_store_cli()?;
    match arguments.first().map(String::as_str) {
        Some("requests") => {
            let all = store.all_requests();
            if all.is_empty() {
                println!("The bench is empty — no member has asked for a road.");
                return Ok(());
            }
            for request in &all {
                let note = request["note"].as_str().unwrap_or_default();
                println!(
                    "{}  {:<8}  {} — {}{}",
                    request["id"].as_str().unwrap_or_default(),
                    request["status"].as_str().unwrap_or_default(),
                    request["member"].as_str().unwrap_or_default(),
                    request["region"].as_str().unwrap_or_default(),
                    if note.is_empty() {
                        String::new()
                    } else {
                        format!("  ({note})")
                    },
                );
            }
            Ok(())
        }
        Some("requests-built") => {
            let id = arguments
                .get(1)
                .ok_or_else(|| "usage: macksie-core nav requests-built <id>".to_string())?;
            if store.mark_request_built(id)? {
                println!("Marked built: {id}");
                Ok(())
            } else {
                Err(format!("No request at the bench carries the id {id}"))
            }
        }
        _ => Err("Usage: macksie-core nav requests | nav requests-built <id>".to_string()),
    }
}

fn run_bank_command(arguments: &[String]) -> AppResult<()> {
    match arguments.first().map(String::as_str) {
        Some("set-address") => {
            let address = arguments
                .get(1)
                .ok_or_else(|| "usage: macksie-core bank set-address <bc1q…>".to_string())?;
            macksie_core::bank::set_address(None, address)?;
            println!("The Bank's address is planted. The watcher wakes on the next Core start.");
            Ok(())
        }
        Some("status") => {
            let status = macksie_core::bank::bank_status(None)?;
            if !status.configured {
                println!("The Bank is unlit: no address planted.");
                return Ok(());
            }
            println!("Bank: {}", status.address.as_deref().unwrap_or_default());
            match &status.cache {
                Some(cache) => println!(
                    "  last reading: {} sats ({} gifts) from {} at {}",
                    cache.balance_sats, cache.gifts, cache.source, cache.fetched_at
                ),
                None => println!("  last reading: none yet — the eye has not landed a reading"),
            }
            println!("  accrual rows: {}", status.accrual_rows);
            for row in &status.accrual_tail {
                println!("    {}: {} sats", row.date, row.balance_sats);
            }
            if status.latches.multisig_due.is_some() {
                println!(
                    "  MULTISIG DUE — the pot crossed the sheet's line; the migration is the founder's hands."
                );
            }
            if status.latches.split_due.is_some() {
                println!(
                    "  SPLIT DUE — the Million Split's table stands in bank-latches.json, held for the founder's hands."
                );
            }
            Ok(())
        }
        _ => Err("usage: macksie-core bank <set-address|status>".to_string()),
    }
}

/// The Split's founder verbs (PROFIT-SHARING.md §8.4): read the
/// books, and record a Commons cost — the one write the sheet
/// allows, a ledger line the founder signs in the open. There
/// is deliberately no verb that pays anybody: settlement
/// stands `counsel_pending` (§7.1), and no command here moves
/// a satoshi.
fn run_split_command(arguments: &[String]) -> AppResult<()> {
    match arguments.first().map(String::as_str) {
        Some("status") => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            let status = macksie_core::split::split_status(None, now)?;
            let table = &status.table;
            println!("The Split — the kingdom's profit-sharing books.");
            println!(
                "  settlement: {} — the machinery computes and shows; it does not pay.",
                table.settlement_status
            );
            println!(
                "  era standing now: {} ({} cents of inflow counted)",
                status.config.era_for(table.cumulative_usd_cents).name,
                table.cumulative_usd_cents
            );
            println!(
                "  days divided: {} · inflow counted: {} sats",
                table.days_divided, table.inflow_sats
            );
            println!(
                "  doors: founder {} · commons {} · members {} · residual {} (sats)",
                table.founder_sats, table.commons_sats, table.members_sats, table.residual_sats
            );
            println!(
                "  commons reserve: {} sats against a cap of {} (33 months of published costs)",
                table.reserve_sats, status.config.commons_target_usd_cents()
            );
            for member in &table.members {
                println!(
                    "    {}: {} sats (citizenship {} · standing {})",
                    member.member, member.total_sats, member.citizenship_sats,
                    member.standing_sats
                );
            }
            Ok(())
        }
        Some("table") => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            let table = macksie_core::split::split_table_json(None, now)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&table).unwrap_or_else(|_| "{}".to_string())
            );
            Ok(())
        }
        Some("config") => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            let config = macksie_core::split::split_status(None, now)?.config;
            println!(
                "{}",
                serde_json::to_string_pretty(&config)
                    .unwrap_or_else(|_| "{}".to_string())
            );
            Ok(())
        }
        Some("commons-cost") => {
            let usd_cents: i64 = arguments
                .get(1)
                .and_then(|value| value.parse().ok())
                .ok_or_else(|| {
                    "usage: macksie-core split commons-cost <usd_cents> <sats> <note…>"
                        .to_string()
                })?;
            let sats: i64 = arguments
                .get(2)
                .and_then(|value| value.parse().ok())
                .ok_or_else(|| {
                    "usage: macksie-core split commons-cost <usd_cents> <sats> <note…>"
                        .to_string()
                })?;
            let note = arguments[3..].join(" ");
            if note.trim().is_empty() {
                return Err(
                    "usage: macksie-core split commons-cost <usd_cents> <sats> <note…>"
                        .to_string(),
                );
            }
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            let record =
                macksie_core::split::split_record_commons_cost(None, usd_cents, sats, &note, now)?;
            println!(
                "Recorded in the Commons ledger: {} sats for {} cents — {}.",
                record.sats_delta(),
                usd_cents,
                note
            );
            Ok(())
        }
        _ => Err(
            "usage: macksie-core split <status|table|config|commons-cost <usd_cents> <sats> <note…>>"
                .to_string(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_export_path_follows_the_subcommand() {
        let arguments = ["export".to_string(), "/tmp/identity.json".to_string()];
        assert_eq!(
            backup_export_path(&arguments, "fallback.json"),
            PathBuf::from("/tmp/identity.json")
        );
        assert_eq!(
            backup_export_path(&["export".to_string()], "fallback.json"),
            PathBuf::from("fallback.json")
        );
    }

    #[test]
    fn backup_import_path_and_force_follow_the_subcommand() {
        let arguments = [
            "import".to_string(),
            "/tmp/identity.json".to_string(),
            "--force".to_string(),
        ];
        let (path, force) = backup_import_options(&arguments).expect("valid import options");
        assert_eq!(path, PathBuf::from("/tmp/identity.json"));
        assert!(force);
        assert!(backup_import_options(&["import".to_string()]).is_err());
    }
}
