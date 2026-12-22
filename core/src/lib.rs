pub mod accounts;
pub mod aerial;
pub mod arrangement;
pub mod auth;
pub mod authorization_query;
pub mod backup;
pub mod bank;
pub mod beacon;
pub mod benevolence;
pub mod books;
pub mod bridge;
pub mod calendar;
pub mod calls;
pub mod camera;
pub mod camera_clips;
pub mod camera_ingest;
pub mod camera_motion;
pub mod camera_onvif;
pub mod chapters;
pub mod chatrooms;
pub mod chronicle;
pub mod com;
pub mod comments;
pub mod compress;
pub mod compute;
pub mod config;
pub mod connector;
pub mod contacts;
pub mod content_store;
pub mod continuity;
pub mod copies;
pub mod crypto;
pub mod darkside;
pub mod device;
pub mod device_join;
pub mod directory;
pub mod door;
pub mod error;
pub mod event_delivery;
pub mod federation;
pub mod files;
pub mod forge;
pub mod friends;
pub mod game;
pub mod glass;
pub mod governance;
pub mod groupings;
pub mod guild;
pub mod harp;
pub mod herald;
pub mod houses;
pub mod identity;
pub mod identity_signer;
pub mod iptv;
pub mod ivy;
pub mod ivy_crypto;
pub mod joining;
mod key_derivation;
pub mod kid_reports;
pub mod kin;
pub mod lantern;
pub mod ledger;
pub mod library;
pub mod library_public;
pub mod location;
pub mod mail;
pub mod market;
pub mod meet_photo;
pub mod meetings;
pub mod melee;
pub mod member_backup;
pub mod mesh;
pub mod message;
pub mod messages;
pub mod mrcp;
pub mod mrcp_resolver;
pub mod nav;
pub mod news;
/// Keep / Identity Node boundary traits (H-05).
///
/// Pure trait definitions + request/response types. Today they are
/// implemented in-process by the existing stores; during H-05 Stage
/// B-G they will be re-implemented as UDS clients. The Keep's route
/// handlers are meant to program against these traits from the start
/// so the migration is a non-event at the HTTP layer.
pub mod node_api;
pub mod notes;
pub mod notification;
pub mod office;
pub mod outbox;
pub mod pairing;
pub mod papers;
pub mod passwords;
mod paths;
pub mod patronage;
pub mod personal_node;
pub mod phone;
pub mod photoscreen;
pub mod pic;
pub mod places;
pub mod planner;
mod platform_secret;
pub mod play;
pub mod playlists;
pub mod plaza;
pub mod podcast_index;
pub mod proof;
pub mod protocol;
pub mod rate_limit;
pub mod replicator;
pub mod resource;
pub mod sanctuary;
pub mod saves;
pub mod score;
pub mod security_log;
pub mod seeds;
pub mod sentinel;
pub mod server;
pub mod shop;
pub mod sms;
/// The local API's Unix-domain socket. Linux only: the peer-credential check
/// it relies on has no portable equivalent, and every other platform keeps
/// the loopback TCP listener.
#[cfg(target_os = "linux")]
mod socket;
pub mod split;
pub mod square;
pub mod state_seal;
pub mod sync;
pub mod table;
pub mod tally;
pub mod teddy;
pub mod tipjar;
pub mod tls;
pub mod value;
pub mod vault_crypto;
pub mod vault_key_index;
pub mod wake;
pub mod wall;
pub mod work;

use error::AppResult;
use federation::FederationClient;
use std::{path::PathBuf, time::Duration};
use tokio::sync::watch;
use zeroize::Zeroizing;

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
    dev_launch_token: Option<String>,
}

