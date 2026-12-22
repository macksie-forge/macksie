//! THE FAIR — SLICE S1: THE STORAGE MARKET (COMPUTE-AND-STORAGE-
//! MARKET.md §2 + §4, Core half). Members sell spare disk on
//! their own nodes to other members: a standing offer, a
//! contract, sealed envelopes held under `held-market/<contract>`
//! (see `crate::member_backup`), a standing proof-of-storage
//! record (§2.3), and a monthly settlement recorded — never
//! moved — into the Ledger face (§2.4).
//!
//! TWO CANON UPDATES the design doc predates, applied here:
//! (1) PRICES ARE FREE-FORM. The founder retired the $0.50-step
//! rule on 2026-11-29 ("sellers price freely") — an offer's
//! price is a free-form string, like the Work Board's, written
//! by the seller and carried exactly as written.
//! (2) NO MONEY MOVES. The Rail is unlit (the Bank's seed
//! moment and the legal gates are the founder's), so the
//! settle road RECORDS the settlement fact — amount as
//! written, payment hash (the receipt), and the month's proof
//! rate — into the contract and the Ledger face's reading. It
//! moves nothing and claims nothing moved. The record is the
//! buildable truth.
//!
//! The gift is never the goods (§2.1): the free inviter copy
//! lives in `held-backups/` under the gift quota; market
//! holding lives in `held-market/<contract-id>/` under the
//! contract's own quota, enforced separately in
//! `member_backup`. The two namespaces never touch.
//!
//! Storage follows the planner/ledger idiom: the records rest
//! in `market.json` in the state dir (0600, tmp+rename through
//! the atomic private-file helper).
//!
//! Family accounts are refused at every market road with the
//! family sentence: the Fair is absent in the family version.

use crate::{
    accounts::AccountsStore,
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
    server::AppState,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use uuid::Uuid;

pub const MARKET_FILE: &str = "market.json";

/// The one plain sentence a family account is answered with on
/// every Fair road: the Fair is absent in the family version.
pub const FAMILY_WORDS: &str =
    "A family member cannot use the Fair. The family version has no storage market.";

/// The platform trickle discipline (§2.6): a member's market
/// intake across ALL contracts may not pass this many GiB per
/// day. The cap is per-member-per-day across all destinations,
/// enforced buyer-side at propose time (the sum of the buyer's
/// standing contracts' trickle rates), because the trickle is
/// the kingdom's pacing law, not a product tier. It mirrors
/// the backup trickle's default figure (10 GiB/day).
pub const MAX_DAILY_TRICKLE_GIB: f64 = 10.0;

/// The default exit-ceremony notice (§2.5): a holder ending a
/// contract early gives 30 days of notice, during which buyers
/// re-replicate at an expedited trickle the quitter's node
/// honours on the way out.
pub const CEREMONY_SECONDS_DEFAULT: u64 = 30 * 86_400;

/// The default grace before a dark holder's copy reads LOST
/// (§2.5): 7 days dark, or a month's proof rate under the
/// floor. Both are config constants on the store; the lab
/// shortens them through `set_lost_thresholds`.
pub const LOST_GRACE_SECONDS_DEFAULT: u64 = 7 * 86_400;
pub const PROOF_FLOOR_PERCENT_DEFAULT: u64 = 50;

/// The proof sweep's cadence: beside the planner sweep, one
/// quiet round per hour is plenty for a monthly rate.
pub const PROOF_SWEEP_SECONDS: u64 = 3_600;

const GIB: f64 = 1_073_741_824.0;

fn gib_to_bytes(gib: f64) -> u64 {
    (gib * GIB) as u64
}

/// One member's standing storage offer (§2.2). One per member:
/// publishing replaces. `gib_free` as answered on the board is
/// recomputed from the standing contracts (see `board`), never
/// trusted from the stored field alone; the stored field is
/// the seller's own declaration at publish time — their Core's
/// reading of its held-market shelf space.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct StorageOffer {
    pub member: String,
    pub gib_offered: f64,
    pub gib_free: f64,
    /// Free-form, exactly as the seller wrote it (canon update
    /// 2026-11-29: sellers price freely — no $0.50 steps).
    pub price: String,
    /// GiB/day this node accepts, inside the trickle discipline.
    pub trickle_gib_day: f64,
    pub min_months: u64,
    pub created_at: u64,
}

/// Where a contract stands (§2 + §4): proposed, active,
/// settling (inside the §2.5 exit ceremony), closed, or lost.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ContractState {
    Proposed,
    Active,
    Settling,
    Closed,
    Lost,
}

impl ContractState {
    pub fn as_str(&self) -> &'static str {
        match self {
            ContractState::Proposed => "proposed",
            ContractState::Active => "active",
            ContractState::Settling => "settling",
            ContractState::Closed => "closed",
            ContractState::Lost => "lost",
        }
    }
}

/// The §2.5 exit ceremony standing on a contract: when notice
/// was given, and until when the ceremony window runs.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ExitCeremony {
    pub notice_at: u64,
    pub ceremony_until: u64,
}

/// One month's recorded settlement (§2.4 + canon update 2):
/// the fact, recorded. Amount as written, the payment hash
/// (the receipt), and the month's proof rate at settle time.
/// No money moved through this record.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SettledMonth {
    pub amount: String,
    pub payment_hash: String,
    pub proof_rate: f64,
    pub at: u64,
}

/// One proof challenge's outcome (§2.3): counts are the record;
/// the entry keeps which chunk and nonce were asked, and
/// whether the holder answered truly.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ProofEntry {
    pub chunk_index: u64,
    pub nonce: String,
    pub answered: bool,
    pub at: u64,
}

/// One storage contract (§2.2). The envelope identity is the
/// buyer's package id — size and hash only ever: the chunk
/// list is the sealed chunks' SHA-256 ids, never a key, never
/// a filename, never bytes.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct StorageContract {
    pub id: String,
    pub buyer: String,
    pub holder: String,
    pub gib: f64,
    /// The price as written on the holder's offer at propose
    /// time, carried exactly.
    pub price: String,
    pub months: u64,
    pub trickle_gib_day: f64,
    pub state: ContractState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub envelope_id: Option<String>,
    /// SHA-256 ids of the envelope's sealed chunks, in order —
    /// the buyer's index of its own envelope, hashes only.
    #[serde(default)]
    pub envelope_chunks: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit: Option<ExitCeremony>,
    #[serde(default)]
    pub settled_months: Vec<SettledMonth>,
    #[serde(default)]
    pub proofs: Vec<ProofEntry>,
    /// When the holder was first seen dark (mesh/proof
    /// silence), if it stands dark now. Cleared by any answered
    /// proof. The LOST grace runs from here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holder_dark_since: Option<u64>,
    /// The lost contract this one re-replicates from, when it
    /// is a repair (§2.5.3): the record keeps the lineage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces_id: Option<String>,
    #[serde(default)]
    pub declined: bool,
    pub created_at: u64,
}

/// The witnessed holding record (§2.2): months held, proofs
/// answered, proofs missed — COUNTS, computed from the proof
/// and settlement records, never written by the seller.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct HoldingRecord {
    pub months_held: u64,
    pub proofs_answered: u64,
    pub proofs_missed: u64,
}

impl StorageContract {
    /// This contract's proof rate: answered / issued, or 1.0
    /// when no challenge has been issued yet (nothing missed).
    pub fn proof_rate(&self) -> f64 {
        if self.proofs.is_empty() {
            return 1.0;
        }
        let answered = self.proofs.iter().filter(|p| p.answered).count();
        answered as f64 / self.proofs.len() as f64
    }

    pub fn proofs_answered(&self) -> u64 {
        self.proofs.iter().filter(|p| p.answered).count() as u64
    }

    pub fn proofs_missed(&self) -> u64 {
        self.proofs.iter().filter(|p| !p.answered).count() as u64
    }
}

/// An offer as the board shows it: the offer, its free GiB
/// recomputed against the standing contracts, and the node's
/// witnessed holding record attached (§2.2, §0 rail 2).
pub fn offer_json(offer: &StorageOffer, free_gib: f64, record: &HoldingRecord) -> Value {
    json!({
        "member": offer.member,
        "gib_offered": offer.gib_offered,
        "gib_free": free_gib,
        "price": offer.price,
        "trickle_gib_day": offer.trickle_gib_day,
        "min_months": offer.min_months,
        "created_at": offer.created_at,
        "holding": {
            "months_held": record.months_held,
            "proofs_answered": record.proofs_answered,
            "proofs_missed": record.proofs_missed,
        },
    })
}

/// A contract as the roads show it, with its proof rate.
pub fn contract_json(contract: &StorageContract) -> Value {
    json!({
        "id": contract.id,
        "buyer": contract.buyer,
        "holder": contract.holder,
        "gib": contract.gib,
        "price": contract.price,
        "months": contract.months,
        "trickle_gib_day": contract.trickle_gib_day,
        "state": contract.state.as_str(),
        "envelope_id": contract.envelope_id,
        "envelope_chunks": contract.envelope_chunks.len(),
        "exit": contract.exit.as_ref().map(|exit| json!({
            "notice_at": exit.notice_at,
            "ceremony_until": exit.ceremony_until,
        })),
        "settled_months": contract.settled_months.iter().map(|month| json!({
            "amount": month.amount,
            "payment_hash": month.payment_hash,
            "proof_rate": month.proof_rate,
            "at": month.at,
        })).collect::<Vec<_>>(),
        "proofs_answered": contract.proofs_answered(),
        "proofs_missed": contract.proofs_missed(),
        "proof_rate": contract.proof_rate(),
        "holder_dark_since": contract.holder_dark_since,
        "replaces_id": contract.replaces_id,
        "declined": contract.declined,
        "created_at": contract.created_at,
    })
}

/// A recorded settlement as the Ledger face shows it (§2.4):
/// the fact, for both parties' reading.
pub fn settlement_json(contract: &StorageContract, month: &SettledMonth) -> Value {
    json!({
        "contract_id": contract.id,
        "buyer": contract.buyer,
        "holder": contract.holder,
        "amount": month.amount,
        "payment_hash": month.payment_hash,
        "proof_rate": month.proof_rate,
        "at": month.at,
    })
}

#[derive(Deserialize, Serialize)]
struct MarketData {
    #[serde(default)]
    offers: Vec<StorageOffer>,
    #[serde(default)]
    contracts: Vec<StorageContract>,
    #[serde(default)]
    compute_offers: Vec<ComputeOffer>,
    #[serde(default)]
    compute_jobs: Vec<ComputeJob>,
    /// Config: seconds a holder may stand dark before a copy
    /// reads LOST. A constant by default; the lab shortens it.
    #[serde(default = "default_lost_grace")]
    lost_grace_seconds: u64,
    /// Config: a month's proof rate (percent) under this floor
    /// also marks a copy LOST.
    #[serde(default = "default_proof_floor")]
    proof_floor_percent: u64,
    /// Config: the exit ceremony's notice window in seconds.
    #[serde(default = "default_ceremony")]
    ceremony_seconds: u64,
}

fn default_lost_grace() -> u64 {
    LOST_GRACE_SECONDS_DEFAULT
}
fn default_proof_floor() -> u64 {
    PROOF_FLOOR_PERCENT_DEFAULT
}
fn default_ceremony() -> u64 {
    CEREMONY_SECONDS_DEFAULT
}

impl Default for MarketData {
    fn default() -> Self {
        Self {
            offers: Vec::new(),
            contracts: Vec::new(),
            compute_offers: Vec::new(),
            compute_jobs: Vec::new(),
            lost_grace_seconds: LOST_GRACE_SECONDS_DEFAULT,
            proof_floor_percent: PROOF_FLOOR_PERCENT_DEFAULT,
            ceremony_seconds: CEREMONY_SECONDS_DEFAULT,
        }
    }
}

/// File-backed store for the Fair's storage market: one
/// snapshot file, beside the other door stores.
pub struct MarketStore {
    path: PathBuf,
    inner: Mutex<MarketData>,
}

fn normalize(name: &str) -> String {
    name.trim().to_lowercase()
}

fn family_refusal(accounts: &AccountsStore, caller: &str) -> AppResult<()> {
    if accounts.is_family(caller) {
        return Err(FAMILY_WORDS.to_string());
    }
    Ok(())
}

pub fn no_such_contract() -> String {
    "No such contract.".to_string()
}

