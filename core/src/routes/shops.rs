//! The Shops + the Pulse routes (PULSE.md §§2, 6) — the
//! kingdom's promotion layer on the member's own Core.
//!
//! Every handler resolves the member from the accounts access
//! token (the `session_member` pattern of `routes::table`) and
//! acts only as that member: a keeper tends their own shop
//! through the accounts door (`POST /api/v1/accounts/shop`,
//! see `routes::accounts`); these roads are the marketplace
//! itself — every open shop stood in a row, the asks buyers
//! lay on a shelf and the answers sellers speak, the
//! announcements a keeper posts, and the Pulse: the river of
//! announcements from exactly the shops the asking member
//! follows.
//!
//! The print road's law is kept in the shapes themselves: a
//! listing's seller-private fulfillment note is stripped from
//! every public view of a shop, and an order is spoken two
//! ways — the seller's view carries the note (their reminder
//! to fulfill by hand), the buyer's never does.
//!
//! Local listener only, deliberately, like the Table: these
//! paths are exempt from the node bearer <redacted> (see
//! `is_auth_exempt` in `server.rs`) because the member's own
//! access token is the credential, checked in every handler.
//! The paths are exact; anything longer stays behind the
//! dashboard token, fail-closed.

use crate::accounts::ShopKeeping;
use crate::server::AppState;
use crate::server::util::{ApiError, ApiResult, api_error, now_unix};
use crate::shop::order_json;
use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/v1/shops", get(list_shops))
        .route("/api/v1/shops/order", post(place_order))
        .route("/api/v1/shops/order/answer", post(answer_order))
        .route("/api/v1/shops/mine", get(my_orders))
        .route("/api/v1/shops/announce", post(announce))
        .route("/api/v1/pulse", get(pulse))
        .with_state(state)
}

/// The member behind the presented access token — the same
/// resolution the Table performs. One vague 401 for every
/// failure: these routes must not become an oracle for which
/// tokens or names are real.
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

fn store_error(error: String) -> ApiError {
    api_error(StatusCode::INTERNAL_SERVER_ERROR, error)
}

/// A shop as the world may see it: the keeper's name, the
/// sign, the door, and the listings with the seller-private
/// fulfillment note stripped — the note is not in the JSON at
/// all.
fn public_shop_json(member: &str, keeping: &ShopKeeping) -> Value {
    let listings: Vec<Value> = keeping
        .listings
        .iter()
        .map(|listing| {
            json!({
                "id": listing.id,
                "title": listing.title,
                "words": listing.words,
                "price_cents": listing.price_cents,
                "kind": listing.kind,
            })
        })
        .collect();
    json!({
        "member": member,
        "sign": keeping.sign,
        "open": keeping.open,
        "pay_words": keeping.pay_words,
        "listings": listings,
    })
}

/// Every open shop stood in a row — or, with `?member=<name>`,
/// that one shop: an open shop in its public view; a shut
/// shop as the shutter it honestly is (its listings stay in
/// the keeper's record, not on the street).
async fn list_shops(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let _member = session_member(&state, &headers, now)?;
    if let Some(name) = query.get("member") {
        let name = name.trim().to_lowercase();
        let keeping = state.accounts.shop(&name);
        return match keeping {
            None => Err(api_error(
                StatusCode::NOT_FOUND,
                "No shop stands under that name.",
            )),
            Some(keeping) if keeping.open => Ok(Json(public_shop_json(&name, &keeping))),
            Some(keeping) => Ok(Json(json!({
                "member": name,
                "sign": keeping.sign,
                "open": false,
                "listings": [],
            }))),
        };
    }
    let shops: Vec<Value> = state
        .accounts
        .all_shops()
        .into_iter()
        .filter(|(_, keeping)| keeping.open)
        .map(|(member, keeping)| public_shop_json(&member, &keeping))
        .collect();
    Ok(Json(json!({ "shops": shops })))
}

#[derive(Deserialize)]
struct OrderRequest {
    shop: String,
    listing_id: String,
    #[serde(default)]
    words: String,
}

