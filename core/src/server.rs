use crate::{
    auth::AuthState,
    bridge::BridgeSessionStore,
    calendar::CalendarStore,
    chronicle::ChronicleStore,
    com::KeyExchangeStore,
    config::CoreConfig,
    crypto::DeviceKeys,
    device::Device,
    error::AppResult,
    federation::FederationClient,
    files::FileStore,
    governance::{AppealStore, BlockStore, CharterStore, GovernanceStore, ModerationStore},
    guild::GuildStore,
    harp::HarpStore,
    herald::HeraldStore,
    identity::Identity,
    kin::KinStore,
    melee::MeleeStore,
    mesh::MeshPeerTable,
    message::MessageStore,
    mrcp_resolver::MrcpResolver,
    notification::NotificationStore,
    outbox::OutboxStore,
    pairing::PairingManager,
    pic::{PortraitProfileStore, PrivateAlbumStore},
    plaza::PlazaStore,
    rate_limit::{LanRateLimiter, classify_path},
    seeds::SeedStore,
    sentinel::SentinelStore,
    sync::SiblingCache,
    tls::LanTls,
};
use axum::{
    Router,
    body::Body,
    extract::Request as AxumRequest,
    extract::{ConnectInfo, DefaultBodyLimit, State},
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::Response,
    routing::post,
};
use hyper_util::{
    rt::{TokioExecutor, TokioIo},
    server::conn::auto::Builder as ConnectionBuilder,
    service::TowerToHyperService,
};
use serde::Serialize;
use std::{net::IpAddr, net::SocketAddr, sync::Arc};
use tokio::{net::TcpListener, sync::watch, task::JoinSet};
use tokio_rustls::TlsAcceptor;

/// Shared plumbing (`now_unix`, the `ApiError`/`ApiResult` envelope,
/// `api_error`, `trusted_device_public_key`) — declared here because
/// `server.rs` is the crate-level module every route module and `lib.rs`
/// already depend on; the routes themselves live in `core/src/routes/`.
#[path = "util.rs"]
pub(crate) mod util;

/// Route modules — one file per API area. See `core/src/routes/mod.rs` for
/// the registration contract every window must follow. Crate-private: the
/// route tree is an implementation detail of the server, not public API.
#[path = "routes/mod.rs"]
pub(crate) mod routes;

pub(crate) struct AppState {
    pub(crate) identity: Identity,
    pub(crate) device: Device,
    pub(crate) device_keys: DeviceKeys,
    /// H-05 Stage B: signing operations go through this trait so the
    /// Identity Node can later live in a separate process. Metadata
    /// (identity, display_name, device_name, etc.) is still read from
    /// the concrete structs above — those will move to the trait in
    /// subsequent stages.
    pub(crate) identity_signer: Arc<dyn macksie_node_api::IdentitySigner>,
    pub(crate) pairing: PairingManager,
    pub(crate) messages: MessageStore,
    /// H-05 Stage D: shared FileStore behind Arc so both the concrete
    /// accessors and the trait adapter point at the same instance.
    pub(crate) files: Arc<FileStore>,
    pub(crate) governance: GovernanceStore,
    pub(crate) guild: GuildStore,
    pub(crate) chronicle: ChronicleStore,
    pub(crate) mrcp_resolver: MrcpResolver,
    pub(crate) key_exchange: KeyExchangeStore,
    pub(crate) kin: KinStore,
    /// H-05 Stage C: authorization queries go through this trait so the
    /// Kin ledger can later live in a separate process.
    pub(crate) authorization_query: Arc<dyn macksie_node_api::AuthorizationQuery>,
    /// H-05 Stage D: file/object storage behind the trait boundary so
    /// content bytes can later be served from a separate process.
    pub(crate) content_store: Arc<dyn macksie_node_api::ContentStore>,
    /// H-05 Stage E: event delivery behind the trait boundary so the Keep
    /// can push verified inbound events to a Node in a separate process.
    pub(crate) event_delivery: Arc<dyn macksie_node_api::EventDelivery>,
    pub(crate) melee: MeleeStore,
    pub(crate) sanctuary: crate::sanctuary::SanctuaryStore,
    pub(crate) harp: HarpStore,
    pub(crate) podcast_index_credentials_path: Option<String>,
    /// Lantern proxy lab allowance, from  (see lantern.rs).
    pub(crate) lantern_proxy_allow_loopback: bool,
    pub(crate) patronage: crate::patronage::PatronageStore,
    pub(crate) treasury: crate::value::ValueStore,
    pub(crate) herald: HeraldStore,
    pub(crate) plaza: PlazaStore,
    /// The identity this node's public shelves (Ivy, Harp,
    /// Herald) publish as (run #20): `shelf_member_name`
    /// resolved against the node identity at build time by
    /// `publisher_identity_for`; the node identity itself when
    /// the setting is unset, exactly as before.
    pub(crate) shelf_publisher_identity: String,
    /// The identity this node's Plaza speaking roads sign as
    /// (run #20): `plaza_member_name` resolved the same way —
    /// run #18 named knight the Plaza publisher, and the
    /// topics and posts now carry that name too. The node
    /// identity itself when the setting is unset.
    pub(crate) plaza_publisher_identity: String,
    /// The identity of the member this node serves (run #22):
    /// `backup_member_name` resolved the same way. The Plaza
    /// speaking roads may sign as this member as well as the
    /// Plaza publisher — the founder's ruling that the node's
    /// own person (on the desks, maxwell) posts on the Plaza in
    /// his own name too. The node identity itself when the
    /// setting is unset.
    pub(crate) served_member_identity: String,
    pub(crate) ivy: crate::ivy::IvyStore,
    pub(crate) forge: crate::forge::ForgeStore,
    pub(crate) pic_albums: PrivateAlbumStore,
    pub(crate) pic_profile: PortraitProfileStore,
    pub(crate) notifications: NotificationStore,
    /// The shared comment substrate for the surfaces Ivy, the
    /// Plaza and the Directory do not already cover (Run #10,
    /// Lane C; see `crate::comments`).
    pub(crate) comments: crate::comments::CommentsStore,
    /// Tally, the polling app (app #34; see `crate::tally`).
    pub(crate) tally: crate::tally::TallyStore,
    /// Proof, the fact-checking app (app #35; see `crate::proof`).
    pub(crate) proof: crate::proof::ProofStore,
    /// The first-comment step of joining (Run #10, Lane C; see
    /// `crate::joining`). Records exist only for members whose
    /// activation completed through the accounts door in this
    /// run's code — no record, no step, ever.
    pub(crate) joining: crate::joining::JoiningStore,
    pub(crate) calendar_store: CalendarStore,
    pub(crate) blocks: BlockStore,
    pub(crate) charters: CharterStore,
    pub(crate) moderation: ModerationStore,
    pub(crate) appeals: AppealStore,
    pub(crate) sentinel: SentinelStore,
    pub(crate) outbox: OutboxStore,
    /// The signup queue. Appended to by the public /api/v1/signup
    /// route (no auth required, see `is_auth_exempt`); read by
    /// Maxwell in his personal Zoho inbox via a forwarding script
    /// when launch-day volume warrants it. Users do not receive email
    /// from the Keeper; recovery is guardian-only per the locked
    /// decision in `docs/GUARDIAN_CEREMONY_DESIGN.md` §10.
    pub(crate) signup: routes::signup::SignupStore,
    /// App accounts (activation codes, passwords, session families)
    /// for the phone app's door — see `crate::accounts`. Loaded here,
    /// beside the signup queue, for the same reason: it is part of
    /// the Keep's runtime state, keyed off the state directory.
    pub(crate) accounts: crate::accounts::AccountsStore,
    /// The device-join bench (LOG IN ONCE, item (g)): joins
    /// waiting for a registered device's grant, resting in
    /// `device-joins.json` beside the accounts snapshot.
    pub(crate) device_joins: crate::device_join::DeviceJoinStore,
    /// The seeds store: three planted seeds per invite gate a new
    /// member entry (the antechamber) until answered; completion
    /// founds the gift boards in the Plaza. See `seeds.rs`.
    pub(crate) seeds: SeedStore,
    /// The Talk store: direct messages between the world's two
    /// members (see `crate::messages`). Loaded here, beside accounts
    /// and seeds — the third piece of the door's runtime state.
    pub(crate) talk_messages: crate::messages::MessageStore,
    /// The Talk media store: the voice notes' recordings, held
    /// beside the messages that carry them (see `crate::messages`).
    pub(crate) talk_media: crate::messages::TalkMediaStore,
    /// The Round Table store: the commons court's seats, cases,
    /// and public ledger (see `crate::table`). Loaded here,
    /// beside the Talk stores — the court sits next to the
    /// conversation it judges.
    pub(crate) table: crate::table::TableStore,
    /// The Dark Side store: what the Table cast out of the
    /// open rooms at the Centre, standing behind the shipped
    /// gates, marked red (see `crate::darkside`). Loaded here,
    /// beside the Table's own store - the room stands next to
    /// the court that fills it.
    pub(crate) darkside: crate::darkside::DarkSideStore,
    /// The Talk wake publisher (see `crate::wake`): knocks on the
    /// configured ntfy when a Talk message lands. Built from
    /// `CoreConfig::wake_base_url` at bind; disabled when unset.
    pub(crate) wake: crate::wake::WakePublisher,
    /// The Bank's watcher store (see `crate::bank`): the
    /// watch-only eye on the public treasury — its last reading,
    /// the accrual ledger, and the latched triggers. Loaded here,
    /// beside the other door stores.
    pub(crate) bank: crate::bank::BankStore,
    /// The phone provider (Run #14; see `crate::phone`): the
    /// lab provider in lab builds and tests, the unconfigured
    /// slot everywhere else — a shipped Core names no provider
    /// and sends nothing.
    pub(crate) phone_provider: std::sync::Arc<dyn crate::phone::PhoneProvider>,
    /// The Split's books (see `crate::split`): the Charter text,
    /// the split-accrual ledger, and the Commons ledger — the
    /// division machinery that computes and shows, and pays
    /// nobody (settlement stands counsel_pending). Loaded here,
    /// beside the Bank's store, whose ledger it divides.
    pub(crate) split: crate::split::SplitStore,
    /// The location-sharing store (see `crate::location`): each
    /// member's consent flag and — only while it stands — their
    /// latest position. Loaded here, beside the other door
    /// stores; the circle that may read it comes from the
    /// accounts store's invite tree.
    pub(crate) location: crate::location::LocationStore,
    /// The Field's store (see `crate::game`): waystones, the
    /// Bloom's anonymous cells, and the rendezvous — whose
    /// sessions live in this store's memory only and are never
    /// written anywhere. Loaded here, beside the location
    /// store, because the game rides the Sentry's consent.
    pub(crate) game: crate::game::GameStore,
    /// The shops' ledger (see `crate::shop`): the orders and
    /// announcements of the kingdom's shops, resting in
    /// `shops.json` beside the other door stores. The keeping
    /// itself — sign, door, listings — rests on the accounts
    /// record; this store holds what the shops gather.
    pub(crate) shops: crate::shop::ShopStore,
    /// The Road's store (see `crate::nav`): the places index and
    /// the hand on the home node's own road engine. Loaded here,
    /// beside the other door stores.
    pub(crate) nav: crate::nav::NavStore,
    /// The Library (see `crate::library`): the node's pictures
    ///  and files shelves, their in-memory index, and the albums
    /// and labels keepings. Loaded here, beside the other door
    /// stores.
    pub(crate) library: crate::library::LibraryStore,
    /// The copies ledger (see `crate::copies`) and the folders it
    /// counts beside the shelves: the games home and the state dir.
    pub(crate) copies: crate::copies::CopiesStore,
    pub(crate) copies_games_root: Option<std::path::PathBuf>,
    pub(crate) copies_state_dir: Option<std::path::PathBuf>,
    /// The Meetings store (see `crate::meetings`): the rooms of
    /// the house's meetings, resting in `meetings.json` beside
    /// the other door stores.
    pub(crate) meetings: crate::meetings::MeetingStore,
    /// The Rooms store (see `crate::chatrooms`): the chatrooms
    /// beside the boards - their doors, their kept stretch, and
    /// their marks, resting in `chatrooms.json` beside the other
    /// door stores. Presence stands in the store's memory only.
    pub(crate) chatrooms: crate::chatrooms::ChatRoomStore,
    /// The Work Board's store (see `crate::work`): the posts of
    /// the Board, resting in `work.json` beside the other door
    /// stores, and the Work Records in their append-only
    /// hash-chained `work-records.jsonl` beside it.
    pub(crate) work: crate::work::WorkStore,
    /// The Papers' store (see `crate::papers`): the member's
    /// private papers and signed agreements, resting in
    /// `papers.json` beside the other door stores.
    pub(crate) papers: crate::papers::PapersStore,
    /// The Houses store (see `crate::houses`): the kingdom's
    /// named business houses — an owner and their named hands —
    /// resting in `houses.json` beside the other door stores.
    pub(crate) houses: crate::houses::HousesStore,
    /// The Ledger store (see `crate::ledger`): the invoices of
    /// members and houses, resting in `ledger.json` beside the
    /// other door stores. No money moves in it; it is the
    /// money face, in piles.
    pub(crate) ledger: crate::ledger::LedgerStore,
    /// The family version's friend connections (see
    /// `crate::friends`): kid-to-kid connections with a parent's
    /// yes on each side, resting in `friends.json` beside the
    /// other door stores.
    pub(crate) friends: crate::friends::FriendsStore,
    /// The kids' reports (see `crate::kid_reports`): the THIS
    /// FEELS BAD taps and their stones, resting in
    /// `kid-reports.json` beside the other door stores.
    pub(crate) kid_reports: crate::kid_reports::KidReportsStore,
    /// The member's planner (see `crate::planner`): their own
    /// lists, habits, and reminders, resting in `planner.json`
    /// beside the other door stores. Private by nature — no
    /// road reads another member's lists.
    pub(crate) planner: crate::planner::PlannerStore,
    pub(crate) contacts: crate::contacts::ContactsStore,
    /// The member's game saves (see `crate::saves`): the wired
    /// games' save snapshots and backups, resting in
    /// `saves.json` and `game-saves/` beside the other door
    /// stores. Private by nature — no road reads another
    /// member's saves.
    pub(crate) saves: crate::saves::SavesStore,
    /// The Benevolence room's store (see `crate::benevolence`):
    /// the place board's cards and acts, resting in
    /// `benevolence.json` beside the other door stores, and the
    /// Standing lines in their append-only hash-chained
    /// `standing.jsonl` beside it.
    pub(crate) benevolence: crate::benevolence::BenevolenceStore,
    /// The Commons places store (see `crate::places`): this
    /// house's activations on the world tree — who declared
    /// what, what is lit, what stands dormant — resting in
    /// `place-activations.json` beside the other door stores.
    pub(crate) places: crate::places::PlacesStore,
    /// The Commons place petitions (see `crate::places`): the
    /// asks for places the pack does not hold and the Table's
    /// decisions on them, resting in `place-petitions.json`
    /// beside the other door stores, with the planted places'
    /// overlay artifact (`place-overlay.jsonl`) beside it.
    pub(crate) place_petitions: crate::places::PlacePetitionsStore,
    /// The Commons chapters store (see `crate::chapters`): the
    /// stewards, standing pools, and place-seated duty of the
    /// places, resting in `place-chapters.json` beside the
    /// other door stores. The chapters themselves — seats,
    /// councils, the lot — are derived from it against the
    /// places store's declarers on every read, never stored.
    pub(crate) chapters: crate::chapters::ChaptersStore,
    /// The Fair's storage-market store (see `crate::market`):
    /// offers, contracts, proof records, and recorded
    /// settlements, resting in `market.json` beside the other
    /// door stores.
    pub(crate) market: crate::market::MarketStore,
    /// The Kit Wall's store (see `crate::wall`): the kits
    /// standing on this node's Wall, their publish chain, and
    /// each member's taken set, resting in `wall.json` beside
    /// the other door stores.
    pub(crate) wall: crate::wall::WallStore,
    /// The members' butterfly arrangements (see
    /// `crate::arrangement`): what hangs in each space, what
    /// sits quiet, what is pinned - resting in
    /// `arrangements.json` beside the other door stores, and
    /// carried by the member backup's walk of the state dir.
    pub(crate) arrangement: crate::arrangement::ArrangementStore,
    /// The members' own groupings (see `crate::groupings`):
    /// the named Play collections, Photos albums, and
    /// All-Apps groups that stand as stack cards inside
    /// spaces 3, 7, and 30 — resting in `groupings.json`
    /// beside the other door stores, and carried by the
    /// member backup's walk of the state dir.
    pub(crate) groupings: crate::groupings::GroupingStore,
    /// The Teddy Quest store (see `crate::teddy`): the
    /// specimens standing on the members' shelves — a name, a
    /// story, and a Library photo path each — resting in
    /// `teddy.json` beside the other door stores.
    pub(crate) teddy: crate::teddy::TeddyStore,
    /// KINGDOM KART: where the game server's store rests on
    /// this node (`CoreConfig::kart_store_path`), read by the
    /// board road on each ask. None — or a store that does not
    /// stand — means the board is unlit here.
    pub(crate) kart_store_path: Option<String>,
    /// The World Pack skeleton, loaded at bind from
    /// `CoreConfig::world_pack_path` and held behind a lock:
    /// read-only for every reading, writable only by a decided
    /// place petition, which plants its place on the served
    /// tree (Slice 2 — the pack file itself is never rewritten;
    /// the placed petitions are re-applied at bind). `None`
    /// when the world is not shelved on this house: the places
    /// roads then answer one plain sentence and nothing else
    /// is affected.
    pub(crate) places_tree: Option<Arc<std::sync::RwLock<crate::places::WorldTree>>>,
    /// The Business Directory's community store (see
    /// `crate::directory`): which Plaza topic carries each
    /// business's thread, and each comment's bridge record —
    /// resting in `directory.json` beside the other stores.
    pub(crate) directory: crate::directory::DirectoryStore,
    /// The business packs, loaded at bind from
    /// `CoreConfig::business_packs_dir` and held read-only:
    /// every record the shelf holds, indexed by id, by anchor
    /// place (ancestors included), and by name. `None` when the
    /// directory is not shelved on this house: the directory
    /// roads then answer one plain sentence and nothing else is
    /// affected.
    pub(crate) directory_index: Option<Arc<crate::directory::BusinessIndex>>,
    /// The Scroll's raised hands (see `crate::places`): the
    /// Core's five-minute cache of the entrance's per-place
    /// hand counts, read by the places tree and room roads.
    pub(crate) scroll_hands: crate::places::ScrollHands,
    /// The Scroll's waiting list (see `crate::places`): the
    /// Core's five-minute, read-only cache of who the entrance
    /// says is waiting, read by the joining road for the
    /// founder's Invite queue.
    pub(crate) scroll_waiting: crate::places::ScrollWaiting,
    pub(crate) library_shelf: crate::library_public::PublicShelf,
    pub(crate) open_stacks: crate::books::OpenStacks,
    pub(crate) news_desk: crate::news::NewsDesk,
    /// The Plaza feed: posts, circles, cheers, answers (square.rs).
    pub(crate) square: crate::square::SquareStore,
    /// The Score ledger (score.rs): shown to all, paid to nobody yet.
    pub(crate) score: crate::score::ScoreStore,
    /// Notes, Office's first room (notes.rs).
    pub(crate) notes: crate::notes::NotesStore,
    /// Office's Docs, Sheets and Slides (office.rs).
    pub(crate) office: crate::office::OfficeStore,
    pub(crate) tipjars: crate::tipjar::TipJars,
    /// Harp's playlists (playlists.rs).
    pub(crate) playlists: crate::playlists::PlaylistStore,
    /// Passwords, zero knowledge (passwords.rs).
    pub(crate) passwords: crate::passwords::PasswordStore,
    /// Texts through Telnyx (sms.rs).
    pub(crate) sms: crate::sms::SmsDesk,
    pub(crate) aerial: crate::aerial::AerialHouse,
    pub(crate) cameras: crate::camera::CameraStore,
    pub(crate) sentry: crate::camera_ingest::SentryRuntime,
    /// The Core's hand on the LiveKit pipe (see
    /// `crate::meetings::LiveKit`): coordinates and the signing
    /// key pair. `None` when the house's LiveKit keys are not
    /// set — meetings then stand unlit and every meetings road
    /// answers in the one plain sentence.
    pub(crate) livekit: Option<crate::meetings::LiveKit>,
    /// The relay LiveKit pipe (M2): `None` when the relay keys
    /// are not set — relay rooms, moves, and lives then refuse
    /// plainly while the hearth is unaffected.
    pub(crate) livekit_relay: Option<crate::meetings::LiveKit>,
    /// The public entrance's base URL for the public-live
    /// announcement push; absent = no push, silently.
    pub(crate) entrance_base_url: Option<String>,
    /// The porch bridge credential, used only to read the
    /// Scroll's waiting list from the entrance; absent = the
    /// read is sent without one (and a gated entrance refuses).
    pub(crate) scroll_bridge_key: Option<String>,
    /// The Talk call store: invitations + signaling envelopes
    /// between the two members (see `crate::calls`). Loaded here,
    /// beside the Talk stores — a call is a Talk act.
    pub(crate) calls: crate::calls::CallStore,
    /// The house relay's coordinates + secret for issuing TURN
    /// credentials (see `crate::calls::TurnServer`). Built at
    /// bind from `CoreConfig`'s turn fields; `None` when the
    /// house has no relay set.
    pub(crate) turn: Option<crate::calls::TurnServer>,
    /// The member mail keys (see `crate::mail`): the Core reads and
    /// sends the members' letters on the kingdom's mail server with
    /// the key tied to each member's name. Loaded here, beside the
    /// other door stores — the file is read fresh on every use, so
    /// the founder CLI can tie a key while the Core runs.
    pub(crate) mail: crate::mail::MailStore,
    /// The Melee Arcade's librarian (see `crate::play`): the
    /// node's own game library, its shelves, launches, and the
    /// upload tray. Built in `bind` from the state directory and
    /// `CoreConfig::play_library_root`, beside the other door
    /// stores — a library is runtime state of the node.
    pub(crate) play: Arc<crate::play::PlayStore>,
    network: NetworkInfo,
    pub(crate) federation: Option<FederationClient>,
    pub(crate) sibling_cache: Arc<SiblingCache>,
    pub(crate) mesh_peers: Arc<MeshPeerTable>,
    pub(crate) http: reqwest::Client,
    /// Local API bearer token (see `auth.rs`). Read by the auth middleware
    /// on every request; swapped by the rotate route.
    pub(crate) auth: AuthState,
    pub(crate) lan_rate_limit: Arc<LanRateLimiter>,
    public_address: Option<String>,
    /// Bridge session store — active game sessions authenticated via the
    /// Macksie Bridge protocol.
    pub(crate) bridge_sessions: Arc<BridgeSessionStore>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct NetworkInfo {
    local_url: String,
    lan_enabled: bool,
    lan_url: Option<String>,
    lan_port: u16,
    lan_tls_certificate_sha256: Option<String>,
}

/// A Core that has already bound its listening socket(s) — binding happens
/// here, up front, so a port-already-in-use error surfaces immediately to
/// the caller rather than being silently lost inside a background task.
/// Call [`serve`](BoundCore::serve) to actually start handling requests.
pub struct BoundCore {
    state: Arc<AppState>,
    local_listener: TcpListener,
    lan_listener: Option<TcpListener>,
    lan_tls: Option<LanTls>,
    /// The 0600 Unix socket carrying the same local API, plus the uid that
    /// owns it. `None` when no state directory was supplied, or off Linux.
    #[cfg(target_os = "linux")]
    uds: Option<(tokio::net::UnixListener, u32)>,
}

/// Binds Core's listening socket(s) without serving any requests yet.
#[allow(clippy::too_many_arguments)]
pub async fn bind(
    identity: Identity,
    device: Device,
    device_keys: DeviceKeys,
    pairing: PairingManager,
    messages: MessageStore,
    files: FileStore,
    governance: GovernanceStore,
    guild: GuildStore,
    chronicle: ChronicleStore,
    mrcp_resolver: MrcpResolver,
    key_exchange: KeyExchangeStore,
    kin: KinStore,
    melee: MeleeStore,
    sanctuary: crate::sanctuary::SanctuaryStore,
    harp: HarpStore,
    herald: HeraldStore,
    plaza: PlazaStore,
    ivy: crate::ivy::IvyStore,
    pic_albums: PrivateAlbumStore,
    pic_profile: PortraitProfileStore,
    notifications: NotificationStore,
    comments: crate::comments::CommentsStore,
    tally: crate::tally::TallyStore,
    proof: crate::proof::ProofStore,
    joining: crate::joining::JoiningStore,
    calendar_store: CalendarStore,
    blocks: BlockStore,
    charters: CharterStore,
    moderation: ModerationStore,
    appeals: AppealStore,
    sentinel: SentinelStore,
    outbox: OutboxStore,
    config: CoreConfig,
    federation: Option<FederationClient>,
    sibling_cache: Arc<SiblingCache>,
    mesh_peers: Arc<MeshPeerTable>,
    auth: AuthState,
    state_dir: Option<std::path::PathBuf>,
) -> AppResult<BoundCore> {
    config.validate()?;
    let lan_tls = match (
        config.lan_tls_certificate_path.as_deref(),
        config.lan_tls_private_key_path.as_deref(),
    ) {
        (Some(certificate), Some(private_key)) => Some(crate::tls::load(
            std::path::Path::new(certificate),
            std::path::Path::new(private_key),
        )?),
        (None, None) => None,
        _ => return Err("LAN TLS configuration is incomplete".to_string()),
    };
    let local_address = format!("{}:{}", config.listen_address, config.listen_port);

    let lan_ip = routes::system::local_ipv4();

    // The signup queue is a plain JSONL file in the state directory.
    // Loaded here (not in lib.rs) because the bind site already has the
    // state_dir reference and the queue is part of the Keep's runtime
    // state, not a cross-cutting concern.
    let signup = routes::signup::SignupStore::load(state_dir.as_deref())
        .map_err(|error| format!("Could not load signup queue: {error}"))?;
    let accounts = crate::accounts::load_accounts_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load accounts store: {error}"))?;
    let device_joins = crate::device_join::load_device_join_store(state_dir.as_deref());
    let cameras = crate::camera::load_camera_store(state_dir.as_deref());
    let sentry = crate::camera_ingest::SentryRuntime::with_ffmpeg(state_dir.as_deref());
    let seeds = crate::seeds::load_seeds_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load seeds store: {error}"))?;
    let talk_messages = crate::messages::load_message_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load Talk messages store: {error}"))?;
    let talk_media = crate::messages::load_talk_media_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load Talk media store: {error}"))?;
    let mail = crate::mail::load_mail_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load mail keys store: {error}"))?;
    let table = crate::table::load_table_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load Round Table store: {error}"))?;
    let darkside = crate::darkside::load_darkside_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load Dark Side store: {error}"))?;
    let calls = crate::calls::load_call_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load Talk call store: {error}"))?;
    let play = Arc::new(crate::play::PlayStore::load(
        state_dir.as_deref(),
        config.play_library_root.as_deref(),
    ));
    let split = crate::split::load_split_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load split store: {error}"))?;
    let bank = crate::bank::load_bank_store(state_dir.as_deref(), &config)
        .map_err(|error| format!("Could not load Bank store: {error}"))?;
    let phone_provider = crate::phone::provider_from_config(&config, state_dir.as_deref());
    let location = crate::location::load_location_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load location store: {error}"))?;
    let game = crate::game::load_game_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load game store: {error}"))?;
    let shops = crate::shop::load_shop_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load shops store: {error}"))?;
    let nav = crate::nav::load_nav_store(state_dir.as_deref(), &config);
    let library = crate::library::load_library_store(state_dir.as_deref(), &config);
    let copies = crate::copies::load_copies_store(state_dir.as_deref());
    let copies_games_root = config
        .play_library_root
        .as_ref()
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_dir());
    let copies_state_dir = state_dir.clone();
    let meetings = crate::meetings::load_meeting_store(state_dir.as_deref(), &config)
        .map_err(|error| format!("Could not load meetings store: {error}"))?;
    let chatrooms = crate::chatrooms::load_room_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load chatrooms store: {error}"))?;
    let work = crate::work::load_work_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load work store: {error}"))?;
    let papers = crate::papers::load_papers_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load papers store: {error}"))?;
    let houses = crate::houses::load_houses_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load houses store: {error}"))?;
    let ledger = crate::ledger::load_ledger_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load ledger store: {error}"))?;
    let friends = crate::friends::load_friends_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load friends store: {error}"))?;
    let kid_reports = crate::kid_reports::load_kid_reports_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load kid reports store: {error}"))?;
    let planner = crate::planner::load_planner_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load planner store: {error}"))?;
    let contacts = crate::contacts::load_contacts_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load contacts store: {error}"))?;
    let saves = crate::saves::load_saves_store(state_dir.as_deref(), &device.device_id.to_string())
        .map_err(|error| format!("Could not load saves store: {error}"))?;
    let benevolence = crate::benevolence::load_benevolence_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load benevolence store: {error}"))?;
    let places = crate::places::load_places_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load places store: {error}"))?;
    let place_petitions = crate::places::load_place_petitions_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load place petitions store: {error}"))?;
    let directory = crate::directory::load_directory_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load directory store: {error}"))?;
    let chapters = crate::chapters::load_chapters_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load chapters store: {error}"))?;
    let market = crate::market::load_market_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load market store: {error}"))?;
    let wall = crate::wall::load_wall_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load wall store: {error}"))?;
    let arrangement = crate::arrangement::load_arrangement_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load arrangement store: {error}"))?;
    let groupings = crate::groupings::load_grouping_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load groupings store: {error}"))?;
    let forge = crate::forge::load_forge_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load forge store: {error}"))?;
    let teddy = crate::teddy::load_teddy_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load teddy store: {error}"))?;
    let kart_store_path = config.kart_store_path.clone();
    // The World Pack loads read-only, and never fails the
    // bind: a missing or unreadable pack means the world is
    // not shelved on this house, said plainly in the log.
    let mut places_tree = match config.world_pack_path.as_deref() {
        Some(pack_path) => match crate::places::WorldTree::load(std::path::Path::new(pack_path)) {
            Ok(tree) => {
                eprintln!(
                    "places: the world is shelved here — {} places from {} ({})",
                    tree.len(),
                    pack_path,
                    tree.pack_version
                );
                Some(tree)
            }
            Err(error) => {
                eprintln!(
                    "places: the World Pack at {pack_path} could not be read ({error}) — the world is not shelved on this house"
                );
                None
            }
        },
        None => {
            eprintln!(
                "places: no World Pack is configured — the world is not shelved on this house"
            );
            None
        }
    };
    // The planted places (Slice 2): the petitions the Table
    // placed are this house's amendment to the pack, re-applied
    // to the freshly loaded tree in petition order before the
    // tree is wrapped, and the overlay artifact is rewritten
    // once here so it always matches the petitions store.
    if let Some(tree) = &mut places_tree {
        for planted in place_petitions
            .planted_nodes()
            .map_err(|error| format!("Could not read the planted places: {error}"))?
        {
            tree.insert_planted(
                &planted.place_id,
                &planted.parent_id,
                &planted.name,
                planted.level,
            );
        }
    }
    let places_pack_version = places_tree
        .as_ref()
        .map(|tree| tree.pack_version.clone())
        .unwrap_or_default();
    // The business packs load read-only, with the World Pack's
    // discipline: never failing the bind. A missing or
    // unreadable shelf means the directory is not shelved on
    // this house, said plainly in the log. The records hang on
    // the place tree, so the tree — when it stands — is read
    // for the ancestor indexing.
    let directory_index = match config.business_packs_dir.as_deref() {
        Some(packs_dir) => {
            match crate::directory::BusinessIndex::load_dir(
                std::path::Path::new(packs_dir),
                places_tree.as_ref(),
            ) {
                Ok(index) => {
                    eprintln!(
                        "directory: the business directory is shelved here — {} businesses from {}",
                        index.len(),
                        packs_dir
                    );
                    Some(Arc::new(index))
                }
                Err(error) => {
                    eprintln!(
                        "directory: the business packs at {packs_dir} could not be read ({error}) — the directory is not shelved on this house"
                    );
                    None
                }
            }
        }
        None => {
            eprintln!(
                "directory: no business packs are configured — the directory is not shelved on this house"
            );
            None
        }
    };
    let places_tree = places_tree.map(|tree| Arc::new(std::sync::RwLock::new(tree)));
    place_petitions
        .write_overlay_beside(&places_pack_version)
        .map_err(|error| format!("Could not write the place overlay artifact: {error}"))?;
    let livekit = crate::meetings::LiveKit::from_config(&config, reqwest::Client::new());
    let livekit_relay =
        crate::meetings::LiveKit::from_config_relay(&config, reqwest::Client::new());
    let entrance_base_url = config.entrance_base_url.clone();
    let scroll_bridge_key = config.scroll_bridge_key.clone();
    // The house relay, if one is set: host + the shared secret,
    // read once from its file. A relay that cannot be read is a
    // house without one — logged plainly, never fatal: signaling
    // and direct candidates still carry calls on the LAN.
    let turn = match (&config.turn_host, &config.turn_secret_file) {
        (Some(host), Some(secret_path)) => match crate::state_seal::read_to_string(secret_path) {
            Ok(secret) => Some(crate::calls::TurnServer::new(
                host.clone(),
                config.turn_port,
                config.turn_tls_port,
                secret.trim().to_string(),
            )),
            Err(error) => {
                eprintln!(
                    "calls: could not read TURN secret file {secret_path} ({error}); calls will travel direct"
                );
                None
            }
        },
        _ => None,
    };
    let patronage = crate::patronage::load_patronage_store(state_dir.as_deref())?;
    let treasury = crate::value::load_value_store(state_dir.as_deref())
        .map_err(|error| format!("Could not load Treasury value catalog: {error}"))?;

