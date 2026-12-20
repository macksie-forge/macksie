//! THE SHOPS' LEDGER + THE PULSE (PULSE.md §§2, 6): the orders
//! members ask of each other's shops, and the announcements a
//! shop speaks to the members who chose to follow it.
//!
//! The shop keeping itself — sign, door, listings — rests on
//! the member's account record (`crate::accounts`), like the
//! Channels keeping. What rests here is what the shop gathers:
//! orders and announcements, in one file, `shops.json` (0600)
//! in the state dir, a GameStore-shaped file store: one
//! Mutex-guarded snapshot, written through on every change via
//! the atomic private-file helper.
//!
//! An order is an ask, not a till: the buyer asks, the seller
//! answers — agreed, declined, and in time done — and payment
//! is between buyer and seller directly; this ledger never
//! touches money and says so on its face. A print listing's
//! seller-private fulfillment note rides the order's record so
//! the seller's answer can carry it back to the seller as their
//! reminder to fulfill by hand; the buyer's view of an order
//! never carries it (the routes build the two views apart, and
//! the store's own `for_seller` flag keeps them apart here too).

use crate::{
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

pub const SHOPS_FILE: &str = "shops.json";

/// The widest words an order's ask or an announcement's body
/// may carry — the house's usual size for a spoken thing.
pub const WORDS_MAX_CHARS: usize = 600;
/// An announcement's title bound — a listing title's bound.
pub const TITLE_MAX_CHARS: usize = 80;
/// The Pulse's depth: the river shows its newest hundred.
pub const PULSE_MAX: usize = 100;

/// Where an order stands: asked, and the seller's answers.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OrderState {
    Asked,
    Agreed,
    Declined,
    Done,
}

impl OrderState {
    pub fn as_str(&self) -> &'static str {
        match self {
            OrderState::Asked => "asked",
            OrderState::Agreed => "agreed",
            OrderState::Declined => "declined",
            OrderState::Done => "done",
        }
    }
}

/// One ask on a shop's noticeboard. The listing's title and
/// price are snapshotted at the ask, so the ledger says what
/// was asked for even if the shelf is later re-tended.
/// `printful` is the seller-private fulfillment note,
/// snapshotted the same way; it is part of the record, and it
/// is the routes' law (and this store's view flag) that it
/// never reaches the buyer.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ShopOrder {
    pub id: u64,
    /// The shop keeper's member name.
    pub shop: String,
    pub listing_id: String,
    pub title: String,
    pub price_cents: u64,
    pub buyer: String,
    pub words: String,
    pub state: OrderState,
    pub at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub printful: Option<String>,
}

/// One announcement a shop has spoken (PULSE.md §1): a new
/// drop, a restock, a price change. It reaches exactly the
/// members who follow that shop — the Pulse route reads the
/// river through the asking member's own follow list.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Announcement {
    pub id: u64,
    /// The shop keeper's member name.
    pub shop: String,
    pub title: String,
    pub words: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listing_id: Option<String>,
    pub at: u64,
}

#[derive(Default, Deserialize, Serialize)]
struct ShopData {
    /// The next order/announcement id to hand out; the two
    /// share one sequence, so an id names one thing in this
    /// ledger. Zero only in a file that predates the counter.
    next_id: u64,
    #[serde(default)]
    orders: Vec<ShopOrder>,
    #[serde(default)]
    announcements: Vec<Announcement>,
}

/// File-backed store for the shops' orders and announcements.
pub struct ShopStore {
    path: PathBuf,
    data: Mutex<ShopData>,
}

fn load_json<T: for<'de> Deserialize<'de> + Default>(path: &Path, what: &str) -> AppResult<T> {
    if path.exists() {
        let bytes = crate::state_seal::read(path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
        serde_json::from_slice::<T>(&bytes)
            .map_err(|error| format!("Could not parse {what}: {error}"))
    } else {
        Ok(T::default())
    }
}

pub fn load_shop_store(base_dir: Option<&Path>) -> AppResult<ShopStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    ShopStore::load_from_path(dir.join(SHOPS_FILE))
}

