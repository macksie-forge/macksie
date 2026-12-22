//! Proof routes — the fact-checking app (app #35; design: `crate::proof`).
//!
//! IDENTITY: every road takes the member from the accounts session
//! (`Authorization: Bearer`), never a name in a body. Unsaved
//! trolls may read; asking, bringing evidence, marking solid, and
//! voting need a saved (named) account, like Tally.
//!
//! THE VOTE IS A TALLY POLL. A claim's poll lives in the Tally store
//! and every vote lands there through the same `cast_vote`
//! (one member, one vote, keyed by the session). This file keeps no
//! votes. Voting stays shut until the claim holds evidence — the
//! gate is `evidence_gate`, which Tally's own vote road also calls,
//! so the poll cannot be voted early through either door.
//!
//! STAMPS: only a founding account (knight or dame — marked by the
//! operator's command line, never by a request) stamps. No source,
//! no stamp is enforced in the store.
//!
//! No road here orders by marks, votes, or talk. Time order only.

use super::comments::{require_unfrozen, session_member};
use super::tally::view as poll_view;
use crate::proof::{self, Claim, Evidence, NewClaim, NewEvidence};
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use crate::tally::{self, Answer, Attach, NewChoice, NewPoll};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub const SENTENCE: &str =
    "People bring claims here. Together we find the proof and stamp the answer.";
const DAY: u64 = 86_400;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/proof/home", get(home))
        .route("/api/v1/proof/claims", post(ask))
        .route("/api/v1/proof/claims/{id}", get(read))
        .route("/api/v1/proof/claims/{id}/evidence", post(add_evidence))
        .route(
            "/api/v1/proof/claims/{id}/evidence/{evidence_id}/solid",
            post(mark_solid),
        )
        .route("/api/v1/proof/claims/{id}/vote", post(vote))
        .route("/api/v1/proof/claims/{id}/stamp", post(stamp))
        .route("/api/v1/proof/claims/{id}/reopen", post(reopen))
        .route("/api/v1/proof/book", get(book))
        .route("/api/v1/proof/checked-today", get(checked_today))
        .route("/api/v1/proof/by-post/{post_id}", get(by_post))
        .route("/api/v1/proof/wall/{member}", get(wall))
        .with_state(state)
}

fn now() -> Result<u64, ApiError> {
    now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))
}

fn internal(error: String) -> ApiError {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, error)
}

fn bad(error: String) -> ApiError {
    api_error(StatusCode::BAD_REQUEST, error)
}

fn not_found() -> ApiError {
    api_error(StatusCode::NOT_FOUND, "No such claim stands here.")
}

/// Unsaved trolls read, but never ask, bring evidence, mark, or
/// vote — the Tally rule. A saved troll is a member account.
fn require_member(state: &AppState, member: &str) -> Result<(), ApiError> {
    require_unfrozen(state, member)?;
    if state.accounts.is_troll_state(member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Save your troll with a name and a password to take part in Proof.",
        ));
    }
    Ok(())
}

/// Voting unlocks only once the claim has evidence. Called by both
/// Proof's vote road and Tally's own vote road for a claim's poll.
/// Returns Ok for every poll that is not a claim's.
pub(crate) fn evidence_gate(state: &AppState, poll: &tally::Poll) -> Result<(), ApiError> {
    let Some(attach) = &poll.attach else {
        return Ok(());
    };
    if attach.surface != "proof" {
        return Ok(());
    }
    let count = state
        .proof
        .evidence_count(&attach.target_id)
        .map_err(internal)?;
    if count == 0 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Voting opens once someone brings evidence.",
        ));
    }
    Ok(())
}

fn evidence_view(e: &Evidence, caller: &str) -> Value {
    json!({
        "evidence_id": e.evidence_id,
        "member": e.member,
        "kind": e.kind,
        "kind_label": proof::kind_label(&e.kind),
        "url": e.url,
        "note": e.note,
        "added_at_unix": e.added_at_unix,
        "solid_count": e.solid_by.len(),
        "solid_by_me": e.solid_by.contains(caller),
    })
}

