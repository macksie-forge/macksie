//! Bridge route handlers — HTTP endpoints for the Macksie Bridge protocol.
//!
//! All routes are mounted under `/api/v1/bridge/` on the local API.
//! Games authenticate via Bridge sessions; the Keep validates every
//! request against the session store and the device's signing key.

#![allow(dead_code)]

use crate::{
    bridge::{
        BeaconListRequest, BeaconServerEntry, BridgeEnvelope, BridgeError, BridgeGame,
        BridgeSessionStore, ChronicleEntry, ChroniclePublish, ChronicleReadRequest,
        GuildRecord, PortraitRecord, SanctuaryPolicy, SessionGrant,
        SessionRequest, TemporaryPartyRequest, TemporaryPartyResponse,
        PartyAction, PartyMemberStatus, TreasuryReceipt, TreasuryRequest,
        VaultFileRecord, VaultLoadRequest, VaultSaveRequest, VaultSaveResponse,
        VaultVisibility, SentinelReport, GuildReadRequest,
        BRIDGE_VERSION,
    },
    chronicle::{
        ChronicleEvent,
        ChronicleFilter,
        ChronicleVisibility as StoreVisibility,
    },
    files::Visibility as FileVisibility,
    server::{
        AppState,
        util::{ApiError, ApiResult, api_error, now_unix, trusted_device_public_key},
    },
};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::post,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::Deserialize;
use std::sync::Arc;

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/bridge/session", post(session_request))
        .route("/api/v1/bridge/portrait", post(portrait_read))
        .route("/api/v1/bridge/chronicle/publish", post(chronicle_publish))
        .route("/api/v1/bridge/chronicle/read", post(chronicle_read))
        .route("/api/v1/bridge/vault/save", post(vault_save))
        .route("/api/v1/bridge/vault/load", post(vault_load))
        .route("/api/v1/bridge/vault/gallery", post(vault_gallery))
        .route("/api/v1/bridge/guild/read", post(guild_read))
        .route(
            "/api/v1/bridge/guild/party/temporary",
            post(temporary_party),
        )
        .route("/api/v1/bridge/beacon/list", post(beacon_list))
        .route("/api/v1/bridge/sanctuary/policy", post(sanctuary_policy))
        .route("/api/v1/bridge/treasury/request", post(treasury_request))
        .route("/api/v1/bridge/sentinel/report", post(sentinel_report))
        .with_state(state)
}

// ---------------------------------------------------------------------------
// Session
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct SessionEnvelope {
    bridge_version: u32,
    game: BridgeGame,
    payload: SessionRequest,
}

async fn session_request(
    State(state): State<Arc<AppState>>,
    Json(envelope): Json<SessionEnvelope>,
) -> ApiResult<BridgeEnvelope<SessionGrant>> {
    if envelope.bridge_version != BRIDGE_VERSION {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            format!("unsupported bridge version: {}", envelope.bridge_version),
        ));
    }

    let request = &envelope.payload;

    // Verify the device is known (self or trusted device).
    let device_public_key = if request.device_id == state.device.device_id.to_string() {
        state.signing_public_key().await.map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    } else {
        trusted_device_public_key(&state, &request.device_id)?
    };

    // Verify the request signature.
    BridgeSessionStore::verify_session_request(request, &device_public_key).map_err(|e| {
        api_error(
            StatusCode::UNAUTHORIZED,
            format!("session request verification failed: {e}"),
        )
    })?;

    // Issue the session grant with standard capabilities.
    let capabilities = vec![
        "portrait.read".into(),
        "guild.read".into(),
        "guild.party.temporary".into(),
        "chronicle.publish".into(),
        "chronicle.read".into(),
        "vault.save".into(),
        "vault.load".into(),
        "beacon.list".into(),
        "sanctuary.policy".into(),
        "treasury.request".into(),
        "sentinel.report".into(),
    ];

    let (session_id, mut grant) = state.bridge_sessions.issue_session(
        request.identity.clone(),
        request.device_id.clone(),
        envelope.game.clone(),
        capabilities,
    );

    // Sign the grant with the Keep's device key.
    let grant_proof = serde_json::json!({
        "session_id": grant.session_id,
        "identity": grant.identity,
        "device_id": grant.device_id,
        "granted_capabilities": grant.granted_capabilities,
        "expires_at_unix": grant.expires_at_unix,
        "issued_at_unix": grant.issued_at_unix,
    });
    let grant_bytes =
        serde_json::to_vec(&grant_proof).map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    grant.keep_signature = state.sign_bytes(&grant_bytes).await.map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let response = BridgeEnvelope {
        bridge_version: BRIDGE_VERSION,
        message_type: "bridge/session/grant".into(),
        session_id: Some(session_id),
        game: envelope.game,
        issued_at_unix: now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
        payload: grant,
    };

    Ok(Json(response))
}

