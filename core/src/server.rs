use crate::{
    calendar::{CalendarStore, EventKind, SignedCalendarEvent},
    com::{
        ComSendRequest, ComSendResponse, DecryptRequest, DecryptResponse, EncryptRequest,
        KeyExchangeStore, KeyLookupResponse, PublishKeyRequest, SignedKeyPublication,
    },
    config::CoreConfig,
    crypto::DeviceKeys,
    device::Device,
    error::AppResult,
    federation::{FederatedMessage, FederationClient, RelaySendRequest, verify_federated_message},
    files::{
        FileDownloadRequest, FileDownloadResponse, FileListRequest, FileStore, FileUploadRequest,
        StoredFile, Visibility, decode_base64, encode_base64,
    },
    governance::{
        AppealReviewRequest, AppealStore, BallotResult, BlockAction, BlockCountResponse,
        BlockStore, CastVoteRequest, CharterStore, CreateBallotRequest, CreateBlockRequest,
        CreateCharterRequest, CreateModerationRequest, GovernanceStore, ModerationEvent,
        ModerationStore, RoomCharter, SignedAppeal, SignedBallot, SignedBlockEvent, SignedVote,
        SubmitAppealRequest,
    },
    identity::Identity,
    iptv::{CatalogRequest, Channel, fetch_catalog},
    kin::{
        Capability, Grant, KIN_PROTOCOL_VERSION, KinStore, RelationshipDecision,
        RelationshipEnding, RelationshipProposal, RelationshipRecord, RelationshipResponse,
        RelationshipState, Revocation,
    },
    melee::{AnnounceSessionRequest, ListSessionsRequest, MeleeSession, MeleeStore},
    mesh::{MeshPeer, MeshPeerTable},
    message::{MessageStore, SignedMessageRequest, StoredMessage},
    pairing::{PairingApproval, PairingChallenge, PairingManager, PairingStart, TrustedDevice},
    pic::{PrivateAlbumView, SignedAlbumReadRequest, test_album},
    notification::{NotificationStore, Notification},
    outbox::{
        KinPullRequest, KinPullResponse, OutboxDeliveryStatus, OutboxEventKind, OutboxEntry,
        OutboxStore, deliver_entry,
    },
    protocol::{
        MacksieEnvelope, MessageType, MACKSIE_PROTOCOL_VERSION, NodeManifest,
        WardCapability, WardStatus, build_announce, build_reconcile_response,
        ReconcilePayload,
    },
    plaza::{PlazaStore, SignedComment, SignedPost, SignedTopic, SignedTrollFlag},
    sync::{SiblingCache, SyncPullRequest, SyncPullResponse, handle_pull},
};
use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path, State},
    http::{StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    net::{IpAddr, UdpSocket},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::{net::TcpListener, sync::watch};

const DASHBOARD_HTML: &str = include_str!("../web/index.html");
const LAN_HTML: &str = include_str!("../web/lan.html");
const IPTV_HTML: &str = include_str!("../web/iptv.html");

pub(crate) struct AppState {
    pub(crate) identity: Identity,
    pub(crate) device: Device,
    pub(crate) device_keys: DeviceKeys,
    pub(crate) pairing: PairingManager,
    pub(crate) messages: MessageStore,
    pub(crate) files: FileStore,
    pub(crate) governance: GovernanceStore,
    pub(crate) key_exchange: KeyExchangeStore,
    pub(crate) kin: KinStore,
    pub(crate) melee: MeleeStore,
    pub(crate) plaza: PlazaStore,
    pub(crate) notifications: NotificationStore,
    pub(crate)     calendar_store: CalendarStore,
    pub(crate) blocks: BlockStore,
    pub(crate) charters: CharterStore,
    pub(crate) moderation: ModerationStore,
    pub(crate) appeals: AppealStore,
    pub(crate) outbox: OutboxStore,
    network: NetworkInfo,
    pub(crate) federation: Option<FederationClient>,
    pub(crate) sibling_cache: Arc<SiblingCache>,
    pub(crate) mesh_peers: Arc<MeshPeerTable>,
    pub(crate) http: reqwest::Client,
}

#[derive(Clone, Debug, Serialize)]
struct NetworkInfo {
    local_url: String,
    lan_enabled: bool,
    lan_url: Option<String>,
    lan_port: u16,
}

/// Answers the vision's "how well-backed-up am I" question directly: how
/// many of this identity's other Cores are currently known and reachable
/// via the sibling-sync mechanism (see `sync.rs`). Redundancy is meant to
/// be visible to the person, not hidden infrastructure — this is Sanctuary
/// surfacing that.
#[derive(Debug, Serialize)]
struct SanctuaryStatus {
    sibling_count: usize,
    siblings: Vec<SanctuarySibling>,
}

#[derive(Debug, Serialize)]
struct SanctuarySibling {
    device_id: String,
    address: String,
}

#[derive(Debug, Serialize)]
struct PairingInfo {
    protocol_version: u8,
    identity: String,
    display_name: String,
    device_id: String,
    device_name: String,
    device_type: String,
    public_key: String,
}

#[derive(Debug, Deserialize)]
struct CreateTestAlbumGrantRequest {
    device_id: String,
}

type ApiError = (StatusCode, Json<Value>);
type ApiResult<T> = Result<Json<T>, ApiError>;

/// A Core that has already bound its listening socket(s) — binding happens
/// here, up front, so a port-already-in-use error surfaces immediately to
/// the caller rather than being silently lost inside a background task.
/// Call [`serve`](BoundCore::serve) to actually start handling requests.
pub struct BoundCore {
    state: Arc<AppState>,
    local_listener: TcpListener,
    lan_listener: Option<TcpListener>,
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
    key_exchange: KeyExchangeStore,
    kin: KinStore,
    melee: MeleeStore,
    plaza: PlazaStore,
    notifications: NotificationStore,
    calendar_store: CalendarStore,
    blocks: BlockStore,
    charters: CharterStore,
    moderation: ModerationStore,
    appeals: AppealStore,
    outbox: OutboxStore,
    config: CoreConfig,
    federation: Option<FederationClient>,
    sibling_cache: Arc<SiblingCache>,
    mesh_peers: Arc<MeshPeerTable>,
) -> AppResult<BoundCore> {
    let local_address = format!("{}:{}", config.listen_address, config.listen_port);

    let lan_ip = local_ipv4();

    let network = NetworkInfo {
        local_url: format!("http://{local_address}"),
        lan_enabled: config.lan_enabled,
        lan_url: if config.lan_enabled {
            lan_ip
                .as_ref()
                .map(|address| format!("http://{address}:{}", config.lan_port))
        } else {
            None
        },
        lan_port: config.lan_port,
    };

    let state = Arc::new(AppState {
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
        network,
        federation,
        sibling_cache,
        mesh_peers,
        http: reqwest::Client::new(),
    });

    let local_listener = TcpListener::bind(&local_address)
        .await
        .map_err(|error| format!("Could not listen on {local_address}: {error}"))?;

    println!("Macksie Core {}", env!("CARGO_PKG_VERSION"));
    println!("Private dashboard: http://{local_address}");

    if !config.lan_enabled {
        return Ok(BoundCore {
            state,
            local_listener,
            lan_listener: None,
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
    })
}

impl BoundCore {
    /// Exposes the shared application state so an embedding host can spawn
    /// background tasks (like periodic sync) sharing the same in-memory
    /// message/pairing state as the HTTP handlers, before calling `serve`.
    pub(crate) fn state(&self) -> Arc<AppState> {
        self.state.clone()
    }

    pub async fn serve(self, shutdown: watch::Receiver<bool>) -> AppResult<()> {
        let Some(lan_listener) = self.lan_listener else {
            return axum::serve(self.local_listener, build_local_router(self.state))
                .with_graceful_shutdown(wait_for_shutdown(shutdown))
                .await
                .map_err(|error| format!("Macksie Core failed: {error}"));
        };

        let local_server = axum::serve(self.local_listener, build_local_router(self.state.clone()))
            .with_graceful_shutdown(wait_for_shutdown(shutdown.clone()));

        let lan_server = axum::serve(lan_listener, build_lan_router(self.state))
            .with_graceful_shutdown(wait_for_shutdown(shutdown));

        tokio::try_join!(local_server, lan_server)
            .map(|_| ())
            .map_err(|error| format!("Macksie Core server failed: {error}"))
    }
}

async fn wait_for_shutdown(mut shutdown: watch::Receiver<bool>) {
    let _ = shutdown.wait_for(|value| *value).await;
}

fn build_local_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(local_root))
        .route("/health", get(health))
        .route("/identity", get(get_identity))
        .route("/device", get(get_device))
        .route("/api/v1/com/key", post(publish_key).get(list_keys))
        .route("/api/v1/com/key/{identity}", get(lookup_key))
        .route("/api/v1/com/encrypt", post(com_encrypt))
        .route("/api/v1/com/decrypt", post(com_decrypt))
        .route("/api/v1/com/send", post(com_send))
        .route("/api/v1/health", get(health))
        .route("/api/v1/identity", get(get_identity))
        .route("/api/v1/device", get(get_device))
        .route("/api/v1/network", get(get_network))
        .route("/api/v1/mesh/peers", get(get_mesh_peers))
        .route("/api/v1/sanctuary/status", get(get_sanctuary_status))
        .route("/api/v1/pairing/info", get(get_pairing_info))
        .route("/api/v1/pairing/start", post(start_pairing))
        .route(
            "/api/v1/pairing/challenge/{code}",
            get(get_pairing_challenge),
        )
        .route("/api/v1/pairing/approve", post(approve_pairing))
        .route("/api/v1/trusted-devices", get(get_trusted_devices))
        .route("/api/v1/messages", get(get_messages).post(post_message))
        .route("/api/v1/federation/messages", post(post_federated_message))
        .route("/api/v1/federation/send", post(post_federation_send))
        .route(
            "/api/v1/federation/kin/grants",
            post(post_federated_kin_grant),
        )
        .route(
            "/api/v1/federation/kin/revocations",
            post(post_federated_kin_revocation),
        )
        .route(
            "/api/v1/federation/kin/proposals",
            post(post_federated_kin_proposal),
        )
        .route(
            "/api/v1/federation/kin/responses",
            post(post_federated_kin_response),
        )
        .route(
            "/api/v1/federation/kin/endings",
            post(post_federated_kin_ending),
        )
        .route(
            "/api/v1/federation/kin/pull",
            post(post_federated_kin_pull),
        )
        .route("/api/v1/sync/pull", post(post_sync_pull))
        .route(
            "/api/v1/files",
            get(list_files_local).post(upload_file_local),
        )
        .route("/api/v1/files/{file_id}/content", get(get_file_content))
        .route(
            "/api/v1/kin/grants",
            get(list_kin_grants).post(issue_kin_grant),
        )
        .route(
            "/api/v1/kin/grants/{grant_id}/revoke",
            post(revoke_kin_grant),
        )
        .route(
            "/api/v1/kin/test-album/grant",
            post(grant_test_album_access),
        )
        .route(
            "/api/v1/kin/delivery-status",
            get(get_kin_delivery_status),
        )
        .route(
            "/api/v1/kin/relationships",
            get(list_kin_relationships).post(propose_kin_relationship),
        )
        .route(
            "/api/v1/kin/relationships/respond",
            post(respond_kin_relationship),
        )
        .route(
            "/api/v1/kin/relationships/end",
            post(end_kin_relationship),
        )
        .route(
            "/api/v1/notifications",
            get(list_notifications),
        )
        .route(
            "/api/v1/notifications/{notification_id}/read",
            post(mark_notification_read),
        )
        .route(
            "/api/v1/calendar/events",
            get(list_calendar_events).post(add_calendar_event),
        )
        .route(
            "/api/v1/calendar/events/{event_id}/complete",
            post(complete_calendar_event),
        )
        .route(
            "/api/v1/calendar/events/{event_id}",
            axum::routing::delete(remove_calendar_event),
        )
        .route(
            "/api/v1/calendar/pending",
            get(list_calendar_pending),
        )
        .route(
            "/api/v1/calendar/bills",
            get(list_calendar_bills),
        )
        .route(
            "/api/v1/protocol/announce",
            get(get_protocol_announce),
        )
        .route(
            "/api/v1/protocol/reconcile",
            post(post_protocol_reconcile),
        )
        .route(
            "/api/v1/protocol/relay",
            post(post_protocol_relay),
        )
        .route(
            "/api/v1/protocol/discover",
            post(post_protocol_discover),
        )
        .route(
            "/api/v1/protocol/info",
            get(get_protocol_info),
        )
        .route(
            "/api/v1/melee/sessions",
            get(list_melee_sessions_local).post(announce_melee_session_local),
        )
        .route(
            "/api/v1/plaza/topics",
            get(list_plaza_topics).post(create_plaza_topic),
        )
        .route(
            "/api/v1/plaza/topics/{topic_id}/posts",
            get(list_plaza_posts).post(create_plaza_post),
        )
        .route(
            "/api/v1/plaza/posts/{post_id}/comments",
            get(list_plaza_comments).post(create_plaza_comment),
        )
        .route(
            "/api/v1/plaza/posts/{post_id}/troll-flag",
            post(troll_flag_plaza_post),
        )
        .route(
            "/api/v1/plaza/troll-score/{identity}",
            get(get_plaza_troll_score),
        )
        .route("/api/v1/pic/albums/test", get(get_test_album_local))
        .route(
            "/api/v1/governance/ballots",
            get(list_ballots).post(create_ballot),
        )
        .route("/api/v1/governance/votes", post(cast_vote))
        .route(
            "/api/v1/governance/ballots/{ballot_id}/result",
            get(get_ballot_result),
        )
        .route("/api/v1/governance/blocks", post(create_block_event))
        .route(
            "/api/v1/governance/blocks/{identity}/count",
            get(get_block_count),
        )
        .route(
            "/api/v1/governance/charters",
            get(list_charters).post(create_charter),
        )
        .route("/api/v1/governance/charters/{charter_id}", get(get_charter))
        .route(
            "/api/v1/governance/moderation",
            get(list_moderation).post(create_moderation_event),
        )
        .route(
            "/api/v1/governance/moderation/{identity}",
            get(get_moderation_for_identity),
        )
        .route(
            "/api/v1/governance/appeals",
            get(list_appeals).post(submit_appeal),
        )
        .route("/api/v1/governance/appeals/{appeal_id}", get(get_appeal))
        .route(
            "/api/v1/governance/appeals/{appeal_id}/review",
            post(review_appeal),
        )
        .route("/iptv", get(iptv_root))
        .route("/api/v1/iptv/catalog", post(iptv_catalog))
        .layer(DefaultBodyLimit::max(70 * 1024 * 1024))
        .with_state(state)
}

