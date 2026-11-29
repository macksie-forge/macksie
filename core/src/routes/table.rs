//! Round Table routes — the commons court (design:
//! `crate::table`). Local listener only, deliberately, like the
//! accounts door, the antechamber, and Talk: there is no
//! `lan_router` here.
//!
//! IDENTITY: every route takes the member from the accounts
//! session — the `Authorization: Bearer` access token, resolved
//! by `crate::accounts` — and the actor is always that member,
//! never a name in the body. A flag names only a Talk message;
//! a vote names only a case and a verdict; a mark names a
//! message and one of the Ten Marks; an appeal names a case.
//!
//! EXECUTION: the court's verdicts carry themselves out. The
//! moment a vote decides a case for removal, this module marks
//! the message removed in the Talk store — the words are
//! withheld from Talk listings from then on, and the record
//! itself stays, because the ledger's case holds its snapshot
//! and the world keeps what it judged. A keep verdict on a
//! quarantined (Hunt) case, and an appeal's restore verdict,
//! carry themselves out the other way: the words are restored.
//! No other hand touches the message.
//!
//! THE HUNT'S NOTIFICATION: the moment a Hunt case stands —
//! opened or escalated — the founders are told, two ways, both
//! content-free about the words: a knock on each founder's
//! wake topic (`hunt:<case>`, see `crate::wake`), and a notice
//! in their Talk stream spoken by the Table itself (see
//! `crate::messages::TABLE_SENDER`). Neither carries the
//! words, the author, or the category; the case waits in the
//! ledger, behind the founder's own session.
//!
//! These paths are exempt from the node bearer <redacted> (see
//! `is_auth_exempt` in `server.rs`) for the same reason the Talk
//! paths are: the member's own access token is the credential,
//! and it is checked in every handler below. The paths are
//! exact — `/api/v1/table` and its action paths — and
//! anything longer stays behind the dashboard token,
//! fail-closed, so the door relay adds no surface of its own.

use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use crate::table::{AppealVerdict, Case, CaseKind, HuntCategory, Mark, Verdict};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/table", get(table_state))
        .route("/api/v1/table/seat", post(set_seat))
        .route("/api/v1/table/flag", post(flag_message))
        .route("/api/v1/table/vote", post(cast_vote))
        .route("/api/v1/table/mark", post(mark_message))
        .route("/api/v1/table/appeal", post(appeal_case))
        .route("/api/v1/table/appeal/vote", post(cast_appeal_vote))
        .route("/api/v1/table/conduct", post(bring_conduct))
        .route("/api/v1/table/knock", post(knock))
        .with_state(state)
}

/// The member behind the presented access token — the same
/// resolution Talk performs. One vague 401 for every failure,
/// matching the accounts door: these routes must not become an
/// oracle for which tokens or names are real.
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

/// The Table as the asking member sees it: whether they sit,
/// who sits, every case, the whole public ledger, and the
/// marks standing on the world's words. The cases are
/// ordered for reading — an open Hunt case stands at the
/// top, then the open ordinary cases, then the decided —
/// while the record itself keeps its own order.
async fn table_state(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let store_error = |error: String| api_error(StatusCode::INTERNAL_SERVER_ERROR, error);
    let mut cases = state.table.cases().map_err(store_error)?;
    cases.sort_by_key(|case| {
        use crate::table::{CaseKind, CaseStatus};
        match (case.status, case.kind) {
            (CaseStatus::Open, CaseKind::Hunt) => 0,
            (CaseStatus::Open, _) => 1,
            _ => 2,
        }
    });
    Ok(Json(json!({
        "member": member,
        "seated": state.table.is_seated(&member).map_err(store_error)?,
        "seats": state.table.seats().map_err(store_error)?,
        "cases": cases,
        "ledger": state.table.ledger().map_err(store_error)?,
        "marks": state.table.marks_view(&member).map_err(store_error)?,
    })))
}

#[derive(Deserialize)]
struct SeatRequest {
    sit: bool,
}

/// Take a seat at the Table, or leave it. Voluntary both ways.
async fn set_seat(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<SeatRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let seats = state
        .table
        .set_seat(&member, request.sit)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(json!({
        "member": member,
        "seated": request.sit,
        "seats": seats,
    })))
}

#[derive(Deserialize)]
struct FlagRequest {
    message_id: u64,
}

