//! The Benevolence roads (BENEVOLENCE.md §7, slice B1 "TWO
//! HANDS"): the one place board (Crestview), the cards, the
//! lifecycle (answer → accept → close), the Book, and the
//! Standing reading.
//!
//! Every handler resolves the member from the accounts access
//! token (the work roads' `session_member` pattern) and acts
//! only as that member. The paths are registered auth-exempt in
//! the local router's fail-closed set, like the work roads: the
//! member token is the credential, checked in every handler.
//! Local listener only.
//!
//! The family gate (§5.5): the family version has NO Benevolence
//! matching at all, so a family account is refused on EVERY road
//! here, in one plain sentence, before anything is read or
//! written.
//!
//! THE FLAG, named honestly: every card SHOULD carry the Round
//! Table's flag (§5.1 rung 7), but the Table's flag path as it
//! stands judges Talk messages by their numeric message id
//! (`routes::table` / `TableStore::flag` take a u64 message id
//! and snapshot a Talk message's words). A Benevolence card's id
//! is a UUID and its words are not a Talk message, so the shape
//! does not fit, and B1 does not force it: cards carry no flag
//! road in this slice. That is a named limit of B1, recorded in
//! the build log — the Table gains a card-shaped case kind in a
//! later slice, or the limit stands until it does.

use crate::benevolence::{
    Hearth, act_json, card_json, gift_entry_json, hearth_json, mine_json, pattern_json,
    standing_json, suspension_json,
};
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc};

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/benevolence/boards", get(list_boards))
        .route("/api/v1/benevolence/boards/{place}", get(board_cards))
        .route("/api/v1/benevolence/cards", post(create_card))
        .route("/api/v1/benevolence/cards/{id}/answer", post(answer_card))
        .route("/api/v1/benevolence/cards/{id}/accept", post(accept_card))
        .route(
            "/api/v1/benevolence/cards/{id}/withdraw",
            post(withdraw_card),
        )
        .route("/api/v1/benevolence/acts/{id}/close", post(close_act))
        .route("/api/v1/benevolence/acts/{id}/pattern", post(mark_pattern))
        .route("/api/v1/benevolence/patterns", get(list_patterns))
        .route(
            "/api/v1/benevolence/hearths",
            get(list_hearths).post(raise_hearth),
        )
        .route(
            "/api/v1/benevolence/hearths/{id}/witness",
            post(witness_hearth),
        )
        .route("/api/v1/benevolence/hearths/{id}/fall", post(fall_hearth))
        .route("/api/v1/benevolence/gifts", get(list_gifts))
        .route("/api/v1/benevolence/gifts/{gift}/light", post(light_gift))
        .route("/api/v1/benevolence/gifts/{gift}/rest", post(rest_gift))
        .route("/api/v1/benevolence/mine", get(mine))
        .route("/api/v1/benevolence/book", get(book))
        .route("/api/v1/benevolence/standing", get(standing))
        .route("/api/v1/benevolence/suspensions", get(list_suspensions))
        .route("/api/v1/benevolence/suspend", post(suspend_mint))
        .route("/api/v1/benevolence/suspend/lift", post(lift_suspension))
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

fn bad_request(error: String) -> ApiError {
    api_error(StatusCode::BAD_REQUEST, error)
}

fn server_error(error: String) -> ApiError {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, error)
}

/// The family gate, checked before any read or write: a family
/// account has no Benevolence (§5.5).
fn family_gate(state: &AppState, member: &str) -> Result<(), ApiError> {
    if state.accounts.is_family(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            crate::benevolence::FAMILY_WORDS,
        ));
    }
    Ok(())
}

fn member(state: &AppState, headers: &HeaderMap) -> Result<(String, u64), ApiError> {
    let now = now()?;
    let member = session_member(state, headers, now)?;
    family_gate(state, &member)?;
    Ok((member, now))
}

