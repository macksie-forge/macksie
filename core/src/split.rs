//! THE SPLIT — the kingdom's profit-sharing books (PROFIT-SHARING.md).
//!
//! What this module is: the machinery that DIVIDES the people's
//! pot on paper, in the open, and pays nobody. What it is not: a
//! payment system. There is no code path from this module to a
//! spend, exactly as there is none from the Bank's watcher — the
//! Split engine's job ends at a table (§5.1), and the table it
//! computes carries its boundary on its face:
//! `settlement_status: "counsel_pending"`.
//!
//! THE BOUNDARY (§7.1, load-bearing): the legal shape of a public
//! pot that divides money among people by a points ledger is
//! COUNSEL TERRITORY — cooperative patronage dividend, prize,
//! security, money transmission, and tax shapes are all live
//! candidates and none is this module's to pick. So: no public
//! donation-taking is lit by this code (the Bank stays unlit —
//! `MACKSIE_BANK_ADDRESS` is not this module's to set and it never
//! touches the Bank's config), no settlement executes, no payout
//! moves, and no legal or tax shape is invented anywhere in these
//! books. The machinery computes and shows. It does not pay.
//! Public money waits for a real lawyer and a real tax
//! professional; until then the pot does the only thing it has
//! ever done — sit in public, filling sockets.
//!
//! THE BOOKS (§8, the new machinery this sheet names):
//!
//! - `split.json` — the Charter text as configuration (§7.3):
//!   the era table, the three doors' percentages, the ⅓/⅔
//!   slices, the reserve cap, the dust thresholds. Re-cutting it
//!   is a Charter amendment — forward only, never retroactive —
//!   and the machinery honors that by construction: a day's
//!   division is written once, from the config in force when the
//!   day closes, and is never recomputed. An absent file means
//!   the sheet's own numbers, and the first divided day writes
//!   the text to disk so the published rule stands where anyone
//!   running this Core can read it.
//! - `split-accrual.jsonl` — the split-accrual ledger (§8a):
//!   append-only, hash-chained with the same `chain_hash` /
//!   `verify_chain` pair the Standing ledger reuses. One `day`
//!   record per closed pot day (the inflow, the era, the three
//!   doors, the reserve's standing, the residual named) and one
//!   `share` record per eligible member per divided day (their
//!   citizenship sats, their Standing sats, the weight they
//!   divided by). Written by the same daily close that writes
//!   the pot accrual: when the Bank's ledger gains a day, the
//!   Split divides that day — catch-up shaped, so restarts and
//!   missed days fold in order and a divided day is never
//!   divided twice.
//! - `commons-ledger.jsonl` — the Commons Door's book (§8c):
//!   append-only, hash-chained the same way. `in` lines land
//!   with each day's division (the Commons share actually taken,
//!   after the overflow rule); `cost` lines are the founder's
//!   own record of published operating costs drawn on the
//!   reserve, written by his CLI (`split commons-cost`) — a
//!   record of a cost, never a movement of money.
//!
//! THE DIVISION (§2, §3): a day's inflow is the pot's positive
//! day-over-day balance delta on the Bank's accrual ledger (a
//! day the pot shrank divides nothing — the ledger describes, it
//! does not judge). The pre-declared fee reserve comes off first
//! (undeclared today, so 0 — the figure is the Charter's to
//! declare, and the books say so). The era is read from
//! cumulative gross inflow BEFORE the day's own inflow (§4.3's
//! shape: the day that crosses a boundary still divides at the
//! old era; the next day divides at the new). The Commons share
//! overflows entire into the Members' Door when the reserve
//! already stands at or above its cap — 33 months of published
//! operating costs (§2.2). Inside the Members' Door (§3.1): ⅓
//! divided equally among the day's eligible members (the
//! citizenship slice), ⅔ pro-rata by lifetime Standing at the
//! day's close. Rounding is whole sats, floored; every remainder
//! is recorded as the day's residual — named, never hidden,
//! never quietly kept (§5.3).
//!
//! ELIGIBILITY (§3.2): an activated member account, not under a
//! Round Table mint-suspension. A kid's Standing is recorded in
//! the kid's own Book, but its division weight rides to the
//! linked parent (§3.4) — the kid's money parent (the link's
//! named shop-parent, else the first linked parent) — and a kid
//! holds no citizenship slice of their own (§1.2: a kid account
//! holds no pot relationship). Troll-earned Standing enters only
//! once it lives on a member account across the granted bridge
//! (§3.5): the account's carried record counts from its
//! redemption day; Standing lines under a mask's name — not an
//! account — never count. The founder draws a member share as
//! knight by exactly this rule (§3.6), in addition to the
//! Founder's Door, and the table prints his all-in line like
//! anyone's.
//!
//! THE SUSPENSION GATE: BENEVOLENCE §3.5.6's mint-suspension
//! record now stands in the Benevolence store (B2), and the
//! eligibility check below reads its suspended set through
//! `mint_suspended` — the one door, which now reads that record
//! at the day's close.

use crate::{
    accounts::AccountsStore,
    bank::{AccrualRow, BankStore},
    benevolence::{BenevolenceStore, StandingLine},
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
    server::AppState,
    work::{GENESIS_HASH, chain_hash, verify_chain},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

pub const CONFIG_FILE: &str = "split.json";
pub const ACCRUAL_FILE: &str = "split-accrual.jsonl";
pub const COMMONS_FILE: &str = "commons-ledger.jsonl";

/// The settlement's standing answer, everywhere it is asked:
/// the machinery computes and shows; it does not pay (§7.1).
pub const SETTLEMENT_STATUS: &str = "counsel_pending";

/// The boundary in plain words, printed on every face the Split
/// keeps. It says what the books are and what they are not.
pub const BOUNDARY_WORDS: &str = "The Split's books are kept in the open and every share is counted. \
No money moves yet: the legal shape of the Split is counsel's to set, and settlement waits for it. \
Nothing here is a payment, a promise of payment, or a balance you can spend.";

// ---------------------------------------------------------------------
// The Charter text — split.json (§7.3)
// ---------------------------------------------------------------------

/// One era of the table (§2): its name, the cumulative-inflow
/// ceiling it governs (USD cents; `None` is the open sky), and
/// the three doors in basis points.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct EraRule {
    pub name: String,
    pub below_usd_cents: Option<i64>,
    pub founder_bps: u32,
    pub commons_bps: u32,
    pub members_bps: u32,
}

/// The published configuration the Split engine reads (§7.3).
/// Every number here is Charter text: amendable in public,
/// effective forward only, never retroactive to an accrued day.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SplitConfig {
    pub version: u32,
    pub eras: Vec<EraRule>,
    /// The citizenship slice of the Members' Door (§3.1): ⅓.
    pub citizenship_num: u64,
    pub citizenship_den: u64,
    /// The Commons reserve's cap: this many months of published
    /// operating costs (§2.2).
    pub commons_cap_months: u64,
    /// The published monthly operating costs the cap reads, in
    /// USD cents. Today's figure is PLAN.md's own published
    /// curve (≈$5.35/mo — the OVH bill) and is config, not code,
    /// so the day the commons report publishes new costs this
    /// number is re-printed here, not recompiled.
    pub commons_monthly_costs_usd_cents: i64,
    /// The pre-declared transaction-fee reserve (§2, §12),
    /// deducted from each day's inflow before the doors. The
    /// Charter has not declared a figure; until it does this is
    /// 0 and `fee_reserve_declared` says so, exactly the Bank
    /// module's posture for its own table.
    pub fee_reserve_sats: i64,
    pub fee_reserve_declared: bool,
    /// Dust (§5.2): a Lightning-payable member's accrual settles
    /// at $0.33; an on-chain-only member's at $33. Below, it
    /// waits — visible, growing, never expiring while the
    /// account lives.
    pub dust_lightning_usd_cents: i64,
    pub dust_onchain_usd_cents: i64,
}

impl Default for SplitConfig {
    /// PROFIT-SHARING.md §2/§5.2, verbatim: Founder 10 → 5 → 3,
    /// Commons 20 capped, Members 70 → 75 → 77; era breaks at
    /// $33,333 and $1,000,000 of cumulative gross inflow.
    fn default() -> Self {
        Self {
            version: 1,
            eras: vec![
                EraRule {
                    name: "two".to_string(),
                    below_usd_cents: Some(3_333_300),
                    founder_bps: 1_000,
                    commons_bps: 2_000,
                    members_bps: 7_000,
                },
                EraRule {
                    name: "town".to_string(),
                    below_usd_cents: Some(100_000_000),
                    founder_bps: 500,
                    commons_bps: 2_000,
                    members_bps: 7_500,
                },
                EraRule {
                    name: "world".to_string(),
                    below_usd_cents: None,
                    founder_bps: 300,
                    commons_bps: 2_000,
                    members_bps: 7_700,
                },
            ],
            citizenship_num: 1,
            citizenship_den: 3,
            commons_cap_months: 33,
            commons_monthly_costs_usd_cents: 535,
            fee_reserve_sats: 0,
            fee_reserve_declared: false,
            dust_lightning_usd_cents: 33,
            dust_onchain_usd_cents: 3_300,
        }
    }
}

impl SplitConfig {
    /// The era in force for a day whose cumulative gross inflow
    /// BEFORE the day stands at `cumulative_before_usd_cents`
    /// (§2, §4.3: the crossing day divides at the old era).
    pub fn era_for(&self, cumulative_before_usd_cents: i64) -> &EraRule {
        for era in &self.eras {
            match era.below_usd_cents {
                None => return era,
                Some(below) if cumulative_before_usd_cents < below => return era,
                _ => continue,
            }
        }
        self.eras
            .last()
            .expect("the era table is never empty — the defaults carry three")
    }

    /// The Commons reserve's cap in USD cents (§2.2): 33 months
    /// of the published monthly costs in force.
    pub fn commons_target_usd_cents(&self) -> i64 {
        self.commons_cap_months as i64 * self.commons_monthly_costs_usd_cents
    }
}