/// Ask for a listing: the buyer asks, with words of their own.
/// The shop must stand, its door must stand open, the listing
/// must stand on its shelf, and no one orders from their own
/// shop. The answer is the order as the buyer may see it —
/// the fulfillment note never rides it.
async fn place_order(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<OrderRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let shop_name = request.shop.trim().to_lowercase();
    if shop_name == member {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Your own shop needs no order from you.",
        ));
    }
    let keeping = state
        .accounts
        .shop(&shop_name)
        .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "No shop stands under that name."))?;
    if !keeping.open {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "That shop's door is shut.",
        ));
    }
    let listing = keeping
        .listings
        .iter()
        .find(|listing| listing.id == request.listing_id)
        .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "No such listing on that shop."))?;
    let order = state
        .shops
        .place_order(
            &shop_name,
            &listing.id,
            &listing.title,
            listing.price_cents,
            listing.printful.clone(),
            &member,
            &request.words,
            now,
        )
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(buyer_order_json(&state, &order)))
}

/// The buyer's view of one order: the shared order shape plus,
/// once the seller has agreed (or the order is done), the
/// seller's payment words from their shop keeping. Before an
/// agreement the words are not in the buyer's JSON at all — the
/// same discipline as the seller's fulfilment note, mirrored.
fn buyer_order_json(state: &AppState, order: &crate::shop::ShopOrder) -> Value {
    let mut view = order_json(order, false);
    if matches!(
        order.state,
        crate::shop::OrderState::Agreed | crate::shop::OrderState::Done
    ) && let Some(keeping) = state.accounts.shop(&order.shop)
        && let Some(words) = keeping.pay_words
        && !words.trim().is_empty()
    {
        view["pay_words"] = json!(words);
    }
    view
}

#[derive(Deserialize)]
struct AnswerRequest {
    order_id: u64,
    answer: String,
}

/// The seller answers an ask: asked → agreed or declined,
/// agreed → done, and no other road (the store keeps the
/// state machine). The answer carries the listing's
/// fulfillment note when one stands — the seller's reminder,
/// spoken only to the seller.
async fn answer_order(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<AnswerRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let order = state
        .shops
        .answer_order(request.order_id, &member, &request.answer, now)
        .map_err(|error| {
            // An order that was never placed is a 404 — the
            // same answer the shop's order read gives for its
            // ghost; every other plain refusal is a 400
            // (Lane A 500-sweep, 2026-12-03).
            if error == "No order by that number" {
                api_error(StatusCode::NOT_FOUND, error)
            } else {
                api_error(StatusCode::BAD_REQUEST, error)
            }
        })?;
    Ok(Json(order_json(&order, true)))
}

/// The member's own noticeboard: the asks on their shop (with
/// their fulfillment notes, theirs to read) and the asks they
/// have made (without anyone's notes), each newest first.
async fn my_orders(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let (orders_in, orders_out) = state.shops.orders_for(&member).map_err(store_error)?;
    Ok(Json(json!({
        "member": member,
        "orders_in": orders_in.iter().map(|order| order_json(order, true)).collect::<Vec<_>>(),
        "orders_out": orders_out.iter().map(|order| buyer_order_json(&state, order)).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
struct AnnounceRequest {
    title: String,
    #[serde(default)]
    words: String,
    #[serde(default)]
    listing_id: Option<String>,
}

/// Speak an announcement for the member's own shop: the shop
/// must stand, and its door must stand open — a shut shop does
/// not call out to the street.
async fn announce(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<AnnounceRequest>,
) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let keeping = state
        .accounts
        .shop(&member)
        .ok_or_else(|| api_error(StatusCode::BAD_REQUEST, "You keep no shop to announce for."))?;
    if !keeping.open {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "Your shop's door is shut — open it before you announce.",
        ));
    }
    if let Some(listing_id) = &request.listing_id
        && !keeping
            .listings
            .iter()
            .any(|listing| &listing.id == listing_id)
    {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "No such listing on your shop.",
        ));
    }
    let announcement = state
        .shops
        .announce(
            &member,
            &request.title,
            &request.words,
            request.listing_id,
            now,
        )
        .map_err(|error| api_error(StatusCode::BAD_REQUEST, error))?;
    Ok(Json(json!(announcement)))
}

/// The Pulse: announcements from exactly the member shops the
/// asking member follows, newest first, at most a hundred.
/// Following is read from the member's own record at the
/// moment of asking, so letting go takes effect at once.
async fn pulse(State(state): State<Arc<AppState>>, headers: HeaderMap) -> ApiResult<Value> {
    let now = now_unix().map_err(|error| api_error(StatusCode::INTERNAL_SERVER_ERROR, error))?;
    let member = session_member(&state, &headers, now)?;
    let follows = state.accounts.pulse_follows(&member);
    let announcements = state.shops.pulse(&follows).map_err(store_error)?;
    Ok(Json(json!({ "announcements": announcements })))
}
