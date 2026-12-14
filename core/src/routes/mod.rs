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
pub mod comments;
pub mod joining;
pub mod auth;
pub mod bank;
pub mod phone;
pub mod split;
pub mod boards;
pub mod bond;
pub mod bridge;
pub mod com;
pub mod chronicle;
pub mod governance;
pub mod game;
pub mod guild;
pub mod herald;
pub mod harp;
pub mod ivy;
pub mod lantern;
pub mod forge;
pub mod kin;
pub mod location;
pub mod nav;
pub mod melee;
pub mod mail;
pub mod calls;
pub mod centre;
pub mod messages;
pub mod mesh;
pub mod copies;
pub mod mrcp;
pub mod pic;
pub mod play;
pub mod plaza;
pub mod protocol;
pub mod sanctuary;
pub mod seeds;
pub mod sentry;
pub mod sentinel;
pub mod treasury;
pub mod signup;
pub mod system;
pub mod table;
pub mod proof;
pub mod tally;
pub mod shops;
pub mod library;
pub mod meetings;
pub mod rooms;
pub mod work;
pub mod papers;
pub mod houses;
pub mod ledger;
pub mod family;
pub mod planner;
pub mod contacts;
pub mod saves;
pub mod notifications;
pub mod benevolence;
pub mod places;
pub mod directory;
pub mod market;
pub mod wall;
pub mod arrangement;
pub mod groupings;
pub mod teddy;

pub mod patronage;
pub mod vault;
