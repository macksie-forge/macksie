//! THE BANK — the home Core's watch-only eye on the public treasury
//! (TREASURY-WALLET.md Addendum B; the sheet governs the wallet, this
//! module is the Core's half of it).
//!
//! The doctrine, carried over from the sheet verbatim:
//!
//! - **Watch-only.** The Core holds one public string — the Bank's
//!   `bc1q…` address, from `CoreConfig::bank_address` — and nothing
//!   else. There are no keys here, no wallet material of any kind;
//!   a total breach of this box cannot move a single sat. This
//!   module never signs, never sends, never spends: there is no
//!   code path from this watcher to a spend, by construction.
//! - **The chain is the only source.** A spawned task polls the
//!   address on mempool.space (primary) with blockstream.info as
//!   fallback — identical Esplora JSON, so failover is a base-URL
//!   change. The USD price rides the primary only (the fallback
//!   publishes none); a failed price read keeps the last good price
//!   and marks it stale.
//! - **Never zero, never a guess.** The display cache
//!   (`bank-cache.json`) keeps the last good reading whole through
//!   any outage, with its true timestamp. A Bank that has never
//!   been read is *unreadable*, and its view carries no figures at
//!   all. The cache is not a ledger: delete it and the next poll
//!   rebuilds it from the chain.
//! - **The accrual ledger is a ledger.** `bank-accrual.json` is
//!   append-only: one closing row per day the eye actually saw,
//!   written when the first successful poll of a new day finds the
//!   previous day's cache still standing. A date is appended at
//!   most once — re-polls, restarts, and clock nudges are no-ops.
//!   It feeds EXPANSION §12's daily payout accrual; the shares
//!   themselves are §12's business at settlement time, not this
//!   module's.
//! - **The triggers latch.** `multisig_due` (≥ $10,000 of value or
//!   ≥ 0.25 BTC — the sheet's §7) and `split_due` (≥ $1,000,000 —
//!   §12) are evaluated on every successful poll, latch once, and
//!   are never auto-cleared. A latch knocks the founders' wake
//!   topics with a content-free payload (`bank:multisig` /
//!   `bank:split` — it says *look*, never *how much*) and is
//!   reported by `GET /api/v1/bank` so the app can show the
//!   founder his own reminder. The multisig migration itself is
//!   the founder's hands; the split's settlement table is computed
//!   and held for his manual execution from his own wallet.
//!   (Addendum B's latch is a single reading at the threshold;
//!   §12's seven-consecutive-daily-checks rule is the Treasury
//!   Charter's to adopt when the Charter is written — the latch
//!   here is the tripwire that starts that conversation, and the
//!   accrual ledger is the record it will be checked against.)
//!
//! Unconfigured is a first-class state, exactly like the website
//! room's unlit stone: no address in config means no polling, no
//! figures, no files — the watcher does not even spawn.

use crate::{
    config::CoreConfig,
    error::AppResult,
    paths::{secure_state_dir, state_dir},
    server::AppState,
    wake,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

pub const DEFAULT_PRIMARY_BASE: &str = "https://mempool.space";
pub const DEFAULT_FALLBACK_BASE: &str = "https://blockstream.info";
pub const DEFAULT_POLL_SECONDS: u64 = 60;

/// Sheet §7: the multisig trigger, USD leg.
pub const MULTISIG_USD: f64 = 10_000.0;
/// Sheet §7: the multisig trigger, BTC leg — 0.25 BTC in sats.
pub const MULTISIG_SATS: i64 = 25_000_000;
/// EXPANSION §12: the Split's threshold.
pub const SPLIT_TARGET_USD: f64 = 1_000_000.0;

/// Sheet §6: a reading older than this is shown as LAST SEEN.
const STALE_SECONDS: u64 = 5 * 60;
const CACHE_FILE: &str = "bank-cache.json";
const ACCRUAL_FILE: &str = "bank-accrual.json";
const LATCHES_FILE: &str = "bank-latches.json";
const SATS_PER_BTC: f64 = 100_000_000.0;

// ---------------------------------------------------------------------
// Config
// ---------------------------------------------------------------------

/// The Bank's slice of `CoreConfig`, resolved to concrete values:
/// the address as an `Option` (absence = unconfigured), the poll
/// interval, and the two explorer bases with the sheet's defaults.
#[derive(Clone, Debug, PartialEq)]
pub struct BankConfig {
    pub address: Option<String>,
    pub poll_seconds: u64,
    pub primary_base: String,
    pub fallback_base: String,
}

impl BankConfig {
    pub fn from_core(config: &CoreConfig) -> Self {
        let clean_base = |value: &Option<String>, default: &str| {
            value
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(|value| value.trim_end_matches('/').to_string())
                .unwrap_or_else(|| default.to_string())
        };
        Self {
            address: config
                .bank_address
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string),
            poll_seconds: if config.bank_poll_seconds == 0 {
                DEFAULT_POLL_SECONDS
            } else {
                config.bank_poll_seconds
            },
            primary_base: clean_base(&config.bank_primary_base, DEFAULT_PRIMARY_BASE),
            fallback_base: clean_base(&config.bank_fallback_base, DEFAULT_FALLBACK_BASE),
        }
    }

    pub fn configured(&self) -> bool {
        self.address.is_some()
    }
}

/// The founder-side shape check for the Bank's one address
/// value (Run #14: the same value the tip lines carry). Accepts
/// the standard shapes a wallet hands back: native SegWit
/// (`bc1q…`, 42 or 62 bech32 characters), Taproot (`bc1p…`, 62),
/// and legacy (`1…` / `3…`, 26-35 base58 characters). This
/// refuses typos and pasted seed-shaped things; it is not a
/// checksum proof (the founder's wallet app is the authority,
/// and a wrong-but-well-shaped address would simply watch an
/// empty pocket, loudly, at zero balance). The error words are
/// plain on purpose: they are shown to the founder as-is.
pub fn validate_bank_address(address: &str) -> AppResult<()> {
    const BECH32: &str = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
    const BASE58: &str = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
    let address = address.trim();
    let plain_refusal = || {
        "That does not look like a Bitcoin address. Copy the receive address from your wallet app and try again.".to_string()
    };
    if let Some(data) = address.strip_prefix("bc1") {
        let version_ok = data.starts_with('q') || data.starts_with('p');
        if version_ok
            && matches!(address.len(), 42 | 62)
            && data.chars().all(|c| BECH32.contains(c))
        {
            return Ok(());
        }
        return Err(plain_refusal());
    }
    if (address.starts_with('1') || address.starts_with('3'))
        && (26..=35).contains(&address.len())
        && address.chars().all(|c| BASE58.contains(c))
    {
        return Ok(());
    }
    Err(plain_refusal())
}

/// The `bitcoin:` URI for an address — the shape wallets and QR
/// codes speak. Built only from an address that passed
/// [`validate_bank_address`] on its way in.
pub fn bitcoin_uri(address: &str) -> String {
    format!("bitcoin:{address}")
}

/// The Bank info shape (Run #14): the one public receive
/// address and its URI, or two nulls while no address is set.
/// This is the contract the Bank page and the tip lines read.
pub fn bank_info_json(address: Option<&str>) -> serde_json::Value {
    match address {
        Some(address) => serde_json::json!({
            "address": address,
            "uri": bitcoin_uri(address),
        }),
        None => serde_json::json!({ "address": null, "uri": null }),
    }
}