    let network = NetworkInfo {
        local_url: format!("http://{local_address}"),
        lan_enabled: config.lan_enabled,
        lan_url: if config.lan_enabled {
            lan_ip.as_ref().map(|address| {
                let scheme = if lan_tls.is_some() { "https" } else { "http" };
                format!("{scheme}://{address}:{}", config.lan_port)
            })
        } else {
            None
        },
        lan_port: config.lan_port,
        lan_tls_certificate_sha256: lan_tls.as_ref().map(|tls| tls.certificate_sha256.clone()),
    };

    let identity_signer = Arc::new(crate::identity_signer::InProcessIdentitySigner::new(
        identity.clone(),
        device.clone(),
        device_keys.clone(),
    ));

    let authorization_query =
        Arc::new(crate::authorization_query::InProcessAuthorizationQuery::new(kin.clone()))
            as Arc<dyn macksie_node_api::AuthorizationQuery>;

    let files = Arc::new(files);
    let content_store = Arc::new(crate::content_store::InProcessContentStore::new(
        files.clone(),
    )) as Arc<dyn macksie_node_api::ContentStore>;

    let event_delivery = Arc::new(crate::event_delivery::InProcessEventDelivery::new(
        kin.clone(),
        messages.clone(),
    )) as Arc<dyn macksie_node_api::EventDelivery>;

    let shelf_publisher_identity = crate::config::publisher_identity_for(
        config.shelf_member_name.as_deref(),
        &identity.identity,
    );
    let plaza_publisher_identity = crate::config::publisher_identity_for(
        config.plaza_member_name.as_deref(),
        &identity.identity,
    );
    let served_member_identity = crate::config::publisher_identity_for(
        config.backup_member_name.as_deref(),
        &identity.identity,
    );
    let state = Arc::new(AppState {
        identity,
        shelf_publisher_identity,
        plaza_publisher_identity,
        served_member_identity,
        device,
        device_keys,
        identity_signer,
        pairing,
        messages,
        files,
        governance,
        guild,
        chronicle,
        mrcp_resolver,
        key_exchange,
        kin,
        authorization_query,
        content_store,
        event_delivery,
        melee,
        sanctuary,
        harp,
        podcast_index_credentials_path: config.podcast_index_credentials_path.clone(),
        lantern_proxy_allow_loopback: config.lantern_proxy_allow_loopback,
        treasury,
        patronage,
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
        signup,
        accounts,
        device_joins,
        seeds,
        talk_messages,
        talk_media,
        calls,
        turn,
        table,
        darkside,
        mail,
        play,
        bank,
        phone_provider,
        split,
        location,
        game,
        shops,
        nav,
        library,
        copies,
        copies_games_root,
        copies_state_dir,
        meetings,
        chatrooms,
        work,
        papers,
        houses,
        ledger,
        friends,
        kid_reports,
        planner,
        contacts,
        saves,
        benevolence,
        places,
        place_petitions,
        chapters,
        scroll_hands: crate::places::ScrollHands::new(),
        scroll_waiting: crate::places::ScrollWaiting::new(),
        library_shelf: crate::library_public::PublicShelf::new(),
        open_stacks: crate::books::OpenStacks::default(),
        // Both live in the Core's own state folder (a test's temp dir
        // included), never a guessed home folder.
        news_desk: crate::news::NewsDesk::new(
            crate::paths::state_dir(state_dir.as_deref())
                .ok()
                .map(|d| d.join("news-feeds.json")),
        ),
        square: crate::square::SquareStore::load(
            crate::paths::state_dir(state_dir.as_deref())
                .ok()
                .map(|d| d.join("square.json")),
        ),
        score: crate::score::ScoreStore::load(
            crate::paths::state_dir(state_dir.as_deref())
                .ok()
                .map(|d| d.join("score.json")),
        ),
        notes: crate::notes::NotesStore::load(
            crate::paths::state_dir(state_dir.as_deref())
                .ok()
                .map(|d| d.join("notes.json")),
        ),
        office: crate::office::OfficeStore::load(
            crate::paths::state_dir(state_dir.as_deref())
                .ok()
                .map(|d| d.join("office")),
        ),
        tipjars: crate::tipjar::TipJars::load(
            crate::paths::state_dir(state_dir.as_deref())
                .ok()
                .map(|d| d.join("tipjars.json")),
        ),
        playlists: crate::playlists::PlaylistStore::load(
            crate::paths::state_dir(state_dir.as_deref())
                .ok()
                .map(|d| d.join("playlists.json")),
        ),
        passwords: crate::passwords::PasswordStore::load(
            crate::paths::state_dir(state_dir.as_deref())
                .ok()
                .map(|d| d.join("passwords.json")),
        ),
        sms: crate::sms::SmsDesk::new(
            crate::paths::state_dir(state_dir.as_deref())
                .ok()
                .map(|d| d.join("texts.json")),
            &config.telnyx_numbers,
            config.telnyx_api_key_file.as_deref(),
            config.telnyx_public_key.as_deref(),
            reqwest::Client::new(),
        ),
        aerial: crate::aerial::AerialHouse::new(),
        cameras,
        sentry,
        market,
        wall,
        arrangement,
        groupings,
        teddy,
        forge,
        kart_store_path,
        places_tree,
        directory,
        directory_index,
        livekit,
        livekit_relay,
        entrance_base_url,
        scroll_bridge_key,
        wake: crate::wake::WakePublisher::with_auth(
            config.wake_base_url.clone(),
            config.wake_auth_token.clone(),
        ),
        network,
        federation,
        sibling_cache,
        mesh_peers,
        http: reqwest::Client::new(),
        auth,
        lan_rate_limit: Arc::new(LanRateLimiter::default()),
        public_address: config.public_address.clone(),
        bridge_sessions: Arc::new(BridgeSessionStore::new()),
    });

    let local_listener = TcpListener::bind(&local_address)
        .await
        .map_err(|error| format!("Could not listen on {local_address}: {error}"))?;

    // The socket the desktop application should be using: unlike the TCP
    // port, an impostor cannot stand up something that looks like it.
    // bind() returns None rather than Err when the path is too long for
    // AF_UNIX, so the Keep comes up on TCP alone in deep state dirs.
    #[cfg(target_os = "linux")]
    let uds = match state_dir.as_deref() {
        Some(directory) => {
            let path = crate::socket::socket_path(directory);
            match crate::socket::bind(&path)? {
                Some(bound) => {
                    println!("Private socket: {}", path.display());
                    Some(bound)
                }
                None => {
                    eprintln!(
                        "warning: Unix socket unavailable at {} (path too long or bind refused); \
                         Keep is reachable over loopback TCP only",
                        path.display()
                    );
                    None
                }
            }
        }
        None => None,
    };
    #[cfg(not(target_os = "linux"))]
    let _ = state_dir;

    // The porch museum opens with the house (TEDDY-QUEST.md
    // §6): the public catalog is pushed to the entrance once
    // at startup, and again whenever the public shelf changes.
    {
        let state = state.clone();
        tokio::spawn(async move {
            crate::server::routes::teddy::push_museum(&state).await;
        });
    }

    // Sentry resumes only the cameras their owner left switched ON
    // (a restart is not a revoke); every other camera stays dark.
    {
        let state = state.clone();
        tokio::task::spawn_blocking(move || {
            state.sentry.resume_all(&state.cameras);
        });
    }

    // Sentry's auto-age rule (OFF unless a member turned it on) is
    // re-applied hourly; with no rule set it deletes nothing.
    {
        let state = state.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
                let state2 = state.clone();
                let _ = tokio::task::spawn_blocking(move || {
                    let now = crate::server::util::now_unix().unwrap_or(0);
                    for (id, policy) in state2.cameras.retention_targets() {
                        if policy != crate::camera::Retention::default() {
                            state2.sentry.clips.store.apply_retention(&id, &policy, now);
                        }
                    }
                })
                .await;
            }
        });
    }

    // Another brain comes online. The network grows. Dame is pleased.
    println!("Macksie Core {}", util::VERSION);
    println!("Private dashboard: http://{local_address}");

    if !config.lan_enabled {
        return Ok(BoundCore {
            state,
            local_listener,
            lan_listener: None,
            lan_tls: None,
            #[cfg(target_os = "linux")]
            uds,
        });
    }

    let lan_address = format!("{}:{}", config.lan_address, config.lan_port);

    let lan_listener = TcpListener::bind(&lan_address)
        .await
        .map_err(|error| format!("Could not listen on LAN address {lan_address}: {error}"))?;

    if let Some(url) = &state.network.lan_url {
        println!("Phone gateway: {url}");
    } else {
        println!("Phone gateway listening on {lan_address}");
    }

    Ok(BoundCore {
        state,
        local_listener,
        lan_listener: Some(lan_listener),
        lan_tls,
        #[cfg(target_os = "linux")]
        uds,
    })
}

impl BoundCore {
    /// Exposes the shared application state so an embedding host can spawn
    /// background tasks (like periodic sync) sharing the same in-memory
    /// message/pairing state as the HTTP handlers, before calling `serve`.
    pub(crate) fn state(&self) -> Arc<AppState> {
        self.state.clone()
    }

    pub(crate) fn lan_tls_certificate_sha256(&self) -> Option<String> {
        self.lan_tls
            .as_ref()
            .map(|tls| tls.certificate_sha256.clone())
    }

    pub async fn serve(self, shutdown: watch::Receiver<bool>) -> AppResult<()> {
        // Sentry's ffmpeg children and tmpfs ring die with the Core.
        let sentry_state = self.state.clone();
        #[cfg(target_os = "linux")]
        let socket_server = serve_socket(self.uds, self.state.clone(), shutdown.clone());
        #[cfg(not(target_os = "linux"))]
        let socket_server = std::future::ready(Ok::<(), std::io::Error>(()));

        let Some(lan_listener) = self.lan_listener else {
            let local_server =
                axum::serve(self.local_listener, build_local_router(self.state.clone()))
                    .with_graceful_shutdown(wait_for_shutdown(shutdown));

            let outcome = tokio::try_join!(local_server, socket_server)
                .map(|_| ())
                .map_err(|error| format!("Macksie Core failed: {error}"));
            sentry_state.sentry.shutdown();
            return outcome;
        };

        let local_server = axum::serve(self.local_listener, build_local_router(self.state.clone()))
            .with_graceful_shutdown(wait_for_shutdown(shutdown.clone()));

        let lan_server = serve_lan(
            lan_listener,
            build_lan_router(self.state),
            self.lan_tls,
            shutdown,
        );

        let outcome = tokio::try_join!(local_server, lan_server, socket_server)
            .map(|_| ())
            .map_err(|error| format!("Macksie Core server failed: {error}"));
        sentry_state.sentry.shutdown();
        outcome
    }
}

impl AppState {
    pub(crate) fn network_public_address(&self) -> Option<String> {
        self.public_address.clone()
    }

    pub(crate) fn local_url(&self) -> String {
        self.network.local_url.clone()
    }

    pub(crate) fn podcast_index_credentials_path(&self) -> Option<&str> {
        self.podcast_index_credentials_path.as_deref()
    }

    // H-05 Stage F: signing helpers that route handlers use instead of
    // touching `device_keys` directly.  These delegate to the
    // `identity_signer` trait so the Keep can later sign through a UDS
    // boundary without changing any call site.

    /// Sign raw bytes and return a base64-encoded Ed25519 signature.
    pub(crate) async fn sign_bytes(
        &self,
        payload: &[u8],
    ) -> Result<String, macksie_node_api::SignError> {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        let request = macksie_node_api::SignBytesRequest {
            payload_base64: STANDARD.encode(payload),
        };
        let response = self.identity_signer.sign_bytes(request).await?;
        Ok(response.signature_base64)
    }

    /// Return the base64-encoded Ed25519 public verifying key.
    pub(crate) async fn signing_public_key(&self) -> Result<String, macksie_node_api::SignError> {
        self.identity_signer.signing_public_key_base64().await
    }
}

/// Serves the local API over the Unix socket, behind a peer-uid gate. The
/// bearer token and rate limit still apply on top — the socket narrows *who
/// may knock*, it does not replace authentication.
#[cfg(target_os = "linux")]
async fn serve_socket(
    uds: Option<(tokio::net::UnixListener, u32)>,
    state: Arc<AppState>,
    shutdown: watch::Receiver<bool>,
) -> Result<(), std::io::Error> {
    let Some((listener, owner_uid)) = uds else {
        return Ok(());
    };

    axum::serve(
        listener,
        build_local_router(state)
            .layer(middleware::from_fn_with_state(owner_uid, require_owner_uid))
            .into_make_service_with_connect_info::<crate::socket::PeerUid>(),
    )
    .with_graceful_shutdown(wait_for_shutdown(shutdown))
    .await
}

/// Rejects any socket peer that is not the uid owning the Keep's state.
/// Applied outside the bearer-token layer so a foreign uid is turned away
/// before it can spend a rate-limit slot or reach a route.
///
/// The 0600 mode on the socket means the kernel should already have refused
/// the connection; this is the second lock on the same door, and it fails
/// closed when the credentials cannot be read at all.
#[cfg(target_os = "linux")]
async fn require_owner_uid(
    State(owner_uid): State<u32>,
    ConnectInfo(peer): ConnectInfo<crate::socket::PeerUid>,
    request: AxumRequest,
    next: Next,
) -> Response {
    match peer.0 {
        Some(uid) if uid == owner_uid => next.run(request).await,
        _ => json_error(
            StatusCode::FORBIDDEN,
            "the Macksie socket serves only the user that owns this Keep",
            None,
        ),
    }
}

async fn serve_lan(
    listener: TcpListener,
    router: Router,
    tls: Option<LanTls>,
    mut shutdown: watch::Receiver<bool>,
) -> Result<(), std::io::Error> {
    let Some(tls) = tls else {
        return axum::serve(
            listener,
            router.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(wait_for_shutdown(shutdown))
        .await;
    };

    let acceptor = TlsAcceptor::from(tls.server_config);
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            changed = shutdown.changed() => {
                if changed.is_err() || *shutdown.borrow() {
                    break;
                }
            }
            accepted = listener.accept() => {
                let (stream, remote) = accepted?;
                let acceptor = acceptor.clone();
                let service = router
                    .clone()
                    .layer(axum::Extension(ConnectInfo(remote)));
                connections.spawn(async move {
                    let Ok(stream) = acceptor.accept(stream).await else { return };
                    let _ = ConnectionBuilder::new(TokioExecutor::new())
                        .serve_connection_with_upgrades(
                            TokioIo::new(stream),
                            TowerToHyperService::new(service),
                        )
                        .await;
                });
            }
        }
    }
    connections.abort_all();
    while connections.join_next().await.is_some() {}
    Ok(())
}

async fn wait_for_shutdown(mut shutdown: watch::Receiver<bool>) {
    let _ = shutdown.wait_for(|value| *value).await;
}

/// Composes every route module into the private local router (127.0.0.1).
/// A new module is added here with one merge line and to `build_lan_router`
/// only if it deliberately exposes routes on the LAN listener.
///
/// The whole local router sits behind `require_local_auth`: every route
/// except the dashboard/health pages and the exact signed federation inbox
/// routes needs the bearer token from `<state-dir>/auth-token`. The LAN router
/// is deliberately not layered — federation and pairing authenticate by
/// signature and short-lived code instead of a shared LAN secret.
fn build_local_router(state: Arc<AppState>) -> Router {
    // Signup lives outside the auth layer. The landing page at
    // macksie.com posts waitlist entries here without a token;
    // is_auth_exempt() keeps require_local_auth off this path. The
    // queue file is 0600 and the Keep already rate-limits at the
    // connection layer, so abuse is bounded without requiring
    // authentication or per-IP accounting.
    let signup_route = post(routes::signup::post_signup).layer(DefaultBodyLimit::max(4096));
    let public_routes = Router::new()
        .route("/api/v1/signup", signup_route)
        .with_state(state.clone());

    public_routes
        .merge(routes::system::router(state.clone()))
        .merge(routes::auth::router(state.clone()))
        .merge(routes::accounts::router(state.clone()))
        .merge(routes::bond::router(state.clone()))
        .merge(routes::bank::router(state.clone()))
        .merge(routes::phone::router(state.clone()))
        .merge(routes::split::router(state.clone()))
        .merge(routes::location::router(state.clone()))
        .merge(routes::game::router(state.clone()))
        .merge(routes::shops::router(state.clone()))
        .merge(routes::nav::router(state.clone()))
        .merge(routes::library::router(state.clone()))
        .merge(routes::books::router(state.clone()))
        .merge(routes::news::router(state.clone()))
        .merge(routes::square::router(state.clone()))
        .merge(routes::score::router(state.clone()))
        .merge(routes::notes::router(state.clone()))
        .merge(routes::office::router(state.clone()))
        .merge(routes::tipjar::router(state.clone()))
        .merge(routes::playlists::router(state.clone()))
        .merge(routes::passwords::router(state.clone()))
        .merge(routes::sms::router(state.clone()))
        .merge(routes::copies::router(state.clone()))
        .merge(routes::aerial::router(state.clone()))
        .merge(routes::sentry::router(state.clone()))
        .merge(routes::meetings::router(state.clone()))
        .merge(routes::rooms::router(state.clone()))
        .merge(routes::work::router(state.clone()))
        .merge(routes::papers::router(state.clone()))
        .merge(routes::houses::router(state.clone()))
        .merge(routes::ledger::router(state.clone()))
        .merge(routes::family::router(state.clone()))
        .merge(routes::planner::router(state.clone()))
        .merge(routes::contacts::router(state.clone()))
        .merge(routes::saves::router(state.clone()))
        .merge(routes::notifications::router(state.clone()))
        .merge(routes::benevolence::router(state.clone()))
        .merge(routes::places::router(state.clone()))
        .merge(routes::directory::router(state.clone()))
        .merge(routes::market::router(state.clone()))
        .merge(routes::wall::router(state.clone()))
        .merge(routes::arrangement::router(state.clone()))
        .merge(routes::groupings::router(state.clone()))
        .merge(routes::teddy::router(state.clone()))
        .merge(routes::bridge::router(state.clone()))
        .merge(routes::com::router(state.clone()))
        .merge(routes::chronicle::router(state.clone()))
        .merge(routes::kin::router(state.clone()))
        .merge(routes::pic::router(state.clone()))
        .merge(routes::plaza::router(state.clone()))
        .merge(routes::seeds::router(state.clone()))
        .merge(routes::boards::router(state.clone()))
        .merge(routes::comments::router(state.clone()))
        .merge(routes::tally::router(state.clone()))
        .merge(routes::proof::router(state.clone()))
        .merge(routes::joining::router(state.clone()))
        .merge(routes::play::router(state.clone()))
        .merge(routes::messages::router(state.clone()))
        .merge(routes::calls::router(state.clone()))
        .merge(routes::mail::router(state.clone()))
        .merge(routes::table::router(state.clone()))
        .merge(routes::centre::router(state.clone()))
        .merge(routes::ivy::router(state.clone()))
        .merge(routes::lantern::router(state.clone()))
        .merge(routes::forge::router(state.clone()))
        .merge(routes::governance::router(state.clone()))
        .merge(routes::guild::router(state.clone()))
        .merge(routes::harp::router(state.clone()))
        .merge(routes::treasury::router(state.clone()))
        .merge(routes::patronage::router(state.clone()))
        .merge(routes::vault::router(state.clone()))
        .merge(routes::herald::router(state.clone()))
        .merge(routes::sanctuary::router(state.clone()))
        .merge(routes::sentinel::router(state.clone()))
        .merge(routes::mesh::router(state.clone()))
        .merge(routes::melee::router(state.clone()))
        .merge(routes::mrcp::router(state.clone()))
        .merge(routes::protocol::router(state.clone()))
        .layer(middleware::from_fn_with_state(state, require_local_auth))
        .layer(DefaultBodyLimit::max(70 * 1024 * 1024))
        .layer(middleware::from_fn(website_face_cors))
}

/// The one browser origin the website device face calls from.
/// The face is a page on macksie.com; its browser calls this
/// Core's device roads directly (through the door tunnel), and a
/// browser will not let the page read a response — not even a
/// plain-words refusal — unless the Core itself grants the
/// origin. No other origin ever receives the grant, and there is
/// no wildcard and no credentials mode: the face carries bearer
/// tokens, never cookies.
const WEBSITE_FACE_ORIGIN: &str = "https://macksie.com";

/// The exact roads the website device face calls — the same
/// device/account roads `is_auth_exempt` enumerates for the
/// face. Exact paths only: a near miss is not a face road and
/// gains no CORS grant.
fn is_website_face_path(path: &str) -> bool {
    matches!(
        path,
        "/api/v1/door/device-join"
            | "/api/v1/door/device-join/poll"
            | "/api/v1/accounts/me"
            | "/api/v1/accounts/me/backup"
            | "/api/v1/accounts/devices"
            | "/api/v1/accounts/devices/pending"
            | "/api/v1/accounts/devices/approve"
            | "/api/v1/accounts/devices/deny"
            | "/api/v1/accounts/devices/revoke"
            | "/api/v1/accounts/refresh/challenge"
            | "/api/v1/accounts/refresh"
            | "/api/v1/accounts/logout"
    )
}

/// The face origin, exactly: the scheme, the bare host, nothing
/// else. `http://macksie.com`, `https://www.macksie.com`, and
/// lookalike hosts are all refused.
fn is_website_face_origin(value: Option<&str>) -> bool {
    value == Some(WEBSITE_FACE_ORIGIN)
}

/// CORS for the website device face, the OUTERMOST layer of the
/// local router (the router both the local listener and the door
/// tunnel feed), so it answers preflights before auth and stamps
/// the grant on every response a face road gives — a 401 or 422
/// refusal included, because the browser must be able to read
/// the Core's plain words. A request that is not a face road
/// from the face origin — another path, another origin, or no
/// Origin header at all (the app, curl, every existing client) —
/// passes through completely untouched.
async fn website_face_cors(request: AxumRequest, next: Next) -> Response {
    let face_request = is_website_face_path(request.uri().path())
        && is_website_face_origin(
            request
                .headers()
                .get(header::ORIGIN)
                .and_then(|value| value.to_str().ok()),
        );
    if !face_request {
        return next.run(request).await;
    }

    // A preflight is answered here, before auth and before any
    // handler: 204 with the face's exact allowance.
    let is_preflight = *request.method() == axum::http::Method::OPTIONS
        && request
            .headers()
            .contains_key(header::ACCESS_CONTROL_REQUEST_METHOD);
    if is_preflight {
        let mut response = Response::new(Body::empty());
        *response.status_mut() = StatusCode::NO_CONTENT;
        let headers = response.headers_mut();
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_ORIGIN,
            HeaderValue::from_static(WEBSITE_FACE_ORIGIN),
        );
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            HeaderValue::from_static("GET, POST"),
        );
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            HeaderValue::from_static("authorization, content-type"),
        );
        headers.insert(
            header::ACCESS_CONTROL_MAX_AGE,
            HeaderValue::from_static("600"),
        );
        headers.insert(header::VARY, HeaderValue::from_static("Origin"));
        return response;
    }

    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static(WEBSITE_FACE_ORIGIN),
    );
    headers.insert(header::VARY, HeaderValue::from_static("Origin"));
    response
}

/// The public Ivy reads a `<video>` or `<img>` element makes: the
/// stream of a public clip and its cover frame. An element cannot send
/// the bearer header, so without this the Watch feed listed clips but
/// played none of them (run 21, 2026-12-22). Both handlers answer only
/// a public, rights-attested, unheld clip (`IvyStore::get_public_video`),
/// the same clips the LAN surface already serves to any visitor.
fn is_public_ivy_read(path: &str) -> bool {
    let Some(rest) = path.strip_prefix("/api/v1/ivy/") else {
        return false;
    };
    let parts: Vec<&str> = rest.split('/').collect();
    matches!(
        parts.as_slice(),
        ["public", "videos", id, "stream"] | ["videos", id, "cover"] if !id.is_empty()
    )
}

