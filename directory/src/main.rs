mod delegation;
mod error;
mod ratelimit;
mod registry;
mod server;
mod tls;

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

    // TLS is optional so an operator can still front this with something
    // else, but a Directory that terminates its own TLS needs no reverse
    // proxy at all — which is the point.
    let tls = match (
        env::var("DIRECTORY_TLS_CERT_PATH"),
        env::var("DIRECTORY_TLS_KEY_PATH"),
    ) {
        (Ok(certificate), Ok(key)) => Some(tls::load(
            std::path::Path::new(&certificate),
            std::path::Path::new(&key),
        )?),
        (Err(_), Err(_)) => None,
        _ => {
            return Err(
                "DIRECTORY_TLS_CERT_PATH and DIRECTORY_TLS_KEY_PATH must both be set".to_string(),
            );
        }
    };

    server::run(directory, listen_address, listen_port, tls).await
}