/// A store error shaped for the roads: the no-such sentences
/// are 404s, and every other plain refusal is a 400.
fn store_error(error: String) -> ApiError {
    if error == "No such card."
        || error == "No such act."
        || error == "No such board."
        || error == "No such hearth."
    {
        api_error(StatusCode::NOT_FOUND, error)
    } else {
        bad_request(error)
    }
}

/// Every hearth on the record, keyed by id — the lookup a
/// card's wire shape resolves its hearth against, live from
/// the store (§6.2: a card wears the hearth's name and its
/// standing as they stand now).
fn hearth_lookup(state: &AppState) -> Result<std::collections::HashMap<String, Hearth>, ApiError> {
    let hearths = state.benevolence.hearths(None).map_err(server_error)?;
    Ok(hearths
        .into_iter()
        .map(|hearth| (hearth.id.clone(), hearth))
        .collect())
}

fn card_view(
    lookup: &std::collections::HashMap<String, Hearth>,
    card: &crate::benevolence::Card,
) -> Value {
    let hearth = card.hearth.as_ref().and_then(|id| lookup.get(id));
    card_json(card, hearth)
}

/// The member's place boards, with their counts (§7).
async fn list_boards(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let (_member, now) = member(&state, &headers)?;
    let boards = state.benevolence.boards(now).map_err(server_error)?;
    let places: Vec<Value> = boards
        .iter()
        .map(|(place, open, cards, unmet)| {
            json!({ "place": place, "open": open, "cards": cards, "unmet_needs": unmet })
        })
        .collect();
    Ok(Json(json!({ "places": places })))
}

/// One board's cards, in the board's order (§4.3), under the
/// board's own printed words (§5.7, §1.2).
async fn board_cards(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(place): Path<String>,
) -> ApiResult<Value> {
    let (_member, now) = member(&state, &headers)?;
    let cards = state
        .benevolence
        .board_cards(&place, now)
        .map_err(store_error)?;
    let (canonical, composted, unmet) = state
        .benevolence
        .board_compost(&place)
        .map_err(store_error)?;
    let lookup = hearth_lookup(&state)?;
    let cards: Vec<Value> = cards.iter().map(|card| card_view(&lookup, card)).collect();
    let composted: Vec<Value> = composted
        .iter()
        .map(|card| card_view(&lookup, card))
        .collect();
    Ok(Json(json!({
        "place": canonical,
        "words": crate::benevolence::BOARD_WORDS,
        "emergency": crate::benevolence::EMERGENCY_WORDS,
        "cards": cards,
        "unmet_needs": unmet,
        "composted": composted,
    })))
}

#[derive(Deserialize)]
struct CreateCardRequest {
    #[serde(default)]
    board: Option<String>,
    kind: String,
    family: String,
    gift: String,
    title: String,
    #[serde(default)]
    words: String,
    band: String,
    #[serde(default)]
    expires_in_days: Option<u64>,
    /// The hearth this card wears, when it stands for one
    /// (§6.2): the hearth's id, named by its steward alone.
    #[serde(default)]
    hearth: Option<String>,
}

/// Post a card. The composer's refusals (the no-address and
/// no-child rules, the WIRE credential rule) come back in plain
/// words and write nothing.
async fn create_card(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<CreateCardRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let card = state
        .benevolence
        .create_card(
            &state.accounts,
            &member,
            request.board.as_deref(),
            &request.kind,
            &request.family,
            &request.gift,
            &request.title,
            &request.words,
            &request.band,
            request.expires_in_days,
            now,
            request.hearth.as_deref(),
        )
        .map_err(bad_request)?;
    let lookup = hearth_lookup(&state)?;
    Ok(Json(card_view(&lookup, &card)))
}

/// Answer a card: the act is born, helper and receiver derived
/// from the card's kind by the store.
async fn answer_card(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let act = state
        .benevolence
        .answer(&state.accounts, &member, &id, now)
        .map_err(store_error)?;
    Ok(Json(act_json(&act)))
}

