mod config;
mod error;
mod identity;
mod server;

use config::load_core_config;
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
    let config = load_core_config()?;

    server::run(identity, config).await
}
