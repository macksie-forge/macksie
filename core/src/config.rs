use crate::{
    error::AppResult,
    paths::{state_dir, write_private_file},
};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct CoreConfig {
    #[serde(default = "default_listen_address")]
    pub listen_address: String,

    #[serde(default = "default_listen_port")]
    pub listen_port: u16,

    #[serde(default)]
    pub lan_enabled: bool,

    #[serde(default = "default_lan_address")]
    pub lan_address: String,

    #[serde(default = "default_lan_port")]
    pub lan_port: u16,

    /// PEM certificate chain and private key for the LAN TLS listener. Both
    /// must be set together. Relative paths resolve inside the Core state dir.
    #[serde(default)]
    pub lan_tls_certificate_path: Option<String>,

    #[serde(default)]
    pub lan_tls_private_key_path: Option<String>,

    /// Base URL of the Macksie Directory used for cross-identity federation
    /// (e.g. "https://directory.macksie.com"). Federation is disabled if unset.
    #[serde(default)]
    pub directory_url: Option<String>,

    /// This Core's own externally-reachable address, registered with the
    /// Directory so other identities' Cores can federate messages to it.
    #[serde(default)]
    pub public_address: Option<String>,

    /// Address (host:port) of the door relay's tunnel listener. When
    /// set, this Core opens a persistent outbound tunnel to the door
    /// so phones can reach it from anywhere without the Core's data
    /// ever living in the cloud (see `door.rs`). Unset means no
    /// tunnel: the Core serves locally only, exactly as before.
    #[serde(default)]
    pub door_address: Option<String>,

    /// Path of the door tunnel credential file, relative to the Core
    /// state dir (an absolute path is used as given). Defaults to
    /// `door-credential` in the state dir; the file is generated on
    /// first use at mode 0600.
    #[serde(default)]
    pub door_credential_path: Option<String>,

    /// Path of the file holding this Core's Podcast Index API key and
    /// secret, read by Harp at runtime when a podcast request is made.
    /// The file's contents are never logged or copied anywhere — the
    /// loader parses it blind (see `crate::podcast_index`). Unset means
    /// Harp falls back to the `PODCAST_INDEX_CREDENTIALS_FILE` /
    /// `PODCAST_INDEX_API_KEY` + `PODCAST_INDEX_API_SECRET` environment.
    #[serde(default)]
    pub podcast_index_credentials_path: Option<String>,

    /// Lab-only allowance for Lantern's public-pages proxy: permit
    /// loopback IP literals as proxy targets, so tests can stand up
    /// a local fixture page. Off by default; a real Core refuses
    /// loopback, private, and own-node addresses as proxy targets,
    /// and this flag never widens to private LAN addresses.
    #[serde(default)]
    pub lantern_proxy_allow_loopback: bool,

    /// Whether the door tunnel connection is wrapped in TLS, with
    /// the relay's certificate verified against the system roots
    /// under the host name in `door_address`. Required whenever the
    /// door is reachable over an untrusted network (any real
    /// deployment); off only for LAN development doors.
    #[serde(default)]
    pub door_tls: bool,

    /// Whether to broadcast and listen for other Cores on the local
    /// network (see `mesh.rs`) — the piece that lets two nearby identities
    /// find and message each other with no Directory and no wider internet
    /// at all. On by default: unlike Directory federation, this never
    /// leaves the local subnet, so there's little reason to disable it.
    /// The node's RetroDECK home (the folder holding `roms/`), when
    /// this node keeps a game library for the Melee Arcade (see
    /// `play.rs`). Unset means the Core probes the known places a
    /// RetroDECK home lives; a node with none simply serves no
    /// shelves.
    #[serde(default)]
    pub play_library_root: Option<String>,

    #[serde(default = "default_mesh_enabled")]
    pub mesh_enabled: bool,

    /// Per-node UDP relay port advertised in signed Beacon announcements.
    /// Discovery keeps one shared well-known broadcast port; relay ports may
    /// differ so multiple independent Cores can coexist on one host.
    #[serde(default = "default_mesh_relay_port")]
    pub mesh_relay_port: u16,

    /// IPv4 broadcast address Beacon announcements are sent to, and the port
    /// every Core both announces to and listens on. Shared by every Core that
    /// should discover each other, so this is one value, not a per-node one.
    ///
    /// The default `255.255.255.255` is the real local subnet broadcast. The
    /// kernel sends it out the default interface and does not loop it back,
    /// so several Cores on a single host never see each other — which is why
    /// the readiness sweep could not prove LAN discovery on one machine.
    /// Pointing this at the loopback broadcast address `127.255.255.255`
    /// makes every local Core receive it, so a single-host lab exercises the
    /// genuine signed-announcement path instead of skipping it.
    #[serde(default = "default_mesh_announce_address")]
    pub mesh_announce_address: String,

    #[serde(default = "default_mesh_announce_port")]
    pub mesh_announce_port: u16,

    /// Member backup (the invite tree is the backup tree): this Core
    /// seals its world and stores the boxes with its inviter's Core.
    /// Off by default; `member-backup set-holder` turns it on.
    #[serde(default)]
    pub backup_enabled: bool,

    /// Base URL (http://host:port in v1) of the holder's backup
    /// listener — normally the inviter's Core.
    #[serde(default)]
    pub backup_holder_address: Option<String>,

    /// The trickle: maximum backup bytes this Core will SEND per day.
    /// Restores are never limited. One value, deliberately boring.
    #[serde(default = "default_backup_daily_limit_bytes")]
    pub backup_daily_limit_bytes: u64,

    /// Holder side: accept sealed boxes from paired invitees.
    #[serde(default)]
    pub backup_holder_enabled: bool,

    /// Port the holder listener binds when `member-backup serve` runs.
    #[serde(default = "default_backup_holder_port")]
    pub backup_holder_port: u16,

    /// Holder side: storage ceiling per member whose boxes we hold.
    #[serde(default = "default_backup_quota_bytes_per_member")]
    pub backup_quota_bytes_per_member: u64,

    /// The member this Core's backups speak for — the member whose
    /// world this state dir is. Unset (the default) means the node's
    /// identity string speaks; the home Core sets this to the
    /// member's name, because a node's network identity and the
    /// member it serves are two different facts, and the sealed
    /// boxes belong to the member.
    #[serde(default)]
    pub backup_member_name: Option<String>,

    /// The Plaza publisher member (run #18 account split): the
    /// member who may publish/unpublish Plaza pictures on this
    /// node, when it differs from the shelf owner named by
    /// `backup_member_name`. Unset or blank (the default) means
    /// the shelf owner is also the Plaza publisher, exactly as
    /// before the split.
    #[serde(default)]
    pub plaza_member_name: Option<String>,

    /// The shelf publisher member (run #20): the member the
    /// node's public shelves — Ivy, Harp, and Herald — publish
    /// as, when it differs from the node's own identity. Unset
    /// or blank (the default) means the shelves publish as the
    /// node identity, exactly as before. The Library's private
    /// shelves and the sync owner's data are NOT this member's:
    /// they stay with the shelf owner named by
    /// `backup_member_name`, and the Plaza keeps its own
    /// publisher (`plaza_member_name`).
    #[serde(default)]
    pub shelf_member_name: Option<String>,

    /// The automatic backup schedule's cadence: how often the
    /// Core's sweep runs this member's backup on its own. Daily
    /// by default — the founder's trickle design assumes a day
    /// between runs.
    #[serde(default = "default_backup_interval_seconds")]
    pub backup_interval_seconds: u64,

    /// Push/wake (the second wake channel of RESEARCH-REFRESH
    /// §1.4): base URL of the self-hosted ntfy this Core knocks on
    /// whenever a Talk message lands, so the recipient's phone —
    /// which holds a subscription there — wakes and comes to fetch
    /// the words itself (see `crate::wake`). The wake carries no
    /// content and no names. Unset (the default) means no wakes
    /// are published at all; Talk then reaches the phone only
    /// while the phone is already looking, exactly as before.
    #[serde(default)]
    pub wake_base_url: Option<String>,

    /// The wake house's lock (run 9, audit alarm A-2): the access
    /// token the Core presents to the ntfy when it knocks, and
    /// hands to the member's own phone through
    /// `/api/v1/accounts/me` so the phone can subscribe with the
    /// same credential (see `crate::wake`). The wake server denies
    /// everyone by default; this token is the system's one key.
    /// Unset (the default) means no credential is presented —
    /// right for a wake house that still runs open, wrong for the
    /// locked house: set it wherever `wake_base_url` points at a
    /// server with auth on.
    #[serde(default)]
    pub wake_auth_token: Option<String>,

    /// Calls (voice/video, RESEARCH-REFRESH §1.3): the house
    /// relay's host — the coturn on OVH (`turn.macksie.com`).
    /// Unset (the default) means the house has no relay: the
    /// Core still passes call invitations and signaling, and the
    /// phones travel on direct ICE candidates only — the whole
    /// story on one LAN, an honest limit across the internet.
    #[serde(default)]
    pub turn_host: Option<String>,

    /// The relay's STUN/TURN port (plain UDP/TCP).
    #[serde(default = "default_turn_port")]
    pub turn_port: u16,

    /// The relay's TURN-over-TLS port.
    #[serde(default = "default_turn_tls_port")]
    pub turn_tls_port: u16,

    /// Path to the file holding the relay's shared secret — the
    /// secret itself never sits in this config, and the Core
    /// reads the file once at bind. Credentials issued to phones
    /// are HMACs under it, good for an hour (see `crate::calls`).
    #[serde(default)]
    pub turn_secret_file: Option<String>,

    /// THE BANK (TREASURY-WALLET.md Addendum B.2): the public,
    /// watch-only address of the kingdom's treasury. Unset (the
    /// default) means the Bank is unlit: the Core's watcher does
    /// not spawn, no explorer is ever polled, and no figure is
    /// invented — exactly the website room's unlit stone. The
    /// founder plants it with `macksie-core bank set-address`.
    #[serde(default)]
    pub bank_address: Option<String>,

    /// PHONE NUMBERS (Run #14): the name of the phone provider
    /// Core sends verification texts through. Ships UNSET: no
    /// provider is named, nothing is sent, and the phone roads
    /// answer honestly that phone numbers are not switched on
    /// yet. Only "lab" is wired today (the deterministic lab
    /// provider, for lab builds and tests); a real provider is
    /// the founder's choice and his account, never a bot's.
    #[serde(default)]
    pub phone_provider: Option<String>,

    /// Texts through Telnyx (sms.rs): number -> the member who owns it.
    #[serde(default)]
    pub telnyx_numbers: std::collections::BTreeMap<String, String>,
    /// A file holding the Telnyx API key (never the key itself here).
    #[serde(default)]
    pub telnyx_api_key_file: Option<String>,
    /// Telnyx's webhook signing public key (base64 Ed25519).
    #[serde(default)]
    pub telnyx_public_key: Option<String>,

    /// How often the Bank's watcher reads the chain, in seconds
    /// (the sheet's one-minute heartbeat).
    #[serde(default = "default_bank_poll_seconds")]
    pub bank_poll_seconds: u64,

    /// Esplora explorer base URLs for the Bank's watcher —
    /// mempool.space (primary) and blockstream.info (fallback)
    /// unless overridden; the two publish identical API, so
    /// failover is a base-URL change.
    #[serde(default)]
    pub bank_primary_base: Option<String>,

    #[serde(default)]
    pub bank_fallback_base: Option<String>,

    /// THE ROAD (navigation): where this node's region packs
    /// live — the zips and manifests the pack builder leaves
    /// behind (see `crate::nav`). Unset means `nav-packs`
    /// inside the state directory. The Core only ever reads the
    /// shelf; building packs is the founder's separate act.
    #[serde(default)]
    pub nav_packs_dir: Option<String>,

    /// Path of the World Pack (the Commons place skeleton,
    /// COMMONS-WORLD.md Slice 0/1): a gzipped JSON-Lines tree
    /// shelved beside the nav packs. When set, the Core loads
    /// the skeleton read-only at boot and the places roads
    /// walk it. Unset — or set but unreadable — means the
    /// world is not shelved on this house: the places roads
    /// answer one plain sentence and nothing else is affected.
    #[serde(default)]
    pub world_pack_path: Option<String>,

    /// Path of the business packs shelf (the Commons Business
    /// Directory, BUSINESS-DIRECTORY.md §3.1/§5): a DIRECTORY
    /// holding the region packs (`biz-*.mbk-biz.gz`, gzipped
    /// JSON-Lines, one per region) shelved beside the nav packs
    /// — the path is used as given, like `world_pack_path`'s.
    /// When set, the Core loads every pack on the shelf
    /// read-only at boot and the directory roads walk them.
    /// Unset — or set but unreadable — means the directory is
    /// not shelved on this house: the directory roads answer one
    /// plain sentence and nothing else is affected.
    #[serde(default)]
    pub business_packs_dir: Option<String>,

    /// KINGDOM KART: the directory the game server keeps its
    /// store in — the Core reads `<path>/leaderboard.json` for
    /// the board road (see `routes::play`). Unset — or set but
    /// the board does not stand there — means the board is
    /// unlit on this node and the road says so in plain words.
    #[serde(default)]
    pub kart_store_path: Option<String>,

    /// THE LIBRARY (PHOTOS-AND-FILES.md §0): the node's synced
    /// Pictures folder, served to members as the pictures shelf.
    /// Unset (or missing) means the shelf stands unlit and the
    /// room says so in plain words — never a fake empty library.
    #[serde(default)]
    pub library_pictures_dir: Option<String>,

    /// The files shelf's root — the node's synced files folder.
    /// Same unlit honesty as the pictures shelf.
    #[serde(default)]
    pub library_files_dir: Option<String>,

    /// The music shelf's root — the node's synced music folder.
    /// Same unlit honesty as the pictures shelf.
    #[serde(default)]
    pub library_music_dir: Option<String>,

    /// MEETINGS (MEETINGS-AND-WORK.md §1.2): the LiveKit hearth
    /// URL handed to clients — where a member's phone reaches
    /// the house's LiveKit (e.g. "ws://192.168.1.138:7880").
    /// Unset means meetings stand unlit on this house and every
    /// meetings road answers in one plain sentence.
    #[serde(default)]
    pub livekit_hearth_url: Option<String>,

    /// The base URL the Core itself speaks to LiveKit's Twirp
    /// API at (e.g. "http://127.0.0.1:7880"). Part of the same
    /// unlit shape: all four LiveKit keys stand together or the
    /// house has no meetings.
    #[serde(default)]
    pub livekit_api_url: Option<String>,

    /// The LiveKit API key the Core signs its tokens with.
    #[serde(default)]
    pub livekit_api_key: Option<String>,

    /// Path to the file holding the LiveKit API secret — the
    /// secret itself never sits in this config (the
    /// `turn_secret_file` precedent). Relative paths resolve
    /// inside the Core state dir.
    #[serde(default)]
    pub livekit_api_secret_file: Option<String>,

    /// The hearth cap (§1.3): how many may be present in a room
    /// on this house's node. The measured number governs at a
    /// real deployment; 12 is the default the sheet names.
    #[serde(default = "default_meetings_hearth_cap")]
    pub meetings_hearth_cap: u32,

    /// MEETINGS M2 (§1.3): the kingdom's relay LiveKit URL handed
    /// to clients (e.g. "wss://live.macksie.com"). Unset means
    /// relay rooms, moves to the relay, and lives refuse plainly.
    #[serde(default)]
    pub livekit_relay_url: Option<String>,

    /// The base URL the Core speaks to the relay's Twirp API at.
    #[serde(default)]
    pub livekit_relay_api_url: Option<String>,

    /// The relay LiveKit API key the Core signs relay tokens with.
    #[serde(default)]
    pub livekit_relay_api_key: Option<String>,

    /// Path to the file holding the relay LiveKit API secret.
    #[serde(default)]
    pub livekit_relay_api_secret_file: Option<String>,

    /// The public entrance's base URL for the public-live
    /// announcement push. Absent = no push, silently.
    #[serde(default)]
    pub entrance_base_url: Option<String>,

    /// The porch bridge credential, used only to read the
    /// Scroll's waiting list from the entrance (sent as a Bearer
    /// header; the porch checks it against its own MTA key).
    /// Absent = no header is sent. The environment variable
    /// `MACKSIE_SCROLL_BRIDGE_KEY` overrides this when set.
    #[serde(default)]
    pub scroll_bridge_key: Option<String>,
}