#[derive(Deserialize)]
struct AcceptRequest {
    #[serde(default)]
    act_id: Option<String>,
}

/// Accept an answer: the card's author only. The accept opens
/// the pair's Talk thread — a house line stands in the pair's
/// conversation, spoken by the author through the Talk store's
/// own system-line machinery (the bond's precedent) — and the
/// answer carries the thread's id.
async fn accept_card(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<AcceptRequest>>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let act_id = body.and_then(|Json(request)| request.act_id);
    let outcome = state
        .benevolence
        .accept(&state.accounts, &member, &id, act_id.as_deref(), now)
        .map_err(store_error)?;
    if outcome.thread_opened {
        // The opening line of the pair's thread for this act.
        // Best-effort, like the bond's: the accept is the fact;
        // the line is its knock on the thread's door.
        let other = if outcome.act.helper == member {
            outcome.act.receiver.clone()
        } else {
            outcome.act.helper.clone()
        };
        let line = format!(
            "A Benevolence act is accepted: {}. You two can arrange the details here — exact addresses and phone numbers belong in this thread, never on the card. First meetings: in daylight, in a public place, and tell someone where you will be.",
            outcome.act.title
        );
        let _ = state
            .talk_messages
            .send_system_line(&member, &other, &line, now);
    }
    Ok(Json(json!({
        "act": act_json(&outcome.act),
        "talk_thread_id": outcome.act.talk_thread_id,
        "thread_opened": outcome.thread_opened,
    })))
}

/// Withdraw a card: the author only.
async fn withdraw_card(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let card = state
        .benevolence
        .withdraw(&state.accounts, &member, &id, now)
        .map_err(store_error)?;
    let lookup = hearth_lookup(&state)?;
    Ok(Json(card_view(&lookup, &card)))
}

#[derive(Deserialize)]
struct CloseRequest {
    /// Any band's named witness, when the close carries
    /// one (§3.2): a member's name, spoken by either party.
    #[serde(default)]
    witness: Option<String>,
}

/// Close an act: the two-key witnessing event (§3.2). The
/// first party's call mints nothing and answers
/// `close_pending: true`; the other party's call completes it
/// and answers the Standing lines it minted.
async fn close_act(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<CloseRequest>>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let witness = body.and_then(|Json(request)| request.witness);
    let outcome = state
        .benevolence
        .close_act(&state.accounts, &member, &id, witness.as_deref(), now)
        .map_err(store_error)?;
    let minted: Vec<Value> = outcome.minted.iter().map(standing_json).collect();
    Ok(Json(json!({
        "act": act_json(&outcome.act),
        "minted": minted,
        "close_pending": outcome.act.state == crate::benevolence::ActState::ClosePending,
    })))
}

/// The member named by `?member=`, read the work roads' way:
/// the name must stand in this house.
fn target_member(state: &AppState, query: &HashMap<String, String>) -> Result<String, ApiError> {
    let Some(target) = query.get("member") else {
        return Err(bad_request("Say which member you want.".to_string()));
    };
    let target = target.trim().to_lowercase();
    if !state.accounts.member_exists(&target) {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            format!("No member named '{target}' stands in this house."),
        ));
    }
    Ok(target)
}

/// MY HAND: the caller's own open acts — every act that is
/// not closed and whose card is not withdrawn, where the
/// caller is the helper or the receiver. This is the road the
/// app's MY HAND face re-lists from after a restart, including
/// an act the caller answered on someone else's card. Closed
/// acts are not here; they are the Book's business.
///
/// The road reads the caller only and takes no member
/// parameter: a `?member=` query names nobody and is ignored —
/// the answer is always the caller's own acts, never another
/// member's.
async fn mine(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let acts = state.benevolence.mine_for(&member).map_err(server_error)?;
    let acts: Vec<Value> = acts
        .iter()
        .map(|(act, kind)| mine_json(act, *kind, &member))
        .collect();
    Ok(Json(json!({ "member": member, "acts": acts })))
}