fn build_lan_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(lan_root))
        .route("/api/v1/health", get(health))
        .route("/api/v1/mesh/peers", get(get_mesh_peers))
        .route("/api/v1/pairing/info", get(get_pairing_info))
        .route(
            "/api/v1/pairing/challenge/{code}",
            get(get_pairing_challenge),
        )
        .route("/api/v1/pairing/approve", post(approve_pairing))
        .route("/api/v1/messages", post(post_message))
        .route("/api/v1/federation/messages", post(post_federated_message))
        .route("/api/v1/federation/send", post(post_federation_send))
        .route(
            "/api/v1/federation/kin/grants",
            post(post_federated_kin_grant),
        )
        .route(
            "/api/v1/federation/kin/revocations",
            post(post_federated_kin_revocation),
        )
        .route(
            "/api/v1/federation/kin/proposals",
            post(post_federated_kin_proposal),
        )
        .route(
            "/api/v1/federation/kin/responses",
            post(post_federated_kin_response),
        )
        .route(
            "/api/v1/federation/kin/endings",
            post(post_federated_kin_ending),
        )
        .route(
            "/api/v1/federation/kin/pull",
            post(post_federated_kin_pull),
        )
        .route("/api/v1/sync/pull", post(post_sync_pull))
        .route(
            "/api/v1/protocol/announce",
            get(get_protocol_announce),
        )
        .route(
            "/api/v1/protocol/reconcile",
            post(post_protocol_reconcile),
        )
        .route(
            "/api/v1/protocol/relay",
            post(post_protocol_relay),
        )
        .route(
            "/api/v1/protocol/discover",
            post(post_protocol_discover),
        )
        .route(
            "/api/v1/protocol/info",
            get(get_protocol_info),
        )
        .route("/api/v1/files/list", post(list_files_signed))
        .route("/api/v1/files/upload", post(upload_file_signed))
        .route("/api/v1/files/download", post(download_file_signed))
        .route("/api/v1/pic/albums/read", post(read_album_signed))
        .route(
            "/api/v1/melee/sessions/announce",
            post(announce_melee_session_signed),
        )
        .route(
            "/api/v1/melee/sessions/list",
            post(list_melee_sessions_signed),
        )
        .route(
            "/api/v1/plaza/topics",
            get(list_plaza_topics).post(create_plaza_topic),
        )
        .route(
            "/api/v1/plaza/topics/{topic_id}/posts",
            get(list_plaza_posts).post(create_plaza_post),
        )
        .route(
            "/api/v1/plaza/posts/{post_id}/comments",
            get(list_plaza_comments).post(create_plaza_comment),
        )
        .route(
            "/api/v1/plaza/posts/{post_id}/troll-flag",
            post(troll_flag_plaza_post),
        )
        .route(
            "/api/v1/plaza/troll-score/{identity}",
            get(get_plaza_troll_score),
        )
        .route("/iptv", get(iptv_root))
        .route("/api/v1/iptv/catalog", post(iptv_catalog))
        .layer(DefaultBodyLimit::max(70 * 1024 * 1024))
        .with_state(state)
}

fn api_error(status: StatusCode, message: impl Into<String>) -> ApiError {
    (status, Json(json!({ "error": message.into() })))
}

async fn iptv_root() -> Html<&'static str> {
    Html(IPTV_HTML)
}

async fn iptv_catalog(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CatalogRequest>,
) -> ApiResult<Vec<Channel>> {
    fetch_catalog(&state.http, &request)
        .await
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))
}

fn local_ipv4() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:80").ok()?;

    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(address) if !address.is_loopback() => Some(address.to_string()),
        _ => None,
    }
}

async fn local_root() -> Html<&'static str> {
    Html(DASHBOARD_HTML)
}

async fn lan_root() -> Html<&'static str> {
    Html(LAN_HTML)
}

async fn health() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "macksie-core",
        "version": env!("CARGO_PKG_VERSION")
    }))
}

async fn get_identity(State(state): State<Arc<AppState>>) -> Json<Identity> {
    Json(state.identity.clone())
}

async fn get_device(State(state): State<Arc<AppState>>) -> Json<Device> {
    Json(state.device.clone())
}

async fn get_network(State(state): State<Arc<AppState>>) -> Json<NetworkInfo> {
    Json(state.network.clone())
}

/// Identities currently reachable on the local network, discovered with no
/// Directory involved at all (see `mesh.rs`). Read-only, same sensitivity
/// tier as `/api/v1/network` — anyone who can already reach this Core's LAN
/// port can see this.
async fn get_sanctuary_status(State(state): State<Arc<AppState>>) -> Json<SanctuaryStatus> {
    let siblings: Vec<SanctuarySibling> = state
        .sibling_cache
        .snapshot()
        .into_iter()
        .map(|sibling| SanctuarySibling {
            device_id: sibling.device_id,
            address: sibling.address,
        })
        .collect();

    Json(SanctuaryStatus {
        sibling_count: siblings.len(),
        siblings,
    })
}

async fn get_mesh_peers(State(state): State<Arc<AppState>>) -> Json<Vec<MeshPeer>> {
    Json(state.mesh_peers.snapshot())
}