// ---------------------------------------------------------------------
// The ledgers' lines
// ---------------------------------------------------------------------

/// One closed pot day's division (§8a's day record): the inflow,
/// the era it divided under, the three doors, the reserve's
/// standing, and the residual — named, per §5.3.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct DayRecord {
    pub date: String,
    /// The pot's balance movement that day (may be negative —
    /// the ledger describes, it does not judge).
    pub delta_sats: i64,
    /// The day's divided inflow: the positive part of the delta.
    pub inflow_sats: i64,
    pub usd_price: Option<f64>,
    /// The day's inflow valued in USD cents at the day's price
    /// (0 when the day carried no price to value it by).
    pub inflow_usd_cents: i64,
    /// Cumulative gross inflow in USD cents AFTER this day —
    /// the figure the era is read from (§2).
    pub cumulative_usd_cents: i64,
    pub era: String,
    pub founder_bps: u32,
    pub commons_bps: u32,
    pub members_bps: u32,
    pub fee_reserve_sats: i64,
    pub distributable_sats: i64,
    pub founder_sats: i64,
    /// The Commons share actually taken (0 when it overflowed).
    pub commons_sats: i64,
    /// The Commons share that overflowed into the Members' Door
    /// because the reserve already stood full (§2.2).
    pub commons_overflow_sats: i64,
    /// The Members' Door whole: its era share + the overflow.
    pub members_sats: i64,
    pub citizenship_pool_sats: i64,
    pub standing_pool_sats: i64,
    /// What the day's division did not distribute — whole-sat
    /// rounding, an undividable Standing pool, a memberless day.
    /// Recorded with its size; its fate is the Charter's (§5.3).
    pub residual_sats: i64,
    pub reserve_before_sats: i64,
    pub reserve_after_sats: i64,
    /// The day's eligible members, sorted — the citizenship
    /// slice divided among exactly these names.
    pub eligible: Vec<String>,
    /// The day's total division weight (own + ridden kid weight,
    /// across the eligible).
    pub total_weight: u64,
    /// Kid Standing weight that rode to a linked parent (§3.4).
    pub kid_weight_ridden: u64,
    /// Kid Standing weight whose money parent was not eligible
    /// that day — recorded, so the silence has a number.
    pub kid_weight_unridden: u64,
    pub prev_hash: String,
    pub hash: String,
}

/// One member's line of one day's division (§8a's per-member
/// record): their citizenship sats, their Standing sats, and the
/// weight they divided by — their own, and the kid weight that
/// rode to them, kept separate so the ride is auditable.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ShareRecord {
    pub date: String,
    pub member: String,
    pub citizenship_sats: i64,
    pub standing_sats: i64,
    pub own_weight: u64,
    pub kid_weight: u64,
    pub prev_hash: String,
    pub hash: String,
}

/// A line of the split-accrual ledger.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SplitRecord {
    Day(DayRecord),
    Share(ShareRecord),
}

impl SplitRecord {
    pub fn prev_hash(&self) -> &str {
        match self {
            SplitRecord::Day(record) => &record.prev_hash,
            SplitRecord::Share(record) => &record.prev_hash,
        }
    }
    pub fn hash(&self) -> &str {
        match self {
            SplitRecord::Day(record) => &record.hash,
            SplitRecord::Share(record) => &record.hash,
        }
    }
    fn payload(&self) -> String {
        match self {
            SplitRecord::Day(record) => day_payload(record),
            SplitRecord::Share(record) => share_payload(record),
        }
    }
}

/// The fixed-order payload a day record's hash stands on: every
/// field except the hash itself (the Standing ledger's shape).
#[derive(Serialize)]
struct DayPayload<'a> {
    kind: &'a str,
    date: &'a str,
    delta_sats: i64,
    inflow_sats: i64,
    usd_price: Option<f64>,
    inflow_usd_cents: i64,
    cumulative_usd_cents: i64,
    era: &'a str,
    founder_bps: u32,
    commons_bps: u32,
    members_bps: u32,
    fee_reserve_sats: i64,
    distributable_sats: i64,
    founder_sats: i64,
    commons_sats: i64,
    commons_overflow_sats: i64,
    members_sats: i64,
    citizenship_pool_sats: i64,
    standing_pool_sats: i64,
    residual_sats: i64,
    reserve_before_sats: i64,
    reserve_after_sats: i64,
    eligible: &'a [String],
    total_weight: u64,
    kid_weight_ridden: u64,
    kid_weight_unridden: u64,
    prev_hash: &'a str,
}

fn day_payload(record: &DayRecord) -> String {
    let payload = DayPayload {
        kind: "day",
        date: &record.date,
        delta_sats: record.delta_sats,
        inflow_sats: record.inflow_sats,
        usd_price: record.usd_price,
        inflow_usd_cents: record.inflow_usd_cents,
        cumulative_usd_cents: record.cumulative_usd_cents,
        era: &record.era,
        founder_bps: record.founder_bps,
        commons_bps: record.commons_bps,
        members_bps: record.members_bps,
        fee_reserve_sats: record.fee_reserve_sats,
        distributable_sats: record.distributable_sats,
        founder_sats: record.founder_sats,
        commons_sats: record.commons_sats,
        commons_overflow_sats: record.commons_overflow_sats,
        members_sats: record.members_sats,
        citizenship_pool_sats: record.citizenship_pool_sats,
        standing_pool_sats: record.standing_pool_sats,
        residual_sats: record.residual_sats,
        reserve_before_sats: record.reserve_before_sats,
        reserve_after_sats: record.reserve_after_sats,
        eligible: &record.eligible,
        total_weight: record.total_weight,
        kid_weight_ridden: record.kid_weight_ridden,
        kid_weight_unridden: record.kid_weight_unridden,
        prev_hash: &record.prev_hash,
    };
    serde_json::to_string(&payload).unwrap_or_default()
}

#[derive(Serialize)]
struct SharePayload<'a> {
    kind: &'a str,
    date: &'a str,
    member: &'a str,
    citizenship_sats: i64,
    standing_sats: i64,
    own_weight: u64,
    kid_weight: u64,
    prev_hash: &'a str,
}

fn share_payload(record: &ShareRecord) -> String {
    let payload = SharePayload {
        kind: "share",
        date: &record.date,
        member: &record.member,
        citizenship_sats: record.citizenship_sats,
        standing_sats: record.standing_sats,
        own_weight: record.own_weight,
        kid_weight: record.kid_weight,
        prev_hash: &record.prev_hash,
    };
    serde_json::to_string(&payload).unwrap_or_default()
}

/// Verify the split-accrual chain as it stands, over the reused
/// pair (the Standing ledger's own check, same shape).
pub fn verify_split_records(records: &[SplitRecord]) -> bool {
    let entries: Vec<(String, String, String)> = records
        .iter()
        .map(|record| {
            (
                record.prev_hash().to_string(),
                record.payload(),
                record.hash().to_string(),
            )
        })
        .collect();
    verify_chain(&entries)
}

/// One line of the Commons ledger (§8c).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CommonsRecord {
    /// A day's Commons share, taken into the reserve.
    In {
        date: String,
        sats: i64,
        prev_hash: String,
        hash: String,
    },
    /// A published operating cost drawn on the reserve — the
    /// founder's record, by his CLI. A record, never a movement.
    Cost {
        at: u64,
        usd_cents: i64,
        sats: i64,
        note: String,
        prev_hash: String,
        hash: String,
    },
}

impl CommonsRecord {
    pub fn prev_hash(&self) -> &str {
        match self {
            CommonsRecord::In { prev_hash, .. } => prev_hash,
            CommonsRecord::Cost { prev_hash, .. } => prev_hash,
        }
    }
    pub fn hash(&self) -> &str {
        match self {
            CommonsRecord::In { hash, .. } => hash,
            CommonsRecord::Cost { hash, .. } => hash,
        }
    }
    /// The reserve's movement: in is positive, a cost negative.
    pub fn sats_delta(&self) -> i64 {
        match self {
            CommonsRecord::In { sats, .. } => *sats,
            CommonsRecord::Cost { sats, .. } => -*sats,
        }
    }
    fn payload(&self) -> String {
        match self {
            CommonsRecord::In {
                date,
                sats,
                prev_hash,
                ..
            } => {
                #[derive(Serialize)]
                struct InPayload<'a> {
                    kind: &'a str,
                    date: &'a str,
                    sats: i64,
                    prev_hash: &'a str,
                }
                serde_json::to_string(&InPayload {
                    kind: "in",
                    date,
                    sats: *sats,
                    prev_hash,
                })
                .unwrap_or_default()
            }
            CommonsRecord::Cost {
                at,
                usd_cents,
                sats,
                note,
                prev_hash,
                ..
            } => {
                #[derive(Serialize)]
                struct CostPayload<'a> {
                    kind: &'a str,
                    at: u64,
                    usd_cents: i64,
                    sats: i64,
                    note: &'a str,
                    prev_hash: &'a str,
                }
                serde_json::to_string(&CostPayload {
                    kind: "cost",
                    at: *at,
                    usd_cents: *usd_cents,
                    sats: *sats,
                    note,
                    prev_hash,
                })
                .unwrap_or_default()
            }
        }
    }
}

/// Verify the Commons chain as it stands.
pub fn verify_commons_records(records: &[CommonsRecord]) -> bool {
    let entries: Vec<(String, String, String)> = records
        .iter()
        .map(|record| {
            (
                record.prev_hash().to_string(),
                record.payload(),
                record.hash().to_string(),
            )
        })
        .collect();
    verify_chain(&entries)
}

// ---------------------------------------------------------------------
// Dates — UTC days, the Bank ledger's own convention
// ---------------------------------------------------------------------

