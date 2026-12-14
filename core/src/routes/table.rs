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
//! THE HUNT'S SENTENCES (MODERATION.md §4): the Hunt's own
//! executions land on the author's account, not only on their
//! words. The moment a duty-holder's mark quarantines words,
//! the posting account stands frozen — it may read, and it may
//! appeal, but it may not speak on any speaking road in the
//! kingdom until the Table has reviewed the case. A panel's
//! keep verdict on the quarantined case lifts that freeze with
//! the words' restoration; a panel's remove verdict on a Hunt
//! case is the account judgment, and the author stands banned.
//! An appeal's restore verdict on a Hunt case lifts both the
//! ban and the freeze its case set, with the words.
//!
//! STATEMENTS, THE SEALED RECORD, AND THE CHECKLIST: a case's
//! two sides may each leave a statement on the record while it
//! is heard (`/api/v1/table/statement`). The Hunt's sealed
//! evidence record is read through
//! `/api/v1/table/hunt/record` — by its duty-holders and by
//! the panels the lot drew, and every reading is written into
//! the record's own access log — and its evidence checklist is
//! kept by duty-holders alone through
//! `/api/v1/table/hunt/checklist`.
//!
//! THE CENTRE (space 33, Heaven and Hell): this court's
//! verdicts land in three places. Keep CLEARS — the case is
//! stamped weighed-and-cleared, and held Ivy content a keep
//! decides is placed. Cast sends lawful-but-flagged words to
//! the Dark Side (`crate::darkside`): out of Talk's listings,
//! standing behind the shipped gates, marked red — the
//! execution is `execute_centre` below, in the same request
//! as the deciding vote. Remove on the ground of illegality
//! DESTROYS: the words are purged from their home store and
//! from the case's own snapshot, and out of the Dark Side if
//! they ever stood there — illegal content is never
//! relocated. The Hunt's removals keep the Hunt's own canon
//! instead: the sealed evidence is preserved (see
//! HUNT_REPORT_NOTE in `crate::table`), the author is banned,
//! and any copy of the words standing in the Dark Side is
//! purged whole.
//!
//! THE STATE ANSWER'S CLOCKS AND ACCOUNTING: the state answer
//! names the Hunt's duty roster, and every case in it carries
//! the clock that runs on it — the Hunt's 24-hour review on a
//! quarantined case, an appeal's 14 days, a verdict's 7 days —
//! with the moment it falls due and whether it stands overdue.
//! It also carries the court's accounting, counted from the
//! cases and the ledger: openings, verdicts, removals and
//! keeps, removals by their ground, the collapse arithmetic's
//! crossings, the Hunt's quarantines and escalations, and the
//! appeals opened, restored, and upheld.
//!
//! CHAPTERS (COMMONS-WORLD.md §5.3, Slice 3): a case may be
//! born into a place — the flag, conduct, knock, and Hunt
//! roads take an optional `place_id`, spoken by a member of
//! the place — and the court that hears it is read from the
//! place's chapter at every vote: the chapter's own bench
//! where a chapter sits (for a Hunt case, only where the
//! place seats its own duty-holders too), the founding Table
//! where the case was born in trust, was carried up, or its
//! chapter has fallen with no panel drawn. A drawn panel
//! finishes its case whatever the place does (§5.3). Appeals
//! are always the founding Table's, from every court. A
//! place's steward may carry its case up
//! (`/api/v1/table/carry`) — the carrying is written in the
//! ledger, and the state answer names every case's court.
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
use crate::table::{
    APPEAL_SECONDS, AppealStatus, AppealVerdict, Case, CaseKind, Ground, HUNT_REPORT_NOTE,
    HUNT_REPORT_PROCEDURE, HUNT_REVIEW_SECONDS, HuntCategory, HuntChecklistStep, LedgerKind, Mark,
    VERDICT_SECONDS, Verdict,
};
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
        .route("/api/v1/table/statement", post(speak_statement))
        .route("/api/v1/table/carry", post(carry_case))
        .route("/api/v1/table/hunt/record", post(read_hunt_record))
        .route("/api/v1/table/hunt/checklist", post(speak_hunt_checklist))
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

/// The freeze sentence, spoken whole and the same on every
/// speaking road in the kingdom (MODERATION.md §4.2): a frozen
/// account may read, and may appeal — the roads back stay open
/// (seat, appeal, appeal vote, statement, the Hunt's roads,
/// and this state reading are never frozen shut).
const FROZEN_WORDS: &str = "Your account is frozen while a safety case about it is open. You can read, and you can appeal, but you cannot post or send messages until the Table — the members who review safety cases — has reviewed it.";

/// Refuse a speaking act by a frozen account: the Hunt's
/// freeze stands on the member until its case's review lifts
/// it (see the module's head).
fn require_unfrozen(state: &AppState, member: &str) -> Result<(), ApiError> {
    if state.accounts.is_frozen(member) {
        return Err(api_error(StatusCode::FORBIDDEN, FROZEN_WORDS));
    }
    Ok(())
}

