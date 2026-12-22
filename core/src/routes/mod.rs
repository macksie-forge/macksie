//! Route modules — one file per area of the API, so separate windows can
//! own separate files and never edit the same route registration.
//!
//! ## Contract every route module must follow
//!
//! 1. Declare the module here: `pub mod <name>;`.
//! 2. Own a `pub fn router(state: Arc<AppState>) -> Router` that registers
//!    this module's *local* (127.0.0.1 dashboard) routes and ends with
//!    `.with_state(state)`.
//! 3. If any of those routes are also reachable on the LAN listener, own a
//!    `pub fn lan_router(state: Arc<AppState>) -> Router` with just that
//!    safe subset. No LAN route without a deliberate decision.
//! 4. Use the shared `crate::server::util::{api_error, ApiResult, now_unix}`
//!    helpers instead of inventing new error/clock shapes.
//!
//! `server.rs` composes the two routers by merging every module's `router`
//! (local) and `lan_router` (LAN); new modules are picked up by adding one
//! merge line there. Behavior must never change between the pre-split
//! monolith and this composition — a pure route split.

pub mod accounts;
pub mod aerial;
pub mod arrangement;
pub mod auth;
pub mod bank;
pub mod benevolence;
pub mod boards;
pub mod bond;
pub mod books;
pub mod bridge;
pub mod calls;
pub mod centre;
pub mod chronicle;
pub mod com;
pub mod comments;
pub mod contacts;
pub mod copies;
pub mod directory;
pub mod family;
pub mod forge;
pub mod game;
pub mod governance;
pub mod groupings;
pub mod guild;
pub mod harp;
pub mod herald;
pub mod houses;
pub mod ivy;
pub mod joining;
pub mod kin;
pub mod lantern;
pub mod ledger;
pub mod library;
pub mod location;
pub mod mail;
pub mod market;
pub mod meetings;
pub mod melee;
pub mod mesh;
pub mod messages;
pub mod mrcp;
pub mod nav;
pub mod news;
pub mod notes;
pub mod notifications;
pub mod office;
pub mod papers;
pub mod passwords;
pub mod phone;
pub mod pic;
pub mod places;
pub mod planner;
pub mod play;
pub mod playlists;
pub mod plaza;
pub mod proof;
pub mod protocol;
pub mod rooms;
pub mod sanctuary;
pub mod saves;
pub mod score;
pub mod seeds;
pub mod sentinel;
pub mod sentry;
pub mod shops;
pub mod signup;
pub mod sms;
pub mod split;
pub mod square;
pub mod system;
pub mod table;
pub mod tally;
pub mod teddy;
pub mod tipjar;
pub mod treasury;
pub mod wall;
pub mod work;

pub mod patronage;
pub mod vault;