fn default_meetings_hearth_cap() -> u32 {
    crate::meetings::DEFAULT_HEARTH_CAP
}

fn default_bank_poll_seconds() -> u64 {
    crate::bank::DEFAULT_POLL_SECONDS
}

fn default_turn_port() -> u16 {
    3478
}

fn default_turn_tls_port() -> u16 {
    5349
}

fn default_listen_address() -> String {
    "127.0.0.1".to_string()
}

fn default_listen_port() -> u16 {
    7331
}

fn default_lan_address() -> String {
    "0.0.0.0".to_string()
}

fn default_lan_port() -> u16 {
    7332
}

fn default_mesh_enabled() -> bool {
    true
}

fn default_mesh_relay_port() -> u16 {
    crate::mesh::MESH_RELAY_PORT
}

fn default_mesh_announce_address() -> String {
    crate::mesh::MESH_ANNOUNCE_ADDRESS.to_string()
}

fn default_mesh_announce_port() -> u16 {
    crate::mesh::MESH_ANNOUNCE_PORT
}

/// The identity a node's speaking roads publish as (run #20):
/// a member name from the Core config (`shelf_member_name`,
/// `plaza_member_name`), trimmed and lowercased the way the
/// run #18 Plaza publisher is resolved in the Library, wearing
/// the node identity's own domain — `knight` on a node whose
/// identity is `maxwell.macksie.local` publishes as
/// `knight.macksie.local`. Unset or blank names the node
/// identity itself, so a node that never sets the key behaves
/// exactly as before.
pub(crate) fn publisher_identity_for(member_name: Option<&str>, node_identity: &str) -> String {
    let name = member_name
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| name.to_lowercase());
    match name {
        Some(name) => match node_identity.split_once('.') {
            Some((_, domain)) => format!("{name}.{domain}"),
            None => name,
        },
        None => node_identity.to_string(),
    }
}

