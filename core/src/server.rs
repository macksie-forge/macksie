use crate::{
    config::CoreConfig,
    crypto::DeviceKeys,
    device::Device,
    error::AppResult,
    federation::{FederatedMessage, FederationClient, RelaySendRequest, verify_federated_message},
    files::{
        FileDownloadRequest, FileDownloadResponse, FileListRequest, FileStore, FileUploadRequest,
        StoredFile, Visibility, decode_base64, encode_base64,
    },
    identity::Identity,
    iptv::{CatalogRequest, Channel, fetch_catalog},
    message::{MessageStore, SignedMessageRequest, StoredMessage},
    pairing::{PairingApproval, PairingChallenge, PairingManager, PairingStart, TrustedDevice},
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
    net::{IpAddr, UdpSocket},
    sync::Arc,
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
    network: NetworkInfo,
    pub(crate) federation: Option<FederationClient>,
    pub(crate) sibling_cache: Arc<SiblingCache>,
    pub(crate) http: reqwest::Client,
}

#[derive(Clone, Debug, Serialize)]
struct NetworkInfo {
    local_url: String,
    lan_enabled: bool,
    lan_url: Option<String>,
    lan_port: u16,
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
    config: CoreConfig,
    federation: Option<FederationClient>,
    sibling_cache: Arc<SiblingCache>,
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
        network,
        federation,
        sibling_cache,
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

        let local_server =
            axum::serve(self.local_listener, build_local_router(self.state.clone()))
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
        .route("/api/v1/health", get(health))
        .route("/api/v1/identity", get(get_identity))
        .route("/api/v1/device", get(get_device))
        .route("/api/v1/network", get(get_network))
        .route("/api/v1/pairing/info", get(get_pairing_info))
        .route("/api/v1/pairing/start", post(start_pairing))
        .route(
            "/api/v1/pairing/challenge/{code}",
            get(get_pairing_challenge),
        )
        .route("/api/v1/pairing/approve", post(approve_pairing))
        .route("/api/v1/trusted-devices", get(get_trusted_devices))
        .route("/api/v1/messages", get(get_messages).post(post_message))
        .route(
            "/api/v1/federation/messages",
            post(post_federated_message),
        )
        .route("/api/v1/federation/send", post(post_federation_send))
        .route("/api/v1/sync/pull", post(post_sync_pull))
        .route("/api/v1/files", get(list_files_local).post(upload_file_local))
        .route("/api/v1/files/{file_id}/content", get(get_file_content))
        .route("/iptv", get(iptv_root))
        .route("/api/v1/iptv/catalog", post(iptv_catalog))
        .layer(DefaultBodyLimit::max(14 * 1024 * 1024))
        .with_state(state)
}

fn build_lan_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(lan_root))
        .route("/api/v1/health", get(health))
        .route("/api/v1/pairing/info", get(get_pairing_info))
        .route(
            "/api/v1/pairing/challenge/{code}",
            get(get_pairing_challenge),
        )
        .route("/api/v1/pairing/approve", post(approve_pairing))
        .route("/api/v1/messages", post(post_message))
        .route(
            "/api/v1/federation/messages",
            post(post_federated_message),
        )
        .route("/api/v1/federation/send", post(post_federation_send))
        .route("/api/v1/sync/pull", post(post_sync_pull))
        .route("/api/v1/files/list", post(list_files_signed))
        .route("/api/v1/files/upload", post(upload_file_signed))
        .route("/api/v1/files/download", post(download_file_signed))
        .route("/iptv", get(iptv_root))
        .route("/api/v1/iptv/catalog", post(iptv_catalog))
        .layer(DefaultBodyLimit::max(14 * 1024 * 1024))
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
            format!("This Core is {}, not {}", state.identity.identity, message.to_identity),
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
    let Some(federation) = &state.federation else {
        return Err(api_error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Federation is not configured on this Core",
        ));
    };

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

    federation
        .send(
            &state.identity.identity,
            &request.to_identity,
            &request.body,
            &state.device_keys,
        )
        .await
        .map_err(|error| api_error(StatusCode::BAD_GATEWAY, error))?;

    Ok(Json(json!({
        "sent": true,
        "to_identity": request.to_identity
    })))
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
            format!("This Core is {}, not {}", state.identity.identity, request.identity),
        ));
    }

    handle_pull(&request, &state.sibling_cache, &state.messages, &state.pairing)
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
    use uuid::Uuid;

    fn test_state() -> Arc<AppState> {
        test_state_with_federation(None)
    }

    fn test_state_with_federation(federation: Option<FederationClient>) -> Arc<AppState> {
        let suffix = Uuid::new_v4();

        Arc::new(AppState {
            identity: Identity {
                identity: "maxwell.macksie.com".to_string(),
                node_name: "megadesk".to_string(),
                display_name: "Maxwell".to_string(),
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
                "maxwell.macksie.com",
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
            network: NetworkInfo {
                local_url: "http://127.0.0.1:7331".to_string(),
                lan_enabled: true,
                lan_url: Some("http://192.168.1.50:7332".to_string()),
                lan_port: 7332,
            },
            federation,
            sibling_cache: Arc::new(SiblingCache::new(Uuid::nil().to_string())),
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

    #[tokio::test]
    async fn network_endpoint_reports_lan_gateway() {
        let Json(network) = get_network(State(test_state())).await;

        assert!(network.lan_enabled);
        assert_eq!(network.lan_url.as_deref(), Some("http://192.168.1.50:7332"));
    }
}