// ---------------------------------------------------------------------------
// Session-validated request helper
// ---------------------------------------------------------------------------

fn require_session(
    state: &AppState,
    session_id: Option<&str>,
    capability: &str,
) -> Result<crate::bridge::BridgeSession, ApiError> {
    let session_id = session_id.ok_or_else(|| {
        api_error(StatusCode::UNAUTHORIZED, "missing session_id")
    })?;

    state
        .bridge_sessions
        .validate_session(session_id, capability)
        .map_err(|e| match e {
            BridgeError::SessionNotFound | BridgeError::SessionExpired => {
                api_error(StatusCode::UNAUTHORIZED, e.to_string())
            }
            BridgeError::CapabilityDenied(_) => {
                api_error(StatusCode::FORBIDDEN, e.to_string())
            }
            _ => api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        })
}

// ---------------------------------------------------------------------------
// Portrait
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct PortraitEnvelope {
    bridge_version: u32,
    session_id: Option<String>,
    game: BridgeGame,
    payload: crate::bridge::PortraitReadRequest,
}

async fn portrait_read(
    State(state): State<Arc<AppState>>,
    Json(envelope): Json<PortraitEnvelope>,
) -> ApiResult<BridgeEnvelope<PortraitRecord>> {
    let _session = require_session(&state, envelope.session_id.as_deref(), "portrait.read")?;

    let identity = if envelope.payload.identity.is_empty() {
        state.identity.identity.clone()
    } else {
        envelope.payload.identity.clone()
    };

    let display_name = state.identity.display_name.clone();

    let avatar_hash = {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(identity.as_bytes());
        hex_encode(&hasher.finalize())
    };

    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let mut record = PortraitRecord {
        identity: identity.clone(),
        display_name,
        avatar_hash,
        crest_id: "crest-default".into(),
        pronouns: None,
        bio: None,
        updated_at_unix: now,
        keep_signature: String::new(),
    };

    let proof = serde_json::json!({
        "identity": record.identity,
        "display_name": record.display_name,
        "avatar_hash": record.avatar_hash,
        "crest_id": record.crest_id,
        "updated_at_unix": record.updated_at_unix,
    });
    let proof_bytes =
        serde_json::to_vec(&proof).map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    record.keep_signature = state.sign_bytes(&proof_bytes).await.map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let response = BridgeEnvelope {
        bridge_version: BRIDGE_VERSION,
        message_type: "bridge/portrait/record".into(),
        session_id: envelope.session_id,
        game: envelope.game,
        issued_at_unix: now,
        payload: record,
    };

    Ok(Json(response))
}

// ---------------------------------------------------------------------------
// Chronicle
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct ChroniclePublishEnvelope {
    bridge_version: u32,
    session_id: Option<String>,
    game: BridgeGame,
    payload: ChroniclePublish,
}