/// The tip object the free-content modules carry (Run #14):
/// the same single address value as [`bank_info_json`], under
/// the tip lines' own key names. Nulls while no address is set —
/// no fake address anywhere, ever.
pub fn tip_json(address: Option<&str>) -> serde_json::Value {
    match address {
        Some(address) => serde_json::json!({
            "bitcoin_address": address,
            "bitcoin_uri": bitcoin_uri(address),
        }),
        None => serde_json::json!({ "bitcoin_address": null, "bitcoin_uri": null }),
    }
}

// ---------------------------------------------------------------------
// Readings — the sheet §4.2 formulas, shared with the website's eye
// ---------------------------------------------------------------------

/// The three figures the Bank reads off an Esplora address view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AddressFigures {
    pub balance_sats: i64,
    pub incoming_sats: i64,
    pub gifts: u64,
}

/// Esplora address JSON → the sheet §4.2 figures. Returns `None` on
/// any shape surprise: a malformed reading is a failed reading, and
/// a failed reading falls over or keeps the last good one — it
/// never becomes a number anywhere.
pub fn parse_address_view(view: &serde_json::Value) -> Option<AddressFigures> {
    let chain = view.get("chain_stats")?;
    let mempool = view.get("mempool_stats")?;
    let sum = |stats: &serde_json::Value, key: &str| -> Option<u64> {
        // Esplora sums are non-negative integers; anything else
        // (a float, a string, a negative) is a shape we cannot
        // swear by.
        stats.get(key)?.as_u64()
    };
    let chain_funded = sum(chain, "funded_txo_sum")?;
    let chain_spent = sum(chain, "spent_txo_sum")?;
    let mempool_funded = sum(mempool, "funded_txo_sum")?;
    let mempool_spent = sum(mempool, "spent_txo_sum")?;
    let tx_count = chain.get("tx_count")?.as_u64()?;
    Some(AddressFigures {
        balance_sats: chain_funded as i64 - chain_spent as i64,
        incoming_sats: (mempool_funded as i64 - mempool_spent as i64).max(0),
        // Gifts = deposit count. Exact while the Bank has never
        // spent (spent_txo_sum = 0). After any future spend,
        // switch to counting incoming transactions via
        // /api/address/{addr}/txs-chain — sheet §4.2. Until then
        // tx_count is the honest count.
        gifts: tx_count,
    })
}

/// The mempool.space prices view → the USD price, or `None` for
/// anything that is not a positive finite number.
pub fn parse_price(view: &serde_json::Value) -> Option<f64> {
    let usd = view.get("USD")?.as_f64()?;
    (usd.is_finite() && usd > 0.0).then_some(usd)
}

/// A balance's USD value at a price. The BTC figure is the fact;
/// this is always rendered as an approximation (sheet §4.3).
pub fn usd_value(balance_sats: i64, price: f64) -> f64 {
    balance_sats as f64 / SATS_PER_BTC * price
}

/// Sheet §7: either leg trips the multisig watch. The BTC leg
/// needs no price — a fortune in sats is a fortune even while the
/// price feed is down.
pub fn multisig_met(balance_sats: i64, value: Option<f64>) -> bool {
    balance_sats >= MULTISIG_SATS || value.is_some_and(|value| value >= MULTISIG_USD)
}

/// §12: the Split's tripwire. There is no BTC leg — the milestone
/// is stated in dollars, so without a price there is nothing
/// honest to evaluate.
pub fn split_met(value: Option<f64>) -> bool {
    value.is_some_and(|value| value >= SPLIT_TARGET_USD)
}

// ---------------------------------------------------------------------
// Dates — UTC days, the house's daily-ledger convention
// (member_backup keys its daily ledger on epoch days the same way;
// the civil conversion mirrors mail.rs's, after Hinnant).
// ---------------------------------------------------------------------

/// The `YYYY-MM-DD` (UTC) a unix second falls in — the accrual
/// ledger's row key.
pub fn date_string(unix_seconds: u64) -> String {
    let (year, month, day) = civil_from_days((unix_seconds / 86_400) as i64);
    format!("{year:04}-{month:02}-{day:02}")
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

// ---------------------------------------------------------------------
// Stored state — the cache, the ledger, the latches
// ---------------------------------------------------------------------

/// The display cache (sheet §5.4): the last good reading, whole.
/// Not a ledger — deleting `bank-cache.json` costs one poll.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct BankCache {
    pub balance_sats: i64,
    pub incoming_sats: i64,
    pub gifts: u64,
    /// The last good USD price, when one has ever landed.
    pub usd: Option<f64>,
    /// True when `usd` did not come from this cache's own poll.
    pub usd_stale: bool,
    pub fetched_at: u64,
    /// The explorer host that answered (e.g. `mempool.space`).
    pub source: String,
}

/// One closing row of the accrual ledger (Addendum B.4). The row
/// describes the pot on a day the eye saw; it does not judge.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AccrualRow {
    pub date: String,
    pub balance_sats: i64,
    pub usd_price: Option<f64>,
    pub usd_value: Option<f64>,
}

/// The fact of a latch: when it fired and what the chain said then.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LatchRecord {
    pub at: u64,
    pub balance_sats: i64,
    pub usd_price: Option<f64>,
    pub usd_value: Option<f64>,
}

/// One member's line of a settlement table (§12: pro-rata by
/// eligible score, computed in whole sats, floor per member — the
/// remainder is the recorded residual, never quietly kept).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SettlementShare {
    pub member: String,
    pub standing: u64,
    pub share_sats: i64,
}

/// The settlement table the split latch computes and holds for the
/// founder's manual execution (Addendum B.5). The module writes a
/// table a human acts on; it never acts on it itself.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SettlementTable {
    pub computed_at: u64,
    pub balance_sats: i64,
    pub usd_price: Option<f64>,
    pub usd_value: Option<f64>,
    pub accrual_days: usize,
    /// False while the Core holds no Standing ledger: the pot side
    /// of the table is complete and the shares side is honestly
    /// empty, with the reason in `note`.
    pub standing_available: bool,
    pub total_standing: u64,
    /// §12 deducts a small, pre-declared fee reserve first. The
    /// reserve is the Treasury Charter's figure to declare; until
    /// it does, this is 0 and `fee_reserve_declared` says so.
    pub fee_reserve_sats: i64,
    pub fee_reserve_declared: bool,
    pub shares: Vec<SettlementShare>,
    /// What the shares did not distribute (rounding dust, or the
    /// whole pot while no Standing exists) — recorded, with its
    /// reason in `note`, per §12's reconciliation rule.
    pub residual_sats: i64,
    pub note: String,
}