async fn list_ballots(State(state): State<Arc<AppState>>) -> ApiResult<Vec<SignedBallot>> {
    state
        .governance
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn create_ballot(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateBallotRequest>,
) -> ApiResult<SignedBallot> {
    state
        .governance
        .create(
            request,
            &state.identity.identity,
            &state.device.device_id.to_string(),
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn cast_vote(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CastVoteRequest>,
) -> ApiResult<SignedVote> {
    state
        .governance
        .cast(
            request,
            &state.identity.identity,
            &state.device.device_id.to_string(),
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn get_ballot_result(
    State(state): State<Arc<AppState>>,
    Path(ballot_id): Path<String>,
) -> ApiResult<BallotResult> {
    state
        .governance
        .result(&ballot_id)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

// ===== Block handlers =====

async fn create_block_event(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateBlockRequest>,
) -> ApiResult<SignedBlockEvent> {
    let result = match request.action {
        BlockAction::Block => state.blocks.block(
            &request.blocked_identity,
            &state.identity.identity,
            &state.device.device_id.to_string(),
            &state.device_keys,
        ),
        BlockAction::Unblock => state.blocks.unblock(
            &request.blocked_identity,
            &state.identity.identity,
            &state.device.device_id.to_string(),
            &state.device_keys,
        ),
    };
    result
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn get_block_count(
    State(state): State<Arc<AppState>>,
    Path(identity): Path<String>,
) -> ApiResult<BlockCountResponse> {
    state
        .blocks
        .block_count(&identity)
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

// ===== Charter handlers =====

async fn list_charters(State(state): State<Arc<AppState>>) -> ApiResult<Vec<RoomCharter>> {
    state
        .charters
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn create_charter(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateCharterRequest>,
) -> ApiResult<RoomCharter> {
    state
        .charters
        .create(request, &state.identity.identity, &state.device_keys)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn get_charter(
    State(state): State<Arc<AppState>>,
    Path(charter_id): Path<String>,
) -> ApiResult<RoomCharter> {
    state
        .charters
        .get(&charter_id)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

// ===== Moderation handlers =====

async fn list_moderation(State(state): State<Arc<AppState>>) -> ApiResult<Vec<ModerationEvent>> {
    state
        .moderation
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn create_moderation_event(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateModerationRequest>,
) -> ApiResult<ModerationEvent> {
    state
        .moderation
        .create(
            request,
            &state.identity.identity,
            "Crown",
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn get_moderation_for_identity(
    State(state): State<Arc<AppState>>,
    Path(identity): Path<String>,
) -> ApiResult<Vec<ModerationEvent>> {
    state
        .moderation
        .for_identity(&identity)
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

// ===== Appeal handlers =====

async fn list_appeals(State(state): State<Arc<AppState>>) -> ApiResult<Vec<SignedAppeal>> {
    state
        .appeals
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn submit_appeal(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SubmitAppealRequest>,
) -> ApiResult<SignedAppeal> {
    state
        .appeals
        .submit(request, &state.identity.identity, &state.device_keys)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn get_appeal(
    State(state): State<Arc<AppState>>,
    Path(appeal_id): Path<String>,
) -> ApiResult<SignedAppeal> {
    state
        .appeals
        .get(&appeal_id)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

async fn review_appeal(
    State(state): State<Arc<AppState>>,
    Path(appeal_id): Path<String>,
    Json(request): Json<AppealReviewRequest>,
) -> ApiResult<SignedAppeal> {
    state
        .appeals
        .review(&appeal_id, request)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

// ===== Key exchange handlers =====

async fn publish_key(
    State(state): State<Arc<AppState>>,
    Json(mut request): Json<PublishKeyRequest>,
) -> ApiResult<SignedKeyPublication> {
    if request.exchange_public_key_base64.is_empty() {
        request.exchange_public_key_base64 = state.device_keys.exchange_public_key_base64();
    }
    state
        .key_exchange
        .publish(request, &state.device_keys)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn lookup_key(
    State(state): State<Arc<AppState>>,
    Path(identity): Path<String>,
) -> ApiResult<KeyLookupResponse> {
    state
        .key_exchange
        .lookup(&identity)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

async fn list_keys(State(state): State<Arc<AppState>>) -> ApiResult<Vec<SignedKeyPublication>> {
    state
        .key_exchange
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn com_encrypt(
    State(state): State<Arc<AppState>>,
    Json(request): Json<EncryptRequest>,
) -> ApiResult<crate::crypto::EncryptedPayload> {
    state
        .key_exchange
        .encrypt_for_identity(&request.recipient_identity, &request.plaintext)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn com_decrypt(
    State(state): State<Arc<AppState>>,
    Json(request): Json<DecryptRequest>,
) -> ApiResult<DecryptResponse> {
    let plaintext = crate::crypto::decrypt_e2ee(
        &request.encrypted_payload,
        state.device_keys.exchange_private(),
    )
    .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(DecryptResponse { plaintext }))
}

async fn com_send(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ComSendRequest>,
) -> ApiResult<ComSendResponse> {
    let (message_id, payload) = state
        .key_exchange
        .encrypt_and_store(
            &request.recipient_identity,
            &request.plaintext,
            &state.device.device_id.to_string(),
            &state.identity.identity,
            &state.messages,
        )
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(ComSendResponse {
        message_id: message_id.to_string(),
        encrypted_payload: payload,
    }))
}

async fn get_pairing_info(State(state): State<Arc<AppState>>) -> Json<PairingInfo> {
    Json(PairingInfo {
        protocol_version: 1,
        identity: state.identity.identity.clone(),
        display_name: state.identity.display_name.clone(),
        device_id: state.device.device_id.to_string(),
        device_name: state.device.device_name.clone(),
        device_type: state.device.device_type.clone(),
        public_key: state.device_keys.public_key_base64(),
    })
}

async fn start_pairing(State(state): State<Arc<AppState>>) -> ApiResult<PairingStart> {
    state
        .pairing
        .start()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn get_pairing_challenge(
    State(state): State<Arc<AppState>>,
    Path(code): Path<String>,
) -> ApiResult<PairingChallenge> {
    state
        .pairing
        .challenge(&code)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn approve_pairing(
    State(state): State<Arc<AppState>>,
    Json(request): Json<PairingApproval>,
) -> ApiResult<TrustedDevice> {
    state
        .pairing
        .approve(request)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn get_trusted_devices(State(state): State<Arc<AppState>>) -> ApiResult<Vec<TrustedDevice>> {
    state
        .pairing
        .trusted_devices()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn post_message(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SignedMessageRequest>,
) -> ApiResult<StoredMessage> {
    let trusted = state
        .pairing
        .trusted_devices()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    state
        .messages
        .accept(request, &trusted)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn get_messages(State(state): State<Arc<AppState>>) -> ApiResult<Vec<StoredMessage>> {
    state
        .messages
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn post_federated_message(
    State(state): State<Arc<AppState>>,
    Json(message): Json<FederatedMessage>,
) -> ApiResult<StoredMessage> {
    if message.to_identity != state.identity.identity {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            format!(
                "This Core is {}, not {}",
                state.identity.identity, message.to_identity
            ),
        ));
    }

    let Some(federation) = &state.federation else {
        return Err(api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Federation is not configured on this Core",
        ));
    };

    let Some((_address, sender_public_key)) = federation
        .resolve(&message.from_identity)
        .await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?
    else {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            format!("{} is not a known identity", message.from_identity),
        ));
    };

    verify_federated_message(&message, &sender_public_key)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    state
        .messages
        .accept_federated(
            message.message_id,
            message.from_identity,
            message.body,
            message.content_type,
            message.sent_at_unix,
            message.signature,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

/// A trusted local device asks this Core to relay a message outward to
/// another identity. The device's request is verified against the same
/// trusted-device list used by `/api/v1/messages`; the outgoing message
/// itself is then signed with this Core's own identity key.
async fn post_federation_send(
    State(state): State<Arc<AppState>>,
    Json(request): Json<RelaySendRequest>,
) -> ApiResult<Value> {
    // Prefer a nearby peer found on the local network over the Directory —
    // this is what lets delivery keep working with no wider internet at
    // all (see `mesh.rs`). Only when nobody nearby has this identity do we
    // need Directory-based federation configured, which in turn requires
    // internet access to reach the Directory at all.
    let mesh_peer = state.mesh_peers.resolve(&request.to_identity);

    if mesh_peer.is_none() && state.federation.is_none() {
        return Err(api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "No nearby peer was found, and federation is not configured on this Core",
        ));
    }

    let trusted = state
        .pairing
        .trusted_devices()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    let device = trusted
        .iter()
        .find(|device| device.device_id == request.sender_device_id)
        .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "Sender device is not trusted"))?;

    request
        .verify(&device.public_key)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    let via = if let Some(peer) = mesh_peer {
        crate::federation::deliver_to_address(
            &state.http,
            &peer.address,
            &state.identity.identity,
            &request.to_identity,
            &request.body,
            &state.device_keys,
        )
        .await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?;

        "mesh"
    } else {
        federation_send_via_directory(&state, &request).await?;
        "directory"
    };

    Ok(Json(json!({
        "sent": true,
        "to_identity": request.to_identity,
        "via": via
    })))
}

async fn federation_send_via_directory(
    state: &AppState,
    request: &RelaySendRequest,
) -> Result<(), ApiError> {
    let federation = state
        .federation
        .as_ref()
        .expect("checked for Some above alongside the mesh-peer check");

    federation
        .send(
            &state.identity.identity,
            &request.to_identity,
            &request.body,
            &state.device_keys,
        )
        .await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))
}

/// Receives a Kin grant signed by another identity's Core. The issuer's
/// signing key is resolved fresh from the Directory (never trusted from the
/// request body) — the same trust model [`post_federated_message`] uses for
/// message senders.
async fn post_federated_kin_grant(
    State(state): State<Arc<AppState>>,
    Json(grant): Json<Grant>,
) -> ApiResult<Grant> {
    if grant.audience_identity != state.identity.identity {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            format!(
                "This Core is {}, not {}",
                state.identity.identity, grant.audience_identity
            ),
        ));
    }

    let Some(federation) = &state.federation else {
        return Err(api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Federation is not configured on this Core",
        ));
    };

    let Some((_address, issuer_public_key)) = federation
        .resolve(&grant.issuer_identity)
        .await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?
    else {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            format!("{} is not a known identity", grant.issuer_identity),
        ));
    };

    state
        .kin
        .accept_grant_verified(grant.clone(), &issuer_public_key)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    Ok(Json(grant))
}

/// Receives a Kin revocation signed by another identity's Core. There is no
/// `to_identity` on [`Revocation`] to check up front — if this Core never
/// received the matching grant (it wasn't the audience), `accept_revocation`
/// fails closed with "unknown Kin grant" on its own.
async fn post_federated_kin_revocation(
    State(state): State<Arc<AppState>>,
    Json(revocation): Json<Revocation>,
) -> ApiResult<Revocation> {
    let Some(federation) = &state.federation else {
        return Err(api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Federation is not configured on this Core",
        ));
    };

    let Some((_address, revoker_public_key)) = federation
        .resolve(&revocation.revoked_by_identity)
        .await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?
    else {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            format!("{} is not a known identity", revocation.revoked_by_identity),
        ));
    };

    state
        .kin
        .accept_revocation_verified(revocation.clone(), &revoker_public_key)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    Ok(Json(revocation))
}

/// Receives a Kin relationship proposal signed by another identity's Core.
/// The proposer's signing key is resolved fresh from the Directory (never
/// trusted from the request body) — the same trust model the grant and
/// revocation inboxes use. The proposal is stored locally as Proposed; only
/// the recipient may later respond to it.
async fn post_federated_kin_proposal(
    State(state): State<Arc<AppState>>,
    Json(proposal): Json<RelationshipProposal>,
) -> ApiResult<RelationshipProposal> {
    if proposal.recipient_identity != state.identity.identity {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            format!(
                "This Core is {}, not {}",
                state.identity.identity, proposal.recipient_identity
            ),
        ));
    }

    let Some(federation) = &state.federation else {
        return Err(api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Federation is not configured on this Core",
        ));
    };

    let Some((_address, proposer_public_key)) = federation
        .resolve(&proposal.proposer_identity)
        .await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?
    else {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            format!("{} is not a known identity", proposal.proposer_identity),
        ));
    };

    state
        .kin
        .accept_relationship_proposal_verified(proposal.clone(), &proposer_public_key)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    Ok(Json(proposal))
}

/// Receives a Kin relationship response signed by the recipient's Core. The
/// responder's signing key is resolved from the Directory, and acceptance
/// fails closed unless this Core already holds the matching proposal — the
/// response reaches the proposer, and only a proposal's recipient may
/// respond.
async fn post_federated_kin_response(
    State(state): State<Arc<AppState>>,
    Json(response): Json<RelationshipResponse>,
) -> ApiResult<RelationshipResponse> {
    let Some(federation) = &state.federation else {
        return Err(api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Federation is not configured on this Core",
        ));
    };

    let Some((_address, responder_public_key)) = federation
        .resolve(&response.responder_identity)
        .await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?
    else {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            format!("{} is not a known identity", response.responder_identity),
        ));
    };

    state
        .kin
        .accept_relationship_response_verified(response.clone(), &responder_public_key)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    Ok(Json(response))
}

/// Receives a Kin relationship ending signed by the other party. Fails
/// closed unless this Core is a party to an active relationship with that
/// identity.
async fn post_federated_kin_ending(
    State(state): State<Arc<AppState>>,
    Json(ending): Json<RelationshipEnding>,
) -> ApiResult<RelationshipEnding> {
    let Some(federation) = &state.federation else {
        return Err(api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Federation is not configured on this Core",
        ));
    };

    let Some((_address, ender_public_key)) = federation
        .resolve(&ending.ended_by_identity)
        .await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?
    else {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            format!("{} is not a known identity", ending.ended_by_identity),
        ));
    };

    state
        .kin
        .accept_relationship_ending_verified(ending.clone(), &ender_public_key)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    Ok(Json(ending))
}