async fn chronicle_publish(
    State(state): State<Arc<AppState>>,
    Json(envelope): Json<ChroniclePublishEnvelope>,
) -> ApiResult<BridgeEnvelope<ChronicleEntry>> {
    let session = require_session(&state, envelope.session_id.as_deref(), "chronicle.publish")?;
    let publish = &envelope.payload;

    if publish.title.len() > 128 {
        return Err(api_error(StatusCode::BAD_REQUEST, "title exceeds 128 bytes"));
    }
    if let Some(ref desc) = publish.description {
        if desc.len() > 1024 {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "description exceeds 1024 bytes",
            ));
        }
    }
    if publish.tags.len() > 16 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "too many tags (max 16)",
        ));
    }

    // The publisher identity and device come from the authenticated
    // session, not from the game-supplied payload. This prevents a
    // compromised game client from publishing events under a different
    // identity.
    let publisher_identity = session.identity.clone();
    let publisher_device = session.device_id.clone();

    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    // Sign the event proof with the Keep's device key.
    let proof = serde_json::json!({
        "event_id": publish.event_id,
        "event_type": publish.event_type,
        "title": publish.title,
        "description": publish.description,
        "tags": publish.tags,
        "participants": publish.participants,
        "occurred_at_unix": publish.occurred_at_unix,
        "published_at_unix": now,
        "payload_hash": publish.payload_hash,
        "visibility": publish.visibility,
        "publisher_identity": publisher_identity,
        "publisher_device": publisher_device,
    });
    let proof_bytes =
        serde_json::to_vec(&proof).map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let keep_signature = state.sign_bytes(&proof_bytes).await
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let visibility = match publish.visibility {
        crate::bridge::ChronicleVisibility::Private => StoreVisibility::Private,
        crate::bridge::ChronicleVisibility::Friends => StoreVisibility::Friends,
        crate::bridge::ChronicleVisibility::Guild => StoreVisibility::Guild,
        crate::bridge::ChronicleVisibility::Public => StoreVisibility::Public,
    };

    let event = ChronicleEvent {
        event_id: publish.event_id.clone(),
        event_type: publish.event_type.clone(),
        title: publish.title.clone(),
        description: publish.description.clone(),
        tags: publish.tags.clone(),
        participants: publish.participants.clone(),
        occurred_at_unix: publish.occurred_at_unix,
        published_at_unix: now,
        publisher_identity,
        publisher_device,
        visibility,
        payload_hash: publish.payload_hash.clone(),
        keep_signature,
    };

    // Persist to disk. If this fails, the error propagates — we never
    // report success before the event is durable.
    let stored = state.chronicle.publish(event)
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, format!("chronicle persist: {e}")))?;

    // Convert back to Bridge wire format for the response.
    let entry = ChronicleEntry {
        event_id: stored.event_id,
        event_type: stored.event_type,
        title: stored.title,
        description: stored.description,
        tags: stored.tags,
        participants: stored.participants,
        occurred_at_unix: stored.occurred_at_unix,
        visibility: match stored.visibility {
            StoreVisibility::Private => crate::bridge::ChronicleVisibility::Private,
            StoreVisibility::Friends => crate::bridge::ChronicleVisibility::Friends,
            StoreVisibility::Guild => crate::bridge::ChronicleVisibility::Guild,
            StoreVisibility::Public => crate::bridge::ChronicleVisibility::Public,
        },
        keep_signature: stored.keep_signature,
    };

    let response = BridgeEnvelope {
        bridge_version: BRIDGE_VERSION,
        message_type: "bridge/chronicle/published".into(),
        session_id: envelope.session_id,
        game: envelope.game,
        issued_at_unix: now,
        payload: entry,
    };

    Ok(Json(response))
}

#[derive(Deserialize)]
struct ChronicleReadEnvelope {
    bridge_version: u32,
    session_id: Option<String>,
    game: BridgeGame,
    payload: ChronicleReadRequest,
}

