use crate::server::AppState;
use crate::{
    glass::KinGlassReceipt,
    kin::{
        AuthorizationRequest, Capability, Grant, KIN_PROTOCOL_VERSION, RelationshipDecision,
        RelationshipEnding, RelationshipProposal, RelationshipRecord, RelationshipResponse,
        RelationshipState, Revocation,
    },
    outbox::{
        KinPullRequest, KinPullResponse, OutboxDeliveryStatus, OutboxEntry, OutboxEventKind,
        OutboxStatus, deliver_entry,
    },
    server::util::{ApiError, ApiResult, api_error, now_unix},
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

/// Kin routes: grants, revocations, relationships, the federated Kin event
/// inbox, and honest outbox delivery status. All reachable locally.
pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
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
        .route("/api/v1/federation/kin/pull", post(post_federated_kin_pull))
        .route("/api/v1/kin/delivery-status", get(get_kin_delivery_status))
        .route("/api/v1/kin/glass", post(issue_kin_glass_receipt))
        .route(
            "/api/v1/kin/grants",
            get(list_kin_grants).post(issue_kin_grant),
        )
        .route(
            "/api/v1/kin/grants/{grant_id}/revoke",
            post(revoke_kin_grant),
        )
        .route(
            "/api/v1/kin/grants/{grant_id}/revocation-status",
            get(get_revocation_status),
        )
        .route("/api/v1/kin/revocations", get(list_kin_revocations))
        .route(
            "/api/v1/kin/relationships",
            get(list_kin_relationships).post(propose_kin_relationship),
        )
        .route("/api/v1/kin/people", get(list_kin_people))
        .route(
            "/api/v1/kin/relationships/respond",
            post(respond_kin_relationship),
        )
        .route("/api/v1/kin/relationships/end", post(end_kin_relationship))
        .with_state(state)
}

#[derive(Deserialize)]
struct GlassRequest {
    audience_identity: String,
    audience_device_id: String,
    capability: Capability,
    resource_id: String,
}

/// Evaluates the live local Kin ledger and returns a signed, portable receipt.
/// The caller cannot select the evaluation time or claim a decision: both are
/// supplied by Core, and the receipt is bound to this device's signing key.
async fn issue_kin_glass_receipt(
    State(state): State<Arc<AppState>>,
    Json(input): Json<GlassRequest>,
) -> ApiResult<KinGlassReceipt> {
    let evaluated_at_unix =
        now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let request = AuthorizationRequest {
        audience_identity: &input.audience_identity,
        audience_device_id: &input.audience_device_id,
        capability: input.capability,
        resource_id: &input.resource_id,
        at_unix: evaluated_at_unix,
    };
    let decision = state
        .kin
        .authorize(&request)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let receipt = KinGlassReceipt::issue(
        &request,
        &decision,
        &state.identity.identity,
        &state.device.device_id.to_string(),
        &state.device_keys,
    )
    .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    Ok(Json(receipt))
}

/// The Kin event inbox reachable on the LAN listener: a peer's Core pushes
/// signed grants/revocations/proposals/responses/endings and pulls queued
/// events here. Each endpoint still verifies the peer's signature against
/// the Directory, so the LAN listener never trusts the wire.
pub fn lan_router(state: Arc<AppState>) -> Router {
    Router::new()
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
        .route("/api/v1/federation/kin/pull", post(post_federated_kin_pull))
        .with_state(state)
}