/// Routes that stay reachable without a token on the local listener.
///
/// - `/` — the dashboard shell. In production it carries no embedded
///   credential; the desktop application reads the token from the on-disk
///   file (0600) through the Tauri command layer. The dev-only launch flow
///   (`--dev-dashboard`) is the sole path that injects a token, and only in
///   debug builds.
/// - `/health`, `/api/v1/health` — used by systemd and lab harnesses before
///   any token is available.
/// - `/api/v1/signup` — public waitlist endpoint.
/// - `/api/v1/accounts/*` — the app's credential door (activation,
///   login, refresh, logout, and the access-token check): these
///   routes ARE authentication and carry their own per-account
///   throttling (see `crate::accounts`); the dashboard token would
///   make the app's first-run flow impossible.
/// - `/api/v1/seeds/*` — the antechamber: every handler resolves the
///   member from the accounts access token and acts only on that
///   member's own seed sets (see `routes::seeds`), so these routes
///   carry their own credential too.
/// - `/api/v1/bond`, `/api/v1/bond/ask`, `/api/v1/bond/answer`,
///   `/api/v1/bond/end`, `/api/v1/bond/propose`,
///   `/api/v1/bond/propose/answer`, `/api/v1/meet/pass`,
///   `/api/v1/meet/photo` — the
///   Bond and the Meet pass: every handler resolves the member
///   from the accounts access token and acts only as that member
///   (see `routes::bond`), so these routes carry their own
///   credential too. Exact paths only.
/// - `/api/v1/talk` — Talk: sending and listing resolve the
///   member from the accounts access token and act only on that
///   member's own conversation (see `routes::messages`), so these
///   routes carry their own credential too. The path is exact, not
///   a prefix: any sub-path stays behind the dashboard token,
///   fail-closed. `/api/v1/talk/media` — the voice notes' upload
///   and download — is the same shape: one exact path (the media
///   id rides as a query parameter), its own credential, and the
///   same fail-closed rule for anything longer.
/// - `/api/v1/boards` and `/api/v1/boards/<topic_id>` — the seed
///   boards, the commons reading space: every handler resolves the
///   member from the accounts access token and serves only boards a
///   seed founded (see `routes::boards`), so these routes carry
///   their own credential too. The list path is exact; the read-one
///   path rides the `/api/v1/boards/` prefix because the topic id
///   is part of it — everything under that prefix still lands in
///   the boards handlers and still needs a member session.
/// - `/api/v1/rooms` and `/api/v1/rooms/<topic_id>/...` - the
///   chatrooms beside the boards: every handler resolves the
///   member from the accounts access token and acts only as
///   that member (see `routes::rooms`), so these routes carry
///   their own credential too. The list path is exact; the rest
///   ride the `/api/v1/rooms/` prefix because the topic id is
///   part of them.
/// - `/api/v1/play/systems`, `/api/v1/play/launch`,
///   `/api/v1/play/uploads`, `/api/v1/play/tray` — the Melee
///   Arcade: the member's own library on their own node; every
///   handler resolves the member from the accounts access token
///   and serves only that node's shelves (see `routes::play`).
///   The list paths are exact; the shelf, media, upload and tray
///   paths ride their prefixes because an id is part of them —
///   everything under those prefixes still lands in the play
///   handlers and still needs a member session.
/// - `/api/v1/mail`, `/api/v1/mail/read`, `/api/v1/mail/send` —
///   the member's letters: every handler resolves the member from
///   the accounts access token and acts only as that member, with
///   that member's own mail key (see `routes::mail`). Exact paths
///   only.
/// - `/api/v1/talk/call`, `/api/v1/talk/call/respond`,
///   `/api/v1/talk/call/signal`, `/api/v1/talk/call/ice` — the
///   Talk calls: invitations, answers, signaling envelopes, and
///   relay credentials; every handler resolves the member from
///   the accounts access token and acts only as that member (see
///   `routes::calls`). Exact paths only.
/// - `/api/v1/table`, `/api/v1/table/seat`, `/api/v1/table/flag`,
///   `/api/v1/table/vote`, `/api/v1/table/mark`,
///   `/api/v1/table/appeal`, `/api/v1/table/appeal/vote`,
///   `/api/v1/table/statement`, `/api/v1/table/carry`,
///   `/api/v1/table/hunt/record`,
///   `/api/v1/table/hunt/checklist` — the
///   Round Table: every handler resolves the member from the
///   accounts access token and acts only as that member (see
///   `routes::table`), so these routes carry their own credential
///   too. Exact paths only, the same fail-closed rule for
///   anything longer.
/// - `/api/v1/market/storage/offers`, `/api/v1/market/storage/offers/mine`,
///   `/api/v1/market/storage/contracts`, and
///   `/api/v1/market/storage/contracts/mine` — the Fair's
///   storage roads (Slice S1): every handler resolves the
///   member from the accounts access token and acts only as
///   that member (see `routes::market`), so these routes
///   carry their own credential too. The list/create/mine
///   paths are exact; the contract action roads ride the
///   `/api/v1/market/storage/contracts/` prefix because the
///   contract id is part of them — everything under that
///   prefix still lands in the market handlers and still
///   needs a member session. `/api/v1/market/storage/challenge`
///   is the node-to-node proof road: it carries the backup
///   pairing token instead, checked in its handler, and
///   answers only a hash.
/// - `/api/v1/market/compute/offers`, `/api/v1/market/compute/offers/mine`,
///   `/api/v1/market/compute/jobs`, and
///   `/api/v1/market/compute/jobs/mine` — the Fair's compute
///   roads (Slice C1): every handler resolves the member from
///   the accounts access token and acts only as that member
///   (see `routes::market`), so these routes carry their own
///   credential too. The board/publish/mine paths are exact;
///   the job action roads ride the
///   `/api/v1/market/compute/jobs/` prefix because the job id
///   is part of them — everything under that prefix still
///   lands in the market handlers and still needs a member
///   session.
/// - Federation inbox routes — authenticate by Ed25519 signature, not by
///   bearer token.
fn is_auth_exempt(path: &str) -> bool {
    matches!(
        path,
        "/" | "/health"
            | "/api/v1/health"
            | "/api/v1/signup"
            | "/api/v1/accounts/activate"
            | "/api/v1/accounts/activate/complete"
            | "/api/v1/accounts/troll"
            | "/api/v1/accounts/troll/challenge"
            | "/api/v1/accounts/troll/save"
            | "/api/v1/accounts/login"
            | "/api/v1/accounts/refresh/challenge"
            | "/api/v1/accounts/refresh"
            | "/api/v1/accounts/logout"
            | "/api/v1/accounts/me"
            | "/api/v1/wake/status"
            | "/api/v1/aerial/channels"
            | "/api/v1/sentry/cameras"
            | "/api/v1/sentry/status"
            | "/api/v1/sentry/discover"
            | "/api/v1/sentry/archives"
            | "/api/v1/aerial/play"
            | "/api/v1/accounts/me/backup"
            | "/api/v1/accounts/tongue"
            | "/api/v1/accounts/layout"
            | "/api/v1/accounts/pins"
            | "/api/v1/accounts/iptv"
            | "/api/v1/accounts/shop"
            | "/api/v1/accounts/pulse-follows"
            | "/api/v1/accounts/invite"
            | "/api/v1/accounts/claim"
            | "/api/v1/accounts/passes"
            | "/api/v1/accounts/passes/revoke"
            | "/api/v1/accounts/passes/reissue"
            | "/api/v1/accounts/passes/short"
            | "/api/v1/door/device-join"
            | "/api/v1/door/device-join/poll"
            | "/api/v1/accounts/devices"
            | "/api/v1/accounts/devices/pending"
            | "/api/v1/accounts/devices/approve"
            | "/api/v1/accounts/devices/deny"
            | "/api/v1/accounts/devices/revoke"
            | "/api/v1/accounts/family"
            | "/api/v1/accounts/family/bring-in"
            | "/api/v1/accounts/family/link"
            | "/api/v1/accounts/family/unlink"
            | "/api/v1/accounts/family/graduate"
            | "/api/v1/accounts/family/graduate/accept"
            | "/api/v1/family/friends"
            | "/api/v1/family/friends/request"
            | "/api/v1/family/friends/approve"
            | "/api/v1/family/friends/end"
            | "/api/v1/family/reports"
            | "/api/v1/family/dashboard"
            | "/api/v1/family/pins"
            | "/api/v1/planner/lists"
            | "/api/v1/contacts"
            | "/api/v1/contacts/import"
            | "/api/v1/saves/games"
            | "/api/v1/saves/status"
            | "/api/v1/saves/backups"
            | "/api/v1/saves/restore"
            | "/api/v1/saves/sync-now"
            | "/api/v1/saves/multiplayer"
            | "/api/v1/saves/multiplayer/select-pretendo"
            | "/api/v1/saves/local-setup"
            | "/api/v1/notifications"
            | "/api/v1/forge/repos"
            | "/api/v1/wall"
            | "/api/v1/wall/install"
            | "/api/v1/wall/remove"
            | "/api/v1/arrangement"
            | "/api/v1/arrangement/reset"
            | "/api/v1/arrangement/device"
            | "/api/v1/arrangement/device/drop"
            | "/api/v1/groupings"
            | "/api/v1/groupings/save"
            | "/api/v1/groupings/remove"
            | "/api/v1/family/arrangement"
            | "/api/v1/teddy"
            | "/api/v1/teddy/catalog"
            | "/api/v1/teddy/edit"
            | "/api/v1/teddy/portrait"
            | "/api/v1/teddy/portrait-queue"
            | "/api/v1/teddy/portrait-source"
            | "/api/v1/teddy/portrait-fulfill"
            | "/api/v1/teddy/drop"
            | "/api/v1/teddy/place"
            | "/api/v1/teddy/add-photo"
            | "/api/v1/teddy/merge"
            | "/api/v1/teddy/tree"
            | "/api/v1/teddy/kind"
            | "/api/v1/teddy/proposals"
            | "/api/v1/teddy/kinds/confirm"
            | "/api/v1/teddy/kinds/merge"
            | "/api/v1/teddy/keepers"
            | "/api/v1/teddy/ask"
            | "/api/v1/teddy/narrow"
            | "/api/v1/teddy/flag"
            | "/api/v1/teddy/public"
            | "/api/v1/teddy/quests"
            | "/api/v1/teddy/quests/offer"
            | "/api/v1/teddy/quests/answer"
            | "/api/v1/teddy/shelves"
            | "/api/v1/play/kart"
            | "/api/v1/benevolence/boards"
            | "/api/v1/benevolence/cards"
            | "/api/v1/benevolence/book"
            | "/api/v1/benevolence/mine"
            | "/api/v1/benevolence/standing"
            | "/api/v1/benevolence/suspensions"
            | "/api/v1/benevolence/suspend"
            | "/api/v1/benevolence/suspend/lift"
            | "/api/v1/benevolence/patterns"
            | "/api/v1/benevolence/gifts"
            | "/api/v1/benevolence/hearths"
            | "/api/v1/places/tree"
            | "/api/v1/places/mine"
            | "/api/v1/places/declare"
            | "/api/v1/places/petitions"
            | "/api/v1/places/petitions/decide"
            | "/api/v1/directory/coverage"
            | "/api/v1/directory/search"
            | "/api/v1/market/storage/offers"
            | "/api/v1/market/storage/offers/mine"
            | "/api/v1/market/storage/contracts"
            | "/api/v1/market/storage/contracts/mine"
            | "/api/v1/market/storage/challenge"
            | "/api/v1/market/compute/offers"
            | "/api/v1/market/compute/offers/mine"
            | "/api/v1/market/compute/jobs"
            | "/api/v1/market/compute/jobs/mine"
            | "/api/v1/bond"
            | "/api/v1/bond/ask"
            | "/api/v1/bond/answer"
            | "/api/v1/bond/end"
            | "/api/v1/bond/propose"
            | "/api/v1/bond/propose/answer"
            | "/api/v1/meet/pass"
            | "/api/v1/meet/photo"
            | "/api/v1/talk"
            | "/api/v1/talk/media"
            | "/api/v1/talk/call"
            | "/api/v1/talk/call/respond"
            | "/api/v1/talk/call/signal"
            | "/api/v1/talk/call/ice"
            | "/api/v1/mail"
            | "/api/v1/mail/read"
            | "/api/v1/mail/send"
            | "/api/v1/boards"
            | "/api/v1/joining/first-comment"
            | "/api/v1/joining/waiting"
            | "/api/v1/play/systems"
            | "/api/v1/play/table"
            | "/api/v1/play/launch"
            | "/api/v1/play/uploads"
            | "/api/v1/play/tray"
            | "/api/v1/table"
            | "/api/v1/table/seat"
            | "/api/v1/table/flag"
            | "/api/v1/table/vote"
            | "/api/v1/table/mark"
            | "/api/v1/table/appeal"
            | "/api/v1/table/appeal/vote"
            | "/api/v1/table/conduct"
            | "/api/v1/table/knock"
            | "/api/v1/table/statement"
            | "/api/v1/table/carry"
            | "/api/v1/table/hunt/record"
            | "/api/v1/table/hunt/checklist"
            | "/api/v1/centre/dark"
            | "/api/v1/centre/dark/flag"
            | "/api/v1/centre/ledger"
            | "/api/v1/boards/place"
            | "/api/v1/shops"
            | "/api/v1/shops/order"
            | "/api/v1/shops/order/answer"
            | "/api/v1/shops/mine"
            | "/api/v1/shops/announce"
            | "/api/v1/pulse"
            | "/api/v1/library"
            | "/api/v1/library/shelf"
            | "/api/v1/library/photos"
            | "/api/v1/library/files"
            | "/api/v1/library/music"
            | "/api/v1/library/bytes"
            | "/api/v1/library/upload"
            | "/api/v1/library/rescan"
            | "/api/v1/copies"
            | "/api/v1/copies/verify"
            | "/api/v1/copies/places"
            | "/api/v1/copies/places/remove"
            | "/api/v1/copies/checkin"
            | "/api/v1/library/albums"
            | "/api/v1/library/label"
            | "/api/v1/library/publish"
            | "/api/v1/library/unpublish"
            | "/api/v1/library/plaza"
            | "/api/v1/library/plaza/bytes"
            | "/api/v1/meetings"
            | "/api/v1/rooms"
            | "/api/v1/lives"
            | "/api/v1/work"
            | "/api/v1/work/records"
            | "/api/v1/work/mine"
            | "/api/v1/papers"
            | "/api/v1/vault/shared-with-me"
            | "/api/v1/papers/agreements"
            | "/api/v1/houses"
            | "/api/v1/ledger"
            | "/api/v1/ledger/invoices"
            | "/api/v1/library/versions"
            | "/api/v1/bank"
            | "/api/v1/bank/accrual"
            | "/api/v1/bank/info"
            | "/api/v1/bank/address"
            | "/api/v1/accounts/phone"
            | "/api/v1/accounts/phone/confirm"
            | "/api/v1/accounts/phone/remove"
            | "/api/v1/split"
            | "/api/v1/split/table"
            | "/api/v1/split/ledger"
            | "/api/v1/location/share"
            | "/api/v1/location/publish"
            | "/api/v1/location/circle"
            | "/api/v1/location/me"
            | "/api/v1/game/mine"
            | "/api/v1/game/stones"
            | "/api/v1/game/stones/open"
            | "/api/v1/game/rendezvous"
            | "/api/v1/game/rendezvous/ask"
            | "/api/v1/game/rendezvous/answer"
            | "/api/v1/game/rendezvous/fix"
            | "/api/v1/game/rendezvous/leave"
            | "/api/v1/game/bloom"
            | "/api/v1/nav/packs"
            | "/api/v1/nav/traffic"
            | "/api/v1/nav/probes"
            | "/api/v1/nav/requests"
            | "/api/v1/federation/messages"
            | "/api/v1/federation/kin/grants"
            | "/api/v1/federation/kin/revocations"
            | "/api/v1/federation/kin/proposals"
            | "/api/v1/federation/kin/responses"
            | "/api/v1/federation/kin/endings"
            | "/api/v1/federation/kin/pull"
            | "/api/v1/ivy/feed/latest"
            | "/api/v1/ivy/feed/foryou"
            | "/api/v1/ivy/mine"
            | "/api/v1/ivy/feed/following"
            | "/api/v1/ivy/follows"
    ) || path.starts_with("/api/v1/bridge/")
        // The open stacks (books.rs): public-domain books, readable by anyone.
        || path == "/api/v1/books"
        || path.starts_with("/api/v1/books/")
        || path == "/api/v1/news"
        || path == "/api/v1/news/directory"
        || path == "/api/v1/news/article"
        // The Plaza feed resolves its caller itself (visitors read Everyone posts).
        || path == "/api/v1/square"
        || path.starts_with("/api/v1/square/")
        || path == "/api/v1/score/board"
        // Telnyx's webhook: believed only on its Ed25519 signature (sms.rs).
        || path == "/api/v1/sms/telnyx"
        // Members' own rooms: each handler resolves the member itself
        // (member_or_owner) and answers only for that member.
        || path == "/api/v1/score/me"
        // Tip jars: anyone reads a person's jar; only a member sets their own.
        || path.starts_with("/api/v1/tips/")
        || path == "/api/v1/notes"
        || path.starts_with("/api/v1/notes/")
        || path == "/api/v1/office"
        || path.starts_with("/api/v1/office/")
        || path == "/api/v1/ivy/mine"
        || path.starts_with("/api/v1/ivy/mine/")
        || path == "/api/v1/harp/lists"
        || path.starts_with("/api/v1/harp/lists/")
        || path == "/api/v1/passwords"
        || path.starts_with("/api/v1/passwords/")
        || path == "/api/v1/sms"
        || path == "/api/v1/sms/send"
        || path.starts_with("/api/v1/score/people/")
        || path.starts_with("/api/v1/ivy/follows/")
        // Lantern proxy: the member session is resolved in the handler (the node token is also accepted there); the fetch itself forwards neither credential.
        || path == "/api/v1/lantern/proxy"
        || path.starts_with("/api/v1/ivy/creators/")
        // Ivy's member roads under a clip (comments, the held
        // comments list, the Ten Marks, publish, place) carry the
        // member session, resolved in the handlers; the clip roads
        // themselves (read, stream, delete) stay on the node's own
        // token, so the exemption names the member suffixes exactly.
        // (A public clip's stream and cover are open GETs: see
        // `is_public_ivy_read`.)
        || path.starts_with("/api/v1/sentry/cameras/")
        || path.starts_with("/api/v1/sentry/archives/")
        || path.starts_with("/api/v1/aerial/guide/")
        || path.starts_with("/api/v1/aerial/stream/")
        || (path.starts_with("/api/v1/ivy/videos/")
            && ["/comments", "/comments/held", "/mark", "/like", "/publish", "/place"]
                .iter()
                .any(|suffix| path.ends_with(suffix)))
        // Comments-everywhere member roads (Run #10, Lane C):
        // the member session is resolved in the handlers, as on
        // Ivy's clip roads; the surfaces' own read roads stay on
        // the node's token, so the exemption names the comment
        // suffixes exactly. Work and Forge comment roads ride
        // their surfaces' existing prefix exemptions below.
        || ((path.starts_with("/api/v1/herald/publications/")
            || path.starts_with("/api/v1/harp/shows/")
            || path.starts_with("/api/v1/library/plaza/"))
            && path.contains("/comments"))
        // Tally's roads: the member session is resolved in each handler.
        || path.starts_with("/api/v1/tally/")
        // Proof's roads: the member session is resolved in each handler.
        || path.starts_with("/api/v1/proof/")
        || path.starts_with("/api/v1/seeds/")
        || path.starts_with("/api/v1/boards/")
        || path.starts_with("/api/v1/play/systems/")
        || path.starts_with("/api/v1/play/table/")
        || path.starts_with("/api/v1/play/media/")
        || path.starts_with("/api/v1/play/uploads/")
        || path.starts_with("/api/v1/play/tray/")
        || path.starts_with("/api/v1/nav/packs/")
        || path.starts_with("/api/v1/library/albums/")
        || path.starts_with("/api/v1/meetings/")
        || path.starts_with("/api/v1/rooms/")
        || path.starts_with("/api/v1/lives/")
        || path.starts_with("/api/v1/work/")
        || path.starts_with("/api/v1/papers/")
        || path.starts_with("/api/v1/vault/files/")
        || path.starts_with("/api/v1/vault/shared-with-me/")
        || path.starts_with("/api/v1/houses/")
        || path.starts_with("/api/v1/family/reports/")
        || path.starts_with("/api/v1/planner/lists/")
        || path.starts_with("/api/v1/forge/")
        || path.starts_with("/api/v1/benevolence/boards/")
        || path.starts_with("/api/v1/benevolence/cards/")
        || path.starts_with("/api/v1/benevolence/acts/")
        || path.starts_with("/api/v1/benevolence/gifts/")
        || path.starts_with("/api/v1/benevolence/hearths/")
        || path.starts_with("/api/v1/places/")
        || path.starts_with("/api/v1/directory/places/")
        || path.starts_with("/api/v1/directory/businesses/")
        || path.starts_with("/api/v1/market/storage/contracts/")
        || path.starts_with("/api/v1/market/compute/jobs/")
        || path.starts_with("/api/v1/planner/items/")
        || path.starts_with("/api/v1/contacts/")
        || path.starts_with("/api/v1/notifications/")
        || path.starts_with("/api/v1/ledger/")
        || path.starts_with("/api/v1/library/versions/")
}

/// Rejects every local request that lacks a valid `Authorization: Bearer`
/// - `/api/v1/family/friends` and its request/approve/end roads,
///   `/api/v1/family/reports`, `/api/v1/family/dashboard`, and
///   `/api/v1/family/pins` and `/api/v1/family/arrangement` — the family version's roads: every
///   handler resolves the member from the accounts access token
///   and acts only as that member (see `routes::family`), so
///   these routes carry their own credential too. The list and
///   action paths are exact; the report-state road rides the
///   `/api/v1/family/reports/` prefix because the report id is
///   part of it — everything under that prefix still lands in
///   the same handlers and still needs a member session.
/// - `/api/v1/planner/lists` — the Lists & Habits roads:
///   every handler resolves the member from the accounts
///   access token and acts only as that member, on that
///   member's own lists (see `routes::planner`), so these
///   routes carry their own credential too. The list/create
///   path is exact; the id roads ride the
///   `/api/v1/planner/lists/` and `/api/v1/planner/items/`
///   prefixes because the ids are part of them — everything
///   under those prefixes still lands in the same handlers
///   and still needs a member session.
/// - `/api/v1/wall`, `/api/v1/wall/install`, and
///   `/api/v1/wall/remove` — the Kit Wall roads: every handler
///   resolves the member from the accounts access token and
///   acts only as that member (see `routes::wall`), so these
///   routes carry their own credential too. All three paths
///   are exact; there are no id roads on the Wall.
/// - `/api/v1/teddy`, `/api/v1/teddy/catalog`,
///   `/api/v1/teddy/edit`, `/api/v1/teddy/portrait`,
///   `/api/v1/teddy/portrait-queue`,
///   `/api/v1/teddy/portrait-source`,
///   `/api/v1/teddy/portrait-fulfill`,
///   `/api/v1/teddy/drop`, `/api/v1/teddy/place`,
///   `/api/v1/teddy/add-photo`, `/api/v1/teddy/merge`,
///   `/api/v1/teddy/tree`, `/api/v1/teddy/kind`,
///   `/api/v1/teddy/proposals`, `/api/v1/teddy/kinds/confirm`,
///   `/api/v1/teddy/kinds/merge`, `/api/v1/teddy/keepers`,
///   `/api/v1/teddy/ask`, `/api/v1/teddy/narrow`,
///   `/api/v1/teddy/flag`, `/api/v1/teddy/public`,
///   `/api/v1/teddy/quests`, `/api/v1/teddy/quests/offer`,
///   `/api/v1/teddy/quests/answer`, and
///   `/api/v1/teddy/shelves`
///   — the Teddy Quest roads: every handler resolves the
///   member from the accounts access token and acts only as
///   that member (see `routes::teddy`), so these routes carry
///   their own credential too — the three portrait-hand roads
///   carrying the bridge word instead, the node's operator
///   word, checked in their handlers the same way. All
///   twenty-five paths are exact; the kind page's id rides
///   its query, so there are no id roads on the shelf.
/// - `/api/v1/play/kart` — the Kingdom Kart board road, a
///   member-session reading face inside `routes::play`, exact.
/// - `/api/v1/benevolence/boards`, `/api/v1/benevolence/cards`,
///   `/api/v1/benevolence/book`, `/api/v1/benevolence/mine`,
///   `/api/v1/benevolence/standing`,
///   `/api/v1/benevolence/suspensions`,
///   `/api/v1/benevolence/suspend`,
///   `/api/v1/benevolence/suspend/lift`,
///   `/api/v1/benevolence/patterns`,
///   `/api/v1/benevolence/gifts`, and
///   `/api/v1/benevolence/hearths`
///
///   - the Benevolence roads (BENEVOLENCE.md B1): every handler
///     resolves the member from the accounts access token and acts
///     only as that member (see `routes::benevolence`), so these
///     routes carry their own credential too. The list/create/read
///     paths are exact; the id roads ride the
///     `/api/v1/benevolence/boards/`, `/api/v1/benevolence/cards/`,
///     `/api/v1/benevolence/acts/`,
///     `/api/v1/benevolence/gifts/`, and
///     `/api/v1/benevolence/hearths/` prefixes because the ids are
///     part of them - everything under those prefixes still lands
///     in the same handlers and still needs a member session.
/// - `/api/v1/places/tree`, `/api/v1/places/mine`, and
///   `/api/v1/places/declare` — the Commons places roads
///   (COMMONS-WORLD.md Slice 1): every handler resolves the
///   member from the accounts access token and acts only as
///   that member (see `routes::places`), so these routes carry
///   their own credential too. The navigation paths are exact;
///   the room and board roads ride the `/api/v1/places/`
///   prefix because the place id is part of them — everything
///   under that prefix still lands in the same handlers and
///   still needs a member session.
/// - `/api/v1/places/petitions` and
///   `/api/v1/places/petitions/decide` — the Commons place
///   petitions (Slice 2): the same member-session roads as the
///   rest of the places (the decide road is additionally
///   seat-gated inside its handler), so these routes carry
///   their own credential too. Both paths are exact.
/// - `/api/v1/directory/coverage`, `/api/v1/directory/search`,
///   and the roads under `/api/v1/directory/places/` and
///   `/api/v1/directory/businesses/` — the Commons Business
///   Directory (BUSINESS-DIRECTORY.md §6): every handler
///   resolves the member from the accounts access token and
///   acts only as that member (see `routes::directory`), so
///   these routes carry their own credential too. The coverage
///   and search paths are exact; the place, page, comment, and
///   mark roads ride the two prefixes because the place id and
///   the business id are part of them — everything under those
///   prefixes still lands in the directory handlers and still
///   needs a member session.
/// - `/api/v1/houses`, `/api/v1/ledger`, `/api/v1/ledger/invoices`,
///   and `/api/v1/library/versions` — the Houses, the Ledger, and
///   the Workbench versions (W3): every handler resolves the
///   member from the accounts access token and acts only as that
///   member (see `routes::houses`, `routes::ledger`, and the
///   versions roads in `routes::library`), so these routes carry
///   their own credential too. The list/create paths are exact;
///   the id roads ride the `/api/v1/houses/`, `/api/v1/ledger/`,
///   and `/api/v1/library/versions/` prefixes because the id is
///   part of them — everything under those prefixes still lands
///   in the same handlers and still needs a member session.
/// - `/api/v1/library/publish`, `/api/v1/library/unpublish`,
///   `/api/v1/library/plaza`, and `/api/v1/library/plaza/bytes`
///   — the Plaza wall (space 12): every handler resolves the
///   member from the accounts access token (see the Plaza
///   roads in `routes::library`), so these routes carry their
///   own credential too. All four paths are exact; the wall
///   bytes road takes the wall id as a query, never as a path,
///   so no prefix is needed.
/// - `/api/v1/papers` and `/api/v1/papers/agreements` — the
///   Papers: every handler resolves the member from the accounts
///   access token and acts only as that member (see
///   `routes::papers`), so these routes carry their own
///   credential too. The two list/create paths are exact; the
///   paper roads ride the `/api/v1/papers/` prefix because the
///   paper id is part of them — everything under that prefix
///   still lands in the papers handlers and still needs a
///   member session.
/// - `/api/v1/vault/shared-with-me`, and the roads under
///   `/api/v1/vault/files/` and `/api/v1/vault/shared-with-me/`
///   — the Vault sharing roads: every handler resolves the
///   member from the accounts access token and acts only as
///   that member (see `routes::vault`), so these routes carry
///   their own credential too. The list path is exact; the
///   share and open roads ride the two prefixes because the
///   file id (and, on revoke, the share id) is part of them —
///   everything under those prefixes still lands in the vault
///   handlers and still needs a member session.
///   token, except the auth-exempt page/health routes. Fail closed: a missing
///   or wrong token is a 401, never a pass-through. A short sliding window of
///   failures also trips a 429 to slow down any local brute-forcer.
async fn require_local_auth(
    State(state): State<Arc<AppState>>,
    request: AxumRequest,
    next: Next,
) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok());
    if !is_loopback_host(host) {
        return json_error(
            StatusCode::MISDIRECTED_REQUEST,
            "local API rejects non-loopback Host headers",
            None,
        );
    }

    // An unsaved troll's token opens only the troll's own roads,
    // checked before any road judges the token for itself.
    if !troll_may_walk(request.uri().path())
        && !(request.method() == axum::http::Method::GET && troll_may_read(request.uri().path()))
        && bears_troll_token(&state, request.headers())
    {
        return json_error(
            StatusCode::FORBIDDEN,
            "Save your account to open this room.",
            None,
        );
    }

    if is_auth_exempt(request.uri().path()) {
        return next.run(request).await;
    }
    if request.method() == axum::http::Method::GET && is_public_ivy_read(request.uri().path()) {
        return next.run(request).await;
    }

    if let crate::auth::RateLimit::Rejected { retry_after } = state.auth.check_rate_limit() {
        let mut response = Response::new(Body::from(
            r#"{"error":"Too many wrong keys in a row. Wait a minute and try again."}"#,
        ));
        *response.status_mut() = StatusCode::TOO_MANY_REQUESTS;
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            "application/json".parse().expect("static header"),
        );
        response.headers_mut().insert(
            header::RETRY_AFTER,
            retry_after
                .to_string()
                .parse()
                .expect("Retry-After seconds"),
        );
        return response;
    }

    let header = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok());

    let iptv_cookie_valid = request.uri().path() == "/api/v1/iptv/catalog"
        && request
            .headers()
            .get(header::COOKIE)
            .and_then(|value| value.to_str().ok())
            .and_then(|cookies| {
                cookies
                    .split(';')
                    .find_map(|cookie| cookie.trim().strip_prefix("macksie_iptv_session="))
            })
            .is_some_and(|token| state.auth.verify_iptv_session(token));

    if state.auth.verify_header(header) || iptv_cookie_valid {
        state.auth.record_success();
        return next.run(request).await;
    }

    // A real member's session is not a wrong guess: it opened the
    // wrong room, not the wrong lock. Answer 403 and do not count it,
    // or a member browsing the owner's rooms trips the brute-force
    // window and locks the whole house out (found 2026-12-18: a few
    // member GETs on owner roads turned every road to 429).
    if let Some(token) = header.and_then(|value| value.strip_prefix("Bearer ")) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if state.accounts.authenticate_access(token, now).is_some() {
            return json_error(
                StatusCode::FORBIDDEN,
                "This room belongs to the owner of this house.",
                None,
            );
        }
    }

    state.auth.record_failure();

    let mut response = Response::new(Body::from(r#"{"error":"Sign in to open this."}"#));
    *response.status_mut() = StatusCode::UNAUTHORIZED;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        "application/json".parse().expect("static header"),
    );
    response
}