async fn chronicle_read(
    State(state): State<Arc<AppState>>,
    Json(envelope): Json<ChronicleReadEnvelope>,
) -> ApiResult<BridgeEnvelope<Vec<ChronicleEntry>>> {
    let session = require_session(&state, envelope.session_id.as_deref(), "chronicle.read")?;
    if envelope.payload.identity != session.identity {
        return Err(api_error(StatusCode::FORBIDDEN, "Chronicle access is limited to the identity authenticated by this Bridge session"));
    }

    let filter = ChronicleFilter {
        event_type: envelope.payload.event_type.clone(),
        identity: Some(session.identity.clone()),
        since_unix: envelope.payload.since_unix,
        limit: envelope.payload.limit as usize,
    };

    let events = state.chronicle.events(&filter)
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, format!("chronicle read: {e}")))?;

    let entries: Vec<ChronicleEntry> = events
        .into_iter()
        .map(|e| ChronicleEntry {
            event_id: e.event_id,
            event_type: e.event_type,
            title: e.title,
            description: e.description,
            tags: e.tags,
            participants: e.participants,
            occurred_at_unix: e.occurred_at_unix,
            visibility: match e.visibility {
                StoreVisibility::Private => crate::bridge::ChronicleVisibility::Private,
                StoreVisibility::Friends => crate::bridge::ChronicleVisibility::Friends,
                StoreVisibility::Guild => crate::bridge::ChronicleVisibility::Guild,
                StoreVisibility::Public => crate::bridge::ChronicleVisibility::Public,
            },
            keep_signature: e.keep_signature,
        })
        .collect();

    let response = BridgeEnvelope {
        bridge_version: BRIDGE_VERSION,
        message_type: "bridge/chronicle/entries".into(),
        session_id: envelope.session_id,
        game: envelope.game,
        issued_at_unix: now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
        payload: entries,
    };

    Ok(Json(response))
}

// ---------------------------------------------------------------------------
// Vault
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct VaultSaveEnvelope {
    bridge_version: u32,
    session_id: Option<String>,
    game: BridgeGame,
    payload: VaultSaveRequest,
}

async fn vault_save(
    State(state): State<Arc<AppState>>,
    Json(envelope): Json<VaultSaveEnvelope>,
) -> ApiResult<BridgeEnvelope<VaultSaveResponse>> {
    let session = require_session(&state, envelope.session_id.as_deref(), "vault.save")?;
    let save = &envelope.payload;

    let content_bytes = STANDARD.decode(&save.content_base64).map_err(|_| {
        api_error(StatusCode::BAD_REQUEST, "invalid base64 content")
    })?;

    let expected_hash = format!(
        "sha256:{}",
        {
            use sha2::{Digest, Sha256};
            let mut hasher = Sha256::new();
            hasher.update(&content_bytes);
            hex_encode(&hasher.finalize())
        }
    );
    if save.content_hash != expected_hash {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "content hash mismatch",
        ));
    }

    if content_bytes.len() > 50 * 1024 * 1024 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "content exceeds 50 MB limit",
        ));
    }

    let visibility = match save.visibility {
        VaultVisibility::Private => FileVisibility::Private,
        VaultVisibility::Public => FileVisibility::Public,
    };

    let stored = state
        .files
        .save_gallery(
            save.file_name.clone(),
            save.content_type.clone(),
            &content_bytes,
            None,
            visibility,
            session.device_id.clone(),
            save.gallery_worthy,
        )
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, format!("vault save: {e}")))?;
    let file_id = stored.file_id;

    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let mut response_payload = VaultSaveResponse {
        file_id,
        content_hash: save.content_hash.clone(),
        uploaded_at_unix: now,
        keep_signature: String::new(),
    };

    let proof = serde_json::json!({
        "file_id": response_payload.file_id,
        "content_hash": response_payload.content_hash,
        "uploaded_at_unix": response_payload.uploaded_at_unix,
    });
    let proof_bytes =
        serde_json::to_vec(&proof).map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    response_payload.keep_signature = state.sign_bytes(&proof_bytes).await.map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let response = BridgeEnvelope {
        bridge_version: BRIDGE_VERSION,
        message_type: "bridge/vault/saved".into(),
        session_id: envelope.session_id,
        game: envelope.game,
        issued_at_unix: now,
        payload: response_payload,
    };

    Ok(Json(response))
}