/// The Book (§1.2): one member's closed acts — public by
/// default, like the Work Records. When the reader reads their
/// OWN Book, the answer also carries their Standing total,
/// read from the ledger (the one additive field; nobody else's
/// view of them carries it — the totals road below is the
/// public reading §7 sanctions).
async fn book(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let target = target_member(&state, &query)?;
    let acts = state.benevolence.book_for(&target).map_err(server_error)?;
    let acts: Vec<Value> = acts.iter().map(act_json).collect();
    let mut answer = json!({ "member": target, "acts": acts });
    // The Book shows the patterns you've published (§1.2):
    // the caller's own patterns ride every Book reading.
    let own_patterns = state
        .benevolence
        .patterns_for(&member)
        .map_err(server_error)?;
    let own_patterns: Vec<Value> = own_patterns
        .iter()
        .map(|(pattern, act)| pattern_json(pattern, act))
        .collect();
    answer["patterns"] = json!(own_patterns);
    if target == member {
        let (total, _lines) = state
            .benevolence
            .standing_for(&target)
            .map_err(server_error)?;
        answer["standing"] = json!(total);
    }
    Ok(Json(answer))
}

/// A member's Standing (§3): the total read from
/// `standing.jsonl`, and their lines. Public by default — the
/// ledger is the kingdom's public record of witnessed acts.
/// The answer also names the target's mint-suspension standing
/// at this moment (§3.5.6): `mint_suspended`, and the record
/// itself or null.
async fn standing(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let (_member, now) = member(&state, &headers)?;
    let target = target_member(&state, &query)?;
    let (total, lines) = state
        .benevolence
        .standing_for(&target)
        .map_err(server_error)?;
    let lines: Vec<Value> = lines.iter().map(standing_json).collect();
    let suspension = state.benevolence.suspension_standing_at(&target, now);
    Ok(Json(json!({
        "member": target,
        "total": total,
        "lines": lines,
        "mint_suspended": suspension.is_some(),
        "suspension": suspension.map(|record| suspension_json(&record)),
    })))
}

/// The member named by a request body's `member` field, read
/// the `target_member` way: the name must stand in this house.
fn body_target_member(state: &AppState, raw: &str) -> Result<String, ApiError> {
    let target = raw.trim().to_lowercase();
    if !state.accounts.member_exists(&target) {
        return Err(api_error(
            StatusCode::NOT_FOUND,
            format!("No member named '{target}' stands in this house."),
        ));
    }
    Ok(target)
}

/// The Round Table's mint suspensions (§3.5.6), newest first:
/// the record is public, like every exercise of the Table's
/// power.
async fn list_suspensions(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let (_member, _now) = member(&state, &headers)?;
    let mut suspensions = state.benevolence.suspensions().map_err(server_error)?;
    suspensions.reverse();
    let suspensions: Vec<Value> = suspensions.iter().map(suspension_json).collect();
    Ok(Json(json!({ "suspensions": suspensions })))
}

#[derive(Deserialize)]
struct SuspendRequest {
    #[serde(default)]
    member: String,
    #[serde(default)]
    reason: String,
}

/// Suspend a member's mint (§3.5.6): a seated member of the
/// Round Table only — the seat is the caller's credential for
/// this power, checked before the record is written.
async fn suspend_mint(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<SuspendRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let seated = state.table.is_seated(&member).map_err(server_error)?;
    if !seated {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only a seated member of the Round Table can suspend a mint.",
        ));
    }
    let target = body_target_member(&state, &request.member)?;
    let suspension = state
        .benevolence
        .suspend_mint(&target, &member, &request.reason, now)
        .map_err(bad_request)?;
    Ok(Json(suspension_json(&suspension)))
}

#[derive(Deserialize)]
struct LiftRequest {
    #[serde(default)]
    member: String,
}

