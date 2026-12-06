use crate::ratelimit::{RateLimitConfig, RateLimiter};
use crate::registry::{DeviceListRequest, Directory, DirectoryEntry, DirectoryRegistration};
use axum::{
    Json, Router,
    extract::{ConnectInfo, DefaultBodyLimit, Path, Request, State},
    http::{Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use hyper_util::{
    rt::{TokioExecutor, TokioIo},
    server::conn::auto::Builder as ConnectionBuilder,
    service::TowerToHyperService,
};
use serde_json::{Value, json};
use std::{
    net::SocketAddr,
    sync::Arc,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{net::TcpListener, task::JoinSet};
use tokio_rustls::TlsAcceptor;

type ApiError = (StatusCode, Json<Value>);
type ApiResult<T> = Result<Json<T>, ApiError>;

#[derive(Clone)]
struct AppState {
    directory: Arc<Directory>,
    limiter: Arc<RateLimiter>,
}

pub async fn run(
    directory: Directory,
    listen_address: String,
    listen_port: u16,
    tls: Option<crate::tls::DirectoryTls>,
) -> Result<(), String> {
    let address = format!("{listen_address}:{listen_port}");
    let state = Arc::new(AppState {
        directory: Arc::new(directory),
        limiter: Arc::new(RateLimiter::new(RateLimitConfig::from_env())),
    });

    let listener = TcpListener::bind(&address)
        .await
        .map_err(|error| format!("Could not listen on {address}: {error}"))?;

    println!("Macksie Directory {}", env!("CARGO_PKG_VERSION"));
    let scheme = if tls.is_some() { "https" } else { "http" };
    println!("Listening on {scheme}://{address}");
    if tls.is_none() {
        // Core refuses a plain-HTTP directory_url, so a Directory served
        // without TLS is unusable by any current node unless something in
        // front of it terminates TLS. Say so at startup rather than letting
        // it present later as an opaque connection failure.
        println!(
            "  no TLS configured — set DIRECTORY_TLS_CERT_PATH and \
DIRECTORY_TLS_KEY_PATH, or terminate TLS in front of this process"
        );
    }

    let router = Router::new()
        .route("/api/v1/health", get(health))
        .route(
            "/api/v1/directory/{identity}",
            get(lookup_identity).put(register_identity),
        )
        .route(
            "/api/v1/directory/{identity}/devices",
            post(list_identity_devices),
        )
        .layer(DefaultBodyLimit::max(16 * 1024))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            rate_limit_and_log,
        ))
        .with_state(state);

    let Some(tls) = tls else {
        return axum::serve(
            listener,
            router.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .map_err(|error| format!("Macksie Directory failed: {error}"));
    };

    // Same shape as Core's LAN listener: accept, hand the stream to rustls,
    // then serve the router over the decrypted stream. One task per
    // connection, and a handshake failure drops that connection only rather
    // than taking the listener down.
    let acceptor = TlsAcceptor::from(tls.server_config);
    let mut connections = JoinSet::new();
    loop {
        let (stream, remote) = listener
            .accept()
            .await
            .map_err(|error| format!("Macksie Directory failed to accept: {error}"))?;
        let acceptor = acceptor.clone();
        let service = router.clone().layer(axum::Extension(ConnectInfo(remote)));
        connections.spawn(async move {
            let Ok(stream) = acceptor.accept(stream).await else {
                return;
            };
            let _ = ConnectionBuilder::new(TokioExecutor::new())
                .serve_connection_with_upgrades(
                    TokioIo::new(stream),
                    TowerToHyperService::new(service),
                )
                .await;
        });
    }
}

fn api_error(status: StatusCode, message: impl Into<String>) -> ApiError {
    (status, Json(json!({ "error": message.into() })))
}

/// Rate-limits Directory writes/reads per source IP and emits one access-log
/// line per request so operators can audit who is announcing and resolving.
async fn rate_limit_and_log(
    State(state): State<Arc<AppState>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    request: Request,
    next: Next,
) -> Response {
    let started = Instant::now();
    let ip = addr.ip().to_string();
    let method = request.method().clone();
    let path = request.uri().path().to_string();

    let outcome = if is_registration(&method, &path) {
        state.limiter.check_registration(&ip)
    } else if is_lookup(&method, &path) {
        state.limiter.check_lookup(&ip)
    } else {
        Ok(())
    };

    match outcome {
        Ok(()) => {
            let response = next.run(request).await;
            log_access(&ip, &method, &path, response.status(), started);
            response
        }
        Err(retry_after) => {
            let mut response = (
                StatusCode::TOO_MANY_REQUESTS,
                Json(json!({ "error": "rate limit exceeded" })),
            )
                .into_response();
            response.headers_mut().insert(
                "Retry-After",
                axum::http::HeaderValue::from_str(&retry_after.to_string())
                    .unwrap_or_else(|_| axum::http::HeaderValue::from_static("60")),
            );
            log_access(&ip, &method, &path, StatusCode::TOO_MANY_REQUESTS, started);
            response
        }
    }
}

fn is_registration(method: &Method, path: &str) -> bool {
    method == Method::PUT && path.starts_with("/api/v1/directory/")
}

fn is_lookup(method: &Method, path: &str) -> bool {
    (method == Method::GET && path.starts_with("/api/v1/directory/"))
        || (method == Method::POST
            && path.starts_with("/api/v1/directory/")
            && path.ends_with("/devices"))
}

fn log_access(ip: &str, method: &Method, path: &str, status: StatusCode, started: Instant) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or_default();

    println!(
        "{now} {ip} {method} {path} {} {}ms",
        status.as_u16(),
        started.elapsed().as_millis()
    );
}

async fn health() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "macksie-directory",
        "version": env!("CARGO_PKG_VERSION")
    }))
}

async fn register_identity(
    State(state): State<Arc<AppState>>,
    Path(identity): Path<String>,
    Json(mut request): Json<DirectoryRegistration>,
) -> ApiResult<DirectoryEntry> {
    if request.identity != identity {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "identity in the URL must match the identity in the request body",
        ));
    }

    request.identity = identity;

    state
        .directory
        .register(request)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

async fn lookup_identity(
    State(state): State<Arc<AppState>>,
    Path(identity): Path<String>,
) -> ApiResult<DirectoryEntry> {
    match state
        .directory
        .lookup(&identity)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
    {
        Some(entry) => Ok(Json(entry)),
        None => Err(api_error(StatusCode::NOT_FOUND, "Unknown identity")),
    }
}

/// Every currently-registered device for an identity — used by a person's
/// own devices to find each other for multi-device sync.
async fn list_identity_devices(
    State(state): State<Arc<AppState>>,
    Path(identity): Path<String>,
    Json(request): Json<DeviceListRequest>,
) -> ApiResult<Vec<DirectoryEntry>> {
    if request.identity != identity {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "identity in the URL must match the identity in the request body",
        ));
    }
    state
        .directory
        .list_devices(&request)
        .map(Json)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_device_queries_are_rate_limited_as_lookups() {
        assert!(is_lookup(
            &Method::POST,
            "/api/v1/directory/maxwell.macksie.com/devices"
        ));
        assert!(is_lookup(
            &Method::GET,
            "/api/v1/directory/maxwell.macksie.com"
        ));
        assert!(!is_lookup(&Method::POST, "/api/v1/health"));
    }
}