#[derive(Deserialize)]
struct VaultLoadEnvelope {
    bridge_version: u32,
    session_id: Option<String>,
    game: BridgeGame,
    payload: VaultLoadRequest,
}

async fn vault_load(
    State(state): State<Arc<AppState>>,
    Json(envelope): Json<VaultLoadEnvelope>,
) -> ApiResult<BridgeEnvelope<Vec<VaultFileRecord>>> {
    let _session = require_session(&state, envelope.session_id.as_deref(), "vault.load")?;

    let stored_files = state
        .files
        .list()
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, format!("vault load: {e}")))?;

    let records: Vec<VaultFileRecord> = stored_files
        .into_iter()
        .take(envelope.payload.limit as usize)
        .map(|f| VaultFileRecord {
            file_id: f.file_id,
            file_name: f.file_name,
            content_type: f.content_type,
            size_bytes: f.size_bytes,
            visibility: match f.visibility {
                FileVisibility::Public => VaultVisibility::Public,
                FileVisibility::Private => VaultVisibility::Private,
            },
            gallery_worthy: f.gallery_worthy,
            uploaded_at_unix: f.uploaded_at_unix,
        })
        .collect();

    let response = BridgeEnvelope {
        bridge_version: BRIDGE_VERSION,
        message_type: "bridge/vault/files".into(),
        session_id: envelope.session_id,
        game: envelope.game,
        issued_at_unix: now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
        payload: records,
    };

    Ok(Json(response))
}

#[derive(Deserialize)]
struct VaultGalleryEnvelope {
    bridge_version: u32,
    session_id: Option<String>,
    game: BridgeGame,
    payload: crate::bridge::VaultGalleryRequest,
}

async fn vault_gallery(
    State(state): State<Arc<AppState>>,
    Json(envelope): Json<VaultGalleryEnvelope>,
) -> ApiResult<BridgeEnvelope<Vec<VaultFileRecord>>> {
    let _session = require_session(&state, envelope.session_id.as_deref(), "vault.load")?;

    let stored_files = state
        .files
        .list_gallery_worthy()
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, format!("vault gallery: {e}")))?;

    let records: Vec<VaultFileRecord> = stored_files
        .into_iter()
        .take(envelope.payload.limit as usize)
        .map(|f| VaultFileRecord {
            file_id: f.file_id,
            file_name: f.file_name,
            content_type: f.content_type,
            size_bytes: f.size_bytes,
            visibility: match f.visibility {
                FileVisibility::Public => VaultVisibility::Public,
                FileVisibility::Private => VaultVisibility::Private,
            },
            gallery_worthy: f.gallery_worthy,
            uploaded_at_unix: f.uploaded_at_unix,
        })
        .collect();

    let response = BridgeEnvelope {
        bridge_version: BRIDGE_VERSION,
        message_type: "bridge/vault/gallery".into(),
        session_id: envelope.session_id,
        game: envelope.game,
        issued_at_unix: now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
        payload: records,
    };

    Ok(Json(response))
}

// ---------------------------------------------------------------------------
// Guild
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct GuildReadEnvelope {
    bridge_version: u32,
    session_id: Option<String>,
    game: BridgeGame,
    payload: GuildReadRequest,
}

async fn guild_read(
    State(state): State<Arc<AppState>>,
    Json(envelope): Json<GuildReadEnvelope>,
) -> ApiResult<BridgeEnvelope<Vec<GuildRecord>>> {
    let _session = require_session(&state, envelope.session_id.as_deref(), "guild.read")?;

    let guilds = state
        .guild
        .guilds()
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, format!("guild read: {e}")))?;

    let records: Vec<GuildRecord> = guilds
        .into_iter()
        .map(|g| GuildRecord {
            guild_id: g.guild_id,
            name: g.name,
            purpose: g.purpose,
            role: "member".into(),
        })
        .collect();

    let response = BridgeEnvelope {
        bridge_version: BRIDGE_VERSION,
        message_type: "bridge/guild/records".into(),
        session_id: envelope.session_id,
        game: envelope.game,
        issued_at_unix: now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
        payload: records,
    };

    Ok(Json(response))
}