/// §12's split arithmetic, pure: the pot divided pro-rata by
/// eligible score. Shares accrue from the Standing ledger at
/// settlement time; this function takes the scores as given and
/// judges none of them.
pub fn compute_settlement(
    balance_sats: i64,
    usd_price: Option<f64>,
    accrual_days: usize,
    standing: &[(String, u64)],
    now: u64,
) -> SettlementTable {
    let total_standing: u64 = standing.iter().map(|(_, score)| *score).sum();
    let mut shares = Vec::new();
    let mut distributed: i128 = 0;
    if total_standing > 0 {
        for (member, score) in standing {
            let share = (balance_sats as i128 * *score as i128 / total_standing as i128) as i64;
            distributed += share as i128;
            shares.push(SettlementShare {
                member: member.clone(),
                standing: *score,
                share_sats: share,
            });
        }
    }
    let note = if standing.is_empty() {
        "No Standing ledger exists in the Core yet, so no shares are computed: \
         the pot side of this table is the chain's fact, and the shares wait for \
         the Standing ledger (§12 — score must exist before it can be divided). \
         The whole balance stands as the residual until then."
            .to_string()
    } else {
        "The residual is rounding dust from whole-sat shares; its fate \
         (next pot or a declared Benevolence allocation) is the Treasury \
         Charter's to declare in advance (§12), not this module's to improvise."
            .to_string()
    };
    SettlementTable {
        computed_at: now,
        balance_sats,
        usd_price,
        usd_value: usd_price.map(|price| usd_value(balance_sats, price)),
        accrual_days,
        standing_available: !standing.is_empty(),
        total_standing,
        fee_reserve_sats: 0,
        fee_reserve_declared: false,
        shares,
        residual_sats: balance_sats - distributed as i64,
        note,
    }
}

/// The latches, persisted in `bank-latches.json`: latched once,
/// never auto-cleared. A latch is a fact about the past (the pot
/// *did* cross the line), so not even a later dip un-latches it —
/// and a corrupt latches file is quarantined, never silently
/// dropped (see `load_bank_store`).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct BankLatches {
    pub multisig_due: Option<LatchRecord>,
    pub split_due: Option<LatchRecord>,
    /// The settlement table computed at the split latch, held for
    /// the founder's hands.
    pub settlement: Option<SettlementTable>,
}

// ---------------------------------------------------------------------
// The store + watcher
// ---------------------------------------------------------------------

/// What one poll did — the watcher reports it so the spawn loop
/// can knock on the latches that are new.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PollOutcome {
    /// No address in config: nothing was fetched, ever.
    Unconfigured,
    /// No reading has ever landed: the view is unreadable.
    Unreadable,
    /// The fetch failed whole: the last good reading stands.
    Kept,
    /// A fresh reading landed in the cache.
    Updated,
}

/// A trigger that latched on this poll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BankKnock {
    Multisig,
    Split,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PollReport {
    pub outcome: PollOutcome,
    pub newly_latched: Vec<BankKnock>,
}

struct BankData {
    cache: Option<BankCache>,
    /// The last good price, remembered across polls even when a
    /// cycle's address read fails (the website's eye keeps the
    /// same memory). Seeded from the cache at load; memory only.
    last_price: Option<f64>,
    accrual: Vec<AccrualRow>,
    latches: BankLatches,
}

/// The Bank's state: config + the three files in the state dir.
/// Every mutation saves before it is reported, so a crash leaves
/// the files telling the truth.
pub struct BankStore {
    dir: PathBuf,
    config: BankConfig,
    /// The standing address, live (Run #14): seeded from the
    /// config at load, replaced in place by
    /// [`BankStore::set_address_live`] when the node owner sets
    /// or clears the address through the road, so the Bank info
    /// read and every tip line light up (or go dark) at once
    /// without a restart. The config file is rewritten in the
    /// same act, so a restart lands on the same value.
    live_address: Mutex<Option<String>>,
    data: Mutex<BankData>,
}

/// Loads the Bank's store from the state dir. Missing files are
/// the unconfigured world's normal state. A cache that will not
/// parse is disposable by doctrine (log + forget it; the next
/// poll rebuilds it). The ledger and the latches are facts: a
/// file that will not parse is moved aside to
/// `<name>.corrupt-<unix>` and the loss is logged loudly — never
/// silently zeroed, never a startup failure (Addendum B.1: the
/// watcher is an eye, not a load-bearing wall).
pub fn load_bank_store(base_dir: Option<&Path>, config: &CoreConfig) -> AppResult<BankStore> {
    let dir = state_dir(base_dir)?;
    let bank_config = BankConfig::from_core(config);

    let cache = match crate::state_seal::read_to_string(dir.join(CACHE_FILE)) {
        Ok(text) => match serde_json::from_str::<BankCache>(&text) {
            Ok(cache) => Some(cache),
            Err(error) => {
                eprintln!(
                    "bank: {CACHE_FILE} would not parse ({error}); the cache is a cache — forgetting it, the next poll rebuilds it from the chain"
                );
                None
            }
        },
        Err(_) => None,
    };
    let accrual = load_ledger_file::<Vec<AccrualRow>>(&dir, ACCRUAL_FILE).unwrap_or_default();
    let latches = load_ledger_file::<BankLatches>(&dir, LATCHES_FILE).unwrap_or_default();
    let last_price = cache.as_ref().and_then(|cache| cache.usd);

    let live_address = bank_config.address.clone();
    Ok(BankStore {
        dir,
        config: bank_config,
        live_address: Mutex::new(live_address),
        data: Mutex::new(BankData {
            cache,
            last_price,
            accrual,
            latches,
        }),
    })
}

/// Reads a ledger-shaped file, quarantining an unparseable one.
/// `None` covers both "not there" and "moved aside".
fn load_ledger_file<T: serde::de::DeserializeOwned>(dir: &Path, name: &str) -> Option<T> {
    let path = dir.join(name);
    let text = crate::state_seal::read_to_string(&path).ok()?;
    match serde_json::from_str::<T>(&text) {
        Ok(value) => Some(value),
        Err(error) => {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let aside = dir.join(format!("{name}.corrupt-{stamp}"));
            match fs::rename(&path, &aside) {
                Ok(()) => eprintln!(
                    "bank: {name} would not parse ({error}); moved aside to {} — the ledger is never silently dropped",
                    aside.display()
                ),
                Err(rename_error) => eprintln!(
                    "bank: {name} would not parse ({error}) and could not be moved aside ({rename_error}); starting its record empty"
                ),
            }
            None
        }
    }
}

impl BankStore {
    pub fn configured(&self) -> bool {
        self.live_address.lock().expect("bank store lock").is_some()
    }

    pub fn poll_seconds(&self) -> u64 {
        self.config.poll_seconds
    }

    pub fn address(&self) -> Option<String> {
        self.live_address.lock().expect("bank store lock").clone()
    }

    /// Set (or, with `None`, clear) the Bank's one address value
    /// from the owner road (Run #14): validate the shape, flip
    /// the `bank_address` field in `core.json` through the JSON
    /// document itself (the founder CLI's idiom, so the two can
    /// never disagree about where the value lives), then swap
    /// the live value the reads and tip lines serve.
    pub fn set_address_live(&self, address: Option<&str>) -> AppResult<()> {
        let cleaned = match address {
            Some(address) => {
                validate_bank_address(address)?;
                Some(address.trim().to_string())
            }
            None => None,
        };
        let config_path = self.dir.join("core.json");
        let mut config: serde_json::Value = if config_path.exists() {
            let text = crate::state_seal::read_to_string(&config_path)
                .map_err(|error| format!("Could not read core.json: {error}"))?;
            serde_json::from_str(&text).map_err(|error| format!("Invalid core.json: {error}"))?
        } else {
            serde_json::json!({})
        };
        match &cleaned {
            Some(address) => {
                config["bank_address"] = serde_json::Value::String(address.clone());
            }
            None => {
                if let Some(object) = config.as_object_mut() {
                    object.remove("bank_address");
                }
            }
        }
        let text = serde_json::to_string_pretty(&config)
            .map_err(|error| format!("Could not serialize core.json: {error}"))?;
        crate::paths::write_private_file(&config_path, format!("{text}\n"))?;
        *self.live_address.lock().expect("bank store lock") = cleaned;
        Ok(())
    }