/// One place's chapter, read against its living declarers —
/// the court questions of this module are all asked of this
/// one reading.
fn chapter_view(
    state: &AppState,
    place_id: &str,
) -> Result<crate::chapters::ChapterView, ApiError> {
    let store_error = |error: String| api_error(StatusCode::INTERNAL_SERVER_ERROR, error);
    let declarers = state
        .places
        .activation(place_id)
        .map_err(store_error)?
        .map(|record| record.declarers())
        .unwrap_or_default();
    state
        .chapters
        .view(place_id, &declarers)
        .map_err(store_error)
}

/// A case is about to be born into a place: validate the
/// asking (the place stands on the tree; the asker belongs
/// to it) and answer the place with its chapter as it stands
/// at the birth. The caller speaks the trust from the view:
/// a case whose place seats no chapter is born in trust (a
/// Hunt case, only where the place seats no duty-holders of
/// its own either). No place named, no place business: the
/// founding Table's own roads, exactly as before.
fn place_case_birth(
    state: &AppState,
    member: &str,
    place_id: Option<&str>,
) -> Result<Option<(String, crate::chapters::ChapterView)>, ApiError> {
    let Some(place_id) = place_id.map(str::trim).filter(|id| !id.is_empty()) else {
        return Ok(None);
    };
    let tree = state
        .places_tree
        .as_ref()
        .ok_or_else(|| api_error(StatusCode::SERVICE_UNAVAILABLE, crate::places::NOT_SHELVED))?;
    let belongs = {
        let tree = tree
            .read()
            .map_err(|_| api_error(StatusCode::INTERNAL_SERVER_ERROR, "Places lock failed"))?;
        if tree.get(place_id).is_none() {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "That place is not on the tree. A case is brought in the rooms of a place that stands on the tree.",
            ));
        }
        state
            .places
            .belongs(&tree, member, place_id)
            .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
    };
    if !belongs {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only a member of this place can bring its cases before its chapter. Declare this place, or a place under it, and its cases are yours to bring.",
        ));
    }
    Ok(Some((place_id.to_string(), chapter_view(state, place_id)?)))
}

/// The bench a case answers to, read at the vote
/// (COMMONS-WORLD.md §5.3): the founding Table's seats, or
/// the place chapter's — with the chapter's drawn panel
/// standing in its pool, because a drawn panel finishes its
/// case whatever the place has done since. The second word
/// says whether the chapter's bench is the court, for the
/// refusal's own wording.
fn court_pool(state: &AppState, case: &Case) -> Result<(Vec<String>, bool), ApiError> {
    let store_error = |error: String| api_error(StatusCode::INTERNAL_SERVER_ERROR, error);
    let founding = |state: &AppState| state.table.seats().map_err(store_error);
    let Some(place_id) = case.place_id.as_deref() else {
        return Ok((founding(state)?, false));
    };
    if case.carried_by.is_some() || case.trustee {
        return Ok((founding(state)?, false));
    }
    let view = chapter_view(state, place_id)?;
    if let Some(panel) = &case.panel {
        // The lot was cast — by this place's chapter, when
        // the case was born to it (a trustee or carried case
        // never reaches this line). The drawn bench finishes.
        let mut pool = panel.members.clone();
        for seat in &view.seats {
            if !pool.contains(seat) {
                pool.push(seat.clone());
            }
        }
        return Ok((pool, true));
    }
    if view.chapter_stands && (case.kind != CaseKind::Hunt || !view.duty_holders.is_empty()) {
        return Ok((view.seats.clone(), true));
    }
    // No chapter sits (or, for the Hunt, no duty of its own
    // stands behind it): the founding Table holds the case.
    Ok((founding(state)?, false))
}

/// A case's court, as the state answer names it: the chapter
/// of its place, the founding Table in trust, the founding
/// Table by the steward's carrying, the founding Table on
/// appeal, or the founding Table as its own.
fn court_json(case: &Case, place_name: Option<&str>) -> Value {
    let kind = if case.appeal.is_some() {
        "appeal"
    } else if case.carried_by.is_some() {
        "carried"
    } else if case.place_id.is_none() {
        "founding"
    } else if case.trustee {
        "trustee"
    } else {
        "chapter"
    };
    json!({
        "kind": kind,
        "place_id": case.place_id,
        "place_name": place_name,
        "carried_by": case.carried_by,
    })
}