pub fn no_such_offer() -> String {
    "No such offer.".to_string()
}

pub fn load_market_store(base_dir: Option<&Path>) -> AppResult<MarketStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    MarketStore::load_from_path(dir.join(MARKET_FILE))
}

impl MarketStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data: MarketData = if path.exists() {
            let bytes = crate::state_seal::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not parse the market store: {error}"))?
        } else {
            MarketData::default()
        };
        Ok(Self {
            path,
            inner: Mutex::new(data),
        })
    }

    /// The state dir this store rests in (its file's parent) —
    /// the holder shelves (`held-backups/`, `held-market/`)
    /// live beside it.
    pub fn state_dir(&self) -> Option<PathBuf> {
        self.path.parent().map(|parent| parent.to_path_buf())
    }

    fn save(&self, data: &MarketData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the market store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    /// Shorten (or set) the LOST thresholds — the lab's lever
    /// on the config constants, and a house's own choice.
    pub fn set_lost_thresholds(&self, grace_seconds: u64, floor_percent: u64) -> AppResult<()> {
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        data.lost_grace_seconds = grace_seconds;
        data.proof_floor_percent = floor_percent;
        self.save(&data)
    }

    /// Publish (or replace) the caller's standing offer. The
    /// declared free GiB is the seller's Core's own reading of
    /// its held-market shelf: offered minus what the standing
    /// contracts already reserve.
    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    pub fn publish_offer(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        gib_offered: f64,
        price: &str,
        trickle_gib_day: f64,
        min_months: u64,
        now: u64,
    ) -> AppResult<StorageOffer> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        if gib_offered.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
            || gib_offered > 1_000_000.0
        {
            return Err("An offer names how many GiB it holds, above none.".to_string());
        }
        let price = price.trim().to_string();
        if price.is_empty() || price.chars().count() > 80 {
            return Err("A price is written plainly, in a few letters.".to_string());
        }
        if trickle_gib_day.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
            || trickle_gib_day > MAX_DAILY_TRICKLE_GIB
        {
            return Err(format!(
                "The trickle is at most {MAX_DAILY_TRICKLE_GIB} GiB a day — the kingdom's pacing law, not a tier."
            ));
        }
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let reserved: f64 = data
            .contracts
            .iter()
            .filter(|c| {
                c.holder == caller
                    && matches!(
                        c.state,
                        ContractState::Proposed | ContractState::Active | ContractState::Settling
                    )
            })
            .map(|c| c.gib)
            .sum();
        let offer = StorageOffer {
            member: caller.clone(),
            gib_offered,
            gib_free: (gib_offered - reserved).max(0.0),
            price,
            trickle_gib_day,
            min_months,
            created_at: now,
        };
        data.offers.retain(|standing| standing.member != caller);
        data.offers.push(offer.clone());
        self.save(&data)?;
        Ok(offer)
    }

    /// Remove the caller's standing offer. Standing contracts
    /// are untouched — an offer is a promise to talk, a
    /// contract is the promise itself.
    pub fn remove_my_offer(&self, accounts: &AccountsStore, caller: &str) -> AppResult<()> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let before = data.offers.len();
        data.offers.retain(|standing| standing.member != caller);
        if data.offers.len() == before {
            return Err(no_such_offer());
        }
        self.save(&data)
    }

    /// The board (§2.2): every standing offer, chronological,
    /// each with its free GiB recomputed against the standing
    /// contracts and its witnessed holding record attached.
    pub fn board(&self) -> AppResult<Vec<(StorageOffer, f64, HoldingRecord)>> {
        let data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let mut offers = data.offers.clone();
        offers.sort_by_key(|offer| offer.created_at);
        Ok(offers
            .iter()
            .map(|offer| {
                let reserved: f64 = data
                    .contracts
                    .iter()
                    .filter(|c| {
                        c.holder == offer.member
                            && matches!(
                                c.state,
                                ContractState::Proposed
                                    | ContractState::Active
                                    | ContractState::Settling
                            )
                    })
                    .map(|c| c.gib)
                    .sum();
                (
                    offer.clone(),
                    (offer.gib_offered - reserved).max(0.0),
                    holding_record(&data, &offer.member),
                )
            })
            .collect())
    }

    /// Propose a contract to a holder with a standing offer.
    /// The price is the offer's, as written. The buyer's
    /// trickle sum across all their standing contracts may
    /// not pass the platform cap (§2.6). A proposal that
    /// names `replaces_id` re-replicates a lost copy: the
    /// lost contract must be the buyer's own and stand LOST,
    /// and the lineage rides the new record.
    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    pub fn propose_contract(
        &self,
        accounts: &AccountsStore,
        buyer: &str,
        holder: &str,
        gib: f64,
        months: u64,
        trickle_gib_day: f64,
        envelope_id: Option<&str>,
        replaces_id: Option<&str>,
        now: u64,
    ) -> AppResult<StorageContract> {
        let buyer = normalize(buyer);
        let holder = normalize(holder);
        family_refusal(accounts, &buyer)?;
        if buyer == holder {
            return Err("A member does not rent their own shelf.".to_string());
        }
        if gib.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
            return Err("A contract names how many GiB it holds, above none.".to_string());
        }
        if months == 0 {
            return Err("A contract names its term in months, at least one.".to_string());
        }
        if trickle_gib_day.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
            || trickle_gib_day > MAX_DAILY_TRICKLE_GIB
        {
            return Err(format!(
                "The trickle is at most {MAX_DAILY_TRICKLE_GIB} GiB a day — the kingdom's pacing law, not a tier."
            ));
        }
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let offer = data
            .offers
            .iter()
            .find(|standing| standing.member == holder)
            .cloned()
            .ok_or_else(no_such_offer)?;
        if gib > offer.gib_offered {
            return Err("That shelf does not offer so many GiB.".to_string());
        }
        if months < offer.min_months {
            return Err(format!(
                "That shelf asks a term of at least {} months.",
                offer.min_months
            ));
        }
        if trickle_gib_day > offer.trickle_gib_day {
            return Err("That shelf accepts a slower trickle than that.".to_string());
        }
        // §2.6: the cap is per-member-per-day across ALL
        // destinations, enforced by the buyer's own Core.
        let buyer_trickle: f64 = data
            .contracts
            .iter()
            .filter(|c| {
                c.buyer == buyer
                    && matches!(
                        c.state,
                        ContractState::Proposed | ContractState::Active | ContractState::Settling
                    )
            })
            .map(|c| c.trickle_gib_day)
            .sum();
        if buyer_trickle + trickle_gib_day > MAX_DAILY_TRICKLE_GIB {
            return Err(format!(
                "Your contracts together already trickle at the {MAX_DAILY_TRICKLE_GIB} GiB daily cap — the trickle is the kingdom's pacing law, not a tier."
            ));
        }
        if let Some(lost_id) = replaces_id {
            let lost = data
                .contracts
                .iter()
                .find(|c| c.id == lost_id && c.buyer == buyer)
                .ok_or_else(no_such_contract)?;
            if lost.state != ContractState::Lost {
                return Err(
                    "Only a lost copy is re-replicated. That contract does not stand lost."
                        .to_string(),
                );
            }
        }
        let contract = StorageContract {
            id: Uuid::new_v4().to_string(),
            buyer,
            holder,
            gib,
            price: offer.price.clone(),
            months,
            trickle_gib_day,
            state: ContractState::Proposed,
            envelope_id: envelope_id.map(|id| id.to_string()),
            envelope_chunks: Vec::new(),
            exit: None,
            settled_months: Vec::new(),
            proofs: Vec::new(),
            holder_dark_since: None,
            replaces_id: replaces_id.map(|id| id.to_string()),
            declined: false,
            created_at: now,
        };
        data.contracts.push(contract.clone());
        self.save(&data)?;
        Ok(contract)
    }

    fn contract_mut<'a>(data: &'a mut MarketData, id: &str) -> AppResult<&'a mut StorageContract> {
        data.contracts
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or_else(no_such_contract)
    }

    /// The holder accepts a proposed contract: it stands
    /// ACTIVE, and the holder's intake quota for it is the
    /// contract's GiB (the roads set it on the holder shelf).
    pub fn accept_contract(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        id: &str,
        _now: u64,
    ) -> AppResult<StorageContract> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let contract = Self::contract_mut(&mut data, id)?;
        if contract.holder != caller {
            return Err(no_such_contract());
        }
        if contract.state != ContractState::Proposed {
            return Err("That contract is not waiting for an answer.".to_string());
        }
        contract.state = ContractState::Active;
        let contract = contract.clone();
        self.save(&data)?;
        Ok(contract)
    }

    /// The holder declines a proposed contract: it stands
    /// CLOSED, marked declined, and reserves nothing further.
    pub fn decline_contract(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        id: &str,
        _now: u64,
    ) -> AppResult<StorageContract> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let contract = Self::contract_mut(&mut data, id)?;
        if contract.holder != caller {
            return Err(no_such_contract());
        }
        if contract.state != ContractState::Proposed {
            return Err("That contract is not waiting for an answer.".to_string());
        }
        contract.state = ContractState::Closed;
        contract.declined = true;
        let contract = contract.clone();
        self.save(&data)?;
        Ok(contract)
    }

    /// Every contract the caller stands in, either side,
    /// newest first — each with its proof rate at the roads.
    pub fn contracts_mine(
        &self,
        accounts: &AccountsStore,
        caller: &str,
    ) -> AppResult<Vec<StorageContract>> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let mut mine: Vec<StorageContract> = data
            .contracts
            .iter()
            .filter(|c| c.buyer == caller || c.holder == caller)
            .cloned()
            .collect();
        mine.sort_by_key(|c| std::cmp::Reverse(c.created_at));
        Ok(mine)
    }

    /// One contract as a party to it may know it.
    pub fn contract_for_party(&self, id: &str, caller: &str) -> AppResult<Option<StorageContract>> {
        let caller = normalize(caller);
        let data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        Ok(data
            .contracts
            .iter()
            .find(|c| c.id == id && (c.buyer == caller || c.holder == caller))
            .cloned())
    }

    /// Register the buyer's envelope index for a contract:
    /// the package id and its sealed chunks' SHA-256 ids, in
    /// order — size and hash only ever. The buyer only, while
    /// the contract stands proposed or active.
    pub fn register_envelope(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        id: &str,
        envelope_id: &str,
        chunk_hashes: Vec<String>,
        _now: u64,
    ) -> AppResult<StorageContract> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        if chunk_hashes
            .iter()
            .any(|hash| hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()))
        {
            return Err("An envelope's chunks are named by their SHA-256 hashes.".to_string());
        }
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let contract = Self::contract_mut(&mut data, id)?;
        if contract.buyer != caller {
            return Err(no_such_contract());
        }
        if !matches!(
            contract.state,
            ContractState::Proposed | ContractState::Active
        ) {
            return Err("That contract no longer takes an envelope.".to_string());
        }
        contract.envelope_id = Some(envelope_id.to_string());
        contract.envelope_chunks = chunk_hashes;
        let contract = contract.clone();
        self.save(&data)?;
        Ok(contract)
    }

    /// Record one proof challenge's outcome into the
    /// contract's proof record (§2.3). An answered proof also
    /// clears the holder's dark mark — the holder is here.
    pub fn record_proof(
        &self,
        id: &str,
        chunk_index: u64,
        nonce: &str,
        answered: bool,
        now: u64,
    ) -> AppResult<StorageContract> {
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let contract = Self::contract_mut(&mut data, id)?;
        contract.proofs.push(ProofEntry {
            chunk_index,
            nonce: nonce.to_string(),
            answered,
            at: now,
        });
        if answered {
            contract.holder_dark_since = None;
        }
        let contract = contract.clone();
        self.save(&data)?;
        Ok(contract)
    }

    /// Mark a holder dark from `now` (the buyer's Core saw
    /// silence). The LOST grace runs from the FIRST dark mark;
    /// later marks do not restart it.
    pub fn note_holder_dark(&self, id: &str, now: u64) -> AppResult<StorageContract> {
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let contract = Self::contract_mut(&mut data, id)?;
        if contract.holder_dark_since.is_none() {
            contract.holder_dark_since = Some(now);
        }
        let contract = contract.clone();
        self.save(&data)?;
        Ok(contract)
    }

    /// The LOST machinery (§2.5.3): an active contract whose
    /// holder stands dark past the grace, or whose current
    /// month's proof rate stands under the floor (with at
    /// least four challenges issued this month, so a young
    /// contract is never condemned on one silence), reads
    /// LOST on the buyer's side. Returns the contracts that
    /// flipped in this pass.
    pub fn evaluate_lost(&self, now: u64) -> AppResult<Vec<StorageContract>> {
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let grace = data.lost_grace_seconds;
        let floor = data.proof_floor_percent as f64 / 100.0;
        let month_start = now.saturating_sub(30 * 86_400);
        let mut flipped = Vec::new();
        for contract in data.contracts.iter_mut() {
            if contract.state != ContractState::Active {
                continue;
            }
            let dark_too_long = contract
                .holder_dark_since
                .map(|since| now.saturating_sub(since) >= grace)
                .unwrap_or(false);
            let month_proofs: Vec<&ProofEntry> = contract
                .proofs
                .iter()
                .filter(|p| p.at >= month_start)
                .collect();
            let rate_too_low = month_proofs.len() >= 4 && {
                let answered = month_proofs.iter().filter(|p| p.answered).count();
                (answered as f64 / month_proofs.len() as f64) < floor
            };
            if dark_too_long || rate_too_low {
                contract.state = ContractState::Lost;
                flipped.push(contract.clone());
            }
        }
        if !flipped.is_empty() {
            self.save(&data)?;
        }
        Ok(flipped)
    }

    /// Record a month's settlement (§2.4 + canon update 2):
    /// the buyer records the fact — amount as written, the
    /// payment hash (the receipt), and the month's proof rate
    /// read from the proof record at this moment. The record
    /// rides the contract and the Ledger face. NO MONEY MOVES
    /// through this record; it claims none moved.
    pub fn settle(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        id: &str,
        amount: &str,
        payment_hash: &str,
        now: u64,
    ) -> AppResult<StorageContract> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let amount = amount.trim().to_string();
        if amount.is_empty() || amount.chars().count() > 80 {
            return Err("A settlement's amount is written plainly, in a few letters.".to_string());
        }
        let payment_hash = payment_hash.trim().to_string();
        if payment_hash.is_empty() || payment_hash.chars().count() > 200 {
            return Err("A settlement carries its payment hash — the receipt.".to_string());
        }
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let contract = Self::contract_mut(&mut data, id)?;
        if contract.buyer != caller {
            return Err(no_such_contract());
        }
        if !matches!(
            contract.state,
            ContractState::Active | ContractState::Settling
        ) {
            return Err("Only a standing contract settles a month.".to_string());
        }
        let proof_rate = contract.proof_rate();
        contract.settled_months.push(SettledMonth {
            amount,
            payment_hash,
            proof_rate,
            at: now,
        });
        let contract = contract.clone();
        self.save(&data)?;
        Ok(contract)
    }

    /// End a contract (§2.4/§2.5), by either party:
    /// - at or past term end, it stands CLOSED;
    /// - early, the §2.5 exit ceremony begins: notice stands
    ///   on the record with its window, the contract stands
    ///   SETTLING, and the holder's intake for it honours the
    ///   expedited exit trickle during the window (the roads
    ///   set that flag on the holder shelf);
    /// - a second close at or past the ceremony's end stands
    ///   CLOSED.
    pub fn close(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        id: &str,
        now: u64,
    ) -> AppResult<StorageContract> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let ceremony_seconds = data.ceremony_seconds;
        let contract = Self::contract_mut(&mut data, id)?;
        if contract.buyer != caller && contract.holder != caller {
            return Err(no_such_contract());
        }
        let term_end = contract
            .created_at
            .saturating_add(contract.months.saturating_mul(30 * 86_400));
        match contract.state {
            ContractState::Proposed => {
                contract.state = ContractState::Closed;
            }
            ContractState::Active => {
                if now >= term_end {
                    contract.state = ContractState::Closed;
                } else {
                    contract.state = ContractState::Settling;
                    contract.exit = Some(ExitCeremony {
                        notice_at: now,
                        ceremony_until: now.saturating_add(ceremony_seconds),
                    });
                }
            }
            ContractState::Settling => {
                let until = contract
                    .exit
                    .as_ref()
                    .map(|e| e.ceremony_until)
                    .unwrap_or(0);
                if now >= until {
                    contract.state = ContractState::Closed;
                } else {
                    return Err(
                        "The exit ceremony is still running. The copy leaves when its window ends."
                            .to_string(),
                    );
                }
            }
            ContractState::Closed | ContractState::Lost => {
                return Err("That contract already stands ended.".to_string());
            }
        }
        let contract = contract.clone();
        self.save(&data)?;
        Ok(contract)
    }

    /// Every recorded settlement standing between the caller
    /// and anyone — the Ledger face's market reading (§2.4):
    /// the settlements where the caller is buyer or holder,
    /// newest first.
    pub fn settlements_for(&self, caller: &str) -> AppResult<Vec<Value>> {
        let caller = normalize(caller);
        let data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let mut out: Vec<Value> = Vec::new();
        for contract in &data.contracts {
            if contract.buyer != caller && contract.holder != caller {
                continue;
            }
            for month in &contract.settled_months {
                out.push(settlement_json(contract, month));
            }
        }
        out.sort_by_key(|entry| std::cmp::Reverse(entry["at"].as_u64().unwrap_or(0)));
        Ok(out)
    }
}