fn stamp_view(s: &proof::Stamp) -> Value {
    json!({
        "stamp_id": s.stamp_id,
        "verdict": s.verdict,
        "stamped_by": s.stamped_by,
        "stamped_at_unix": s.stamped_at_unix,
        "key_evidence": s.key_evidence,
        "note": s.note,
        "people_at_stamp": s.people_at_stamp,
        "reopened_at_unix": s.reopened_at_unix,
        "reopened_by": s.reopened_by,
        "reopened_with": s.reopened_with,
    })
}

/// The people's count in plain words: voters and one number per word.
fn people(poll: &tally::Poll) -> Value {
    let counted = tally::count(poll);
    let mut out = json!({ "voters": poll.votes.len() });
    if let Some(rows) = counted["choices"].as_array() {
        for row in rows {
            if let (Some(label), Some(n)) = (row["label"].as_str(), row["votes"].as_u64()) {
                out[label.to_lowercase()] = json!(n);
            }
        }
    }
    out
}

fn current_poll(state: &AppState, claim: &Claim, now: u64) -> Option<tally::Poll> {
    state.tally.get(&claim.poll_id, now).ok().flatten()
}

/// A short card for lists: the claim, its stamp, the people's count.
fn card(state: &AppState, claim: &Claim, now: u64) -> Value {
    let poll = current_poll(state, claim, now);
    json!({
        "claim_id": claim.claim_id,
        "text": claim.text,
        "asker": claim.asker,
        "created_at_unix": claim.created_at_unix,
        "status": if claim.is_settled() { "settled" } else { "gathering" },
        "stamp": claim.current_stamp().map(stamp_view),
        "evidence_count": claim.evidence.len(),
        "ever_stamped": !claim.stamps.is_empty(),
        "people": poll.as_ref().map(people),
        "from_plaza": claim.plaza_post_id.is_some(),
    })
}

/// One claim in full. Evidence is newest-first and the order never
/// changes by marks. The stamp and the people's count are both here.
fn full(state: &AppState, claim: &Claim, caller: &str, now: u64) -> Value {
    let poll = current_poll(state, claim, now);
    let evidence: Vec<Value> = claim
        .evidence
        .iter()
        .rev()
        .map(|e| evidence_view(e, caller))
        .collect();
    let history: Vec<Value> = claim.stamps.iter().rev().map(stamp_view).collect();
    let mut value = card(state, claim, now);
    value["context"] = json!(claim.context);
    value["plaza_post_id"] = json!(claim.plaza_post_id);
    value["evidence"] = json!(evidence);
    value["history"] = json!(history);
    value["vote_unlocked"] = json!(!claim.evidence.is_empty());
    value["vote_note"] = json!(if claim.evidence.is_empty() {
        "Voting opens once someone brings evidence."
    } else {
        "One member, one vote. The count is a count."
    });
    value["poll"] = poll
        .as_ref()
        .map(|p| poll_view(p, caller))
        .unwrap_or(Value::Null);
    value["discussion"] = json!(format!("/api/v1/proof/claims/{}/comments", claim.claim_id));
    value["centre_note"] = json!(
        "Proof checks claims about the world. Claims about members, and anything that is really a moderation case, belong to the Centre."
    );
    value
}

fn load(state: &AppState, id: &str) -> Result<Claim, ApiError> {
    state.proof.get(id).map_err(internal)?.ok_or_else(not_found)
}

#[derive(Deserialize)]
struct AskRequest {
    #[serde(flatten)]
    claim: NewClaim,
}