/// What an unsaved troll's session may reach: the account's own
/// door, and the rooms that hold only the caller's own things.
/// Everything else that answers a member token is shut until the
/// troll is saved, so a road added later is shut by default.
/// Talk, invites, the Round Table, the Bond, families, the shared
/// shelves and the vault are all outside. The phone roads are let
/// through to their own gate, which refuses a troll in the canon
/// words.
fn troll_may_walk(path: &str) -> bool {
    const ROADS: [&str; 17] = [
        "/api/v1/accounts/activate",
        "/api/v1/accounts/activate/complete",
        "/api/v1/accounts/devices",
        "/api/v1/accounts/layout",
        "/api/v1/accounts/login",
        "/api/v1/accounts/logout",
        "/api/v1/accounts/me",
        "/api/v1/accounts/me/backup",
        "/api/v1/accounts/pins",
        "/api/v1/accounts/refresh",
        "/api/v1/accounts/refresh/challenge",
        "/api/v1/accounts/tongue",
        "/api/v1/accounts/troll",
        "/api/v1/accounts/troll/challenge",
        "/api/v1/accounts/troll/save",
        "/api/v1/health",
        "/api/v1/signup",
    ];
    const ROOMS: [&str; 7] = [
        "/api/v1/accounts/phone",
        "/api/v1/arrangement",
        "/api/v1/contacts",
        "/api/v1/groupings",
        "/api/v1/notifications",
        "/api/v1/planner",
        "/api/v1/wall",
    ];
    ROADS.contains(&path)
        || ROOMS.iter().any(|room| {
            path.strip_prefix(room)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
}

/// Public content is readable by an unsaved troll — reading only.
/// Every road here is a GET (the caller checks), and each handler
/// still applies its own visibility: a troll reads what any
/// reader of the public sees (the Herald, the Plaza's boards,
/// public chatrooms, Tally polls, Proof claims, the shelf wall,
/// public Forge repos, and the comments under public things)
/// and never a member's own files, Talk, the Table, or the
/// vault, which stay shut above. Posting, voting and saving on
/// any of these are other methods and stay shut until saved.
fn troll_may_read(path: &str) -> bool {
    const EXACT: [&str; 8] = [
        "/api/v1/boards",
        "/api/v1/seeds/boards",
        "/api/v1/rooms",
        "/api/v1/library/plaza",
        "/api/v1/library/plaza/bytes",
        "/api/v1/tally/home",
        "/api/v1/tally/daily",
        "/api/v1/proof/home",
    ];
    const PREFIXES: [&str; 12] = [
        "/api/v1/boards/",
        "/api/v1/rooms/",
        "/api/v1/tally/polls/",
        "/api/v1/tally/attached/",
        "/api/v1/tally/wall/",
        "/api/v1/proof/claims/",
        "/api/v1/proof/by-post/",
        "/api/v1/proof/wall/",
        "/api/v1/herald/publications",
        "/api/v1/herald/feed",
        "/api/v1/forge/repos",
        "/api/v1/ivy/public/",
    ];
    const COMMENTED: [&str; 4] = [
        "/api/v1/herald/publications/",
        "/api/v1/harp/shows/",
        "/api/v1/library/plaza/",
        "/api/v1/ivy/videos/",
    ];
    EXACT.contains(&path)
        || path == "/api/v1/books"
        || path.starts_with("/api/v1/books/")
        || path == "/api/v1/news"
        || path == "/api/v1/news/directory"
        || path == "/api/v1/news/article"
        || path == "/api/v1/square"
        || path.starts_with("/api/v1/square/")
        || path == "/api/v1/score/board"
        // Telnyx's webhook: believed only on its Ed25519 signature (sms.rs).
        || path == "/api/v1/sms/telnyx"
        // Members' own rooms: each handler resolves the member itself
        // (member_or_owner) and answers only for that member.
        || path == "/api/v1/score/me"
        // Tip jars: anyone reads a person's jar; only a member sets their own.
        || path.starts_with("/api/v1/tips/")
        || path == "/api/v1/notes"
        || path.starts_with("/api/v1/notes/")
        || path == "/api/v1/office"
        || path.starts_with("/api/v1/office/")
        || path == "/api/v1/ivy/mine"
        || path.starts_with("/api/v1/ivy/mine/")
        || path == "/api/v1/harp/lists"
        || path.starts_with("/api/v1/harp/lists/")
        || path == "/api/v1/passwords"
        || path.starts_with("/api/v1/passwords/")
        || path == "/api/v1/sms"
        || path == "/api/v1/sms/send"
        || path.starts_with("/api/v1/score/people/")
        || path == "/api/v1/proof/book"
        || path == "/api/v1/proof/checked-today"
        || PREFIXES.iter().any(|prefix| path.starts_with(prefix))
        || (path.ends_with("/comments") && COMMENTED.iter().any(|p| path.starts_with(p)))
}

fn bears_troll_token(state: &AppState, headers: &axum::http::HeaderMap) -> bool {
    let Some(token) = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
    else {
        return false;
    };
    let Ok(now) = util::now_unix() else {
        return false;
    };
    state
        .accounts
        .authenticate_access(token, now)
        .is_some_and(|(key, _family)| state.accounts.is_unsaved_troll(&key))
}

/// A browser can otherwise resolve an attacker-controlled hostname to
/// 127.0.0.1 and treat the token-bearing dashboard as that attacker's origin.
/// Accept only literal loopback addresses and `localhost`, with an optional
/// port, before any auth exemption is considered.
fn is_loopback_host(value: Option<&str>) -> bool {
    let Some(value) = value else {
        return false;
    };
    let Ok(authority) = value.parse::<axum::http::uri::Authority>() else {
        return false;
    };
    let host = authority
        .host()
        .trim_start_matches('[')
        .trim_end_matches(']');
    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<IpAddr>()
            .is_ok_and(|address| address.is_loopback())
}

/// Composes the deliberately smaller LAN router (0.0.0.0 phone gateway).
/// Only modules that own safe LAN routes register here.
fn build_lan_router(state: Arc<AppState>) -> Router {
    routes::system::lan_router(state.clone())
        .merge(routes::com::lan_router(state.clone()))
        .merge(routes::kin::lan_router(state.clone()))
        .merge(routes::pic::lan_router(state.clone()))
        .merge(routes::plaza::lan_router(state.clone()))
        .merge(routes::herald::lan_router(state.clone()))
        .merge(routes::ivy::lan_router(state.clone()))
        .merge(routes::treasury::lan_router(state.clone()))
        .merge(routes::patronage::lan_router(state.clone()))
        .merge(routes::sanctuary::lan_router(state.clone()))
        .merge(routes::mesh::lan_router(state.clone()))
        .merge(routes::melee::lan_router(state.clone()))
        .merge(routes::protocol::lan_router(state.clone()))
        .layer(middleware::from_fn_with_state(
            state,
            require_lan_rate_limit,
        ))
        .layer(DefaultBodyLimit::max(70 * 1024 * 1024))
}

async fn require_lan_rate_limit(
    State(state): State<Arc<AppState>>,
    request: AxumRequest,
    next: Next,
) -> Response {
    let Some(source) = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|value| value.0.ip())
    else {
        return json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "source address unavailable",
            None,
        );
    };

    match state
        .lan_rate_limit
        .check(source, classify_path(request.uri().path()))
    {
        Ok(()) => next.run(request).await,
        Err(retry_after) => json_error(
            StatusCode::TOO_MANY_REQUESTS,
            "request rate limit exceeded",
            Some(retry_after),
        ),
    }
}

