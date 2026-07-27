mod config;
mod crypto;
mod device;
mod error;
mod identity;
mod server;

use config::load_core_config;
use crypto::load_device_keys;
use device::load_device;
use error::AppResult;
use identity::load_identity;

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
    let config = load_core_config()?;

    let public_key = device_keys.public_key_base64();

    server::run(identity, device, public_key, config).await
}