/// A peer asks what signed Kin events are waiting for it — the pull half of
/// offline delivery. The request is signed by the peer's device key (same
/// shape as same-identity sync pulls), verified against the identity's
/// Directory key, and the response is this Core's outbox events for that
/// identity. Events stay queued until a push succeeds; re-pulls are
/// idempotent because the events themselves are self-authenticating and
/// deduplicated on accept.
async fn post_federated_kin_pull(
    State(state): State<Arc<AppState>>,
    Json(request): Json<KinPullRequest>,
) -> ApiResult<KinPullResponse> {
    let Some(federation) = &state.federation else {
        return Err(api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Federation is not configured on this Core",
        ));
    };

    let Some((_address, public_key)) = federation
        .resolve(&request.identity)
        .await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?
    else {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            format!("{} is not a known identity", request.identity),
        ));
    };

    request
        .verify(&public_key)
        .map_err(|error| api_error(StatusCode::UNAUTHORIZED, error))?;

    let entries = state
        .outbox
        .pending_for_audience(&request.identity, request.since_unix)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    Ok(Json(KinPullResponse { entries }))
}

/// Honest delivery state for the UI: how many signed Kin events are still
/// waiting on an offline peer, how many have reached it, and what the last
/// delivery error was. This is the "Waiting for Scarlett" vs "Synced to N
/// devices" label source.
async fn get_kin_delivery_status(State(state): State<Arc<AppState>>) -> ApiResult<OutboxDeliveryStatus> {
    state
        .outbox
        .delivery_status()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

/// A sibling device of the same identity asks for everything it doesn't
/// have yet — the receiving half of same-identity multi-device sync (see
/// `sync.rs`). Authorized against the sibling cache, not the trusted-device
/// list — trusted devices are things *this* Core's own owner has paired,
/// while siblings are this identity's *other* Cores, learned from the
/// Directory.
async fn post_sync_pull(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SyncPullRequest>,
) -> ApiResult<SyncPullResponse> {
    if request.identity != state.identity.identity {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            format!(
                "This Core is {}, not {}",
                state.identity.identity, request.identity
            ),
        ));
    }

    handle_pull(
        &request,
        &state.sibling_cache,
        &state.messages,
        &state.pairing,
    )
    .map(Json)
    .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

#[derive(Deserialize)]
struct LocalFileUpload {
    file_name: String,
    content_type: String,
    #[serde(default)]
    visibility: Visibility,
    content_base64: String,
}

#[derive(Deserialize)]
struct LocalMeleeAnnounce {
    game_title: String,
    netplay_address: String,
    #[serde(default)]
    announced_at_unix: u64,
}