#[derive(Deserialize)]
struct TemporaryPartyEnvelope {
    bridge_version: u32,
    session_id: Option<String>,
    game: BridgeGame,
    payload: TemporaryPartyRequest,
}

async fn temporary_party(
    State(state): State<Arc<AppState>>,
    Json(envelope): Json<TemporaryPartyEnvelope>,
) -> ApiResult<BridgeEnvelope<TemporaryPartyResponse>> {
    let _session = require_session(
        &state,
        envelope.session_id.as_deref(),
        "guild.party.temporary",
    )?;
    let request = &envelope.payload;

    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let guild_party_id = format!(
        "guild-party-{}",
        uuid::Uuid::new_v4()
            .to_string()
            .split('-')
            .next()
            .unwrap_or("unknown")
    );

    let action_str = match request.action {
        PartyAction::Create => "created",
        PartyAction::Dissolve => "dissolved",
    };

    let members: Vec<PartyMemberStatus> = request
        .members
        .iter()
        .map(|m| PartyMemberStatus {
            identity: m.identity.clone(),
            device_id: m.device_id.clone(),
            accepted: true,
        })
        .collect();

    let mut response_payload = TemporaryPartyResponse {
        action: action_str.into(),
        party_id: request.party_id.clone(),
        guild_party_id,
        members,
        expires_at_unix: now + 7200,
        issued_at_unix: now,
        keep_signature: String::new(),
    };

    let proof = serde_json::json!({
        "action": response_payload.action,
        "party_id": response_payload.party_id,
        "guild_party_id": response_payload.guild_party_id,
        "expires_at_unix": response_payload.expires_at_unix,
        "issued_at_unix": response_payload.issued_at_unix,
    });
    let proof_bytes =
        serde_json::to_vec(&proof).map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    response_payload.keep_signature = state.sign_bytes(&proof_bytes).await.map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let response = BridgeEnvelope {
        bridge_version: BRIDGE_VERSION,
        message_type: "bridge/guild/party/temporary".into(),
        session_id: envelope.session_id,
        game: envelope.game,
        issued_at_unix: now,
        payload: response_payload,
    };

    Ok(Json(response))
}

// ---------------------------------------------------------------------------
// Beacon
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct BeaconListEnvelope {
    bridge_version: u32,
    session_id: Option<String>,
    game: BridgeGame,
    payload: BeaconListRequest,
}

async fn beacon_list(
    State(state): State<Arc<AppState>>,
    Json(envelope): Json<BeaconListEnvelope>,
) -> ApiResult<BridgeEnvelope<Vec<BeaconServerEntry>>> {
    let _session = require_session(&state, envelope.session_id.as_deref(), "beacon.list")?;

    let peers = state.mesh_peers.snapshot();
    let servers: Vec<BeaconServerEntry> = peers
        .into_iter()
        .map(|p| BeaconServerEntry {
            server_id: p.device_id,
            name: format!("{}'s server", p.identity),
            address: p.address,
            port: p.relay_port,
            player_count: 0,
            max_players: 32,
        })
        .collect();

    let response = BridgeEnvelope {
        bridge_version: BRIDGE_VERSION,
        message_type: "bridge/beacon/servers".into(),
        session_id: envelope.session_id,
        game: envelope.game,
        issued_at_unix: now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
        payload: servers,
    };

    Ok(Json(response))
}

// ---------------------------------------------------------------------------
// Sanctuary
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct SanctuaryPolicyEnvelope {
    bridge_version: u32,
    session_id: Option<String>,
    game: BridgeGame,
}