/// Bring one Talk message before the Table. The message must
/// exist — the Table judges words that were spoken — and its
/// author and words are snapshotted into the case here, so the
/// case stands even if the words are later removed. The flag
/// also stands as the flagger's 🚩 mark on the words.
async fn flag_message(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<FlagRequest>,
) -> ApiResult<Case> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let message = state
        .talk_messages
        .message_by_id(request.message_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(|| {
            api_error(
                StatusCode::BAD_REQUEST,
                "No message by that number — the Table judges words that were spoken",
            )
        })?;
    let case = state
        .table
        .flag(message.id, &message.from, &message.body, &member, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    // The 🚩 stands beside the case it opened. Best-effort:
    // the case is the court's fact; a mark that failed to
    // record must not un-open it.
    if let Err(error) = state.table.record_mark(&member, message.id, Mark::Flag, now) {
        eprintln!("table: the flag mark on message {} went unrecorded: {error}", message.id);
    }
    Ok(Json(case))
}

#[derive(Deserialize)]
struct VoteRequest {
    case_id: u64,
    verdict: String,
}

/// Speak a verdict on a case. The seat and the authorship
/// rules are refusals of standing, so they are answered before
/// the store is asked (the store enforces them again, where
/// the record lives). A deciding remove verdict is executed
/// here, at once: the Talk record is marked removed. A
/// deciding keep verdict on a quarantined Hunt case is
/// executed the other way: the review has reversed the
/// quarantine, and the words are restored.
async fn cast_vote(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<VoteRequest>,
) -> ApiResult<Case> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let verdict = match request.verdict.trim().to_lowercase().as_str() {
        "keep" => Verdict::Keep,
        "remove" => Verdict::Remove,
        _ => {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "A verdict is spoken as 'keep' or 'remove'",
            ))
        }
    };
    let case = state
        .table
        .case(request.case_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "No case by that number"))?;
    let seated = state
        .table
        .is_seated(&member)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if !seated {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only the seated may judge — take your seat at the Table first",
        ));
    }
    if case.from == member {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Your own words are before the Table — you do not judge them",
        ));
    }
    let outcome = state
        .table
        .vote(request.case_id, &member, verdict, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    match outcome.decided {
        Some(Verdict::Remove) if outcome.case.kind.is_conduct() => {
            // A conduct verdict executes on the member's
            // account record, never on Talk words (there are
            // none: the case's message_id is 0). Warning →
            // the warning stands on the record; demotion →
            // the mask is set; restoration → the mask lifts.
            execute_conduct(&state, &outcome.case, now)?;
        }
        Some(Verdict::Remove) => {
            // The verdict carries itself out: the words are
            // withheld from Talk from this moment, and the record
            // stays — the ledger needs what it judged.
            state
                .talk_messages
                .mark_removed(outcome.case.message_id)
                .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
        }
        Some(Verdict::Keep) if outcome.case.quarantined => {
            // The Hunt's review has spoken: the quarantine is
            // reversed and the words stand again.
            state
                .talk_messages
                .mark_restored(outcome.case.message_id)
                .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
        }
        _ => {}
    }
    Ok(Json(outcome.case))
}

#[derive(Deserialize)]
struct MarkRequest {
    message_id: u64,
    mark: String,
    /// The Hunt's lane, when the mark is 🔥 Quarantine:
    /// child_safety (the default), imminent_violence, or
    /// clearly_illegal.
    #[serde(default)]
    category: Option<String>,
}