fn default_backup_interval_seconds() -> u64 {
    crate::member_backup::DEFAULT_BACKUP_INTERVAL_SECONDS
}

fn default_backup_daily_limit_bytes() -> u64 {
    crate::member_backup::DEFAULT_DAILY_LIMIT_BYTES
}

fn default_backup_holder_port() -> u16 {
    crate::member_backup::DEFAULT_HOLDER_PORT
}

fn default_backup_quota_bytes_per_member() -> u64 {
    crate::member_backup::DEFAULT_QUOTA_BYTES_PER_MEMBER
}

impl Default for CoreConfig {
    fn default() -> Self {
        Self {
            listen_address: default_listen_address(),
            listen_port: default_listen_port(),
            lan_enabled: false,
            lan_address: default_lan_address(),
            lan_port: default_lan_port(),
            lan_tls_certificate_path: None,
            lan_tls_private_key_path: None,
            directory_url: None,
            public_address: None,
            door_address: None,
            door_credential_path: None,
            podcast_index_credentials_path: None,
            lantern_proxy_allow_loopback: false,
            door_tls: false,
            play_library_root: None,
            mesh_enabled: default_mesh_enabled(),
            mesh_relay_port: default_mesh_relay_port(),
            mesh_announce_address: default_mesh_announce_address(),
            mesh_announce_port: default_mesh_announce_port(),
            backup_enabled: false,
            backup_holder_address: None,
            backup_daily_limit_bytes: default_backup_daily_limit_bytes(),
            backup_holder_enabled: false,
            backup_holder_port: default_backup_holder_port(),
            backup_quota_bytes_per_member: default_backup_quota_bytes_per_member(),
            backup_member_name: None,
            plaza_member_name: None,
            shelf_member_name: None,
            backup_interval_seconds: default_backup_interval_seconds(),
            wake_base_url: None,
            wake_auth_token: None,
            turn_host: None,
            turn_port: default_turn_port(),
            turn_tls_port: default_turn_tls_port(),
            turn_secret_file: None,
            bank_address: None,
            phone_provider: None,
            bank_poll_seconds: default_bank_poll_seconds(),
            bank_primary_base: None,
            bank_fallback_base: None,
            nav_packs_dir: None,
            world_pack_path: None,
            business_packs_dir: None,
            kart_store_path: None,
            library_pictures_dir: None,
            library_files_dir: None,
            library_music_dir: None,
            livekit_hearth_url: None,
            livekit_api_url: None,
            livekit_api_key: None,
            livekit_api_secret_file: None,
            meetings_hearth_cap: default_meetings_hearth_cap(),
            livekit_relay_url: None,
            livekit_relay_api_url: None,
            livekit_relay_api_key: None,
            livekit_relay_api_secret_file: None,
            telnyx_numbers: std::collections::BTreeMap::new(),
            telnyx_api_key_file: None,
            telnyx_public_key: None,
            entrance_base_url: None,
            scroll_bridge_key: None,
        }
    }
}