/// `YYYY-MM-DD` → days since the epoch, strictly: the shape must
/// be exact and the date must be a real calendar day (the round
/// trip through `bank::date_string` proves both).
fn days_from_date(date: &str) -> Option<i64> {
    let bytes = date.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let year: i64 = date.get(0..4)?.parse().ok()?;
    let month: u32 = date.get(5..7)?.parse().ok()?;
    let day: u32 = date.get(8..10)?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let days = days_from_civil(year, month, day);
    (crate::bank::date_string((days * 86_400) as u64) == date).then_some(days)
}

/// Hinnant's days-from-civil, the inverse of the conversion
/// `bank::date_string` rides.
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let mp = if month > 2 { month - 3 } else { month + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The last unix second of a `YYYY-MM-DD` day (UTC): the close
/// a day's Standing and eligibility are read at.
pub fn end_of_day_unix(date: &str) -> Option<u64> {
    let days = days_from_date(date)?;
    Some(((days + 1) * 86_400 - 1) as u64)
}

/// A sat amount valued in USD cents at a price: sats × price ÷
/// 10^6, rounded to the nearest cent. `None` without a price —
/// an unvalued day advances no era and claims no dollars.
fn usd_cents_of(sats: i64, price: Option<f64>) -> Option<i64> {
    let price = price?;
    if !price.is_finite() || price <= 0.0 {
        return None;
    }
    Some((sats as f64 * price / 1_000_000.0).round() as i64)
}

// ---------------------------------------------------------------------
// The division — pure arithmetic (§2, §3)
// ---------------------------------------------------------------------

/// One eligible member's weight in a day's division: their own
/// lifetime Standing at the day's close, and the kid weight that
/// rode to them (§3.4), kept apart so the ride stays auditable.
#[derive(Clone, Debug, PartialEq)]
pub struct MemberWeight {
    pub member: String,
    pub own: u64,
    pub kid: u64,
}

impl MemberWeight {
    pub fn total(&self) -> u64 {
        self.own + self.kid
    }
}

/// Everything a day's division reads, gathered by the store:
/// the pot's movement, the era inputs, the reserve's standing,
/// and the day's eligible weights (sorted by member).
pub struct DayInputs {
    pub date: String,
    pub delta_sats: i64,
    pub usd_price: Option<f64>,
    pub cumulative_before_usd_cents: i64,
    pub reserve_before_sats: i64,
    pub weights: Vec<MemberWeight>,
    pub kid_weight_ridden: u64,
    pub kid_weight_unridden: u64,
}

/// Divide one day (§2, §3.1): fee reserve first, the era's three
/// doors, the Commons overflow when the reserve already stands
/// full, then the Members' Door in its two slices. Whole sats,
/// floored; every remainder is the recorded residual. Pure: the
/// same inputs always write the same day, which is what makes
/// the ledger recomputable by anyone (§5.3). Hash fields are
/// left empty — the store chains what it appends.
pub fn divide_day(config: &SplitConfig, inputs: &DayInputs) -> (DayRecord, Vec<ShareRecord>) {
    let inflow_sats = inputs.delta_sats.max(0);
    let inflow_usd_cents = usd_cents_of(inflow_sats, inputs.usd_price).unwrap_or(0);
    let era = config.era_for(inputs.cumulative_before_usd_cents);

    let fee_reserve_sats = config.fee_reserve_sats.clamp(0, inflow_sats);
    let distributable_sats = inflow_sats - fee_reserve_sats;

    // The three doors. Founder and Commons are floored from the
    // distributable; the Members' Door takes what remains, so
    // the doors always sum to the distributable exactly — the
    // rounding lives inside the members' slices, where the
    // residual records it.
    let founder_sats = (distributable_sats as i128 * era.founder_bps as i128 / 10_000) as i64;
    let commons_share = (distributable_sats as i128 * era.commons_bps as i128 / 10_000) as i64;

    // The overflow (§2.2): the reserve already standing at or
    // above its cap turns the whole Commons share to the
    // Members' Door. The cap is a dollar figure, so the standing
    // is valued at the day's price; a day with no price cannot
    // prove the reserve full, and the share is taken.
    let reserve_full = match usd_cents_of(inputs.reserve_before_sats, inputs.usd_price) {
        Some(reserve_cents) => reserve_cents >= config.commons_target_usd_cents(),
        None => false,
    };
    let (commons_sats, commons_overflow_sats) = if reserve_full {
        (0, commons_share)
    } else {
        (commons_share, 0)
    };
    let members_sats = distributable_sats - founder_sats - commons_sats;

    // Inside the door (§3.1): the citizenship third divides
    // equally; its per-head rounding remainder folds into the
    // Standing pool, so no sat leaves the door unaccounted.
    let eligible: Vec<String> = inputs.weights.iter().map(|w| w.member.clone()).collect();
    let total_weight: u64 = inputs.weights.iter().map(|w| w.total()).sum();
    let citizenship_pool_sats = if config.citizenship_den > 0 {
        members_sats * config.citizenship_num as i64 / config.citizenship_den as i64
    } else {
        0
    };
    let per_head = if eligible.is_empty() {
        0
    } else {
        citizenship_pool_sats / eligible.len() as i64
    };
    let citizenship_distributed = per_head * eligible.len() as i64;
    let standing_pool_sats = members_sats - citizenship_distributed;

    let mut shares: Vec<ShareRecord> = Vec::new();
    let mut standing_distributed: i64 = 0;
    if distributable_sats > 0 {
        for weight in &inputs.weights {
            let standing_sats = if total_weight > 0 {
                (standing_pool_sats as i128 * weight.total() as i128 / total_weight as i128) as i64
            } else {
                0
            };
            standing_distributed += standing_sats;
            shares.push(ShareRecord {
                date: inputs.date.clone(),
                member: weight.member.clone(),
                citizenship_sats: per_head,
                standing_sats,
                own_weight: weight.own,
                kid_weight: weight.kid,
                prev_hash: String::new(),
                hash: String::new(),
            });
        }
    }
    // The residual: the Standing pool's whole-sat remainder —
    // and, on a day nobody stood to divide, the whole Members'
    // Door (the standing pool is the door entire, then).
    // Named, never hidden (§5.3).
    let residual_sats = standing_pool_sats - standing_distributed;

    let day = DayRecord {
        date: inputs.date.clone(),
        delta_sats: inputs.delta_sats,
        inflow_sats,
        usd_price: inputs.usd_price,
        inflow_usd_cents,
        cumulative_usd_cents: inputs.cumulative_before_usd_cents + inflow_usd_cents,
        era: era.name.clone(),
        founder_bps: era.founder_bps,
        commons_bps: era.commons_bps,
        members_bps: era.members_bps,
        fee_reserve_sats,
        distributable_sats,
        founder_sats,
        commons_sats,
        commons_overflow_sats,
        members_sats,
        citizenship_pool_sats,
        standing_pool_sats,
        residual_sats,
        reserve_before_sats: inputs.reserve_before_sats,
        reserve_after_sats: inputs.reserve_before_sats + commons_sats,
        eligible,
        total_weight,
        kid_weight_ridden: inputs.kid_weight_ridden,
        kid_weight_unridden: inputs.kid_weight_unridden,
        prev_hash: String::new(),
        hash: String::new(),
    };
    (day, shares)
}

// ---------------------------------------------------------------------
// The store
// ---------------------------------------------------------------------

struct SplitData {
    records: Vec<SplitRecord>,
    commons: Vec<CommonsRecord>,
    cumulative_usd_cents: i64,
    config_on_disk: bool,
}

/// The Split's books: the config text, the two chained ledgers,
/// and the arithmetic that writes them. Every mutation appends
/// to disk before it is reported, so a crash leaves the files
/// telling the truth (the Bank store's discipline).
pub struct SplitStore {
    dir: PathBuf,
    config: SplitConfig,
    data: Mutex<SplitData>,
}

/// Loads the Split's books from the state dir. Absent files are
/// the unlit world's normal state: default Charter text, empty
/// ledgers. A config that will not parse is quarantined and the
/// sheet's numbers stand in its place (the Bank's ledger
/// posture); a ledger line that will not parse fails the load
/// loudly — a ledger is never silently dropped (the Standing
/// ledger's posture).
pub fn load_split_store(base_dir: Option<&Path>) -> AppResult<SplitStore> {
    let dir = state_dir(base_dir)?;

    let (config, config_on_disk) = match crate::state_seal::read_to_string(dir.join(CONFIG_FILE)) {
        Ok(text) => match serde_json::from_str::<SplitConfig>(&text) {
            Ok(config) => (config, true),
            Err(error) => {
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let aside = dir.join(format!("{CONFIG_FILE}.corrupt-{stamp}"));
                match fs::rename(dir.join(CONFIG_FILE), &aside) {
                    Ok(()) => eprintln!(
                        "split: {CONFIG_FILE} would not parse ({error}); moved aside to {} — the sheet's numbers stand in its place",
                        aside.display()
                    ),
                    Err(rename_error) => eprintln!(
                        "split: {CONFIG_FILE} would not parse ({error}) and could not be moved aside ({rename_error}); the sheet's numbers stand in its place"
                    ),
                }
                (SplitConfig::default(), false)
            }
        },
        Err(_) => (SplitConfig::default(), false),
    };

    let records = load_jsonl::<SplitRecord>(&dir, ACCRUAL_FILE)?;
    let commons = load_jsonl::<CommonsRecord>(&dir, COMMONS_FILE)?;
    let cumulative_usd_cents = records
        .iter()
        .map(|record| match record {
            SplitRecord::Day(day) => day.inflow_usd_cents,
            SplitRecord::Share(_) => 0,
        })
        .sum();

    Ok(SplitStore {
        dir,
        config,
        data: Mutex::new(SplitData {
            records,
            commons,
            cumulative_usd_cents,
            config_on_disk,
        }),
    })
}

/// Reads a chained JSONL ledger: one record per line, blanks
/// skipped. A line that will not parse is a load error with its
/// line number — the ledger is a fact, never silently dropped.
fn load_jsonl<T: serde::de::DeserializeOwned>(dir: &Path, name: &str) -> AppResult<Vec<T>> {
    let path = dir.join(name);
    let mut records = Vec::new();
    let text = match crate::state_seal::read_to_string(&path) {
        Ok(text) => text,
        Err(_) => return Ok(records),
    };
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let parsed: T = serde_json::from_str(line).map_err(|error| {
            format!(
                "Could not parse line {} in {}: {error}",
                index + 1,
                path.display()
            )
        })?;
        records.push(parsed);
    }
    Ok(records)
}