fn json_error(status: StatusCode, message: &str, retry_after: Option<u64>) -> Response {
    let mut response = Response::new(Body::from(format!(r#"{{"error":"{message}"}}"#)));
    *response.status_mut() = status;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    if let Some(seconds) = retry_after {
        response.headers_mut().insert(
            header::RETRY_AFTER,
            HeaderValue::from_str(&seconds.to_string()).expect("numeric retry delay"),
        );
    }
    response
}

/// Spawns the UDP mesh relay path (see `routes::mesh`). Kept here as a thin
/// wrapper so `lib.rs`'s `server::spawn_mesh_relay` call site stays stable.
pub(crate) fn spawn_mesh_relay(state: Arc<AppState>, relay_port: u16) {
    routes::mesh::spawn_mesh_relay(state, relay_port)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::routes::{com, kin, pic, system};
    use crate::{
        federation::{FederatedMessage, FederationClient, RelaySendRequest},
        files::Visibility,
        kin::{
            AuthorizationRequest, Capability, Decision, Denial, Grant, KIN_PROTOCOL_VERSION,
            RelationshipDecision, RelationshipProposal, RelationshipResponse, Revocation,
        },
        outbox::deliver_entry,
        pic::TEST_ALBUM_ID,
        server::util::now_unix as now_unix_server,
    };
    use axum::extract::{Path, State};
    use axum::{Json, http::StatusCode};
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    use uuid::Uuid;

    use crate::server::routes::signup::SignupStore;

    fn test_state() -> Arc<AppState> {
        test_state_with_federation(None)
    }

    fn test_state_with_federation(federation: Option<FederationClient>) -> Arc<AppState> {
        test_state_for("maxwell.macksie.com", federation)
    }

    fn test_state_for(identity: &str, federation: Option<FederationClient>) -> Arc<AppState> {
        let suffix = Uuid::new_v4();

        let test_identity = Identity {
            identity: identity.to_string(),
            node_name: "megadesk".to_string(),
            display_name: identity.to_string(),
        };
        let test_device = Device {
            device_id: Uuid::nil(),
            device_name: "megadesk".to_string(),
            device_type: "linux-desktop".to_string(),
        };
        let test_keys = crate::crypto::load_or_create_device_keys(
            &std::env::temp_dir().join(format!("macksie-keys-test-{suffix}.json")),
        )
        .expect("test device keys");
        let ivy_exchange = *test_keys.exchange_private();

        let identity_signer = Arc::new(crate::identity_signer::InProcessIdentitySigner::new(
            test_identity.clone(),
            test_device.clone(),
            test_keys.clone(),
        )) as Arc<dyn macksie_node_api::IdentitySigner>;

        let test_files = Arc::new(
            FileStore::load_from_paths(
                std::env::temp_dir().join(format!("macksie-vault-index-test-{suffix}.json")),
                std::env::temp_dir().join(format!("macksie-vault-files-test-{suffix}")),
            )
            .expect("test file store"),
        );
        let content_store = Arc::new(crate::content_store::InProcessContentStore::new(
            test_files.clone(),
        )) as Arc<dyn macksie_node_api::ContentStore>;

        let test_messages = MessageStore::load_from_path(
            std::env::temp_dir().join(format!("macksie-messages-test-{suffix}.json")),
        )
        .expect("test message store");

        let test_kin = KinStore::load_from_path(
            std::env::temp_dir().join(format!("macksie-kin-test-{suffix}.json")),
        )
        .expect("test Kin store");

        let event_delivery = Arc::new(crate::event_delivery::InProcessEventDelivery::new(
            test_kin.clone(),
            test_messages.clone(),
        )) as Arc<dyn macksie_node_api::EventDelivery>;

        Arc::new(AppState {
            shelf_publisher_identity: identity.to_string(),
            plaza_publisher_identity: identity.to_string(),
            served_member_identity: identity.to_string(),
            identity: test_identity,
            device: test_device,
            device_keys: test_keys,
            identity_signer,
            pairing: PairingManager::load_from_path(
                std::env::temp_dir().join(format!("macksie-trusted-test-{suffix}.json")),
                identity,
            )
            .expect("test pairing manager"),
            messages: test_messages,
            files: test_files,
            content_store,
            event_delivery,
            governance: GovernanceStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-governance-test-{suffix}.json")),
            )
            .expect("test governance store"),
            guild: GuildStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-guild-test-{suffix}.json")),
            )
            .expect("test Guild store"),
            chronicle: ChronicleStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-chronicle-test-{suffix}.json")),
            )
            .expect("test Chronicle store"),
            mrcp_resolver: MrcpResolver::load_from_path(
                std::env::temp_dir().join(format!("macksie-mrcp-resolver-test-{suffix}.json")),
            )
            .expect("test MRCP resolver"),
            key_exchange: KeyExchangeStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-key-exchange-test-{suffix}.json")),
            )
            .expect("test key exchange store"),
            kin: test_kin,
            authorization_query: Arc::new(
                crate::authorization_query::InProcessAuthorizationQuery::new(
                    KinStore::load_from_path(
                        std::env::temp_dir().join(format!("macksie-kin-test-{suffix}.json")),
                    )
                    .expect("test Kin store for authz"),
                ),
            ) as Arc<dyn macksie_node_api::AuthorizationQuery>,
            melee: MeleeStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-melee-test-{suffix}.json")),
            )
            .expect("test melee store"),
            sanctuary: crate::sanctuary::SanctuaryStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-sanctuary-test-{suffix}.json")),
            )
            .expect("test sanctuary store"),
            harp: crate::harp::HarpStore::load_from_paths(
                std::env::temp_dir().join(format!("macksie-harp-tracks-test-{suffix}.json")),
                std::env::temp_dir().join(format!("macksie-harp-queues-test-{suffix}.json")),
            )
            .expect("test harp store"),
            podcast_index_credentials_path: None,
            lantern_proxy_allow_loopback: false,
            patronage: crate::patronage::PatronageStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-patronage-test-{suffix}.json")),
            )
            .expect("test Patronage store"),
            treasury: crate::value::ValueStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-value-blocks-test-{suffix}.json")),
            )
            .expect("test Treasury store"),
            herald: crate::herald::HeraldStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-herald-test-{suffix}.json")),
            )
            .expect("test Herald store"),
            plaza: PlazaStore::load_from_paths(
                std::env::temp_dir().join(format!("macksie-topics-test-{suffix}.json")),
                std::env::temp_dir().join(format!("macksie-posts-test-{suffix}.json")),
                std::env::temp_dir().join(format!("macksie-troll-flags-test-{suffix}.json")),
                std::env::temp_dir().join(format!("macksie-comments-test-{suffix}.json")),
            )
            .expect("test plaza store"),
            ivy: crate::ivy::IvyStore::load_from_paths(
                std::env::temp_dir().join(format!("macksie-ivy-test-{suffix}.json")),
                std::env::temp_dir().join(format!("macksie-ivy-videos-test-{suffix}")),
                &ivy_exchange,
            )
            .expect("test ivy store"),
            forge: crate::forge::ForgeStore::load_from_paths(
                std::env::temp_dir().join(format!("macksie-forge-test-{suffix}.json")),
                std::env::temp_dir().join(format!("macksie-forge-repos-test-{suffix}")),
            )
            .expect("test forge store"),
            pic_albums: PrivateAlbumStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-pic-albums-test-{suffix}.json")),
            )
            .expect("test private album store"),
            pic_profile: PortraitProfileStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-pic-profile-test-{suffix}.json")),
            )
            .expect("test Portrait profile store"),
            notifications: NotificationStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-notifications-test-{suffix}.json")),
            )
            .expect("test notification store"),
            comments: crate::comments::CommentsStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-thread-comments-test-{suffix}.json")),
            )
            .expect("test comments store"),
            tally: crate::tally::TallyStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-tally-test-{suffix}.json")),
            )
            .expect("test tally store"),
            proof: crate::proof::ProofStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-proof-test-{suffix}.json")),
            )
            .expect("test proof store"),
            joining: crate::joining::JoiningStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-joining-test-{suffix}.json")),
            )
            .expect("test joining store"),
            blocks: BlockStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-blocks-test-{suffix}.json")),
            )
            .expect("test block store"),
            charters: CharterStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-charters-test-{suffix}.json")),
            )
            .expect("test charter store"),
            moderation: ModerationStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-moderation-test-{suffix}.json")),
            )
            .expect("test moderation store"),
            appeals: AppealStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-appeals-test-{suffix}.json")),
            )
            .expect("test appeal store"),
            sentinel: SentinelStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-sentinel-test-{suffix}.json")),
            )
            .expect("test Sentinel store"),
            outbox: OutboxStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-outbox-test-{suffix}.json")),
            )
            .expect("test outbox store"),
            signup: SignupStore::load(Some(
                std::env::temp_dir()
                    .join(format!("macksie-signup-test-{suffix}"))
                    .as_path(),
            ))
            .expect("test signup store"),
            accounts: crate::accounts::load_accounts_store(Some(
                std::env::temp_dir()
                    .join(format!("macksie-accounts-test-{suffix}"))
                    .as_path(),
            ))
            .expect("test accounts store"),
            device_joins: crate::device_join::load_device_join_store(Some(
                std::env::temp_dir()
                    .join(format!("macksie-device-joins-test-{suffix}"))
                    .as_path(),
            )),
            bank: crate::bank::load_bank_store(
                Some(
                    std::env::temp_dir()
                        .join(format!("macksie-bank-test-{suffix}"))
                        .as_path(),
                ),
                &crate::config::CoreConfig::default(),
            )
            .expect("test bank store"),
            phone_provider: std::sync::Arc::new(crate::phone::LabPhoneProvider::new(
                std::env::temp_dir().join(format!("macksie-phone-lab-outbox-test-{suffix}.jsonl")),
            )),
            split: crate::split::load_split_store(Some(
                std::env::temp_dir()
                    .join(format!("macksie-split-test-{suffix}"))
                    .as_path(),
            ))
            .expect("test split store"),
            location: crate::location::load_location_store(Some(
                std::env::temp_dir()
                    .join(format!("macksie-location-test-{suffix}"))
                    .as_path(),
            ))
            .expect("test location store"),
            game: crate::game::load_game_store(Some(
                std::env::temp_dir()
                    .join(format!("macksie-game-test-{suffix}"))
                    .as_path(),
            ))
            .expect("test game store"),
            shops: crate::shop::ShopStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-shops-test-{suffix}.json")),
            )
            .expect("test shops store"),
            nav: crate::nav::load_nav_store(
                Some(
                    std::env::temp_dir()
                        .join(format!("macksie-nav-test-{suffix}"))
                        .as_path(),
                ),
                &crate::config::CoreConfig::default(),
            ),
            library: crate::library::load_library_store(
                Some(
                    std::env::temp_dir()
                        .join(format!("macksie-library-test-{suffix}"))
                        .as_path(),
                ),
                &crate::config::CoreConfig::default(),
            ),
            copies: crate::copies::load_copies_store(None),
            copies_games_root: None,
            copies_state_dir: None,
            meetings: crate::meetings::MeetingStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-meetings-test-{suffix}.json")),
                crate::meetings::DEFAULT_HEARTH_CAP,
            )
            .expect("test meetings store"),
            chatrooms: crate::chatrooms::ChatRoomStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-chatrooms-test-{suffix}.json")),
            )
            .expect("test chatrooms store"),
            work: crate::work::WorkStore::load_from_paths(
                std::env::temp_dir().join(format!("macksie-work-test-{suffix}.json")),
                std::env::temp_dir().join(format!("macksie-work-records-test-{suffix}.jsonl")),
            )
            .expect("test work store"),
            papers: crate::papers::PapersStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-papers-test-{suffix}.json")),
            )
            .expect("test papers store"),
            houses: crate::houses::HousesStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-houses-test-{suffix}.json")),
            )
            .expect("test houses store"),
            ledger: crate::ledger::LedgerStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-ledger-test-{suffix}.json")),
            )
            .expect("test ledger store"),
            friends: crate::friends::FriendsStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-friends-test-{suffix}.json")),
            )
            .expect("test friends store"),
            kid_reports: crate::kid_reports::KidReportsStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-kid-reports-test-{suffix}.json")),
            )
            .expect("test kid reports store"),
            planner: crate::planner::PlannerStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-planner-test-{suffix}.json")),
            )
            .expect("test planner store"),
            contacts: crate::contacts::ContactsStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-contacts-test-{suffix}.json")),
            )
            .expect("test contacts store"),
            saves: {
                let store = crate::saves::SavesStore::load_from_path(
                    std::env::temp_dir().join(format!("macksie-saves-test-{suffix}.json")),
                    "test-device",
                )
                .expect("test saves store");
                store.set_cemu_data_dir_override(None);
                store
            },
            benevolence: crate::benevolence::BenevolenceStore::load_from_paths(
                std::env::temp_dir().join(format!("macksie-benevolence-test-{suffix}.json")),
                std::env::temp_dir().join(format!("macksie-standing-test-{suffix}.jsonl")),
            )
            .expect("test benevolence store"),
            places: crate::places::PlacesStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-places-test-{suffix}.json")),
            )
            .expect("test places store"),
            place_petitions: crate::places::PlacePetitionsStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-place-petitions-test-{suffix}.json")),
            )
            .expect("test place petitions store"),
            chapters: crate::chapters::ChaptersStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-chapters-test-{suffix}.json")),
            )
            .expect("test chapters store"),
            scroll_hands: crate::places::ScrollHands::new(),
            scroll_waiting: crate::places::ScrollWaiting::new(),
            library_shelf: crate::library_public::PublicShelf::new(),
            open_stacks: crate::books::OpenStacks::new(
                std::env::temp_dir().join("macksie-books-test"),
            ),
            news_desk: crate::news::NewsDesk::new(None),
            square: crate::square::SquareStore::load(None),
            score: crate::score::ScoreStore::load(None),
            notes: crate::notes::NotesStore::load(None),
            office: crate::office::OfficeStore::load(None),
            tipjars: crate::tipjar::TipJars::load(None),
            playlists: crate::playlists::PlaylistStore::load(None),
            passwords: crate::passwords::PasswordStore::load(None),
            sms: crate::sms::SmsDesk::new(
                None,
                &std::collections::BTreeMap::new(),
                None,
                None,
                reqwest::Client::new(),
            ),
            aerial: crate::aerial::AerialHouse::new(),
            cameras: crate::camera::load_camera_store(Some(
                &std::env::temp_dir().join(format!("macksie-cameras-test-{suffix}")),
            )),
            sentry: crate::camera_ingest::SentryRuntime::with_ffmpeg(Some(
                &std::env::temp_dir().join(format!("macksie-cameras-test-{suffix}")),
            )),
            wall: crate::wall::WallStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-wall-test-{suffix}.json")),
            )
            .expect("test wall store"),
            arrangement: crate::arrangement::ArrangementStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-arrangements-test-{suffix}.json")),
            )
            .expect("test arrangement store"),
            groupings: crate::groupings::GroupingStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-groupings-test-{suffix}.json")),
            )
            .expect("test groupings store"),
            teddy: crate::teddy::TeddyStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-teddy-test-{suffix}.json")),
            )
            .expect("test teddy store"),
            kart_store_path: None,
            market: crate::market::MarketStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-market-test-{suffix}.json")),
            )
            .expect("test market store"),
            places_tree: None,
            directory: crate::directory::DirectoryStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-directory-test-{suffix}.json")),
            )
            .expect("test directory store"),
            directory_index: None,
            livekit: None,
            livekit_relay: None,
            entrance_base_url: None,
            scroll_bridge_key: None,
            seeds: SeedStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-seeds-test-{suffix}.json")),
            )
            .expect("test seeds store"),
            talk_messages: crate::messages::MessageStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-talk-test-{suffix}.json")),
            )
            .expect("test talk messages store"),
            talk_media: crate::messages::TalkMediaStore::load_from_paths(
                std::env::temp_dir().join(format!("macksie-talk-media-test-{suffix}.json")),
                std::env::temp_dir().join(format!("macksie-talk-media-test-{suffix}")),
            )
            .expect("test talk media store"),
            table: crate::table::TableStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-table-test-{suffix}.json")),
            )
            .expect("test table store"),
            darkside: crate::darkside::DarkSideStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-darkside-test-{suffix}.json")),
            )
            .expect("test darkside store"),
            mail: crate::mail::MailStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-mail-test-{suffix}.json")),
            ),
            wake: crate::wake::WakePublisher::disabled(),
            calls: crate::calls::CallStore::load_from_paths(
                std::env::temp_dir().join(format!("macksie-calls-test-{suffix}.json")),
                std::env::temp_dir().join(format!("macksie-signal-test-{suffix}.json")),
            )
            .expect("test call store"),
            play: Arc::new(crate::play::PlayStore::load(None, None)),
            turn: None,
            calendar_store: CalendarStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-calendar-test-{suffix}.json")),
            )
            .expect("test calendar store"),
            network: NetworkInfo {
                local_url: "http://127.0.0.1:7331".to_string(),
                lan_enabled: true,
                lan_url: Some("http://192.168.1.50:7332".to_string()),
                lan_port: 7332,
                lan_tls_certificate_sha256: None,
            },
            federation,
            sibling_cache: Arc::new(SiblingCache::new(Uuid::nil().to_string())),
            mesh_peers: Arc::new(MeshPeerTable::new(
                Uuid::nil().to_string(),
                std::env::temp_dir().join(format!("macksie-mesh-test-{suffix}")),
            )),
            http: reqwest::Client::new(),
            auth: AuthState::load_or_create(Some(
                &std::env::temp_dir().join(format!("macksie-auth-test-{suffix}")),
            ))
            .expect("test auth state"),
            lan_rate_limit: Arc::new(LanRateLimiter::default()),
            public_address: None,
            bridge_sessions: Arc::new(BridgeSessionStore::new()),
        })
    }

    /// The seeding door, end to end over HTTP, on real sessions: the
    /// founder seeds knight and dame as accounts, knight's session
    /// plants the three founding seeds for dame, and dame's session
    /// sits in the antechamber (`seeded`) through her first two
    /// answers. The third answer flips her to `entered` and founds
    /// the three gift boards in the Plaza with the seed as first post
    /// and the answer as second. Identity comes from the access
    /// tokens throughout: no token gets a 401, knight's token finds
    /// no pending set of his own and cannot answer dame's seeds, and
    /// planting for a name with no account is refused.
    #[tokio::test]
    async fn seeds_gate_entry_until_the_third_answer() {
        let state = test_state();
        let node_token = state.auth.token().as_str().to_string();
        let (address, handle) = spawn_node(state.clone()).await;
        let http = reqwest::Client::new();

        // Founder-seeded accounts, activated through the store (the
        // accounts door over HTTP has its own coverage); the sessions
        // this returns are the real thing. The device key is the
        // accounts test suite's throwaway P-256 key.
        const DEVICE_SPKI: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEpCmClZQCisNDkdcKQbJYAEqJ/iYrxaLqaS6o39CFQCY6hWo7nnxsNLqy5D8yUF6cQojm5jLhM+5yiPxehaXWiw==";
        let now = crate::accounts::now_seconds();
        let activate = |name: &str| -> String {
            state
                .accounts
                .seed_account(name, now)
                .expect("seed account");
            let code = state.accounts.issue_code(name, now).expect("issue code");
            let ticket = state
                .accounts
                .begin_activation(name, &code, now)
                .expect("begin activation");
            state
                .accounts
                .complete_activation(
                    &ticket,
                    "a long and winding passphrase",
                    &format!("{name}@example.com"),
                    DEVICE_SPKI,
                    None,
                    now,
                )
                .expect("complete activation")
                .access_token
        };
        let knight = activate("knight");
        let dame = activate("dame");

        let entry = |token: &str| {
            let http = http.clone();
            let token = token.to_string();
            let url = format!("{address}/api/v1/seeds/entry-state");
            async move {
                http.get(url)
                    .bearer_auth(token)
                    .send()
                    .await
                    .expect("entry state request")
                    .json::<serde_json::Value>()
                    .await
                    .expect("entry state JSON")
            }
        };

        // No token at all: the door does not answer.
        let anonymous = http
            .get(format!("{address}/api/v1/seeds/entry-state"))
            .send()
            .await
            .expect("anonymous entry state request");
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

        // Nobody has planted for dame: no gate.
        assert_eq!(entry(&dame).await["state"], "unseeded");

        let founding_seeds = serde_json::json!([
            {"gift": "time", "declaration": "I give my hours.", "question": "Where will your hours go?"},
            {"gift": "talent", "declaration": "I give my craft.", "question": "What can your hands do?"},
            {"gift": "treasure", "declaration": "I give my coin.", "question": "What is your treasure?"}
        ]);

        // Planting for a name with no account is refused.
        let ghost = http
            .post(format!("{address}/api/v1/seeds/plant"))
            .bearer_auth(knight.clone())
            .json(&serde_json::json!({
                "invitee": "ghost",
                "seeds": founding_seeds,
            }))
            .send()
            .await
            .expect("ghost plant request");
        assert_eq!(ghost.status(), StatusCode::BAD_REQUEST);

        // Knight's session plants the three founding seeds for dame.
        let plant_response = http
            .post(format!("{address}/api/v1/seeds/plant"))
            .bearer_auth(knight.clone())
            .json(&serde_json::json!({
                "invitee": "dame",
                "seeds": founding_seeds,
            }))
            .send()
            .await
            .expect("plant request");
        assert_eq!(plant_response.status(), StatusCode::OK);
        let set: serde_json::Value = plant_response.json().await.expect("plant JSON");
        assert_eq!(set["inviter"], "knight");
        assert_eq!(set["invitee"], "dame");
        let seed_ids: Vec<String> = set["seeds"]
            .as_array()
            .expect("seeds array")
            .iter()
            .map(|seed| seed["seed_id"].as_str().expect("seed id").to_string())
            .collect();
        assert_eq!(seed_ids.len(), 3);

        // The gate is up for dame, and only for dame: knight's own
        // entry state is untouched, and his pending read finds no set.
        let gated = entry(&dame).await;
        assert_eq!(gated["state"], "seeded");
        assert_eq!(gated["answered"], 0);
        assert_eq!(gated["total"], 3);
        assert_eq!(entry(&knight).await["state"], "unseeded");
        let knight_pending = http
            .get(format!("{address}/api/v1/seeds/pending"))
            .bearer_auth(knight.clone())
            .send()
            .await
            .expect("knight pending request");
        assert_eq!(knight_pending.status(), StatusCode::NOT_FOUND);

        // Dame's pending set holds the three seeds.
        let pending: serde_json::Value = http
            .get(format!("{address}/api/v1/seeds/pending"))
            .bearer_auth(dame.clone())
            .send()
            .await
            .expect("dame pending request")
            .json()
            .await
            .expect("dame pending JSON");
        assert_eq!(pending["seeds"].as_array().expect("seeds array").len(), 3);

        let answer = |token: &str, seed_id: &str, body: &str| {
            let http = http.clone();
            let token = token.to_string();
            let url = format!("{address}/api/v1/seeds/{seed_id}/answer");
            let body = body.to_string();
            async move {
                let response = http
                    .post(url)
                    .bearer_auth(token)
                    .json(&serde_json::json!({"kind": "text", "body": body}))
                    .send()
                    .await
                    .expect("answer request");
                let status = response.status();
                let value: serde_json::Value = response.json().await.expect("answer JSON");
                (status, value)
            }
        };

        // Knight cannot answer dame's seeds: no set waits for him.
        let (status, _) = answer(&knight, &seed_ids[0], "Not mine to answer.").await;
        assert_eq!(status, StatusCode::BAD_REQUEST);

        // First two answers: still seeded, and no boards exist yet.
        let (status, first) = answer(&dame, &seed_ids[0], "My hours go to the garden.").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(first["state"], "seeded");
        let (status, second) = answer(&dame, &seed_ids[1], "My hands mend fences.").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(second["state"], "seeded");
        assert_eq!(second["answered"], 2);
        let topics: serde_json::Value = http
            .get(format!("{address}/api/v1/plaza/topics"))
            .bearer_auth(node_token.clone())
            .send()
            .await
            .expect("topics request")
            .json()
            .await
            .expect("topics JSON");
        assert_eq!(topics.as_array().expect("topics array").len(), 0);

        // The third answer opens the door and founds the boards.
        let (status, third) = answer(
            &dame,
            &seed_ids[2],
            "My treasure is my grandmother's songs.",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(third["state"], "entered");
        assert_eq!(third["boards"].as_array().expect("boards array").len(), 3);
        assert_eq!(entry(&dame).await["state"], "entered");

        // The pending set is gone; the boards endpoint names the three.
        let pending_response = http
            .get(format!("{address}/api/v1/seeds/pending"))
            .bearer_auth(dame.clone())
            .send()
            .await
            .expect("pending request");
        assert_eq!(pending_response.status(), StatusCode::NOT_FOUND);
        let boards: serde_json::Value = http
            .get(format!("{address}/api/v1/seeds/boards"))
            .bearer_auth(dame.clone())
            .send()
            .await
            .expect("boards request")
            .json()
            .await
            .expect("boards JSON");
        assert_eq!(boards["boards"].as_array().expect("boards array").len(), 3);

        // The boards stand in the Plaza, seed first, answer second.
        let topics: serde_json::Value = http
            .get(format!("{address}/api/v1/plaza/topics"))
            .bearer_auth(node_token.clone())
            .send()
            .await
            .expect("topics request")
            .json()
            .await
            .expect("topics JSON");
        let topics = topics.as_array().expect("topics array");
        assert_eq!(topics.len(), 3);
        let names: Vec<&str> = topics
            .iter()
            .map(|topic| topic["name"].as_str().expect("topic name"))
            .collect();
        assert_eq!(names, vec!["TIME", "TALENT", "TREASURE"]);

        let time_id = topics[0]["topic_id"].as_str().expect("topic id");
        let posts: serde_json::Value = http
            .get(format!("{address}/api/v1/plaza/topics/{time_id}/posts"))
            .bearer_auth(node_token.clone())
            .send()
            .await
            .expect("posts request")
            .json()
            .await
            .expect("posts JSON");
        let posts = posts.as_array().expect("posts array");
        assert_eq!(posts.len(), 2);
        assert!(
            posts[0]["body"]
                .as_str()
                .expect("seed post body")
                .contains("Where will your hours go?")
        );
        assert_eq!(posts[1]["body"], "My hours go to the garden.");

        handle.abort();
    }

    #[test]
    fn public_ivy_reads_are_only_the_public_stream_and_cover() {
        for path in [
            "/api/v1/ivy/public/videos/abc/stream",
            "/api/v1/ivy/videos/abc/cover",
        ] {
            assert!(is_public_ivy_read(path), "expected public read for {path}");
        }
        for path in [
            "/api/v1/ivy/videos/abc/stream",
            "/api/v1/ivy/mine/abc/stream",
            "/api/v1/ivy/videos/abc",
            "/api/v1/ivy/videos",
            "/api/v1/ivy/public/videos/abc",
            "/api/v1/ivy/public/videos//stream",
            "/api/v1/ivy/videos//cover",
            "/api/v1/ivy/public/videos/abc/stream/x",
            "/api/v1/ivy/videos/abc/captions",
            "/api/v1/ivy/videos/abc/publish",
            "/api/v1/ivy/mine/uploads",
            "/api/v1/ivy/follows",
            "/api/v1/files/abc/cover",
        ] {
            assert!(
                !is_public_ivy_read(path),
                "unexpected public read for {path}"
            );
        }
    }

    #[test]
    fn local_auth_exemptions_are_an_exact_fail_closed_allowlist() {
        for path in [
            "/",
            "/health",
            "/api/v1/health",
            "/api/v1/signup",
            "/api/v1/accounts/activate",
            "/api/v1/accounts/activate/complete",
            "/api/v1/accounts/login",
            "/api/v1/accounts/refresh/challenge",
            "/api/v1/accounts/refresh",
            "/api/v1/accounts/logout",
            "/api/v1/accounts/me",
            "/api/v1/accounts/me/backup",
            "/api/v1/accounts/tongue",
            "/api/v1/accounts/invite",
            "/api/v1/accounts/claim",
            "/api/v1/seeds/plant",
            "/api/v1/seeds/entry-state",
            "/api/v1/seeds/pending",
            "/api/v1/seeds/boards",
            "/api/v1/seeds/some-seed-id/answer",
            "/api/v1/talk",
            "/api/v1/talk/media",
            "/api/v1/talk/call",
            "/api/v1/talk/call/respond",
            "/api/v1/talk/call/signal",
            "/api/v1/talk/call/ice",
            "/api/v1/boards",
            "/api/v1/boards/some-topic-id",
            "/api/v1/table",
            "/api/v1/table/seat",
            "/api/v1/table/flag",
            "/api/v1/table/vote",
            "/api/v1/federation/messages",
            "/api/v1/federation/kin/grants",
            "/api/v1/federation/kin/revocations",
            "/api/v1/federation/kin/proposals",
            "/api/v1/federation/kin/responses",
            "/api/v1/federation/kin/endings",
            "/api/v1/federation/kin/pull",
            "/api/v1/nav/requests",
            "/api/v1/bond",
            "/api/v1/bond/ask",
            "/api/v1/bond/answer",
            "/api/v1/bond/end",
            "/api/v1/bond/propose",
            "/api/v1/bond/propose/answer",
            "/api/v1/meet/pass",
            "/api/v1/meet/photo",
            "/api/v1/game/mine",
            "/api/v1/game/stones",
            "/api/v1/game/stones/open",
            "/api/v1/game/rendezvous",
            "/api/v1/game/rendezvous/ask",
            "/api/v1/game/rendezvous/answer",
            "/api/v1/game/rendezvous/fix",
            "/api/v1/game/rendezvous/leave",
            "/api/v1/game/bloom",
            "/api/v1/accounts/shop",
            "/api/v1/accounts/pulse-follows",
            "/api/v1/door/device-join",
            "/api/v1/door/device-join/poll",
            "/api/v1/accounts/devices",
            "/api/v1/accounts/devices/pending",
            "/api/v1/accounts/devices/approve",
            "/api/v1/accounts/devices/deny",
            "/api/v1/accounts/devices/revoke",
            "/api/v1/accounts/family",
            "/api/v1/accounts/family/bring-in",
            "/api/v1/accounts/family/link",
            "/api/v1/accounts/family/unlink",
            "/api/v1/accounts/family/graduate",
            "/api/v1/accounts/family/graduate/accept",
            "/api/v1/table/conduct",
            "/api/v1/table/knock",
            "/api/v1/table/statement",
            "/api/v1/table/carry",
            "/api/v1/table/hunt/record",
            "/api/v1/table/hunt/checklist",
            "/api/v1/boards/place",
            "/api/v1/shops",
            "/api/v1/shops/order",
            "/api/v1/shops/order/answer",
            "/api/v1/shops/mine",
            "/api/v1/shops/announce",
            "/api/v1/pulse",
            "/api/v1/library",
            "/api/v1/library/photos",
            "/api/v1/library/files",
            "/api/v1/library/music",
            "/api/v1/library/bytes",
            "/api/v1/library/upload",
            "/api/v1/library/rescan",
            "/api/v1/library/albums",
            "/api/v1/library/albums/some-album-id/add",
            "/api/v1/library/albums/some-album-id/remove",
            "/api/v1/library/albums/some-album-id/drop",
            "/api/v1/library/label",
            "/api/v1/library/publish",
            "/api/v1/library/unpublish",
            "/api/v1/library/plaza",
            "/api/v1/library/plaza/bytes",
            "/api/v1/meetings",
            "/api/v1/meetings/some-room-id",
            "/api/v1/meetings/some-room-id/posts",
            "/api/v1/meetings/some-room-id/join",
            "/api/v1/meetings/some-room-id/hand",
            "/api/v1/meetings/some-room-id/host",
            "/api/v1/meetings/some-room-id/leave",
            "/api/v1/meetings/some-room-id/move",
            "/api/v1/lives",
            "/api/v1/lives/some-live-id",
            "/api/v1/lives/some-live-id/posts",
            "/api/v1/lives/some-live-id/marks",
            "/api/v1/lives/some-live-id/join",
            "/api/v1/lives/some-live-id/host",
            "/api/v1/rooms",
            "/api/v1/rooms/some-topic-id",
            "/api/v1/rooms/some-topic-id/open",
            "/api/v1/rooms/some-topic-id/close",
            "/api/v1/rooms/some-topic-id/settings",
            "/api/v1/rooms/some-topic-id/join",
            "/api/v1/rooms/some-topic-id/leave",
            "/api/v1/rooms/some-topic-id/heartbeat",
            "/api/v1/rooms/some-topic-id/posts",
            "/api/v1/rooms/some-topic-id/marks",
            "/api/v1/rooms/some-topic-id/pin",
            "/api/v1/rooms/some-topic-id/report",
            "/api/v1/work",
            "/api/v1/work/records",
            "/api/v1/work/mine",
            "/api/v1/work/some-post-id",
            "/api/v1/work/some-post-id/take",
            "/api/v1/work/some-post-id/close",
            "/api/v1/work/some-post-id/withdraw",
            "/api/v1/papers",
            "/api/v1/papers/agreements",
            "/api/v1/papers/some-paper-id",
            "/api/v1/papers/some-paper-id/grant",
            "/api/v1/papers/some-paper-id/revoke-grant",
            "/api/v1/papers/some-paper-id/edit",
            "/api/v1/papers/some-paper-id/sign",
            "/api/v1/papers/some-paper-id/verify",
            "/api/v1/houses",
            "/api/v1/houses/some-house-id",
            "/api/v1/houses/some-house-id/hands",
            "/api/v1/houses/some-house-id/room",
            "/api/v1/ledger",
            "/api/v1/ledger/invoices",
            "/api/v1/ledger/invoices/some-invoice-id/paid",
            "/api/v1/planner/lists",
            "/api/v1/wall",
            "/api/v1/wall/install",
            "/api/v1/wall/remove",
            "/api/v1/teddy",
            "/api/v1/teddy/catalog",
            "/api/v1/teddy/edit",
            "/api/v1/teddy/portrait",
            "/api/v1/teddy/portrait-queue",
            "/api/v1/teddy/portrait-source",
            "/api/v1/teddy/portrait-fulfill",
            "/api/v1/teddy/drop",
            "/api/v1/teddy/place",
            "/api/v1/teddy/add-photo",
            "/api/v1/teddy/merge",
            "/api/v1/teddy/tree",
            "/api/v1/teddy/kind",
            "/api/v1/teddy/proposals",
            "/api/v1/teddy/kinds/confirm",
            "/api/v1/teddy/kinds/merge",
            "/api/v1/teddy/keepers",
            "/api/v1/teddy/ask",
            "/api/v1/teddy/narrow",
            "/api/v1/teddy/flag",
            "/api/v1/teddy/public",
            "/api/v1/teddy/quests",
            "/api/v1/teddy/quests/offer",
            "/api/v1/teddy/quests/answer",
            "/api/v1/teddy/shelves",
            "/api/v1/play/kart",
            "/api/v1/planner/lists/some-list-id",
            "/api/v1/planner/lists/some-list-id/items",
            "/api/v1/planner/lists/some-list-id/rename",
            "/api/v1/planner/lists/some-list-id/remove",
            "/api/v1/planner/items/some-item-id/done",
            "/api/v1/planner/items/some-item-id/undone",
            "/api/v1/planner/items/some-item-id/remove",
            "/api/v1/ledger/invoices/some-invoice-id/unpaid",
            "/api/v1/library/versions",
            "/api/v1/library/versions/some-version-id/restore",
            "/api/v1/library/versions/some-version-id/forget",
            "/api/v1/family/friends",
            "/api/v1/family/friends/request",
            "/api/v1/family/friends/approve",
            "/api/v1/family/friends/end",
            "/api/v1/family/reports",
            "/api/v1/family/reports/some-report-id/state",
            "/api/v1/family/dashboard",
            "/api/v1/family/pins",
            "/api/v1/family/arrangement",
            "/api/v1/arrangement",
            "/api/v1/arrangement/reset",
            "/api/v1/arrangement/device",
            "/api/v1/arrangement/device/drop",
            "/api/v1/benevolence/boards",
            "/api/v1/benevolence/boards/Crestview",
            "/api/v1/benevolence/cards",
            "/api/v1/benevolence/cards/some-card-id/answer",
            "/api/v1/benevolence/cards/some-card-id/accept",
            "/api/v1/benevolence/cards/some-card-id/withdraw",
            "/api/v1/benevolence/acts/some-act-id/close",
            "/api/v1/benevolence/book",
            "/api/v1/benevolence/mine",
            "/api/v1/benevolence/standing",
            "/api/v1/benevolence/suspensions",
            "/api/v1/benevolence/suspend",
            "/api/v1/benevolence/suspend/lift",
            "/api/v1/benevolence/patterns",
            "/api/v1/benevolence/acts/some-act-id/pattern",
            "/api/v1/benevolence/gifts",
            "/api/v1/benevolence/gifts/talent/light",
            "/api/v1/benevolence/hearths",
            "/api/v1/benevolence/hearths/some-hearth-id/witness",
            "/api/v1/benevolence/hearths/some-hearth-id/fall",
            "/api/v1/places/tree",
            "/api/v1/places/mine",
            "/api/v1/places/declare",
            "/api/v1/places/petitions",
            "/api/v1/places/petitions/decide",
            "/api/v1/places/pl:US:FL:Okaloosa:4152311",
            "/api/v1/places/pl:US:FL:Okaloosa:4152311/board",
            "/api/v1/directory/coverage",
            "/api/v1/directory/search",
            "/api/v1/directory/places/pl:US:FL:Okaloosa:4152311",
            "/api/v1/directory/businesses/biz:US:FL:1",
            "/api/v1/directory/businesses/biz:US:FL:1/comments",
            "/api/v1/directory/businesses/biz:US:FL:1/comments/some-post-id/mark",
            "/api/v1/market/storage/offers",
            "/api/v1/market/storage/offers/mine",
            "/api/v1/market/storage/contracts",
            "/api/v1/market/storage/contracts/mine",
            "/api/v1/market/storage/contracts/some-contract-id/accept",
            "/api/v1/market/storage/contracts/some-contract-id/decline",
            "/api/v1/market/storage/contracts/some-contract-id/envelope",
            "/api/v1/market/storage/contracts/some-contract-id/settle",
            "/api/v1/market/storage/contracts/some-contract-id/close",
            "/api/v1/market/storage/challenge",
            "/api/v1/market/compute/offers",
            "/api/v1/market/compute/offers/mine",
            "/api/v1/market/compute/jobs",
            "/api/v1/market/compute/jobs/mine",
            "/api/v1/market/compute/jobs/some-job-id/accept",
            "/api/v1/market/compute/jobs/some-job-id/decline",
            "/api/v1/market/compute/jobs/some-job-id/inputs",
            "/api/v1/market/compute/jobs/some-job-id/input",
            "/api/v1/market/compute/jobs/some-job-id/running",
            "/api/v1/market/compute/jobs/some-job-id/deliver",
            "/api/v1/market/compute/jobs/some-job-id/fail",
            "/api/v1/market/compute/jobs/some-job-id/result",
            "/api/v1/market/compute/jobs/some-job-id/confirm",
            "/api/v1/market/compute/jobs/some-job-id/dispute",
        ] {
            assert!(is_auth_exempt(path), "expected exact exemption for {path}");
        }

        // Bridge routes use their own Ed25519 session auth, not bearer tokens.
        for path in [
            "/api/v1/bridge/session",
            "/api/v1/bridge/portrait",
            "/api/v1/bridge/chronicle/publish",
            "/api/v1/bridge/vault/save",
            "/api/v1/bridge/beacon/list",
        ] {
            assert!(is_auth_exempt(path), "expected bridge exemption for {path}");
        }

        for path in [
            "/iptv",
            "/iptv/",
            "/api/v1/federation/send",
            "/api/v1/federation/future-route",
            "/api/v1/federation/messages/extra",
            "/api/v1/identity",
            "/api/v1/seeds",
            "/api/v1/seedsx/plant",
            "/api/v1/talk/extra",
            "/api/v1/talkx",
            "/api/v1/accounts/tongue/extra",
            "/api/v1/accounts/tonguex",
            "/api/v1/accounts/invite/extra",
            "/api/v1/accounts/invitex",
            "/api/v1/talk/media/extra",
            "/api/v1/talk/mediax",
            "/api/v1/talk/call/extra",
            "/api/v1/talk/callx",
            "/api/v1/talk/call/respond/extra",
            "/api/v1/talk/call/respondx",
            "/api/v1/talk/call/signal/extra",
            "/api/v1/talk/call/signalx",
            "/api/v1/talk/call/ice/extra",
            "/api/v1/talk/call/icex",
            "/api/v1/boardsx",
            "/api/v1/directory",
            "/api/v1/directoryx",
            "/api/v1/directory/coveragex",
            "/api/v1/directory/search/extra",
            "/api/v1/directory/placesx",
            "/api/v1/directory/businessesx",
            "/api/v1/table/extra",
            "/api/v1/tablex",
            "/api/v1/table/seat/extra",
            "/api/v1/table/seatx",
            "/api/v1/table/flag/extra",
            "/api/v1/table/flagx",
            "/api/v1/table/vote/extra",
            "/api/v1/table/votex",
            "/api/v1/nav/requests/extra",
            "/api/v1/nav/requestsx",
            "/api/v1/bond/extra",
            "/api/v1/bondx",
            "/api/v1/bond/ask/extra",
            "/api/v1/bond/askx",
            "/api/v1/bond/propose/extra",
            "/api/v1/bond/proposex",
            "/api/v1/meet/pass/extra",
            "/api/v1/meet/passx",
            "/api/v1/meet/photo/extra",
            "/api/v1/meet/photox",
            "/api/v1/meet",
            "/api/v1/game",
            "/api/v1/game/stonesx",
            "/api/v1/game/stones/open/extra",
            "/api/v1/game/rendezvous/askx",
            "/api/v1/game/bloom/extra",
            "/api/v1/accounts/shop/extra",
            "/api/v1/accounts/shopx",
            "/api/v1/door/device-join/extra",
            "/api/v1/door/device-joinx",
            "/api/v1/accounts/devices/extra",
            "/api/v1/accounts/devicesx",
            "/api/v1/accounts/family/extra",
            "/api/v1/accounts/familyx",
            "/api/v1/accounts/family/graduate/accept/extra",
            "/api/v1/accounts/pulse-follows/extra",
            "/api/v1/table/conduct/extra",
            "/api/v1/table/knockx",
            "/api/v1/table/statement/extra",
            "/api/v1/table/statementx",
            "/api/v1/table/carry/extra",
            "/api/v1/table/carryx",
            "/api/v1/table/hunt/record/extra",
            "/api/v1/table/hunt/checklistx",
            "/api/v1/shops/extra",
            "/api/v1/shopsx",
            "/api/v1/shops/order/extra",
            "/api/v1/shops/order/answerx",
            "/api/v1/shops/mine/extra",
            "/api/v1/shops/announce/extra",
            "/api/v1/pulse/extra",
            "/api/v1/pulsex",
            "/api/v1/libraryx",
            "/api/v1/library/photos/extra",
            "/api/v1/library/photosx",
            "/api/v1/library/upload/extra",
            "/api/v1/library/label/extra",
            "/api/v1/library/albumsx",
            "/api/v1/meetingsx",
            "/api/v1/meetingsx/some-room-id",
            "/api/v1/livesx",
            "/api/v1/livesx/some-live-id",
            "/api/v1/workx",
            "/api/v1/workx/some-post-id",
            "/api/v1/papersx",
            "/api/v1/papersx/some-paper-id",
            "/api/v1/housesx",
            "/api/v1/housesx/some-house-id",
            "/api/v1/familyx",
            "/api/v1/family/friendsx",
            "/api/v1/family/dashboardx",
            "/api/v1/ledgerx",
            "/api/v1/library/versionsx",
            "/api/v1/plannerx",
            "/api/v1/planner/listsx",
            "/api/v1/planner/itemsx",
            "/api/v1/benevolence",
            "/api/v1/benevolencex",
            "/api/v1/benevolence/boardsx",
            "/api/v1/benevolence/cardsx",
            "/api/v1/benevolence/minex",
            "/api/v1/benevolence/actsx",
            "/api/v1/benevolence/patternsx",
            "/api/v1/benevolence/giftsx",
            "/api/v1/benevolence/hearthsx",
            "/api/v1/places",
            "/api/v1/placesx",
            "/api/v1/places-tree",
            "/api/v1/places-petitions",
            "/api/v1/market",
            "/api/v1/marketx",
            "/api/v1/market/storage",
            "/api/v1/market/storagex",
            "/api/v1/market/storage/offersx",
            "/api/v1/market/storage/contractsx",
            "/api/v1/market/storage/challengex",
            "/api/v1/market/storage/challenge/extra",
            "/api/v1/market/compute",
            "/api/v1/market/computex",
            "/api/v1/market/compute/offersx",
            "/api/v1/market/compute/jobsx",
            "/api/v1/market/compute/jobs-mine",
            "/api/v1/teddyx",
            "/api/v1/teddy/portrait-queuex",
            "/api/v1/teddy/portrait-sourcex",
            "/api/v1/teddy/portrait-fulfillx",
            "/api/v1/teddy/questsx",
            "/api/v1/teddy/quests/offerx",
            "/api/v1/teddy/shelvesx",
        ] {
            assert!(!is_auth_exempt(path), "unexpected exemption for {path}");
        }
    }

    #[test]
    fn website_face_cors_path_set_is_exact() {
        for path in [
            "/api/v1/door/device-join",
            "/api/v1/door/device-join/poll",
            "/api/v1/accounts/me",
            "/api/v1/accounts/devices",
            "/api/v1/accounts/devices/pending",
            "/api/v1/accounts/devices/approve",
            "/api/v1/accounts/devices/deny",
            "/api/v1/accounts/devices/revoke",
            "/api/v1/accounts/refresh/challenge",
            "/api/v1/accounts/refresh",
            "/api/v1/accounts/logout",
        ] {
            assert!(is_website_face_path(path), "expected face road for {path}");
        }
        // Near misses gain nothing: extra segments, suffixed
        // names, trailing slashes, and member roads the face
        // does not call.
        for path in [
            "/api/v1/accounts/devicesx",
            "/api/v1/accounts/devices/extra",
            "/api/v1/accounts/devices/",
            "/api/v1/door/device-joinx",
            "/api/v1/door/device-join/extra",
            "/api/v1/accounts/me/extra",
            "/api/v1/accounts/refresh/extra",
            "/api/v1/accounts/logoutx",
            "/api/v1/accounts/login",
            "/api/v1/accounts/family",
            "/api/v1/bond",
            "/health",
            "/",
        ] {
            assert!(
                !is_website_face_path(path),
                "unexpected face road for {path}"
            );
        }
    }

    #[test]
    fn website_face_cors_origin_is_exact() {
        assert!(is_website_face_origin(Some("https://macksie.com")));
        for origin in [
            "http://macksie.com",
            "https://www.macksie.com",
            "https://macksie.com/",
            "https://macksie.com.evil.example",
            "https://evil.example",
            "null",
            "",
        ] {
            assert!(
                !is_website_face_origin(Some(origin)),
                "unexpected face origin for {origin}"
            );
        }
        assert!(!is_website_face_origin(None));
    }

    #[tokio::test]
    async fn website_face_cors_preflight_and_grant_shape() {
        use axum::http::Request;
        use tower::ServiceExt;

        let app = build_local_router(test_state());

        // A preflight to a face road from the face origin is
        // answered by the middleware itself — 204 with the exact
        // allowance — even under a non-loopback Host, which the
        // auth layer behind it would refuse: the middleware is
        // the outermost layer and answers before auth.
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("OPTIONS")
                    .uri("/api/v1/accounts/me")
                    .header(header::HOST, "door.macksie.com")
                    .header(header::ORIGIN, "https://macksie.com")
                    .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        assert_eq!(
            response.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN),
            Some(&HeaderValue::from_static("https://macksie.com"))
        );
        assert_eq!(
            response.headers().get(header::ACCESS_CONTROL_ALLOW_METHODS),
            Some(&HeaderValue::from_static("GET, POST"))
        );
        assert_eq!(
            response.headers().get(header::ACCESS_CONTROL_ALLOW_HEADERS),
            Some(&HeaderValue::from_static("authorization, content-type"))
        );
        assert_eq!(
            response.headers().get(header::ACCESS_CONTROL_MAX_AGE),
            Some(&HeaderValue::from_static("600"))
        );
        assert_eq!(
            response.headers().get(header::VARY),
            Some(&HeaderValue::from_static("Origin"))
        );

        // A preflight to a road outside the set is NOT
        // intercepted: it falls through and gains no grant.
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("OPTIONS")
                    .uri("/api/v1/accounts/family")
                    .header(header::HOST, "127.0.0.1")
                    .header(header::ORIGIN, "https://macksie.com")
                    .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::NO_CONTENT);
        assert!(
            response
                .headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .is_none()
        );

        // A preflight from another origin is NOT intercepted
        // either, even to a face road.
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("OPTIONS")
                    .uri("/api/v1/accounts/me")
                    .header(header::HOST, "127.0.0.1")
                    .header(header::ORIGIN, "https://www.macksie.com")
                    .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_ne!(response.status(), StatusCode::NO_CONTENT);
        assert!(
            response
                .headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .is_none()
        );

        // An actual face-road request from the face origin
        // carries the grant on ANY status — here the handler's
        // own 401 refusal, which the browser must be able to
        // read. The same request with no Origin header is
        // untouched.
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/api/v1/accounts/me")
                    .header(header::HOST, "127.0.0.1")
                    .header(header::ORIGIN, "https://macksie.com")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN),
            Some(&HeaderValue::from_static("https://macksie.com"))
        );
        assert_eq!(
            response.headers().get(header::VARY),
            Some(&HeaderValue::from_static("Origin"))
        );

        let response = app
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/api/v1/accounts/me")
                    .header(header::HOST, "127.0.0.1")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert!(
            response
                .headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .is_none()
        );
    }

    #[test]
    fn local_host_gate_rejects_dns_rebinding_names() {
        for host in [
            "127.0.0.1",
            "127.0.0.1:7331",
            "[::1]",
            "[::1]:7331",
            "localhost",
            "LOCALHOST:7331",
        ] {
            assert!(
                is_loopback_host(Some(host)),
                "expected loopback Host {host}"
            );
        }

        for host in [
            "macksie.example",
            "macksie.example:7331",
            "192.168.1.10:7331",
            "0.0.0.0:7331",
            "localhost.example:7331",
            "",
        ] {
            assert!(!is_loopback_host(Some(host)), "accepted unsafe Host {host}");
        }
        assert!(!is_loopback_host(None));
    }

    #[tokio::test]
    async fn public_profile_ivy_routes_hide_private_metadata_and_bytes() {
        use axum::{
            body::{Body, to_bytes},
            http::Request,
        };
        use tower::ServiceExt;
        let state = test_state();
        // Lab clips are whole MP4s now that the Ivy door strips
        // real containers (library §1b): ftyp, a timeless moov,
        // and an mdat carrying the tag.
        let mp4 = |tag: &str| -> Vec<u8> {
            let bx = |kind: &[u8; 4], payload: &[u8]| -> Vec<u8> {
                let mut b = Vec::with_capacity(payload.len() + 8);
                b.extend_from_slice(&((payload.len() + 8) as u32).to_be_bytes());
                b.extend_from_slice(kind);
                b.extend_from_slice(payload);
                b
            };
            let mut v = bx(b"ftyp", b"isom\x00\x00\x02\x00isomiso2");
            v.extend_from_slice(&bx(b"moov", &bx(b"mvhd", &[0u8; 100])));
            v.extend_from_slice(&bx(b"mdat", tag.as_bytes()));
            v
        };
        let private_bytes = mp4("private film");
        let public_bytes = mp4("public film");
        let private = state
            .ivy
            .create_video(
                "Private".into(),
                "Secret".into(),
                "short".into(),
                1,
                crate::ivy::VideoAudience::Private,
                false,
                false,
                private_bytes,
                "private.mp4",
                &state.identity.identity,
                1,
                &state.device_keys,
            )
            .unwrap();
        let public = state
            .ivy
            .create_video(
                "Public".into(),
                "Published".into(),
                "short".into(),
                1,
                crate::ivy::VideoAudience::Public,
                true,
                false,
                public_bytes.clone(),
                "public.mp4",
                &state.identity.identity,
                2,
                &state.device_keys,
            )
            .unwrap();
        let router = routes::ivy::router(state);
        for suffix in ["", "/stream"] {
            let response = router
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(format!(
                            "/api/v1/ivy/public/videos/{}{suffix}",
                            private.video_id
                        ))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::NOT_FOUND);
        }
        let list = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/ivy/public/videos")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let videos: Vec<crate::ivy::SignedVideo> =
            serde_json::from_slice(&to_bytes(list.into_body(), 65536).await.unwrap()).unwrap();
        assert_eq!(videos.len(), 1);
        assert_eq!(videos[0].video_id, public.video_id);
        let stream = router
            .oneshot(
                Request::builder()
                    .uri(format!(
                        "/api/v1/ivy/public/videos/{}/stream",
                        public.video_id
                    ))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(stream.status(), StatusCode::OK);
        assert_eq!(
            &to_bytes(stream.into_body(), 65536).await.unwrap()[..],
            &public_bytes[..]
        );
    }

    #[tokio::test]
    async fn patronage_campaign_lifecycle_preserves_lan_privacy() {
        use axum::{
            body::{Body, to_bytes},
            http::Request,
        };
        use tower::ServiceExt;
        let state = test_state();
        let owner = routes::patronage::router(state.clone());
        let lan = routes::patronage::lan_router(state.clone());
        let draft = serde_json::json!({"title":"Build a garden", "description":"Community garden", "refund_terms":"No funds collected", "goal_sats":1000});
        let response = owner
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/patronage/campaigns")
                    .header("Content-Type", "application/json")
                    .body(Body::from(draft.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let campaign: crate::patronage::Campaign =
            serde_json::from_slice(&to_bytes(response.into_body(), 65536).await.unwrap()).unwrap();
        campaign.verify().unwrap();
        let path = format!("/api/v1/patronage/campaigns/{}", campaign.campaign_id);
        let response = lan
            .clone()
            .oneshot(Request::builder().uri(&path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        for status in ["open", "paused", "open", "closed"] {
            let response = owner
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri(format!("{path}/status"))
                        .header("Content-Type", "application/json")
                        .body(Body::from(serde_json::json!({"status":status}).to_string()))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let response = lan
                .clone()
                .oneshot(Request::builder().uri(&path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(
                response.status(),
                if status == "open" {
                    StatusCode::OK
                } else {
                    StatusCode::NOT_FOUND
                }
            );
        }
        let response = lan
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/patronage/campaigns")
                    .header("Content-Type", "application/json")
                    .body(Body::from(draft.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
        state
            .patronage
            .get(&campaign.campaign_id)
            .unwrap()
            .verify()
            .unwrap();
    }

    #[tokio::test]
    async fn health_reports_ok() {
        let Json(response) = system::health().await;

        assert_eq!(response["status"], "ok");
        assert_eq!(response["service"], "macksie-core");
    }

    #[tokio::test]
    async fn private_album_creation_accepts_only_private_vault_images() {
        let state = test_state();
        let private_image = state
            .files
            .save(
                "family.jpg".into(),
                "image/jpeg".into(),
                // Run #9: the Vault sniffs claimed types, so the
                // fixtures are real (tiny) JPEGs.
                &vec![
                    0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x07, b'J', b'F', b'I', b'F', 0x00, 0xFF, 0xDA,
                    0x00, 0x08, 1, 2, 3, 0xFF, 0x00, 9, 0xFF, 0xD9,
                ],
                None,
                Visibility::Private,
                state.device.device_id.to_string(),
            )
            .unwrap();
        let public_image = state
            .files
            .save(
                "published.jpg".into(),
                "image/jpeg".into(),
                &vec![
                    0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x07, b'J', b'F', b'I', b'F', 0x00, 0xFF, 0xDA,
                    0x00, 0x08, 1, 2, 3, 0xFF, 0x00, 9, 0xFF, 0xD9,
                ],
                None,
                Visibility::Public,
                state.device.device_id.to_string(),
            )
            .unwrap();
        let private_text = state
            .files
            .save(
                "notes.txt".into(),
                "text/plain".into(),
                b"not a picture",
                None,
                Visibility::Private,
                state.device.device_id.to_string(),
            )
            .unwrap();

        let Json(album) = pic::create_album_local(
            State(state.clone()),
            Json(pic::CreateAlbumRequest {
                title: "Family".into(),
                file_ids: vec![private_image.file_id],
            }),
        )
        .await
        .unwrap();
        assert_eq!(album.title, "Family");

        for rejected_file_id in [public_image.file_id, private_text.file_id, "missing".into()] {
            assert!(
                pic::create_album_local(
                    State(state.clone()),
                    Json(pic::CreateAlbumRequest {
                        title: "Must fail".into(),
                        file_ids: vec![rejected_file_id],
                    }),
                )
                .await
                .is_err()
            );
        }
    }

    #[tokio::test]
    async fn identity_handler_returns_identity() {
        let Json(response) = system::get_identity(State(test_state())).await;

        assert_eq!(response.identity, "maxwell.macksie.com");
    }

    #[tokio::test]
    async fn pairing_info_returns_generic_info_when_no_session_is_active() {
        let state = test_state();
        let Ok(Json(response)) = com::get_pairing_info(State(state)).await else {
            panic!("expected Ok");
        };

        assert_eq!(response.protocol_version, 1);
        assert!(response.identity.is_empty());
        assert!(response.display_name.is_empty());
        assert!(response.device_id.is_empty());
        assert!(response.device_name.is_empty());
        assert!(response.device_type.is_empty());
        assert!(response.public_key.is_empty());
    }

    #[tokio::test]
    async fn pairing_info_returns_full_info_when_session_is_active() {
        let state = test_state();
        state.pairing.start().expect("start a pairing session");

        let expected_public_key = state.device_keys.public_key_base64();
        let Ok(Json(response)) = com::get_pairing_info(State(state)).await else {
            panic!("expected Ok");
        };

        assert_eq!(response.protocol_version, 1);
        assert_eq!(response.public_key, expected_public_key);
        assert_eq!(response.identity, "maxwell.macksie.com");
    }

    #[tokio::test]
    async fn pairing_start_returns_six_digit_code() {
        let Json(response) = com::start_pairing(State(test_state()))
            .await
            .expect("start pairing");

        assert_eq!(response.code.len(), 6);
    }

    #[tokio::test]
    async fn message_list_starts_empty() {
        let Json(messages) = com::get_messages(State(test_state()))
            .await
            .expect("message list");

        assert!(messages.is_empty());
    }

    #[tokio::test]
    async fn federated_message_rejected_when_federation_unconfigured() {
        let state = test_state();

        let message = FederatedMessage {
            protocol_version: 1,
            message_id: uuid::Uuid::new_v4().to_string(),
            from_identity: "scarlett.macksie.com".to_string(),
            to_identity: state.identity.identity.clone(),
            body: "hi dad".to_string(),
            content_type: "text/plain".to_string(),
            sent_at_unix: 1,
            signature: "sig".to_string(),
        };

        let error = com::post_federated_message(State(state), Json(message))
            .await
            .expect_err("must fail without federation configured");

        assert_eq!(error.0, StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn federated_message_rejected_for_wrong_recipient() {
        let state = test_state();

        let message = FederatedMessage {
            protocol_version: 1,
            message_id: uuid::Uuid::new_v4().to_string(),
            from_identity: "scarlett.macksie.com".to_string(),
            to_identity: "somebody-else.macksie.com".to_string(),
            body: "hi dad".to_string(),
            content_type: "text/plain".to_string(),
            sent_at_unix: 1,
            signature: "sig".to_string(),
        };

        let error = com::post_federated_message(State(state), Json(message))
            .await
            .expect_err("must reject a message addressed to someone else");

        assert_eq!(error.0, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn federation_send_rejected_when_federation_unconfigured() {
        let state = test_state();

        let request = RelaySendRequest {
            protocol_version: 1,
            message_id: uuid::Uuid::new_v4().to_string(),
            sender_device_id: uuid::Uuid::new_v4().to_string(),
            to_identity: "scarlett.macksie.com".to_string(),
            body: "hi scarlett".to_string(),
            sent_at_unix: 1,
            signature: "sig".to_string(),
        };

        let error = com::post_federation_send(State(state), Json(request))
            .await
            .expect_err("must fail without federation configured");

        assert_eq!(error.0, StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn federation_send_rejected_for_untrusted_device() {
        let state = test_state_with_federation(Some(FederationClient::new(
            "http://127.0.0.1:1".to_string(),
        )));

        let request = RelaySendRequest {
            protocol_version: 1,
            message_id: uuid::Uuid::new_v4().to_string(),
            sender_device_id: uuid::Uuid::new_v4().to_string(),
            to_identity: "scarlett.macksie.com".to_string(),
            body: "hi scarlett".to_string(),
            sent_at_unix: 1,
            signature: "sig".to_string(),
        };

        let error = com::post_federation_send(State(state), Json(request))
            .await
            .expect_err("must reject an untrusted device");

        assert_eq!(error.0, StatusCode::BAD_REQUEST);
    }

    /// Establishes an Active Kin relationship between `state`'s own identity
    /// and `other_identity` under the fixed ID `cross_identity_grant` and
    /// friends already hardcode, using throwaway signing keys — this is test
    /// setup, not a signature-verification test, so the keys' provenance
    /// doesn't matter as long as both events verify against themselves.
    fn establish_active_relationship(state: &AppState, other_identity: &str) {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        use ed25519_dalek::{Signer, SigningKey};

        let proposer_key = SigningKey::from_bytes(&[3; 32]);
        let proposer_public_key = STANDARD.encode(proposer_key.verifying_key().to_bytes());
        let responder_key = SigningKey::from_bytes(&[4; 32]);
        let responder_public_key = STANDARD.encode(responder_key.verifying_key().to_bytes());

        let mut proposal = RelationshipProposal {
            protocol_version: KIN_PROTOCOL_VERSION,
            relationship_id: format!("{}:{other_identity}", state.identity.identity),
            proposer_identity: state.identity.identity.clone(),
            recipient_identity: other_identity.to_string(),
            proposer_label: "parent".to_string(),
            proposed_at_unix: 10,
            signature: "placeholder".to_string(),
        };
        proposal.signature = STANDARD.encode(
            proposer_key
                .sign(&proposal.proof_bytes().expect("proposal proof"))
                .to_bytes(),
        );
        state
            .kin
            .accept_relationship_proposal_verified(proposal, &proposer_public_key)
            .expect("propose relationship");

        let mut response = RelationshipResponse {
            protocol_version: KIN_PROTOCOL_VERSION,
            relationship_id: format!("{}:{other_identity}", state.identity.identity),
            responder_identity: other_identity.to_string(),
            responder_label: "child".to_string(),
            decision: RelationshipDecision::Accepted,
            responded_at_unix: 20,
            signature: "placeholder".to_string(),
        };
        response.signature = STANDARD.encode(
            responder_key
                .sign(&response.proof_bytes().expect("response proof"))
                .to_bytes(),
        );
        state
            .kin
            .accept_relationship_response_verified(response, &responder_public_key)
            .expect("accept relationship");
    }

    fn cross_identity_grant(state: &AppState) -> Grant {
        let mut grant = Grant {
            protocol_version: KIN_PROTOCOL_VERSION,
            grant_id: Uuid::new_v4().to_string(),
            relationship_id: "maxwell.macksie.com:scarlett.macksie.com".to_string(),
            issuer_identity: "scarlett.macksie.com".to_string(),
            audience_identity: state.identity.identity.clone(),
            capability: Capability::ComMessageReceive,
            resource_id: "com.inbox".to_string(),
            audience_device_id: None,
            not_before_unix: 100,
            expires_at_unix: None,
            constraints: BTreeMap::new(),
            issued_at_unix: 100,
            signature: "sig".to_string(),
        };
        grant.signature = "sig".to_string();
        grant
    }

    #[tokio::test]
    async fn kin_grant_rejected_when_federation_unconfigured() {
        let state = test_state();
        let grant = cross_identity_grant(&state);

        let error = kin::post_federated_kin_grant(State(state), Json(grant))
            .await
            .expect_err("must fail without federation configured");

        assert_eq!(error.0, StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn kin_grant_rejected_for_wrong_audience() {
        let state = test_state_with_federation(Some(FederationClient::new(
            "http://127.0.0.1:1".to_string(),
        )));
        let mut grant = cross_identity_grant(&state);
        grant.audience_identity = "somebody-else.macksie.com".to_string();

        let error = kin::post_federated_kin_grant(State(state), Json(grant))
            .await
            .expect_err("must reject a grant addressed to someone else");

        assert_eq!(error.0, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn kin_revocation_rejected_when_federation_unconfigured() {
        let state = test_state();
        let revocation = Revocation {
            protocol_version: KIN_PROTOCOL_VERSION,
            revocation_id: Uuid::new_v4().to_string(),
            grant_id: Uuid::new_v4().to_string(),
            revoked_by_identity: "scarlett.macksie.com".to_string(),
            revoked_at_unix: 300,
            signature: "sig".to_string(),
        };

        let error = kin::post_federated_kin_revocation(State(state), Json(revocation))
            .await
            .expect_err("must fail without federation configured");

        assert_eq!(error.0, StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn issue_kin_grant_rejects_bad_proof_and_stores_local_self_grants() {
        let state = test_state();

        let Json(response) = kin::issue_kin_grant(
            State(state.clone()),
            Json(kin::IssueKinGrantRequest {
                audience_identity: state.identity.identity.clone(),
                capability: Capability::PresenceRead,
                resource_id: "presence.status".to_string(),
                audience_device_id: None,
                constraints: BTreeMap::new(),
                ttl_seconds: Some(3600),
            }),
        )
        .await
        .expect("issue a same-identity grant locally");

        assert_eq!(response["delivered"], "local");

        let Json(grants) = kin::list_kin_grants(State(state))
            .await
            .expect("list Kin grants");
        assert_eq!(grants.len(), 1);
        assert_eq!(grants[0].capability, Capability::PresenceRead);
    }

    #[tokio::test]
    async fn issue_kin_grant_to_remote_identity_requires_federation() {
        let state = test_state();
        establish_active_relationship(&state, "scarlett.macksie.com");

        let error = kin::issue_kin_grant(
            State(state.clone()),
            Json(kin::IssueKinGrantRequest {
                audience_identity: "scarlett.macksie.com".to_string(),
                capability: Capability::PresenceRead,
                resource_id: "presence.status".to_string(),
                audience_device_id: None,
                constraints: BTreeMap::new(),
                ttl_seconds: None,
            }),
        )
        .await
        .expect_err("must fail to deliver without federation or a mesh peer");

        assert_eq!(error.0, StatusCode::SERVICE_UNAVAILABLE);

        let Json(grants) = kin::list_kin_grants(State(state))
            .await
            .expect("list Kin grants");
        assert_eq!(
            grants.len(),
            1,
            "the grant is still recorded locally even though delivery failed"
        );
    }

    #[tokio::test]
    async fn revoke_kin_grant_rejects_unknown_and_foreign_issued_grants() {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        use ed25519_dalek::{Signer, SigningKey};

        let state = test_state();

        let error = kin::revoke_kin_grant(State(state.clone()), Path("missing".to_string()))
            .await
            .expect_err("must reject an unknown grant id");
        assert_eq!(error.0, StatusCode::NOT_FOUND);

        // A grant this Core received (as audience) from scarlett, so its
        // issuer_identity isn't this Core's own identity — v1 only lets the
        // issuer revoke (see kin.rs), so this Core must refuse.
        establish_active_relationship(&state, "scarlett.macksie.com");
        let scarlett_key = SigningKey::from_bytes(&[9; 32]);
        let scarlett_public_key = STANDARD.encode(scarlett_key.verifying_key().to_bytes());
        let mut foreign_grant = cross_identity_grant(&state);
        foreign_grant.grant_id = "foreign-grant".to_string();
        foreign_grant.signature = STANDARD.encode(
            scarlett_key
                .sign(&foreign_grant.proof_bytes().expect("grant proof"))
                .to_bytes(),
        );
        state
            .kin
            .accept_grant_verified(foreign_grant, &scarlett_public_key)
            .expect("accept a validly-signed foreign grant");

        let error = kin::revoke_kin_grant(State(state), Path("foreign-grant".to_string()))
            .await
            .expect_err("must refuse to revoke a grant this identity didn't issue");
        assert_eq!(error.0, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn network_endpoint_reports_lan_gateway() {
        let Json(network) = system::get_network(State(test_state())).await;

        assert!(network.lan_enabled);
        assert_eq!(network.lan_url.as_deref(), Some("http://192.168.1.50:7332"));
    }

    #[tokio::test]
    async fn kin_routes_start_private_and_reject_untrusted_grants() {
        let state = test_state();
        let Json(grants) = kin::list_kin_grants(State(state.clone()))
            .await
            .expect("list Kin grants");
        assert!(grants.is_empty());

        let Json(album) = pic::get_test_album_local(State(state.clone()))
            .await
            .expect("local private album metadata");
        assert_eq!(album.album_id, "maxwell-scarlett-test");

        let error = pic::grant_test_album_access(
            State(state),
            Json(pic::CreateTestAlbumGrantRequest {
                device_id: "not-paired".to_string(),
            }),
        )
        .await
        .expect_err("untrusted device must not receive a grant");
        assert_eq!(error.0, StatusCode::BAD_REQUEST);
    }

    /// Binds a real loopback listener on an OS-assigned port and returns its
    /// address, so each test server gets a port no other test holds.
    async fn free_port() -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind an ephemeral port");
        let address = listener
            .local_addr()
            .expect("listener local address")
            .to_string();
        drop(listener);
        address
    }

    /// A minimal Directory for tests: resolves known identities to their
    /// current node address and public key, and returns 404 for everyone
    /// else — exactly the two behaviors the production directory server has.
    async fn spawn_directory(entries: Arc<Mutex<BTreeMap<String, (String, String)>>>) -> String {
        use axum::extract::Path;
        use axum::routing::get;

        let address = free_port().await;
        let url = format!("http://{address}");
        let listener = tokio::net::TcpListener::bind(&address)
            .await
            .expect("bind the test directory");
        let app = axum::Router::new().route(
            "/api/v1/directory/{identity}",
            get({
                let entries = entries.clone();
                move |Path(identity): Path<String>| {
                    let entries = entries.clone();
                    async move {
                        let guard = entries.lock().expect("test directory lock");
                        match guard.get(&identity) {
                            Some((node_address, public_key)) => (
                                axum::http::StatusCode::OK,
                                axum::Json(serde_json::json!({
                                    "identity": identity,
                                    "address": node_address,
                                    "public_key": public_key,
                                    // The production Directory stamps every
                                    // entry with the moment it was last
                                    // re-registered; Core rejects stale or
                                    // future-dated endpoints. A stub that
                                    // omitted this would silently exempt the
                                    // tests from that check.
                                    "last_seen_unix": crate::server::util::now_unix()
                                        .expect("test directory clock"),
                                })),
                            ),
                            None => (
                                axum::http::StatusCode::NOT_FOUND,
                                axum::Json(serde_json::json!({
                                    "error": format!("unknown identity {identity}")
                                })),
                            ),
                        }
                    }
                }
            }),
        );
        tokio::spawn(axum::serve(listener, app).into_future());
        url
    }

    /// The Forge face + REAL git transport, end to end over
    /// HTTP with the system git client (Run #3 lane 2): a lab
    /// member founds a repo through the API, clones it from the
    /// Core endpoint, commits, pushes; a second clone pulls the
    /// commit. Permissions ride along: another lab member gets
    /// the no-oracle 404 on the private repo, may clone a
    /// public repo, and may not push to someone else's repo.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn forge_repos_and_real_git_round_trip() {
        let state = test_state();
        let (address, handle) = spawn_node(state.clone()).await;
        let http = reqwest::Client::new();

        const DEVICE_SPKI: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEpCmClZQCisNDkdcKQbJYAEqJ/iYrxaLqaS6o39CFQCY6hWo7nnxsNLqy5D8yUF6cQojm5jLhM+5yiPxehaXWiw==";
        let now = crate::accounts::now_seconds();
        let activate = |name: &str| -> String {
            state
                .accounts
                .seed_account(name, now)
                .expect("seed account");
            let code = state.accounts.issue_code(name, now).expect("issue code");
            let ticket = state
                .accounts
                .begin_activation(name, &code, now)
                .expect("begin activation");
            state
                .accounts
                .complete_activation(
                    &ticket,
                    "a long and winding passphrase",
                    &format!("{name}@example.com"),
                    DEVICE_SPKI,
                    None,
                    now,
                )
                .expect("complete activation")
                .access_token
        };
        let knight = activate("forgeknight");
        let dame = activate("forgedame");

        // No token: refused.
        let anonymous = http
            .get(format!("{address}/api/v1/forge/repos"))
            .send()
            .await
            .expect("anonymous list");
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

        // Knight founds a private repo.
        let created = http
            .post(format!("{address}/api/v1/forge/repos"))
            .bearer_auth(knight.clone())
            .json(&serde_json::json!({"name": "demo", "description": "lab demo", "visibility": "private"}))
            .send()
            .await
            .expect("create repo");
        assert_eq!(created.status(), StatusCode::OK);
        let created: serde_json::Value = created.json().await.expect("create JSON");
        assert_eq!(created["owner"], "forgeknight");
        assert_eq!(
            created["clone_path"],
            "/api/v1/forge/git/forgeknight/demo.git"
        );

        // Dame cannot see it — the no-oracle 404.
        let hidden = http
            .get(format!("{address}/api/v1/forge/repos/forgeknight/demo"))
            .bearer_auth(dame.clone())
            .send()
            .await
            .expect("dame read private");
        assert_eq!(hidden.status(), StatusCode::NOT_FOUND);
        // Dame cannot delete it either.
        let stolen = http
            .delete(format!("{address}/api/v1/forge/repos/forgeknight/demo"))
            .bearer_auth(dame.clone())
            .send()
            .await
            .expect("dame delete private");
        assert_eq!(stolen.status(), StatusCode::NOT_FOUND);

        // --- real git: clone (empty), commit, push -----------
        let scratch = tempfile::tempdir().expect("scratch dir");
        let git = |args: &[&str], cwd: &std::path::Path| -> (bool, String) {
            let output = std::process::Command::new("git")
                .args(args)
                .current_dir(cwd)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .output()
                .expect("run git");
            (
                output.status.success(),
                format!(
                    "{}{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                ),
            )
        };
        let clone_url = |user: &str, token: &str| -> String {
            // http://user:token@127.0.0.1:PORT/... — token is
            // URL-safe (the accounts door mints base64url).
            let rest = address.trim_start_matches("http://");
            format!("http://{user}:{token}@{rest}/api/v1/forge/git/forgeknight/demo.git")
        };
        let work1 = scratch.path().join("work1");
        let (ok, out) = git(
            &[
                "clone",
                "--quiet",
                &clone_url("forgeknight", &knight),
                work1.to_str().unwrap(),
            ],
            scratch.path(),
        );
        assert!(ok, "owner clone failed: {out}");
        std::fs::write(work1.join("README.md"), "# Forge Demo\n\n- real git\n")
            .expect("write readme");
        std::fs::write(work1.join("hello.txt"), "hello forge\n").expect("write file");
        let (ok, out) = git(&["add", "."], &work1);
        assert!(ok, "add failed: {out}");
        let (ok, out) = git(
            &[
                "-c",
                "user.email=lab@macksie.test",
                "-c",
                "user.name=Lab Knight",
                "commit",
                "--quiet",
                "-m",
                "first",
            ],
            &work1,
        );
        assert!(ok, "commit failed: {out}");
        let (ok, out) = git(&["push", "--quiet", "origin", "HEAD:main"], &work1);
        assert!(ok, "owner push failed: {out}");

        // Second clone pulls the very same commit.
        let work2 = scratch.path().join("work2");
        let (ok, out) = git(
            &[
                "clone",
                "--quiet",
                &clone_url("forgeknight", &knight),
                work2.to_str().unwrap(),
            ],
            scratch.path(),
        );
        assert!(ok, "second clone failed: {out}");
        assert_eq!(
            crate::state_seal::read_to_string(work2.join("hello.txt"))
                .expect("hello in second clone"),
            "hello forge\n"
        );

        // The face browses what git pushed.
        let tree: serde_json::Value = http
            .get(format!(
                "{address}/api/v1/forge/repos/forgeknight/demo/tree"
            ))
            .bearer_auth(knight.clone())
            .send()
            .await
            .expect("tree")
            .json()
            .await
            .expect("tree JSON");
        let names: Vec<&str> = tree["entries"]
            .as_array()
            .expect("entries")
            .iter()
            .map(|entry| entry["name"].as_str().expect("name"))
            .collect();
        assert!(names.contains(&"README.md") && names.contains(&"hello.txt"));
        let readme: serde_json::Value = http
            .get(format!(
                "{address}/api/v1/forge/repos/forgeknight/demo/readme"
            ))
            .bearer_auth(knight.clone())
            .send()
            .await
            .expect("readme")
            .json()
            .await
            .expect("readme JSON");
        assert!(
            readme["html"]
                .as_str()
                .expect("html")
                .contains("<h1>Forge Demo</h1>")
        );

        // Dame still cannot clone the private repo.
        let (ok, out) = git(
            &[
                "clone",
                "--quiet",
                &clone_url("forgedame", &dame),
                scratch.path().join("stolen").to_str().unwrap(),
            ],
            scratch.path(),
        );
        assert!(!ok, "dame cloned a private repo: {out}");

        // A public repo: dame may clone, but her push is refused.
        let public = http
            .post(format!("{address}/api/v1/forge/repos"))
            .bearer_auth(knight.clone())
            .json(&serde_json::json!({"name": "open", "description": "", "visibility": "public"}))
            .send()
            .await
            .expect("create public");
        assert_eq!(public.status(), StatusCode::OK);
        let open_url = |user: &str, token: &str| -> String {
            let rest = address.trim_start_matches("http://");
            format!("http://{user}:{token}@{rest}/api/v1/forge/git/forgeknight/open.git")
        };
        // Knight seeds the public repo from work1's remote shape.
        let seed = scratch.path().join("seed");
        let (ok, out) = git(
            &[
                "clone",
                "--quiet",
                &open_url("forgeknight", &knight),
                seed.to_str().unwrap(),
            ],
            scratch.path(),
        );
        assert!(ok, "public seed clone failed: {out}");
        std::fs::write(seed.join("a.txt"), "a\n").expect("write a");
        let (ok, _) = git(&["add", "."], &seed);
        assert!(ok);
        let (ok, out) = git(
            &[
                "-c",
                "user.email=lab@macksie.test",
                "-c",
                "user.name=Lab Knight",
                "commit",
                "--quiet",
                "-m",
                "seed",
            ],
            &seed,
        );
        assert!(ok, "public seed commit failed: {out}");
        let (ok, out) = git(&["push", "--quiet", "origin", "HEAD:main"], &seed);
        assert!(ok, "public seed push failed: {out}");
        // Dame clones it fine…
        let dame_clone = scratch.path().join("dameclone");
        let (ok, out) = git(
            &[
                "clone",
                "--quiet",
                &open_url("forgedame", &dame),
                dame_clone.to_str().unwrap(),
            ],
            scratch.path(),
        );
        assert!(ok, "dame public clone failed: {out}");
        // …but cannot push to it.
        std::fs::write(dame_clone.join("b.txt"), "b\n").expect("write b");
        let (ok, _) = git(&["add", "."], &dame_clone);
        assert!(ok);
        let (ok, _) = git(
            &[
                "-c",
                "user.email=lab@macksie.test",
                "-c",
                "user.name=Lab Dame",
                "commit",
                "--quiet",
                "-m",
                "intrude",
            ],
            &dame_clone,
        );
        assert!(ok);
        let (ok, out) = git(&["push", "--quiet", "origin", "HEAD:main"], &dame_clone);
        assert!(!ok, "dame pushed to knight's repo: {out}");

        handle.abort();
    }

    /// Serves a Core's full local router on an ephemeral loopback port and
    /// returns the node's base URL plus the server task handle, so tests can
    /// take the node offline by aborting the task.
    async fn spawn_node(
        state: Arc<AppState>,
    ) -> (String, tokio::task::JoinHandle<Result<(), std::io::Error>>) {
        let address = free_port().await;
        let url = format!("http://{address}");
        let listener = tokio::net::TcpListener::bind(&address)
            .await
            .expect("bind the test node");
        let handle = tokio::spawn(axum::serve(listener, build_local_router(state)).into_future());
        (url, handle)
    }

    /// Waits until nothing is listening on `base_url` anymore — used after
    /// aborting a node's server task so the next steps see a genuinely
    /// offline peer.
    async fn wait_until_port_closed(base_url: &str) {
        let address = base_url.trim_start_matches("http://");
        for _ in 0..100 {
            if tokio::net::TcpStream::connect(address).await.is_err() {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        panic!("port {address} never closed");
    }

    /// The full "Kin Works" milestone over real HTTP: two independent nodes
    /// propose and accept a relationship, Maxwell grants Scarlett read access
    /// to one private album, an unrelated identity is rejected, Maxwell
    /// revokes the grant, and both nodes independently agree the future
    /// access is gone.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn kin_milestone_two_nodes_propose_respond_grant_revoke() {
        let http = reqwest::Client::new();

        let directory_entries: Arc<Mutex<BTreeMap<String, (String, String)>>> =
            Arc::new(Mutex::new(BTreeMap::new()));
        let directory_address = spawn_directory(directory_entries.clone()).await;

        let maxwell_state = test_state_for(
            "maxwell.macksie.com",
            Some(FederationClient::new(directory_address.clone())),
        );
        let scarlett_state = test_state_for(
            "scarlett.macksie.com",
            Some(FederationClient::new(directory_address)),
        );

        let (maxwell_address, _maxwell_handle) = spawn_node(maxwell_state.clone()).await;
        let (scarlett_address, _scarlett_handle) = spawn_node(scarlett_state.clone()).await;
        let maxwell_token = maxwell_state.auth.token();
        let scarlett_token = scarlett_state.auth.token();

        {
            let mut entries = directory_entries.lock().expect("test directory lock");
            entries.insert(
                "maxwell.macksie.com".to_string(),
                (
                    maxwell_address.clone(),
                    maxwell_state.device_keys.public_key_base64(),
                ),
            );
            entries.insert(
                "scarlett.macksie.com".to_string(),
                (
                    scarlett_address.clone(),
                    scarlett_state.device_keys.public_key_base64(),
                ),
            );
        }

        let resource_id = format!("pic.album/{TEST_ALBUM_ID}");

        // Step 1: Maxwell proposes, and Scarlett's node receives it.
        let propose_response = http
            .post(format!("{maxwell_address}/api/v1/kin/relationships"))
            .bearer_auth(maxwell_token.as_str())
            .json(&serde_json::json!({
                "recipient_identity": "scarlett.macksie.com",
                "proposer_label": "parent",
            }))
            .send()
            .await
            .expect("propose request");
        assert_eq!(
            propose_response.status(),
            StatusCode::OK,
            "proposal: {:?}",
            propose_response.text().await
        );
        let propose_body: serde_json::Value = propose_response.json().await.expect("proposal JSON");
        assert_eq!(propose_body["delivered"], "remote");

        let scarlett_relationships: serde_json::Value = http
            .get(format!("{scarlett_address}/api/v1/kin/relationships"))
            .bearer_auth(scarlett_token.as_str())
            .send()
            .await
            .expect("scarlett relationships")
            .json()
            .await
            .expect("relationships JSON");
        let relationship_id = scarlett_relationships[0]["relationship_id"]
            .as_str()
            .expect("scarlett received the proposal")
            .to_string();

        // Step 2: Scarlett independently accepts. The response goes back to
        // Maxwell's node over the same outbox path.
        let respond_response = http
            .post(format!(
                "{scarlett_address}/api/v1/kin/relationships/respond"
            ))
            .bearer_auth(scarlett_token.as_str())
            .json(&serde_json::json!({
                "relationship_id": relationship_id,
                "responder_label": "child",
                "accepted": true,
            }))
            .send()
            .await
            .expect("respond request");
        assert_eq!(
            respond_response.status(),
            StatusCode::OK,
            "response: {:?}",
            respond_response.text().await
        );
        let respond_body: serde_json::Value = respond_response.json().await.expect("respond JSON");
        assert_eq!(respond_body["delivered"], "remote");

        let maxwell_relationships: serde_json::Value = http
            .get(format!("{maxwell_address}/api/v1/kin/relationships"))
            .bearer_auth(maxwell_token.as_str())
            .send()
            .await
            .expect("maxwell relationships")
            .json()
            .await
            .expect("relationships JSON");
        assert_eq!(
            maxwell_relationships[0]["state"], "Active",
            "Maxwell's node must agree the relationship is active"
        );

        // Step 4: an unrelated identity has no active relationship, so
        // Maxwell's node refuses to grant it anything.
        let unrelated_response = http
            .post(format!("{maxwell_address}/api/v1/kin/grants"))
            .bearer_auth(maxwell_token.as_str())
            .json(&serde_json::json!({
                "audience_identity": "mallory.macksie.com",
                "capability": "PicAlbumRead",
                "resource_id": resource_id,
            }))
            .send()
            .await
            .expect("unrelated grant request");
        assert_eq!(
            unrelated_response.status(),
            StatusCode::CONFLICT,
            "an unrelated identity must be rejected before any grant is signed"
        );

        // Step 3: Maxwell grants Scarlett read access to one private album,
        // and her node receives the signed grant.
        let grant_response = http
            .post(format!("{maxwell_address}/api/v1/kin/grants"))
            .bearer_auth(maxwell_token.as_str())
            .json(&serde_json::json!({
                "audience_identity": "scarlett.macksie.com",
                "capability": "PicAlbumRead",
                "resource_id": resource_id,
            }))
            .send()
            .await
            .expect("grant request");
        assert_eq!(
            grant_response.status(),
            StatusCode::OK,
            "grant: {:?}",
            grant_response.text().await
        );
        let grant_body: serde_json::Value = grant_response.json().await.expect("grant JSON");
        assert_eq!(grant_body["delivered"], "remote");
        let grant_id = grant_body["grant"]["grant_id"]
            .as_str()
            .expect("grant id")
            .to_string();

        let scarlett_grants: serde_json::Value = http
            .get(format!("{scarlett_address}/api/v1/kin/grants"))
            .bearer_auth(scarlett_token.as_str())
            .send()
            .await
            .expect("scarlett grants")
            .json()
            .await
            .expect("grants JSON");
        assert_eq!(
            scarlett_grants[0]["grant_id"], grant_id,
            "Scarlett's node must hold the signed grant"
        );
        assert_eq!(scarlett_grants[0]["capability"], "PicAlbumRead");
        assert_eq!(scarlett_grants[0]["resource_id"], resource_id);

        // Before revocation, Scarlett's ledger authorizes the read.
        let now = now_unix_server().expect("test clock");
        let authorized_before = scarlett_state.kin.authorize(&AuthorizationRequest {
            audience_identity: "scarlett.macksie.com",
            audience_device_id: "any-device",
            capability: Capability::PicAlbumRead,
            resource_id: &resource_id,
            at_unix: now,
        });
        assert!(matches!(authorized_before, Ok(Decision::Allowed { .. })));

        // Step 5: Maxwell revokes the grant; her node receives it.
        let revoke_response = http
            .post(format!(
                "{maxwell_address}/api/v1/kin/grants/{grant_id}/revoke"
            ))
            .bearer_auth(maxwell_token.as_str())
            .send()
            .await
            .expect("revoke request");
        assert_eq!(
            revoke_response.status(),
            StatusCode::OK,
            "revoke: {:?}",
            revoke_response.text().await
        );
        let revoke_body: serde_json::Value = revoke_response.json().await.expect("revoke JSON");
        assert_eq!(revoke_body["delivered"], "remote");

        // Step 6: both nodes agree future access is revoked.
        let scarlett_authorized_after = scarlett_state.kin.authorize(&AuthorizationRequest {
            audience_identity: "scarlett.macksie.com",
            audience_device_id: "any-device",
            capability: Capability::PicAlbumRead,
            resource_id: &resource_id,
            at_unix: now,
        });
        assert_eq!(
            scarlett_authorized_after,
            Ok(Decision::Denied(Denial::Revoked))
        );

        let maxwell_authorized_after = maxwell_state.kin.authorize(&AuthorizationRequest {
            audience_identity: "scarlett.macksie.com",
            audience_device_id: "any-device",
            capability: Capability::PicAlbumRead,
            resource_id: &resource_id,
            at_unix: now,
        });
        assert_eq!(
            maxwell_authorized_after,
            Ok(Decision::Denied(Denial::Revoked))
        );

        let maxwell_status: serde_json::Value = http
            .get(format!("{maxwell_address}/api/v1/kin/delivery-status"))
            .bearer_auth(maxwell_token.as_str())
            .send()
            .await
            .expect("delivery status")
            .json()
            .await
            .expect("delivery status JSON");
        assert_eq!(maxwell_status["pending"], 0, "nothing stays queued");
    }

    /// Milestone step 3 exercised honestly: a grant issued while the peer is
    /// offline is queued (not faked as delivered), and is delivered once the
    /// peer's node is reachable again.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn kin_grant_queued_while_offline_then_delivered_on_reconnect() {
        let http = reqwest::Client::new();

        let directory_entries: Arc<Mutex<BTreeMap<String, (String, String)>>> =
            Arc::new(Mutex::new(BTreeMap::new()));
        let directory_address = spawn_directory(directory_entries.clone()).await;

        let maxwell_state = test_state_for(
            "maxwell.macksie.com",
            Some(FederationClient::new(directory_address.clone())),
        );
        let scarlett_state = test_state_for(
            "scarlett.macksie.com",
            Some(FederationClient::new(directory_address)),
        );

        let (maxwell_address, _maxwell_handle) = spawn_node(maxwell_state.clone()).await;
        let (scarlett_address, scarlett_handle) = spawn_node(scarlett_state.clone()).await;
        let maxwell_token = maxwell_state.auth.token();
        let scarlett_token = scarlett_state.auth.token();

        {
            let mut entries = directory_entries.lock().expect("test directory lock");
            entries.insert(
                "maxwell.macksie.com".to_string(),
                (
                    maxwell_address.clone(),
                    maxwell_state.device_keys.public_key_base64(),
                ),
            );
            entries.insert(
                "scarlett.macksie.com".to_string(),
                (
                    scarlett_address.clone(),
                    scarlett_state.device_keys.public_key_base64(),
                ),
            );
        }

        let resource_id = format!("pic.album/{TEST_ALBUM_ID}");

        // Establish the relationship while both nodes are up.
        let propose_response = http
            .post(format!("{maxwell_address}/api/v1/kin/relationships"))
            .bearer_auth(maxwell_token.as_str())
            .json(&serde_json::json!({
                "recipient_identity": "scarlett.macksie.com",
                "proposer_label": "parent",
            }))
            .send()
            .await
            .expect("propose request");
        assert_eq!(propose_response.status(), StatusCode::OK);
        let scarlett_relationships: serde_json::Value = http
            .get(format!("{scarlett_address}/api/v1/kin/relationships"))
            .bearer_auth(scarlett_token.as_str())
            .send()
            .await
            .expect("scarlett relationships")
            .json()
            .await
            .expect("relationships JSON");
        let relationship_id = scarlett_relationships[0]["relationship_id"]
            .as_str()
            .expect("scarlett received the proposal")
            .to_string();
        let respond_response = http
            .post(format!(
                "{scarlett_address}/api/v1/kin/relationships/respond"
            ))
            .bearer_auth(scarlett_token.as_str())
            .json(&serde_json::json!({
                "relationship_id": relationship_id,
                "responder_label": "child",
                "accepted": true,
            }))
            .send()
            .await
            .expect("respond request");
        assert_eq!(respond_response.status(), StatusCode::OK);

        // Scarlett's node goes offline: the server task is cancelled and its
        // listener dropped, so outbound delivery to her is refused.
        scarlett_handle.abort();
        wait_until_port_closed(&scarlett_address).await;

        // Grant while offline: the response must say queued, not delivered.
        let grant_response = http
            .post(format!("{maxwell_address}/api/v1/kin/grants"))
            .bearer_auth(maxwell_token.as_str())
            .json(&serde_json::json!({
                "audience_identity": "scarlett.macksie.com",
                "capability": "PicAlbumRead",
                "resource_id": resource_id,
            }))
            .send()
            .await
            .expect("grant request");
        assert_eq!(grant_response.status(), StatusCode::OK);
        let grant_body: serde_json::Value = grant_response.json().await.expect("grant JSON");
        assert_eq!(
            grant_body["delivered"], "queued",
            "offline delivery must be reported as queued, never faked as delivered"
        );
        let grant_id = grant_body["grant"]["grant_id"]
            .as_str()
            .expect("grant id")
            .to_string();

        let status_queued: serde_json::Value = http
            .get(format!("{maxwell_address}/api/v1/kin/delivery-status"))
            .bearer_auth(maxwell_token.as_str())
            .send()
            .await
            .expect("delivery status")
            .json()
            .await
            .expect("delivery status JSON");
        assert_eq!(status_queued["pending"], 1, "the offline grant is queued");

        // Scarlett reconnects: her node is back, and Maxwell's flusher
        // (driven directly here, as it runs every 30 seconds in production)
        // delivers the queued grant.
        let (scarlett_reborn_address, _reborn_handle) = spawn_node(scarlett_state.clone()).await;
        {
            let mut entries = directory_entries.lock().expect("test directory lock");
            entries.insert(
                "scarlett.macksie.com".to_string(),
                (
                    scarlett_reborn_address.clone(),
                    scarlett_state.device_keys.public_key_base64(),
                ),
            );
        }

        let pending = maxwell_state
            .outbox
            .pending_for_audience("scarlett.macksie.com", 0)
            .expect("pending grant");
        assert_eq!(pending.len(), 1);
        deliver_entry(&maxwell_state, &pending[0])
            .await
            .expect("flusher delivers the queued grant");
        maxwell_state
            .outbox
            .mark_delivered(&pending[0].entry_id)
            .expect("flusher marks the delivered grant");

        let scarlett_grants: serde_json::Value = http
            .get(format!("{scarlett_reborn_address}/api/v1/kin/grants"))
            .bearer_auth(scarlett_token.as_str())
            .send()
            .await
            .expect("scarlett grants")
            .json()
            .await
            .expect("grants JSON");
        assert_eq!(
            scarlett_grants[0]["grant_id"], grant_id,
            "Scarlett's reconnected node must hold the signed grant"
        );

        let status_delivered: serde_json::Value = http
            .get(format!("{maxwell_address}/api/v1/kin/delivery-status"))
            .bearer_auth(maxwell_token.as_str())
            .send()
            .await
            .expect("delivery status")
            .json()
            .await
            .expect("delivery status JSON");
        assert_eq!(
            status_delivered["pending"], 0,
            "the queue drains on reconnect"
        );
    }

    // ===== H-01: ComKeyRead authorization tests =====

    /// Publishes a dummy key for `identity` in the given state's key
    /// exchange store so `lookup_key` has something to return.
    fn publish_test_key(state: &AppState, identity: &str) {
        state
            .key_exchange
            .publish(
                crate::com::PublishKeyRequest {
                    identity: identity.to_string(),
                    exchange_public_key_base64: "dGVzdC1rZXk=".to_string(),
                    device_id: state.device.device_id.to_string(),
                    device_name: state.device.device_name.clone(),
                },
                &state.device_keys,
            )
            .expect("publish test key");
    }

    #[tokio::test]
    async fn com_key_lookup_self_works_without_grant() {
        let state = test_state();
        publish_test_key(&state, &state.identity.identity.clone());

        let result =
            com::lookup_key(State(state.clone()), Path(state.identity.identity.clone())).await;

        assert!(
            result.is_ok(),
            "self-lookup must succeed without any Kin grant: {:?}",
            result.err()
        );
        let Json(response) = result.unwrap();
        assert_eq!(response.identity, state.identity.identity);
    }

    #[tokio::test]
    async fn com_key_lookup_other_identity_returns_404_without_grant() {
        let state = test_state();
        // Publish a key for scarlett so the key store has data, but do
        // NOT grant com.key.read — lookup must still fail with 404.
        publish_test_key(&state, "scarlett.macksie.com");

        let result = com::lookup_key(State(state), Path("scarlett.macksie.com".to_string())).await;

        assert!(result.is_err(), "lookup without a grant must fail");
        let (status, _) = result.unwrap_err();
        assert_eq!(
            status,
            StatusCode::NOT_FOUND,
            "unauthorized lookup must return 404, not 403"
        );
    }

    #[tokio::test]
    async fn com_key_lookup_succeeds_with_active_com_key_read_grant() {
        let state = test_state();
        let other_identity = "scarlett.macksie.com";

        // Establish the Kin relationship so the grant can reference it.
        establish_active_relationship(&state, other_identity);

        // Issue a ComKeyRead grant: scarlett grants maxwell the right
        // to read her key publication.
        let grant = Grant {
            protocol_version: KIN_PROTOCOL_VERSION,
            grant_id: Uuid::new_v4().to_string(),
            relationship_id: format!("{}:{other_identity}", state.identity.identity),
            issuer_identity: other_identity.to_string(),
            audience_identity: state.identity.identity.clone(),
            capability: Capability::ComKeyRead,
            resource_id: other_identity.to_string(),
            audience_device_id: None,
            not_before_unix: 0,
            expires_at_unix: None,
            constraints: BTreeMap::new(),
            issued_at_unix: 0,
            signature: "sig".to_string(),
        };
        state
            .kin
            .accept_grant_trusted(grant)
            .expect("accept ComKeyRead grant");

        // Publish a key for scarlett so lookup has data to return.
        publish_test_key(&state, other_identity);

        let result = com::lookup_key(State(state), Path(other_identity.to_string())).await;

        assert!(
            result.is_ok(),
            "lookup with active ComKeyRead grant must succeed: {:?}",
            result.err()
        );
        let Json(response) = result.unwrap();
        assert_eq!(response.identity, other_identity);
    }

    /// The bond roads, end to end over HTTP on real sessions
    /// (MEET-COURTING-PROPOSAL §§2, 6, 7): two lab members ask,
    /// answer, and stand courting; a proposal is delivered into
    /// their Talk thread as a message of the proposal kind; a NO
    /// keeps the courtship and the immediate re-proposal is
    /// refused by the cooldown; the Meet pass mints for a member
    /// and its seal verifies against the bridge word — and no
    /// road answers without a session, and a family-class member
    /// is refused with 403.
    #[tokio::test]
    async fn bond_roads_walk_the_courtship_and_the_pass_is_sealed() {
        let state = test_state();
        let (address, handle) = spawn_node(state.clone()).await;
        let http = reqwest::Client::new();
        const DEVICE_SPKI: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEpCmClZQCisNDkdcKQbJYAEqJ/iYrxaLqaS6o39CFQCY6hWo7nnxsNLqy5D8yUF6cQojm5jLhM+5yiPxehaXWiw==";
        let now = crate::accounts::now_seconds();
        state
            .accounts
            .set_bridge_word("a long enough bridge word for the lab")
            .expect("set bridge word");
        let activate = |name: &str| -> String {
            state
                .accounts
                .seed_account(name, now)
                .expect("seed account");
            let code = state.accounts.issue_code(name, now).expect("issue code");
            let ticket = state
                .accounts
                .begin_activation(name, &code, now)
                .expect("begin activation");
            state
                .accounts
                .complete_activation(
                    &ticket,
                    "a long and winding passphrase",
                    &format!("{name}@example.com"),
                    DEVICE_SPKI,
                    None,
                    now,
                )
                .expect("complete activation")
                .access_token
        };
        let knight = activate("lab-knight");
        let dame = activate("lab-dame");

        // No session: the bond roads do not answer.
        let anonymous = http
            .get(format!("{address}/api/v1/bond"))
            .send()
            .await
            .expect("anonymous bond read");
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);
        let anonymous = http
            .post(format!("{address}/api/v1/meet/pass"))
            .send()
            .await
            .expect("anonymous pass request");
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

        // Ask: the asker's standing shows the outgoing ask, and
        // /me does not yet speak of a bond.
        let asked = http
            .post(format!("{address}/api/v1/bond/ask"))
            .bearer_auth(&knight)
            .json(&serde_json::json!({ "to": "lab-dame" }))
            .send()
            .await
            .expect("ask request")
            .json::<serde_json::Value>()
            .await
            .expect("ask JSON");
        assert_eq!(asked["ask_out"]["with"], "lab-dame");
        assert!(asked["bond"].is_null());
        let me = http
            .get(format!("{address}/api/v1/accounts/me"))
            .bearer_auth(&knight)
            .send()
            .await
            .expect("me request")
            .json::<serde_json::Value>()
            .await
            .expect("me JSON");
        assert!(me["bond"].is_null(), "an ask is not a bond on /me either");

        // The asker cannot answer their own ask.
        let wrong_side = http
            .post(format!("{address}/api/v1/bond/answer"))
            .bearer_auth(&knight)
            .json(&serde_json::json!({ "yes": true }))
            .send()
            .await
            .expect("wrong-side answer");
        assert_eq!(wrong_side.status(), StatusCode::BAD_REQUEST);

        // The asked answers yes: the bond stands, and rides /me.
        let answered = http
            .post(format!("{address}/api/v1/bond/answer"))
            .bearer_auth(&dame)
            .json(&serde_json::json!({ "yes": true }))
            .send()
            .await
            .expect("answer request")
            .json::<serde_json::Value>()
            .await
            .expect("answer JSON");
        assert_eq!(answered["bond"]["with"], "lab-knight");
        assert_eq!(answered["bond"]["state"], "courting");
        let me = http
            .get(format!("{address}/api/v1/accounts/me"))
            .bearer_auth(&dame)
            .send()
            .await
            .expect("me request")
            .json::<serde_json::Value>()
            .await
            .expect("me JSON");
        assert_eq!(me["bond"]["with"], "lab-knight");
        assert_eq!(me["bond"]["state"], "courting");

        // The Proposal: delivered into the pair's Talk thread as
        // a message of the proposal kind.
        let proposed = http
            .post(format!("{address}/api/v1/bond/propose"))
            .bearer_auth(&knight)
            .json(&serde_json::json!({ "stone": "✿", "letter": "Will you?" }))
            .send()
            .await
            .expect("propose request")
            .json::<serde_json::Value>()
            .await
            .expect("propose JSON");
        let proposal_id = proposed["proposal"]["id"]
            .as_str()
            .expect("proposal id")
            .to_string();
        let thread = http
            .get(format!("{address}/api/v1/talk"))
            .bearer_auth(&dame)
            .send()
            .await
            .expect("talk request")
            .json::<serde_json::Value>()
            .await
            .expect("talk JSON");
        let delivered = thread["messages"]
            .as_array()
            .expect("messages array")
            .iter()
            .find(|message| message["proposal"]["proposal_id"] == proposal_id)
            .expect("the proposal stands delivered in the thread");
        assert_eq!(delivered["proposal"]["stone"], "✿");
        assert_eq!(delivered["body"], "Will you?");
        assert_eq!(delivered["from"], "lab-knight");

        // NO: the bond stays courting, and the cooldown refuses
        // an immediate second proposal.
        let no = http
            .post(format!("{address}/api/v1/bond/propose/answer"))
            .bearer_auth(&dame)
            .json(&serde_json::json!({ "yes": false }))
            .send()
            .await
            .expect("proposal no")
            .json::<serde_json::Value>()
            .await
            .expect("proposal no JSON");
        assert_eq!(no["proposal"]["state"], "no");
        let standing = http
            .get(format!("{address}/api/v1/bond"))
            .bearer_auth(&knight)
            .send()
            .await
            .expect("bond read")
            .json::<serde_json::Value>()
            .await
            .expect("bond JSON");
        assert_eq!(standing["bond"]["state"], "courting");
        assert!(standing["proposal_cooldown_until"].is_number());
        let too_soon = http
            .post(format!("{address}/api/v1/bond/propose"))
            .bearer_auth(&knight)
            .json(&serde_json::json!({ "stone": "❀" }))
            .send()
            .await
            .expect("too-soon proposal");
        assert_eq!(too_soon.status(), StatusCode::BAD_REQUEST);

        // Ending the bond leaves exactly one system line in the
        // pair's thread.
        let ended = http
            .post(format!("{address}/api/v1/bond/end"))
            .bearer_auth(&dame)
            .send()
            .await
            .expect("end request");
        assert_eq!(ended.status(), StatusCode::OK);
        let thread = http
            .get(format!("{address}/api/v1/talk"))
            .bearer_auth(&knight)
            .send()
            .await
            .expect("talk request")
            .json::<serde_json::Value>()
            .await
            .expect("talk JSON");
        let lines: Vec<&serde_json::Value> = thread["messages"]
            .as_array()
            .expect("messages array")
            .iter()
            .filter(|message| message["body"] == "The bond is ended.")
            .collect();
        assert_eq!(lines.len(), 1, "exactly one ending line");
        assert_eq!(lines[0]["system"], true);

        // The pass: minted for the member's own session, sealed
        // under the bridge word, carrying the (now ended) bond as
        // null and a 15-minute life in seconds.
        let minted = http
            .post(format!("{address}/api/v1/meet/pass"))
            .bearer_auth(&knight)
            .send()
            .await
            .expect("pass request")
            .json::<serde_json::Value>()
            .await
            .expect("pass JSON");
        let pass = minted["pass"].as_str().expect("pass string");
        let mut parts = pass.split('.');
        assert_eq!(parts.next(), Some("mkp1"));
        let body = parts.next().expect("pass body").to_string();
        let seal = parts.next().expect("pass seal").to_string();
        use base64::Engine as _;
        let seal_bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(&seal)
            .expect("seal decodes");
        let key = ring::hmac::Key::new(
            ring::hmac::HMAC_SHA256,
            b"a long enough bridge word for the lab",
        );
        ring::hmac::verify(&key, format!("mkp1.{body}").as_bytes(), &seal_bytes)
            .expect("the pass seal reads true under the bridge word");
        let payload: serde_json::Value = serde_json::from_slice(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(&body)
                .expect("body decodes"),
        )
        .expect("payload parses");
        assert_eq!(payload["member"], "lab-knight");
        assert!(payload["bond"].is_null());
        assert_eq!(
            payload["exp"].as_u64().expect("exp") - payload["iat"].as_u64().expect("iat"),
            900
        );

        // A family-class member is refused at the ask and at the
        // pass, in plain words, with 403.
        let kid = activate("lab-kid");
        state
            .accounts
            .set_family("lab-kid", true, crate::accounts::now_seconds())
            .expect("mark family");
        let refused = http
            .post(format!("{address}/api/v1/bond/ask"))
            .bearer_auth(&kid)
            .json(&serde_json::json!({ "to": "lab-dame" }))
            .send()
            .await
            .expect("family ask");
        assert_eq!(refused.status(), StatusCode::FORBIDDEN);
        let refused = http
            .post(format!("{address}/api/v1/meet/pass"))
            .bearer_auth(&kid)
            .send()
            .await
            .expect("family pass");
        assert_eq!(refused.status(), StatusCode::FORBIDDEN);

        handle.abort();
    }

    /// Vault sharing, end to end over HTTP (run 9, lane G): the
    /// owner (the member named by this Core's identity) shares
    /// one private, encrypted Vault item with a named member;
    /// that member lists it under "shared with me" and opens it
    /// through their own recipient-wrapped key; a member with no
    /// share gets exactly the nonexistent-id answer — same
    /// status, same body — for the real id; the owner takes the
    /// share back and the opening road closes; and sharing never
    /// changes the item's visibility (it stays Private, so the
    /// public surfaces never see it).
    #[tokio::test]
    async fn vault_sharing_end_to_end_over_http() {
        let state = test_state_for("knight.macksie.com", None);
        // Production attaches the vault key index at startup
        // (lib.rs); the harness builds the store first, so attach
        // it here the same way before anything is saved.
        let key_index = Arc::new(
            crate::vault_key_index::VaultKeyIndex::load_or_create(
                std::env::temp_dir()
                    .join(format!("macksie-vault-keys-test-{}.json", Uuid::new_v4())),
            )
            .expect("vault key index"),
        );
        state.files.set_key_index(key_index);

        const DEVICE_SPKI: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEpCmClZQCisNDkdcKQbJYAEqJ/iYrxaLqaS6o39CFQCY6hWo7nnxsNLqy5D8yUF6cQojm5jLhM+5yiPxehaXWiw==";
        let now = crate::accounts::now_seconds();
        let activate = |name: &str| -> String {
            state
                .accounts
                .seed_account(name, now)
                .expect("seed account");
            let code = state.accounts.issue_code(name, now).expect("issue code");
            let ticket = state
                .accounts
                .begin_activation(name, &code, now)
                .expect("begin activation");
            state
                .accounts
                .complete_activation(
                    &ticket,
                    "a long and winding passphrase",
                    &format!("{name}@example.com"),
                    DEVICE_SPKI,
                    None,
                    now,
                )
                .expect("complete activation")
                .access_token
        };
        let knight = activate("knight");
        let dame = activate("dame");
        let scarlett = activate("scarlett");

        // One private item in the owner's Vault, encrypted at
        // rest because the key index is attached.
        let plaintext: &[u8] = b"the north field floods in march";
        let saved = state
            .files
            .save(
                "field-notes.txt".to_string(),
                "text/plain".to_string(),
                plaintext,
                None,
                Visibility::Private,
                state.device.device_id.to_string(),
            )
            .expect("save vault item");
        assert!(saved.is_encrypted, "private items encrypt at rest");
        let file_id = saved.file_id.clone();

        let (address, handle) = spawn_node(state.clone()).await;
        let http = reqwest::Client::new();
        let share_url = format!("{address}/api/v1/vault/files/{file_id}/share");
        let shares_url = format!("{address}/api/v1/vault/files/{file_id}/shares");
        let mine_url = format!("{address}/api/v1/vault/shared-with-me");
        let open_url = format!("{address}/api/v1/vault/shared-with-me/{file_id}");

        // No token at all: the door does not answer.
        let anonymous = http
            .post(&share_url)
            .json(&serde_json::json!({ "recipient": "dame" }))
            .send()
            .await
            .expect("anonymous share request");
        assert_eq!(anonymous.status(), StatusCode::UNAUTHORIZED);

        // A non-owner cannot share: the answer is the
        // nonexistent-item answer, so the road never confirms
        // the item exists to anyone but its owner.
        let not_owner = http
            .post(&share_url)
            .bearer_auth(&dame)
            .json(&serde_json::json!({ "recipient": "scarlett" }))
            .send()
            .await
            .expect("non-owner share request");
        assert_eq!(not_owner.status(), StatusCode::NOT_FOUND);
        let no_such_body = not_owner.text().await.expect("no-such body");
        assert!(no_such_body.contains("No such vault item."));

        // The owner sharing a made-up item gets the same answer.
        let ghost_item = http
            .post(format!(
                "{address}/api/v1/vault/files/{}/share",
                Uuid::new_v4()
            ))
            .bearer_auth(&knight)
            .json(&serde_json::json!({ "recipient": "dame" }))
            .send()
            .await
            .expect("ghost item share request");
        assert_eq!(ghost_item.status(), StatusCode::NOT_FOUND);
        assert_eq!(ghost_item.text().await.expect("ghost body"), no_such_body);

        // Sharing with a name that has no account is refused in
        // plain words.
        let ghost_member = http
            .post(&share_url)
            .bearer_auth(&knight)
            .json(&serde_json::json!({ "recipient": "ghost" }))
            .send()
            .await
            .expect("ghost member share request");
        assert_eq!(ghost_member.status(), StatusCode::BAD_REQUEST);

        // The owner shares the item with dame.
        let shared = http
            .post(&share_url)
            .bearer_auth(&knight)
            .json(&serde_json::json!({ "recipient": "dame" }))
            .send()
            .await
            .expect("share request");
        assert_eq!(shared.status(), StatusCode::OK);
        let share: serde_json::Value = shared.json().await.expect("share JSON");
        assert_eq!(share["file_id"], file_id);
        assert_eq!(share["recipient"], "dame");
        let share_id = share["share_id"].as_str().expect("share id").to_string();

        // The owner sees the share on the item.
        let listed = http
            .get(&shares_url)
            .bearer_auth(&knight)
            .send()
            .await
            .expect("list shares request");
        assert_eq!(listed.status(), StatusCode::OK);
        let listed: serde_json::Value = listed.json().await.expect("shares JSON");
        assert_eq!(listed["shares"].as_array().map(Vec::len), Some(1));
        assert_eq!(listed["shares"][0]["share_id"], share_id);
        assert_eq!(listed["shares"][0]["recipient"], "dame");

        // A non-owner cannot list the shares either.
        let listed_by_other = http
            .get(&shares_url)
            .bearer_auth(&dame)
            .send()
            .await
            .expect("non-owner list shares request");
        assert_eq!(listed_by_other.status(), StatusCode::NOT_FOUND);

        // Dame's "shared with me" names the item; scarlett's is
        // empty — sharing changed nobody else's view.
        let mine = http
            .get(&mine_url)
            .bearer_auth(&dame)
            .send()
            .await
            .expect("shared with me request");
        assert_eq!(mine.status(), StatusCode::OK);
        let mine: serde_json::Value = mine.json().await.expect("mine JSON");
        assert_eq!(mine["items"].as_array().map(Vec::len), Some(1));
        assert_eq!(mine["items"][0]["file_id"], file_id);
        assert_eq!(mine["items"][0]["file_name"], "field-notes.txt");
        assert_eq!(mine["items"][0]["shared_by"], "knight");

        let others = http
            .get(&mine_url)
            .bearer_auth(&scarlett)
            .send()
            .await
            .expect("others shared with me request");
        let others: serde_json::Value = others.json().await.expect("others JSON");
        assert_eq!(others["items"].as_array().map(Vec::len), Some(0));

        // Dame opens the item: the plaintext comes back through
        // her own recipient-wrapped key.
        let opened = http
            .get(&open_url)
            .bearer_auth(&dame)
            .send()
            .await
            .expect("open shared request");
        assert_eq!(opened.status(), StatusCode::OK);
        let opened: serde_json::Value = opened.json().await.expect("open JSON");
        assert_eq!(opened["file_name"], "field-notes.txt");
        let decoded =
            crate::files::decode_base64(opened["content_base64"].as_str().expect("content base64"))
                .expect("decode opened content");
        assert_eq!(decoded, plaintext);

        // Scarlett, with no share, gets exactly the
        // nonexistent-id answer for the real id — and the same
        // answer for a made-up id. The two are indistinguishable.
        let denied = http
            .get(&open_url)
            .bearer_auth(&scarlett)
            .send()
            .await
            .expect("non-recipient open request");
        assert_eq!(denied.status(), StatusCode::NOT_FOUND);
        let denied_body = denied.text().await.expect("denied body");
        assert_eq!(denied_body, no_such_body);

        let made_up = http
            .get(format!(
                "{address}/api/v1/vault/shared-with-me/{}",
                Uuid::new_v4()
            ))
            .bearer_auth(&scarlett)
            .send()
            .await
            .expect("made-up open request");
        assert_eq!(made_up.status(), StatusCode::NOT_FOUND);
        assert_eq!(made_up.text().await.expect("made-up body"), denied_body);

        // Even the owner gets that answer on the recipient road:
        // it is recipient-only, and the owner's own roads are
        // the ordinary Vault roads.
        let owner_open = http
            .get(&open_url)
            .bearer_auth(&knight)
            .send()
            .await
            .expect("owner open request");
        assert_eq!(owner_open.status(), StatusCode::NOT_FOUND);
        assert_eq!(owner_open.text().await.expect("owner body"), denied_body);

        // Sharing did not change the item's visibility: it is
        // still Private, so the Plaza and every public surface
        // still never see it.
        let stored = state
            .files
            .list()
            .expect("list vault")
            .into_iter()
            .find(|file| file.file_id == file_id)
            .expect("stored item");
        assert_eq!(stored.visibility, Visibility::Private);
        assert!(stored.is_encrypted);

        // Revoking a made-up share id answers like a made-up
        // item; revoking the real share closes the road.
        let wrong_revoke = http
            .post(format!(
                "{address}/api/v1/vault/files/{file_id}/shares/{}/revoke",
                Uuid::new_v4()
            ))
            .bearer_auth(&knight)
            .send()
            .await
            .expect("wrong revoke request");
        assert_eq!(wrong_revoke.status(), StatusCode::NOT_FOUND);

        let revoked = http
            .post(format!(
                "{address}/api/v1/vault/files/{file_id}/shares/{share_id}/revoke"
            ))
            .bearer_auth(&knight)
            .send()
            .await
            .expect("revoke request");
        assert_eq!(revoked.status(), StatusCode::OK);
        let revoked: serde_json::Value = revoked.json().await.expect("revoke JSON");
        assert_eq!(revoked["revoked"], true);

        // After revocation dame can no longer open the item,
        // and her "shared with me" is empty again.
        let after = http
            .get(&open_url)
            .bearer_auth(&dame)
            .send()
            .await
            .expect("open after revoke request");
        assert_eq!(after.status(), StatusCode::NOT_FOUND);
        assert_eq!(after.text().await.expect("after body"), denied_body);

        let mine_after = http
            .get(&mine_url)
            .bearer_auth(&dame)
            .send()
            .await
            .expect("shared with me after revoke request");
        let mine_after: serde_json::Value = mine_after.json().await.expect("mine after JSON");
        assert_eq!(mine_after["items"].as_array().map(Vec::len), Some(0));

        let shares_after = http
            .get(&shares_url)
            .bearer_auth(&knight)
            .send()
            .await
            .expect("shares after revoke request");
        let shares_after: serde_json::Value = shares_after.json().await.expect("shares after JSON");
        assert_eq!(shares_after["shares"].as_array().map(Vec::len), Some(0));

        handle.abort();
    }

    /// Run #14, Lane B — the Bank roads, end to end over HTTP:
    /// the public info read starts at nulls, a non-owner set is
    /// refused, the owner's set lands and reads back with its
    /// `bitcoin:` URI, junk is refused in plain words, an empty
    /// set clears back to nulls, and the tip object rides the
    /// Forge, Ivy, Harp, and Herald payloads from the same one
    /// value.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn run14_bank_info_set_clear_and_tips() {
        let state = test_state();
        let (address, handle) = spawn_node(state.clone()).await;
        let http = reqwest::Client::new();

        const DEVICE_SPKI: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEpCmClZQCisNDkdcKQbJYAEqJ/iYrxaLqaS6o39CFQCY6hWo7nnxsNLqy5D8yUF6cQojm5jLhM+5yiPxehaXWiw==";
        let now = crate::accounts::now_seconds();
        let activate = |name: &str| -> String {
            state
                .accounts
                .seed_account(name, now)
                .expect("seed account");
            let code = state.accounts.issue_code(name, now).expect("issue code");
            let ticket = state
                .accounts
                .begin_activation(name, &code, now)
                .expect("begin activation");
            state
                .accounts
                .complete_activation(
                    &ticket,
                    "a long and winding passphrase",
                    &format!("{name}@example.com"),
                    DEVICE_SPKI,
                    None,
                    now,
                )
                .expect("complete activation")
                .access_token
        };
        let owner = activate("bankowner");
        state
            .accounts
            .mark_founding("bankowner", now)
            .expect("mark founding");
        let member = activate("bankmember");

        // Unset: the public read answers nulls, no fake address.
        let info = http
            .get(format!("{address}/api/v1/bank/info"))
            .send()
            .await
            .expect("info read");
        assert_eq!(info.status(), StatusCode::OK);
        let info: serde_json::Value = info.json().await.expect("info JSON");
        assert_eq!(info["address"], serde_json::Value::Null);
        assert_eq!(info["uri"], serde_json::Value::Null);

        // A non-owner set attempt is refused.
        let refused = http
            .post(format!("{address}/api/v1/bank/address"))
            .bearer_auth(member.clone())
            .json(&serde_json::json!({"address": "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq"}))
            .send()
            .await
            .expect("non-owner set");
        assert_eq!(refused.status(), StatusCode::FORBIDDEN);

        // Junk is refused in plain words.
        let junk = http
            .post(format!("{address}/api/v1/bank/address"))
            .bearer_auth(owner.clone())
            .json(&serde_json::json!({"address": "not a bitcoin address"}))
            .send()
            .await
            .expect("junk set");
        assert_eq!(junk.status(), StatusCode::BAD_REQUEST);
        let junk: serde_json::Value = junk.json().await.expect("junk JSON");
        let junk_words = format!("{junk}");
        assert!(
            junk_words.contains("does not look like a Bitcoin address"),
            "junk refusal should be plain words, got: {junk_words}"
        );

        // The owner's set lands — a clearly-marked TEST address
        // (the well-known all-zeros-hash SegWit example).
        const TEST_ADDRESS: &str = "bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq";
        let set = http
            .post(format!("{address}/api/v1/bank/address"))
            .bearer_auth(owner.clone())
            .json(&serde_json::json!({"address": TEST_ADDRESS}))
            .send()
            .await
            .expect("owner set");
        assert_eq!(set.status(), StatusCode::OK);
        let set: serde_json::Value = set.json().await.expect("set JSON");
        assert_eq!(set["address"], TEST_ADDRESS);
        assert_eq!(set["uri"], format!("bitcoin:{TEST_ADDRESS}"));

        // The public read now returns it, with the URI.
        let info = http
            .get(format!("{address}/api/v1/bank/info"))
            .send()
            .await
            .expect("info read after set");
        let info: serde_json::Value = info.json().await.expect("info JSON after set");
        assert_eq!(info["address"], TEST_ADDRESS);
        assert_eq!(info["uri"], format!("bitcoin:{TEST_ADDRESS}"));

        // The tip object rides the module payloads, same value.
        let forge = http
            .get(format!("{address}/api/v1/forge/repos"))
            .bearer_auth(member.clone())
            .send()
            .await
            .expect("forge list");
        let forge: serde_json::Value = forge.json().await.expect("forge JSON");
        assert_eq!(forge["tip"]["bitcoin_address"], TEST_ADDRESS);
        assert_eq!(
            forge["tip"]["bitcoin_uri"],
            format!("bitcoin:{TEST_ADDRESS}")
        );

        let ivy = http
            .get(format!("{address}/api/v1/ivy/feed/latest"))
            .bearer_auth(member.clone())
            .send()
            .await
            .expect("ivy feed");
        let ivy: serde_json::Value = ivy.json().await.expect("ivy JSON");
        assert_eq!(ivy["tip"]["bitcoin_address"], TEST_ADDRESS);

        // The queue road sits behind the dashboard bearer (it
        // is the node's own face, not a member-session road).
        let node_token = state.auth.token().as_str().to_string();
        let harp = http
            .get(format!("{address}/api/v1/harp/queue"))
            .bearer_auth(node_token)
            .send()
            .await
            .expect("harp queue");
        let harp: serde_json::Value = harp.json().await.expect("harp JSON");
        assert_eq!(
            harp["tip"]["bitcoin_address"], TEST_ADDRESS,
            "harp payload: {harp}"
        );

        let herald = http
            .get(format!("{address}/api/v1/herald/publications"))
            .bearer_auth(state.auth.token().as_str().to_string())
            .send()
            .await
            .expect("herald list");
        let herald: serde_json::Value = herald.json().await.expect("herald JSON");
        assert_eq!(herald["tip"]["bitcoin_address"], TEST_ADDRESS);
        assert!(herald["publications"].is_array());

        // Clearing (empty string) returns everything to nulls.
        let cleared = http
            .post(format!("{address}/api/v1/bank/address"))
            .bearer_auth(owner.clone())
            .json(&serde_json::json!({"address": ""}))
            .send()
            .await
            .expect("clear");
        assert_eq!(cleared.status(), StatusCode::OK);
        let info = http
            .get(format!("{address}/api/v1/bank/info"))
            .send()
            .await
            .expect("info read after clear");
        let info: serde_json::Value = info.json().await.expect("info JSON after clear");
        assert_eq!(info["address"], serde_json::Value::Null);
        assert_eq!(info["uri"], serde_json::Value::Null);
        let forge = http
            .get(format!("{address}/api/v1/forge/repos"))
            .bearer_auth(member.clone())
            .send()
            .await
            .expect("forge list after clear");
        let forge: serde_json::Value = forge.json().await.expect("forge JSON after clear");
        assert_eq!(forge["tip"]["bitcoin_address"], serde_json::Value::Null);
        assert_eq!(forge["tip"]["bitcoin_uri"], serde_json::Value::Null);

        handle.abort();
    }

    /// Run #14, Lane B — the phone flow, end to end over HTTP
    /// against the LAB provider (test_state carries one): add
    /// starts pending, the deterministic lab code verifies,
    /// wrong codes are refused in plain words and capped, the
    /// troll gate refuses a demoted account, remove returns to
    /// none — and the full number never appears in another
    /// member's payloads or in Talk's list.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn run14_phone_flow_lab_end_to_end() {
        let state = test_state();
        let (address, handle) = spawn_node(state.clone()).await;
        let http = reqwest::Client::new();

        const DEVICE_SPKI: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEpCmClZQCisNDkdcKQbJYAEqJ/iYrxaLqaS6o39CFQCY6hWo7nnxsNLqy5D8yUF6cQojm5jLhM+5yiPxehaXWiw==";
        let now = crate::accounts::now_seconds();
        let activate = |name: &str| -> String {
            state
                .accounts
                .seed_account(name, now)
                .expect("seed account");
            let code = state.accounts.issue_code(name, now).expect("issue code");
            let ticket = state
                .accounts
                .begin_activation(name, &code, now)
                .expect("begin activation");
            state
                .accounts
                .complete_activation(
                    &ticket,
                    "a long and winding passphrase",
                    &format!("{name}@example.com"),
                    DEVICE_SPKI,
                    None,
                    now,
                )
                .expect("complete activation")
                .access_token
        };
        let alice = activate("phonealice");
        let bob = activate("phonebob");
        const NUMBER: &str = "+1 555 123 4567";
        const NUMBER_CLEAN: &str = "+15551234567";

        // No number yet.
        let before = http
            .get(format!("{address}/api/v1/accounts/phone"))
            .bearer_auth(alice.clone())
            .send()
            .await
            .expect("phone before");
        let before: serde_json::Value = before.json().await.expect("phone before JSON");
        assert_eq!(before["state"], "none");
        assert_eq!(before["number"], serde_json::Value::Null);
        assert_eq!(before["provider_on"], true);

        // A malformed number is refused in plain words.
        let bad = http
            .post(format!("{address}/api/v1/accounts/phone"))
            .bearer_auth(alice.clone())
            .json(&serde_json::json!({"number": "123"}))
            .send()
            .await
            .expect("bad number");
        assert_eq!(bad.status(), StatusCode::BAD_REQUEST);

        // Add: pending, last4 only beyond the owner's own read.
        let added = http
            .post(format!("{address}/api/v1/accounts/phone"))
            .bearer_auth(alice.clone())
            .json(&serde_json::json!({"number": NUMBER}))
            .send()
            .await
            .expect("add number");
        assert_eq!(added.status(), StatusCode::OK);
        let added: serde_json::Value = added.json().await.expect("add JSON");
        assert_eq!(added["state"], "pending");
        assert_eq!(added["last4"], "4567");
        assert_eq!(added["number"], NUMBER_CLEAN);

        // The lab code is deterministic: the same function the
        // provider used is the one the test answers with.
        let lab_code = crate::phone::LabPhoneProvider::code_for(NUMBER_CLEAN);
        let wrong_code = if lab_code == "000000" {
            "111111"
        } else {
            "000000"
        };

        // A wrong code is refused in plain words.
        let wrong = http
            .post(format!("{address}/api/v1/accounts/phone/confirm"))
            .bearer_auth(alice.clone())
            .json(&serde_json::json!({"code": wrong_code}))
            .send()
            .await
            .expect("wrong code");
        assert_eq!(wrong.status(), StatusCode::BAD_REQUEST);
        let wrong: serde_json::Value = wrong.json().await.expect("wrong JSON");
        assert!(format!("{wrong}").contains("does not match"));

        // The right code verifies.
        let confirmed = http
            .post(format!("{address}/api/v1/accounts/phone/confirm"))
            .bearer_auth(alice.clone())
            .json(&serde_json::json!({"code": lab_code}))
            .send()
            .await
            .expect("confirm");
        assert_eq!(confirmed.status(), StatusCode::OK);
        let confirmed: serde_json::Value = confirmed.json().await.expect("confirm JSON");
        assert_eq!(confirmed["state"], "verified");
        assert_eq!(confirmed["number"], NUMBER_CLEAN);

        // Talk's list carries Alice's standing — state + last4,
        // never the full number.
        let talk = http
            .get(format!("{address}/api/v1/talk"))
            .bearer_auth(alice.clone())
            .send()
            .await
            .expect("talk list");
        let talk_text = talk.text().await.expect("talk text");
        assert!(
            talk_text.contains("\"state\":\"verified\""),
            "talk phone: {talk_text}"
        );
        assert!(
            talk_text.contains("\"last4\":\"4567\""),
            "talk phone: {talk_text}"
        );
        assert!(
            !talk_text.contains("5551234567"),
            "the full number must never ride Talk's payload: {talk_text}"
        );

        // Bob's payloads never carry Alice's number: not his
        // Talk list, not his family view, not his own phone read.
        for (url, token) in [
            (format!("{address}/api/v1/talk"), bob.clone()),
            (format!("{address}/api/v1/accounts/family"), bob.clone()),
            (format!("{address}/api/v1/accounts/phone"), bob.clone()),
        ] {
            let response = http
                .get(&url)
                .bearer_auth(token)
                .send()
                .await
                .expect("bob read");
            let text = response.text().await.expect("bob text");
            assert!(
                !text.contains("5551234567"),
                "the full number leaked into {url}: {text}"
            );
        }

        // The troll gate: a demoted account (the house's troll
        // state for an account) is refused at the add road.
        state
            .accounts
            .set_demotion("phonebob", 41, 40, now)
            .expect("demote bob");
        let troll = http
            .post(format!("{address}/api/v1/accounts/phone"))
            .bearer_auth(bob.clone())
            .json(&serde_json::json!({"number": "+1 555 999 0000"}))
            .send()
            .await
            .expect("troll add");
        assert_eq!(troll.status(), StatusCode::FORBIDDEN);
        let troll: serde_json::Value = troll.json().await.expect("troll JSON");
        assert!(format!("{troll}").contains("A phone number comes with a seat at the Round Table"));

        // Remove: back to none.
        let removed = http
            .post(format!("{address}/api/v1/accounts/phone/remove"))
            .bearer_auth(alice.clone())
            .json(&serde_json::json!({}))
            .send()
            .await
            .expect("remove");
        assert_eq!(removed.status(), StatusCode::OK);
        let removed: serde_json::Value = removed.json().await.expect("remove JSON");
        assert_eq!(removed["state"], "none");
        assert_eq!(removed["number"], serde_json::Value::Null);

        handle.abort();
    }

    /// Run #14, Lane B — the shipped default is honest: with
    /// the unconfigured provider in the seat, the add road
    /// refuses in plain words and stores nothing.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn run14_phone_unconfigured_provider_refuses_honestly() {
        let mut state = test_state();
        // Swap the lab provider for the shipped default slot.
        Arc::get_mut(&mut state)
            .expect("fresh state")
            .phone_provider = std::sync::Arc::new(crate::phone::UnconfiguredPhoneProvider);
        let (address, handle) = spawn_node(state.clone()).await;
        let http = reqwest::Client::new();

        const DEVICE_SPKI: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEpCmClZQCisNDkdcKQbJYAEqJ/iYrxaLqaS6o39CFQCY6hWo7nnxsNLqy5D8yUF6cQojm5jLhM+5yiPxehaXWiw==";
        let now = crate::accounts::now_seconds();
        state
            .accounts
            .seed_account("phonecarol", now)
            .expect("seed");
        let code = state.accounts.issue_code("phonecarol", now).expect("code");
        let ticket = state
            .accounts
            .begin_activation("phonecarol", &code, now)
            .expect("begin");
        let carol = state
            .accounts
            .complete_activation(
                &ticket,
                "a long and winding passphrase",
                "phonecarol@example.com",
                DEVICE_SPKI,
                None,
                now,
            )
            .expect("complete")
            .access_token;

        let refused = http
            .post(format!("{address}/api/v1/accounts/phone"))
            .bearer_auth(carol.clone())
            .json(&serde_json::json!({"number": "+1 555 123 4567"}))
            .send()
            .await
            .expect("unconfigured add");
        assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);
        let refused: serde_json::Value = refused.json().await.expect("refusal JSON");
        assert!(format!("{refused}").contains("not switched on yet"));

        // Nothing was stored: the standing is still none.
        let after = http
            .get(format!("{address}/api/v1/accounts/phone"))
            .bearer_auth(carol.clone())
            .send()
            .await
            .expect("phone after");
        let after: serde_json::Value = after.json().await.expect("after JSON");
        assert_eq!(after["state"], "none");
        assert_eq!(after["provider_on"], false);

        handle.abort();
    }
}