    /// One poll of the chain, at the caller's clock. The whole of
    /// Addendum B.3/B.4/B.5 lives here, in order: failover read,
    /// price read, the accrual close of the standing cache's day,
    /// the new cache, the trigger latches. Network failures are
    /// outcomes, not errors — this function only errs on nothing,
    /// because an eye that can fail its caller is a wall.
    pub async fn poll_once(&self, http: &reqwest::Client, now: u64) -> PollReport {
        let Some(address) = self.address() else {
            return PollReport {
                outcome: PollOutcome::Unconfigured,
                newly_latched: Vec::new(),
            };
        };

        // The address read: primary, then the fallback — identical
        // Esplora JSON, so the road is the only difference. A
        // malformed reading is a failed reading and falls over too.
        let mut figures: Option<AddressFigures> = None;
        let mut source = String::new();
        for base in [&self.config.primary_base, &self.config.fallback_base] {
            let url = format!("{base}/api/address/{address}");
            if let Ok(view) = get_json(http, &url).await
                && let Some(parsed) = parse_address_view(&view)
            {
                figures = Some(parsed);
                source = host_label(base);
                break;
            }
        }

        // The price has no fallback (blockstream.info publishes
        // none — sheet §4.3): it is read from the primary even on a
        // cycle the fallback answered, and a failure keeps the last
        // good price, marked stale when it lands in a cache.
        let price_now = get_json(http, &format!("{}/api/v1/prices", self.config.primary_base))
            .await
            .ok()
            .and_then(|view| parse_price(&view));

        let mut data = self.data.lock().expect("bank store lock");
        if let Some(price) = price_now {
            data.last_price = Some(price);
        }

        let Some(figures) = figures else {
            return PollReport {
                outcome: if data.cache.is_some() {
                    PollOutcome::Kept
                } else {
                    PollOutcome::Unreadable
                },
                newly_latched: Vec::new(),
            };
        };

        // B.4: close the standing cache's day before the new
        // reading replaces it. The row is that day's closing
        // reading — the freshest cache of that day, which is the
        // one standing here. Idempotent by date: a same-date
        // append attempt is a no-op, across restarts too, because
        // the rows are read back from the ledger file.
        if let Some(standing) = data.cache.clone() {
            let closed_date = date_string(standing.fetched_at);
            if closed_date < date_string(now)
                && !data.accrual.iter().any(|row| row.date == closed_date)
            {
                data.accrual.push(AccrualRow {
                    date: closed_date,
                    balance_sats: standing.balance_sats,
                    usd_price: standing.usd,
                    usd_value: standing
                        .usd
                        .map(|price| usd_value(standing.balance_sats, price)),
                });
                if let Err(error) = self.save_accrual(&data) {
                    eprintln!("bank: the accrual row went unwritten: {error}");
                }
            }
        }

        let cache = BankCache {
            balance_sats: figures.balance_sats,
            incoming_sats: figures.incoming_sats,
            gifts: figures.gifts,
            usd: data.last_price,
            usd_stale: price_now.is_none(),
            fetched_at: now,
            source,
        };
        let value = cache.usd.map(|price| usd_value(cache.balance_sats, price));
        data.cache = Some(cache.clone());
        if let Err(error) = self.save_cache(&cache) {
            eprintln!("bank: the reading went uncached: {error}");
        }

        // B.5: the trigger watches, on every successful poll,
        // latched once and never auto-cleared.
        let mut newly_latched = Vec::new();
        let mut latches_changed = false;
        if data.latches.multisig_due.is_none() && multisig_met(cache.balance_sats, value) {
            data.latches.multisig_due = Some(LatchRecord {
                at: now,
                balance_sats: cache.balance_sats,
                usd_price: cache.usd,
                usd_value: value,
            });
            latches_changed = true;
            newly_latched.push(BankKnock::Multisig);
        }
        if data.latches.split_due.is_none() && split_met(value) {
            // The Standing ledger does not exist in the Core yet,
            // so the table is computed from an empty score set and
            // says so on its face (compute_settlement's note) —
            // the pot side is the chain's fact, held for the
            // founder's manual execution either way.
            data.latches.settlement = Some(compute_settlement(
                cache.balance_sats,
                cache.usd,
                data.accrual.len(),
                &[],
                now,
            ));
            data.latches.split_due = Some(LatchRecord {
                at: now,
                balance_sats: cache.balance_sats,
                usd_price: cache.usd,
                usd_value: value,
            });
            latches_changed = true;
            newly_latched.push(BankKnock::Split);
        }
        if latches_changed && let Err(error) = self.save_latches(&data) {
            eprintln!("bank: a latch went unwritten: {error}");
        }

        PollReport {
            outcome: PollOutcome::Updated,
            newly_latched,
        }
    }

    /// The `/api/v1/bank` view (Addendum B.6): the website
    /// endpoint's field names, plus `accrual_days` and the two
    /// latches. Timestamps are unix seconds, the Core's house
    /// convention. An unconfigured Bank answers exactly like the
    /// website's unlit stone; a configured-but-never-read one
    /// carries no figure fields at all — no zero, no estimate.
    pub fn view(&self, now: u64) -> serde_json::Value {
        let Some(address) = &self.address() else {
            return serde_json::json!({ "ok": true, "configured": false });
        };
        let data = self.data.lock().expect("bank store lock");
        let latches = serde_json::json!({
            "accrual_days": data.accrual.len(),
            "multisig_due": data.latches.multisig_due.is_some(),
            "split_due": data.latches.split_due.is_some(),
        });
        let Some(cache) = &data.cache else {
            let mut view = serde_json::json!({
                "ok": true,
                "configured": true,
                "readable": false,
                "address": address,
            });
            merge_json(&mut view, latches);
            return view;
        };
        let value = cache.usd.map(|price| usd_value(cache.balance_sats, price));
        let mut view = serde_json::json!({
            "ok": true,
            "configured": true,
            "readable": true,
            "address": address,
            "balance_sats": cache.balance_sats,
            "btc": cache.balance_sats as f64 / SATS_PER_BTC,
            "incoming_sats": cache.incoming_sats,
            "gifts": cache.gifts,
            "usd_price": cache.usd,
            "usd_stale": cache.usd_stale,
            "usd_value": value,
            "split_target_usd": SPLIT_TARGET_USD,
            "split_fraction": value.map(|value| (value / SPLIT_TARGET_USD).min(1.0)),
            "multisig_trigger": multisig_met(cache.balance_sats, value),
            "fetched_at": cache.fetched_at,
            "source": cache.source,
            "stale": now.saturating_sub(cache.fetched_at) > STALE_SECONDS,
        });
        merge_json(&mut view, latches);
        view
    }

    /// The accrual ledger's rows, in the order they closed.
    pub fn accrual_rows(&self) -> Vec<AccrualRow> {
        self.data.lock().expect("bank store lock").accrual.clone()
    }

    /// The latches as they stand (the CLI's `bank status` reads
    /// this; the settlement table rides along when it exists).
    pub fn latches(&self) -> BankLatches {
        self.data.lock().expect("bank store lock").latches.clone()
    }

    /// The standing cache, for the CLI's status print.
    pub fn cache(&self) -> Option<BankCache> {
        self.data.lock().expect("bank store lock").cache.clone()
    }

    fn save_cache(&self, cache: &BankCache) -> AppResult<()> {
        save_json(&self.dir.join(CACHE_FILE), cache)
    }

