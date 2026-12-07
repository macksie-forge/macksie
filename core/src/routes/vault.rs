//! The Vault sharing roads: the owner of this Core's Vault
//! shares one private item with one named member, that member
//! opens it, and the owner can take the share back.
//!
//! Every handler resolves the member from the accounts access
//! token (the Papers roads' `session_member` pattern) and acts
//! only as that member. The paths are registered auth-exempt in
//! the local router's fail-closed set, like the Papers roads:
//! the member token is the credential, checked in every handler.
//! Local listener only — no LAN road is added here.
//!
//! Who owns the Vault: this Core's Vault belongs to the member
//! this Core serves — the served member named in the Core
//! config (`backup_member_name`, e.g. `maxwell` on a node whose
//! identity still reads `knight.macksie.local`), falling back
//! to the first label of this Core's own identity when no
//! served member is named. Only that member may share, list
//! shares, or revoke. Anyone else asking
//! on the sharing side gets the same answer as a made-up item
//! id, so the roads never confirm an item exists to a
//! non-owner.
//!
//! The opening side is recipient-only: a member with a live
//! share opens the item through `GET /api/v1/vault/shared-with-me/{id}`
//! and the bytes come back decrypted through their own
//! recipient-wrapped key (see `FileStore::read_shared_with_member`).
//! A member without a share — including the owner, who has the
//! ordinary Vault roads for their own items — gets exactly the
//! nonexistent-id answer: same status, same body.
//!
//! Sharing never changes an item's visibility. A shared item
//! stays `Private`: it is not published, the Plaza never sees
//! it, and no other member's view changes.

use crate::files::FileDownloadResponse;
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/vault/files/{file_id}/share", post(share_file))
        .route("/api/v1/vault/files/{file_id}/shares", get(list_shares))
        .route(
            "/api/v1/vault/files/{file_id}/shares/{share_id}/revoke",
            post(revoke_share),
        )
        .route("/api/v1/vault/shared-with-me", get(shared_with_me))
        .route("/api/v1/vault/shared-with-me/{file_id}", get(open_shared))
        .with_state(state)
}

fn session_member(state: &AppState, headers: &HeaderMap, now: u64) -> Result<String, ApiError> {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    let (account_name, _family_id) = state
        .accounts
        .authenticate_access(token, now)
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "Name or word not accepted."))?;
    Ok(account_name)
}

fn now() -> Result<u64, ApiError> {
    now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

fn member(state: &AppState, headers: &HeaderMap) -> Result<(String, u64), ApiError> {
    let now = now()?;
    let member = session_member(state, headers, now)?;
    Ok((member, now))
}

/// The one answer the sharing and opening roads give whenever
/// the caller may not learn whether an item exists: the item
/// is not theirs to see.
fn no_such_item() -> ApiError {
    api_error(StatusCode::NOT_FOUND, "No such vault item.")
}

/// The Vault's owner on this Core: the served member named
/// in the Core config (`backup_member_name`, surfaced
/// through the Library's owner — the same definition the
/// sync layer uses, see `crate::sync::sync_owner_for`), or,
/// when none is named, the account named by the first label
/// of this Core's own identity.
fn vault_owner(state: &AppState) -> String {
    if let Some(owner) = state.library.shelf_owner() {
        return owner.to_string();
    }
    state
        .identity
        .identity
        .split('.')
        .next()
        .unwrap_or_default()
        .to_string()
}

/// The sharing side is owner-only. A non-owner gets the
/// no-oracle answer, exactly as if the item did not exist.
fn require_owner(state: &AppState, member: &str) -> Result<(), ApiError> {
    if member == vault_owner(state) {
        Ok(())
    } else {
        Err(no_such_item())
    }
}

fn share_view(
    file_id: &str,
    file_name: &str,
    wrap: &crate::vault_key_index::RecipientWrappedCek,
) -> Value {
    json!({
        "share_id": wrap.grant_id,
        "file_id": file_id,
        "file_name": file_name,
        "recipient": wrap.recipient_identity,
        "shared_at_unix": wrap.issued_at_unix,
    })
}

#[derive(Deserialize)]
struct ShareRequest {
    recipient: String,
}

/// Shares one of the owner's private Vault items with a named
/// member: the item's key is wrapped for that member and the
/// share is recorded. The item itself does not move and its
/// visibility does not change.
async fn share_file(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(file_id): Path<String>,
    Json(request): Json<ShareRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    require_owner(&state, &member)?;

    let recipient = request.recipient.trim().to_string();
    if recipient.is_empty() {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Name the member to share with.",
        ));
    }
    if recipient == member {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "This item is already yours — there is no one to share it with.",
        ));
    }
    if !state.accounts.member_exists(&recipient) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "There is no member with that name on this Core.",
        ));
    }

    // The label the wrap carries for the recipient's device:
    // their first live registered device when they have one,
    // their account otherwise. The wrap itself is keyed by the
    // recipient's exchange key, never by this label.
    let recipient_device_id = state
        .accounts
        .devices(&recipient)
        .into_iter()
        .find(|device| !device.revoked)
        .map(|device| device.id)
        .unwrap_or_else(|| format!("account:{recipient}"));

    let grant_id = uuid::Uuid::new_v4().to_string();
    let sender_private = *state.device_keys.exchange_private();
    let (metadata, wrap) = state
        .files
        .share_with_member(
            &file_id,
            &recipient,
            &recipient_device_id,
            &sender_private,
            &grant_id,
            now,
        )
        .map_err(|error| {
            if error == "Unknown file" {
                no_such_item()
            } else {
                api_error(StatusCode::BAD_REQUEST, error)
            }
        })?;

    Ok(Json(share_view(&file_id, &metadata.file_name, &wrap)))
}