/// The Table as the asking member sees it: whether they sit,
/// who sits, every case, the whole public ledger, and the
/// marks standing on the world's words. The cases are
/// ordered for reading — an open Hunt case stands at the
/// top, then the open ordinary cases, then the decided —
/// while the record itself keeps its own order.
async fn table_state(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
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
    let ledger = state.table.ledger().map_err(store_error)?;
    // The court's accounting, counted from the ledger's own
    // lines: every opening, verdict, crossing, and appeal the
    // record holds, with removals counted by their ground.
    let mut by_ground = serde_json::Map::new();
    for entry in ledger
        .iter()
        .filter(|entry| entry.kind == LedgerKind::Verdict)
    {
        if let Some(ground) = entry.ground {
            let count = by_ground
                .get(ground.as_str())
                .and_then(|value| value.as_u64())
                .unwrap_or(0);
            by_ground.insert(ground.as_str().to_string(), json!(count + 1));
        }
    }
    let count_kind = |kind: LedgerKind| ledger.iter().filter(|entry| entry.kind == kind).count();
    let accounting = json!({
        "cases_opened": count_kind(LedgerKind::CaseOpened),
        "verdicts": count_kind(LedgerKind::Verdict),
        "removals": ledger.iter().filter(|entry| {
            entry.kind == LedgerKind::Verdict && entry.verdict == Some(Verdict::Remove)
        }).count(),
        "keeps": ledger.iter().filter(|entry| {
            entry.kind == LedgerKind::Verdict && entry.verdict == Some(Verdict::Keep)
        }).count(),
        "casts": ledger.iter().filter(|entry| {
            entry.kind == LedgerKind::Verdict && entry.verdict == Some(Verdict::Cast)
        }).count(),
        "by_ground": Value::Object(by_ground),
        "collapses": count_kind(LedgerKind::Collapsed),
        "uncollapses": count_kind(LedgerKind::Uncollapsed),
        "hunt_quarantines": count_kind(LedgerKind::HuntQuarantine),
        "hunt_escalations": count_kind(LedgerKind::HuntEscalation),
        "appeals_opened": count_kind(LedgerKind::AppealOpened),
        "appeals_restored": ledger.iter().filter(|entry| {
            entry.kind == LedgerKind::AppealVerdict
                && entry.appeal_verdict == Some(AppealVerdict::Restore)
        }).count(),
        "appeals_upheld": ledger.iter().filter(|entry| {
            entry.kind == LedgerKind::AppealVerdict
                && entry.appeal_verdict == Some(AppealVerdict::Uphold)
        }).count(),
    });
    // The names of the places cases belong to, for the court
    // each case card names (Slice 3): read under one short
    // guard, before any case is rendered.
    let place_names: std::collections::HashMap<String, String> = match &state.places_tree {
        Some(tree) => match tree.read() {
            Ok(tree) => cases
                .iter()
                .filter_map(|case| case.place_id.as_ref())
                .map(|place_id| {
                    (
                        place_id.clone(),
                        tree.get(place_id)
                            .map(|node| node.name.clone())
                            .unwrap_or_else(|| place_id.clone()),
                    )
                })
                .collect(),
            Err(_) => std::collections::HashMap::new(),
        },
        None => std::collections::HashMap::new(),
    };
    // Each case carries the clock that runs on it, when one
    // runs: a quarantined Hunt case is reviewed within a day;
    // an open appeal is decided within fourteen days; any
    // other open case is decided within seven.
    let cases: Vec<Value> = cases
        .iter()
        .map(|case| {
            let mut value = serde_json::to_value(case)
                .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
            let clock = if case.status == crate::table::CaseStatus::Open
                && case.kind == CaseKind::Hunt
                && case.quarantined
            {
                case.quarantined_at_unix.map(|quarantined_at| {
                    let due = quarantined_at + HUNT_REVIEW_SECONDS;
                    json!({ "stage": "hunt_review", "due_at_unix": due, "overdue": now > due })
                })
            } else if let Some(appeal) = case
                .appeal
                .as_ref()
                .filter(|appeal| appeal.status == AppealStatus::Open)
            {
                let due = appeal.opened_at_unix + APPEAL_SECONDS;
                Some(json!({ "stage": "appeal", "due_at_unix": due, "overdue": now > due }))
            } else if case.status == crate::table::CaseStatus::Open {
                let due = case.opened_at_unix + VERDICT_SECONDS;
                Some(json!({ "stage": "verdict", "due_at_unix": due, "overdue": now > due }))
            } else {
                None
            };
            if let Some(clock) = clock {
                value["clock"] = clock;
            }
            if case.status == crate::table::CaseStatus::Open {
                // The seated counts (app-gaps brief 2, Branch B):
                // computed by the same arithmetic the vote uses,
                // so the face's sentence is the rule itself. A
                // court that cannot be read simply carries no
                // counts — the face then shows nothing rather
                // than a guess.
                if let Ok((court_seats, _chapter)) = court_pool(&state, case)
                    && let Ok((seated_count, panel_size, votes_needed)) =
                        state.table.panel_need(case, &court_seats)
                {
                    value["seated_count"] = json!(seated_count);
                    value["panel_size"] = json!(panel_size);
                    value["votes_needed"] = json!(votes_needed);
                }
            }
            value["court"] = court_json(
                case,
                case.place_id
                    .as_ref()
                    .and_then(|place_id| place_names.get(place_id))
                    .map(String::as_str),
            );
            Ok(value)
        })
        .collect::<Result<_, ApiError>>()?;
    Ok(Json(json!({
        "member": member,
        "seated": state.table.is_seated(&member).map_err(store_error)?,
        "seats": state.table.seats().map_err(store_error)?,
        "duty": state.accounts.hunt_duty_roster(),
        "cases": cases,
        "ledger": ledger,
        // The directory's marks never render here (§5's one
        // containment edit): a directory comment's namespaced
        // id is not a Talk message, and its marks render on
        // the directory's own surface via counts_for.
        "marks": state
            .table
            .marks_view(&member)
            .map_err(store_error)?
            .into_iter()
            .filter(|view| view.message_id < crate::directory::DIRECTORY_ID_BASE)
            .collect::<Vec<_>>(),
        "accounting": accounting,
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
    // The Round Table is invite-only, and a seat at it is a
    // moderation seat. Saving an account (a name and a password)
    // never earns one: only an account an invitation or a pass has
    // seated may sit. Leaving is always free.
    if request.sit && !state.accounts.holds_seat(&member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "The Round Table is by invitation. Saving your account does not seat you there.",
        ));
    }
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
    /// The place this case belongs to, when the words stand
    /// in a place's rooms (Slice 3): the case is born into
    /// the place, before its chapter or in trust.
    #[serde(default)]
    place_id: Option<String>,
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
    require_unfrozen(&state, &member)?;
    let message = state
        .talk_messages
        .message_by_id(request.message_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(|| {
            api_error(
                StatusCode::NOT_FOUND,
                "No message by that number — the Table judges words that were spoken",
            )
        })?;
    let birth = place_case_birth(&state, &member, request.place_id.as_deref())?;
    let case = match &birth {
        Some((place_id, view)) => state
            .table
            .flag_in_place(
                message.id,
                &message.from,
                &message.body,
                &member,
                Some(place_id),
                !view.chapter_stands,
                now,
            )
            .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
        None => state
            .table
            .flag(message.id, &message.from, &message.body, &member, now)
            .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
    };
    // The 🚩 stands beside the case it opened. Best-effort:
    // the case is the court's fact; a mark that failed to
    // record must not un-open it.
    if let Err(error) = state
        .table
        .record_mark(&member, message.id, Mark::Flag, now)
    {
        eprintln!(
            "table: the flag mark on message {} went unrecorded: {error}",
            message.id
        );
    }
    Ok(Json(case))
}

#[derive(Deserialize)]
struct VoteRequest {
    case_id: u64,
    verdict: String,
    /// The written reason the verdict stands on (MODERATION.md
    /// §3): the store refuses a verdict spoken without one.
    #[serde(default)]
    reason: String,
    /// The removal's ground, one of the five in the law
    /// (MODERATION.md §3.3), spoken as its word.
    #[serde(default)]
    ground: Option<String>,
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
    require_unfrozen(&state, &member)?;
    let verdict = match request.verdict.trim().to_lowercase().as_str() {
        "keep" => Verdict::Keep,
        "remove" => Verdict::Remove,
        "cast" => Verdict::Cast,
        _ => {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "A verdict is spoken as 'keep', 'remove', or 'cast'",
            ));
        }
    };
    let ground = match request.ground.as_deref() {
        None => None,
        Some(spoken) => Some(Ground::parse(spoken).ok_or_else(|| {
            api_error(
                StatusCode::BAD_REQUEST,
                "A ground is one of the five: illegality, targeted_harassment, spam_fraud, kids_space, gate_violation",
            )
        })?),
    };
    let case = state
        .table
        .case(request.case_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "No case by that number"))?;
    // The court is the case's own (Slice 3): a place's case
    // answers to its chapter's bench, a founding case to the
    // founding Table's — and the refusal names the court.
    let (court_seats, chapter_court) = court_pool(&state, &case)?;
    if !court_seats.iter().any(|seated| seated == &member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            if chapter_court {
                "Only the seated of this place's chapter may judge its cases"
            } else {
                "Only the seated may judge — take your seat at the Table first"
            },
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
        .vote_with_seats(
            request.case_id,
            &member,
            verdict,
            ground,
            &request.reason,
            &court_seats,
            now,
        )
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    match outcome.decided {
        Some(Verdict::Remove) if outcome.case.ivy.is_some() => {
            // An Ivy case's remove verdict executes on the Ivy
            // store, never on Talk (the case's message_id is 0;
            // no Talk message stands under it) — the Centre's
            // execution below refuses or destroys the content.
        }
        Some(verdict) if outcome.case.business.is_some() => {
            // A directory comment's verdict executes on the
            // directory store (BUSINESS-DIRECTORY.md §5) — never
            // on Talk (the case's message_id is the comment's
            // namespaced id; no Talk message stands under it).
            // Remove takes the comment out of every read,
            // preserved in the directory record; a Hunt
            // removal is the account judgment besides, as it is
            // for Talk words. Keep on a quarantined comment
            // lifts the directory hold and the freeze the
            // quarantine set, with the words' restoration.
            let business = outcome.case.business.clone().expect("business case");
            if verdict == Verdict::Remove {
                state
                    .directory
                    .apply_verdict(&business.post_id, false)
                    .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
                if outcome.case.kind == CaseKind::Hunt {
                    state
                        .accounts
                        .set_banned(&outcome.case.from, outcome.case.id, now)
                        .map_err(fail_account)?;
                }
            } else if outcome.case.quarantined {
                state
                    .directory
                    .apply_verdict(&business.post_id, true)
                    .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
                state
                    .accounts
                    .clear_frozen_for_case(&outcome.case.from, outcome.case.id, now)
                    .map_err(fail_account)?;
            }
        }
        Some(verdict) if outcome.case.photo.is_some() => {
            // A photo case's verdict executes on the teddy
            // gate record (TEDDY-QUEST.md §4.2), in this same
            // request — never on Talk words (there are none:
            // the case's message_id is 0) and never on the
            // owner's account, not even on the Hunt's lane.
            // Keep sets the photo on the public shelf (on a
            // Hunt photo case, restores it); Remove holds it
            // back — with the deciding vote's written reason
            // as the soft words on an ordinary photo case, and
            // with a plain house sentence on a Hunt photo case,
            // whose reasons are never printed. The store
            // applies it only while the record still waits on
            // this case: a photo narrowed back to private in
            // the meantime is untouched by the late verdict.
            let reason = if outcome.case.kind == CaseKind::Hunt {
                "This photo was held back after a closer look. Public photos show only the thing itself, and a child must never be known from one. Try another photograph of the thing.".to_string()
            } else {
                request.reason.clone()
            };
            state
                .teddy
                .apply_verdict(
                    outcome.case.id,
                    verdict == Verdict::Keep,
                    &member,
                    &reason,
                    now,
                )
                .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
            // The verdict moved the public shelf: the porch's
            // museum follows (TEDDY-QUEST.md §6), fired off
            // this road's back, best-effort as every push is.
            crate::server::routes::teddy::spawn_museum_push(&state);
        }
        Some(Verdict::Remove) if outcome.case.kind.is_conduct() => {
            // A conduct verdict executes on the member's
            // account record, never on Talk words (there are
            // none: the case's message_id is 0). Warning →
            // the warning stands on the record; demotion →
            // the mask is set; restoration → the mask lifts.
            execute_conduct(&state, &outcome.case, now)?;
        }
        Some(Verdict::Remove) if outcome.case.kind == CaseKind::Hunt => {
            // The Hunt's remove verdict is the account judgment
            // (§4.2.8): where the panel upholds the
            // classification, the author stands banned — the
            // words are withheld, and the account itself is
            // judged with them.
            state
                .talk_messages
                .mark_removed(outcome.case.message_id)
                .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
            state
                .accounts
                .set_banned(&outcome.case.from, outcome.case.id, now)
                .map_err(fail_account)?;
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
            // reversed and the words stand again — and the
            // freeze the quarantine set on the author's account
            // lifts with them (§4.3).
            state
                .talk_messages
                .mark_restored(outcome.case.message_id)
                .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
            state
                .accounts
                .clear_frozen_for_case(&outcome.case.from, outcome.case.id, now)
                .map_err(fail_account)?;
        }
        _ => {}
    }
    if let Some(decided) = outcome.decided {
        execute_centre(&state, &outcome.case, decided, &member, now)?;
    }
    Ok(Json(outcome.case))
}

/// The Centre's executions (space 33): where a decided
/// verdict lands, beyond the Talk/account effects the match
/// above already carried out. Runs in the deciding vote's
/// own request, like every execution in this module.
///
/// - CAST: Talk words leave the listings (marked removed)
///   and stand in the Dark Side room; held Ivy content stays
///   held in the Ivy store — withheld from every feed — and
///   stands in the room by its title or its words.
/// - KEEP on an Ivy case CLEARS the held content: it is
///   placed, and stands for every reader again.
/// - REMOVE on an Ivy case refuses the content (it stays
///   held, the refuser named) — or, on the ground of
///   illegality, destroys it whole.
/// - REMOVE on the ground of illegality (an ordinary case)
///   purges the words from Talk, from the case's snapshot,
///   and from the Dark Side: they exist nowhere afterwards.
/// - Any REMOVE of words standing in the Dark Side takes
///   them out of the room; a Hunt removal purges the room's
///   copy whole, evidence law or no — the room is a reading
///   room, not the sealed record.
fn execute_centre(
    state: &AppState,
    case: &Case,
    verdict: Verdict,
    member: &str,
    now: u64,
) -> Result<(), ApiError> {
    let store_error = |error: String| api_error(StatusCode::INTERNAL_SERVER_ERROR, error);
    match verdict {
        Verdict::Cast => {
            if let Some(ivy) = &case.ivy {
                let (kind, source) = ivy_dark_address(ivy);
                state
                    .darkside
                    .cast(kind, &source, &case.from, &case.body, case.id, now)
                    .map_err(store_error)?;
            } else {
                state
                    .talk_messages
                    .mark_removed(case.message_id)
                    .map_err(store_error)?;
                state
                    .darkside
                    .cast(
                        crate::darkside::DarkKind::Talk,
                        &case.message_id.to_string(),
                        &case.from,
                        &case.body,
                        case.id,
                        now,
                    )
                    .map_err(store_error)?;
            }
        }
        Verdict::Keep => {
            if let Some(ivy) = &case.ivy {
                // Cleared: place the held content. Tolerant of
                // a content that no longer stands held — the
                // owner's valve or a seated hand may have
                // spoken first; the clearing still stands.
                if let Some(comment_id) = &ivy.comment_id {
                    let _ = state.ivy.place_comment(&ivy.video_id, comment_id, true);
                } else {
                    let _ = state.ivy.place_video(&ivy.video_id, member, true);
                }
            }
        }
        Verdict::Remove => {
            let illegal = case.decided_ground == Some(Ground::Illegality);
            if let Some(ivy) = &case.ivy {
                let (kind, source) = ivy_dark_address(ivy);
                if illegal {
                    state
                        .darkside
                        .purge_for_case(case.id)
                        .map_err(store_error)?;
                    state
                        .darkside
                        .purge_for_source(kind, &source)
                        .map_err(store_error)?;
                    if let Some(comment_id) = &ivy.comment_id {
                        state.ivy.remove_comment(comment_id).map_err(store_error)?;
                    } else {
                        state
                            .ivy
                            .delete_video(&ivy.video_id, &state.device_keys)
                            .map_err(store_error)?;
                    }
                    state.table.scrub_words(case.id).map_err(store_error)?;
                } else {
                    if let Some(comment_id) = &ivy.comment_id {
                        let _ = state.ivy.place_comment(&ivy.video_id, comment_id, false);
                    } else {
                        let _ = state.ivy.place_video(&ivy.video_id, member, false);
                    }
                    state
                        .darkside
                        .mark_removed_for_source(kind, &source)
                        .map_err(store_error)?;
                }
            } else if case.kind == CaseKind::Hunt {
                // The Hunt's own record keeps its sealed
                // preservation; the Dark Side is a reading
                // room, and condemned words do not stand in it.
                state
                    .darkside
                    .purge_for_source(
                        crate::darkside::DarkKind::Talk,
                        &case.message_id.to_string(),
                    )
                    .map_err(store_error)?;
            } else if illegal {
                state
                    .talk_messages
                    .purge_words(case.message_id)
                    .map_err(store_error)?;
                state
                    .darkside
                    .purge_for_case(case.id)
                    .map_err(store_error)?;
                state
                    .darkside
                    .purge_for_source(
                        crate::darkside::DarkKind::Talk,
                        &case.message_id.to_string(),
                    )
                    .map_err(store_error)?;
                state.table.scrub_words(case.id).map_err(store_error)?;
            } else {
                state
                    .darkside
                    .mark_removed_for_source(
                        crate::darkside::DarkKind::Talk,
                        &case.message_id.to_string(),
                    )
                    .map_err(store_error)?;
            }
        }
    }
    Ok(())
}

/// Where an Ivy case's content stands in the Dark Side: its
/// kind there, and the source name it is filed under (the
/// clip's video id, or the comment's own id).
fn ivy_dark_address(ivy: &crate::table::IvyRef) -> (crate::darkside::DarkKind, String) {
    match &ivy.comment_id {
        Some(comment_id) => (crate::darkside::DarkKind::IvyComment, comment_id.clone()),
        None => (crate::darkside::DarkKind::IvyClip, ivy.video_id.clone()),
    }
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
    /// The place the case a 🚩 or 🔥 opens belongs to, when
    /// the words stand in a place's rooms (Slice 3). A mark
    /// that attaches to a case already open changes nothing
    /// about the case: it keeps the court it was born to.
    #[serde(default)]
    place_id: Option<String>,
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
    require_unfrozen(&state, &member)?;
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
                StatusCode::NOT_FOUND,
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
                    case.message_id == message.id && case.status == crate::table::CaseStatus::Open
                });
            let case = match open {
                Some(case) => case,
                None => {
                    let birth = place_case_birth(&state, &member, request.place_id.as_deref())?;
                    match &birth {
                        Some((place_id, view)) => state
                            .table
                            .flag_in_place(
                                message.id,
                                &message.from,
                                &message.body,
                                &member,
                                Some(place_id),
                                !view.chapter_stands,
                                now,
                            )
                            .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
                        None => state
                            .table
                            .flag(message.id, &message.from, &message.body, &member, now)
                            .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
                    }
                }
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

            match standing {
                Some(case) => {
                    case_json = json!(case);
                    state
                        .table
                        .record_mark(&member, message.id, Mark::Quarantine, now)
                        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?
                }
                None => {
                    let duty = state.accounts.hunt_duty(&member);
                    // A Hunt case born in a place is born in
                    // trust unless the place's chapter seats
                    // duty-holders of its own (§5.3): the
                    // Hunt-class stays with the founding Table
                    // until it does.
                    let birth = place_case_birth(&state, &member, request.place_id.as_deref())?;
                    let (place_id, trustee) = match &birth {
                        Some((place_id, view)) => (
                            Some(place_id.as_str()),
                            !(view.chapter_stands && !view.duty_holders.is_empty()),
                        ),
                        None => (None, false),
                    };
                    let hunt = state
                        .table
                        .hunt_flag_in_place(
                            message.id,
                            &message.from,
                            &message.body,
                            &member,
                            category,
                            duty,
                            place_id,
                            trustee,
                            now,
                        )
                        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
                    if hunt.quarantined_now {
                        state
                            .talk_messages
                            .mark_quarantined(message.id)
                            .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
                        // The quarantine freezes the posting
                        // account at the same moment (§4.2
                        // step 4): frozen until the Table's
                        // review of this case speaks.
                        state
                            .accounts
                            .set_frozen(&message.from, hunt.case.id, &member, now)
                            .map_err(fail_account)?;
                    }
                    case_json = json!(hunt.case);
                    let outcome = state
                        .table
                        .record_mark(&member, message.id, Mark::Quarantine, now)
                        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
                    notify_founders_of_hunt(&state, &member, &hunt.case, now);
                    outcome
                }
            }
        }
        _ => {
            // The Centre's intake from the marks: when the
            // collapse arithmetic crosses its line and no case
            // stands on the words, a case opens — the marks
            // move visibility by themselves, and now a panel
            // may weigh what the arithmetic folded. The bringer
            // is the member whose mark crossed the line, as on
            // the collapse's own ledger line.
            let was_collapsed = state
                .table
                .collapsed_ids()
                .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
                .contains(&message.id);
            let outcome = state
                .table
                .apply_mark(&member, message.id, mark, now)
                .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
            if outcome.collapsed && !was_collapsed {
                let open = state
                    .table
                    .cases()
                    .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
                    .into_iter()
                    .any(|case| {
                        case.message_id == message.id
                            && case.status == crate::table::CaseStatus::Open
                    });
                if !open {
                    match state
                        .table
                        .flag(message.id, &message.from, &message.body, &member, now)
                    {
                        Ok(case) => case_json = json!(case),
                        // A case opened in the same breath by
                        // another hand is the same intake.
                        Err(error) if error.contains("already before the Table") => {}
                        Err(error) => return Err(api_error(StatusCode::BAD_REQUEST, error)),
                    }
                }
            }
            outcome
        }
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
        if let Err(error) = state
            .talk_messages
            .send_system_notice(&founder, &notice, now)
        {
            eprintln!("table: the Hunt notice to {founder} went unwritten: {error}");
        }
        if state.wake.enabled()
            && let Some(secret) = state.accounts.wake_secret(&founder)
        {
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
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "No case by that number"))?;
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
    /// The written reason the appeal verdict stands on
    /// (MODERATION.md §3): the store refuses one spoken
    /// without it.
    #[serde(default)]
    reason: String,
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
            ));
        }
    };
    let case = state
        .table
        .case(request.case_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "No case by that number"))?;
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
        .appeal_vote(request.case_id, &member, verdict, &request.reason, now)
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
            _ if outcome.case.business.is_some() => {
                // A directory comment's appeal restore stands
                // its words again in the directory store —
                // never in Talk, where no message stands under
                // the comment's namespaced id — and a Hunt
                // case's restore lifts the ban and freeze its
                // case set, as it does for Talk words.
                let business = outcome.case.business.clone().expect("business case");
                state
                    .directory
                    .restore_comment(&business.post_id)
                    .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
                if outcome.case.kind == CaseKind::Hunt {
                    state
                        .accounts
                        .clear_banned_for_case(&outcome.case.from, outcome.case.id, now)
                        .map_err(fail_account)?;
                    state
                        .accounts
                        .clear_frozen_for_case(&outcome.case.from, outcome.case.id, now)
                        .map_err(fail_account)?;
                }
            }
            _ => {
                state
                    .talk_messages
                    .mark_restored(outcome.case.message_id)
                    .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
                if outcome.case.kind == CaseKind::Hunt {
                    // A Hunt case's restore lifts the whole
                    // sentence its case set: the ban the remove
                    // verdict laid, and the freeze the
                    // quarantine laid before it.
                    state
                        .accounts
                        .clear_banned_for_case(&outcome.case.from, outcome.case.id, now)
                        .map_err(fail_account)?;
                    state
                        .accounts
                        .clear_frozen_for_case(&outcome.case.from, outcome.case.id, now)
                        .map_err(fail_account)?;
                }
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
                            found
                                .map(|found| found.kind == CaseKind::Warning)
                                .unwrap_or(false)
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
        _ => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "The record could not be written.",
        ),
    }
}

