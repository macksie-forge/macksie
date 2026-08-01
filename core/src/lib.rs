pub mod auth;
pub mod backup;
pub mod calendar;
pub mod com;
pub mod compress;
pub mod compute;
pub mod config;
pub mod continuity;
pub mod crypto;
pub mod device;
pub mod error;
pub mod federation;
pub mod files;
pub mod governance;
pub mod harp;
pub mod identity;
pub mod iptv;
pub mod kin;
pub mod melee;
pub mod mesh;
pub mod message;
pub mod notification;
pub mod outbox;
pub mod pairing;
mod paths;
pub mod pic;
pub mod plaza;
pub mod protocol;
pub mod replicator;
pub mod security_log;
pub mod server;
pub mod sync;
pub mod value;

use error::AppResult;
use federation::FederationClient;
use std::{path::PathBuf, time::Duration};
use tokio::sync::watch;

const DIRECTORY_REFRESH_INTERVAL: Duration = Duration::from_secs(60);

/// A running, embedded Core. Dropping this without calling [`stop`] just
/// leaves the server running — call `stop` for a clean shutdown (used by
/// hosts that embed Core in their own process, like Tauri or Android, and
/// need to stop it when the app quits).
///
/// [`stop`]: CoreHandle::stop
pub struct CoreHandle {
    shutdown_tx: watch::Sender<bool>,
    task: tokio::task::JoinHandle<AppResult<()>>,
}

impl CoreHandle {
    pub async fn stop(self) -> AppResult<()> {
        let _ = self.shutdown_tx.send(true);

        self.task
            .await
            .map_err(|error| format!("Core task panicked: {error}"))?
    }
}

/// Starts Core embedded in the current process, returning immediately with a
/// handle to stop it later. `base_dir`, when given, is where this Core's
/// state lives (an embedding host's own private data directory); `None`
/// falls back to `$HOME/.config/macksie`, matching the standalone binary.
/// `device_type` identifies what kind of device this is (e.g.
/// `"linux-desktop"`, `"android"`).
pub async fn start(base_dir: Option<PathBuf>, device_type: &str) -> AppResult<CoreHandle> {
    let base_dir_ref = base_dir.as_deref();

    let identity = identity::load_identity(base_dir_ref)?;
    let device = device::load_device(base_dir_ref, device_type)?;
    let device_keys = crypto::load_device_keys(base_dir_ref)?;
    let pairing = pairing::load_pairing_manager(base_dir_ref, &identity.identity)?;
    let messages = message::load_message_store(base_dir_ref)?;
    let files = files::load_file_store(base_dir_ref)?;
    let governance = governance::load_governance_store(base_dir_ref)?;
    let key_exchange = com::load_key_exchange_store(base_dir_ref)?;
    let kin = kin::load_kin_store(base_dir_ref)?;
    let melee = melee::load_melee_store(base_dir_ref)?;
    let plaza = plaza::load_plaza_store(base_dir_ref)?;
    let notifications = notification::load_notification_store(base_dir_ref)?;
    let calendar_store = calendar::load_calendar_store(base_dir_ref)?;
    let blocks = governance::load_block_store(base_dir_ref)?;
    let charters = governance::load_charter_store(base_dir_ref)?;
    let moderation = governance::load_moderation_store(base_dir_ref)?;
    let appeals = governance::load_appeal_store(base_dir_ref)?;
    let outbox = outbox::load_outbox_store(base_dir_ref)?;
    let config = config::load_core_config(base_dir_ref)?;
    let auth = auth::AuthState::load_or_create(base_dir_ref)?;

    let sibling_cache = std::sync::Arc::new(sync::SiblingCache::new(device.device_id.to_string()));

    let mesh_peers = std::sync::Arc::new(mesh::MeshPeerTable::new(
        device.device_id.to_string(),
        base_dir.clone().unwrap_or_else(|| PathBuf::from(".")),
    ));

    if config.mesh_enabled {
        // Listening for peers is safe with no LAN HTTP server up — it's only
        // inbound UDP. But announcing a port nobody's serving would let peers
        // discover us and then fail to deliver, so only announce (make
        // ourselves reachable) once the LAN HTTP listener actually exists.
        if config.lan_enabled {
            mesh::spawn_mesh_announcer(
                identity.identity.clone(),
                device.device_id.to_string(),
                config.lan_port,
                device_keys.clone(),
            );
        }

        mesh::spawn_mesh_listener(mesh_peers.clone());
        mesh::spawn_mesh_pruner(mesh_peers.clone());
    }

    let mesh_enabled = config.mesh_enabled;

    let federation = match (&config.directory_url, &config.public_address) {
        (Some(directory_url), Some(public_address)) => {
            let client = FederationClient::new(directory_url.clone());

            spawn_directory_registration(
                client.clone(),
                identity.identity.clone(),
                device.device_id.to_string(),
                public_address.clone(),
                device_keys.clone(),
                sibling_cache.clone(),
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

    let bound = server::bind(
        identity,
        device,
        device_keys,
        pairing,
        messages,
        files,
        governance,
        key_exchange,
        kin,
        melee,
        plaza,
        notifications,
        calendar_store,
        blocks,
        charters,
        moderation,
        appeals,
        outbox,
        config,
        federation,
        sibling_cache,
        mesh_peers,
        auth,
    )
    .await?;

    if bound.state().federation.is_some() {
        sync::spawn_periodic_sync(bound.state());
        outbox::spawn_outbox_flusher(bound.state());
    }

    if mesh_enabled {
        server::spawn_mesh_relay(bound.state());
    }

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let task = tokio::spawn(bound.serve(shutdown_rx));

    Ok(CoreHandle { shutdown_tx, task })
}

#[allow(clippy::too_many_arguments)]
fn spawn_directory_registration(
    client: FederationClient,
    identity: String,
    device_id: String,
    public_address: String,
    device_keys: crypto::DeviceKeys,
    sibling_cache: std::sync::Arc<sync::SiblingCache>,
) {
    tokio::spawn(async move {
        loop {
            if let Err(error) = client
                .register(&identity, &device_id, &public_address, &device_keys)
                .await
            {
                eprintln!("Directory registration failed: {error}");
            }

            match client.list_siblings(&identity).await {
                Ok(siblings) => sibling_cache.replace(siblings),
                Err(error) => eprintln!("Sibling refresh failed: {error}"),
            }

            tokio::time::sleep(DIRECTORY_REFRESH_INTERVAL).await;
        }
    });
}