/// The owner's list of who one item is shared with.
async fn list_shares(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(file_id): Path<String>,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    require_owner(&state, &member)?;

    let files = state
        .files
        .list()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let Some(metadata) = files.iter().find(|file| file.file_id == file_id) else {
        return Err(no_such_item());
    };

    let wraps = state.files.shares_for_file(&file_id);
    let shares: Vec<Value> = wraps
        .iter()
        .map(|wrap| share_view(&file_id, &metadata.file_name, wrap))
        .collect();
    Ok(Json(json!({ "file_id": file_id, "shares": shares })))
}

/// Takes one share back: the recipient's wrapped key is
/// removed, so the opening road closes for them. Other shares
/// on the same item stand.
async fn revoke_share(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((file_id, share_id)): Path<(String, String)>,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    require_owner(&state, &member)?;

    let revoked = state
        .files
        .revoke_share(&file_id, &share_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if !revoked {
        return Err(no_such_item());
    }
    Ok(Json(json!({
        "revoked": true,
        "share_id": share_id,
        "file_id": file_id,
    })))
}

/// The caller's own list of items shared with them: names and
/// facts, never contents. Contents come from the opening road.
async fn shared_with_me(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;

    let files = state
        .files
        .list()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let owner = vault_owner(&state);
    let items: Vec<Value> = state
        .files
        .shares_for_member(&member)
        .iter()
        .filter_map(|wrap| {
            files
                .iter()
                .find(|file| file.file_id == wrap.file_id)
                .map(|file| {
                    json!({
                        "file_id": file.file_id,
                        "file_name": file.file_name,
                        "content_type": file.content_type,
                        "size_bytes": file.size_bytes,
                        "shared_by": owner,
                        "share_id": wrap.grant_id,
                        "shared_at_unix": wrap.issued_at_unix,
                    })
                })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}

/// Opens one item shared with the caller. The plaintext comes
/// back through the caller's own recipient-wrapped key. Every
/// refusal — no share, no such item, no key — is the same
/// answer, so this road cannot be used to probe for items.
async fn open_shared(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(file_id): Path<String>,
) -> ApiResult<FileDownloadResponse> {
    let (member, _now) = member(&state, &headers)?;

    let sender_public = state.device_keys.exchange_public_key();
    let (metadata, bytes) = state
        .files
        .read_shared_with_member(&file_id, &member, &sender_public)
        .map_err(|_| no_such_item())?;

    Ok(Json(FileDownloadResponse {
        file_name: metadata.file_name,
        content_type: metadata.content_type,
        size_bytes: metadata.size_bytes,
        content_base64: crate::files::encode_base64(&bytes),
    }))
}