pub fn load_core_config(base_dir: Option<&Path>) -> AppResult<CoreConfig> {
    let path = state_dir(base_dir)?.join("core.json");

    load_or_create_core_config(&path)
}

fn load_or_create_core_config(path: &Path) -> AppResult<CoreConfig> {
    if !path.exists() {
        let config = CoreConfig::default();

        let parent = path
            .parent()
            .ok_or_else(|| format!("Invalid configuration path: {}", path.display()))?;

        fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

        let text = serde_json::to_string_pretty(&config)
            .map_err(|error| format!("Could not serialize configuration: {error}"))?;

        write_private_file(path, format!("{text}\n"))?;

        println!("Created default configuration: {}", path.display());

        return Ok(config);
    }

    let text = crate::state_seal::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;

    let mut config: CoreConfig = serde_json::from_str(&text)
        .map_err(|error| format!("Invalid Core configuration {}: {error}", path.display()))?;
    if let Ok(key) = std::env::var("MACKSIE_SCROLL_BRIDGE_KEY")
        && !key.trim().is_empty()
    {
        config.scroll_bridge_key = Some(key);
    }
    config.validate()?;
    let state = path
        .parent()
        .ok_or_else(|| format!("Invalid configuration path: {}", path.display()))?;
    for value in [
        &mut config.lan_tls_certificate_path,
        &mut config.lan_tls_private_key_path,
        &mut config.livekit_api_secret_file,
        &mut config.livekit_relay_api_secret_file,
    ]
    .into_iter()
    .flatten()
    {
        let candidate = Path::new(value);
        if candidate.is_relative() {
            *value = state.join(candidate).to_string_lossy().into_owned();
        }
    }
    Ok(config)
}