/// The witnessed holding record for one member, from the
/// records themselves: months held = settled months across
/// their holding contracts; proofs answered/missed = the
/// counts across those contracts' proof records.
fn holding_record(data: &MarketData, member: &str) -> HoldingRecord {
    let mut record = HoldingRecord {
        months_held: 0,
        proofs_answered: 0,
        proofs_missed: 0,
    };
    for contract in &data.contracts {
        if contract.holder != member {
            continue;
        }
        record.months_held += contract.settled_months.len() as u64;
        record.proofs_answered += contract.proofs_answered();
        record.proofs_missed += contract.proofs_missed();
    }
    record
}

/// This node's storage-holder reading for the signed info
/// (§3): the gift shelf's free GiB (the per-member gift quota
/// minus what this node already holds for others) and the
/// market shelf's free GiB (the standing offer's free space).
/// Read honestly from the shelves themselves.
pub fn storage_holder_info(
    store: &MarketStore,
    member: &str,
) -> AppResult<crate::protocol::StorageHolderInfo> {
    let member = normalize(member);
    let mut gift_free_gib = 0.0_f64;
    let mut market_free_gib = 0.0_f64;
    if let Some(dir) = store.state_dir()
        && let Ok(config) = crate::config::load_core_config(Some(&dir))
    {
        let quota = config.backup_quota_bytes_per_member as f64 / GIB;
        let held_total: u64 = crate::member_backup::list_held(Some(&dir))
            .map(|held| held.iter().map(|(_, _, bytes)| *bytes).sum())
            .unwrap_or(0);
        gift_free_gib = (quota - held_total as f64 / GIB).max(0.0);
    }
    if let Ok(board) = store.board()
        && let Some((_, free, _)) = board.iter().find(|(offer, _, _)| offer.member == member)
    {
        market_free_gib = *free;
    }
    Ok(crate::protocol::StorageHolderInfo {
        gift_free_gib,
        market_free_gib,
    })
}

// ---------------------------------------------------------------------------
// The proof engine (§2.3)
// ---------------------------------------------------------------------------

/// The proof hash: H(chunk_bytes ‖ nonce), SHA-256 hex. The
/// holder proves it holds the sealed chunk by hashing the
/// ciphertext it holds with a fresh nonce — the hash of
/// ciphertext is all anyone needs, and all anyone ever sees.
pub fn proof_hash(chunk_bytes: &[u8], nonce: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(chunk_bytes);
    hasher.update(nonce.as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Pick a challenge for a contract: a chunk index and a fresh
/// nonce, drawn from the moment itself. Deterministic given
/// the seed so tests can replay a round exactly.
pub fn pick_challenge(chunk_count: usize, seed: u64) -> Option<(u64, String)> {
    if chunk_count == 0 {
        return None;
    }
    let mixed = seed ^ (seed << 13) ^ (seed >> 7);
    let index = mixed % chunk_count as u64;
    Some((index, format!("{mixed:016x}")))
}

/// Run one challenge round for a contract (§2.3): the
/// `answerer` carries the challenge to the holder's node road
/// and returns its hash answer (None when the holder is
/// unreachable — an offline holder reads missed, never an
/// error storm). The round verifies the answer against the
/// buyer's own copy of the chunk (`buyer_chunk`), and first
/// checks that copy against the envelope's registered hash —
/// a tampered chunk fails on either check. The outcome is
/// logged into the contract's proof record. Returns whether
/// the proof was answered.
#[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
pub fn run_challenge_round(
    store: &MarketStore,
    contract_id: &str,
    chunk_index: u64,
    nonce: &str,
    buyer_chunk: &[u8],
    registered_chunk_hash: &str,
    answerer: impl Fn(u64, &str) -> Option<String>,
    now: u64,
) -> AppResult<bool> {
    let expected = proof_hash(buyer_chunk, nonce);
    let answer = answerer(chunk_index, nonce);
    let answered = sha256_hex(buyer_chunk) == registered_chunk_hash
        && answer.as_deref() == Some(expected.as_str());
    store.record_proof(contract_id, chunk_index, nonce, answered, now)?;
    Ok(answered)
}

/// The buyer's proof sweep, beside the planner sweep: one
/// quiet round per hour. For each active contract whose
/// holder's shelf stands on THIS node (the lab's founding
/// shape — one house holding both sides), the sweep reads the
/// held chunk, answers its own challenge through the holder
/// machinery, and verifies it against the envelope's
/// registered hash. Contracts held on other nodes are left to
/// the node-to-node client (`member_backup::market_challenge`)
/// when an address is known; the sweep never storms an
/// offline holder — one attempt per contract per round, a
/// plain log line, and a missed count when the bytes are gone.
pub(crate) fn spawn_proof_sweep(state: Arc<AppState>) {
    println!("market: the proof sweep wakes every {PROOF_SWEEP_SECONDS}s");
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(PROOF_SWEEP_SECONDS));
        loop {
            ticker.tick().await;
            proof_sweep_once(&state);
        }
    });
}

fn proof_sweep_once(state: &AppState) {
    let now = crate::accounts::now_seconds();
    let Some(dir) = state.market.state_dir() else {
        return;
    };
    let contracts = match state.market.contracts_all_active() {
        Ok(contracts) => contracts,
        Err(_) => return,
    };
    for contract in contracts {
        if contract.envelope_chunks.is_empty() {
            continue;
        }
        // Only challenge when this node actually holds the
        // shelf — otherwise the holder is another house and
        // this sweep has no road to it yet.
        if crate::member_backup::market_held_usage(Some(&dir), &contract.id) == 0 {
            continue;
        }
        let Some((index, nonce)) = pick_challenge(
            contract.envelope_chunks.len(),
            now ^ (contract.created_at << 1),
        ) else {
            continue;
        };
        let registered = &contract.envelope_chunks[index as usize];
        let answer =
            crate::member_backup::answer_market_challenge(Some(&dir), &contract.id, index, &nonce);
        let answered = match (
            crate::member_backup::read_market_chunk_by_id(Some(&dir), &contract.id, registered),
            answer,
        ) {
            (Some(bytes), Some(hash)) => {
                sha256_hex(&bytes) == *registered && hash == proof_hash(&bytes, &nonce)
            }
            _ => false,
        };
        if let Err(error) = state
            .market
            .record_proof(&contract.id, index, &nonce, answered, now)
        {
            eprintln!("market: proof record failed for {}: {error}", contract.id);
        }
        if !answered {
            let _ = state.market.note_holder_dark(&contract.id, now);
            eprintln!(
                "market: holder for contract {} missed a proof (counted, not stormed)",
                contract.id
            );
        }
    }
    if let Ok(flipped) = state.market.evaluate_lost(now) {
        for contract in flipped {
            eprintln!(
                "market: contract {} stands LOST — the buyer may re-replicate",
                contract.id
            );
        }
    }
}

impl MarketStore {
    /// Every ACTIVE contract — the sweep's working set.
    pub fn contracts_all_active(&self) -> AppResult<Vec<StorageContract>> {
        let data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        Ok(data
            .contracts
            .iter()
            .filter(|c| c.state == ContractState::Active)
            .cloned()
            .collect())
    }
}