impl SplitStore {
    pub fn config(&self) -> &SplitConfig {
        &self.config
    }

    /// The Commons reserve as it stands: every `in` minus every
    /// recorded cost, in sats.
    pub fn reserve_sats(&self) -> i64 {
        let data = self.data.lock().expect("split store lock");
        data.commons.iter().map(|record| record.sats_delta()).sum()
    }

    pub fn records(&self) -> Vec<SplitRecord> {
        self.data.lock().expect("split store lock").records.clone()
    }

    pub fn commons_records(&self) -> Vec<CommonsRecord> {
        self.data.lock().expect("split store lock").commons.clone()
    }

    /// The members under a Round Table mint-suspension at `at`
    /// (BENEVOLENCE §3.5.6): the gate the eligibility below
    /// reads. The suspension record stands in the Benevolence
    /// store (§3.5.6, B2), and this door reads it — the set of
    /// members whose mint stands suspended at the day's close.
    fn mint_suspended(&self, benevolence: &BenevolenceStore, at: u64) -> HashSet<String> {
        benevolence.mint_suspended_set_at(at)
    }

    /// The day's eligible weights, read at the day's close
    /// (§3.2, §3.4, §3.5): who was eligible, what they weighed,
    /// and how the kids' weight rode.
    fn day_weights(
        &self,
        accounts: &AccountsStore,
        benevolence: &BenevolenceStore,
        standing_lines: &[StandingLine],
        end_unix: u64,
    ) -> (Vec<MemberWeight>, u64, u64) {
        // Lifetime Standing at the close, by the name on the line.
        let mut by_name: HashMap<String, u64> = HashMap::new();
        for line in standing_lines {
            if line.closed_at <= end_unix {
                *by_name.entry(line.member.clone()).or_default() += line.amount;
            }
        }
        // The bridge's carried Standing (§3.5): counts under the
        // member's own name from the redemption day — never
        // before it, and a mask's lines (not an account) never
        // count at all.
        let carried_weight = |accounts: &AccountsStore, name: &str| -> u64 {
            match accounts.carried(name) {
                Some(carried) if carried.redeemed_at <= end_unix => carried.standing,
                _ => 0,
            }
        };

        let suspended = self.mint_suspended(benevolence, end_unix);
        let roster = accounts.list_accounts();
        // A kid (§1.2, §3.4): the family class, or a family link
        // standing on the record. Kids hold no citizenship slice
        // and no row of their own; their weight rides (below).
        let is_kid = |accounts: &AccountsStore, name: &str| -> bool {
            accounts.is_family(name)
                || accounts
                    .family_view(name)
                    .and_then(|view| view.own_link)
                    .is_some()
        };

        // Kids first: their weight rides to their money parent —
        // the family link's named shop-parent, else the first
        // linked parent (§3.4) — when that parent is themselves
        // eligible; otherwise it stands unridden, recorded.
        let mut ridden: HashMap<String, u64> = HashMap::new();
        let mut kid_ridden_total: u64 = 0;
        let mut kid_unridden_total: u64 = 0;
        let mut kid_weight_of: HashMap<String, u64> = HashMap::new();
        for (name, _state, _password) in &roster {
            if !is_kid(accounts, name) {
                continue;
            }
            let weight = by_name.get(name).copied().unwrap_or(0) + carried_weight(accounts, name);
            kid_weight_of.insert(name.clone(), weight);
            if weight == 0 {
                continue;
            }
            let parent = accounts
                .family_view(name)
                .and_then(|view| view.own_link)
                .and_then(|link| {
                    if !link.shop_parent.is_empty() {
                        Some(link.shop_parent.clone())
                    } else {
                        link.linked_parents
                            .first()
                            .map(|first| first.parent.clone())
                    }
                });
            let parent_eligible = parent.as_ref().is_some_and(|parent| {
                roster.iter().any(|(other, state, _)| {
                    other == parent
                        && *state == "active"
                        && !is_kid(accounts, other)
                        && !suspended.contains(other)
                        && accounts
                            .created_at(other)
                            .is_some_and(|created| created <= end_unix)
                })
            });
            if parent_eligible {
                let parent = parent.expect("an eligible parent stands");
                *ridden.entry(parent).or_default() += weight;
                kid_ridden_total += weight;
            } else {
                kid_unridden_total += weight;
            }
        }

        let mut weights: Vec<MemberWeight> = Vec::new();
        for (name, state, _password) in &roster {
            if *state != "active" {
                continue;
            }
            if kid_weight_of.contains_key(name) {
                continue; // a kid: no citizenship, no own row (§1.2, §3.4)
            }
            if suspended.contains(name) {
                continue; // the weight pauses (§3.2)
            }
            if !accounts
                .created_at(name)
                .is_some_and(|created| created <= end_unix)
            {
                continue; // they did not stand when the day closed
            }
            let own = by_name.get(name).copied().unwrap_or(0) + carried_weight(accounts, name);
            weights.push(MemberWeight {
                member: name.clone(),
                own,
                kid: ridden.get(name).copied().unwrap_or(0),
            });
        }
        weights.sort_by(|a, b| a.member.cmp(&b.member));
        (weights, kid_ridden_total, kid_unridden_total)
    }

    /// Divide every pot day the Bank's ledger holds that the
    /// Split has not divided yet, in date order (§8a: the same
    /// daily close, catch-up shaped). Returns how many days this
    /// call divided. A divided day is never divided twice — the
    /// day records on disk are the memory.
    pub fn catch_up(
        &self,
        bank: &BankStore,
        accounts: &AccountsStore,
        benevolence: &BenevolenceStore,
    ) -> AppResult<usize> {
        let mut rows: Vec<AccrualRow> = bank.accrual_rows();
        rows.sort_by(|a, b| a.date.cmp(&b.date));
        if rows.is_empty() {
            return Ok(0);
        }
        let standing_lines = benevolence.all_standing()?;

        // One lock across the whole catch-up: the sweep and a
        // road's read may both call this, and a day divided by
        // one must be seen as divided by the other — never
        // divided twice.
        let mut data = self.data.lock().expect("split store lock");
        let mut divided = 0usize;
        for (index, row) in rows.iter().enumerate() {
            let already = data.records.iter().any(|record| match record {
                SplitRecord::Day(day) => day.date == row.date,
                SplitRecord::Share(_) => false,
            });
            if already {
                continue;
            }
            let Some(end_unix) = end_of_day_unix(&row.date) else {
                continue; // a date the ledger itself could not have written
            };
            let previous_balance = if index == 0 {
                0
            } else {
                rows[index - 1].balance_sats
            };
            let (weights, kid_ridden, kid_unridden) =
                self.day_weights(accounts, benevolence, &standing_lines, end_unix);
            let reserve_before: i64 = data.commons.iter().map(|record| record.sats_delta()).sum();
            let inputs = DayInputs {
                date: row.date.clone(),
                delta_sats: row.balance_sats - previous_balance,
                usd_price: row.usd_price,
                cumulative_before_usd_cents: data.cumulative_usd_cents,
                reserve_before_sats: reserve_before,
                weights,
                kid_weight_ridden: kid_ridden,
                kid_weight_unridden: kid_unridden,
            };
            let (mut day, shares) = divide_day(&self.config, &inputs);

            // Chain and append: the day, its shares, and the
            // Commons `in` line when a share was taken.
            let mut new_records: Vec<SplitRecord> = Vec::new();
            let mut prev = data
                .records
                .last()
                .map(|record| record.hash().to_string())
                .unwrap_or_else(|| GENESIS_HASH.to_string());
            day.prev_hash = prev.clone();
            day.hash = chain_hash(&prev, &day_payload(&day));
            prev = day.hash.clone();
            new_records.push(SplitRecord::Day(day.clone()));
            for mut share in shares {
                share.prev_hash = prev.clone();
                share.hash = chain_hash(&prev, &share_payload(&share));
                prev = share.hash.clone();
                new_records.push(SplitRecord::Share(share));
            }
            for record in &new_records {
                self.append_line(ACCRUAL_FILE, record)?;
                data.records.push(record.clone());
            }
            data.cumulative_usd_cents += day.inflow_usd_cents;

            if day.commons_sats > 0 {
                let commons_prev = data
                    .commons
                    .last()
                    .map(|record| record.hash().to_string())
                    .unwrap_or_else(|| GENESIS_HASH.to_string());
                let mut record = CommonsRecord::In {
                    date: day.date.clone(),
                    sats: day.commons_sats,
                    prev_hash: commons_prev.clone(),
                    hash: String::new(),
                };
                let payload = record.payload();
                if let CommonsRecord::In { hash, .. } = &mut record {
                    *hash = chain_hash(&commons_prev, &payload);
                }
                self.append_line(COMMONS_FILE, &record)?;
                data.commons.push(record);
            }

            // The Charter text stands on disk from the first
            // divided day (§7.3: published, versioned in the
            // open — a file beside the Bank's config).
            if !data.config_on_disk {
                self.save_config()?;
                data.config_on_disk = true;
            }
            divided += 1;
        }
        Ok(divided)
    }

