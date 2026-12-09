//! THE LEDGER — the business's money face (MEETINGS-AND-WORK.md
//! §4.3, slice W3): invoices as payment requests with plain-
//! words memos, and the paid and unpaid standing as piles —
//! counts and lists, seen only by the people the money is
//! between. A member's own face is their invoices under their
//! own name; a house's face is its house's invoices, seen only
//! by its owner and hands.
//!
//! NO MONEY MOVES HERE. The Rail and the Bank stay unlit by the
//! founder's gating: an invoice records that money is owed, the
//! payer marks it paid when they say the money went, and the
//! issuer may mark it unpaid again — a dispute stands in the
//! open, with the last paid time kept in the record. A receipt
//! note may ride the paid mark: it is stored as plain words and
//! never interpreted.
//!
//! The kingdom's pot is NOT here. The Bank's face and a
//! business's money are different things (§4.3), and this
//! module never blends them: no pot, no treasury, and NO
//! Standing number — Standing is Benevolence's, minted only at
//! a witnessed close of help, and it does not stand in W3.
//!
//! The shop's orders face the owner in the Ledger answer too:
//! the roads read the (e) shops store and the keeper's own
//! listings count and stand them beside the piles (see
//! `routes::ledger`) — the shop keeping itself is not copied
//! into this file.
//!
//! Storage follows the work/papers idiom: the invoices rest in
//! `ledger.json` in the state dir (0600, tmp+rename through the
//! atomic private-file helper).

use crate::{
    accounts::AccountsStore,
    error::AppResult,
    houses::{HousesStore, is_house_member},
    paths::{state_dir, write_private_file_atomic},
    work::WorkStore,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const LEDGER_FILE: &str = "ledger.json";

/// The one plain sentence a family account is answered with on
/// every Ledger road (MEETINGS-AND-WORK §5: business rooms are
/// absent in the family version — no Ledger money face).
pub const FAMILY_WORDS: &str =
    "A family member cannot use the Ledger. The family version has no Ledger.";

pub const MEMO_MAX_CHARS: usize = 200;
pub const AMOUNT_MAX_CHARS: usize = 80;
pub const RECEIPT_MAX_CHARS: usize = 200;

/// Where an invoice stands: raised and unpaid, or marked paid
/// by the one who owed it.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum InvoiceState {
    Unpaid,
    Paid,
}

impl InvoiceState {
    pub fn as_str(&self) -> &'static str {
        match self {
            InvoiceState::Unpaid => "unpaid",
            InvoiceState::Paid => "paid",
        }
    }
}

/// One invoice. `house` is the house it was raised under, or
/// null when it was raised under the issuer's own name.
/// `post_id` names the Work Board post it came from, when it
/// came from one. `was_paid_at` keeps the last paid time after
/// an issuer marks the invoice unpaid again — the dispute
/// stands in the open, and the history is not wiped.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Invoice {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub house: Option<String>,
    pub issuer: String,
    pub payer: String,
    pub memo: String,
    #[serde(default)]
    pub amount: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_id: Option<String>,
    pub state: InvoiceState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was_paid_at: Option<u64>,
    pub created_at: u64,
}

/// An invoice as the roads show it.
pub fn invoice_json(invoice: &Invoice) -> Value {
    json!({
        "id": invoice.id,
        "house": invoice.house,
        "issuer": invoice.issuer,
        "payer": invoice.payer,
        "memo": invoice.memo,
        "amount": invoice.amount,
        "post_id": invoice.post_id,
        "state": invoice.state.as_str(),
        "paid_by": invoice.paid_by,
        "paid_at": invoice.paid_at,
        "receipt_ref": invoice.receipt_ref,
        "was_paid_at": invoice.was_paid_at,
        "created_at": invoice.created_at,
    })
}

/// One money face, in piles: the invoices the seat issued and
/// the invoices the seat owes, each split paid and unpaid. The
/// counts are the lists' own lengths — the piles and the lists
/// are the same numbers for everyone who may see them (§4.3).
#[derive(Debug, Default)]
pub struct LedgerFace {
    pub issued_unpaid: Vec<Invoice>,
    pub issued_paid: Vec<Invoice>,
    pub owed_unpaid: Vec<Invoice>,
    pub owed_paid: Vec<Invoice>,
}