/// Lift a member's mint suspension (§3.5.6): seated members of
/// the Round Table only, as with the laying.
async fn lift_suspension(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<LiftRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let seated = state.table.is_seated(&member).map_err(server_error)?;
    if !seated {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only a seated member of the Round Table can lift a mint suspension.",
        ));
    }
    let target = body_target_member(&state, &request.member)?;
    let suspension = state
        .benevolence
        .lift_mint_suspension(&target, &member, now)
        .map_err(bad_request)?;
    Ok(Json(suspension_json(&suspension)))
}

#[derive(Deserialize)]
struct PatternRequest {
    #[serde(default)]
    note: String,
}

/// Mark one of the caller's own closed acts as a pattern
/// (§6.3): the pattern files into the kingdom's knowledge
/// commons, signed by its writer, and mints nothing.
async fn mark_pattern(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<PatternRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let pattern = state
        .benevolence
        .mark_pattern(&state.accounts, &member, &id, &request.note, now)
        .map_err(store_error)?;
    let act = state
        .benevolence
        .act_by_id(&pattern.act_id)
        .map_err(server_error)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "No such act."))?;
    Ok(Json(pattern_json(&pattern, &act)))
}

/// The patterns shelf (§6.3): every pattern on the record,
/// newest first — the kingdom's knowledge commons, readable
/// by every member.
async fn list_patterns(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let (_member, _now) = member(&state, &headers)?;
    let patterns = state.benevolence.patterns().map_err(server_error)?;
    let patterns: Vec<Value> = patterns
        .iter()
        .map(|(pattern, act)| pattern_json(pattern, act))
        .collect();
    Ok(Json(json!({ "patterns": patterns })))
}

fn parse_seed_gift(raw: &str) -> Option<crate::seeds::Gift> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "time" => Some(crate::seeds::Gift::Time),
        "talent" => Some(crate::seeds::Gift::Talent),
        "treasure" => Some(crate::seeds::Gift::Treasure),
        _ => None,
    }
}

fn gift_answer(state: &AppState, member: &str, gift: crate::seeds::Gift) -> Option<String> {
    let set = state.seeds.completed_for(member).ok()??;
    set.seeds
        .iter()
        .find(|seed| seed.gift == gift)
        .and_then(|seed| seed.answer.as_ref())
        .and_then(|answer| {
            if answer.kind == crate::seeds::AnswerKind::Text {
                Some(answer.body.clone())
            } else {
                None
            }
        })
}

fn single_gift_entry(state: &AppState, member: &str, gift_raw: &str) -> Result<Value, ApiError> {
    let gift_enum = parse_seed_gift(gift_raw);
    let (gift_str, label, answer) = match gift_enum {
        Some(g) => (
            g.label().to_lowercase(),
            g.label().to_string(),
            gift_answer(state, member, g),
        ),
        None => (
            gift_raw.trim().to_lowercase(),
            gift_raw.trim().to_uppercase(),
            None,
        ),
    };
    let reading = state
        .benevolence
        .gift_reading(member)
        .map_err(server_error)?;
    let entry_reading = reading
        .into_iter()
        .find(|(g, _, _)| *g == gift_str)
        .map(|(_, o, c)| (o, c))
        .unwrap_or((None, None));
    Ok(gift_entry_json(
        &gift_str,
        &label,
        answer.as_deref(),
        &entry_reading,
    ))
}

async fn list_gifts(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let (member, _now) = member(&state, &headers)?;
    let reading = state
        .benevolence
        .gift_reading(&member)
        .map_err(server_error)?;
    let mut gifts = Vec::new();
    for gift in crate::seeds::Gift::all() {
        let gift_str = gift.label().to_lowercase();
        let answer = gift_answer(&state, &member, gift);
        let entry_reading = reading
            .iter()
            .find(|(g, _, _)| *g == gift_str)
            .map(|(_, o, c)| (o.clone(), c.clone()))
            .unwrap_or((None, None));
        gifts.push(gift_entry_json(
            &gift_str,
            gift.label(),
            answer.as_deref(),
            &entry_reading,
        ));
    }
    Ok(Json(json!({ "member": member, "gifts": gifts })))
}