/// Receives a Kin grant signed by another identity's Core. The issuer's
/// signing key is resolved fresh from the Directory (never trusted from the
/// request body) — the same trust model [`post_federated_message`] uses for
/// message senders.
pub(crate) async fn post_federated_kin_grant(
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
pub(crate) async fn post_federated_kin_revocation(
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
async fn get_kin_delivery_status(
    State(state): State<Arc<AppState>>,
) -> ApiResult<OutboxDeliveryStatus> {
    state
        .outbox
        .delivery_status()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

pub(crate) async fn list_kin_grants(State(state): State<Arc<AppState>>) -> ApiResult<Vec<Grant>> {
    state
        .kin
        .grants()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

/// Lists every revocation this Core has accepted — its own and ones received
/// from other identities. This is the honest-state surface for "revoked for
/// future access": a grant row stays in the ledger (append-only, so prior
/// downloads are never erased), but its revocation id in this list means
/// future access is denied by [`KinStore::authorize`].
pub(crate) async fn list_kin_revocations(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Vec<Revocation>> {
    state
        .kin
        .revocations()
        .map(Json)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

#[derive(Debug, Deserialize)]
pub(crate) struct IssueKinGrantRequest {
    pub(crate) audience_identity: String,
    pub(crate) capability: Capability,
    pub(crate) resource_id: String,
    pub(crate) audience_device_id: Option<String>,
    #[serde(default)]
    pub(crate) constraints: BTreeMap<String, String>,
    pub(crate) ttl_seconds: Option<u64>,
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
        // The event stays queued and the caller is told "queued", not
        // "remote". The reason is logged rather than swallowed: a silent
        // failure here is indistinguishable from a peer that is merely
        // offline, which hid a stale Directory contract for two releases.
        Err(error) => {
            eprintln!(
                "Kin event {} to {audience_identity} stayed queued: {error}",
                entry.entry_id
            );
            Ok((entry, false))
        }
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
pub(crate) async fn issue_kin_grant(
    State(state): State<Arc<AppState>>,
    Json(request): Json<IssueKinGrantRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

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
    grant.signature = state
        .sign_bytes(
            &grant
                .proof_bytes()
                .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
        )
        .await
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    let public_key = state
        .signing_public_key()
        .await
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    state
        .kin
        .accept_grant_verified(grant.clone(), &public_key)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    if grant.audience_identity == state.identity.identity {
        return Ok(Json(json!({ "grant": grant, "delivered": "local" })));
    }

    let payload = serde_json::to_value(&grant).map_err(|error| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Could not serialize grant: {error}"),
        )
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
pub(crate) async fn revoke_kin_grant(
    State(state): State<Arc<AppState>>,
    Path(grant_id): Path<String>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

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
    revocation.signature = state
        .sign_bytes(
            &revocation
                .proof_bytes()
                .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
        )
        .await
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    let public_key = state
        .signing_public_key()
        .await
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    state
        .kin
        .accept_revocation_verified(revocation.clone(), &public_key)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    if audience_identity == state.identity.identity {
        return Ok(Json(
            json!({ "revocation": revocation, "delivered": "local" }),
        ));
    }

    let payload = serde_json::to_value(&revocation).map_err(|error| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Could not serialize revocation: {error}"),
        )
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

/// One person the Kin picker may offer, shaped for the picker face.
/// `identity` is exactly what the unchanged propose road takes as
/// `recipient_identity`; the face never types one again.
#[derive(Serialize)]
struct KinPerson {
    /// The person's name as this Core knows it (an account name, or
    /// the first label of a Kin-world identity). Accounts carry no
    /// separate display name, so this is also the display name.
    name: String,
    display_name: String,
    identity: String,
    /// True when the person holds an account on this Core.
    on_this_node: bool,
    /// The account's state on this Core ("active" / "pending"), or
    /// null for a Kin-world person with no account here.
    account_state: Option<String>,
    /// Who invited this person onto this Core, when they came by an
    /// invite; null otherwise. The invite tree is part of who is
    /// known here, never a recommendation.
    invited_by: Option<String>,
    /// The standing Kin relationship with this person, if any:
    /// "proposed" / "active" / "declined" / "ended", else null.
    relationship_state: Option<String>,
    /// The label on the standing relationship record, if any.
    relationship_label: Option<String>,
}

/// The people known to this node, for the Kin picker (founder fix
/// 2026-12-01: the "Propose a relationship" face stops asking for a
/// typed identity and offers people instead). The list is ONLY:
///
/// - the other accounts on this Core (which includes everyone the
///   node's people invited — the invite tree lives in the accounts
///   store, and each such person carries their `invited_by`), and
/// - the counterparties already standing in this Core's Kin world
///   (the relationships ledger, either side).
///
/// A person on this Core is addressed by the identity this Core's
/// own minting rule gives them: their account name under this node's
/// domain — the node's identity with its first label replaced, the
/// same shape `load_or_create_identity` mints (`<name>.macksie.com`
/// on a registered node, exactly the placeholder the old typed field
/// showed). There is NO discovery, NO recommendation and NO ranking:
/// the list is plain name order, and an empty list is an honest
/// answer — the face says "No one else is on this node yet" rather
/// than showing an empty box to type into.
async fn list_kin_people(State(state): State<Arc<AppState>>) -> ApiResult<Value> {
    let own_identity = state.identity.identity.clone();
    let relationships = state
        .kin
        .relationships()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

    let mut by_identity: BTreeMap<String, KinPerson> = BTreeMap::new();

    // The accounts on this Core, under this node's domain.
    if let Some((_, domain)) = own_identity.split_once('.') {
        for (name, account_state, _has_password) in state.accounts.list_accounts() {
            let identity = format!("{name}.{domain}");
            if identity == own_identity {
                continue; // the node's own person is not a proposal target
            }
            let invited_by = state.accounts.inviter_of(&name);
            by_identity.insert(
                identity.clone(),
                KinPerson {
                    display_name: name.clone(),
                    name,
                    identity,
                    on_this_node: true,
                    account_state: Some(account_state.to_string()),
                    invited_by,
                    relationship_state: None,
                    relationship_label: None,
                },
            );
        }
    }

    // The Kin world already standing: every counterparty on either
    // side of a relationship record, the node's own side excluded.
    for record in &relationships {
        let (other, label) = if record.party_a_identity == own_identity {
            (
                record.party_b_identity.clone(),
                record.party_b_label.clone(),
            )
        } else if record.party_b_identity == own_identity {
            (
                record.party_a_identity.clone(),
                record.party_a_label.clone(),
            )
        } else {
            continue; // a record between two other people is not ours to offer
        };
        if other == own_identity {
            continue;
        }
        let state_word = match record.state {
            RelationshipState::Proposed => "proposed",
            RelationshipState::Active => "active",
            RelationshipState::Declined => "declined",
            RelationshipState::Ended => "ended",
        }
        .to_string();
        match by_identity.get_mut(&other) {
            Some(person) => {
                person.relationship_state = Some(state_word);
                person.relationship_label = Some(label);
            }
            None => {
                let name = other.split('.').next().unwrap_or(&other).to_string();
                by_identity.insert(
                    other.clone(),
                    KinPerson {
                        display_name: if label.is_empty() {
                            name.clone()
                        } else {
                            label.clone()
                        },
                        name,
                        identity: other,
                        on_this_node: false,
                        account_state: None,
                        invited_by: None,
                        relationship_state: Some(state_word),
                        relationship_label: Some(label),
                    },
                );
            }
        }
    }

    let mut people: Vec<KinPerson> = by_identity.into_values().collect();
    people.sort_by(|a, b| {
        a.display_name
            .to_lowercase()
            .cmp(&b.display_name.to_lowercase())
            .then_with(|| a.identity.cmp(&b.identity))
    });

    Ok(Json(json!({
        "people": people,
        "words": "People on this node and people already in your Kin world. No one else is listed — Macksie has no discovery and no strangers here.",
    })))
}

async fn propose_kin_relationship(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ProposeRelationshipRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let mut proposal = RelationshipProposal {
        protocol_version: KIN_PROTOCOL_VERSION,
        relationship_id: uuid::Uuid::new_v4().to_string(),
        proposer_identity: state.identity.identity.clone(),
        recipient_identity: request.recipient_identity,
        proposer_label: request.proposer_label,
        proposed_at_unix: now,
        signature: "pending".to_string(),
    };
    proposal.signature = state
        .sign_bytes(
            &proposal
                .proof_bytes()
                .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
        )
        .await
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    let public_key = state
        .signing_public_key()
        .await
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    state
        .kin
        .accept_relationship_proposal_verified(proposal.clone(), &public_key)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;

    let recipient_identity = proposal.recipient_identity.clone();
    if recipient_identity == state.identity.identity {
        return Ok(Json(json!({ "proposal": proposal, "delivered": "local" })));
    }

    let payload = serde_json::to_value(&proposal).map_err(|error| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Could not serialize proposal: {error}"),
        )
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
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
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
    response.signature = state
        .sign_bytes(
            &response
                .proof_bytes()
                .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
        )
        .await
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    let public_key = state
        .signing_public_key()
        .await
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    state
        .kin
        .accept_relationship_response_verified(response.clone(), &public_key)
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

    let payload = serde_json::to_value(&response).map_err(|error| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Could not serialize response: {error}"),
        )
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
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let mut ending = RelationshipEnding {
        protocol_version: KIN_PROTOCOL_VERSION,
        relationship_id: request.relationship_id.clone(),
        ended_by_identity: state.identity.identity.clone(),
        ended_at_unix: now,
        signature: "pending".to_string(),
    };
    ending.signature = state
        .sign_bytes(
            &ending
                .proof_bytes()
                .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
        )
        .await
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

    let public_key = state
        .signing_public_key()
        .await
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    state
        .kin
        .accept_relationship_ending_verified(ending.clone(), &public_key)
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

    let payload = serde_json::to_value(&ending).map_err(|error| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Could not serialize ending: {error}"),
        )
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

// ===== Revocation status =====

#[derive(Serialize)]
struct RevocationStatusResponse {
    grant_id: String,
    revoked: bool,
    revocation_id: Option<String>,
    revoked_at_unix: Option<u64>,
    remote_delivery: Option<RevocationDeliveryStatus>,
    honest_warning: &'static str,
}

#[derive(Serialize)]
struct RevocationDeliveryStatus {
    status: String,
    delivered_at_unix: Option<u64>,
    audience_identity: String,
}

const HONEST_REVOCATION_WARNING: &str =
    "Revocation prevents future reads but cannot erase content already received.";

/// Returns the authoritative revocation state for a specific grant. The
/// response always includes `honest_warning` and never claims remote
/// delivery without proof — if we can't prove the audience received it,
/// we say "pending."
async fn get_revocation_status(
    State(state): State<Arc<AppState>>,
    Path(grant_id): Path<String>,
) -> ApiResult<RevocationStatusResponse> {
    // Find the grant
    let grants = state
        .kin
        .grants()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let grant = grants
        .iter()
        .find(|g| g.grant_id == grant_id)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "Unknown Kin grant"))?;

    // Check for a revocation
    let revocations = state
        .kin
        .revocations()
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let revocation = revocations.iter().find(|r| r.grant_id == grant_id);

    let revoked = revocation.is_some();
    let revocation_id = revocation.map(|r| r.revocation_id.clone());
    let revoked_at_unix = revocation.map(|r| r.revoked_at_unix);

    // Check outbox delivery status for the audience identity
    let remote_delivery = if revoked {
        let entries = state
            .outbox
            .pending_for_audience(&grant.audience_identity, 0)
            .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;

        // Look for a delivered entry for this grant's revocation
        let delivered = entries.iter().find(|e| {
            e.kind == OutboxEventKind::Revocation
                && e.payload.get("grant_id").and_then(|v| v.as_str()) == Some(&grant_id)
                && e.status == OutboxStatus::Delivered
        });

        // Also check pending entries
        let pending = entries.iter().find(|e| {
            e.kind == OutboxEventKind::Revocation
                && e.payload.get("grant_id").and_then(|v| v.as_str()) == Some(&grant_id)
                && e.status == OutboxStatus::Pending
        });

        if let Some(entry) = delivered {
            Some(RevocationDeliveryStatus {
                status: "delivered".to_string(),
                delivered_at_unix: entry.delivered_at_unix,
                audience_identity: grant.audience_identity.clone(),
            })
        } else if pending.is_some() {
            Some(RevocationDeliveryStatus {
                status: "pending".to_string(),
                delivered_at_unix: None,
                audience_identity: grant.audience_identity.clone(),
            })
        } else if grant.audience_identity == state.identity.identity {
            // Self-grant, no remote delivery needed
            None
        } else {
            // Revoked but no outbox entry found — treat as pending (fail closed)
            Some(RevocationDeliveryStatus {
                status: "pending".to_string(),
                delivered_at_unix: None,
                audience_identity: grant.audience_identity.clone(),
            })
        }
    } else {
        None
    };

    Ok(Json(RevocationStatusResponse {
        grant_id,
        revoked,
        revocation_id,
        revoked_at_unix,
        remote_delivery,
        honest_warning: HONEST_REVOCATION_WARNING,
    }))
}