/// ASK. With `plaza_post_id` this is Plaza's "Check this": the post
/// must stand, its words come along as the context, and a claim
/// with no words of its own takes the post's opening.
async fn ask(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<AskRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_member(&state, &member)?;
    let mut new = request.claim;
    if let Some(post_id) = new.plaza_post_id.clone().filter(|p| !p.trim().is_empty()) {
        let post = state
            .plaza
            .post_by_id(&post_id)
            .map_err(internal)?
            .filter(|p| !p.held)
            .ok_or_else(|| bad("That Plaza post does not stand.".to_string()))?;
        new.plaza_topic_id = Some(post.topic_id.clone());
        if new.context.trim().is_empty() {
            new.context = post.body.chars().take(1_500).collect();
        }
        if new.text.trim().is_empty() {
            let opening: String = post.body.chars().take(240).collect();
            new.text = format!("Is it true that: {}", opening.trim());
        }
    }
    let claim_id = uuid::Uuid::new_v4().to_string();
    // The vote is a Tally poll, asked by the house: no member can
    // close, pin, or reshape it.
    let poll = state
        .tally
        .create_poll(
            proof::HOUSE,
            NewPoll {
                question: new.text.trim().chars().take(400).collect(),
                kind: "pick_one".to_string(),
                yes_no: false,
                choices: proof::POLL_WORDS
                    .iter()
                    .map(|w| NewChoice {
                        label: (*w).to_string(),
                        photo: None,
                    })
                    .collect(),
                closes_in: Some("never".to_string()),
                allow_change: true,
                named: false,
                hide_until_voted: false,
                attach: Some(Attach {
                    surface: "proof".to_string(),
                    target_id: claim_id.clone(),
                }),
            },
            None,
            now,
        )
        .map_err(bad)?;
    let claim = state
        .proof
        .ask(&member, new, claim_id, poll.poll_id, now)
        .map_err(bad)?;
    Ok(Json(full(&state, &claim, &member, now)))
}

async fn read(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    Ok(Json(full(&state, &load(&state, &id)?, &member, now)))
}

async fn add_evidence(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<NewEvidence>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_member(&state, &member)?;
    state
        .proof
        .add_evidence(&id, &member, request, now)
        .map_err(|error| {
            if error.contains("No such claim") {
                not_found()
            } else {
                bad(error)
            }
        })?;
    Ok(Json(full(&state, &load(&state, &id)?, &member, now)))
}

#[derive(Deserialize)]
struct SolidRequest {
    solid: bool,
}

async fn mark_solid(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, evidence_id)): Path<(String, String)>,
    Json(request): Json<SolidRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_member(&state, &member)?;
    let claim = state
        .proof
        .mark_solid(&id, &evidence_id, &member, request.solid)
        .map_err(bad)?;
    Ok(Json(full(&state, &claim, &member, now)))
}

#[derive(Deserialize)]
struct VoteRequest {
    /// `true`, `false`, `mixed`, or `unproven`.
    vote: String,
}

/// VOTE: the word becomes the Tally choice, and the vote is cast by
/// the Tally store, keyed by the session's account name.
async fn vote(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<VoteRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_member(&state, &member)?;
    let claim = load(&state, &id)?;
    let poll = current_poll(&state, &claim, now).ok_or_else(not_found)?;
    evidence_gate(&state, &poll)?;
    let word = request.vote.trim().to_lowercase();
    let choice = poll
        .approved_choices()
        .find(|c| c.label.to_lowercase() == word)
        .ok_or_else(|| bad("Vote True, False, Mixed, or Unproven.".to_string()))?;
    state
        .tally
        .cast_vote(
            &poll.poll_id,
            &member,
            Answer::Choices(vec![choice.id.clone()]),
            now,
        )
        .map_err(bad)?;
    Ok(Json(full(&state, &claim, &member, now)))
}

#[derive(Deserialize)]
struct StampRequest {
    verdict: String,
    #[serde(default)]
    key_evidence: Vec<String>,
    #[serde(default)]
    note: String,
}

/// STAMP. Knights and dames only (a founding account); no source,
/// no stamp (the store refuses a stamp without linked evidence).
/// When the claim was carried from a Plaza post, a verdict card
/// posts back there as a reply.
async fn stamp(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<StampRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_member(&state, &member)?;
    // Founding accounts are marked only by the operator's command
    // line. Round Table seats are not used: sitting is voluntary,
    // so a seat is self-assigned.
    if !state.accounts.is_founding(&member) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "Only a knight or dame of the Round Table can stamp a verdict.",
        ));
    }
    let claim = load(&state, &id)?;
    let counted = current_poll(&state, &claim, now)
        .map(|p| people(&p))
        .unwrap_or(Value::Null);
    let stamped = state
        .proof
        .stamp(
            &id,
            &member,
            &request.verdict,
            request.key_evidence,
            &request.note,
            counted,
            now,
        )
        .map_err(|error| {
            let status = if error.contains("already wears") {
                StatusCode::CONFLICT
            } else {
                StatusCode::BAD_REQUEST
            };
            api_error(status, error)
        })?;
    let card_posted = post_verdict_card(&state, &stamped, now);
    let mut out = full(&state, &stamped, &member, now);
    out["plaza_card_posted"] = json!(card_posted);
    Ok(Json(out))
}