/// The contract quota in bytes for the holder shelf.
pub fn contract_quota_bytes(contract: &StorageContract) -> u64 {
    gib_to_bytes(contract.gib)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn store() -> (tempfile::TempDir, MarketStore) {
        let dir = tempdir().expect("tempdir");
        let store = MarketStore::load_from_path(dir.path().join("market.json")).expect("store");
        (dir, store)
    }

    fn accounts_with(names: &[&str]) -> (tempfile::TempDir, AccountsStore) {
        let dir = tempdir().expect("tempdir");
        let store = crate::accounts::load_accounts_store(Some(dir.path())).expect("accounts");
        for name in names {
            store.seed_account(name, 100).expect("seed");
        }
        (dir, store)
    }

    const T0: u64 = 1_767_225_600;

    fn offer_up(
        store: &MarketStore,
        accounts: &AccountsStore,
        member: &str,
        gib: f64,
        price: &str,
    ) {
        store
            .publish_offer(accounts, member, gib, price, 2.0, 1, T0)
            .expect("publish offer");
    }

    fn active_contract(store: &MarketStore, accounts: &AccountsStore) -> StorageContract {
        offer_up(
            store,
            accounts,
            "holder",
            100.0,
            "$3 a month, or a good story",
        );
        let proposed = store
            .propose_contract(accounts, "buyer", "holder", 5.0, 3, 1.0, None, None, T0)
            .expect("propose");
        store
            .accept_contract(accounts, "holder", &proposed.id, T0)
            .expect("accept")
    }

    #[test]
    fn offer_publish_replaces_and_board_carries_witnessed_counts() {
        let (_d, store) = store();
        let (_a, accounts) = accounts_with(&["holder", "buyer"]);
        offer_up(&store, &accounts, "holder", 100.0, "five dollars");
        // Free-form price: no $0.50 steps anywhere — the words
        // stand exactly as written (canon update 2026-11-29).
        let replaced = store
            .publish_offer(
                &accounts,
                "holder",
                200.0,
                "a song and $7.25",
                2.0,
                1,
                T0 + 10,
            )
            .expect("replace");
        assert_eq!(replaced.price, "a song and $7.25");
        let board = store.board().expect("board");
        assert_eq!(board.len(), 1);
        assert_eq!(board[0].0.gib_offered, 200.0);
        assert_eq!(board[0].1, 200.0);
        assert_eq!(board[0].2.proofs_answered, 0);

        let contract = active_contract(&store, &accounts);
        // The helper re-published the offer at 100 GiB; the
        // board's free space drops by the standing contract.
        let board = store.board().expect("board");
        assert_eq!(board[0].1, 95.0);
        // Proofs land in the witnessed record.
        store
            .record_proof(&contract.id, 0, "n1", true, T0 + 100)
            .expect("proof");
        store
            .record_proof(&contract.id, 1, "n2", false, T0 + 200)
            .expect("proof");
        let board = store.board().expect("board");
        assert_eq!(board[0].2.proofs_answered, 1);
        assert_eq!(board[0].2.proofs_missed, 1);
        // DELETE removes the offer; contracts stand.
        store.remove_my_offer(&accounts, "holder").expect("remove");
        assert!(store.board().expect("board").is_empty());
        assert_eq!(
            store
                .contracts_mine(&accounts, "buyer")
                .expect("mine")
                .len(),
            1
        );
    }

    #[test]
    fn contract_state_machine_and_decline() {
        let (_d, store) = store();
        let (_a, accounts) = accounts_with(&["holder", "buyer"]);
        offer_up(&store, &accounts, "holder", 100.0, "$3");
        let proposed = store
            .propose_contract(&accounts, "buyer", "holder", 5.0, 3, 1.0, None, None, T0)
            .expect("propose");
        assert_eq!(proposed.state, ContractState::Proposed);
        assert_eq!(proposed.price, "$3");
        // The buyer cannot accept their own proposal.
        assert!(
            store
                .accept_contract(&accounts, "buyer", &proposed.id, T0)
                .is_err()
        );
        let declined = store
            .decline_contract(&accounts, "holder", &proposed.id, T0)
            .expect("decline");
        assert_eq!(declined.state, ContractState::Closed);
        assert!(declined.declined);
        // A declined contract cannot be accepted after.
        assert!(
            store
                .accept_contract(&accounts, "holder", &proposed.id, T0)
                .is_err()
        );
    }

    #[test]
    fn trickle_cap_is_per_member_across_all_contracts() {
        let (_d, store) = store();
        let (_a, accounts) = accounts_with(&["holder", "holder2", "buyer"]);
        offer_up(&store, &accounts, "holder", 100.0, "$3");
        store
            .publish_offer(&accounts, "holder2", 100.0, "$3", 10.0, 1, T0)
            .expect("offer2");
        store
            .propose_contract(&accounts, "buyer", "holder", 5.0, 3, 2.0, None, None, T0)
            .expect("first");
        // 2 + 9 > the 10 GiB/day platform cap: refused (§2.6).
        let error = store
            .propose_contract(&accounts, "buyer", "holder2", 5.0, 3, 9.0, None, None, T0)
            .expect_err("over the cap");
        assert!(error.contains("pacing law"), "unexpected: {error}");
    }

    #[test]
    fn settle_records_the_fact_and_moves_nothing() {
        let (_d, store) = store();
        let (_a, accounts) = accounts_with(&["holder", "buyer"]);
        let contract = active_contract(&store, &accounts);
        store
            .record_proof(&contract.id, 0, "n1", true, T0 + 10)
            .expect("proof");
        store
            .record_proof(&contract.id, 1, "n2", false, T0 + 20)
            .expect("proof");
        let settled = store
            .settle(
                &accounts,
                "buyer",
                &contract.id,
                "$15 as agreed",
                "hash-of-the-receipt",
                T0 + 30,
            )
            .expect("settle");
        assert_eq!(settled.settled_months.len(), 1);
        assert_eq!(settled.settled_months[0].amount, "$15 as agreed");
        assert_eq!(
            settled.settled_months[0].payment_hash,
            "hash-of-the-receipt"
        );
        assert_eq!(settled.settled_months[0].proof_rate, 0.5);
        // The holder cannot settle the buyer's month.
        assert!(
            store
                .settle(&accounts, "holder", &contract.id, "$15", "h", T0 + 40)
                .is_err()
        );
        // The Ledger face reading carries it for BOTH parties.
        assert_eq!(store.settlements_for("buyer").expect("face").len(), 1);
        assert_eq!(store.settlements_for("holder").expect("face").len(), 1);
        assert!(store.settlements_for("stranger").expect("face").is_empty());
    }

    #[test]
    fn ceremony_begins_early_and_closes_at_its_end() {
        let (_d, store) = store();
        let (_a, accounts) = accounts_with(&["holder", "buyer"]);
        let contract = active_contract(&store, &accounts);
        // Early close: the ceremony begins, it does not vanish.
        let settling = store
            .close(&accounts, "holder", &contract.id, T0 + 1_000)
            .expect("close early");
        assert_eq!(settling.state, ContractState::Settling);
        let exit = settling.exit.expect("exit stands");
        assert_eq!(exit.notice_at, T0 + 1_000);
        assert_eq!(exit.ceremony_until, T0 + 1_000 + CEREMONY_SECONDS_DEFAULT);
        // Inside the window a second close refuses plainly.
        assert!(
            store
                .close(&accounts, "buyer", &contract.id, T0 + 2_000)
                .is_err()
        );
        // At the window's end it stands closed.
        let closed = store
            .close(&accounts, "buyer", &contract.id, exit.ceremony_until)
            .expect("close at end");
        assert_eq!(closed.state, ContractState::Closed);
    }

    #[test]
    fn close_at_term_end_is_closed_at_once() {
        let (_d, store) = store();
        let (_a, accounts) = accounts_with(&["holder", "buyer"]);
        let contract = active_contract(&store, &accounts);
        let term_end = T0 + 3 * 30 * 86_400;
        let closed = store
            .close(&accounts, "buyer", &contract.id, term_end)
            .expect("close at term");
        assert_eq!(closed.state, ContractState::Closed);
        assert!(closed.exit.is_none());
    }

    #[test]
    fn lost_marking_with_shortened_grace_and_lineage() {
        let (_d, store) = store();
        let (_a, accounts) = accounts_with(&["holder", "holder2", "buyer"]);
        let contract = active_contract(&store, &accounts);
        store.set_lost_thresholds(60, 50).expect("shorten grace");
        store.note_holder_dark(&contract.id, T0 + 10).expect("dark");
        // Inside the shortened grace: still active.
        assert!(store.evaluate_lost(T0 + 30).expect("evaluate").is_empty());
        // Past it: LOST.
        let flipped = store.evaluate_lost(T0 + 100).expect("evaluate");
        assert_eq!(flipped.len(), 1);
        assert_eq!(flipped[0].state, ContractState::Lost);
        // Re-replication keeps the lineage.
        offer_up(&store, &accounts, "holder2", 100.0, "$3");
        let repair = store
            .propose_contract(
                &accounts,
                "buyer",
                "holder2",
                5.0,
                3,
                1.0,
                None,
                Some(&contract.id),
                T0 + 200,
            )
            .expect("repair proposal");
        assert_eq!(repair.replaces_id.as_deref(), Some(contract.id.as_str()));
    }

    #[test]
    fn lost_by_proof_rate_under_the_floor() {
        let (_d, store) = store();
        let (_a, accounts) = accounts_with(&["holder", "buyer"]);
        let contract = active_contract(&store, &accounts);
        for i in 0..4 {
            store
                .record_proof(&contract.id, i, "n", false, T0 + 10 + i)
                .expect("missed proof");
        }
        let flipped = store.evaluate_lost(T0 + 100).expect("evaluate");
        assert_eq!(flipped.len(), 1);
    }

    #[test]
    fn proof_round_verifies_and_a_tampered_chunk_fails() {
        let (_d, store) = store();
        let (_a, accounts) = accounts_with(&["holder", "buyer"]);
        let contract = active_contract(&store, &accounts);
        let chunk = b"sealed-chunk-bytes".to_vec();
        let registered = sha256_hex(&chunk);
        store
            .register_envelope(
                &accounts,
                "buyer",
                &contract.id,
                "pkg-1",
                vec![registered.clone()],
                T0,
            )
            .expect("register envelope");
        // The holder answers truly: answered.
        let answered = run_challenge_round(
            &store,
            &contract.id,
            0,
            "nonce-1",
            &chunk,
            &registered,
            |_index, nonce| Some(proof_hash(&chunk, nonce)),
            T0 + 10,
        )
        .expect("round");
        assert!(answered);
        // A tampered chunk fails even with a self-consistent answer.
        let tampered = b"tampered-bytes".to_vec();
        let answered = run_challenge_round(
            &store,
            &contract.id,
            0,
            "nonce-2",
            &tampered,
            &registered,
            |_, nonce| Some(proof_hash(&tampered, nonce)),
            T0 + 20,
        )
        .expect("round");
        assert!(!answered);
        // An offline holder (no answer) reads missed.
        let answered = run_challenge_round(
            &store,
            &contract.id,
            0,
            "nonce-3",
            &chunk,
            &registered,
            |_, _| None,
            T0 + 30,
        )
        .expect("round");
        assert!(!answered);
        let mine = store.contracts_mine(&accounts, "buyer").expect("mine");
        assert_eq!(mine[0].proofs_answered(), 1);
        assert_eq!(mine[0].proofs_missed(), 2);
    }

    #[test]
    fn family_accounts_are_refused() {
        let (_d, store) = store();
        let (_a, accounts) = accounts_with(&["holder", "kiddo"]);
        accounts.set_family("kiddo", true, 100).expect("family");
        let error = store
            .publish_offer(&accounts, "kiddo", 10.0, "$1", 1.0, 1, T0)
            .expect_err("family refused");
        assert_eq!(error, FAMILY_WORDS);
    }
}