/// A face as the roads show it: the four lists and their piles.
pub fn face_json(face: &LedgerFace) -> Value {
    let list = |invoices: &Vec<Invoice>| -> Value {
        Value::Array(invoices.iter().map(invoice_json).collect())
    };
    json!({
        "issued_unpaid": list(&face.issued_unpaid),
        "issued_paid": list(&face.issued_paid),
        "owed_unpaid": list(&face.owed_unpaid),
        "owed_paid": list(&face.owed_paid),
        "piles": {
            "issued_unpaid": face.issued_unpaid.len(),
            "issued_paid": face.issued_paid.len(),
            "owed_unpaid": face.owed_unpaid.len(),
            "owed_paid": face.owed_paid.len(),
        },
    })
}

#[derive(Default, Deserialize, Serialize)]
struct LedgerData {
    #[serde(default)]
    invoices: Vec<Invoice>,
}

/// File-backed store for the Ledger: one snapshot file.
pub struct LedgerStore {
    path: PathBuf,
    inner: Mutex<LedgerData>,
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

fn no_such_invoice() -> String {
    "No such invoice.".to_string()
}

fn no_such_house() -> String {
    "No such house.".to_string()
}

pub fn load_ledger_store(base_dir: Option<&Path>) -> AppResult<LedgerStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    LedgerStore::load_from_path(dir.join(LEDGER_FILE))
}