    /// Record a published operating cost drawn on the Commons
    /// reserve (the founder's CLI act): a line in the Commons
    /// book — a record of a cost, never a movement of money.
    pub fn record_commons_cost(
        &self,
        usd_cents: i64,
        sats: i64,
        note: &str,
        now: u64,
    ) -> AppResult<CommonsRecord> {
        if usd_cents < 0 || sats < 0 {
            return Err("A cost is recorded as the positive amount it cost.".to_string());
        }
        if note.trim().is_empty() {
            return Err("A cost carries its words: say what the commons paid for.".to_string());
        }
        let mut data = self.data.lock().expect("split store lock");
        let prev = data
            .commons
            .last()
            .map(|record| record.hash().to_string())
            .unwrap_or_else(|| GENESIS_HASH.to_string());
        let mut record = CommonsRecord::Cost {
            at: now,
            usd_cents,
            sats,
            note: note.trim().to_string(),
            prev_hash: prev.clone(),
            hash: String::new(),
        };
        let payload = record.payload();
        if let CommonsRecord::Cost { hash, .. } = &mut record {
            *hash = chain_hash(&prev, &payload);
        }
        self.append_line(COMMONS_FILE, &record)?;
        data.commons.push(record.clone());
        Ok(record)
    }

    fn save_config(&self) -> AppResult<()> {
        let text = serde_json::to_string_pretty(&self.config)
            .map_err(|error| format!("Could not serialize {CONFIG_FILE}: {error}"))?;
        write_private_file_atomic(&self.dir.join(CONFIG_FILE), format!("{text}\n"))
    }

    /// Append one record to a chained ledger file (the Standing
    /// ledger's idiom: open-append, write, sync).
    fn append_line<T: Serialize>(&self, name: &str, record: &T) -> AppResult<()> {
        let path = self.dir.join(name);
        let text = serde_json::to_string(record)
            .map_err(|error| format!("Could not serialize a line for {name}: {error}"))?;
        let mut options = OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&path)
            .map_err(|error| format!("Could not open {}: {error}", path.display()))?;
        file.write_all(format!("{text}\n").as_bytes())
            .map_err(|error| format!("Could not write {}: {error}", path.display()))?;
        file.sync_all()
            .map_err(|error| format!("Could not sync {}: {error}", path.display()))?;
        Ok(())
    }
}

// ---------------------------------------------------------------------
// The settlement table — a fold, never an execution (§5.3, §8b)
// ---------------------------------------------------------------------

/// One member's folded line of the settlement table: their
/// accrued citizenship and Standing sats across every divided
/// day, and where the total stands against the dust thresholds
/// (§5.2). `payment_hash` is always null — nothing has been
/// paid, and the table says so rather than implying otherwise.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MemberTotal {
    pub member: String,
    pub citizenship_sats: i64,
    pub standing_sats: i64,
    pub total_sats: i64,
    /// ready_onchain | ready_lightning | waiting | unvalued.
    pub status: String,
    pub days: usize,
}

/// The settlement table (§5.3's public reconciliation, minus
/// the execution the boundary forbids): opening pot, inflow,
/// fee reserve as a number, the doors' totals, the per-member
/// table, the residual and why it exists. Anyone can recompute
/// it from the two ledgers — the Bank's accrual and this one.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SplitTable {
    pub computed_at: u64,
    pub settlement_status: String,
    pub boundary: String,
    pub days_divided: usize,
    pub inflow_sats: i64,
    /// Cumulative gross inflow in cents after the last
    /// divided day — the figure the eras are read against.
    pub cumulative_usd_cents: i64,
    pub fee_reserve_sats: i64,
    pub fee_reserve_declared: bool,
    pub distributable_sats: i64,
    pub founder_sats: i64,
    pub commons_sats: i64,
    pub commons_overflow_sats: i64,
    pub members_sats: i64,
    pub residual_sats: i64,
    pub reserve_sats: i64,
    pub members: Vec<MemberTotal>,
    /// The chain does not name streams: gifts, pot-addressed
    /// tips, the official-merch margin gift and the Return's
    /// Bank third all arrive as deposits to one address (§1.1),
    /// and no book in this Core can tell them apart. Stream
    /// attribution is a founder-side record, not a chain fact,
    /// and the table refuses to invent it.
    pub inflow_by_stream: Option<serde_json::Value>,
    pub notes: Vec<String>,
}

/// A member total's dust standing (§5.2) at a price: on-chain
/// ready at $33, Lightning ready at $0.33, waiting below, and
/// unvalued when no price stands to value it by.
fn dust_status(config: &SplitConfig, total_sats: i64, price: Option<f64>) -> String {
    match usd_cents_of(total_sats, price) {
        None => "unvalued".to_string(),
        Some(cents) if cents >= config.dust_onchain_usd_cents => "ready_onchain".to_string(),
        Some(cents) if cents >= config.dust_lightning_usd_cents => "ready_lightning".to_string(),
        _ => "waiting".to_string(),
    }
}

impl SplitStore {
    /// Fold every divided day into the settlement table (§8b).
    /// The fold is the whole computation: the generator holds no
    /// state of its own, so the table can be recomputed by
    /// anyone, any time, from the ledgers (§5.3).
    pub fn settlement_table(&self, price: Option<f64>, now: u64) -> SplitTable {
        let data = self.data.lock().expect("split store lock");
        let mut days_divided = 0usize;
        let mut inflow_sats = 0i64;
        let mut cumulative_usd_cents = 0i64;
        let mut fee_reserve_sats = 0i64;
        let mut distributable_sats = 0i64;
        let mut founder_sats = 0i64;
        let mut commons_sats = 0i64;
        let mut commons_overflow_sats = 0i64;
        let mut members_sats = 0i64;
        let mut residual_sats = 0i64;
        let mut by_member: BTreeMap<String, (i64, i64, usize)> = BTreeMap::new();
        for record in &data.records {
            match record {
                SplitRecord::Day(day) => {
                    days_divided += 1;
                    inflow_sats += day.inflow_sats;
                    cumulative_usd_cents = day.cumulative_usd_cents;
                    fee_reserve_sats += day.fee_reserve_sats;
                    distributable_sats += day.distributable_sats;
                    founder_sats += day.founder_sats;
                    commons_sats += day.commons_sats;
                    commons_overflow_sats += day.commons_overflow_sats;
                    members_sats += day.members_sats;
                    residual_sats += day.residual_sats;
                }
                SplitRecord::Share(share) => {
                    let entry = by_member.entry(share.member.clone()).or_default();
                    entry.0 += share.citizenship_sats;
                    entry.1 += share.standing_sats;
                    entry.2 += 1;
                }
            }
        }
        let reserve_sats: i64 = data.commons.iter().map(|r| r.sats_delta()).sum();
        let mut members: Vec<MemberTotal> = by_member
            .into_iter()
            .map(|(member, (citizenship, standing, days))| {
                let total = citizenship + standing;
                MemberTotal {
                    member,
                    citizenship_sats: citizenship,
                    standing_sats: standing,
                    total_sats: total,
                    status: dust_status(&self.config, total, price),
                    days,
                }
            })
            .collect();
        members.sort_by(|a, b| {
            b.total_sats
                .cmp(&a.total_sats)
                .then(a.member.cmp(&b.member))
        });

        let mut notes = vec![
            "The residual is whole-sat rounding and any Standing pool a day could not divide; \
             it waits in the pot, named here, and its fate is the Charter's to declare (§5.3)."
                .to_string(),
        ];
        if !self.config.fee_reserve_declared {
            notes.push(
                "The fee reserve stands undeclared: the Charter has not named its figure, \
                 so the reserve taken is 0 and this line says so (§2)."
                    .to_string(),
            );
        }
        SplitTable {
            computed_at: now,
            settlement_status: SETTLEMENT_STATUS.to_string(),
            boundary: BOUNDARY_WORDS.to_string(),
            days_divided,
            inflow_sats,
            cumulative_usd_cents,
            fee_reserve_sats,
            fee_reserve_declared: self.config.fee_reserve_declared,
            distributable_sats,
            founder_sats,
            commons_sats,
            commons_overflow_sats,
            members_sats,
            residual_sats,
            reserve_sats,
            members,
            inflow_by_stream: None,
            notes,
        }
    }

    /// The `/api/v1/split` answer for one member: the rule in
    /// plain numbers, the whole public accounting, and the
    /// member's own folded share (§5.2: visible in the member's
    /// own view, growing with every division).
    pub fn member_view(&self, member: &str, bank: &BankStore, now: u64) -> serde_json::Value {
        let price = bank.cache().and_then(|cache| cache.usd);
        let table = self.settlement_table(price, now);
        let mine = table.members.iter().find(|line| line.member == member);
        let era_now = self.config.era_for(self.cumulative_usd_cents_now());
        let eras: Vec<serde_json::Value> = self
            .config
            .eras
            .iter()
            .map(|era| {
                serde_json::json!({
                    "name": era.name,
                    "below_usd": era.below_usd_cents.map(|cents| cents as f64 / 100.0),
                    "founder_pct": era.founder_bps as f64 / 100.0,
                    "commons_pct": era.commons_bps as f64 / 100.0,
                    "members_pct": era.members_bps as f64 / 100.0,
                })
            })
            .collect();
        let reserve_cents = usd_cents_of(table.reserve_sats, price);
        serde_json::json!({
            "ok": true,
            "label": "SPLIT",
            "bank_configured": bank.configured(),
            "settlement": {
                "status": table.settlement_status,
                "words": table.boundary,
            },
            "rule": {
                "eras": eras,
                "era_now": era_now.name,
                "citizenship": "One third of the Members' Door is shared equally among the day's members; two thirds divide by Standing.",
                "commons_cap_months": self.config.commons_cap_months,
                "commons_monthly_costs_usd": self.config.commons_monthly_costs_usd_cents as f64 / 100.0,
                "fee_reserve_declared": self.config.fee_reserve_declared,
            },
            "bank": bank.view(now),
            "totals": {
                "days_divided": table.days_divided,
                "inflow_sats": table.inflow_sats,
                "fee_reserve_sats": table.fee_reserve_sats,
                "founder_sats": table.founder_sats,
                "commons_sats": table.commons_sats,
                "commons_overflow_sats": table.commons_overflow_sats,
                "members_sats": table.members_sats,
                "residual_sats": table.residual_sats,
            },
            "commons": {
                "reserve_sats": table.reserve_sats,
                "reserve_usd": reserve_cents.map(|cents| cents as f64 / 100.0),
                "target_usd": self.config.commons_target_usd_cents() as f64 / 100.0,
                "full": reserve_cents
                    .is_some_and(|cents| cents >= self.config.commons_target_usd_cents()),
            },
            "mine": {
                "member": member,
                "citizenship_sats": mine.map(|line| line.citizenship_sats).unwrap_or(0),
                "standing_sats": mine.map(|line| line.standing_sats).unwrap_or(0),
                "total_sats": mine.map(|line| line.total_sats).unwrap_or(0),
                "total_usd": mine.and_then(|line| usd_cents_of(line.total_sats, price))
                    .map(|cents| cents as f64 / 100.0),
                "status": mine.map(|line| line.status.clone())
                    .unwrap_or_else(|| dust_status(&self.config, 0, price)),
                "days": mine.map(|line| line.days).unwrap_or(0),
            },
        })
    }