impl CoreConfig {
    pub fn validate(&self) -> AppResult<()> {
        if self.mesh_enabled && self.mesh_relay_port == 0 {
            return Err("mesh_relay_port must be nonzero when mesh is enabled".to_string());
        }
        if self.mesh_relay_port == crate::mesh::MESH_ANNOUNCE_PORT {
            return Err(
                "mesh_relay_port must differ from the Beacon announcement port".to_string(),
            );
        }
        if self.lan_tls_certificate_path.is_some() != self.lan_tls_private_key_path.is_some() {
            return Err(
                "lan_tls_certificate_path and lan_tls_private_key_path must be set together"
                    .to_string(),
            );
        }
        if self.lan_tls_certificate_path.is_some() && !self.lan_enabled {
            return Err("LAN TLS material requires lan_enabled=true".to_string());
        }
        if self.lan_enabled
            && self.lan_tls_certificate_path.is_none()
            && !matches!(self.lan_address.as_str(), "127.0.0.1" | "::1" | "localhost")
        {
            return Err(
                "non-loopback LAN listeners require TLS certificate and private key material"
                    .to_string(),
            );
        }
        if let Some(address) = &self.door_address {
            let address = address.trim();
            if address.is_empty() || !address.contains(':') {
                return Err(
                    "door_address must be a host:port address for the door relay".to_string(),
                );
            }
        }
        if self.door_credential_path.is_some() && self.door_address.is_none() {
            return Err("door_credential_path requires door_address to be set".to_string());
        }
        if self.door_tls && self.door_address.is_none() {
            return Err("door_tls requires door_address to be set".to_string());
        }
        if let Some(address) = &self.public_address {
            validate_base_url(address, false, "public_address")?;
            if self.lan_tls_certificate_path.is_none() {
                return Err("public_address requires LAN TLS material".to_string());
            }
        }
        if let Some(address) = &self.directory_url {
            validate_base_url(address, true, "directory_url")?;
        }
        if let Some(address) = &self.wake_base_url {
            validate_base_url(address, true, "wake_base_url")?;
        }
        if let Some(address) = &self.bank_address {
            crate::bank::validate_bank_address(address)?;
        }
        if self.bank_poll_seconds == 0 {
            return Err("bank_poll_seconds must be at least 1".to_string());
        }
        if let Some(base) = &self.bank_primary_base {
            validate_base_url(base, true, "bank_primary_base")?;
        }
        if let Some(base) = &self.bank_fallback_base {
            validate_base_url(base, true, "bank_fallback_base")?;
        }
        if let Some(url) = &self.livekit_hearth_url {
            validate_ws_url(url, "livekit_hearth_url")?;
        }
        if let Some(base) = &self.livekit_api_url {
            validate_base_url(base, true, "livekit_api_url")?;
        }
        if let Some(key) = &self.livekit_api_key
            && key.trim().is_empty()
        {
            return Err("livekit_api_key must not be empty".to_string());
        }
        if let Some(url) = &self.livekit_relay_url {
            validate_ws_url(url, "livekit_relay_url")?;
        }
        if let Some(base) = &self.livekit_relay_api_url {
            validate_base_url(base, true, "livekit_relay_api_url")?;
        }
        if let Some(key) = &self.livekit_relay_api_key
            && key.trim().is_empty()
        {
            return Err("livekit_relay_api_key must not be empty".to_string());
        }
        if let Some(base) = &self.entrance_base_url {
            validate_base_url(base, true, "entrance_base_url")?;
        }
        if let Some(key) = &self.scroll_bridge_key
            && key.trim().is_empty()
        {
            return Err("scroll_bridge_key must not be empty".to_string());
        }
        if self.meetings_hearth_cap == 0 || self.meetings_hearth_cap > 100 {
            return Err("meetings_hearth_cap must be between 1 and 100".to_string());
        }
        Ok(())
    }
}

