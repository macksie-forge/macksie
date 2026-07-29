mod config;
mod crypto;
mod device;
mod error;
mod federation;
mod identity;
mod message;
mod pairing;
mod server;

use config::load_core_config;
use crypto::load_device_keys;
use device::load_device;
use error::AppResult;
use federation::FederationClient;
use identity::load_identity;
use message::load_message_store;
use pairing::load_pairing_manager;
use std::time::Duration;

const DIRECTORY_REFRESH_INTERVAL: Duration = Duration::from_secs(60);

#[tokio::main]
async fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();

    let result = if arguments.first().map(String::as_str) == Some("federate") {
        run_federate_command(&arguments[1..]).await
    } else {
        start().await
    };

    if let Err(error) = result {
        eprintln!("Macksie Core failed: {error}");
        std::process::exit(1);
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

    let identity = load_identity()?;
    let device_keys = load_device_keys()?;
    let config = load_core_config()?;

    let directory_url = config
        .directory_url
        .ok_or_else(|| "directory_url must be set in core.json to federate".to_string())?;

    let client = FederationClient::new(directory_url);

    client
        .send(&identity.identity, to_identity, &message, &device_keys)
        .await?;

    println!("Sent federated message from {} to {to_identity}", identity.identity);
    Ok(())
}

async fn start() -> AppResult<()> {
    let identity = load_identity()?;
    let device = load_device()?;
    let device_keys = load_device_keys()?;
    let pairing = load_pairing_manager(&identity.identity)?;
    let messages = load_message_store()?;
    let config = load_core_config()?;

    let federation = match (&config.directory_url, &config.public_address) {
        (Some(directory_url), Some(public_address)) => {
            let client = FederationClient::new(directory_url.clone());
            spawn_directory_registration(
                client.clone(),
                identity.identity.clone(),
                public_address.clone(),
                device_keys.clone(),
            );
            Some(client)
        }
        (None, None) => None,
        _ => {
            return Err(
                "directory_url and public_address must both be set to enable federation"
                    .to_string(),
            );
        }
    };

    server::run(
        identity,
        device,
        device_keys.public_key_base64(),
        pairing,
        messages,
        config,
        federation,
    )
    .await
}

fn spawn_directory_registration(
    client: FederationClient,
    identity: String,
    public_address: String,
    device_keys: crypto::DeviceKeys,
) {
    tokio::spawn(async move {
        loop {
            if let Err(error) = client
                .register(&identity, &public_address, &device_keys)
                .await
            {
                eprintln!("Directory registration failed: {error}");
            }

            tokio::time::sleep(DIRECTORY_REFRESH_INTERVAL).await;
        }
    });
}

pub mod security_log;