impl ShopStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data: ShopData = load_json(&path, "the shops store")?;
        Ok(Self {
            path,
            data: Mutex::new(data),
        })
    }

    fn save(&self, data: &ShopData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the shops store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    fn next_id(data: &mut ShopData) -> u64 {
        let id = if data.next_id == 0 { 1 } else { data.next_id };
        data.next_id = id + 1;
        id
    }

    /// Record a buyer's ask on a shop. The routes have already
    /// stood the shop, its door, and the listing up (they hold
    /// the accounts record); the store snapshots what the ask
    /// was for and keeps the words within their bound.
    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    pub fn place_order(
        &self,
        shop: &str,
        listing_id: &str,
        title: &str,
        price_cents: u64,
        printful: Option<String>,
        buyer: &str,
        words: &str,
        now: u64,
    ) -> AppResult<ShopOrder> {
        if words.chars().count() > WORDS_MAX_CHARS {
            return Err("an ask is spoken in at most 600 letters".to_string());
        }
        let mut data = self
            .data
            .lock()
            .map_err(|_| "Shops lock failed".to_string())?;
        let id = Self::next_id(&mut data);
        let order = ShopOrder {
            id,
            shop: shop.to_string(),
            listing_id: listing_id.to_string(),
            title: title.to_string(),
            price_cents,
            buyer: buyer.to_string(),
            words: words.to_string(),
            state: OrderState::Asked,
            at: now,
            printful,
        };
        data.orders.push(order.clone());
        self.save(&data)?;
        Ok(order)
    }

    /// The seller answers an ask: asked → agreed or declined,
    /// agreed → done, and no other road. Only the shop's own
    /// keeper answers — the routes check the session, and the
    /// store checks the name on the order, where the record
    /// lives. Refusals are plain words.
    pub fn answer_order(
        &self,
        order_id: u64,
        seller: &str,
        answer: &str,
        _now: u64,
    ) -> AppResult<ShopOrder> {
        let mut data = self
            .data
            .lock()
            .map_err(|_| "Shops lock failed".to_string())?;
        let order = data
            .orders
            .iter_mut()
            .find(|order| order.id == order_id)
            .ok_or_else(|| "No order by that number".to_string())?;
        if order.shop != seller {
            return Err("Only the shop's keeper answers its asks".to_string());
        }
        let next = match (order.state, answer) {
            (OrderState::Asked, "agreed") => OrderState::Agreed,
            (OrderState::Asked, "declined") => OrderState::Declined,
            (OrderState::Agreed, "done") => OrderState::Done,
            (OrderState::Asked, _) => {
                return Err("An ask is answered 'agreed' or 'declined'".to_string());
            }
            (OrderState::Agreed, _) => {
                return Err("An agreed ask is answered 'done'".to_string());
            }
            _ => return Err("That ask is answered already".to_string()),
        };
        order.state = next;
        let order = order.clone();
        self.save(&data)?;
        Ok(order)
    }

    /// One order, by its number.
    pub fn order(&self, order_id: u64) -> AppResult<Option<ShopOrder>> {
        let data = self
            .data
            .lock()
            .map_err(|_| "Shops lock failed".to_string())?;
        Ok(data
            .orders
            .iter()
            .find(|order| order.id == order_id)
            .cloned())
    }

    /// A member's orders in both directions — the asks on their
    /// shop, and the asks they made — each newest first.
    pub fn orders_for(&self, member: &str) -> AppResult<(Vec<ShopOrder>, Vec<ShopOrder>)> {
        let data = self
            .data
            .lock()
            .map_err(|_| "Shops lock failed".to_string())?;
        let mut orders_in: Vec<ShopOrder> = data
            .orders
            .iter()
            .filter(|order| order.shop == member)
            .cloned()
            .collect();
        let mut orders_out: Vec<ShopOrder> = data
            .orders
            .iter()
            .filter(|order| order.buyer == member)
            .cloned()
            .collect();
        orders_in.sort_by_key(|order| std::cmp::Reverse(order.id));
        orders_out.sort_by_key(|order| std::cmp::Reverse(order.id));
        Ok((orders_in, orders_out))
    }

    /// Speak an announcement for a shop. The routes have
    /// already stood the keeper's own open shop up; the store
    /// keeps the words within their bounds.
    pub fn announce(
        &self,
        shop: &str,
        title: &str,
        words: &str,
        listing_id: Option<String>,
        now: u64,
    ) -> AppResult<Announcement> {
        if title.trim().is_empty() || title.chars().count() > TITLE_MAX_CHARS {
            return Err("an announcement's title is spoken in at most 80 letters".to_string());
        }
        if words.chars().count() > WORDS_MAX_CHARS {
            return Err("an announcement is spoken in at most 600 letters".to_string());
        }
        let mut data = self
            .data
            .lock()
            .map_err(|_| "Shops lock failed".to_string())?;
        let id = Self::next_id(&mut data);
        let announcement = Announcement {
            id,
            shop: shop.to_string(),
            title: title.to_string(),
            words: words.to_string(),
            listing_id,
            at: now,
        };
        data.announcements.push(announcement.clone());
        self.save(&data)?;
        Ok(announcement)
    }

    /// Every announcement, newest first — the river whole; the
    /// Pulse route runs it past the asking member's follows.
    pub fn announcements(&self) -> AppResult<Vec<Announcement>> {
        let data = self
            .data
            .lock()
            .map_err(|_| "Shops lock failed".to_string())?;
        let mut all = data.announcements.clone();
        all.sort_by_key(|announcement| std::cmp::Reverse(announcement.id));
        Ok(all)
    }

    /// The Pulse for one member: announcements from exactly the
    /// shops they follow, newest first, at most [`PULSE_MAX`].
    pub fn pulse(&self, follows: &[String]) -> AppResult<Vec<Announcement>> {
        Ok(self
            .announcements()?
            .into_iter()
            .filter(|announcement| follows.iter().any(|follow| follow == &announcement.shop))
            .take(PULSE_MAX)
            .collect())
    }
}

