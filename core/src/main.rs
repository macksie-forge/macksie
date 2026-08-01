use macksie_core::{backup, crypto, error::AppResult, federation::FederationClient, identity};
use std::path::PathBuf;

#[tokio::main]
async fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();

    let result = match arguments.first().map(String::as_str) {
        Some("federate") => run_federate_command(&arguments[1..]).await,
        Some("backup") => run_backup_command(&arguments[1..]),
        _ => run_standalone().await,
    };

    if let Err(error) = result {
        eprintln!("Macksie Core failed: {error}");
        std::process::exit(1);
    }
}

async fn run_standalone() -> AppResult<()> {
    let handle = macksie_core::start(None, "linux-desktop").await?;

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
            let password = arguments.get(1).ok_or_else(|| {
                "Usage: macksie-core backup export <password> [output-path]".to_string()
            })?;

            let identity = identity::load_identity(None)?;
            let default_path = format!("macksie-backup-{}.json", identity.identity);
            let output_path = arguments
                .get(2)
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(&default_path));

            let backup = backup::export_backup(None, password, &output_path)?;

            println!("Backup exported for identity: {}", backup.identity);
            println!("Written to: {}", output_path.display());
            println!(
                "Store this file somewhere safe — it contains your encrypted device signing key."
            );
            Ok(())
        }
        Some("import") => {
            let backup_path_str = arguments.get(1).ok_or_else(|| {
                "Usage: macksie-core backup import <backup-file> <password> [--force]".to_string()
            })?;
            let password = arguments.get(2).ok_or_else(|| {
                "Usage: macksie-core backup import <backup-file> <password> [--force]".to_string()
            })?;
            let force = arguments.iter().any(|a| a == "--force");

            let backup_path = PathBuf::from(backup_path_str);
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
                         Re-run with --force to proceed: macksie-core backup import {} <password> --force",
                        keys_path.display(),
                        backup_path.display()
                    ));
                }
            }

            let (backup_info, bundle) = backup::import_backup_file(&backup_path, password)?;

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
             \x20 export <password> [output-path]  Create an encrypted backup of your identity\n\
             \x20 import <file> <password> [--force] Restore identity from an encrypted backup"
            .to_string()),
    }
}