    /// The `/api/v1/split/table` answer: the whole public
    /// reconciliation (§5.3) as JSON — totals public, a member's
    /// amounts under their member identifier, never a real name
    /// or a wallet history.
    pub fn table_view(&self, bank: &BankStore, now: u64) -> serde_json::Value {
        let price = bank.cache().and_then(|cache| cache.usd);
        let table = self.settlement_table(price, now);
        let members: Vec<serde_json::Value> = table
            .members
            .iter()
            .map(|line| {
                serde_json::json!({
                    "member": line.member,
                    "citizenship_sats": line.citizenship_sats,
                    "standing_sats": line.standing_sats,
                    "total_sats": line.total_sats,
                    "total_usd": usd_cents_of(line.total_sats, price)
                        .map(|cents| cents as f64 / 100.0),
                    "status": line.status,
                    "days": line.days,
                    "payment_hash": serde_json::Value::Null,
                })
            })
            .collect();
        serde_json::json!({
            "ok": true,
            "label": "SPLIT",
            "computed_at": table.computed_at,
            "settlement_status": table.settlement_status,
            "boundary": table.boundary,
            "bank": bank.view(now),
            "days_divided": table.days_divided,
            "inflow_sats": table.inflow_sats,
            "inflow_by_stream": table.inflow_by_stream,
            "fee_reserve_sats": table.fee_reserve_sats,
            "fee_reserve_declared": table.fee_reserve_declared,
            "distributable_sats": table.distributable_sats,
            "founder_sats": table.founder_sats,
            "commons_sats": table.commons_sats,
            "commons_overflow_sats": table.commons_overflow_sats,
            "members_sats": table.members_sats,
            "residual_sats": table.residual_sats,
            "reserve_sats": table.reserve_sats,
            "members": members,
            "notes": table.notes,
        })
    }

    fn cumulative_usd_cents_now(&self) -> i64 {
        self.data
            .lock()
            .expect("split store lock")
            .cumulative_usd_cents
    }
}

// ---------------------------------------------------------------------
// The sweep + the founder CLI
// ---------------------------------------------------------------------

/// Spawns the Split's catch-up sweep on the running Core
/// (called from `lib.rs` after bind, beside the Bank's watcher):
/// every minute, divide any pot day the Bank's ledger has closed
/// that the Split has not. The sweep is bookkeeping, not a wall —
/// a failure is logged and the next tick tries again, and the
/// roads run the same catch-up before they answer, so a face
/// never reads stale books.
pub(crate) fn spawn_split_sweep(state: Arc<AppState>) {
    println!("split: the books stand open — settlement waits for counsel ({SETTLEMENT_STATUS})");
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(60));
        loop {
            ticker.tick().await;
            if let Err(error) =
                state
                    .split
                    .catch_up(&state.bank, &state.accounts, &state.benevolence)
            {
                eprintln!("split: the day's division went unwritten: {error}");
            }
        }
    });
}

/// Loads every store the CLI reads, from the standing state dir
/// (the `bank status` idiom: the CLI and the server can never
/// disagree about where the books live).
fn load_cli_stores(
    base_dir: Option<&Path>,
) -> AppResult<(SplitStore, BankStore, AccountsStore, BenevolenceStore)> {
    let config = crate::config::load_core_config(base_dir)?;
    let bank = crate::bank::load_bank_store(base_dir, &config)?;
    let accounts = crate::accounts::load_accounts_store(base_dir)?;
    let benevolence = crate::benevolence::load_benevolence_store(base_dir)?;
    let split = load_split_store(base_dir)?;
    split.catch_up(&bank, &accounts, &benevolence)?;
    Ok((split, bank, accounts, benevolence))
}

/// A snapshot for `split status`: the config in force, the
/// books' size, and the folded table's headline numbers.
pub struct SplitStatus {
    pub config: SplitConfig,
    pub days_divided: usize,
    pub share_lines: usize,
    pub commons_lines: usize,
    pub table: SplitTable,
    pub chain_ok: bool,
    pub commons_chain_ok: bool,
}

pub fn split_status(base_dir: Option<&Path>, now: u64) -> AppResult<SplitStatus> {
    let (split, bank, _accounts, _benevolence) = load_cli_stores(base_dir)?;
    let price = bank.cache().and_then(|cache| cache.usd);
    let records = split.records();
    let commons = split.commons_records();
    Ok(SplitStatus {
        config: split.config().clone(),
        days_divided: records
            .iter()
            .filter(|r| matches!(r, SplitRecord::Day(_)))
            .count(),
        share_lines: records
            .iter()
            .filter(|r| matches!(r, SplitRecord::Share(_)))
            .count(),
        commons_lines: commons.len(),
        table: split.settlement_table(price, now),
        chain_ok: verify_split_records(&records),
        commons_chain_ok: verify_commons_records(&commons),
    })
}

/// The settlement table as JSON, for `split table`.
pub fn split_table_json(base_dir: Option<&Path>, now: u64) -> AppResult<serde_json::Value> {
    let (split, bank, _accounts, _benevolence) = load_cli_stores(base_dir)?;
    Ok(split.table_view(&bank, now))
}

/// `split commons-cost`: the founder records a published cost
/// drawn on the Commons reserve. A record, never a movement.
pub fn split_record_commons_cost(
    base_dir: Option<&Path>,
    usd_cents: i64,
    sats: i64,
    note: &str,
    now: u64,
) -> AppResult<CommonsRecord> {
    let (split, _bank, _accounts, _benevolence) = load_cli_stores(base_dir)?;
    split.record_commons_cost(usd_cents, sats, note, now)
}