/// "Going around: [claim] — FALSE. See the proof →" as a Plaza reply
/// under the post the claim came from. Only claims born from a Plaza
/// post carry a card back (there is no other single Plaza spot that
/// would be the right one). A post that cannot take a reply (held,
/// or itself a reply) hands the card to its parent post instead, and
/// a refusal never undoes the stamp.
fn post_verdict_card(state: &AppState, claim: &Claim, now: u64) -> bool {
    let (Some(post_id), Some(stamp)) = (&claim.plaza_post_id, claim.current_stamp()) else {
        return false;
    };
    let Ok(Some(post)) = state.plaza.post_by_id(post_id) else {
        return false;
    };
    let (topic, parent) = match &post.parent_post_id {
        Some(root) => (post.topic_id.clone(), root.clone()),
        None => (post.topic_id.clone(), post.post_id.clone()),
    };
    let claim_text: String = claim.text.chars().take(200).collect();
    let body = format!(
        "Going around: {claim_text} — {}. See the proof → #/proof/{}",
        stamp.verdict, claim.claim_id
    );
    state
        .plaza
        .create_post_reply(
            topic,
            parent,
            &state.plaza_publisher_identity,
            body,
            now,
            &state.device_keys,
        )
        .is_ok()
}

#[derive(Deserialize)]
struct ReopenRequest {
    evidence: NewEvidence,
}

/// REOPEN: any saved member, with new evidence in the same act.
async fn reopen(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<ReopenRequest>,
) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    require_member(&state, &member)?;
    let claim = state
        .proof
        .reopen(&id, &member, request.evidence, now)
        .map_err(|error| {
            if error.contains("No such claim") {
                not_found()
            } else {
                bad(error)
            }
        })?;
    Ok(Json(full(&state, &claim, &member, now)))
}

/// The home: newest claims, claims gathering now, recently settled.
/// Time order only — never ranked by heat.
async fn home(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now()?;
    let member = session_member(&state, &headers, now)?;
    let claims = state.proof.all().map_err(internal)?;
    let mut newest: Vec<&Claim> = claims.iter().collect();
    newest.sort_by_key(|c| std::cmp::Reverse(c.created_at_unix));
    // "Gathering now": not settled, newest activity (a claim or a
    // piece of evidence) first. Activity time, not activity amount.
    let last_move = |c: &Claim| {
        c.evidence.last().map_or(c.created_at_unix, |e| {
            e.added_at_unix.max(c.created_at_unix)
        })
    };
    let mut gathering: Vec<&Claim> = claims.iter().filter(|c| !c.is_settled()).collect();
    gathering.sort_by_key(|c| std::cmp::Reverse(last_move(c)));
    let mut settled: Vec<&Claim> = claims.iter().filter(|c| c.is_settled()).collect();
    settled.sort_by_key(|c| std::cmp::Reverse(c.settled_at()));
    let show = |list: Vec<&Claim>| -> Vec<Value> {
        list.into_iter()
            .take(50)
            .map(|c| card(&state, c, now))
            .collect()
    };
    let mine: Vec<&Claim> = newest
        .iter()
        .copied()
        .filter(|c| c.asker == member)
        .collect();
    Ok(Json(json!({
        "sentence": SENTENCE,
        "order": "Newest first. Never ranked by heat, votes, or talk.",
        "verdicts": proof::VERDICTS,
        "kinds": proof::KINDS.iter().map(|k| json!({"kind": k, "label": proof::kind_label(k)})).collect::<Vec<_>>(),
        "newest": show(newest),
        "gathering_now": show(gathering),
        "recently_settled": show(settled),
        "mine": show(mine),
    })))
}

#[derive(Deserialize)]
struct BookQuery {
    q: Option<String>,
}