#[derive(Deserialize)]
struct ConductRequest {
    kind: String,
    subject: String,
    reason: String,
    #[serde(default)]
    cited: Vec<u64>,
    /// The place whose rooms the conduct stands in, when the
    /// case is a place's (Slice 3): the bringer and the
    /// subject both belong to it, and its chapter hears it.
    #[serde(default)]
    place_id: Option<String>,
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
    require_unfrozen(&state, &member)?;
    let kind = match request.kind.trim().to_lowercase().as_str() {
        "warning" => CaseKind::Warning,
        "demotion" => CaseKind::Demotion,
        _ => {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "A conduct case is brought as 'warning' or 'demotion' — restoration is knocked for",
            ));
        }
    };
    let subject = request.subject.trim().to_lowercase();
    if !state.accounts.member_exists(&subject) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "No member stands under that name.",
        ));
    }
    let birth = place_case_birth(&state, &member, request.place_id.as_deref())?;
    let case = match &birth {
        Some((place_id, view)) => {
            // A chapter judges its own members' conduct: the
            // subject belongs to the place too, or the case is
            // not the place's to hear.
            let tree = state.places_tree.as_ref().expect("the birth read the tree");
            let belongs = {
                let tree = tree.read().map_err(|_| {
                    api_error(StatusCode::INTERNAL_SERVER_ERROR, "Places lock failed")
                })?;
                state
                    .places
                    .belongs(&tree, &subject, place_id)
                    .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
            };
            if !belongs {
                return Err(api_error(
                    StatusCode::FORBIDDEN,
                    "A chapter judges its own members' conduct. The member named does not belong to this place.",
                ));
            }
            state
                .table
                .flag_conduct_in_place(
                    kind,
                    &subject,
                    &request.reason,
                    request.cited,
                    &member,
                    Some(place_id),
                    !view.chapter_stands,
                    now,
                )
                .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?
        }
        None => state
            .table
            .flag_conduct(kind, &subject, &request.reason, request.cited, &member, now)
            .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
    };
    Ok(Json(case))
}

