mod delegation;
mod error;
mod ratelimit;
mod registry;
mod server;

use registry::load_directory;
use std::env;

#[tokio::main]
async fn main() {
    if let Err(error) = start().await {
        eprintln!("Macksie Directory failed: {error}");
        std::process::exit(1);
    }
}

async fn start() -> Result<(), String> {
    let directory = load_directory()?;

    let listen_address =
        env::var("DIRECTORY_LISTEN_ADDRESS").unwrap_or_else(|_| "0.0.0.0".to_string());

    let listen_port: u16 = env::var("DIRECTORY_LISTEN_PORT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(7400);

    server::run(directory, listen_address, listen_port).await
}