impl CoreHandle {
    /// The one-time launch token minted by [`start_with_dev_dashboard`], for
    /// the caller to print. `None` for every ordinary start.
    pub fn dev_launch_token(&self) -> Option<&str> {
        self.dev_launch_token.as_deref()
    }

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
/// For command-line tools that read the Core's state without starting it:
/// open the device key and register the folder, so sealed state reads and
/// what the tool writes stays sealed. Plain files are not sealed here (the
/// Core does that when it starts).
pub fn open_state_for_tool(base_dir: Option<&std::path::Path>) -> AppResult<()> {
    let keys = crypto::load_device_keys(base_dir)?;
    state_seal::register(&paths::state_dir(base_dir)?, keys.exchange_private());
    Ok(())
}

pub async fn start(base_dir: Option<PathBuf>, device_type: &str) -> AppResult<CoreHandle> {
    start_inner(base_dir, device_type, None, false).await
}

/// Starts Core with the debug-only browser-dashboard bootstrap enabled, and
/// mints the single-use launch token available from
/// [`CoreHandle::dev_launch_token`]. Errors in a release build — see
/// [`auth::AuthState::enable_dev_dashboard`].
pub async fn start_with_dev_dashboard(
    base_dir: Option<PathBuf>,
    device_type: &str,
) -> AppResult<CoreHandle> {
    start_inner(base_dir, device_type, None, true).await
}

/// Starts an embedded Core with a host-protected device-key wrapping secret.
/// The owned secret is zeroized when startup finishes. Platform hosts should
/// prefer this over process environment variables.
pub async fn start_with_key_secret(
    base_dir: Option<PathBuf>,
    device_type: &str,
    key_secret: String,
) -> AppResult<CoreHandle> {
    start_inner(
        base_dir,
        device_type,
        Some(Zeroizing::new(key_secret)),
        false,
    )
    .await
}

async fn start_inner(
    base_dir: Option<PathBuf>,
    device_type: &str,
    key_secret: Option<Zeroizing<String>>,
    dev_dashboard: bool,
) -> AppResult<CoreHandle> {
    let base_dir_ref = base_dir.as_deref();

    // Establish the local confidentiality boundary before any module reads
    // or creates identity, key, message, or configuration state.
    paths::secure_state_dir(base_dir_ref)?;

    let identity = identity::load_identity(base_dir_ref)?;
    let device = device::load_device(base_dir_ref, device_type)?;
    let device_keys = match key_secret.as_deref() {
        Some(secret) => crypto::load_device_keys_with_secret(base_dir_ref, secret.as_str())?,
        None => crypto::load_device_keys(base_dir_ref)?,
    };
    // From here on this folder's `.json` state rests sealed under a key
    // drawn from the device key (state_seal). Plain files left from before
    // are sealed now, each checked before it replaces the plain one; a file
    // that cannot be sealed stays as it was and is named here.
    {
        let state = paths::state_dir(base_dir_ref)?;
        state_seal::register(&state, device_keys.exchange_private());
        let (sealed, failed) = state_seal::seal_folder(&state);
        if sealed > 0 {
            eprintln!("State: sealed {sealed} file(s) at rest");
        }
        for error in failed {
            eprintln!("State: {error}");
        }
    }
    let pairing = pairing::load_pairing_manager(base_dir_ref, &identity.identity)?;
    let messages = message::load_message_store(base_dir_ref)?;
    let files = files::load_file_store(base_dir_ref)?;

    // H-06: Load or create the vault key index for per-object encryption.
    // Private Vault objects are encrypted with AES-256-GCM using per-object
    // CEKs wrapped by the vault master key (VMK). The VMK is persisted in
    // vault_keys.json (0600). A plaintext migration runs automatically on
    // first boot with encryption enabled.
    let _vault_key_index = {
        let key_path = paths::state_dir(base_dir_ref)?.join("vault_keys.json");
        let key_index = std::sync::Arc::new(
            vault_key_index::VaultKeyIndex::load_or_create(key_path)
                .map_err(|e| format!("Could not load vault key index: {e}"))?,
        );
        files.set_key_index(key_index.clone());
        let migrated = files.migrate_to_encrypted().unwrap_or(0);
        if migrated > 0 {
            eprintln!("Vault migration: encrypted {migrated} plaintext objects");
        }
        key_index
    };
    let governance = governance::load_governance_store(base_dir_ref)?;
    let guild = guild::load_guild_store(base_dir_ref)?;
    let chronicle = chronicle::load_chronicle_store(base_dir_ref)?;
    let mrcp_resolver = mrcp_resolver::load_mrcp_resolver(base_dir_ref)?;
    let key_exchange = com::load_key_exchange_store(base_dir_ref)?;
    let kin = kin::load_kin_store(base_dir_ref)?;
    let melee = melee::load_melee_store(base_dir_ref)?;
    let sanctuary = sanctuary::load_sanctuary_store(base_dir_ref)?;
    let harp = harp::load_harp_store(base_dir_ref)?;
    let herald = herald::load_herald_store(base_dir_ref)?;
    let plaza = plaza::load_plaza_store(base_dir_ref)?;
    let ivy = ivy::load_ivy_store(base_dir_ref, &device_keys)?;
    // The one-time move of plain clips to sealed ones. A clip that
    // cannot be sealed stays as it was (and still plays); the next
    // start tries again.
    match ivy.migrate_to_encrypted() {
        Ok(done) if done.any() => eprintln!(
            "Ivy: sealed {} clip(s), {} cover(s), {} captions file(s){}",
            done.videos,
            done.covers,
            done.captions,
            if done.records {
                " and the record file"
            } else {
                ""
            }
        ),
        Ok(_) => {}
        Err(error) => eprintln!("Ivy: {error}"),
    }
    let pic_albums = pic::load_private_album_store(base_dir_ref)?;
    let pic_profile = pic::load_portrait_profile_store(base_dir_ref)?;
    let notifications = notification::load_notification_store(base_dir_ref)?;
    let comments = comments::load_comments_store(base_dir_ref)?;
    let tally = tally::load_tally_store(base_dir_ref)?;
    let proof = proof::load_proof_store(base_dir_ref)?;
    let joining = joining::load_joining_store(base_dir_ref)?;
    let calendar_store = calendar::load_calendar_store(base_dir_ref)?;
    let blocks = governance::load_block_store(base_dir_ref)?;
    let charters = governance::load_charter_store(base_dir_ref)?;
    let moderation = governance::load_moderation_store(base_dir_ref)?;
    let appeals = governance::load_appeal_store(base_dir_ref)?;
    let sentinel = sentinel::load_sentinel_store(base_dir_ref)?;
    let outbox = outbox::load_outbox_store(base_dir_ref)?;
    let config = config::load_core_config(base_dir_ref)?;
    let auth = auth::AuthState::load_or_create(base_dir_ref)?;
    let dev_launch_token = if dev_dashboard {
        Some(auth.enable_dev_dashboard()?)
    } else {
        None
    };

    let sibling_cache = std::sync::Arc::new(sync::SiblingCache::new(device.device_id.to_string()));

    // The peer cache belongs with the rest of this Core's state, exactly like
    // core.json, the outbox, and the auth token. It used to fall back to "."
    // when base_dir was None — which is the normal production path — so the
    // cache landed in whatever directory the process happened to be launched
    // from. Two Cores started from one directory then shared a single
    // mesh_peers.json and overwrote each other's peer tables.
    let mesh_peers = std::sync::Arc::new(mesh::MeshPeerTable::new(
        device.device_id.to_string(),
        paths::state_dir(base_dir_ref)?,
    ));

    if config.mesh_enabled {
        mesh::spawn_mesh_listener(mesh_peers.clone(), config.mesh_announce_port);
        mesh::spawn_mesh_pruner(mesh_peers.clone());
    }

    let door_address = config.door_address.clone();
    let door_credential_path = config.door_credential_path.clone();
    let door_tls = config.door_tls;
    let door_local_base = format!("http://{}:{}", config.listen_address, config.listen_port);
    let state_dir_path = paths::state_dir(base_dir_ref)?;

    let mesh_enabled = config.mesh_enabled;
    let mesh_lan_enabled = config.lan_enabled;
    let mesh_lan_port = config.lan_port;
    let mesh_relay_port = config.mesh_relay_port;
    let beacon_endpoint = mesh::BeaconEndpoint {
        address: config.mesh_announce_address.clone(),
        port: config.mesh_announce_port,
    };

    let federation = match (&config.directory_url, &config.public_address) {
        (Some(directory_url), Some(_)) => {
            let client = FederationClient::new(directory_url.clone());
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

    // Sanctuary: check if this identity is discoverable before broadcasting
    // on the mesh or registering with the Directory. Invisible identities
    // must produce no network-visible signal.
    let is_invisible = sanctuary.is_invisible(&identity.identity);

    let bound = server::bind(
        identity,
        device,
        device_keys,
        pairing,
        messages,
        files,
        governance,
        guild,
        chronicle,
        mrcp_resolver,
        key_exchange,
        kin,
        melee,
        sanctuary,
        harp,
        herald,
        plaza,
        ivy,
        pic_albums,
        pic_profile,
        notifications,
        comments,
        tally,
        proof,
        joining,
        calendar_store,
        blocks,
        charters,
        moderation,
        appeals,
        sentinel,
        outbox,
        config,
        federation,
        sibling_cache.clone(),
        mesh_peers,
        auth,
        Some(state_dir_path.clone()),
    )
    .await?;

    if mesh_enabled && mesh_lan_enabled && !is_invisible {
        let state = bound.state();
        mesh::spawn_mesh_announcer(
            state.identity.identity.clone(),
            state.device.device_id.to_string(),
            mesh_lan_port,
            mesh_relay_port,
            bound.lan_tls_certificate_sha256(),
            state.device_keys.clone(),
            beacon_endpoint,
        );
    } else if is_invisible {
        eprintln!(
            "Sanctuary: {} is Invisible — mesh announcements suppressed",
            bound.state().identity.identity
        );
    }

    if let (Some(client), Some(public_address)) = (
        bound.state().federation.clone(),
        bound.state().network_public_address(),
    ) {
        if !is_invisible {
            let state = bound.state();
            spawn_directory_registration(
                client,
                state.identity.identity.clone(),
                state.device.device_id.to_string(),
                public_address,
                bound.lan_tls_certificate_sha256(),
                state.device_keys.clone(),
                sibling_cache.clone(),
            );
        } else {
            eprintln!(
                "Sanctuary: {} is Invisible — Directory registration suppressed",
                bound.state().identity.identity
            );
        }
    }

    if bound.state().federation.is_some() {
        sync::spawn_periodic_sync(bound.state());
        outbox::spawn_outbox_flusher(bound.state());
    }

    // The Bank's watcher answers to the config alone, not to
    // federation: an unconfigured Bank spawns nothing (see
    // bank::spawn_bank_watcher), and a planted one watches
    // whether or not this Core federates.
    bank::spawn_bank_watcher(bound.state());

    // The Split's sweep answers to the books alone: it divides
    // the pot days the Bank's ledger closes, on paper, and pays
    // nobody — settlement stands counsel_pending (see split.rs).
    split::spawn_split_sweep(bound.state());

    // The planner's reminder sweep answers to the wake
    // config alone, like the Bank's watcher: with no wake
    // server it spawns nothing (see planner::spawn_reminder_sweep).
    planner::spawn_reminder_sweep(bound.state());

    // The automatic backup sweep answers to the backup config
    // alone: with member backup off it spawns nothing; with it
    // on, this member's backup runs itself when due, bounded by
    // the daily trickle (see member_backup::spawn_backup_sweep).
    member_backup::spawn_backup_sweep(Some(state_dir_path.clone()));

    // The vanishing sweep answers to the Talk stores alone:
    // a fuse lit is a promise kept on the minute, whether or
    // not any reader comes (see messages::spawn_vanish_sweep).
    crate::messages::spawn_vanish_sweep(bound.state());

    // The Library's rescan sweep answers to the shelves
    // alone: files the sync delivers onto disk appear in the
    // app on their own, on the minute (see
    // library::spawn_rescan_sweep).
    crate::library::spawn_rescan_sweep(bound.state());

    // The Rooms presence sweep answers to the chatrooms store
    // alone: a name stands on its heartbeat, and silence lets
    // it go on the minute (see chatrooms::spawn_room_sweep).
    chatrooms::spawn_room_sweep(bound.state());

    // The Fair's proof sweep answers to nothing but the
    // market store itself: contracts held elsewhere are
    // skipped, never stormed (see market::spawn_proof_sweep).
    market::spawn_proof_sweep(bound.state());

    if mesh_enabled {
        server::spawn_mesh_relay(bound.state(), mesh_relay_port);
    }

    if let Some(door_address) = door_address {
        match door::load_or_create_credential(&state_dir_path, door_credential_path.as_deref()) {
            Ok(credential) => door::spawn_door_tunnel(
                door_address,
                door_tls,
                bound.state().identity.identity.clone(),
                credential,
                door_local_base,
                state_dir_path.join("door-spool"),
            ),
            Err(error) => eprintln!("Door tunnel disabled: {error}"),
        }
    }

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let task = tokio::spawn(bound.serve(shutdown_rx));

    Ok(CoreHandle {
        shutdown_tx,
        task,
        dev_launch_token,
    })
}

#[allow(clippy::too_many_arguments)]
fn spawn_directory_registration(
    client: FederationClient,
    identity: String,
    device_id: String,
    public_address: String,
    tls_certificate_sha256: Option<String>,
    device_keys: crypto::DeviceKeys,
    sibling_cache: std::sync::Arc<sync::SiblingCache>,
) {
    tokio::spawn(async move {
        loop {
            if let Err(error) = client
                .register_transport(
                    &identity,
                    &device_id,
                    &public_address,
                    tls_certificate_sha256.as_deref(),
                    &device_keys,
                )
                .await
            {
                eprintln!("Directory registration failed: {error}");
            }

            match client
                .list_siblings(&identity, &device_id, &device_keys)
                .await
            {
                Ok(siblings) => sibling_cache.replace(siblings),
                Err(error) => eprintln!("Sibling refresh failed: {error}"),
            }

            tokio::time::sleep(DIRECTORY_REFRESH_INTERVAL).await;
        }
    });
}