impl LedgerStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data: LedgerData = if path.exists() {
            let bytes = std::fs::read(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not parse the ledger store: {error}"))?
        } else {
            LedgerData::default()
        };
        Ok(Self {
            path,
            inner: Mutex::new(data),
        })
    }

    fn save(&self, data: &LedgerData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|error| format!("Could not serialize the ledger store: {error}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }

    /// Raise an invoice. The payer must stand in this house's
    /// kingdom. Under a house's name, only its owner and hands
    /// raise — anyone else learns nothing (the no-oracle
    /// answer). A post named as the invoice's source must stand
    /// on the Work Board. No money moves: the invoice records
    /// that money is owed.
    #[allow(clippy::too_many_arguments)]
    pub fn create_invoice(
        &self,
        accounts: &AccountsStore,
        houses: &HousesStore,
        work: &WorkStore,
        caller: &str,
        house_id: Option<&str>,
        payer: &str,
        memo: &str,
        amount: &str,
        post_id: Option<&str>,
        now: u64,
    ) -> AppResult<Invoice> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let payer = normalize(payer);
        if payer == caller {
            return Err("You cannot raise an invoice to yourself.".to_string());
        }
        if !accounts.member_exists(&payer) {
            return Err(format!("No member named '{payer}' stands in this house."));
        }
        let memo = memo.trim().to_string();
        if memo.is_empty() || memo.chars().count() > MEMO_MAX_CHARS {
            return Err("An invoice's memo is 1 to 200 letters.".to_string());
        }
        let amount = amount.trim().to_string();
        if amount.chars().count() > AMOUNT_MAX_CHARS {
            return Err("An amount is at most 80 letters.".to_string());
        }
        let house = match house_id {
            None => None,
            Some(id) => {
                let house = houses
                    .house(id)?
                    .filter(|house| is_house_member(house, &caller))
                    .ok_or_else(no_such_house)?;
                Some(house.id)
            }
        };
        let post_id = match post_id {
            None => None,
            Some(id) => {
                if work.post_by_id(id)?.is_none() {
                    return Err("No such work post.".to_string());
                }
                Some(id.to_string())
            }
        };
        let invoice = Invoice {
            id: Uuid::new_v4().to_string(),
            house,
            issuer: caller,
            payer,
            memo,
            amount,
            post_id,
            state: InvoiceState::Unpaid,
            paid_by: None,
            paid_at: None,
            receipt_ref: None,
            was_paid_at: None,
            created_at: now,
        };
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Ledger lock failed".to_string())?;
        data.invoices.push(invoice.clone());
        self.save(&data)?;
        Ok(invoice)
    }

    /// The caller's money face. Without a house: the invoices
    /// under their own name — the ones they issued, and the ones
    /// they owe. With a house: that house's face, and only its
    /// owner and hands may see it (anyone else gets the
    /// no-oracle answer). A house's face stands from the house's
    /// seat: every invoice under its name is one its own people
    /// issued, and the owed piles are the house invoices whose
    /// payer is one of the house's own people.
    pub fn face(
        &self,
        accounts: &AccountsStore,
        houses: &HousesStore,
        caller: &str,
        house_id: Option<&str>,
    ) -> AppResult<LedgerFace> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let data = self
            .inner
            .lock()
            .map_err(|_| "Ledger lock failed".to_string())?;
        let mut face = LedgerFace::default();
        let mut push = |invoice: &Invoice, issued: bool, owed: bool| {
            if issued {
                match invoice.state {
                    InvoiceState::Unpaid => face.issued_unpaid.push(invoice.clone()),
                    InvoiceState::Paid => face.issued_paid.push(invoice.clone()),
                }
            }
            if owed {
                match invoice.state {
                    InvoiceState::Unpaid => face.owed_unpaid.push(invoice.clone()),
                    InvoiceState::Paid => face.owed_paid.push(invoice.clone()),
                }
            }
        };
        match house_id {
            None => {
                for invoice in &data.invoices {
                    if invoice.house.is_some() {
                        continue;
                    }
                    push(invoice, invoice.issuer == caller, invoice.payer == caller);
                }
            }
            Some(id) => {
                let house = houses
                    .house(id)?
                    .filter(|house| is_house_member(house, &caller))
                    .ok_or_else(no_such_house)?;
                for invoice in &data.invoices {
                    if invoice.house.as_deref() != Some(house.id.as_str()) {
                        continue;
                    }
                    push(invoice, true, is_house_member(&house, &invoice.payer));
                }
            }
        }
        for list in [
            &mut face.issued_unpaid,
            &mut face.issued_paid,
            &mut face.owed_unpaid,
            &mut face.owed_paid,
        ] {
            list.reverse();
        }
        Ok(face)
    }

    /// One invoice as the caller may know it: its issuer, its
    /// payer, or — for a house invoice — one of the house's own
    /// people. Everyone else learns nothing.
    pub fn invoice_for_caller(
        &self,
        houses: &HousesStore,
        id: &str,
        caller: &str,
    ) -> AppResult<Option<Invoice>> {
        let caller = normalize(caller);
        let data = self
            .inner
            .lock()
            .map_err(|_| "Ledger lock failed".to_string())?;
        let Some(invoice) = data.invoices.iter().find(|invoice| invoice.id == id) else {
            return Ok(None);
        };
        if invoice.issuer == caller || invoice.payer == caller {
            return Ok(Some(invoice.clone()));
        }
        if let Some(house_id) = &invoice.house {
            if let Some(house) = houses.house(house_id)? {
                if is_house_member(&house, &caller) {
                    return Ok(Some(invoice.clone()));
                }
            }
        }
        Ok(None)
    }

    fn invoice_mut<'a>(data: &'a mut LedgerData, id: &str) -> AppResult<&'a mut Invoice> {
        data.invoices
            .iter_mut()
            .find(|invoice| invoice.id == id)
            .ok_or_else(no_such_invoice)
    }

    /// Mark an invoice paid: the payer only — they say the
    /// money went. A receipt note may ride the mark, stored as
    /// plain words and never interpreted. Anyone who is not
    /// the payer learns nothing (the no-oracle answer).
    pub fn mark_paid(
        &self,
        accounts: &AccountsStore,
        id: &str,
        caller: &str,
        receipt_ref: Option<&str>,
        now: u64,
    ) -> AppResult<Invoice> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let receipt_ref = match receipt_ref {
            None => None,
            Some(raw) => {
                let raw = raw.trim().to_string();
                if raw.chars().count() > RECEIPT_MAX_CHARS {
                    return Err("A receipt note is at most 200 letters.".to_string());
                }
                if raw.is_empty() { None } else { Some(raw) }
            }
        };
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Ledger lock failed".to_string())?;
        let invoice = Self::invoice_mut(&mut data, id)?;
        if invoice.payer != caller {
            return Err(no_such_invoice());
        }
        if invoice.state == InvoiceState::Paid {
            return Err("This invoice is already marked paid.".to_string());
        }
        invoice.state = InvoiceState::Paid;
        invoice.paid_by = Some(caller);
        invoice.paid_at = Some(now);
        invoice.receipt_ref = receipt_ref;
        let invoice = invoice.clone();
        self.save(&data)?;
        Ok(invoice)
    }

    /// Mark an invoice unpaid again: the issuer only. The paid
    /// fields clear, and the last paid time stays in the record
    /// as `was_paid_at` — the dispute stands in the open.
    /// Anyone who is not the issuer learns nothing.
    pub fn mark_unpaid(
        &self,
        accounts: &AccountsStore,
        id: &str,
        caller: &str,
        _now: u64,
    ) -> AppResult<Invoice> {
        let caller = normalize(caller);
        family_refusal(accounts, &caller)?;
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Ledger lock failed".to_string())?;
        let invoice = Self::invoice_mut(&mut data, id)?;
        if invoice.issuer != caller {
            return Err(no_such_invoice());
        }
        if invoice.state == InvoiceState::Unpaid {
            return Err("This invoice is not marked paid.".to_string());
        }
        invoice.was_paid_at = invoice.paid_at;
        invoice.state = InvoiceState::Unpaid;
        invoice.paid_by = None;
        invoice.paid_at = None;
        invoice.receipt_ref = None;
        let invoice = invoice.clone();
        self.save(&data)?;
        Ok(invoice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::houses::House;
    use tempfile::tempdir;

    fn accounts_with(names: &[&str]) -> (tempfile::TempDir, AccountsStore) {
        let dir = tempdir().expect("tempdir");
        let store = crate::accounts::load_accounts_store(Some(dir.path())).expect("accounts");
        for name in names {
            store.seed_account(name, 100).expect("seed");
        }
        (dir, store)
    }

    fn stores() -> (tempfile::TempDir, LedgerStore, HousesStore, WorkStore) {
        let dir = tempdir().expect("tempdir");
        let ledger = LedgerStore::load_from_path(dir.path().join("ledger.json")).expect("ledger");
        let houses = HousesStore::load_from_path(dir.path().join("houses.json")).expect("houses");
        let work = WorkStore::load_from_paths(
            dir.path().join("work.json"),
            dir.path().join("work-records.jsonl"),
        )
        .expect("work");
        (dir, ledger, houses, work)
    }

    fn raise(
        ledger: &LedgerStore,
        accounts: &AccountsStore,
        houses: &HousesStore,
        work: &WorkStore,
    ) -> Invoice {
        ledger
            .create_invoice(
                accounts,
                houses,
                work,
                "knight",
                None,
                "dame",
                "For the gate work.",
                "20 dollars",
                None,
                100,
            )
            .expect("invoice")
    }

    #[test]
    fn create_validates_payer_memo_amount_and_post() {
        let (_adir, accounts) = accounts_with(&["knight", "dame"]);
        let (_dir, ledger, houses, work) = stores();
        // To oneself, to a member who does not stand, an empty
        // memo, a long memo, and a long amount all refuse.
        assert!(
            ledger
                .create_invoice(
                    &accounts, &houses, &work, "knight", None, "knight", "M", "1", None, 100
                )
                .is_err()
        );
        assert!(
            ledger
                .create_invoice(
                    &accounts, &houses, &work, "knight", None, "ghost", "M", "1", None, 100
                )
                .is_err()
        );
        assert!(
            ledger
                .create_invoice(
                    &accounts, &houses, &work, "knight", None, "dame", " ", "1", None, 100
                )
                .is_err()
        );
        assert!(
            ledger
                .create_invoice(
                    &accounts,
                    &houses,
                    &work,
                    "knight",
                    None,
                    "dame",
                    &"x".repeat(201),
                    "1",
                    None,
                    100
                )
                .is_err()
        );
        assert!(
            ledger
                .create_invoice(
                    &accounts,
                    &houses,
                    &work,
                    "knight",
                    None,
                    "dame",
                    "M",
                    &"x".repeat(81),
                    None,
                    100
                )
                .is_err()
        );
        // A post that does not stand cannot be named as the source.
        let error = ledger
            .create_invoice(
                &accounts,
                &houses,
                &work,
                "knight",
                None,
                "dame",
                "M",
                "1",
                Some("no-such-post"),
                100,
            )
            .unwrap_err();
        assert_eq!(error, "No such work post.");
        // A standing post can: the invoice carries it.
        let post = work
            .create_post(
                &accounts,
                "knight",
                "need",
                "Fix the gate",
                "",
                "20 dollars",
                "",
                "",
                100,
            )
            .expect("post");
        let invoice = ledger
            .create_invoice(
                &accounts,
                &houses,
                &work,
                "knight",
                None,
                "dame",
                "For the gate work.",
                "20 dollars",
                Some(&post.id),
                110,
            )
            .expect("invoice with post");
        assert_eq!(invoice.post_id.as_deref(), Some(post.id.as_str()));
        assert_eq!(invoice.state, InvoiceState::Unpaid);
    }

    #[test]
    fn piles_move_paid_then_unpaid_keeps_the_history() {
        let (_adir, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let (_dir, ledger, houses, work) = stores();
        let invoice = raise(&ledger, &accounts, &houses, &work);

        // The issuer's face: one issued unpaid. The payer's
        // face: one owed unpaid. A third member's face is empty.
        let face = ledger
            .face(&accounts, &houses, "knight", None)
            .expect("face");
        assert_eq!(face.issued_unpaid.len(), 1);
        assert!(face.issued_paid.is_empty() && face.owed_unpaid.is_empty());
        let face = ledger.face(&accounts, &houses, "dame", None).expect("face");
        assert_eq!(face.owed_unpaid.len(), 1);
        let face = ledger.face(&accounts, &houses, "sage", None).expect("face");
        assert!(face.issued_unpaid.is_empty() && face.owed_unpaid.is_empty());
        assert!(
            ledger
                .invoice_for_caller(&houses, &invoice.id, "sage")
                .expect("look")
                .is_none()
        );

        // Only the payer marks paid; the issuer's try learns
        // nothing, and a receipt note rides the mark.
        let error = ledger
            .mark_paid(&accounts, &invoice.id, "knight", None, 120)
            .unwrap_err();
        assert_eq!(error, "No such invoice.");
        let paid = ledger
            .mark_paid(&accounts, &invoice.id, "dame", Some("bank note 4"), 130)
            .expect("paid");
        assert_eq!(paid.state, InvoiceState::Paid);
        assert_eq!(paid.paid_by.as_deref(), Some("dame"));
        assert_eq!(paid.paid_at, Some(130));
        assert_eq!(paid.receipt_ref.as_deref(), Some("bank note 4"));
        // A second paid mark refuses plainly.
        assert!(
            ledger
                .mark_paid(&accounts, &invoice.id, "dame", None, 131)
                .is_err()
        );
        let face = ledger
            .face(&accounts, &houses, "knight", None)
            .expect("face");
        assert_eq!(face.issued_paid.len(), 1);
        assert!(face.issued_unpaid.is_empty());

        // Only the issuer marks unpaid again; the paid fields
        // clear and the last paid time stays in the record.
        let error = ledger
            .mark_unpaid(&accounts, &invoice.id, "dame", 140)
            .unwrap_err();
        assert_eq!(error, "No such invoice.");
        let unpaid = ledger
            .mark_unpaid(&accounts, &invoice.id, "knight", 140)
            .expect("unpaid");
        assert_eq!(unpaid.state, InvoiceState::Unpaid);
        assert_eq!(unpaid.paid_by, None);
        assert_eq!(unpaid.paid_at, None);
        assert_eq!(unpaid.receipt_ref, None);
        assert_eq!(unpaid.was_paid_at, Some(130));
        // Marking unpaid an unpaid invoice refuses plainly.
        assert!(
            ledger
                .mark_unpaid(&accounts, &invoice.id, "knight", 141)
                .is_err()
        );
        let face = ledger.face(&accounts, &houses, "dame", None).expect("face");
        assert_eq!(face.owed_unpaid.len(), 1);
        assert_eq!(face.owed_unpaid[0].was_paid_at, Some(130));
    }

    #[test]
    fn house_face_is_for_the_houses_own_people() {
        let (_adir, accounts) = accounts_with(&["knight", "dame", "sage"]);
        let (_dir, ledger, houses, work) = stores();
        let house = houses
            .create_house(&accounts, "knight", "Knight's Shirts", 100)
            .expect("house");
        houses
            .set_hand(&accounts, &house.id, "knight", "dame", "add", 101)
            .expect("hand");
        // A stranger cannot raise under the house's name, and
        // cannot see its face: the no-oracle answer both times.
        let error = ledger
            .create_invoice(
                &accounts,
                &houses,
                &work,
                "sage",
                Some(&house.id),
                "knight",
                "M",
                "1",
                None,
                110,
            )
            .unwrap_err();
        assert_eq!(error, "No such house.");
        // A hand raises under the house's name, to a customer.
        let invoice = ledger
            .create_invoice(
                &accounts,
                &houses,
                &work,
                "dame",
                Some(&house.id),
                "sage",
                "For two shirts.",
                "40 dollars",
                None,
                120,
            )
            .expect("house invoice");
        assert_eq!(invoice.house.as_deref(), Some(house.id.as_str()));
        // The house face, from the owner's seat and a hand's
        // seat alike: one issued unpaid, owed by a customer, so
        // the owed piles stand empty.
        for seat in ["knight", "dame"] {
            let face = ledger
                .face(&accounts, &houses, seat, Some(&house.id))
                .expect("house face");
            assert_eq!(face.issued_unpaid.len(), 1, "seat {seat}");
            assert!(face.owed_unpaid.is_empty(), "seat {seat}");
        }
        // The personal face holds only invoices under a
        // member's own name: the house invoice stands on
        // neither the customer's personal face nor the issuer's
        // — the two faces are different things. The customer
        // still reads the one invoice as its payer.
        let face = ledger.face(&accounts, &houses, "sage", None).expect("face");
        assert!(face.owed_unpaid.is_empty());
        assert!(
            ledger
                .invoice_for_caller(&houses, &invoice.id, "sage")
                .expect("look")
                .is_some()
        );
        let face = ledger.face(&accounts, &houses, "dame", None).expect("face");
        assert!(face.issued_unpaid.is_empty());
        // A stranger asking for the house face learns nothing.
        let error = ledger
            .face(&accounts, &houses, "sage", Some(&house.id))
            .unwrap_err();
        assert_eq!(error, "No such house.");
        // The house helper itself: the customer is no member.
        let house_now: House = houses.house(&house.id).expect("look").expect("house");
        assert!(is_house_member(&house_now, "dame"));
        assert!(!is_house_member(&house_now, "sage"));
    }

    #[test]
    fn family_accounts_have_no_ledger_and_the_file_is_private() {
        let (dir, accounts) = accounts_with(&["knight", "dame", "kid"]);
        accounts.set_family("kid", true, 100).expect("mark family");
        let ledger = LedgerStore::load_from_path(dir.path().join("ledger.json")).expect("ledger");
        let houses = HousesStore::load_from_path(dir.path().join("houses.json")).expect("houses");
        let work = WorkStore::load_from_paths(
            dir.path().join("work.json"),
            dir.path().join("work-records.jsonl"),
        )
        .expect("work");
        let error = ledger
            .create_invoice(
                &accounts, &houses, &work, "kid", None, "dame", "M", "1", None, 100,
            )
            .unwrap_err();
        assert_eq!(error, FAMILY_WORDS);
        let error = ledger.face(&accounts, &houses, "kid", None).unwrap_err();
        assert_eq!(error, FAMILY_WORDS);
        let _invoice = raise(&ledger, &accounts, &houses, &work);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.path().join("ledger.json"))
                .expect("ledger file")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let reloaded = LedgerStore::load_from_path(dir.path().join("ledger.json")).expect("reload");
        let face = reloaded
            .face(&accounts, &houses, "knight", None)
            .expect("face");
        assert_eq!(face.issued_unpaid.len(), 1);
    }
}