// ---------------------------------------------------------------------
// Tests. The fixture numbers are the sheet's own (§4.1's worked
// example, divided by hand in the design and recomputed here);
// no test touches a live explorer or a real account — temp
// state dirs and lab names only.
// ---------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        accounts::load_accounts_store, bank::load_bank_store, benevolence::load_benevolence_store,
        config::CoreConfig,
    };
    use base64::Engine as _;
    use tempfile::tempdir;

    /// 2026-11-27 01:00 UTC — before the fixture days close.
    const T_SEED: u64 = 1_795_741_200;
    /// 2026-11-27 02:00 UTC — the fixture Standing closes then.
    const T_ACT: u64 = 1_795_744_800;
    const PRICE: f64 = 60_000.0;

    fn weight(member: &str, own: u64) -> MemberWeight {
        MemberWeight {
            member: member.to_string(),
            own,
            kid: 0,
        }
    }

    fn inputs(delta: i64, weights: Vec<MemberWeight>) -> DayInputs {
        DayInputs {
            date: "2026-11-27".to_string(),
            delta_sats: delta,
            usd_price: Some(PRICE),
            cumulative_before_usd_cents: 0,
            reserve_before_sats: 0,
            weights,
            kid_weight_ridden: 0,
            kid_weight_unridden: 0,
        }
    }

    #[test]
    fn the_charter_text_stands_by_default() {
        let config = SplitConfig::default();
        assert_eq!(config.era_for(0).name, "two");
        assert_eq!(config.era_for(3_333_299).name, "two");
        assert_eq!(config.era_for(3_333_300).name, "town");
        assert_eq!(config.era_for(99_999_999).name, "town");
        assert_eq!(config.era_for(100_000_000).name, "world");
        let world = config.era_for(100_000_000);
        assert_eq!(
            (world.founder_bps, world.commons_bps, world.members_bps),
            (300, 2_000, 7_700)
        );
        assert_eq!(config.commons_target_usd_cents(), 33 * 535);
        assert_eq!(end_of_day_unix("2026-11-27"), Some(1_795_823_999));
        assert_eq!(days_from_date("2026-02-30"), None, "not a real day");
        assert_eq!(days_from_date("2026-11-27"), Some(20_784));
    }

    #[test]
    fn the_hundred_dollar_month_divides_as_the_sheet_prints() {
        // §4.1: $100 in, $1.00 fee reserve declared, $99.00
        // distributable, five members, Standing 330/231/99/66/33.
        let config = SplitConfig {
            fee_reserve_sats: 1_667,
            fee_reserve_declared: true,
            ..Default::default()
        };
        let (day, shares) = divide_day(
            &config,
            &inputs(
                166_667,
                vec![
                    weight("knight", 330),
                    weight("dame", 231),
                    weight("f99", 99),
                    weight("f66", 66),
                    weight("f33", 33),
                ],
            ),
        );
        assert_eq!(day.inflow_sats, 166_667);
        assert_eq!(day.inflow_usd_cents, 10_000, "$100.00 of inflow");
        assert_eq!(day.fee_reserve_sats, 1_667);
        assert_eq!(day.distributable_sats, 165_000);
        assert_eq!(day.founder_sats, 16_500, "the Founder's Door: $9.90");
        assert_eq!(day.commons_sats, 33_000, "the Commons Door: $19.80");
        assert_eq!(day.commons_overflow_sats, 0);
        assert_eq!(day.members_sats, 115_500, "the Members' Door: $69.30");
        assert_eq!(day.citizenship_pool_sats, 38_500);
        assert_eq!(day.standing_pool_sats, 77_000);
        assert_eq!(day.total_weight, 759);
        let by_name: HashMap<&str, &ShareRecord> =
            shares.iter().map(|s| (s.member.as_str(), s)).collect();
        for share in shares.iter() {
            assert_eq!(share.citizenship_sats, 7_700, "$4.62 each");
        }
        assert_eq!(by_name["knight"].standing_sats, 33_478, "≈ $20.09");
        assert_eq!(by_name["dame"].standing_sats, 23_434, "≈ $14.06");
        assert_eq!(by_name["f99"].standing_sats, 10_043, "≈ $6.03");
        assert_eq!(by_name["f66"].standing_sats, 6_695, "≈ $4.02");
        assert_eq!(by_name["f33"].standing_sats, 3_347, "≈ $2.01");
        assert_eq!(day.residual_sats, 3, "the whole-sat remainder, named");
    }

    #[test]
    fn the_crossing_day_divides_at_the_old_era() {
        // §4.3's shape: cumulative crosses $33,333 during the
        // day — the day still divides at Era of Two; the next
        // day divides at Era of the Town.
        let config = SplitConfig::default();
        let mut first = inputs(3_334, vec![weight("knight", 3)]);
        first.cumulative_before_usd_cents = 3_333_200; // $33,332.00
        let (day, _) = divide_day(&config, &first);
        assert_eq!(day.era, "two");
        assert_eq!(day.founder_bps, 1_000);
        assert_eq!(day.cumulative_usd_cents, 3_333_400);

        let mut second = inputs(3_334, vec![weight("knight", 3)]);
        second.cumulative_before_usd_cents = day.cumulative_usd_cents;
        let (day2, _) = divide_day(&config, &second);
        assert_eq!(day2.era, "town");
        assert_eq!(day2.founder_bps, 500);
    }

    #[test]
    fn a_full_reserve_overflows_entire_to_the_members() {
        // The reserve stands at $180.00 of value against a
        // $176.55 cap (33 × $5.35): the whole Commons share
        // overflows (§2.2), and the reserve does not grow.
        let config = SplitConfig::default();
        let mut day_inputs = inputs(166_667, vec![weight("knight", 3)]);
        day_inputs.reserve_before_sats = 300_000;
        let (day, _) = divide_day(&config, &day_inputs);
        assert_eq!(day.commons_sats, 0);
        assert_eq!(day.commons_overflow_sats, 33_333);
        assert_eq!(day.founder_sats, 16_666);
        assert_eq!(day.members_sats, 150_001);
        assert_eq!(day.reserve_after_sats, 300_000);
    }

    #[test]
    fn a_shrinking_day_divides_nothing() {
        let config = SplitConfig::default();
        let (day, shares) = divide_day(&config, &inputs(-5_000, vec![weight("knight", 3)]));
        assert_eq!(day.inflow_sats, 0);
        assert_eq!(day.distributable_sats, 0);
        assert_eq!(day.founder_sats + day.commons_sats + day.members_sats, 0);
        assert!(shares.is_empty());
        assert_eq!(day.residual_sats, 0);
    }

    #[test]
    fn no_weight_means_the_standing_pool_waits_as_residual() {
        let config = SplitConfig::default();
        let (day, shares) = divide_day(
            &config,
            &inputs(90_000, vec![weight("knight", 0), weight("dame", 0)]),
        );
        // Members' Door 63,000: citizenship 21,000 → 10,500 each;
        // the Standing pool (42,000) has no weight to divide by
        // and waits whole as the residual.
        assert_eq!(day.members_sats, 63_000);
        for share in &shares {
            assert_eq!(share.citizenship_sats, 10_500);
            assert_eq!(share.standing_sats, 0);
        }
        assert_eq!(day.residual_sats, 42_000);
    }

    // ----- the store, end to end -----

    fn activate(accounts: &AccountsStore, name: &str, now: u64) {
        accounts.seed_account(name, now).expect("seed");
        let code = accounts.issue_code(name, now).expect("issue code");
        let ticket = accounts.begin_activation(name, &code, now).expect("begin");
        let pubkey = base64::engine::general_purpose::STANDARD.encode([7u8; 32]);
        accounts
            .complete_activation(
                &ticket,
                "correct horse battery",
                &format!("{name}@example.com"),
                &pubkey,
                None,
                now,
            )
            .expect("complete activation");
    }

    /// A standing.jsonl fixture line. The Split reads the
    /// ledger's members, amounts and close times; the chain's
    /// own validity is the Benevolence store's proven burden
    /// (its suite), so the fixture's hash fields are plainly
    /// marked rather than forged to look real.
    fn standing_line(member: &str, amount: u64, closed_at: u64) -> String {
        serde_json::json!({
            "id": format!("fixture-{member}-{amount}"),
            "act_id": "fixture-act",
            "member": member,
            "amount": amount,
            "band": "task",
            "role": "helper",
            "witnesses": ["knight"],
            "source": "benevolence",
            "closed_at": closed_at,
            "prev_hash": "fixture",
            "hash": "fixture",
        })
        .to_string()
    }

    fn write_accrual(dir: &Path, rows: &[(&str, i64)]) {
        let rows: Vec<serde_json::Value> = rows
            .iter()
            .map(|(date, balance)| {
                serde_json::json!({
                    "date": date,
                    "balance_sats": balance,
                    "usd_price": PRICE,
                    "usd_value": *balance as f64 / 1e8 * PRICE,
                })
            })
            .collect();
        fs::write(
            dir.join("bank-accrual.json"),
            serde_json::to_string(&rows).expect("rows"),
        )
        .expect("write accrual");
    }

    fn stores(dir: &Path) -> (SplitStore, BankStore, AccountsStore, BenevolenceStore) {
        let config = CoreConfig::default();
        let bank = load_bank_store(Some(dir), &config).expect("bank store");
        let accounts = load_accounts_store(Some(dir)).expect("accounts store");
        let benevolence = load_benevolence_store(Some(dir)).expect("benevolence store");
        let split = load_split_store(Some(dir)).expect("split store");
        (split, bank, accounts, benevolence)
    }

    #[test]
    fn catch_up_divides_the_bank_ledger_once_and_the_fold_agrees() {
        let dir = tempdir().expect("tempdir");
        let dir = dir.path();
        write_accrual(dir, &[("2026-11-27", 5_006), ("2026-11-28", 11_673)]);
        fs::write(
            dir.join("standing.jsonl"),
            format!(
                "{}\n{}\n",
                standing_line("knight", 9, T_ACT),
                standing_line("dame", 3, T_ACT)
            ),
        )
        .expect("standing fixture");

        let (split, bank, accounts, benevolence) = stores(dir);
        activate(&accounts, "knight", T_SEED);
        activate(&accounts, "dame", T_SEED);
        // A pending account and a stranger's mask lines: neither
        // divides (§3.2, §3.5).
        accounts.seed_account("pendingpete", T_SEED).expect("seed");

        let divided = split
            .catch_up(&bank, &accounts, &benevolence)
            .expect("catch up");
        assert_eq!(divided, 2);
        let again = split
            .catch_up(&bank, &accounts, &benevolence)
            .expect("catch up again");
        assert_eq!(again, 0, "a divided day is never divided twice");

        let records = split.records();
        let days: Vec<&DayRecord> = records
            .iter()
            .filter_map(|r| match r {
                SplitRecord::Day(day) => Some(day),
                _ => None,
            })
            .collect();
        assert_eq!(days.len(), 2);
        // Day one: the whole standing balance is the first
        // day's inflow (the pot started empty).
        let day = days[0];
        assert_eq!(day.inflow_sats, 5_006);
        assert_eq!(
            (day.founder_sats, day.commons_sats, day.members_sats),
            (500, 1_001, 3_505)
        );
        assert_eq!(day.eligible, vec!["dame".to_string(), "knight".to_string()]);
        assert_eq!(day.total_weight, 12);
        assert_eq!(day.residual_sats, 1);
        // Day two divides only the delta.
        assert_eq!(days[1].inflow_sats, 6_667);
        assert_eq!(
            (
                days[1].founder_sats,
                days[1].commons_sats,
                days[1].members_sats
            ),
            (666, 1_333, 4_668)
        );

        assert!(verify_split_records(&records), "the chain verifies");
        assert!(verify_commons_records(&split.commons_records()));
        assert_eq!(split.reserve_sats(), 1_001 + 1_333);
        assert!(
            dir.join(CONFIG_FILE).exists(),
            "the Charter text stands on disk from the first divided day"
        );

        // The fold: knight (584+1752) + (778+2334); dame
        // (584+584) + (778+778). Settlement pays nobody.
        let table = split.settlement_table(Some(PRICE), T_ACT);
        assert_eq!(table.settlement_status, "counsel_pending");
        assert_eq!(table.days_divided, 2);
        assert_eq!(table.inflow_sats, 11_673);
        let knight = table
            .members
            .iter()
            .find(|m| m.member == "knight")
            .expect("knight line");
        assert_eq!(knight.total_sats, 2_336 + 3_112);
        let dame = table
            .members
            .iter()
            .find(|m| m.member == "dame")
            .expect("dame line");
        assert_eq!(dame.total_sats, 1_168 + 1_556);
        assert!(table.inflow_by_stream.is_none(), "streams are not invented");
    }

    #[test]
    fn kid_weight_rides_to_the_money_parent() {
        let dir = tempdir().expect("tempdir");
        let dir = dir.path();
        write_accrual(dir, &[("2026-11-27", 10_000)]);
        fs::write(
            dir.join("standing.jsonl"),
            format!(
                "{}\n{}\n",
                standing_line("mother", 9, T_ACT),
                standing_line("kid", 33, T_ACT)
            ),
        )
        .expect("standing fixture");

        let (split, bank, accounts, benevolence) = stores(dir);
        activate(&accounts, "mother", T_SEED);
        accounts
            .bring_in_child("mother", "kid", 2019, true, T_SEED)
            .expect("bring in");

        let divided = split
            .catch_up(&bank, &accounts, &benevolence)
            .expect("catch up");
        assert_eq!(divided, 1);
        let records = split.records();
        let day = match &records[0] {
            SplitRecord::Day(day) => day,
            _ => panic!("the day stands first"),
        };
        assert_eq!(
            day.eligible,
            vec!["mother".to_string()],
            "the kid holds no slice"
        );
        assert_eq!(day.kid_weight_ridden, 33);
        assert_eq!(day.kid_weight_unridden, 0);
        assert_eq!(day.total_weight, 42);
        let share = match &records[1] {
            SplitRecord::Share(share) => share,
            _ => panic!("the mother's share follows"),
        };
        assert_eq!(share.member, "mother");
        assert_eq!(share.own_weight, 9);
        assert_eq!(share.kid_weight, 33);
        // Members' Door 7,000: citizenship 2,333 to the mother
        // whole; the Standing pool (4,667) is hers whole too —
        // she is the only weight standing.
        assert_eq!(share.citizenship_sats, 2_333);
        assert_eq!(share.standing_sats, 4_667);
    }

    #[test]
    fn carried_bridge_standing_counts_from_redemption_and_a_masks_never_does() {
        let dir = tempdir().expect("tempdir");
        let dir = dir.path();
        write_accrual(dir, &[("2026-11-27", 10_000)]);
        // The mask's own lines, under the mask's name: not an
        // account, never counted (§3.5).
        fs::write(
            dir.join("standing.jsonl"),
            format!("{}\n", standing_line("ghostmask", 21, T_ACT)),
        )
        .expect("standing fixture");

        let (split, bank, accounts, benevolence) = stores(dir);
        activate(&accounts, "walker", T_SEED);
        activate(&accounts, "knight", T_SEED);

        // The bridge: the founder sets the word; a claim sealed
        // under it carries the mask's 21 onto walker's account.
        accounts
            .set_bridge_word("a long enough bridge word for the lab")
            .expect("bridge word");
        let payload = serde_json::json!({
            "v": 1, "id": "claim-1", "tid": "troll-1", "mask": "ghostmask",
            "standing": 21, "by": "knight", "at": T_SEED, "exp": T_SEED + 33 * 86_400,
        });
        let body = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(serde_json::to_vec(&payload).expect("payload"));
        let key = ring::hmac::Key::new(
            ring::hmac::HMAC_SHA256,
            b"a long enough bridge word for the lab",
        );
        let seal = ring::hmac::sign(&key, format!("mkc1.{body}").as_bytes());
        let token = format!(
            "mkc1.{}.{}",
            body,
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(seal.as_ref())
        );
        let carried = accounts
            .redeem_claim("walker", &token, T_SEED + 60)
            .expect("redeem");
        assert_eq!(carried.standing, 21);

        split
            .catch_up(&bank, &accounts, &benevolence)
            .expect("catch up");
        let records = split.records();
        let day = match &records[0] {
            SplitRecord::Day(day) => day,
            _ => panic!("the day stands first"),
        };
        assert_eq!(day.total_weight, 21, "the carried 21, and only it");
        let walker = records.iter().find_map(|r| match r {
            SplitRecord::Share(share) if share.member == "walker" => Some(share),
            _ => None,
        });
        let walker = walker.expect("walker's share");
        assert_eq!(walker.own_weight, 21);
        assert!(records.iter().all(|r| match r {
            SplitRecord::Share(share) => share.member != "ghostmask",
            _ => true,
        }));
    }

    #[test]
    fn an_amendment_applies_forward_only() {
        let dir = tempdir().expect("tempdir");
        let dir = dir.path();
        write_accrual(dir, &[("2026-11-27", 10_000), ("2026-11-28", 20_000)]);
        let (split, _bank, accounts, benevolence) = stores(dir);
        activate(&accounts, "knight", T_SEED);

        // Divide only the first day: a one-row ledger.
        write_accrual(dir, &[("2026-11-27", 10_000)]);
        let bank = load_bank_store(Some(dir), &CoreConfig::default()).expect("bank reload");
        split
            .catch_up(&bank, &accounts, &benevolence)
            .expect("first catch up");

        // The Charter is amended (the founder's pen, in the
        // open): Era of Two's founder share doubles.
        let mut amended = SplitConfig::default();
        amended.eras[0].founder_bps = 2_000;
        amended.eras[0].members_bps = 6_000;
        fs::write(
            dir.join(CONFIG_FILE),
            serde_json::to_string_pretty(&amended).expect("amended"),
        )
        .expect("write amended config");
        write_accrual(dir, &[("2026-11-27", 10_000), ("2026-11-28", 20_000)]);
        let (split2, bank2, accounts2, benevolence2) = stores(dir);
        let _ = (&split, &accounts, &benevolence);
        split2
            .catch_up(&bank2, &accounts2, &benevolence2)
            .expect("second catch up");

        let days: Vec<DayRecord> = split2
            .records()
            .iter()
            .filter_map(|r| match r {
                SplitRecord::Day(day) => Some(day.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(days.len(), 2);
        assert_eq!(days[0].founder_bps, 1_000, "the accrued day keeps its era");
        assert_eq!(days[0].founder_sats, 1_000);
        assert_eq!(days[1].founder_bps, 2_000, "the amendment rules forward");
        assert_eq!(days[1].founder_sats, 2_000);
    }

    #[test]
    fn a_commons_cost_is_a_record_and_draws_the_reserve() {
        let dir = tempdir().expect("tempdir");
        let dir = dir.path();
        write_accrual(dir, &[("2026-11-27", 10_000)]);
        let (split, bank, accounts, benevolence) = stores(dir);
        activate(&accounts, "knight", T_SEED);
        split
            .catch_up(&bank, &accounts, &benevolence)
            .expect("catch up");
        assert_eq!(split.reserve_sats(), 2_000);

        let record = split
            .record_commons_cost(535, 1_500, "OVH — the door's rent", T_ACT)
            .expect("record cost");
        assert_eq!(record.sats_delta(), -1_500);
        assert_eq!(split.reserve_sats(), 500);
        assert!(verify_commons_records(&split.commons_records()));

        assert!(
            split
                .record_commons_cost(-1, 0, "backwards", T_ACT)
                .is_err()
        );
        assert!(split.record_commons_cost(1, 1, "  ", T_ACT).is_err());
    }

    #[test]
    fn a_mint_suspension_excludes_the_member_from_the_day_and_the_lift_restores_them() {
        // BENEVOLENCE §3.5.6 (B2): the Split's eligibility reads
        // the suspension record standing in the Benevolence
        // store, at the day's close.
        let dir = tempdir().expect("tempdir");
        let dir = dir.path();
        write_accrual(dir, &[("2026-11-27", 10_000)]);
        fs::write(
            dir.join("standing.jsonl"),
            format!(
                "{}\n{}\n",
                standing_line("knight", 9, T_ACT),
                standing_line("dame", 3, T_ACT)
            ),
        )
        .expect("standing fixture");

        let (split, bank, accounts, benevolence) = stores(dir);
        activate(&accounts, "knight", T_SEED);
        activate(&accounts, "dame", T_SEED);
        benevolence
            .suspend_mint(
                "dame",
                "knight",
                "Reciprocal closes, one afternoon.",
                T_SEED,
            )
            .expect("suspend dame");
        // The door reads the record.
        let day_one_end = end_of_day_unix("2026-11-27").expect("day end");
        assert!(
            split
                .mint_suspended(&benevolence, day_one_end)
                .contains("dame")
        );
        assert!(
            !split
                .mint_suspended(&benevolence, day_one_end)
                .contains("knight")
        );

        let divided = split
            .catch_up(&bank, &accounts, &benevolence)
            .expect("catch up");
        assert_eq!(divided, 1);
        let records = split.records();
        let day = match &records[0] {
            SplitRecord::Day(day) => day,
            _ => panic!("the day stands first"),
        };
        assert_eq!(
            day.eligible,
            vec!["knight".to_string()],
            "the suspended member takes no slice of the day"
        );
        assert_eq!(day.total_weight, 9, "only knight's weight stands");
        // The table still sums: knight's share plus the named
        // residual is the whole Members' Door.
        let share_total: i64 = records
            .iter()
            .filter_map(|record| match record {
                SplitRecord::Share(share) => Some(share.citizenship_sats + share.standing_sats),
                _ => None,
            })
            .sum();
        assert_eq!(share_total + day.residual_sats, day.members_sats);
        assert!(records.iter().all(|record| match record {
            SplitRecord::Share(share) => share.member == "knight",
            _ => true,
        }));

        // The lift lands after the first day closed and before
        // the second does: the first day stays as divided, and
        // the second day counts dame again.
        benevolence
            .lift_mint_suspension("dame", "knight", 1_795_850_000)
            .expect("lift");
        write_accrual(dir, &[("2026-11-27", 10_000), ("2026-11-28", 20_000)]);
        let (split2, bank2, accounts2, benevolence2) = stores(dir);
        let day_two_end = end_of_day_unix("2026-11-28").expect("day end");
        assert!(
            split2
                .mint_suspended(&benevolence2, day_one_end)
                .contains("dame"),
            "the suspension stood at the first day's close"
        );
        assert!(
            split2.mint_suspended(&benevolence2, day_two_end).is_empty(),
            "and stands no longer at the second"
        );
        let divided = split2
            .catch_up(&bank2, &accounts2, &benevolence2)
            .expect("second catch up");
        assert_eq!(divided, 1, "only the new day divides");
        let days: Vec<DayRecord> = split2
            .records()
            .iter()
            .filter_map(|record| match record {
                SplitRecord::Day(day) => Some(day.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(days.len(), 2);
        assert_eq!(days[0].eligible, vec!["knight".to_string()]);
        assert_eq!(
            days[1].eligible,
            vec!["dame".to_string(), "knight".to_string()],
            "lifted, dame divides again"
        );
        assert_eq!(days[1].total_weight, 12);
    }
}