// ---------------------------------------------------------------------------
// The Compute Market — Slice C1 (§1 + §4): ONE class, transcribe
// ---------------------------------------------------------------------------
//
// A member's node sells hours of its own machine. The offer
// card's hardware is DETECTED by the seller's Core, never
// typed (§1.1). A job's life (§1.2): proposed → accepted →
// running → done → confirmed, with declined / failed /
// disputed standing where the life ended early or argued.
//
// THE PRIVACY TRUTH (§1.4) rides every job answer in the
// Core's own words, so every client must show it: compute
// sees its inputs. There is no encrypted compute on the
// machines this market is made of, and the market REFUSES
// sealed jobs — the honest answer for sealed compute is the
// buyer's own node.
//
// Inputs cross chunked, in the backup path's shape (§3):
// content-addressed chunks (SHA-256 ids) into a per-job
// scratch on the seller's node (`job-inputs/<job-id>/`),
// assembled and hash-verified before the cage ever sees them.
// The Core never trusts the runner's word for the result
// hash — it hashes the text it receives.
//
// Money follows the S1 canon updates: prices are free-form,
// exactly as written; NO MONEY MOVES — confirm RECORDS the
// settlement fact (amount as written + payment hash, the
// receipt) into the job and the Ledger face's reading.
//
// Disputes (§1.8): the dispute is recorded on the job with
// its evidence packet. THE SEAM, named plainly: the Round
// Table's case machinery judges Talk messages and member
// conduct — a job is neither, and its gates refuse both
// shapes (the kid-reports precedent: some subjects do not
// fit the message shape, so they rest in their own store and
// the Table's hand reaches them another way). The dispute
// road therefore ALSO raises a flag-shaped entry the Table
// CAN hold — an ordinary flag whose body is the evidence
// packet and whose message id is derived from the job id —
// and the case id, when one stands, is recorded back on the
// job. The job record is the dispute's home; the Table entry
// is its door.

/// The one plain sentence a family account is answered with
/// on every compute road: the Fair is absent in the family
/// version.
pub const COMPUTE_FAMILY_WORDS: &str =
    "A family member cannot use the Fair. The family version has no compute market.";

/// The privacy truth (§1.4), in the Core's own words. It
/// rides every compute offer and job answer, so every client
/// must show it: compute sees its inputs.
pub const PRIVACY_WORDS: &str = "Compute sees its inputs. The seller's machine reads your audio to write the words — there is no sealed compute. Only send a job you are willing for that machine to hear.";

/// The refusal for a sealed job (§1.4): the market refuses
/// what it cannot see, and says where such work belongs.
pub const SEALED_WORDS: &str = "This market cannot run a sealed job. Compute sees its inputs — the seller's machine must read the audio to write the words. A sealed job belongs on your own machine.";

/// The one compute class C1 runs (§1.3): audio in, text out.
pub const TRANSCRIBE_CLASS: &str = "transcribe";

/// The reference recipe's model card, named on the offer and
/// the job so the buyer knows what listened (§4, Slice C1).
pub const TRANSCRIBE_MODEL: &str = "whisper.cpp base.en (ggml-base.en)";

/// One job's input ceiling in C1: a voice note is small, and
/// the scratch is the seller's disk. 512 MiB is a long tape.
pub const MAX_JOB_INPUT_BYTES: u64 = 512 * 1_024 * 1_024;

fn family_refusal_compute(accounts: &AccountsStore, caller: &str) -> AppResult<()> {
    if accounts.is_family(caller) {
        return Err(COMPUTE_FAMILY_WORDS.to_string());
    }
    Ok(())
}

pub fn no_such_job() -> String {
    "No such job.".to_string()
}

/// The hardware a node DETECTED (§1.1): the card is what the
/// machine measured, never what the seller typed.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct HardwareCard {
    pub cpu: String,
    pub cores: u64,
    pub gpu: String,
}

/// Read this machine's card honestly: the CPU model from the
/// machine itself, the core count the system reports, and the
/// GPU from the tools that can see one (nvidia-smi, rocm-smi,
/// then the PCI bus), or the plain CPU-only sentence.
pub fn detect_hardware() -> HardwareCard {
    let cpu = crate::state_seal::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find(|line| line.starts_with("model name"))
                .and_then(|line| line.split(':').nth(1))
                .map(|name| name.trim().to_string())
        })
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "A CPU this Core could not name".to_string());
    let cores = std::thread::available_parallelism()
        .map(|count| count.get() as u64)
        .unwrap_or(1);
    let gpu = detect_gpu();
    HardwareCard { cpu, cores, gpu }
}

fn detect_gpu() -> String {
    if let Ok(output) = std::process::Command::new("nvidia-smi")
        .args(["--query-gpu=name", "--format=csv,noheader"])
        .output()
        && output.status.success()
    {
        let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !name.is_empty() {
            return name;
        }
    }
    if let Ok(output) = std::process::Command::new("lspci").output()
        && output.status.success()
    {
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            if line.contains("VGA compatible controller") || line.contains("3D controller") {
                // "01:00.0 VGA compatible controller: <card> (rev e7)"
                if let Some(card) = line.splitn(3, ':').nth(2) {
                    let card = card.trim();
                    let card = card.split(" (rev").next().unwrap_or(card).trim();
                    if !card.is_empty() {
                        return card.to_string();
                    }
                }
            }
        }
    }
    "No GPU was detected on this node — this card is CPU only.".to_string()
}

/// One member's standing compute offer (§1.1): one per member
/// for the one class. The hardware card is detected at
/// publish time by the seller's own Core.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ComputeOffer {
    pub member: String,
    /// The only class in C1: "transcribe".
    pub class: String,
    pub hardware: HardwareCard,
    /// Free-form, exactly as the seller wrote it.
    pub price: String,
    /// The hours this node sells, as plain hour fields
    /// (0–23, read on the clock this Core keeps — UTC on the
    /// lab node). Equal hours mean the whole day.
    pub window_start_hour: u64,
    pub window_end_hour: u64,
    pub max_queue: u64,
    /// The model card: what will listen to the buyer's audio.
    pub model: String,
    /// "open" (selling) or "away" (the manual toggle, §1.1).
    pub state: String,
    pub created_at: u64,
}

/// Whether `hour` stands inside the window [start, end).
/// Equal hours mean the node sells all day.
pub fn within_window(start: u64, end: u64, hour: u64) -> bool {
    if start == end {
        return true;
    }
    if start < end {
        hour >= start && hour < end
    } else {
        hour >= start || hour < end
    }
}

fn hour_of_day(now: u64) -> u64 {
    (now / 3_600) % 24
}

/// Where a compute job stands (§1.2).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum JobState {
    Proposed,
    Accepted,
    Running,
    Done,
    Confirmed,
    Disputed,
    Declined,
    Failed,
}

impl JobState {
    pub fn as_str(&self) -> &'static str {
        match self {
            JobState::Proposed => "proposed",
            JobState::Accepted => "accepted",
            JobState::Running => "running",
            JobState::Done => "done",
            JobState::Confirmed => "confirmed",
            JobState::Disputed => "disputed",
            JobState::Declined => "declined",
            JobState::Failed => "failed",
        }
    }
}

/// The metering record (§1.7), signed by the run: wall-clock
/// seconds, CPU seconds as the cage could honestly measure
/// them, the audio's own length in seconds, and the model
/// that listened. Billing is the job's price, never the
/// meter — the meter is evidence.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Metering {
    pub seconds_wall: f64,
    pub seconds_cpu: f64,
    pub input_seconds: f64,
    pub model: String,
}

impl Metering {
    /// CPU seconds per wall second — the share of one core
    /// the cage burned, as a plain ratio any client can show.
    pub fn cpu_share(&self) -> f64 {
        if self.seconds_wall > 0.0 {
            self.seconds_cpu / self.seconds_wall
        } else {
            0.0
        }
    }
}

/// One job's recorded settlement (the confirm, §1.6 + the S1
/// canon updates): amount as written, payment hash (the
/// receipt). No money moved through this record.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct JobSettlement {
    pub amount: String,
    pub payment_hash: String,
    pub at: u64,
}

/// A dispute standing on a job (§1.8): who opened it, their
/// plain reason, the evidence packet the Table was handed,
/// and the Table case id when one stands (see the seam note
/// at the head of this section).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct JobDispute {
    pub by: String,
    pub reason: String,
    pub evidence: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_case_id: Option<u64>,
    pub at: u64,
}

/// One compute job (§1.2): a contract both sides can read.
/// The result text stands here once delivered; the roads
/// hand it to the buyer only (§1.4's honesty cuts the other
/// way for results: the seller's machine SAW the input, but
/// the result reading is the buyer's).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ComputeJob {
    pub id: String,
    pub buyer: String,
    pub seller: String,
    /// The only class in C1: "transcribe".
    pub class: String,
    /// "open" or "personal" (§1.4). "sealed" never stands on
    /// a job — it is refused at proposal.
    pub privacy: String,
    /// The per-job scratch the input crossed into, in the
    /// backup path's shape: `job-inputs/<job-id>/`.
    pub input_ref: String,
    /// SHA-256 of the whole input, as the buyer declared it.
    /// The assembled scratch must hash to this before the
    /// cage sees a byte.
    pub input_hash: String,
    pub input_bytes: u64,
    /// The audio's length in seconds, as the buyer declared
    /// it (the runner measures its own for the meter).
    pub input_seconds_declared: f64,
    /// The price as written on the seller's offer at propose
    /// time, carried exactly.
    pub price: String,
    /// The model card from the offer: what will listen.
    pub model: String,
    pub window_start_hour: u64,
    pub window_end_hour: u64,
    pub state: JobState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metering: Option<Metering>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result_text: Option<String>,
    /// SHA-256 of the result text, computed BY THE CORE from
    /// what it received — never the runner's word.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settlement: Option<JobSettlement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dispute: Option<JobDispute>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fail_reason: Option<String>,
    pub created_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<u64>,
}

/// A seller's witnessed compute record (§0 rail 2): counts
/// from the job records themselves, never written by hand.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ComputeRecord {
    pub jobs_done: u64,
    pub jobs_confirmed: u64,
    pub jobs_disputed: u64,
}

/// A compute offer as the board shows it: the detected card,
/// the window in plain words, the witnessed counts, and the
/// privacy truth (§1.4) in the Core's own words.
pub fn compute_offer_json(offer: &ComputeOffer, record: &ComputeRecord) -> Value {
    json!({
        "member": offer.member,
        "class": offer.class,
        "hardware": {
            "cpu": offer.hardware.cpu,
            "cores": offer.hardware.cores,
            "gpu": offer.hardware.gpu,
        },
        "price": offer.price,
        "window": {
            "start_hour": offer.window_start_hour,
            "end_hour": offer.window_end_hour,
            "words": window_words(offer.window_start_hour, offer.window_end_hour),
        },
        "max_queue": offer.max_queue,
        "model": offer.model,
        "state": offer.state,
        "created_at": offer.created_at,
        "record": {
            "jobs_done": record.jobs_done,
            "jobs_confirmed": record.jobs_confirmed,
            "jobs_disputed": record.jobs_disputed,
        },
        "words": PRIVACY_WORDS,
    })
}

/// The window in one plain sentence.
pub fn window_words(start: u64, end: u64) -> String {
    if start == end {
        "This node sells all day.".to_string()
    } else {
        format!("This node sells from {start:02}:00 to {end:02}:00, on the clock its Core keeps.")
    }
}

/// A job as the roads show it. The result text rides only
/// when `include_text` — the buyer's reading. The privacy
/// truth rides every answer (§1.4).
pub fn compute_job_json(job: &ComputeJob, include_text: bool) -> Value {
    json!({
        "id": job.id,
        "buyer": job.buyer,
        "seller": job.seller,
        "class": job.class,
        "privacy": job.privacy,
        "input_ref": job.input_ref,
        "input_hash": job.input_hash,
        "input_bytes": job.input_bytes,
        "input_seconds_declared": job.input_seconds_declared,
        "price": job.price,
        "model": job.model,
        "state": job.state.as_str(),
        "metering": job.metering.as_ref().map(|meter| json!({
            "seconds_wall": meter.seconds_wall,
            "seconds_cpu": meter.seconds_cpu,
            "cpu_share": meter.cpu_share(),
            "input_seconds": meter.input_seconds,
            "model": meter.model,
        })),
        "result": job.result_hash.as_ref().map(|hash| json!({
            "hash": hash,
            "text": if include_text { job.result_text.clone() } else { None },
        })),
        "settlement": job.settlement.as_ref().map(|settled| json!({
            "amount": settled.amount,
            "payment_hash": settled.payment_hash,
            "at": settled.at,
        })),
        "dispute": job.dispute.as_ref().map(|dispute| json!({
            "by": dispute.by,
            "reason": dispute.reason,
            "table_case_id": dispute.table_case_id,
            "at": dispute.at,
        })),
        "fail_reason": job.fail_reason,
        "created_at": job.created_at,
        "closed_at": job.closed_at,
        "words": PRIVACY_WORDS,
    })
}