/// An order as spoken on the wire. The seller's view carries
/// the fulfillment note (their reminder); the buyer's never
/// does — the note is not in the buyer's JSON at all, not
/// nulled, not hinted.
pub fn order_json(order: &ShopOrder, for_seller: bool) -> serde_json::Value {
    let mut view = serde_json::json!({
        "id": order.id,
        "shop": order.shop,
        "listing_id": order.listing_id,
        "title": order.title,
        "price_cents": order.price_cents,
        "buyer": order.buyer,
        "words": order.words,
        "state": order.state.as_str(),
        "at": order.at,
    });
    if for_seller && let Some(note) = &order.printful {
        view["printful"] = serde_json::Value::String(note.clone());
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn store() -> (tempfile::TempDir, ShopStore) {
        let dir = tempdir().expect("tempdir");
        let store = ShopStore::load_from_path(dir.path().join("shops.json")).expect("store");
        (dir, store)
    }

    #[test]
    fn orders_walk_asked_agreed_done_and_no_other_road() {
        let (_dir, store) = store();
        let order = store
            .place_order(
                "dame",
                "mug",
                "A mug",
                500,
                None,
                "knight",
                "One, please.",
                100,
            )
            .unwrap();
        assert_eq!(order.state, OrderState::Asked);
        // Done is not an answer to an ask.
        assert!(store.answer_order(order.id, "dame", "done", 110).is_err());
        // Only the keeper answers.
        assert!(
            store
                .answer_order(order.id, "knight", "agreed", 110)
                .is_err()
        );
        let agreed = store.answer_order(order.id, "dame", "agreed", 120).unwrap();
        assert_eq!(agreed.state, OrderState::Agreed);
        // An agreed ask cannot be declined after the fact.
        assert!(
            store
                .answer_order(order.id, "dame", "declined", 130)
                .is_err()
        );
        let done = store.answer_order(order.id, "dame", "done", 140).unwrap();
        assert_eq!(done.state, OrderState::Done);
        assert!(store.answer_order(order.id, "dame", "done", 150).is_err());
        // Declined is an answer too, and it ends the ask.
        let second = store
            .place_order("dame", "mug", "A mug", 500, None, "knight", "Another?", 200)
            .unwrap();
        let declined = store
            .answer_order(second.id, "dame", "declined", 210)
            .unwrap();
        assert_eq!(declined.state, OrderState::Declined);
        assert!(
            store
                .answer_order(second.id, "dame", "agreed", 220)
                .is_err()
        );
        assert!(store.answer_order(999, "dame", "agreed", 220).is_err());
    }

    #[test]
    fn the_printful_note_is_the_sellers_and_never_the_buyers() {
        let (_dir, store) = store();
        let order = store
            .place_order(
                "dame",
                "shirt",
                "A shirt",
                2500,
                Some("Macksie Tee — Gildan 5000, size run".to_string()),
                "knight",
                "One in my size.",
                100,
            )
            .unwrap();
        let seller_view = order_json(&order, true);
        assert_eq!(
            seller_view["printful"],
            "Macksie Tee — Gildan 5000, size run"
        );
        let buyer_view = order_json(&order, false);
        assert!(
            buyer_view.get("printful").is_none(),
            "the buyer's view must not carry the note at all: {buyer_view}"
        );
        assert!(!buyer_view.to_string().contains("Gildan"));
    }

    #[test]
    fn orders_for_speaks_both_directions_newest_first() {
        let (_dir, store) = store();
        store
            .place_order("dame", "mug", "A mug", 500, None, "knight", "One.", 100)
            .unwrap();
        store
            .place_order("dame", "hat", "A hat", 900, None, "knight", "One.", 110)
            .unwrap();
        store
            .place_order("knight", "song", "A song", 0, None, "dame", "One.", 120)
            .unwrap();
        let (dames_in, dames_out) = store.orders_for("dame").unwrap();
        assert_eq!(dames_in.len(), 2);
        assert_eq!(dames_in[0].listing_id, "hat", "newest first");
        assert_eq!(dames_out.len(), 1);
        assert_eq!(dames_out[0].shop, "knight");
    }

    #[test]
    fn the_pulse_is_followed_shops_only_newest_first() {
        let (_dir, store) = store();
        store
            .announce("dame", "Mugs are back", "Fresh from the kiln.", None, 100)
            .unwrap();
        store
            .announce("knight", "Songs half off", "For a week.", None, 110)
            .unwrap();
        store
            .announce("dame", "Hats too", "Wool, mostly.", None, 120)
            .unwrap();
        let river = store.pulse(&["dame".to_string()]).unwrap();
        assert_eq!(river.len(), 2);
        assert_eq!(river[0].title, "Hats too");
        assert_eq!(river[1].title, "Mugs are back");
        // Following nobody is an empty river, not an error.
        assert!(store.pulse(&[]).unwrap().is_empty());
        // Over-long announcements refuse.
        assert!(
            store
                .announce("dame", "t", &"x".repeat(601), None, 130)
                .is_err()
        );
    }

    #[test]
    fn the_ledger_survives_a_reload() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("shops.json");
        {
            let store = ShopStore::load_from_path(path.clone()).expect("store");
            store
                .place_order("dame", "mug", "A mug", 500, None, "knight", "One.", 100)
                .unwrap();
        }
        let reopened = ShopStore::load_from_path(path).expect("reopened");
        let (orders_in, _) = reopened.orders_for("dame").unwrap();
        assert_eq!(orders_in.len(), 1);
        assert_eq!(orders_in[0].state, OrderState::Asked);
    }
}