/// Set one of the Ten Marks on a Talk message (§16.3). Most
/// marks are arithmetic — counted, shown, and (for Sink,
/// Protect, Witness) folding or unfolding the words in
/// listings. Three are more:
///
/// - 🚩 Flag opens the message's case, or attaches to the
///   one already open; the answer carries the case.
/// - 🔥 Quarantine calls the Hunt: a Hunt case opens (or an
///   open ordinary case is taken up), sealed; in a
///   duty-holder's hand the words are quarantined at once;
///   the founders are told. The Hunt, once called on words
///   with a case standing, is not uncalled by marking again —
///   only a panel reverses it.
/// - 🔄 Appeal is a signal only; the appeal itself is the
///   author's own act (`/api/v1/table/appeal`).
///
/// Placing any other mark the member already holds withdraws
/// it. The answer carries the whole count as it now stands.
async fn mark_message(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<MarkRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let mark = Mark::parse(&request.mark).ok_or_else(|| {
        api_error(
            StatusCode::BAD_REQUEST,
            "A mark is one of the ten: rise, sink, witness, protect, flag, dispute, appeal, validate, quarantine, redeem",
        )
    })?;
    let message = state
        .talk_messages
        .message_by_id(request.message_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(|| {
            api_error(
                StatusCode::BAD_REQUEST,
                "No message by that number — the Table judges words that were spoken",
            )
        })?;

    let mut case_json = Value::Null;
    let outcome = match mark {
        Mark::Flag => {
            // Attach to the case already open, or open it.
            let open = state
                .table
                .cases()
                .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
                .into_iter()
                .find(|case| {
                    case.message_id == message.id
                        && case.status == crate::table::CaseStatus::Open
                });
            let case = match open {
                Some(case) => case,
                None => state
                    .table
                    .flag(message.id, &message.from, &message.body, &member, now)
                    .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
            };
            case_json = json!(case);
            state
                .table
                .record_mark(&member, message.id, Mark::Flag, now)
                .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?
        }
        Mark::Quarantine => {
            let category = match request.category.as_deref() {
                None => HuntCategory::ChildSafety,
                Some(value) => HuntCategory::parse(value).ok_or_else(|| {
                    api_error(
                        StatusCode::BAD_REQUEST,
                        "The Hunt rides in three lanes: child_safety, imminent_violence, clearly_illegal",
                    )
                })?,
            };
            // A Hunt case already standing on these words is
            // the whole answer: the mark is recorded, nothing
            // is called twice, and nothing is uncalled.
            let standing = state
                .table
                .cases()
                .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
                .into_iter()
                .find(|case| {
                    case.message_id == message.id
                        && case.status == crate::table::CaseStatus::Open
                        && case.kind == crate::table::CaseKind::Hunt
                });
            let outcome = match standing {
                Some(case) => {
                    case_json = json!(case);
                    state
                        .table
                        .record_mark(&member, message.id, Mark::Quarantine, now)
                        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?
                }
                None => {
                    let duty = state.accounts.hunt_duty(&member);
                    let hunt = state
                        .table
                        .hunt_flag(
                            message.id,
                            &message.from,
                            &message.body,
                            &member,
                            category,
                            duty,
                            now,
                        )
                        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
                    if hunt.quarantined_now {
                        state
                            .talk_messages
                            .mark_quarantined(message.id)
                            .map_err(|error| {
                                api_error(StatusCode::INTERNAL_SERVER_ERROR, error)
                            })?;
                    }
                    case_json = json!(hunt.case);
                    let outcome = state
                        .table
                        .record_mark(&member, message.id, Mark::Quarantine, now)
                        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
                    notify_founders_of_hunt(&state, &member, &hunt.case, now);
                    outcome
                }
            };
            outcome
        }
        _ => state
            .table
            .apply_mark(&member, message.id, mark, now)
            .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
    };
    Ok(Json(json!({
        "message_id": message.id,
        "mark": mark.as_str(),
        "placed": outcome.placed,
        "counts": outcome.counts,
        "collapsed": outcome.collapsed,
        "case": case_json,
    })))
}

/// Tell the founders the Hunt rides: a notice in each
/// founder's Talk stream from the Table itself, and a
/// content-free knock on their wake topic. The actor is not
/// told about their own act. A founder with no wake secret
/// yet simply has no topic to knock on — the notice in Talk
/// still lands, and the case waits in the ledger.
fn notify_founders_of_hunt(state: &AppState, actor: &str, case: &Case, now: u64) {
    for founder in state.accounts.founding_members() {
        if founder == actor {
            continue;
        }
        let notice = format!(
            "🔥 The Hunt rides. Case {} stands at the top of the ledger.",
            case.id
        );
        if let Err(error) = state.talk_messages.send_system_notice(&founder, &notice, now) {
            eprintln!("table: the Hunt notice to {founder} went unwritten: {error}");
        }
        if state.wake.enabled() {
            if let Some(secret) = state.accounts.wake_secret(&founder) {
                let wake = state.wake.clone();
                let http = state.http.clone();
                let topic = crate::wake::topic_for_secret(&secret);
                let payload = crate::wake::hunt_payload(case.id);
                tokio::spawn(async move {
                    wake.publish_payload(&http, &topic, &payload).await;
                });
            }
        }
    }
}

#[derive(Deserialize)]
struct AppealRequest {
    case_id: u64,
}

/// Appeal a removal: the author's right, once. The store
/// keeps the rules (removed words only, the author only,
/// once only); the standing refusal — another member
/// reaching for the author's right — is answered here.
async fn appeal_case(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<AppealRequest>,
) -> ApiResult<Case> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let case = state
        .table
        .case(request.case_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "No case by that number"))?;
    if case.from != member {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "The appeal is the author's to speak",
        ));
    }
    let case = state
        .table
        .appeal(request.case_id, &member, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(case))
}

#[derive(Deserialize)]
struct AppealVoteRequest {
    case_id: u64,
    verdict: String,
}