    fn save_accrual(&self, data: &BankData) -> AppResult<()> {
        save_json(&self.dir.join(ACCRUAL_FILE), &data.accrual)
    }

    fn save_latches(&self, data: &BankData) -> AppResult<()> {
        save_json(&self.dir.join(LATCHES_FILE), &data.latches)
    }
}

fn save_json<T: Serialize>(path: &Path, value: &T) -> AppResult<()> {
    // Sealed at rest when this Core's device key is open (state_seal).
    let bytes = serde_json::to_vec_pretty(value)
        .map_err(|error| format!("Could not serialize {}: {error}", path.display()))?;
    crate::paths::write_private_file_atomic(path, bytes)
}

fn merge_json(into: &mut serde_json::Value, extra: serde_json::Value) {
    if let (Some(base), Some(extra)) = (into.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            base.insert(key.clone(), value.clone());
        }
    }
}

/// The explorer host a base URL names — the reading's `source`.
/// For the sheet's defaults this is exactly `mempool.space` /
/// `blockstream.info`, the names the website's eye reports.
fn host_label(base: &str) -> String {
    reqwest::Url::parse(base)
        .ok()
        .and_then(|url| url.host_str().map(str::to_string))
        .unwrap_or_else(|| base.to_string())
}

async fn get_json(http: &reqwest::Client, url: &str) -> Result<serde_json::Value, String> {
    let response = http
        .get(url)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|error| format!("{url}: {error}"))?;
    if !response.status().is_success() {
        return Err(format!("{url}: explorer answered {}", response.status()));
    }
    response
        .json()
        .await
        .map_err(|error| format!("{url}: {error}"))
}

// ---------------------------------------------------------------------
// The watcher task + the founders' knock
// ---------------------------------------------------------------------

/// Spawns the Bank's watcher on the running Core (called from
/// `lib.rs` after bind, beside the other background tasks). An
/// unconfigured Bank spawns nothing and says so once — the stone
/// is unlit and the eye is shut. The task never panics the Core:
/// a poll is an outcome, not a result.
pub(crate) fn spawn_bank_watcher(state: Arc<AppState>) {
    if !state.bank.configured() {
        println!("bank: no address in config — the watcher sleeps, the stone unlit");
        return;
    }
    let seconds = state.bank.poll_seconds();
    println!(
        "bank: watching {} every {seconds}s",
        state.bank.address().unwrap_or_default()
    );
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(seconds));
        loop {
            ticker.tick().await;
            let now = crate::accounts::now_seconds();
            let report = state.bank.poll_once(&state.http, now).await;
            for knock in report.newly_latched {
                knock_founders(&state, knock);
            }
        }
    });
}

/// A latch's knock: a content-free wake to each founder's topic
/// (the wake.rs pattern the Hunt rides) — `bank:multisig` or
/// `bank:split`, saying *look* and never *how much*. A founder
/// with no wake secret yet simply has no topic to knock on; the
/// latch itself waits in the store and on `/api/v1/bank`.
fn knock_founders(state: &AppState, knock: BankKnock) {
    if !state.wake.enabled() {
        return;
    }
    let payload = match knock {
        BankKnock::Multisig => wake::bank_multisig_payload(),
        BankKnock::Split => wake::bank_split_payload(),
    };
    for founder in state.accounts.founding_members() {
        if let Some(secret) = state.accounts.wake_secret(&founder) {
            let wake = state.wake.clone();
            let http = state.http.clone();
            let topic = wake::topic_for_secret(&secret);
            let payload = payload.to_string();
            tokio::spawn(async move {
                wake.publish_payload(&http, &topic, &payload).await;
            });
        }
    }
}

// ---------------------------------------------------------------------
// The founder CLI (main.rs's `bank` verb)
// ---------------------------------------------------------------------

/// `bank set-address`: validates the shape, then flips the one
/// config field through the JSON document itself (the
/// member-backup CLI's idiom, so the typed loader and this verb
/// can never disagree about where the value lives). The address
/// is public information — it is printed on the Bank's page for
/// the whole world — so it rides argv like any public string.
pub fn set_address(base_dir: Option<&Path>, address: &str) -> AppResult<()> {
    validate_bank_address(address)?;
    let address = address.trim();
    let state = secure_state_dir(base_dir)?;
    let config_path = state.join("core.json");
    let mut config: serde_json::Value = if config_path.exists() {
        let text = crate::state_seal::read_to_string(&config_path)
            .map_err(|error| format!("Could not read core.json: {error}"))?;
        serde_json::from_str(&text).map_err(|error| format!("Invalid core.json: {error}"))?
    } else {
        serde_json::json!({})
    };
    config["bank_address"] = serde_json::Value::String(address.to_string());
    let text = serde_json::to_string_pretty(&config)
        .map_err(|error| format!("Could not serialize core.json: {error}"))?;
    crate::paths::write_private_file(&config_path, format!("{text}\n"))
}

/// A snapshot for `bank status`: config, the standing reading,
/// the ledger's size and tail, the latches.
pub struct BankStatus {
    pub configured: bool,
    pub address: Option<String>,
    pub cache: Option<BankCache>,
    pub accrual_rows: usize,
    pub accrual_tail: Vec<AccrualRow>,
    pub latches: BankLatches,
}

pub fn bank_status(base_dir: Option<&Path>) -> AppResult<BankStatus> {
    let config = crate::config::load_core_config(base_dir)?;
    let store = load_bank_store(base_dir, &config)?;
    let rows = store.accrual_rows();
    Ok(BankStatus {
        configured: store.configured(),
        address: store.address(),
        cache: store.cache(),
        accrual_rows: rows.len(),
        accrual_tail: rows.into_iter().rev().take(7).collect(),
        latches: store.latches(),
    })
}