async fn sanctuary_policy(
    State(state): State<Arc<AppState>>,
    Json(envelope): Json<SanctuaryPolicyEnvelope>,
) -> ApiResult<BridgeEnvelope<SanctuaryPolicy>> {
    let session = require_session(
        &state,
        envelope.session_id.as_deref(),
        "sanctuary.policy",
    )?;

    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let mut policy = SanctuaryPolicy {
        public_voice: true,
        friend_voice: true,
        direct_messages: true,
        payments: true,
        public_servers: true,
        user_generated_scripts: true,
        keep_signature: String::new(),
    };

    let proof = serde_json::json!({
        "identity": session.identity,
        "public_voice": policy.public_voice,
        "friend_voice": policy.friend_voice,
        "direct_messages": policy.direct_messages,
        "payments": policy.payments,
        "public_servers": policy.public_servers,
        "user_generated_scripts": policy.user_generated_scripts,
    });
    let proof_bytes =
        serde_json::to_vec(&proof).map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    policy.keep_signature = state.sign_bytes(&proof_bytes).await.map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let response = BridgeEnvelope {
        bridge_version: BRIDGE_VERSION,
        message_type: "bridge/sanctuary/policy".into(),
        session_id: envelope.session_id,
        game: envelope.game,
        issued_at_unix: now,
        payload: policy,
    };

    Ok(Json(response))
}

// ---------------------------------------------------------------------------
// Treasury (stub — Lightning not yet connected)
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct TreasuryRequestEnvelope {
    bridge_version: u32,
    session_id: Option<String>,
    game: BridgeGame,
    payload: TreasuryRequest,
}

async fn treasury_request(
    State(state): State<Arc<AppState>>,
    Json(envelope): Json<TreasuryRequestEnvelope>,
) -> ApiResult<BridgeEnvelope<TreasuryReceipt>> {
    let _session = require_session(&state, envelope.session_id.as_deref(), "treasury.request")?;

    let now = now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let mut receipt = TreasuryReceipt {
        payment_id: uuid::Uuid::new_v4().to_string(),
        recipient_identity: envelope.payload.recipient_identity.clone(),
        amount_sats: envelope.payload.amount_sats,
        status: "pending".into(),
        issued_at_unix: now,
        keep_signature: String::new(),
    };

    let proof = serde_json::json!({
        "payment_id": receipt.payment_id,
        "recipient_identity": receipt.recipient_identity,
        "amount_sats": receipt.amount_sats,
        "status": receipt.status,
        "issued_at_unix": receipt.issued_at_unix,
    });
    let proof_bytes =
        serde_json::to_vec(&proof).map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    receipt.keep_signature = state.sign_bytes(&proof_bytes).await.map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let response = BridgeEnvelope {
        bridge_version: BRIDGE_VERSION,
        message_type: "bridge/treasury/receipt".into(),
        session_id: envelope.session_id,
        game: envelope.game,
        issued_at_unix: now,
        payload: receipt,
    };

    Ok(Json(response))
}

// ---------------------------------------------------------------------------
// Sentinel
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct SentinelReportEnvelope {
    bridge_version: u32,
    session_id: Option<String>,
    game: BridgeGame,
    payload: SentinelReport,
}

async fn sentinel_report(
    State(state): State<Arc<AppState>>,
    Json(envelope): Json<SentinelReportEnvelope>,
) -> ApiResult<BridgeEnvelope<serde_json::Value>> {
    let session = require_session(&state, envelope.session_id.as_deref(), "sentinel.report")?;
    let report = &envelope.payload;
    let received_at_unix = now_unix()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    let stored = state.sentinel.record_report(
        &session.identity,
        report.target_identity.clone(),
        format!("bridge:{:?}", envelope.game).to_lowercase(),
        None,
        report.reason.clone(),
        report.evidence.clone(),
        received_at_unix,
        &state.device_keys,
    ).map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    let response = BridgeEnvelope {
        bridge_version: BRIDGE_VERSION,
        message_type: "bridge/sentinel/acknowledged".into(),
        session_id: envelope.session_id,
        game: envelope.game,
        issued_at_unix: now_unix().map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?,
        payload: serde_json::json!({
            "status": "received",
            "report_id": stored.report_id,
            "stored_at_unix": stored.received_at_unix,
        }),
    };

    Ok(Json(response))
}