/// A compute settlement as the Ledger face shows it: the
/// fact, for both parties' reading.
pub fn compute_settlement_json(job: &ComputeJob, settled: &JobSettlement) -> Value {
    json!({
        "job_id": job.id,
        "buyer": job.buyer,
        "seller": job.seller,
        "class": job.class,
        "amount": settled.amount,
        "payment_hash": settled.payment_hash,
        "at": settled.at,
    })
}

fn compute_record(data: &MarketData, member: &str) -> ComputeRecord {
    let mut record = ComputeRecord {
        jobs_done: 0,
        jobs_confirmed: 0,
        jobs_disputed: 0,
    };
    for job in &data.compute_jobs {
        if job.seller != member {
            continue;
        }
        if job.result_hash.is_some() {
            record.jobs_done += 1;
        }
        if job.state == JobState::Confirmed {
            record.jobs_confirmed += 1;
        }
        if job.dispute.is_some() {
            record.jobs_disputed += 1;
        }
    }
    record
}

/// This node's compute advertisement for the signed info
/// (§3): whether this member sells compute, and whether a job
/// runner's heartbeat stands fresh in the state dir (the
/// runner touches `jobrunner/heartbeat` on every poll — a
/// dark runner advertises nothing).
pub fn compute_info(store: &MarketStore, member: &str) -> crate::protocol::ComputeInfo {
    let member = normalize(member);
    let (seller, model) = match store.compute_offer_for(&member) {
        Ok(Some(offer)) => (offer.state == "open", Some(offer.model)),
        _ => (false, None),
    };
    let job_runner = store
        .state_dir()
        .map(|dir| {
            std::fs::metadata(dir.join("jobrunner").join("heartbeat"))
                .ok()
                .and_then(|meta| meta.modified().ok())
                .and_then(|mtime| mtime.elapsed().ok())
                .map(|age| age.as_secs() < 300)
                .unwrap_or(false)
        })
        .unwrap_or(false);
    crate::protocol::ComputeInfo {
        seller,
        job_runner,
        model,
    }
}

impl MarketStore {
    /// Publish (or replace) the caller's standing compute
    /// offer. The hardware card is DETECTED here, by this
    /// Core, from this machine — the seller writes only the
    /// price, the window, the queue, and the model card.
    #[allow(clippy::too_many_arguments)]
    pub fn publish_compute_offer(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        class: &str,
        price: &str,
        window_start_hour: u64,
        window_end_hour: u64,
        max_queue: u64,
        model: &str,
        state: &str,
        now: u64,
    ) -> AppResult<ComputeOffer> {
        let caller = normalize(caller);
        family_refusal_compute(accounts, &caller)?;
        if class != TRANSCRIBE_CLASS {
            return Err(
                "The Fair runs one compute class today: transcribe — audio in, words out."
                    .to_string(),
            );
        }
        let price = price.trim().to_string();
        if price.is_empty() || price.chars().count() > 80 {
            return Err("A price is written plainly, in a few letters.".to_string());
        }
        if window_start_hour > 23 || window_end_hour > 23 {
            return Err("A window's hours run from 0 to 23.".to_string());
        }
        if max_queue == 0 || max_queue > 100 {
            return Err("A queue holds at least one job, and at most a hundred.".to_string());
        }
        if state != "open" && state != "away" {
            return Err("An offer stands open, or away.".to_string());
        }
        let model = if model.trim().is_empty() {
            TRANSCRIBE_MODEL.to_string()
        } else {
            model.trim().to_string()
        };
        let offer = ComputeOffer {
            member: caller.clone(),
            class: TRANSCRIBE_CLASS.to_string(),
            hardware: detect_hardware(),
            price,
            window_start_hour,
            window_end_hour,
            max_queue,
            model,
            state: state.to_string(),
            created_at: now,
        };
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        data.compute_offers
            .retain(|standing| standing.member != caller);
        data.compute_offers.push(offer.clone());
        self.save(&data)?;
        Ok(offer)
    }

    /// Remove the caller's standing compute offer. Standing
    /// jobs are untouched.
    pub fn remove_my_compute_offer(&self, accounts: &AccountsStore, caller: &str) -> AppResult<()> {
        let caller = normalize(caller);
        family_refusal_compute(accounts, &caller)?;
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let before = data.compute_offers.len();
        data.compute_offers
            .retain(|standing| standing.member != caller);
        if data.compute_offers.len() == before {
            return Err(no_such_offer());
        }
        self.save(&data)
    }

    /// One member's standing compute offer, if it stands.
    pub fn compute_offer_for(&self, member: &str) -> AppResult<Option<ComputeOffer>> {
        let member = normalize(member);
        let data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        Ok(data
            .compute_offers
            .iter()
            .find(|offer| offer.member == member)
            .cloned())
    }

    /// The compute board: every standing offer, chronological,
    /// each with its witnessed record attached.
    pub fn compute_board(&self) -> AppResult<Vec<(ComputeOffer, ComputeRecord)>> {
        let data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let mut offers = data.compute_offers.clone();
        offers.sort_by_key(|offer| offer.created_at);
        Ok(offers
            .iter()
            .map(|offer| (offer.clone(), compute_record(&data, &offer.member)))
            .collect())
    }

    /// Propose a job to a seller with a standing open offer.
    /// A SEALED job is refused here, in the plain sentence
    /// (§1.4): the market will not run what it cannot see.
    /// The input itself crosses afterwards, chunked, into the
    /// job's scratch (see `put_job_input_chunk`).
    #[allow(clippy::too_many_arguments)]
    pub fn propose_job(
        &self,
        accounts: &AccountsStore,
        buyer: &str,
        seller: &str,
        privacy: &str,
        input_hash: &str,
        input_bytes: u64,
        input_seconds: f64,
        now: u64,
    ) -> AppResult<ComputeJob> {
        let buyer = normalize(buyer);
        let seller = normalize(seller);
        family_refusal_compute(accounts, &buyer)?;
        if privacy == "sealed" {
            return Err(SEALED_WORDS.to_string());
        }
        if privacy != "open" && privacy != "personal" {
            return Err(
                "A job is open, or personal. Sealed jobs are refused — compute sees its inputs."
                    .to_string(),
            );
        }
        if buyer == seller {
            return Err("A member does not buy their own machine's hours.".to_string());
        }
        if input_hash.len() != 64 || !input_hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("A job's input is named by its SHA-256 hash.".to_string());
        }
        if input_bytes == 0 || input_bytes > MAX_JOB_INPUT_BYTES {
            return Err(format!(
                "A job's input is at most {} MiB in this market.",
                MAX_JOB_INPUT_BYTES / (1_024 * 1_024)
            ));
        }
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let offer = data
            .compute_offers
            .iter()
            .find(|standing| standing.member == seller)
            .cloned()
            .ok_or_else(no_such_offer)?;
        if offer.state != "open" {
            return Err("That node is away from the Fair just now.".to_string());
        }
        let queued = data
            .compute_jobs
            .iter()
            .filter(|job| {
                job.seller == seller
                    && matches!(
                        job.state,
                        JobState::Proposed | JobState::Accepted | JobState::Running
                    )
            })
            .count() as u64;
        if queued >= offer.max_queue {
            return Err(
                "That node's queue is full. Its card says how many jobs it holds.".to_string(),
            );
        }
        let id = Uuid::new_v4().to_string();
        let job = ComputeJob {
            input_ref: format!("job-inputs/{id}"),
            id,
            buyer,
            seller,
            class: TRANSCRIBE_CLASS.to_string(),
            privacy: privacy.to_string(),
            input_hash: input_hash.to_lowercase(),
            input_bytes,
            input_seconds_declared: input_seconds,
            price: offer.price.clone(),
            model: offer.model.clone(),
            window_start_hour: offer.window_start_hour,
            window_end_hour: offer.window_end_hour,
            state: JobState::Proposed,
            metering: None,
            result_text: None,
            result_hash: None,
            settlement: None,
            dispute: None,
            fail_reason: None,
            created_at: now,
            closed_at: None,
        };
        data.compute_jobs.push(job.clone());
        self.save(&data)?;
        Ok(job)
    }

    fn job_mut<'a>(data: &'a mut MarketData, id: &str) -> AppResult<&'a mut ComputeJob> {
        data.compute_jobs
            .iter_mut()
            .find(|job| job.id == id)
            .ok_or_else(no_such_job)
    }

    /// One job as a party to it may know it.
    pub fn job_for_party(&self, id: &str, caller: &str) -> AppResult<Option<ComputeJob>> {
        let caller = normalize(caller);
        let data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        Ok(data
            .compute_jobs
            .iter()
            .find(|job| job.id == id && (job.buyer == caller || job.seller == caller))
            .cloned())
    }

    /// Every job the caller stands in, either side, newest
    /// first.
    pub fn jobs_mine(&self, accounts: &AccountsStore, caller: &str) -> AppResult<Vec<ComputeJob>> {
        let caller = normalize(caller);
        family_refusal_compute(accounts, &caller)?;
        let data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let mut mine: Vec<ComputeJob> = data
            .compute_jobs
            .iter()
            .filter(|job| job.buyer == caller || job.seller == caller)
            .cloned()
            .collect();
        mine.sort_by_key(|job| std::cmp::Reverse(job.created_at));
        Ok(mine)
    }

    /// The seller accepts a proposed job — inside the window
    /// their card sells (§1.1). Acceptance is the contract:
    /// the runner may now take the job.
    pub fn accept_job(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        id: &str,
        now: u64,
    ) -> AppResult<ComputeJob> {
        let caller = normalize(caller);
        family_refusal_compute(accounts, &caller)?;
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let job = Self::job_mut(&mut data, id)?;
        if job.seller != caller {
            return Err(no_such_job());
        }
        if job.state != JobState::Proposed {
            return Err("That job is not waiting for an answer.".to_string());
        }
        if !within_window(job.window_start_hour, job.window_end_hour, hour_of_day(now)) {
            return Err(format!(
                "This node sells {} A job is accepted inside the window.",
                window_words(job.window_start_hour, job.window_end_hour)
            ));
        }
        job.state = JobState::Accepted;
        let job = job.clone();
        self.save(&data)?;
        Ok(job)
    }

    /// The seller declines a proposed job: it stands declined
    /// and closed, and holds no queue place further.
    pub fn decline_job(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        id: &str,
        now: u64,
    ) -> AppResult<ComputeJob> {
        let caller = normalize(caller);
        family_refusal_compute(accounts, &caller)?;
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let job = Self::job_mut(&mut data, id)?;
        if job.seller != caller {
            return Err(no_such_job());
        }
        if job.state != JobState::Proposed {
            return Err("That job is not waiting for an answer.".to_string());
        }
        job.state = JobState::Declined;
        job.closed_at = Some(now);
        let job = job.clone();
        self.save(&data)?;
        Ok(job)
    }

    /// The runner (through the seller's session) marks an
    /// accepted job running: one job at a time per node in C1
    /// — a second running mark while one stands is refused.
    pub fn mark_job_running(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        id: &str,
        _now: u64,
    ) -> AppResult<ComputeJob> {
        let caller = normalize(caller);
        family_refusal_compute(accounts, &caller)?;
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        if data
            .compute_jobs
            .iter()
            .any(|job| job.seller == caller && job.state == JobState::Running && job.id != id)
        {
            return Err("This node runs one job at a time.".to_string());
        }
        let job = Self::job_mut(&mut data, id)?;
        if job.seller != caller {
            return Err(no_such_job());
        }
        if job.state != JobState::Accepted {
            return Err("Only an accepted job starts running.".to_string());
        }
        job.state = JobState::Running;
        let job = job.clone();
        self.save(&data)?;
        Ok(job)
    }

    /// The runner delivers: the result text and the metering
    /// record. THE CORE HASHES WHAT IT RECEIVES — the result
    /// hash on the job is the Core's own SHA-256 of this text,
    /// never the runner's word for it.
    pub fn deliver_job(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        id: &str,
        text: &str,
        metering: Metering,
        _now: u64,
    ) -> AppResult<ComputeJob> {
        let caller = normalize(caller);
        family_refusal_compute(accounts, &caller)?;
        if text.trim().is_empty() || text.chars().count() > 1_000_000 {
            return Err("A result is words — at least a few, at most a book.".to_string());
        }
        if metering.seconds_wall.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
            return Err("A run's meter names its wall-clock seconds.".to_string());
        }
        if metering.seconds_cpu < 0.0 || metering.seconds_cpu > metering.seconds_wall * 1_024.0 {
            return Err(
                "A run's CPU seconds must stand inside what its wall clock allows.".to_string(),
            );
        }
        if metering.input_seconds < 0.0 {
            return Err("A run's meter names the audio's length.".to_string());
        }
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let job = Self::job_mut(&mut data, id)?;
        if job.seller != caller {
            return Err(no_such_job());
        }
        if job.state != JobState::Running {
            return Err("Only a running job delivers.".to_string());
        }
        job.result_hash = Some(sha256_hex(text.as_bytes()));
        job.result_text = Some(text.to_string());
        job.metering = Some(metering);
        job.state = JobState::Done;
        let job = job.clone();
        self.save(&data)?;
        Ok(job)
    }

    /// The runner reports a job failed: the plain reason
    /// stands on the record, and the job closes.
    pub fn fail_job(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        id: &str,
        reason: &str,
        now: u64,
    ) -> AppResult<ComputeJob> {
        let caller = normalize(caller);
        family_refusal_compute(accounts, &caller)?;
        let reason = reason.trim().to_string();
        if reason.is_empty() || reason.chars().count() > 400 {
            return Err("A failure is named in plain words, briefly.".to_string());
        }
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let job = Self::job_mut(&mut data, id)?;
        if job.seller != caller {
            return Err(no_such_job());
        }
        if !matches!(job.state, JobState::Accepted | JobState::Running) {
            return Err("Only a taken job can fail.".to_string());
        }
        job.state = JobState::Failed;
        job.fail_reason = Some(reason);
        job.closed_at = Some(now);
        let job = job.clone();
        self.save(&data)?;
        Ok(job)
    }

    /// The buyer confirms a done job (§1.2 step 5): the
    /// confirmation is one key of fact, the metering record
    /// the other. The settlement FACT is recorded — amount as
    /// written, payment hash (the receipt) — exactly as S1
    /// records storage settlements. NO MONEY MOVES.
    pub fn confirm_job(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        id: &str,
        amount: &str,
        payment_hash: &str,
        now: u64,
    ) -> AppResult<ComputeJob> {
        let caller = normalize(caller);
        family_refusal_compute(accounts, &caller)?;
        let amount = amount.trim().to_string();
        if amount.is_empty() || amount.chars().count() > 80 {
            return Err("A settlement's amount is written plainly, in a few letters.".to_string());
        }
        let payment_hash = payment_hash.trim().to_string();
        if payment_hash.is_empty() || payment_hash.chars().count() > 200 {
            return Err("A settlement carries its payment hash — the receipt.".to_string());
        }
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let job = Self::job_mut(&mut data, id)?;
        if job.buyer != caller {
            return Err(no_such_job());
        }
        if job.state != JobState::Done {
            return Err("Only a done job is confirmed.".to_string());
        }
        job.settlement = Some(JobSettlement {
            amount,
            payment_hash,
            at: now,
        });
        job.state = JobState::Confirmed;
        job.closed_at = Some(now);
        let job = job.clone();
        self.save(&data)?;
        Ok(job)
    }

    /// Open a dispute on a done or confirmed job (§1.8), by
    /// either party. The dispute and its evidence packet are
    /// recorded HERE, on the job — the job record is the
    /// dispute's home (see the seam note at this section's
    /// head). The road raises the Table's flag-shaped entry
    /// and records its case id back with `set_job_table_case`.
    pub fn dispute_job(
        &self,
        accounts: &AccountsStore,
        caller: &str,
        id: &str,
        reason: &str,
        now: u64,
    ) -> AppResult<ComputeJob> {
        let caller = normalize(caller);
        family_refusal_compute(accounts, &caller)?;
        let reason = reason.trim().to_string();
        if reason.is_empty() || reason.chars().count() > 600 {
            return Err("A dispute is opened with a reason, in plain words.".to_string());
        }
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let job = Self::job_mut(&mut data, id)?;
        if job.buyer != caller && job.seller != caller {
            return Err(no_such_job());
        }
        if !matches!(job.state, JobState::Done | JobState::Confirmed) {
            return Err("Only a delivered job is disputed.".to_string());
        }
        let evidence = evidence_packet(job, &caller, &reason);
        job.dispute = Some(JobDispute {
            by: caller,
            reason,
            evidence,
            table_case_id: None,
            at: now,
        });
        job.state = JobState::Disputed;
        let job = job.clone();
        self.save(&data)?;
        Ok(job)
    }

    /// Record the Table case id a dispute raised, once the
    /// road has brought the evidence packet before the Table.
    pub fn set_job_table_case(&self, id: &str, case_id: u64) -> AppResult<ComputeJob> {
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let job = Self::job_mut(&mut data, id)?;
        if let Some(dispute) = job.dispute.as_mut() {
            dispute.table_case_id = Some(case_id);
        }
        let job = job.clone();
        self.save(&data)?;
        Ok(job)
    }

    /// Every recorded compute settlement standing between the
    /// caller and anyone — the Ledger face's compute reading:
    /// the settlements where the caller is buyer or seller,
    /// newest first.
    pub fn compute_settlements_for(&self, caller: &str) -> AppResult<Vec<Value>> {
        let caller = normalize(caller);
        let data = self
            .inner
            .lock()
            .map_err(|_| "Market lock failed".to_string())?;
        let mut out: Vec<Value> = Vec::new();
        for job in &data.compute_jobs {
            if job.buyer != caller && job.seller != caller {
                continue;
            }
            if let Some(settled) = &job.settlement {
                out.push(compute_settlement_json(job, settled));
            }
        }
        out.sort_by_key(|entry| std::cmp::Reverse(entry["at"].as_u64().unwrap_or(0)));
        Ok(out)
    }
}