// ---------------------------------------------------------------------
// Tests (Addendum B.7). The fixture numbers mirror the website
// module's fixture suite exactly — same Esplora JSON in, same
// figures out — so the two eyes can be cross-checked. No test
// touches a live explorer: the chain is not a test dependency.
// ---------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, extract::State as AxumState, http::StatusCode, routing::get};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tempfile::tempdir;

    /// The BIP-docs example address — a known public fixture,
    /// never the founder's (his does not exist yet, and when it
    /// does it will arrive by config, not by test).
    const ADDR: &str = "bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh";
    /// 2026-11-28 03:15:02 UTC — the sheet's own price-snapshot
    /// moment.
    const T_NOV28: u64 = 1_795_835_702;
    const T_NOV29: u64 = T_NOV28 + 86_400;
    const T_NOV30: u64 = T_NOV28 + 2 * 86_400;

    /// The website suite's fixture, verbatim in shape: funded
    /// 6000, spent 1000, 2500 arriving → 5000 / 2500 / 3 gifts.
    fn esplora(funded: u64, spent: u64, mempool_funded: u64) -> serde_json::Value {
        serde_json::json!({
            "address": ADDR,
            "chain_stats": {
                "funded_txo_count": 3, "funded_txo_sum": funded,
                "spent_txo_count": 1, "spent_txo_sum": spent, "tx_count": 3
            },
            "mempool_stats": {
                "funded_txo_count": 1, "funded_txo_sum": mempool_funded,
                "spent_txo_count": 0, "spent_txo_sum": 0, "tx_count": 1
            }
        })
    }

    fn price(usd: f64) -> serde_json::Value {
        serde_json::json!({ "time": 1_795_835_702u64, "USD": usd, "EUR": 54_835 })
    }

    // ----- a scripted explorer on loopback -----

    #[derive(Clone)]
    enum Reply {
        Json(serde_json::Value),
        Status(u16),
    }

    impl Default for Reply {
        fn default() -> Self {
            Reply::Json(serde_json::Value::Null)
        }
    }

    #[derive(Clone, Default)]
    struct Script {
        address: Arc<Mutex<Reply>>,
        price: Arc<Mutex<Reply>>,
        hits: Arc<AtomicUsize>,
    }

    fn scripted(
        script: &Script,
        reply: &Arc<Mutex<Reply>>,
    ) -> (StatusCode, Json<serde_json::Value>) {
        script.hits.fetch_add(1, Ordering::SeqCst);
        match &*reply.lock().unwrap() {
            Reply::Json(value) => (StatusCode::OK, Json(value.clone())),
            Reply::Status(code) => (
                StatusCode::from_u16(*code).expect("status"),
                Json(serde_json::Value::Null),
            ),
        }
    }

    async fn stub_address(
        AxumState(script): AxumState<Script>,
    ) -> (StatusCode, Json<serde_json::Value>) {
        let reply = script.address.clone();
        scripted(&script, &reply)
    }

    async fn stub_price(
        AxumState(script): AxumState<Script>,
    ) -> (StatusCode, Json<serde_json::Value>) {
        let reply = script.price.clone();
        scripted(&script, &reply)
    }

    async fn start_stub(script: Script) -> String {
        let app = Router::new()
            .route("/api/address/{addr}", get(stub_address))
            .route("/api/v1/prices", get(stub_price))
            .with_state(script);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind stub");
        let port = listener.local_addr().expect("stub address").port();
        tokio::spawn(async move {
            axum::serve(listener, app).await.expect("serve stub");
        });
        format!("http://127.0.0.1:{port}")
    }

    /// A base URL where nothing listens — the honest shape of an
    /// explorer that is down.
    async fn dead_base() -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind for a dead port");
        let port = listener.local_addr().expect("address").port();
        drop(listener);
        format!("http://127.0.0.1:{port}")
    }

    fn store_in(dir: &Path, primary: &str, fallback: &str) -> BankStore {
        let config = CoreConfig {
            bank_address: Some(ADDR.to_string()),
            bank_primary_base: Some(primary.to_string()),
            bank_fallback_base: Some(fallback.to_string()),
            ..Default::default()
        };
        load_bank_store(Some(dir), &config).expect("load bank store")
    }

    fn good_script() -> Script {
        let script = Script::default();
        *script.address.lock().unwrap() = Reply::Json(esplora(6000, 1000, 2500));
        *script.price.lock().unwrap() = Reply::Json(price(60_000.0));
        script
    }

    // ----- the parse rules (sheet §4.2, mirrored) -----

    #[test]
    fn fixture_figures_match_the_website_eye() {
        let figures = parse_address_view(&esplora(6000, 1000, 2500)).expect("figures");
        assert_eq!(figures.balance_sats, 5000, "funded − spent, confirmed");
        assert_eq!(figures.incoming_sats, 2500, "mempool funded − spent");
        assert_eq!(figures.gifts, 3, "tx_count while the Bank has never spent");
        assert!((usd_value(5000, 60_000.0) - 3.0).abs() < 1e-9);
    }

    #[test]
    fn parse_refuses_shapes_it_cannot_swear_by() {
        assert_eq!(parse_address_view(&serde_json::Value::Null), None);
        assert_eq!(parse_address_view(&serde_json::json!({})), None);
        let string_sum = serde_json::json!({
            "chain_stats": { "funded_txo_sum": "6000" }, "mempool_stats": {}
        });
        assert_eq!(parse_address_view(&string_sum), None);
        let negative = esplora(6000, 1000, 2500);
        let mut negative = negative;
        negative["chain_stats"]["funded_txo_sum"] = serde_json::json!(-5);
        assert_eq!(parse_address_view(&negative), None);
        let mut float_sum = esplora(6000, 1000, 2500);
        float_sum["chain_stats"]["funded_txo_sum"] = serde_json::json!(6000.5);
        assert_eq!(parse_address_view(&float_sum), None);
        assert_eq!(
            parse_price(&serde_json::json!({ "USD": 60_000 })),
            Some(60_000.0)
        );
        assert_eq!(parse_price(&serde_json::json!({ "USD": "60000" })), None);
        assert_eq!(parse_price(&serde_json::json!({ "USD": 0 })), None);
        assert_eq!(parse_price(&serde_json::json!({})), None);
    }

    #[test]
    fn dates_roll_at_utc_midnight() {
        assert_eq!(date_string(0), "1970-01-01");
        assert_eq!(date_string(T_NOV28), "2026-11-28");
        assert_eq!(date_string(T_NOV28 - 40_503), "2026-11-27");
        assert_eq!(date_string(T_NOV29), "2026-11-29");
    }

    // ----- the unlit stone -----

    #[tokio::test]
    async fn unconfigured_bank_never_polls() {
        let dir = tempdir().expect("tempdir");
        let script = good_script();
        let base = start_stub(script.clone()).await;
        let config = CoreConfig {
            bank_primary_base: Some(base.clone()),
            bank_fallback_base: Some(base),
            ..Default::default()
        };
        let store = load_bank_store(Some(dir.path()), &config).expect("load");

        let report = store.poll_once(&reqwest::Client::new(), T_NOV28).await;
        assert_eq!(report.outcome, PollOutcome::Unconfigured);
        assert_eq!(
            script.hits.load(Ordering::SeqCst),
            0,
            "no address, no fetch"
        );
        assert_eq!(
            store.view(T_NOV28),
            serde_json::json!({ "ok": true, "configured": false })
        );
        assert!(!dir.path().join(CACHE_FILE).exists());
        assert!(!dir.path().join(ACCRUAL_FILE).exists());
    }

    // ----- the watcher -----

    #[tokio::test]
    async fn a_fixture_reading_becomes_the_view() {
        let dir = tempdir().expect("tempdir");
        let base = start_stub(good_script()).await;
        let store = store_in(dir.path(), &base, &base);

        let report = store.poll_once(&reqwest::Client::new(), T_NOV28).await;
        assert_eq!(report.outcome, PollOutcome::Updated);
        assert!(report.newly_latched.is_empty());

        let view = store.view(T_NOV28);
        assert_eq!(view["configured"], true);
        assert_eq!(view["readable"], true);
        assert_eq!(view["address"], ADDR);
        assert_eq!(view["balance_sats"], 5000);
        assert_eq!(view["incoming_sats"], 2500);
        assert_eq!(view["gifts"], 3);
        assert_eq!(view["usd_price"], 60_000.0);
        assert_eq!(view["usd_stale"], false);
        assert!((view["usd_value"].as_f64().expect("value") - 3.0).abs() < 1e-9);
        assert_eq!(view["source"], "127.0.0.1");
        assert_eq!(view["fetched_at"], T_NOV28);
        assert_eq!(view["stale"], false);
        assert_eq!(view["accrual_days"], 0);
        assert_eq!(view["multisig_due"], false);
        assert_eq!(view["split_due"], false);
        assert!(
            dir.path().join(CACHE_FILE).exists(),
            "the reading is cached"
        );
    }

    #[tokio::test]
    async fn failover_is_a_base_url_change() {
        let dir = tempdir().expect("tempdir");
        let http = reqwest::Client::new();

        // Primary down (nothing listens): the fallback answers.
        let fallback = start_stub(good_script()).await;
        let store = store_in(dir.path(), &dead_base().await, &fallback);
        let report = store.poll_once(&http, T_NOV28).await;
        assert_eq!(report.outcome, PollOutcome::Updated);
        assert_eq!(store.view(T_NOV28)["balance_sats"], 5000);

        // Primary malformed (a 200 with the wrong shape): falls over too.
        let bad = Script::default();
        *bad.address.lock().unwrap() = Reply::Json(serde_json::json!({ "nope": true }));
        *bad.price.lock().unwrap() = Reply::Json(price(60_000.0));
        let bad_base = start_stub(bad).await;
        let store = store_in(dir.path(), &bad_base, &fallback);
        let report = store.poll_once(&http, T_NOV28).await;
        assert_eq!(report.outcome, PollOutcome::Updated);
        assert_eq!(store.view(T_NOV28)["balance_sats"], 5000);

        // Primary answering 500: same road.
        let sick = Script::default();
        *sick.address.lock().unwrap() = Reply::Status(500);
        *sick.price.lock().unwrap() = Reply::Status(500);
        let sick_base = start_stub(sick).await;
        let store = store_in(dir.path(), &sick_base, &fallback);
        let report = store.poll_once(&http, T_NOV28).await;
        assert_eq!(report.outcome, PollOutcome::Updated);
    }

    #[tokio::test]
    async fn total_failure_keeps_the_last_good_reading() {
        let dir = tempdir().expect("tempdir");
        let script = good_script();
        let base = start_stub(script.clone()).await;
        let store = store_in(dir.path(), &base, &base);
        let http = reqwest::Client::new();
        store.poll_once(&http, T_NOV28).await;

        *script.address.lock().unwrap() = Reply::Status(500);
        *script.price.lock().unwrap() = Reply::Status(500);
        let report = store.poll_once(&http, T_NOV28 + 600).await;
        assert_eq!(report.outcome, PollOutcome::Kept);
        let view = store.view(T_NOV28 + 600);
        assert_eq!(view["balance_sats"], 5000, "the last true figure stands");
        assert_eq!(view["fetched_at"], T_NOV28, "with its true timestamp");
        assert_eq!(view["stale"], true, "staleness is the clock confessing");
    }

    #[tokio::test]
    async fn total_failure_before_any_reading_is_unreadable() {
        let dir = tempdir().expect("tempdir");
        let dead = dead_base().await;
        let store = store_in(dir.path(), &dead, &dead);
        let report = store.poll_once(&reqwest::Client::new(), T_NOV28).await;
        assert_eq!(report.outcome, PollOutcome::Unreadable);
        let view = store.view(T_NOV28);
        assert_eq!(view["configured"], true);
        assert_eq!(view["readable"], false);
        assert!(
            view.get("balance_sats").is_none(),
            "no zero, no estimate — the field itself is absent"
        );
    }

    #[tokio::test]
    async fn a_failed_price_read_keeps_the_last_price_marked_stale() {
        let dir = tempdir().expect("tempdir");
        let script = good_script();
        let base = start_stub(script.clone()).await;
        let store = store_in(dir.path(), &base, &base);
        let http = reqwest::Client::new();
        store.poll_once(&http, T_NOV28).await;

        *script.price.lock().unwrap() = Reply::Status(500);
        *script.address.lock().unwrap() = Reply::Json(esplora(7000, 1000, 2500));
        let report = store.poll_once(&http, T_NOV28 + 60).await;
        assert_eq!(report.outcome, PollOutcome::Updated);
        let view = store.view(T_NOV28 + 60);
        assert_eq!(view["balance_sats"], 6000, "the new reading landed");
        assert_eq!(view["usd_price"], 60_000.0, "the last good price stands");
        assert_eq!(view["usd_stale"], true, "and says so");
    }

    // ----- the accrual ledger -----

    #[tokio::test]
    async fn accrual_closes_each_day_once_across_restarts() {
        let dir = tempdir().expect("tempdir");
        let script = good_script();
        let base = start_stub(script.clone()).await;
        let http = reqwest::Client::new();

        let store = store_in(dir.path(), &base, &base);
        store.poll_once(&http, T_NOV28).await;
        store.poll_once(&http, T_NOV28 + 600).await;
        assert!(
            store.accrual_rows().is_empty(),
            "a day closes tomorrow, not today"
        );

        // The pot grows on the 29th; the first poll of the 29th
        // closes the 28th at its last standing reading (5000).
        *script.address.lock().unwrap() = Reply::Json(esplora(8000, 1000, 0));
        store.poll_once(&http, T_NOV29).await;
        let rows = store.accrual_rows();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].date, "2026-11-28");
        assert_eq!(rows[0].balance_sats, 5000);
        assert_eq!(rows[0].usd_price, Some(60_000.0));
        assert!((rows[0].usd_value.expect("value") - 3.0).abs() < 1e-9);

        // Same-day re-polls and a restart change nothing.
        store.poll_once(&http, T_NOV29 + 600).await;
        let store = store_in(dir.path(), &base, &base);
        store.poll_once(&http, T_NOV29 + 900).await;
        assert_eq!(store.accrual_rows().len(), 1, "idempotent by date");

        // The 30th closes the 29th at 7000.
        store.poll_once(&http, T_NOV30).await;
        let rows = store.accrual_rows();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].date, "2026-11-29");
        assert_eq!(rows[1].balance_sats, 7000);

        // And the ledger on disk tells the same story.
        let text =
            crate::state_seal::read_to_string(dir.path().join(ACCRUAL_FILE)).expect("ledger file");
        let on_disk: Vec<AccrualRow> = serde_json::from_str(&text).expect("ledger parses");
        assert_eq!(on_disk, rows);
    }

    // ----- the trigger watches -----

    #[tokio::test]
    async fn multisig_latches_on_the_btc_leg_without_a_price() {
        let dir = tempdir().expect("tempdir");
        let script = Script::default();
        *script.address.lock().unwrap() = Reply::Json(esplora(25_001_000, 1000, 0));
        *script.price.lock().unwrap() = Reply::Status(500);
        let base = start_stub(script).await;
        let http = reqwest::Client::new();
        let store = store_in(dir.path(), &base, &base);

        let report = store.poll_once(&http, T_NOV28).await;
        assert_eq!(report.newly_latched, vec![BankKnock::Multisig]);
        assert_eq!(store.view(T_NOV28)["multisig_due"], true);
        assert_eq!(store.view(T_NOV28)["usd_price"], serde_json::Value::Null);

        // Latched is latched: across a restart and further polls,
        // it neither clears nor knocks twice.
        let store = store_in(dir.path(), &base, &base);
        assert!(store.latches().multisig_due.is_some());
        let report = store.poll_once(&http, T_NOV28 + 60).await;
        assert!(report.newly_latched.is_empty());
    }

    #[tokio::test]
    async fn multisig_usd_leg_and_the_line_below_it() {
        let http = reqwest::Client::new();

        // 0.2 BTC at $50,000 is exactly $10,000.00 — the USD leg.
        let dir = tempdir().expect("tempdir");
        let script = Script::default();
        *script.address.lock().unwrap() = Reply::Json(esplora(20_001_000, 1000, 0));
        *script.price.lock().unwrap() = Reply::Json(price(50_000.0));
        let base = start_stub(script).await;
        let store = store_in(dir.path(), &base, &base);
        let report = store.poll_once(&http, T_NOV28).await;
        assert_eq!(report.newly_latched, vec![BankKnock::Multisig]);

        // $9,999.99 of value and 24,999,999 sats: neither leg.
        let dir = tempdir().expect("tempdir");
        let script = Script::default();
        *script.address.lock().unwrap() = Reply::Json(esplora(20_001_000, 1000, 0));
        *script.price.lock().unwrap() = Reply::Json(price(49_999.95));
        let base = start_stub(script).await;
        let store = store_in(dir.path(), &base, &base);
        let report = store.poll_once(&http, T_NOV28).await;
        assert!(report.newly_latched.is_empty());
        let script2 = Script::default();
        *script2.address.lock().unwrap() = Reply::Json(esplora(25_000_999, 1000, 0));
        *script2.price.lock().unwrap() = Reply::Json(price(40_000.0));
        let base2 = start_stub(script2).await;
        let store = store_in(dir.path(), &base2, &base2);
        let report = store.poll_once(&http, T_NOV28).await;
        assert!(
            report.newly_latched.is_empty(),
            "24,999,999 sats at $40,000 is $9,999.9996 — below both legs"
        );
    }

    #[tokio::test]
    async fn split_latches_and_holds_a_settlement_table() {
        let http = reqwest::Client::new();

        // 10 BTC at $100,000 is exactly $1,000,000.00.
        let dir = tempdir().expect("tempdir");
        let script = Script::default();
        *script.address.lock().unwrap() = Reply::Json(esplora(1_000_001_000, 1000, 0));
        *script.price.lock().unwrap() = Reply::Json(price(100_000.0));
        let base = start_stub(script).await;
        let store = store_in(dir.path(), &base, &base);
        let report = store.poll_once(&http, T_NOV28).await;
        assert_eq!(
            report.newly_latched,
            vec![BankKnock::Multisig, BankKnock::Split],
            "the road to the Split passes the multisig line first"
        );
        let latches = store.latches();
        assert!(latches.split_due.is_some());
        let table = latches.settlement.expect("a table is held");
        assert_eq!(table.balance_sats, 1_000_000_000);
        assert!(!table.standing_available, "no Standing ledger exists yet");
        assert!(table.shares.is_empty());
        assert_eq!(table.residual_sats, 1_000_000_000);
        assert!(!table.fee_reserve_declared);

        // $999,999.99: the multisig latch fires, the Split does not.
        let dir = tempdir().expect("tempdir");
        let script = Script::default();
        *script.address.lock().unwrap() = Reply::Json(esplora(1_000_000_990, 1000, 0));
        *script.price.lock().unwrap() = Reply::Json(price(100_000.0));
        let base = start_stub(script).await;
        let store = store_in(dir.path(), &base, &base);
        let report = store.poll_once(&http, T_NOV28).await;
        assert_eq!(report.newly_latched, vec![BankKnock::Multisig]);
        assert!(store.latches().split_due.is_none());
    }

    #[test]
    fn settlement_math_is_pro_rata_with_the_dust_recorded() {
        let table = compute_settlement(
            1000,
            Some(60_000.0),
            3,
            &[("a".to_string(), 1), ("b".to_string(), 3)],
            T_NOV28,
        );
        assert_eq!(table.total_standing, 4);
        assert_eq!(table.shares[0].share_sats, 250);
        assert_eq!(table.shares[1].share_sats, 750);
        assert_eq!(table.residual_sats, 0);
        assert!(table.standing_available);

        let table = compute_settlement(
            100,
            None,
            0,
            &[
                ("a".to_string(), 1),
                ("b".to_string(), 1),
                ("c".to_string(), 1),
            ],
            T_NOV28,
        );
        assert_eq!(table.shares.len(), 3);
        assert!(table.shares.iter().all(|share| share.share_sats == 33));
        assert_eq!(table.residual_sats, 1, "the dust is a recorded number");

        let table = compute_settlement(5000, Some(60_000.0), 0, &[], T_NOV28);
        assert!(!table.standing_available);
        assert_eq!(table.residual_sats, 5000);
    }

    // ----- the founder CLI's shape check -----

    #[test]
    fn address_shape_check_accepts_the_real_and_refuses_the_rest() {
        assert!(validate_bank_address(ADDR).is_ok());
        let script_hash = format!("bc1{}", "q".repeat(59));
        assert_eq!(script_hash.len(), 62);
        assert!(validate_bank_address(&script_hash).is_ok());
        assert!(validate_bank_address("hello").is_err());
        assert!(
            validate_bank_address("bc1qbxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh").is_err(),
            "'b' is not bech32"
        );
        // Run #14: the one address value also feeds the tip
        // lines, and the founder's wallet may hand back any
        // standard shape — Taproot and legacy stand beside
        // SegWit now.
        let taproot = format!("bc1p{}", "q".repeat(58));
        assert_eq!(taproot.len(), 62);
        assert!(validate_bank_address(&taproot).is_ok());
        assert!(
            validate_bank_address("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa").is_ok(),
            "a legacy address is a standard shape"
        );
        assert!(
            validate_bank_address("3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy").is_ok(),
            "a script-hash legacy address is a standard shape"
        );
        assert!(
            validate_bank_address("1A1zP1").is_err(),
            "too short to be a legacy address"
        );
        assert!(
            validate_bank_address("bc1q").is_err(),
            "too short to be a SegWit address"
        );
        assert!(validate_bank_address("").is_err());
    }

    #[test]
    fn set_address_live_swaps_the_standing_value_and_persists_it() {
        let dir = tempdir().expect("tempdir");
        let config = crate::config::CoreConfig::default();
        let store = load_bank_store(Some(dir.path()), &config).expect("bank store");
        assert_eq!(store.address(), None);
        assert_eq!(
            bank_info_json(store.address().as_deref())["address"],
            serde_json::Value::Null
        );
        store.set_address_live(Some(ADDR)).expect("set live");
        assert_eq!(store.address().as_deref(), Some(ADDR));
        let info = bank_info_json(store.address().as_deref());
        assert_eq!(info["address"], ADDR);
        assert_eq!(info["uri"], format!("bitcoin:{ADDR}"));
        let tip = tip_json(store.address().as_deref());
        assert_eq!(tip["bitcoin_address"], ADDR);
        // Junk never lands.
        assert!(store.set_address_live(Some("junk")).is_err());
        assert_eq!(store.address().as_deref(), Some(ADDR));
        // The value persisted to core.json: a fresh store sees it.
        let config = crate::config::load_core_config(Some(dir.path())).expect("load config");
        assert_eq!(config.bank_address.as_deref(), Some(ADDR));
        let store = load_bank_store(Some(dir.path()), &config).expect("bank store again");
        assert_eq!(store.address().as_deref(), Some(ADDR));
        // Clearing returns to nulls, in the store and on disk.
        store.set_address_live(None).expect("clear live");
        assert_eq!(store.address(), None);
        let config = crate::config::load_core_config(Some(dir.path())).expect("load config");
        assert_eq!(config.bank_address, None);
    }

    #[test]
    fn set_address_flips_the_config_document() {
        let dir = tempdir().expect("tempdir");
        set_address(Some(dir.path()), ADDR).expect("set address");
        let config = crate::config::load_core_config(Some(dir.path())).expect("load config");
        assert_eq!(config.bank_address.as_deref(), Some(ADDR));
        assert!(set_address(Some(dir.path()), "not an address").is_err());
    }
}
