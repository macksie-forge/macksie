mod config;
mod crypto;
mod device;
mod error;
mod identity;
mod message;
mod pairing;
mod server;

use config::load_core_config;
use crypto::load_device_keys;
use device::load_device;
use error::AppResult;
use identity::load_identity;
use message::load_message_store;
use pairing::load_pairing_manager;

#[tokio::main]
async fn main() {
    if let Err(error) = start().await {
        eprintln!("Macksie Core failed: {error}");
        std::process::exit(1);
    }
}

async fn start() -> AppResult<()> {
    let identity = load_identity()?;
    let device = load_device()?;
    let device_keys = load_device_keys()?;
    let pairing = load_pairing_manager(&identity.identity)?;
    let messages = load_message_store()?;
    let config = load_core_config()?;

    server::run(
        identity,
        device,
        device_keys.public_key_base64(),
        pairing,
        messages,
        config,
    )
    .await
}

pub mod security_log;
