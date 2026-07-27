mod identity;
mod server;

use identity::load_identity;

#[tokio::main]
async fn main() {
    let identity = load_identity();
    server::run(identity).await;
}