/// The Book of Proof: every claim that has ever worn a stamp,
/// searchable, newest stamp first. A reopened claim stays in the
/// Book with its whole history.
async fn book(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<BookQuery>,
) -> ApiResult<Value> {
    let now = now()?;
    session_member(&state, &headers, now)?;
    let needle = query
        .q
        .as_deref()
        .map(|q| q.trim().to_lowercase())
        .filter(|q| !q.is_empty());
    let mut entries: Vec<Claim> = state
        .proof
        .all()
        .map_err(internal)?
        .into_iter()
        .filter(|c| !c.stamps.is_empty())
        .filter(|c| {
            needle.as_ref().is_none_or(|n| {
                c.text.to_lowercase().contains(n)
                    || c.context.to_lowercase().contains(n)
                    || c.stamps.iter().any(|s| s.verdict.to_lowercase() == *n)
                    || c.evidence.iter().any(|e| e.note.to_lowercase().contains(n))
            })
        })
        .collect();
    entries.sort_by_key(|c| std::cmp::Reverse(c.stamps.last().map(|s| s.stamped_at_unix)));
    Ok(Json(json!({
        "title": "The Book of Proof",
        "sentence": "Every settled claim, kept forever, with every stamp it ever wore.",
        "claims": entries.iter().map(|c| {
            let mut v = card(&state, c, now);
            v["history"] = json!(c.stamps.iter().rev().map(stamp_view).collect::<Vec<_>>());
            v
        }).collect::<Vec<_>>(),
    })))
}

/// "Checked today": the verdicts stamped in the last day, newest
/// first. A plain list the Herald can print as a column — no
/// ranking by anything.
async fn checked_today(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now()?;
    session_member(&state, &headers, now)?;
    let since = now.saturating_sub(DAY);
    let mut today: Vec<Claim> = state
        .proof
        .all()
        .map_err(internal)?
        .into_iter()
        .filter(|c| c.settled_at().is_some_and(|at| at >= since))
        .collect();
    today.sort_by_key(|c| std::cmp::Reverse(c.settled_at()));
    Ok(Json(json!({
        "title": "Checked today",
        "claims": today.iter().map(|c| card(&state, c, now)).collect::<Vec<_>>(),
    })))
}

/// Claims carried from one Plaza post — so the post can show its
/// checks and "Check this" can say it is already in Proof.
async fn by_post(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(post_id): Path<String>,
) -> ApiResult<Value> {
    let now = now()?;
    session_member(&state, &headers, now)?;
    let mut claims: Vec<Claim> = state
        .proof
        .all()
        .map_err(internal)?
        .into_iter()
        .filter(|c| c.plaza_post_id.as_deref() == Some(post_id.as_str()))
        .collect();
    claims.sort_by_key(|c| std::cmp::Reverse(c.created_at_unix));
    Ok(Json(json!({
        "claims": claims.iter().map(|c| card(&state, c, now)).collect::<Vec<_>>(),
    })))
}

/// A member's Wall shelf: verdict cards for the settled claims
/// they brought evidence to, newest verdict first.
async fn wall(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(who): Path<String>,
) -> ApiResult<Value> {
    let now = now()?;
    session_member(&state, &headers, now)?;
    let mut settled: Vec<Claim> = state
        .proof
        .all()
        .map_err(internal)?
        .into_iter()
        .filter(|c| c.is_settled() && c.evidence.iter().any(|e| e.member == who))
        .collect();
    settled.sort_by_key(|c| std::cmp::Reverse(c.settled_at()));
    let cards: Vec<Value> = settled
        .iter()
        .map(|c| {
            let mut v = card(&state, c, now);
            v["their_evidence"] = json!(
                c.evidence
                    .iter()
                    .filter(|e| e.member == who)
                    .map(|e| json!({
                        "evidence_id": e.evidence_id,
                        "kind_label": proof::kind_label(&e.kind),
                        "key": c.current_stamp().is_some_and(|s| s.key_evidence.contains(&e.evidence_id)),
                    }))
                    .collect::<Vec<_>>()
            );
            v
        })
        .collect();
    Ok(Json(json!({ "member": who, "verdict_cards": cards })))
}