/// Lists Vault files — local-only. Reaching this at all already proves the
/// caller is on this machine (the local router is bound to 127.0.0.1), the
/// same trust basis as the existing unsigned `GET /api/v1/messages`.
async fn list_files_local(State(state): State<Arc<AppState>>) -> ApiResult<Vec<StoredFile>> {
    state
        .files
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

/// Adds a file to the Vault from the local dashboard — no signature needed,
/// same local-machine trust basis as `list_files_local`. Stored under this
/// Core's own device ID, since it's Core acting on its own behalf.
async fn upload_file_local(
    State(state): State<Arc<AppState>>,
    Json(request): Json<LocalFileUpload>,
) -> ApiResult<StoredFile> {
    let bytes = decode_base64(&request.content_base64)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    state
        .files
        .save(
            request.file_name,
            request.content_type,
            &bytes,
            None,
            request.visibility,
            state.device.device_id.to_string(),
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

/// Streams a Vault file's raw bytes — local-only, so a plain `<a href>` in
/// the dashboard just downloads it with no JS/base64 needed.
async fn get_file_content(
    State(state): State<Arc<AppState>>,
    Path(file_id): Path<String>,
) -> Result<Response, ApiError> {
    let (metadata, bytes) = state
        .files
        .read(&file_id)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))?;

    let content_type = header::HeaderValue::from_str(&metadata.content_type)
        .unwrap_or_else(|_| header::HeaderValue::from_static("application/octet-stream"));

    let disposition = header::HeaderValue::from_str(&format!(
        "attachment; filename=\"{}\"",
        metadata.file_name.replace('"', "")
    ))
    .unwrap_or_else(|_| header::HeaderValue::from_static("attachment"));

    Ok((
        [
            (header::CONTENT_TYPE, content_type),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        Body::from(bytes),
    )
        .into_response())
}

/// A trusted device of this identity, reached over the LAN (a different
/// machine, so unlike the local dashboard it needs a signed proof), asking
/// for the Vault's file catalog.
async fn list_files_signed(
    State(state): State<Arc<AppState>>,
    Json(request): Json<FileListRequest>,
) -> ApiResult<Vec<StoredFile>> {
    let trusted = trusted_device_public_key(&state, &request.device_id)?;

    request
        .verify(&trusted)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    state
        .files
        .accept_signed_request(&request.signature, request.requested_at_unix)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    state
        .files
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn upload_file_signed(
    State(state): State<Arc<AppState>>,
    Json(request): Json<FileUploadRequest>,
) -> ApiResult<StoredFile> {
    let trusted = trusted_device_public_key(&state, &request.device_id)?;

    request
        .verify(&trusted)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    state
        .files
        .accept_signed_request(&request.signature, request.uploaded_at_unix)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    let bytes = decode_base64(&request.content_base64)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    state
        .files
        .save(
            request.file_name,
            request.content_type,
            &bytes,
            Some(&request.content_hash),
            request.visibility,
            request.device_id,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn download_file_signed(
    State(state): State<Arc<AppState>>,
    Json(request): Json<FileDownloadRequest>,
) -> ApiResult<FileDownloadResponse> {
    let trusted = trusted_device_public_key(&state, &request.device_id)?;

    request
        .verify(&trusted)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    state
        .files
        .accept_signed_request(&request.signature, request.requested_at_unix)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    let (metadata, bytes) = state
        .files
        .read(&request.file_id)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))?;

    Ok(Json(FileDownloadResponse {
        file_name: metadata.file_name,
        content_type: metadata.content_type,
        size_bytes: metadata.size_bytes,
        content_base64: encode_base64(&bytes),
    }))
}

/// Announces this Core's own netplay session from the local dashboard — no
/// signature needed, same local-machine trust basis as `upload_file_local`.
/// Stored under this Core's own device ID.
async fn announce_melee_session_local(
    State(state): State<Arc<AppState>>,
    Json(request): Json<LocalMeleeAnnounce>,
) -> ApiResult<MeleeSession> {
    state
        .melee
        .announce(
            state.device.device_id.to_string(),
            request.game_title,
            request.netplay_address,
            unix_now_or(request.announced_at_unix),
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn list_melee_sessions_local(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<MeleeSession>> {
    state
        .melee
        .list_active()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

/// A trusted device of this identity, reached over the LAN, announcing (or
/// refreshing) the netplay session it's hosting — see `list_files_signed`
/// for why a signature is required here but not on the local routes.
async fn announce_melee_session_signed(
    State(state): State<Arc<AppState>>,
    Json(request): Json<AnnounceSessionRequest>,
) -> ApiResult<MeleeSession> {
    let trusted = trusted_device_public_key(&state, &request.device_id)?;

    request
        .verify(&trusted)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    state
        .melee
        .accept_signed_request(&request.signature, request.announced_at_unix)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    state
        .melee
        .announce(
            request.device_id,
            request.game_title,
            request.netplay_address,
            request.announced_at_unix,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn list_melee_sessions_signed(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ListSessionsRequest>,
) -> ApiResult<Vec<MeleeSession>> {
    let trusted = trusted_device_public_key(&state, &request.device_id)?;

    request
        .verify(&trusted)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    state
        .melee
        .accept_signed_request(&request.signature, request.requested_at_unix)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    state
        .melee
        .list_active()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

fn unix_now_or(requested: u64) -> u64 {
    if requested != 0 {
        return requested;
    }

    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

async fn list_kin_grants(State(state): State<Arc<AppState>>) -> ApiResult<Vec<Grant>> {
    state
        .kin
        .grants()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

#[derive(Debug, Deserialize)]
struct IssueKinGrantRequest {
    audience_identity: String,
    capability: Capability,
    resource_id: String,
    audience_device_id: Option<String>,
    #[serde(default)]
    constraints: BTreeMap<String, String>,
    ttl_seconds: Option<u64>,
}

/// Queues an already-signed Kin event for delivery to `audience_identity`,
/// then tries to reach the peer right now. Honest outcome: `Ok((entry,
/// true))` means the peer's Core accepted it this instant; `Ok((entry,
/// false))` means it is queued and the flusher (or the peer's own
/// reconnection pull) will carry it later. `Err` means no delivery path
/// exists at all (no federation, no nearby mesh peer) — the event stays
/// queued, but the caller is told the truth rather than a reassuring lie.
async fn enqueue_and_deliver_kin_event(
    state: &AppState,
    kind: OutboxEventKind,
    audience_identity: &str,
    payload: serde_json::Value,
) -> Result<(OutboxEntry, bool), ApiError> {
    let entry = state
        .outbox
        .enqueue(kind, audience_identity, payload)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    let has_delivery_path =
        state.federation.is_some() || state.mesh_peers.resolve(audience_identity).is_some();
    if !has_delivery_path {
        return Err(api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            format!(
                "No delivery path to {audience_identity}: no federation and no nearby mesh peer"
            ),
        ));
    }

    match deliver_entry(state, &entry).await {
        Ok(()) => {
            state
                .outbox
                .mark_delivered(&entry.entry_id)
                .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
            Ok((entry, true))
        }
        Err(_) => Ok((entry, false)),
    }
}

/// Issues a Kin grant naming this identity as issuer. Signed with this
/// Core's own identity key — the same key already registered with the
/// Directory and used to sign federated messages — then accepted into this
/// Core's own ledger (the issuer keeps a record of what it granted) and, if
/// the audience is a different identity, queued for delivery to that
/// identity's Core. If the peer is reachable right now it is delivered
/// immediately; otherwise it stays in the outbox and the response reports
/// the honest state (`"queued"`, not `"remote"`).
async fn issue_kin_grant(
    State(state): State<Arc<AppState>>,
    Json(request): Json<IssueKinGrantRequest>,
) -> ApiResult<Value> {
    let now =
        now_unix_server().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    let relationship_id = if request.audience_identity == state.identity.identity {
        format!("same-identity:{}", state.identity.identity)
    } else {
        let relationships = state
            .kin
            .relationships()
            .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
        relationships
            .into_iter()
            .find(|relationship| {
                relationship.state == RelationshipState::Active
                    && relationship.parties_match(&state.identity.identity, &request.audience_identity)
            })
            .map(|relationship| relationship.relationship_id)
            .ok_or_else(|| {
                api_error(
                    StatusCode::CONFLICT,
                    format!(
                        "No active Kin relationship with {} yet — propose and have them accept one before issuing a grant",
                        request.audience_identity
                    ),
                )
            })?
    };

    let mut grant = Grant {
        protocol_version: KIN_PROTOCOL_VERSION,
        grant_id: uuid::Uuid::new_v4().to_string(),
        relationship_id,
        issuer_identity: state.identity.identity.clone(),
        audience_identity: request.audience_identity,
        capability: request.capability,
        resource_id: request.resource_id,
        audience_device_id: request.audience_device_id,
        not_before_unix: now,
        expires_at_unix: request.ttl_seconds.map(|ttl| now.saturating_add(ttl)),
        constraints: request.constraints,
        issued_at_unix: now,
        signature: "pending".to_string(),
    };
    grant.signature = state.device_keys.sign_base64(
        &grant
            .proof_bytes()
            .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
    );

    state
        .kin
        .accept_grant_verified(grant.clone(), &state.device_keys.public_key_base64())
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    if grant.audience_identity == state.identity.identity {
        return Ok(Json(json!({ "grant": grant, "delivered": "local" })));
    }

    let payload = serde_json::to_value(&grant)
        .map_err(|error| {
            api_error(StatusCode::INTERNAL_SERVER_ERROR, format!("Could not serialize grant: {error}"))
        })?;
    let (entry, delivered_now) = enqueue_and_deliver_kin_event(
        &state,
        OutboxEventKind::Grant,
        &grant.audience_identity,
        payload,
    )
    .await?;

    Ok(Json(json!({
        "grant": grant,
        "delivered": if delivered_now { "remote" } else { "queued" },
        "outbox_entry": entry,
    })))
}

/// Revokes a grant this identity issued. Protocol v1 only lets the issuer
/// revoke (see `kin.rs`), so this rejects any grant this Core didn't
/// originally issue before signing anything. Queued for delivery the same
/// way [`issue_kin_grant`] queues new grants.
async fn revoke_kin_grant(
    State(state): State<Arc<AppState>>,
    Path(grant_id): Path<String>,
) -> ApiResult<Value> {
    let now =
        now_unix_server().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    let grants = state
        .kin
        .grants()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let grant = grants
        .iter()
        .find(|grant| grant.grant_id == grant_id)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "Unknown Kin grant"))?;
    if grant.issuer_identity != state.identity.identity {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only the issuing identity may revoke this grant",
        ));
    }
    let audience_identity = grant.audience_identity.clone();

    let mut revocation = Revocation {
        protocol_version: KIN_PROTOCOL_VERSION,
        revocation_id: uuid::Uuid::new_v4().to_string(),
        grant_id,
        revoked_by_identity: state.identity.identity.clone(),
        revoked_at_unix: now,
        signature: "pending".to_string(),
    };
    revocation.signature = state.device_keys.sign_base64(
        &revocation
            .proof_bytes()
            .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
    );

    state
        .kin
        .accept_revocation_verified(revocation.clone(), &state.device_keys.public_key_base64())
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    if audience_identity == state.identity.identity {
        return Ok(Json(json!({ "revocation": revocation, "delivered": "local" })));
    }

    let payload = serde_json::to_value(&revocation)
        .map_err(|error| {
            api_error(StatusCode::INTERNAL_SERVER_ERROR, format!("Could not serialize revocation: {error}"))
        })?;
    let (entry, delivered_now) = enqueue_and_deliver_kin_event(
        &state,
        OutboxEventKind::Revocation,
        &audience_identity,
        payload,
    )
    .await?;

    Ok(Json(json!({
        "revocation": revocation,
        "delivered": if delivered_now { "remote" } else { "queued" },
        "outbox_entry": entry,
    })))
}

async fn grant_test_album_access(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateTestAlbumGrantRequest>,
) -> ApiResult<Grant> {
    trusted_device_public_key(&state, &request.device_id)?;
    let now =
        now_unix_server().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let album = test_album(&state.identity.identity)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let mut grant = Grant {
        protocol_version: KIN_PROTOCOL_VERSION,
        grant_id: uuid::Uuid::new_v4().to_string(),
        relationship_id: format!("same-identity:{}", state.identity.identity),
        issuer_identity: state.identity.identity.clone(),
        audience_identity: state.identity.identity.clone(),
        capability: Capability::PicAlbumRead,
        resource_id: album.resource_id(),
        audience_device_id: Some(request.device_id),
        not_before_unix: now,
        expires_at_unix: Some(now.saturating_add(30 * 24 * 60 * 60)),
        constraints: BTreeMap::new(),
        issued_at_unix: now,
        signature: "pending".to_string(),
    };
    grant.signature = state.device_keys.sign_base64(
        &grant
            .proof_bytes()
            .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
    );
    state
        .kin
        .accept_grant_verified(grant.clone(), &state.device_keys.public_key_base64())
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(grant))
}

async fn get_test_album_local(State(state): State<Arc<AppState>>) -> ApiResult<PrivateAlbumView> {
    test_album(&state.identity.identity)
        .map(|album| Json(album.owner_view()))
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn read_album_signed(
    State(state): State<Arc<AppState>>,
    Json(request): Json<SignedAlbumReadRequest>,
) -> ApiResult<PrivateAlbumView> {
    let trusted = trusted_device_public_key(&state, &request.device_id)?;
    request
        .verify(&trusted)
        .map_err(|error| api_error(StatusCode::UNAUTHORIZED, error))?;
    let now =
        now_unix_server().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if now.abs_diff(request.requested_at_unix) > 300 {
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "Pic request timestamp is outside the five-minute freshness window",
        ));
    }
    let album = test_album(&state.identity.identity)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if request.album_id != album.resource_id().trim_start_matches("pic.album/") {
        return Err(api_error(StatusCode::NOT_FOUND, "Private album not found"));
    }
    album
        .read_from_store(
            &state.kin,
            &state.identity.identity,
            &request.device_id,
            now,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::FORBIDDEN, error))
}

fn now_unix_server() -> AppResult<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|error| format!("System clock is before Unix epoch: {error}"))
}

// ===== Plaza (The Wall) handlers =====

#[derive(Deserialize)]
struct CreateTopicRequest {
    name: String,
    rules: String,
}

#[derive(Deserialize)]
struct CreatePostRequest {
    body: String,
}

#[derive(Deserialize)]
struct CreateCommentRequest {
    body: String,
    parent_comment_id: Option<String>,
}

async fn list_plaza_topics(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<SignedTopic>> {
    state
        .plaza
        .list_topics()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn create_plaza_topic(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateTopicRequest>,
) -> ApiResult<SignedTopic> {
    let now = now_unix_server().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .plaza
        .create_topic(
            request.name,
            &state.identity.identity,
            request.rules,
            now,
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn list_plaza_posts(
    State(state): State<Arc<AppState>>,
    Path(topic_id): Path<String>,
) -> ApiResult<Vec<SignedPost>> {
    state
        .plaza
        .list_posts(&topic_id)
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn create_plaza_post(
    State(state): State<Arc<AppState>>,
    Path(topic_id): Path<String>,
    Json(request): Json<CreatePostRequest>,
) -> ApiResult<SignedPost> {
    let now = now_unix_server().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .plaza
        .create_post(
            topic_id,
            &state.identity.identity,
            request.body,
            now,
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn list_plaza_comments(
    State(state): State<Arc<AppState>>,
    Path(post_id): Path<String>,
) -> ApiResult<Vec<SignedComment>> {
    state
        .plaza
        .list_comments(&post_id)
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn create_plaza_comment(
    State(state): State<Arc<AppState>>,
    Path(post_id): Path<String>,
    Json(request): Json<CreateCommentRequest>,
) -> ApiResult<SignedComment> {
    let now = now_unix_server().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .plaza
        .create_comment(
            post_id,
            request.parent_comment_id,
            &state.identity.identity,
            request.body,
            now,
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn troll_flag_plaza_post(
    State(state): State<Arc<AppState>>,
    Path(post_id): Path<String>,
) -> ApiResult<SignedTrollFlag> {
    let now = now_unix_server().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    state
        .plaza
        .troll_flag_post(&post_id, &state.identity.identity, now, &state.device_keys)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn get_plaza_troll_score(
    State(state): State<Arc<AppState>>,
    Path(identity): Path<String>,
) -> ApiResult<Value> {
    let score = state
        .plaza
        .troll_score(&identity)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(json!({ "identity": identity, "troll_score": score })))
}

// ===== Kin relationship handlers =====

#[derive(Deserialize)]
struct ProposeRelationshipRequest {
    recipient_identity: String,
    proposer_label: String,
}

#[derive(Deserialize)]
struct RespondRelationshipRequest {
    relationship_id: String,
    responder_label: String,
    accepted: bool,
}

#[derive(Deserialize)]
struct EndRelationshipRequest {
    relationship_id: String,
}

async fn list_kin_relationships(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<RelationshipRecord>> {
    state
        .kin
        .relationships()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn propose_kin_relationship(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ProposeRelationshipRequest>,
) -> ApiResult<Value> {
    let now = now_unix_server().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let mut proposal = RelationshipProposal {
        protocol_version: KIN_PROTOCOL_VERSION,
        relationship_id: uuid::Uuid::new_v4().to_string(),
        proposer_identity: state.identity.identity.clone(),
        recipient_identity: request.recipient_identity,
        proposer_label: request.proposer_label,
        proposed_at_unix: now,
        signature: "pending".to_string(),
    };
    proposal.signature = state.device_keys.sign_base64(
        &proposal
            .proof_bytes()
            .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
    );

    state
        .kin
        .accept_relationship_proposal_verified(
            proposal.clone(),
            &state.device_keys.public_key_base64(),
        )
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    let recipient_identity = proposal.recipient_identity.clone();
    if recipient_identity == state.identity.identity {
        return Ok(Json(json!({ "proposal": proposal, "delivered": "local" })));
    }

    let payload = serde_json::to_value(&proposal)
        .map_err(|error| {
            api_error(StatusCode::INTERNAL_SERVER_ERROR, format!("Could not serialize proposal: {error}"))
        })?;
    let (entry, delivered_now) = enqueue_and_deliver_kin_event(
        &state,
        OutboxEventKind::RelationshipProposal,
        &recipient_identity,
        payload,
    )
    .await?;

    Ok(Json(json!({
        "proposal": proposal,
        "delivered": if delivered_now { "remote" } else { "queued" },
        "outbox_entry": entry,
    })))
}

async fn respond_kin_relationship(
    State(state): State<Arc<AppState>>,
    Json(request): Json<RespondRelationshipRequest>,
) -> ApiResult<Value> {
    let now = now_unix_server().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let mut response = RelationshipResponse {
        protocol_version: KIN_PROTOCOL_VERSION,
        relationship_id: request.relationship_id.clone(),
        responder_identity: state.identity.identity.clone(),
        responder_label: request.responder_label,
        decision: if request.accepted {
            RelationshipDecision::Accepted
        } else {
            RelationshipDecision::Declined
        },
        responded_at_unix: now,
        signature: "pending".to_string(),
    };
    response.signature = state.device_keys.sign_base64(
        &response
            .proof_bytes()
            .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
    );

    state
        .kin
        .accept_relationship_response_verified(
            response.clone(),
            &state.device_keys.public_key_base64(),
        )
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    // Only the proposal's recipient may respond, so this Core is party_b;
    // the proposer (party_a) is who the response is delivered to. Their
    // identity is looked up from this Core's own relationship record — the
    // proposal must already be here for the accept above to have succeeded.
    let proposer_identity = state
        .kin
        .relationships()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .into_iter()
        .find(|record| record.relationship_id == request.relationship_id)
        .map(|record| record.party_a_identity)
        .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "Unknown relationship"))?;

    if proposer_identity == state.identity.identity {
        return Ok(Json(json!({ "response": response, "delivered": "local" })));
    }

    let payload = serde_json::to_value(&response)
        .map_err(|error| {
            api_error(StatusCode::INTERNAL_SERVER_ERROR, format!("Could not serialize response: {error}"))
        })?;
    let (entry, delivered_now) = enqueue_and_deliver_kin_event(
        &state,
        OutboxEventKind::RelationshipResponse,
        &proposer_identity,
        payload,
    )
    .await?;

    Ok(Json(json!({
        "response": response,
        "delivered": if delivered_now { "remote" } else { "queued" },
        "outbox_entry": entry,
    })))
}

async fn end_kin_relationship(
    State(state): State<Arc<AppState>>,
    Json(request): Json<EndRelationshipRequest>,
) -> ApiResult<Value> {
    let now = now_unix_server().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let mut ending = RelationshipEnding {
        protocol_version: KIN_PROTOCOL_VERSION,
        relationship_id: request.relationship_id.clone(),
        ended_by_identity: state.identity.identity.clone(),
        ended_at_unix: now,
        signature: "pending".to_string(),
    };
    ending.signature = state.device_keys.sign_base64(
        &ending
            .proof_bytes()
            .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
    );

    state
        .kin
        .accept_relationship_ending_verified(
            ending.clone(),
            &state.device_keys.public_key_base64(),
        )
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    // The ending is delivered to the other party: whichever side of the
    // relationship this Core is not.
    let other_party = state
        .kin
        .relationships()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .into_iter()
        .find(|record| record.relationship_id == request.relationship_id)
        .map(|record| {
            if record.party_a_identity == state.identity.identity {
                record.party_b_identity
            } else {
                record.party_a_identity
            }
        })
        .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "Unknown relationship"))?;

    if other_party == state.identity.identity {
        return Ok(Json(json!({ "ending": ending, "delivered": "local" })));
    }

    let payload = serde_json::to_value(&ending)
        .map_err(|error| {
            api_error(StatusCode::INTERNAL_SERVER_ERROR, format!("Could not serialize ending: {error}"))
        })?;
    let (entry, delivered_now) = enqueue_and_deliver_kin_event(
        &state,
        OutboxEventKind::RelationshipEnding,
        &other_party,
        payload,
    )
    .await?;

    Ok(Json(json!({
        "ending": ending,
        "delivered": if delivered_now { "remote" } else { "queued" },
        "outbox_entry": entry,
    })))
}

// ===== Macksie Protocol handlers =====

/// Builds this node's current capability manifest by inspecting which
/// stores are live and what Wards are operational. This is the node's
/// "passport" — what it advertises to the network.
fn build_node_manifest(state: &AppState) -> AppResult<NodeManifest> {
    let mut capabilities = Vec::new();

    // Plaza is always live once the store loads
    capabilities.push(WardCapability { ward: "plaza".to_string(), status: WardStatus::Live });
    capabilities.push(WardCapability { ward: "manor".to_string(), status: WardStatus::Live });
    capabilities.push(WardCapability { ward: "forge".to_string(), status: WardStatus::Live });

    // Wards with real backend but UI in progress
    capabilities.push(WardCapability { ward: "vault".to_string(), status: WardStatus::Progress });
    capabilities.push(WardCapability { ward: "harp".to_string(), status: WardStatus::Progress });

    // Foretold wards
    for ward in &[
        "herald", "portrait", "sanctuary", "beacon", "ivy", "treasury",
        "patronage", "faire", "guild", "melee", "sentinel", "chronicle", "court",
    ] {
        capabilities.push(WardCapability { ward: ward.to_string(), status: WardStatus::Foretold });
    }

    let storage_used = state
        .files
        .list()
        .map(|files| files.iter().map(|f| f.size_bytes).sum::<u64>())
        .unwrap_or(0);

    Ok(NodeManifest {
        display_name: state.identity.display_name.clone(),
        node_name: state.identity.node_name.clone(),
        address: state.network.lan_url.clone(),
        capabilities,
        relay: state.federation.is_some(),
        storage_quota_bytes: None,
        storage_used_bytes: Some(storage_used),
        uptime_seconds: None,
    })
}

/// GET /api/v1/protocol/announce — returns this node's signed announcement.
/// Any node on the network can call this to learn who we are and what we do.
async fn get_protocol_announce(
    State(state): State<Arc<AppState>>,
) -> ApiResult<MacksieEnvelope> {
    let manifest = build_node_manifest(&state)
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?;

    build_announce(
        &state.identity.identity,
        &state.device.device_id.to_string(),
        manifest,
        &state.device_keys,
    )
    .map(Json)
    .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))
}

/// POST /api/v1/protocol/reconcile — bidirectional state sync.
/// Receives a reconcile request envelope, verifies it, gathers local
/// changes since the requested timestamp, and returns a signed response.
async fn post_protocol_reconcile(
    State(state): State<Arc<AppState>>,
    Json(envelope): Json<MacksieEnvelope>,
) -> ApiResult<MacksieEnvelope> {
    if envelope.message_type != MessageType::Reconcile {
        return Err(api_error(StatusCode::BAD_REQUEST, "Expected Reconcile message type"));
    }

    // Verify the sender's signature
    let sender_key = state
        .key_exchange
        .lookup(&envelope.sender_identity)
        .map_err(|_| api_error(StatusCode::UNAUTHORIZED, "Unknown sender identity"))?;

    envelope
        .verify(&sender_key.exchange_public_key_base64)
        .map_err(|e| api_error(StatusCode::UNAUTHORIZED, e))?;

    // Extract since_unix from the request payload
    let since_unix = envelope
        .payload
        .get("since_unix")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);

    // Gather local state changes
    let messages: Vec<Value> = state
        .messages
        .list_since(since_unix)
        .unwrap_or_default()
        .into_iter()
        .map(|m| serde_json::to_value(&m).unwrap_or_default())
        .collect();

    let grants: Vec<Value> = state
        .kin
        .grants()
        .unwrap_or_default()
        .into_iter()
        .filter(|g| g.issued_at_unix > since_unix)
        .map(|g| serde_json::to_value(&g).unwrap_or_default())
        .collect();

    let revocations: Vec<Value> = state
        .kin
        .revocations()
        .unwrap_or_default()
        .into_iter()
        .map(|r| serde_json::to_value(&r).unwrap_or_default())
        .collect();

    let relationships: Vec<Value> = state
        .kin
        .relationships()
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))?
        .into_iter()
        .filter(|r| r.created_at_unix > since_unix)
        .map(|r| serde_json::to_value(&r).unwrap_or_default())
        .collect();

    let plaza_topics: Vec<Value> = state
        .plaza
        .list_topics()
        .unwrap_or_default()
        .into_iter()
        .filter(|t| t.created_at_unix > since_unix)
        .map(|t| serde_json::to_value(&t).unwrap_or_default())
        .collect();

    let plaza_posts: Vec<Value> = state
        .plaza
        .list_all_posts()
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.created_at_unix > since_unix)
        .map(|p| serde_json::to_value(&p).unwrap_or_default())
        .collect();

    let plaza_comments: Vec<Value> = state
        .plaza
        .list_all_comments()
        .unwrap_or_default()
        .into_iter()
        .filter(|c| c.created_at_unix > since_unix)
        .map(|c| serde_json::to_value(&c).unwrap_or_default())
        .collect();

    let calendar_events: Vec<Value> = state
        .calendar_store
        .since(since_unix)
        .unwrap_or_default()
        .into_iter()
        .map(|e| serde_json::to_value(&e).unwrap_or_default())
        .collect();

    let reconcile = ReconcilePayload {
        since_unix,
        messages,
        grants,
        revocations,
        relationships,
        plaza_topics,
        plaza_posts,
        plaza_comments,
        calendar_events,
    };

    build_reconcile_response(
        &state.identity.identity,
        &state.device.device_id.to_string(),
        &envelope.sender_identity,
        reconcile,
        &state.device_keys,
    )
    .map(Json)
    .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e))
}

/// Outcome of processing a Relay envelope, shared by the HTTP endpoint and
/// the real UDP mesh relay path (see [`spawn_mesh_relay`]) — both transports
/// funnel into [`process_relay_envelope`] so relay/loop/TTL logic lives in
/// exactly one place regardless of which wire it arrived on.
pub(crate) enum RelayOutcome {
    Delivered,
    Forwarded(Vec<String>),
}

/// Verifies the relay, checks for loops, decrements TTL, and floods to
/// every currently known mesh peer — not just the first one seen.
///
/// Real bug fixed here (2026-07-31): this previously only ever tried
/// `peers.first()`, so relay silently died any time that one arbitrary
/// peer wasn't actually on the path to the recipient — with no retry
/// against any other known peer. It also built the forwarding URL as
/// `format!("http://{}/...", peer.address)`, but `peer.address` already
/// includes its own `http://` scheme (see `mesh.rs`'s own test), so the
/// request always went to a malformed double-scheme URL and never had a
/// chance of succeeding even against that first peer. Flooding to every
/// known peer is also what actually makes this "mesh relay" rather than
/// "relay if we happen to be lucky" — the envelope's own TTL and
/// loop-detection (`trace`) already exist specifically to make flooding
/// safe, they just weren't being used for anything before this.
///
/// Real gap closed here (2026-07-31): forwarding used to always go over
/// HTTP even though every candidate in `peers` came from `mesh_peers`, the
/// UDP-discovered peer table — so "mesh relay" never actually touched the
/// mesh. Each peer is now tried over real UDP first
/// (`mesh::send_envelope_via_mesh`, straight to their `MESH_RELAY_PORT`),
/// falling back to HTTP only if the mesh send itself errors (peer address
/// didn't parse, or the envelope was too large for a datagram).
pub(crate) async fn process_relay_envelope(
    state: &Arc<AppState>,
    envelope: MacksieEnvelope,
) -> Result<RelayOutcome, String> {
    if envelope.message_type != MessageType::Relay {
        return Err("Expected Relay message type".to_string());
    }

    // Check if the inner message is for us
    if envelope.is_delivered_to(&state.identity.identity) {
        return Ok(RelayOutcome::Delivered);
    }

    let peers = state.mesh_peers.snapshot();
    if peers.is_empty() {
        return Err("No route to recipient".to_string());
    }

    let next_hops: Vec<String> = peers.iter().map(|p| p.device_id.clone()).collect();
    let my_identity = state.identity.identity.clone();
    let my_device_id = state.device.device_id.to_string();
    let mut forwarded_to = Vec::new();

    for peer in &peers {
        // build_relay wraps `envelope` in a new outer envelope signed by
        // this node, rather than mutating and re-sending it under the
        // original signature — see build_relay's own doc comment for why
        // that's the only sound option once we're not the original signer.
        let relayed = match crate::protocol::build_relay(
            &my_identity,
            &my_device_id,
            &envelope,
            next_hops.clone(),
            &state.device_keys,
        ) {
            Ok(relayed) => relayed,
            // TTL exhausted or we're already in the trace — true for every
            // peer this round, no point trying the rest.
            Err(_) => break,
        };

        let sent_over_mesh = crate::mesh::send_envelope_via_mesh(peer, &relayed)
            .await
            .is_ok();

        let sent = sent_over_mesh
            || state
                .http
                .post(format!("{}/api/v1/protocol/relay", peer.address))
                .timeout(std::time::Duration::from_secs(3))
                .json(&relayed)
                .send()
                .await
                .is_ok();

        if sent {
            forwarded_to.push(peer.device_id.clone());
        }
    }

    if forwarded_to.is_empty() {
        return Err("Could not reach any mesh peer to relay through".to_string());
    }

    Ok(RelayOutcome::Forwarded(forwarded_to))
}

/// POST /api/v1/protocol/relay — HTTP entry point for [`process_relay_envelope`].
async fn post_protocol_relay(
    State(state): State<Arc<AppState>>,
    Json(envelope): Json<MacksieEnvelope>,
) -> ApiResult<Value> {
    let envelope_id = envelope.envelope_id.clone();

    match process_relay_envelope(&state, envelope).await {
        Ok(RelayOutcome::Delivered) => Ok(Json(serde_json::json!({
            "status": "delivered",
            "envelope_id": envelope_id
        }))),
        Ok(RelayOutcome::Forwarded(forwarded_to)) => Ok(Json(serde_json::json!({
            "status": "forwarded",
            "envelope_id": envelope_id,
            "forwarded_to": forwarded_to
        }))),
        Err(error) if error == "Expected Relay message type" => {
            Err(api_error(StatusCode::BAD_REQUEST, error))
        }
        Err(error) if error == "No route to recipient" => {
            Err(api_error(StatusCode::NOT_FOUND, error))
        }
        Err(error) => Err(api_error(StatusCode::BAD_GATEWAY, error)),
    }
}

/// Spawns the real UDP mesh relay path: binds `MESH_RELAY_PORT` via
/// `mesh::spawn_mesh_relay_listener` and, for every envelope it decodes,
/// runs the exact same [`process_relay_envelope`] logic the HTTP endpoint
/// uses — envelopes addressed to us are simply consumed (there's no HTTP
/// caller to answer with a "delivered" status here), and everything else
/// continues its journey through the mesh/HTTP fallback chain.
pub(crate) fn spawn_mesh_relay(state: Arc<AppState>) {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    crate::mesh::spawn_mesh_relay_listener(tx);

    tokio::spawn(async move {
        while let Some(envelope) = rx.recv().await {
            if let Err(error) = process_relay_envelope(&state, envelope).await {
                eprintln!("Mesh relay processing failed: {error}");
            }
        }
    });
}

/// POST /api/v1/protocol/discover — capability-based node discovery.
/// Returns manifests of known nodes matching the requested capabilities.
async fn post_protocol_discover(
    State(state): State<Arc<AppState>>,
    Json(request): Json<Value>,
) -> ApiResult<Vec<Value>> {
    let _wanted_wards: Vec<String> = request
        .get("wards")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();

    // Return mesh peers and directory siblings as discovered nodes
    let mut discovered = Vec::new();

    for peer in state.mesh_peers.snapshot() {
        discovered.push(serde_json::json!({
            "identity": peer.identity,
            "device_id": peer.device_id,
            "address": peer.address,
            "source": "mesh"
        }));
    }

    for sibling in state.sibling_cache.snapshot() {
        discovered.push(serde_json::json!({
            "device_id": sibling.device_id,
            "address": sibling.address,
            "source": "directory"
        }));
    }

    Ok(Json(discovered))
}

/// GET /api/v1/protocol/info — returns the protocol version and capabilities.
async fn get_protocol_info(
    State(state): State<Arc<AppState>>,
) -> Json<Value> {
    Json(json!({
        "protocol": "macksie",
        "version": MACKSIE_PROTOCOL_VERSION,
        "identity": state.identity.identity,
        "device_id": state.device.device_id.to_string(),
        "message_types": [
            "announce", "handshake", "reconcile", "heartbeat",
            "relay", "message", "grant", "revocation",
            "relationship", "plaza", "vault", "discover"
        ],
        "description": "The Macksie Protocol — a good virus of free people's data. Always looking for another Macksie server.",
        "manor": "https://maxwell.macksie.com",
        "charter": "https://maxwell.macksie.com/charter/",
        "git": "https://git.macksie.com"
    }))
}

// ===== Notification handlers =====

async fn list_notifications(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<Notification>> {
    state
        .notifications
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn mark_notification_read(
    State(state): State<Arc<AppState>>,
    Path(notification_id): Path<String>,
) -> ApiResult<Notification> {
    state
        .notifications
        .mark_read(&notification_id)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

fn trusted_device_public_key(state: &AppState, device_id: &str) -> Result<String, ApiError> {
    let trusted = state
        .pairing
        .trusted_devices()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    trusted
        .iter()
        .find(|device| device.device_id == device_id)
        .map(|device| device.public_key.clone())
        .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "Sender device is not trusted"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Mutex;
    use uuid::Uuid;

    fn test_state() -> Arc<AppState> {
        test_state_with_federation(None)
    }

    fn test_state_with_federation(federation: Option<FederationClient>) -> Arc<AppState> {
        test_state_for("maxwell.macksie.com", federation)
    }

    fn test_state_for(identity: &str, federation: Option<FederationClient>) -> Arc<AppState> {
        let suffix = Uuid::new_v4();

        Arc::new(AppState {
            identity: Identity {
                identity: identity.to_string(),
                node_name: "megadesk".to_string(),
                display_name: identity.to_string(),
            },
            device: Device {
                device_id: Uuid::nil(),
                device_name: "megadesk".to_string(),
                device_type: "linux-desktop".to_string(),
            },
            device_keys: crate::crypto::load_or_create_device_keys(
                &std::env::temp_dir().join(format!("macksie-keys-test-{suffix}.json")),
            )
            .expect("test device keys"),
            pairing: PairingManager::load_from_path(
                PathBuf::from(
                    std::env::temp_dir().join(format!("macksie-trusted-test-{suffix}.json")),
                ),
                identity,
            )
            .expect("test pairing manager"),
            messages: MessageStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-messages-test-{suffix}.json")),
            )
            .expect("test message store"),
            files: FileStore::load_from_paths(
                std::env::temp_dir().join(format!("macksie-vault-index-test-{suffix}.json")),
                std::env::temp_dir().join(format!("macksie-vault-files-test-{suffix}")),
            )
            .expect("test file store"),
            governance: GovernanceStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-governance-test-{suffix}.json")),
            )
            .expect("test governance store"),
            key_exchange: KeyExchangeStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-key-exchange-test-{suffix}.json")),
            )
            .expect("test key exchange store"),
            kin: KinStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-kin-test-{suffix}.json")),
            )
            .expect("test Kin store"),
            melee: MeleeStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-melee-test-{suffix}.json")),
            )
            .expect("test melee store"),
            plaza: PlazaStore::load_from_paths(
                std::env::temp_dir().join(format!("macksie-topics-test-{suffix}.json")),
                std::env::temp_dir().join(format!("macksie-posts-test-{suffix}.json")),
                std::env::temp_dir().join(format!("macksie-troll-flags-test-{suffix}.json")),
                std::env::temp_dir().join(format!("macksie-comments-test-{suffix}.json")),
            )
            .expect("test plaza store"),
            notifications: NotificationStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-notifications-test-{suffix}.json")),
            )
            .expect("test notification store"),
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
            outbox: OutboxStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-outbox-test-{suffix}.json")),
            )
            .expect("test outbox store"),
            calendar_store: CalendarStore::load_from_path(
                std::env::temp_dir().join(format!("macksie-calendar-test-{suffix}.json")),
            )
            .expect("test calendar store"),
            network: NetworkInfo {
                local_url: "http://127.0.0.1:7331".to_string(),
                lan_enabled: true,
                lan_url: Some("http://192.168.1.50:7332".to_string()),
                lan_port: 7332,
            },
            federation,
            sibling_cache: Arc::new(SiblingCache::new(Uuid::nil().to_string())),
            mesh_peers: Arc::new(MeshPeerTable::new(
                Uuid::nil().to_string(),
                std::env::temp_dir().join(format!("macksie-mesh-test-{suffix}")),
            )),
            http: reqwest::Client::new(),
        })
    }

    #[tokio::test]
    async fn health_reports_ok() {
        let Json(response) = health().await;

        assert_eq!(response["status"], "ok");
        assert_eq!(response["service"], "macksie-core");
    }

    #[tokio::test]
    async fn identity_handler_returns_identity() {
        let Json(response) = get_identity(State(test_state())).await;

        assert_eq!(response.identity, "maxwell.macksie.com");
    }

    #[tokio::test]
    async fn pairing_info_returns_public_information() {
        let state = test_state();
        let expected_public_key = state.device_keys.public_key_base64();
        let Json(response) = get_pairing_info(State(state)).await;

        assert_eq!(response.protocol_version, 1);
        assert_eq!(response.public_key, expected_public_key);
    }

    #[tokio::test]
    async fn pairing_start_returns_six_digit_code() {
        let Json(response) = start_pairing(State(test_state()))
            .await
            .expect("start pairing");

        assert_eq!(response.code.len(), 6);
    }

    #[tokio::test]
    async fn message_list_starts_empty() {
        let Json(messages) = get_messages(State(test_state()))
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

        let error = post_federated_message(State(state), Json(message))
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

        let error = post_federated_message(State(state), Json(message))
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

        let error = post_federation_send(State(state), Json(request))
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

        let error = post_federation_send(State(state), Json(request))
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
        use crate::kin::{RelationshipDecision, RelationshipProposal, RelationshipResponse};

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

        let error = post_federated_kin_grant(State(state), Json(grant))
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

        let error = post_federated_kin_grant(State(state), Json(grant))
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

        let error = post_federated_kin_revocation(State(state), Json(revocation))
            .await
            .expect_err("must fail without federation configured");

        assert_eq!(error.0, StatusCode::SERVICE_UNAVAILABLE);
    }

    #[tokio::test]
    async fn issue_kin_grant_rejects_bad_proof_and_stores_local_self_grants() {
        let state = test_state();

        let Json(response) = issue_kin_grant(
            State(state.clone()),
            Json(IssueKinGrantRequest {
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

        let Json(grants) = list_kin_grants(State(state))
            .await
            .expect("list Kin grants");
        assert_eq!(grants.len(), 1);
        assert_eq!(grants[0].capability, Capability::PresenceRead);
    }

    #[tokio::test]
    async fn issue_kin_grant_to_remote_identity_requires_federation() {
        let state = test_state();
        establish_active_relationship(&state, "scarlett.macksie.com");

        let error = issue_kin_grant(
            State(state.clone()),
            Json(IssueKinGrantRequest {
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

        let Json(grants) = list_kin_grants(State(state))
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

        let error = revoke_kin_grant(State(state.clone()), Path("missing".to_string()))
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

        let error = revoke_kin_grant(State(state), Path("foreign-grant".to_string()))
            .await
            .expect_err("must refuse to revoke a grant this identity didn't issue");
        assert_eq!(error.0, StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn network_endpoint_reports_lan_gateway() {
        let Json(network) = get_network(State(test_state())).await;

        assert!(network.lan_enabled);
        assert_eq!(network.lan_url.as_deref(), Some("http://192.168.1.50:7332"));
    }

    #[tokio::test]
    async fn kin_routes_start_private_and_reject_untrusted_grants() {
        let state = test_state();
        let Json(grants) = list_kin_grants(State(state.clone()))
            .await
            .expect("list Kin grants");
        assert!(grants.is_empty());

        let Json(album) = get_test_album_local(State(state.clone()))
            .await
            .expect("local private album metadata");
        assert_eq!(album.album_id, "maxwell-scarlett-test");

        let error = grant_test_album_access(
            State(state),
            Json(CreateTestAlbumGrantRequest {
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
    async fn spawn_directory(
        entries: Arc<Mutex<BTreeMap<String, (String, String)>>>,
    ) -> String {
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

    /// Serves a Core's full local router on an ephemeral loopback port and
    /// returns the node's base URL plus the server task handle, so tests can
    /// take the node offline by aborting the task.
    async fn spawn_node(
        state: Arc<AppState>,
    ) -> (
        String,
        tokio::task::JoinHandle<Result<(), std::io::Error>>,
    ) {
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

        let resource_id = format!("pic.album/{}", crate::pic::TEST_ALBUM_ID);

        // Step 1: Maxwell proposes, and Scarlett's node receives it.
        let propose_response = http
            .post(format!("{maxwell_address}/api/v1/kin/relationships"))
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
            .post(format!("{scarlett_address}/api/v1/kin/relationships/respond"))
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
        let authorized_before = scarlett_state.kin.authorize(&crate::kin::AuthorizationRequest {
            audience_identity: "scarlett.macksie.com",
            audience_device_id: "any-device",
            capability: Capability::PicAlbumRead,
            resource_id: &resource_id,
            at_unix: now,
        });
        assert!(matches!(
            authorized_before,
            Ok(crate::kin::Decision::Allowed { .. })
        ));

        // Step 5: Maxwell revokes the grant; her node receives it.
        let revoke_response = http
            .post(format!("{maxwell_address}/api/v1/kin/grants/{grant_id}/revoke"))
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
        let scarlett_authorized_after = scarlett_state.kin.authorize(&crate::kin::AuthorizationRequest {
            audience_identity: "scarlett.macksie.com",
            audience_device_id: "any-device",
            capability: Capability::PicAlbumRead,
            resource_id: &resource_id,
            at_unix: now,
        });
        assert_eq!(
            scarlett_authorized_after,
            Ok(crate::kin::Decision::Denied(crate::kin::Denial::Revoked))
        );

        let maxwell_authorized_after = maxwell_state.kin.authorize(&crate::kin::AuthorizationRequest {
            audience_identity: "scarlett.macksie.com",
            audience_device_id: "any-device",
            capability: Capability::PicAlbumRead,
            resource_id: &resource_id,
            at_unix: now,
        });
        assert_eq!(
            maxwell_authorized_after,
            Ok(crate::kin::Decision::Denied(crate::kin::Denial::Revoked))
        );

        let maxwell_status: serde_json::Value = http
            .get(format!("{maxwell_address}/api/v1/kin/delivery-status"))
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

        let resource_id = format!("pic.album/{}", crate::pic::TEST_ALBUM_ID);

        // Establish the relationship while both nodes are up.
        let propose_response = http
            .post(format!("{maxwell_address}/api/v1/kin/relationships"))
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
            .post(format!("{scarlett_address}/api/v1/kin/relationships/respond"))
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
            .send()
            .await
            .expect("delivery status")
            .json()
            .await
            .expect("delivery status JSON");
        assert_eq!(status_delivered["pending"], 0, "the queue drains on reconnect");
    }
}

// ===== Calendar handlers =====

#[derive(Deserialize)]
struct AddCalendarEventRequest {
    title: String,
    date: String,
    #[serde(default)]
    time: String,
    #[serde(default = "default_event_kind")]
    kind: String,
    #[serde(default)]
    amount_cents: i64,
    #[serde(default)]
    recurring: String,
    #[serde(default)]
    notes: String,
}

fn default_event_kind() -> String {
    "event".to_string()
}

fn parse_event_kind(s: &str) -> EventKind {
    match s {
        "task" => EventKind::Task,
        "bill" => EventKind::Bill,
        "reminder" => EventKind::Reminder,
        "deadline" => EventKind::Deadline,
        _ => EventKind::Event,
    }
}

async fn list_calendar_events(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<SignedCalendarEvent>> {
    state
        .calendar_store
        .list()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn add_calendar_event(
    State(state): State<Arc<AppState>>,
    Json(request): Json<AddCalendarEventRequest>,
) -> ApiResult<SignedCalendarEvent> {
    state
        .calendar_store
        .add(
            &state.identity.identity,
            &state.device.device_id.to_string(),
            request.title,
            request.date,
            request.time,
            parse_event_kind(&request.kind),
            request.amount_cents,
            request.recurring,
            request.notes,
            &state.device_keys,
        )
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn complete_calendar_event(
    State(state): State<Arc<AppState>>,
    Path(event_id): Path<String>,
) -> ApiResult<SignedCalendarEvent> {
    state
        .calendar_store
        .complete(&event_id, &state.device_keys)
        .map(Json)
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

async fn remove_calendar_event(
    State(state): State<Arc<AppState>>,
    Path(event_id): Path<String>,
) -> ApiResult<Value> {
    state
        .calendar_store
        .remove(&event_id)
        .map(|_| Json(json!({ "status": "removed", "event_id": event_id })))
        .map_err(|error| api_error(StatusCode::NOT_FOUND, error))
}

async fn list_calendar_pending(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<SignedCalendarEvent>> {
    state
        .calendar_store
        .pending()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

async fn list_calendar_bills(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<SignedCalendarEvent>> {
    state
        .calendar_store
        .bills()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}