#[derive(Deserialize)]
struct LightRequest {
    #[serde(default)]
    board: Option<String>,
    #[serde(default)]
    band: String,
}

async fn light_gift(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(gift): Path<String>,
    body: Option<Json<LightRequest>>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let (board, band) = match body {
        Some(Json(req)) => (req.board, req.band),
        None => (None, String::new()),
    };
    let answer = parse_seed_gift(&gift).and_then(|g| gift_answer(&state, &member, g));
    let Some(answer_text) = answer else {
        return Err(bad_request(
            crate::benevolence::GIFT_NO_WORDS_WORDS.to_string(),
        ));
    };
    state
        .benevolence
        .light_gift(
            &state.accounts,
            &member,
            &gift,
            &answer_text,
            board.as_deref(),
            &band,
            now,
        )
        .map_err(store_error)?;
    let entry = single_gift_entry(&state, &member, &gift)?;
    Ok(Json(entry))
}

async fn rest_gift(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(gift): Path<String>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    state
        .benevolence
        .rest_gift(&state.accounts, &member, &gift, now)
        .map_err(store_error)?;
    let entry = single_gift_entry(&state, &member, &gift)?;
    Ok(Json(entry))
}

// ── Hearths (§6, B3) ────────────────────────────────────────

/// The hearths on the record: standing hearths first, in
/// record order, then the fallen — the fallen read too, their
/// history stays readable (§6.4). A `?place=` query filters
/// folded against the hearths' boards.
async fn list_hearths(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let (_member, _now) = member(&state, &headers)?;
    let hearths = state
        .benevolence
        .hearths(query.get("place").map(String::as_str))
        .map_err(server_error)?;
    let hearths: Vec<Value> = hearths.iter().map(hearth_json).collect();
    Ok(Json(json!({ "hearths": hearths })))
}

#[derive(Deserialize)]
struct RaiseHearthRequest {
    #[serde(default)]
    place: Option<String>,
    #[serde(default)]
    name: String,
    #[serde(default)]
    neighborhood: String,
    #[serde(default)]
    about: String,
}

/// Raise a hearth (§6.2): the caller stands as its steward,
/// on a board that already stands, UNPROVEN until a visit
/// proves it.
async fn raise_hearth(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<RaiseHearthRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let hearth = state
        .benevolence
        .raise_hearth(
            &state.accounts,
            &member,
            request.place.as_deref(),
            &request.name,
            &request.neighborhood,
            &request.about,
            now,
        )
        .map_err(store_error)?;
    Ok(Json(hearth_json(&hearth)))
}

/// Prove a hearth by a visit (§6.2): a member who is neither
/// its steward nor the steward's inviter witnesses that the
/// org is real, at its place, doing its work.
async fn witness_hearth(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let hearth = state
        .benevolence
        .witness_hearth(&state.accounts, &member, &id, now)
        .map_err(store_error)?;
    Ok(Json(hearth_json(&hearth)))
}

#[derive(Deserialize)]
struct FallHearthRequest {
    #[serde(default)]
    reason: String,
}

/// Mark a hearth FALLEN (§6.4): a seated member of the Round
/// Table only — the seat is the caller's credential for this
/// power, checked before the record is written, as with the
/// mint suspension.
async fn fall_hearth(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<FallHearthRequest>,
) -> ApiResult<Value> {
    let (member, now) = member(&state, &headers)?;
    let seated = state.table.is_seated(&member).map_err(server_error)?;
    if !seated {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only a seated member of the Round Table can mark a hearth fallen.",
        ));
    }
    let hearth = state
        .benevolence
        .fall_hearth(&member, &id, &request.reason, now)
        .map_err(store_error)?;
    Ok(Json(hearth_json(&hearth)))
}