/// A client-facing LiveKit URL: `ws` on a house network,
/// `wss` anywhere — the ws family of `validate_base_url`, with
/// the same no-credentials, no-query, no-fragment discipline.
fn validate_ws_url(value: &str, label: &str) -> AppResult<()> {
    let url =
        reqwest::Url::parse(value).map_err(|_| format!("{label} must be a valid absolute URL"))?;
    if !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(format!(
            "{label} must not contain credentials, query, or fragment"
        ));
    }
    if url.scheme() != "ws" && url.scheme() != "wss" {
        return Err(format!("{label} must use ws or wss"));
    }
    Ok(())
}

fn validate_base_url(value: &str, allow_loopback_http: bool, label: &str) -> AppResult<()> {
    let url =
        reqwest::Url::parse(value).map_err(|_| format!("{label} must be a valid absolute URL"))?;
    if !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(format!(
            "{label} must not contain credentials, query, or fragment"
        ));
    }
    let loopback = url.host_str().is_some_and(|host| {
        host.eq_ignore_ascii_case("localhost")
            || host
                .parse::<std::net::IpAddr>()
                .is_ok_and(|address| address.is_loopback())
    });
    if url.scheme() != "https" && !(allow_loopback_http && url.scheme() == "http" && loopback) {
        return Err(format!("{label} must use HTTPS"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publisher_identity_for_names_the_member_on_the_nodes_domain() {
        // Run #20: a named member publishes as that member, on
        // the node identity's own domain, trimmed + lowercased
        // the run #18 way.
        assert_eq!(
            publisher_identity_for(Some(" Knight "), "maxwell.macksie.local"),
            "knight.macksie.local"
        );
        assert_eq!(
            publisher_identity_for(Some("knight"), "scarlett.macksie.local"),
            "knight.macksie.local"
        );
    }

    #[test]
    fn publisher_identity_for_unset_or_blank_is_the_node_identity() {
        // The default stands: no setting, no change — the
        // shelves and the Plaza speak as the node itself.
        assert_eq!(
            publisher_identity_for(None, "maxwell.macksie.local"),
            "maxwell.macksie.local"
        );
        assert_eq!(
            publisher_identity_for(Some("  "), "maxwell.macksie.local"),
            "maxwell.macksie.local"
        );
        assert_eq!(
            publisher_identity_for(Some(""), "maxwell.macksie.local"),
            "maxwell.macksie.local"
        );
    }
    use tempfile::tempdir;

    #[test]
    fn creates_and_reloads_default_configuration() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("macksie/core.json");

        let created = load_or_create_core_config(&path).expect("create config");
        let loaded = load_or_create_core_config(&path).expect("load config");

        assert_eq!(created, CoreConfig::default());
        assert_eq!(loaded, created);
    }

    #[test]
    fn old_configuration_receives_safe_lan_defaults() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("core.json");

        fs::write(
            &path,
            r#"{
  "listen_address": "127.0.0.1",
  "listen_port": 7331
}"#,
        )
        .expect("write old configuration");

        let loaded = load_or_create_core_config(&path).expect("load config");

        assert!(!loaded.lan_enabled);
        assert_eq!(loaded.lan_address, "0.0.0.0");
        assert_eq!(loaded.lan_port, 7332);
    }

    #[test]
    fn old_configuration_receives_unlit_bank_defaults() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("core.json");

        fs::write(
            &path,
            r#"{
  "listen_address": "127.0.0.1",
  "listen_port": 7331
}"#,
        )
        .expect("write old configuration");

        let loaded = load_or_create_core_config(&path).expect("load config");

        // A core.json written before the Bank existed loads with
        // the stone unlit: no address, the sheet's defaults.
        assert_eq!(loaded.bank_address, None);
        assert_eq!(loaded.bank_poll_seconds, crate::bank::DEFAULT_POLL_SECONDS);
        assert_eq!(loaded.bank_primary_base, None);
        assert_eq!(loaded.bank_fallback_base, None);
    }

    #[test]
    fn corrupted_configuration_returns_error() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("core.json");

        fs::write(&path, "{broken json").expect("write broken config");

        let error = load_or_create_core_config(&path).expect_err("expected error");

        assert!(error.contains("Invalid Core configuration"));
    }

    #[test]
    fn tls_configuration_is_complete_and_scheme_consistent() {
        let mut config = CoreConfig {
            lan_enabled: true,
            lan_address: "127.0.0.1".to_string(),
            lan_tls_certificate_path: Some("cert.pem".to_string()),
            ..CoreConfig::default()
        };
        assert!(config.validate().unwrap_err().contains("set together"));

        config.lan_tls_private_key_path = Some("key.pem".to_string());
        config.public_address = Some("http://192.0.2.10:7332".to_string());
        assert!(config.validate().unwrap_err().contains("must use HTTPS"));

        config.public_address = Some("https://192.0.2.10:7332".to_string());
        assert!(config.validate().is_ok());
    }

    #[test]
    fn directory_url_requires_https_except_for_loopback_labs() {
        for allowed in [
            "https://directory.macksie.com",
            "http://127.0.0.1:7400",
            "http://localhost:7400",
        ] {
            validate_base_url(allowed, true, "directory_url").expect(allowed);
        }
        for rejected in [
            "http://directory.macksie.com",
            "https://user:pass@directory.macksie.com",
            "https://directory.macksie.com?redirect=evil",
        ] {
            assert!(
                validate_base_url(rejected, true, "directory_url").is_err(),
                "accepted {rejected}"
            );
        }
    }

    #[test]
    fn plaintext_lan_is_allowed_only_on_loopback() {
        let loopback = CoreConfig {
            lan_enabled: true,
            lan_address: "127.0.0.1".to_string(),
            ..CoreConfig::default()
        };
        assert!(loopback.validate().is_ok());

        let exposed = CoreConfig {
            lan_enabled: true,
            lan_address: "0.0.0.0".to_string(),
            ..CoreConfig::default()
        };
        assert!(exposed.validate().unwrap_err().contains("require TLS"));
    }

    #[test]
    fn mesh_relay_port_is_per_node_and_cannot_collide_with_discovery() {
        let mut config = CoreConfig {
            mesh_enabled: true,
            mesh_relay_port: 49001,
            ..CoreConfig::default()
        };
        config.validate().expect("custom relay port");
        config.mesh_relay_port = 0;
        assert!(config.validate().unwrap_err().contains("nonzero"));
        config.mesh_relay_port = crate::mesh::MESH_ANNOUNCE_PORT;
        assert!(config.validate().unwrap_err().contains("differ"));
    }

    #[test]
    fn relative_tls_paths_resolve_inside_state_directory() {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join("core.json");
        fs::write(
            &path,
            r#"{
  "lan_enabled": true,
  "lan_tls_certificate_path": "tls/cert.pem",
  "lan_tls_private_key_path": "tls/key.pem"
}"#,
        )
        .expect("write configuration");

        let loaded = load_or_create_core_config(&path).expect("load TLS configuration");
        assert_eq!(
            loaded.lan_tls_certificate_path.as_deref(),
            Some(
                directory
                    .path()
                    .join("tls/cert.pem")
                    .to_string_lossy()
                    .as_ref()
            )
        );
        assert_eq!(
            loaded.lan_tls_private_key_path.as_deref(),
            Some(
                directory
                    .path()
                    .join("tls/key.pem")
                    .to_string_lossy()
                    .as_ref()
            )
        );
    }
}
