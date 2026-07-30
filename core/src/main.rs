use macksie_core::{crypto, error::AppResult, federation::FederationClient, identity};

#[tokio::main]
async fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();

    let result = if arguments.first().map(String::as_str) == Some("federate") {
        run_federate_command(&arguments[1..]).await
    } else {
        run_standalone().await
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