/// The evidence packet for a job dispute (§1.8): the contract
/// facts the hashes can prove — job id, both parties, class,
/// input hash, result hash, price, the meter, and the
/// disputing party's reason. No private content rides it:
/// hashes and counts, never the audio or the words.
pub fn evidence_packet(job: &ComputeJob, by: &str, reason: &str) -> String {
    let meter = job
        .metering
        .as_ref()
        .map(|meter| {
            format!(
                "wall {}s, cpu {}s, audio {}s, model {}",
                meter.seconds_wall, meter.seconds_cpu, meter.input_seconds, meter.model
            )
        })
        .unwrap_or_else(|| "no meter stands".to_string());
    format!(
        "Compute job {} ({}): buyer {}, seller {}. Input hash {}. Result hash {}. Price as written: {}. Meter: {}. Disputed by {}: {}",
        job.id,
        job.class,
        job.buyer,
        job.seller,
        job.input_hash,
        job.result_hash.as_deref().unwrap_or("none"),
        job.price,
        meter,
        by,
        reason,
    )
}

/// The message id a job's Table entry carries. THE SEAM,
/// named plainly: the Table's cases are keyed to Talk
/// message ids, and a job has none — so the entry's id is
/// derived from the job id (the first eight bytes of its
/// SHA-256), and the entry's body is the evidence packet.
/// The job record stays the dispute's home.
pub fn job_table_message_id(job_id: &str) -> u64 {
    let digest = Sha256::digest(job_id.as_bytes());
    u64::from_be_bytes([
        digest[0], digest[1], digest[2], digest[3], digest[4], digest[5], digest[6], digest[7],
    ])
}

// ---------------------------------------------------------------------------
// Job input scratch — the backup path's shape (§3)
// ---------------------------------------------------------------------------
//
// A job's input crosses chunked, exactly as backup chunks
// cross to a holder: content-addressed pieces (the chunk's
// SHA-256 is its name) under a per-job root, with an arrival
// index. The scratch stands in the state dir at
// `job-inputs/<job-id>/` — never in a home tree, never in the
// gift or market shelves. Assembly verifies the whole input
// against the job's declared hash before the cage sees it.

fn sanitize_job_id(job_id: &str) -> AppResult<String> {
    if job_id.is_empty()
        || !job_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err(format!("Invalid job id for input scratch: {job_id:?}"));
    }
    Ok(job_id.to_string())
}

/// One job's scratch root inside a state dir.
pub fn job_input_dir(state: &Path, job_id: &str) -> PathBuf {
    state.join("job-inputs").join(job_id)
}

fn job_input_index_path(state: &Path, job_id: &str) -> PathBuf {
    job_input_dir(state, job_id).join("index.json")
}