/// Speak a verdict on an appeal: restore, or uphold. The
/// seat and authorship refusals mirror the case court's; a
/// deciding restore verdict is executed here, at once: the
/// words stand in Talk again.
async fn cast_appeal_vote(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<AppealVoteRequest>,
) -> ApiResult<Case> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let verdict = match request.verdict.trim().to_lowercase().as_str() {
        "restore" => AppealVerdict::Restore,
        "uphold" => AppealVerdict::Uphold,
        _ => {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "An appeal verdict is spoken as 'restore' or 'uphold'",
            ))
        }
    };
    let case = state
        .table
        .case(request.case_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "No case by that number"))?;
    let seated = state
        .table
        .is_seated(&member)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    if !seated {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only the seated may judge — take your seat at the Table first",
        ));
    }
    if case.from == member {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Your own words are before the Table — you do not judge them",
        ));
    }
    let outcome = state
        .table
        .appeal_vote(request.case_id, &member, verdict, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    if outcome.decided == Some(AppealVerdict::Restore) {
        match outcome.case.kind {
            // An appeal's Restore on a conduct case lifts the
            // sentence from the account record: the warning is
            // cleared, the mask is lifted. Talk is never
            // touched — a conduct case holds no words.
            CaseKind::Warning => {
                state
                    .accounts
                    .clear_warning(&outcome.case.from, now)
                    .map_err(fail_account)?;
            }
            CaseKind::Demotion => {
                state
                    .accounts
                    .clear_demotion(&outcome.case.from, now)
                    .map_err(fail_account)?;
            }
            CaseKind::Restoration => {
                // A restoration case's own appeal: the mask
                // was lifted by the verdict under appeal, and
                // the standing appeal road does not re-set it —
                // a fresh demotion case is the road back, with
                // its citations. Nothing executes here.
            }
            _ => {
                state
                    .talk_messages
                    .mark_restored(outcome.case.message_id)
                    .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
            }
        }
    }
    Ok(Json(outcome.case))
}

/// Carry a decided conduct verdict out on the subject's
/// account record. The subject is the case's `from` — a
/// conduct case judges a member, and the member is who the
/// sentence lands on.
fn execute_conduct(state: &AppState, case: &Case, now: u64) -> Result<(), ApiError> {
    match case.kind {
        CaseKind::Warning => state
            .accounts
            .set_warning(&case.from, case.id, now)
            .map_err(fail_account),
        CaseKind::Demotion => {
            // The warning this demotion stands on: the cited
            // case of the warning kind, named in the record so
            // the member's own face shows the whole road.
            let warning_case_id = case
                .cited
                .iter()
                .copied()
                .find(|cited| {
                    state
                        .table
                        .case(*cited)
                        .map(|found| {
                            found.map(|found| found.kind == CaseKind::Warning).unwrap_or(false)
                        })
                        .unwrap_or(false)
                })
                .unwrap_or(0);
            state
                .accounts
                .set_demotion(&case.from, case.id, warning_case_id, now)
                .map_err(fail_account)
        }
        CaseKind::Restoration => state
            .accounts
            .clear_demotion(&case.from, now)
            .map_err(fail_account),
        _ => Ok(()),
    }
}

/// An accounts failure at a Table road: the record's own
/// refusals are the member's to read; a missing account is a
/// plain bad request, the rest is the server's.
fn fail_account(error: crate::accounts::AccountsError) -> ApiError {
    use crate::accounts::AccountsError;
    match error {
        AccountsError::Policy(message) => api_error(StatusCode::BAD_REQUEST, message),
        AccountsError::Rejected => {
            api_error(StatusCode::BAD_REQUEST, "No member stands under that name.")
        }
        AccountsError::Forbidden(message) => api_error(StatusCode::FORBIDDEN, message),
        _ => api_error(StatusCode::INTERNAL_SERVER_ERROR, "The record could not be written."),
    }
}

#[derive(Deserialize)]
struct ConductRequest {
    kind: String,
    subject: String,
    reason: String,
    #[serde(default)]
    cited: Vec<u64>,
}

/// Bring a conduct case (MODERATION.md §2.5): a warning or a
/// demotion, brought by any member against a member who
/// stands in the record. The store enforces the gates — the
/// pattern, the standing warning, the citations — and
/// refuses in plain words; this road only checks that the
/// subject is a member at all and hands the case to the
/// court. Restoration is not brought here: it is knocked
/// for, by the demoted member alone (`/api/v1/table/knock`).
async fn bring_conduct(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<ConductRequest>,
) -> ApiResult<Case> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let kind = match request.kind.trim().to_lowercase().as_str() {
        "warning" => CaseKind::Warning,
        "demotion" => CaseKind::Demotion,
        _ => {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "A conduct case is brought as 'warning' or 'demotion' — restoration is knocked for",
            ))
        }
    };
    let subject = request.subject.trim().to_lowercase();
    if !state.accounts.member_exists(&subject) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "No member stands under that name.",
        ));
    }
    let case = state
        .table
        .flag_conduct(kind, &subject, &request.reason, request.cited, &member, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(case))
}

#[derive(Deserialize)]
struct KnockRequest {
    words: String,
}

/// The demoted member's knock: their own words, opening the
/// restoration case that judges the demotion itself. The
/// caller is the subject — the session names them, and no
/// name travels in the body, so no one knocks for another.
async fn knock(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<KnockRequest>,
) -> ApiResult<Case> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let case = state
        .table
        .knock(&member, &request.words, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(case))
}
