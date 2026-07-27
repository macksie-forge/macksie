mod config;
mod identity;
mod server;

use config::load_core_config;
use identity::load_identity;

#[tokio::main]
async fn main() {
    let identity = load_identity();
    let config = load_core_config();

    server::run(identity, config).await;
}