#[derive(Deserialize)]
struct KnockRequest {
    words: String,
    /// The place the demotion was judged in, when the knock
    /// is spoken as that place's case (Slice 3).
    #[serde(default)]
    place_id: Option<String>,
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
    require_unfrozen(&state, &member)?;
    let birth = place_case_birth(&state, &member, request.place_id.as_deref())?;
    let case = match &birth {
        Some((place_id, view)) => state
            .table
            .knock_in_place(
                &member,
                &request.words,
                Some(place_id),
                !view.chapter_stands,
                now,
            )
            .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
        None => state
            .table
            .knock(&member, &request.words, now)
            .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?,
    };
    Ok(Json(case))
}

#[derive(Deserialize)]
struct CarryRequest {
    case_id: u64,
}

/// Carry a place's case up to the founding Table
/// (COMMONS-WORLD.md §5.2.2): the steward's housekeeping —
/// the place's steward (or, in a city, its council) moves
/// one of the place's open cases out of the chapter's
/// hearing, and the founding Table hears it from there. The
/// store keeps the case's rules; this road only checks the
/// hand, and the carrying is written in the ledger.
async fn carry_case(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<CarryRequest>,
) -> ApiResult<Case> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    require_unfrozen(&state, &member)?;
    let case = state
        .table
        .case(request.case_id)
        .map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "No case by that number"))?;
    let Some(place_id) = case.place_id.clone() else {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "That case already stands before the founding Table",
        ));
    };
    let view = chapter_view(&state, &place_id)?;
    if !view.holds_stewardship(&member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "A case is carried up by this place's steward — carrying cases to the Table is the steward's housekeeping.",
        ));
    }
    let case = state
        .table
        .carry_case(request.case_id, &member, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(case))
}