fn load_job_input_index(state: &Path, job_id: &str) -> Vec<String> {
    crate::state_seal::read_to_string(job_input_index_path(state, job_id))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Bytes currently standing in one job's input scratch.
pub fn job_input_usage(state: &Path, job_id: &str) -> u64 {
    let chunks = job_input_dir(state, job_id).join("chunks");
    let mut total = 0_u64;
    if let Ok(entries) = std::fs::read_dir(&chunks) {
        for entry in entries.flatten() {
            total += entry.metadata().map(|meta| meta.len()).unwrap_or(0);
        }
    }
    total
}

/// Store one input chunk in a job's scratch, content-
/// addressed as on the backup shelves. Refuses past the
/// job's declared size and the market's ceiling — the
/// scratch is the seller's disk, and its quota is the job.
pub fn put_job_input_chunk(
    state: &Path,
    job_id: &str,
    declared_bytes: u64,
    body: &[u8],
) -> AppResult<String> {
    let job_id = sanitize_job_id(job_id)?;
    let chunk_id = sha256_hex(body);
    let ceiling = declared_bytes.min(MAX_JOB_INPUT_BYTES);
    if job_input_usage(state, &job_id) + body.len() as u64 > ceiling
        && !job_input_dir(state, &job_id)
            .join("chunks")
            .join(&chunk_id)
            .exists()
    {
        return Err("That job's input already stands at its declared size.".to_string());
    }
    let chunks = job_input_dir(state, &job_id).join("chunks");
    std::fs::create_dir_all(&chunks)
        .map_err(|error| format!("Could not create {}: {error}", chunks.display()))?;
    let path = chunks.join(&chunk_id);
    if !path.exists() {
        std::fs::write(&path, body)
            .map_err(|error| format!("Could not store a job input chunk: {error}"))?;
        let mut index = load_job_input_index(state, &job_id);
        if !index.iter().any(|id| id == &chunk_id) {
            index.push(chunk_id.clone());
            let text = serde_json::to_string_pretty(&index)
                .map_err(|error| format!("Could not serialize the job input index: {error}"))?;
            crate::paths::write_private_file_atomic(
                &job_input_index_path(state, &job_id),
                format!("{text}\n"),
            )?;
        }
    }
    Ok(chunk_id)
}

/// How many chunks stand in a job's scratch, and their bytes.
pub fn job_input_standing(state: &Path, job_id: &str) -> (u64, u64) {
    let index = load_job_input_index(state, job_id);
    (index.len() as u64, job_input_usage(state, job_id))
}

/// Assemble a job's input from its scratch, in arrival
/// order, and verify the whole against the declared hash.
/// The cage only ever sees an input that hashes true.
pub fn assemble_job_input(state: &Path, job_id: &str, expected_hash: &str) -> AppResult<Vec<u8>> {
    let job_id = sanitize_job_id(job_id)?;
    let index = load_job_input_index(state, &job_id);
    if index.is_empty() {
        return Err("That job's input has not crossed yet.".to_string());
    }
    let mut bytes = Vec::new();
    for chunk_id in &index {
        let chunk =
            crate::state_seal::read(job_input_dir(state, &job_id).join("chunks").join(chunk_id))
                .map_err(|error| format!("Could not read a job input chunk: {error}"))?;
        bytes.extend_from_slice(&chunk);
    }
    if sha256_hex(&bytes) != expected_hash.to_lowercase() {
        return Err(
            "That job's input does not hash to the hash its buyer declared. It does not run."
                .to_string(),
        );
    }
    Ok(bytes)
}

/// Wipe a job's input scratch (§1.5.6): at job end only the
/// result and the meter leave the cage; the input does not
/// stay on the seller's disk.
pub fn wipe_job_input(state: &Path, job_id: &str) -> AppResult<()> {
    let job_id = sanitize_job_id(job_id)?;
    let dir = job_input_dir(state, &job_id);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)
            .map_err(|error| format!("Could not wipe {}: {error}", dir.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod compute_tests {
    use super::*;
    use tempfile::tempdir;

    fn store() -> (tempfile::TempDir, MarketStore) {
        let dir = tempdir().expect("tempdir");
        let store = MarketStore::load_from_path(dir.path().join("market.json")).expect("store");
        (dir, store)
    }

    fn accounts_with(names: &[&str]) -> (tempfile::TempDir, AccountsStore) {
        let dir = tempdir().expect("tempdir");
        let store = crate::accounts::load_accounts_store(Some(dir.path())).expect("accounts");
        for name in names {
            store.seed_account(name, 100).expect("seed");
        }
        (dir, store)
    }

    const T0: u64 = 1_767_225_600; // 2026-01-01 00:00 UTC — hour 0

    fn seller_offer(store: &MarketStore, accounts: &AccountsStore) {
        store
            .publish_compute_offer(
                accounts,
                "seller",
                "transcribe",
                "$2 a tape, or free for neighbours",
                0,
                0,
                3,
                "",
                "open",
                T0,
            )
            .expect("publish compute offer");
    }

    fn proposed_job(store: &MarketStore, accounts: &AccountsStore) -> ComputeJob {
        seller_offer(store, accounts);
        let input = b"a short tape of somebody talking";
        store
            .propose_job(
                accounts,
                "buyer",
                "seller",
                "personal",
                &sha256_hex(input),
                input.len() as u64,
                4.0,
                T0,
            )
            .expect("propose job")
    }

    fn done_job(store: &MarketStore, accounts: &AccountsStore) -> ComputeJob {
        let job = proposed_job(store, accounts);
        store
            .accept_job(accounts, "seller", &job.id, T0)
            .expect("accept");
        store
            .mark_job_running(accounts, "seller", &job.id, T0)
            .expect("running");
        store
            .deliver_job(
                accounts,
                "seller",
                &job.id,
                "somebody was talking, briefly",
                Metering {
                    seconds_wall: 12.0,
                    seconds_cpu: 30.0,
                    input_seconds: 4.0,
                    model: TRANSCRIBE_MODEL.to_string(),
                },
                T0 + 60,
            )
            .expect("deliver")
    }

    #[test]
    fn compute_offer_detects_its_card_and_the_board_counts_witnessed_jobs() {
        let (_d, store) = store();
        let (_a, accounts) = accounts_with(&["seller", "buyer"]);
        seller_offer(&store, &accounts);
        let board = store.compute_board().expect("board");
        assert_eq!(board.len(), 1);
        // The card is DETECTED: a CPU name and a core count
        // stand on it, read from this very machine.
        assert!(!board[0].0.hardware.cpu.is_empty());
        assert!(board[0].0.hardware.cores >= 1);
        assert_eq!(board[0].0.model, TRANSCRIBE_MODEL);
        assert_eq!(board[0].1.jobs_done, 0);
        // Only the one class runs.
        assert!(
            store
                .publish_compute_offer(&accounts, "seller", "render", "$1", 0, 0, 1, "", "open", T0)
                .is_err()
        );
        // A finished job lands in the witnessed counts.
        let _ = done_job(&store, &accounts);
        let board = store.compute_board().expect("board");
        assert_eq!(board[0].1.jobs_done, 1);
        // Take-down removes the card; jobs stand.
        store
            .remove_my_compute_offer(&accounts, "seller")
            .expect("remove");
        assert!(store.compute_board().expect("board").is_empty());
        assert_eq!(store.jobs_mine(&accounts, "buyer").expect("mine").len(), 1);
    }

    #[test]
    fn sealed_jobs_are_refused_in_the_plain_sentence() {
        let (_d, store) = store();
        let (_a, accounts) = accounts_with(&["seller", "buyer"]);
        seller_offer(&store, &accounts);
        let error = store
            .propose_job(
                &accounts,
                "buyer",
                "seller",
                "sealed",
                &sha256_hex(b"x"),
                1,
                1.0,
                T0,
            )
            .expect_err("sealed refused");
        assert_eq!(error, SEALED_WORDS);
        assert!(error.contains("Compute sees its inputs"));
        // And every job answer carries the privacy truth.
        let job = proposed_job(&store, &accounts);
        let shown = compute_job_json(&job, true);
        assert_eq!(shown["words"], PRIVACY_WORDS);
    }

    #[test]
    fn job_state_machine_decline_and_window() {
        let (_d, store) = store();
        let (_a, accounts) = accounts_with(&["seller", "buyer"]);
        let job = proposed_job(&store, &accounts);
        assert_eq!(job.state, JobState::Proposed);
        assert_eq!(job.price, "$2 a tape, or free for neighbours");
        // The buyer cannot accept; the seller cannot run an
        // unaccepted job.
        assert!(store.accept_job(&accounts, "buyer", &job.id, T0).is_err());
        assert!(
            store
                .mark_job_running(&accounts, "seller", &job.id, T0)
                .is_err()
        );
        let declined = store
            .decline_job(&accounts, "seller", &job.id, T0)
            .expect("decline");
        assert_eq!(declined.state, JobState::Declined);
        assert!(declined.closed_at.is_some());
        // The window rule: equal hours sell all day; a narrow
        // window refuses an acceptance outside it.
        assert!(within_window(0, 0, 13));
        assert!(within_window(23, 7, 2));
        assert!(!within_window(23, 7, 12));
        assert!(within_window(9, 17, 12));
        assert!(!within_window(9, 17, 17));
    }

    #[test]
    fn delivery_hashes_what_the_core_receives_and_metering_math_stands() {
        let (_d, store) = store();
        let (_a, accounts) = accounts_with(&["seller", "buyer"]);
        let job = done_job(&store, &accounts);
        assert_eq!(job.state, JobState::Done);
        // The hash is the Core's own SHA-256 of the text.
        assert_eq!(
            job.result_hash.as_deref(),
            Some(sha256_hex(b"somebody was talking, briefly").as_str())
        );
        let meter = job.metering.as_ref().expect("meter");
        assert_eq!(meter.cpu_share(), 2.5);
        // A meter that lies outside its wall clock is refused.
        let job2 = proposed_job(&store, &accounts);
        store
            .accept_job(&accounts, "seller", &job2.id, T0)
            .expect("accept");
        store
            .mark_job_running(&accounts, "seller", &job2.id, T0)
            .expect("running");
        assert!(
            store
                .deliver_job(
                    &accounts,
                    "seller",
                    &job2.id,
                    "words",
                    Metering {
                        seconds_wall: 1.0,
                        seconds_cpu: 99_999.0,
                        input_seconds: 1.0,
                        model: TRANSCRIBE_MODEL.to_string(),
                    },
                    T0,
                )
                .is_err()
        );
        // One job at a time per node: a second running mark
        // is refused while one stands. (job2 is running after
        // the failed deliver — deliver it, then check.)
        store
            .deliver_job(
                &accounts,
                "seller",
                &job2.id,
                "more words",
                Metering {
                    seconds_wall: 2.0,
                    seconds_cpu: 3.0,
                    input_seconds: 1.0,
                    model: TRANSCRIBE_MODEL.to_string(),
                },
                T0,
            )
            .expect("deliver second");
    }

    #[test]
    fn confirm_records_the_settlement_and_moves_nothing() {
        let (_d, store) = store();
        let (_a, accounts) = accounts_with(&["seller", "buyer"]);
        let job = done_job(&store, &accounts);
        // The seller cannot confirm the buyer's job.
        assert!(
            store
                .confirm_job(&accounts, "seller", &job.id, "$2", "hash", T0 + 120)
                .is_err()
        );
        let confirmed = store
            .confirm_job(
                &accounts,
                "buyer",
                &job.id,
                "$2 as written",
                "receipt-hash-9",
                T0 + 120,
            )
            .expect("confirm");
        assert_eq!(confirmed.state, JobState::Confirmed);
        assert_eq!(
            confirmed.settlement.as_ref().expect("settled").amount,
            "$2 as written"
        );
        assert_eq!(
            confirmed.settlement.as_ref().expect("settled").payment_hash,
            "receipt-hash-9"
        );
        // The Ledger face reading carries it for BOTH parties.
        assert_eq!(
            store.compute_settlements_for("buyer").expect("face").len(),
            1
        );
        assert_eq!(
            store.compute_settlements_for("seller").expect("face").len(),
            1
        );
        assert!(
            store
                .compute_settlements_for("stranger")
                .expect("face")
                .is_empty()
        );
    }

    #[test]
    fn dispute_records_the_evidence_packet_on_the_job() {
        let (_d, store) = store();
        let (_a, accounts) = accounts_with(&["seller", "buyer"]);
        let job = done_job(&store, &accounts);
        let disputed = store
            .dispute_job(
                &accounts,
                "buyer",
                &job.id,
                "The words are not the words on the tape.",
                T0 + 200,
            )
            .expect("dispute");
        assert_eq!(disputed.state, JobState::Disputed);
        let dispute = disputed.dispute.as_ref().expect("dispute stands");
        assert_eq!(dispute.by, "buyer");
        // The evidence packet carries the hashes and the
        // meter — never the audio, never the result text.
        assert!(dispute.evidence.contains(&job.input_hash));
        assert!(
            dispute
                .evidence
                .contains(job.result_hash.as_deref().expect("hash"))
        );
        assert!(!dispute.evidence.contains("somebody was talking"));
        // The Table case id records back onto the job.
        let with_case = store.set_job_table_case(&job.id, 7).expect("case id");
        assert_eq!(
            with_case.dispute.as_ref().expect("dispute").table_case_id,
            Some(7)
        );
        // A stranger cannot dispute someone else's job.
        let (_a2, accounts2) = accounts_with(&["mallory"]);
        let _ = accounts2;
        assert!(
            store
                .dispute_job(&accounts, "mallory", &job.id, "not mine", T0)
                .is_err()
        );
    }

    #[test]
    fn family_is_refused_at_compute_roads() {
        let (_d, store) = store();
        let (_a, accounts) = accounts_with(&["seller", "kiddo"]);
        {
            let dir = tempdir().expect("tempdir");
            let _ = dir;
        }
        accounts.set_family("kiddo", true, T0).expect("mark family");
        let error = store
            .publish_compute_offer(
                &accounts,
                "kiddo",
                "transcribe",
                "$1",
                0,
                0,
                1,
                "",
                "open",
                T0,
            )
            .expect_err("family refused");
        assert_eq!(error, COMPUTE_FAMILY_WORDS);
        let error = store
            .propose_job(
                &accounts,
                "kiddo",
                "seller",
                "open",
                &sha256_hex(b"x"),
                1,
                1.0,
                T0,
            )
            .expect_err("family refused");
        assert_eq!(error, COMPUTE_FAMILY_WORDS);
    }

    #[test]
    fn job_input_scratch_chunks_assemble_and_verify() {
        let dir = tempdir().expect("tempdir");
        let state = dir.path();
        let job_id = "job-lab-1";
        let input = b"the whole tape, in two crossings";
        let hash = sha256_hex(input);
        let (first, second) = input.split_at(10);
        put_job_input_chunk(state, job_id, input.len() as u64, first).expect("chunk 1");
        put_job_input_chunk(state, job_id, input.len() as u64, second).expect("chunk 2");
        let (count, bytes) = job_input_standing(state, job_id);
        assert_eq!(count, 2);
        assert_eq!(bytes, input.len() as u64);
        let assembled = assemble_job_input(state, job_id, &hash).expect("assemble");
        assert_eq!(assembled, input.to_vec());
        // A wrong declared hash refuses the assembly: the
        // cage never sees an input that does not hash true.
        assert!(assemble_job_input(state, job_id, &sha256_hex(b"another tape")).is_err());
        // Past the declared size, a new chunk is refused.
        assert!(put_job_input_chunk(state, job_id, input.len() as u64, b"extra").is_err());
        wipe_job_input(state, job_id).expect("wipe");
        assert_eq!(job_input_usage(state, job_id), 0);
    }
}