#[derive(Deserialize)]
struct StatementRequest {
    case_id: u64,
    words: String,
}

/// Speak a statement on a case (MODERATION.md §3): a side's
/// own words, left on the record — the member who spoke the
/// judged words, or the member who brought them. The store
/// keeps the rules of standing; this road only names the
/// speaker from their session. A frozen member may still
/// speak here: the statement is part of their road back.
async fn speak_statement(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<StatementRequest>,
) -> ApiResult<Case> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let case = state
        .table
        .add_statement(request.case_id, &member, &request.words, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(case))
}

#[derive(Deserialize)]
struct HuntRecordRequest {
    case_id: u64,
}

/// Read a Hunt case's sealed evidence record (MODERATION.md
/// §4.2). The record is read by the Hunt's duty-holders and
/// by the panels the lot drew — the case's own panel, and its
/// appeal's — and by no one else. Every reading through this
/// road is written into the record's access log before the
/// record is handed over; the standing of the record is
/// checked first, through the store's unlogging door, so a
/// refused reading leaves no line.
async fn read_hunt_record(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<HuntRecordRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let store_error = |error: String| api_error(StatusCode::INTERNAL_SERVER_ERROR, error);
    let case = state
        .table
        .case(request.case_id)
        .map_err(store_error)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "No case by that number"))?;
    let standing = state
        .table
        .evidence_for(request.case_id)
        .map_err(store_error)?;
    if case.kind != CaseKind::Hunt || standing.is_none() {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            "No Hunt record stands on that case.",
        ));
    }
    let on_panel = |panel: &Option<crate::table::Panel>| {
        panel
            .as_ref()
            .is_some_and(|panel| panel.members.iter().any(|chosen| chosen == &member))
    };
    let access = state.accounts.hunt_duty(&member)
        || on_panel(&case.panel)
        || case
            .appeal
            .as_ref()
            .is_some_and(|appeal| on_panel(&appeal.panel));
    if !access {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "The Hunt's record is read by its duty-holders and by the panel the lot drew.",
        ));
    }
    let evidence = state
        .table
        .hunt_evidence(request.case_id, &member, "record_read", now)
        .map_err(store_error)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "No Hunt record stands on that case."))?;
    Ok(Json(json!({
        "case_id": case.id,
        "category": case.category,
        "content_hash": case.content_hash,
        "quarantined": case.quarantined,
        "quarantined_at_unix": case.quarantined_at_unix,
        "from": case.from,
        "flagged_by": case.flagged_by,
        "status": case.status,
        "report": {
            "procedure": HUNT_REPORT_PROCEDURE,
            "note": HUNT_REPORT_NOTE,
        },
        "evidence": evidence,
    })))
}

#[derive(Deserialize)]
struct HuntChecklistRequest {
    case_id: u64,
    step: String,
}

/// Speak one step of a Hunt case's evidence checklist
/// (MODERATION.md §4.2): a duty-holder's road alone. The
/// store keeps the checklist's own rule — the hand that
/// quarantined does not verify its own act.
async fn speak_hunt_checklist(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<HuntChecklistRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    if !state.accounts.hunt_duty(&member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "The Hunt's checklist is kept by its duty-holders.",
        ));
    }
    let step = HuntChecklistStep::parse(&request.step).ok_or_else(|| {
        api_error(
            StatusCode::BAD_REQUEST,
            "A checklist step is spoken as 'preservation', 'freeze', or 'verify'",
        )
    })?;
    let evidence = state
        .table
        .hunt_checklist(request.case_id, &member, step, now)
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(json!({ "evidence": evidence })))
}
