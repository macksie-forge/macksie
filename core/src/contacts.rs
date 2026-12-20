//! CONTACTS — the member's private address book (run #9, Lane A).
//!
//! PRIVATE BY NATURE: a member's contacts are theirs alone. They
//! are never shared, never indexed, and never enter any search
//! or another member's answer. Every road is owner-only, and
//! another member's contact id answers with the same plain 404
//! as an id that does not stand at all — no oracle.
//!
//! Storage follows the planner idiom: contacts rest in
//! `contacts.json` in the state dir (0600, tmp+rename through
//! the atomic private-file helper).
//!
//! Sync follows the planner sync added in run #8 exactly:
//! every record carries `updated_at`, deletions leave
//! tombstones, merge is last-writer-wins per record, a first
//! sync (watermark 0) carries the full standing book, and later
//! pulls are incremental. The slice travels only in the signed
//! same-identity sync channel (see `crate::sync`).

use crate::{
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const CONTACTS_FILE: &str = "contacts.json";
pub const NAME_MAX_CHARS: usize = 120;
pub const ENTRY_MAX_CHARS: usize = 200;
pub const ADDRESS_MAX_CHARS: usize = 500;
pub const NOTE_MAX_CHARS: usize = 1000;
pub const PHONES_MAX: usize = 10;
pub const EMAILS_MAX: usize = 10;
/// The most contacts one batch import call may carry. A phone
/// book import larger than this is split by the client into
/// several calls; the cap keeps one call's validation and write
/// bounded and is documented on the import road.
pub const BATCH_MAX: usize = 500;
pub const TOMBSTONE_RETENTION_SECS: u64 = 90 * 86_400;
pub const TOMBSTONE_CAP_PER_OWNER: usize = 5_000;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Contact {
    pub id: String,
    pub owner: String,
    pub name: String,
    #[serde(default)]
    pub phones: Vec<String>,
    #[serde(default)]
    pub emails: Vec<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ContactTombstone {
    pub id: String,
    pub owner: String,
    pub deleted_at: u64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct ContactsSlice {
    #[serde(default)]
    pub contacts: Vec<Contact>,
    #[serde(default)]
    pub tombstones: Vec<ContactTombstone>,
}

/// Input shape for create / edit / import (owner and stamps are
/// assigned by the store, never by the caller).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ContactInput {
    pub name: String,
    #[serde(default)]
    pub phones: Vec<String>,
    #[serde(default)]
    pub emails: Vec<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

pub fn contacts_owner_for_identity(identity: &str) -> Option<String> {
    let first = identity.trim().split('.').next()?.trim().to_lowercase();
    if first.is_empty() { None } else { Some(first) }
}

pub fn no_such_contact() -> String {
    "No such contact.".to_string()
}

fn normalize(name: &str) -> String {
    name.trim().to_lowercase()
}

fn valid_entries(list: &[String], max: usize, label: &str) -> AppResult<Vec<String>> {
    if list.len() > max {
        return Err(format!("A contact carries at most {max} {label}."));
    }
    let mut out = Vec::new();
    for e in list {
        let e = e.trim().to_string();
        if e.is_empty() || e.chars().count() > ENTRY_MAX_CHARS {
            return Err(format!(
                "A contact's {label} entry is 1 to {ENTRY_MAX_CHARS} letters."
            ));
        }
        if !out.contains(&e) {
            out.push(e);
        }
    }
    Ok(out)
}

fn valid_input(input: &ContactInput) -> AppResult<ContactInput> {
    let name = input.name.trim().to_string();
    if name.is_empty() || name.chars().count() > NAME_MAX_CHARS {
        return Err(format!(
            "A contact's name is 1 to {NAME_MAX_CHARS} letters."
        ));
    }
    let phones = valid_entries(&input.phones, PHONES_MAX, "phones")?;
    let emails = valid_entries(&input.emails, EMAILS_MAX, "emails")?;
    for e in &emails {
        if !e.contains('@') {
            return Err("A contact's email must contain @.".to_string());
        }
    }
    let address = match &input.address {
        Some(a) => {
            let a = a.trim().to_string();
            if a.is_empty() {
                None
            } else if a.chars().count() > ADDRESS_MAX_CHARS {
                return Err(format!(
                    "A contact's address is at most {ADDRESS_MAX_CHARS} letters."
                ));
            } else {
                Some(a)
            }
        }
        None => None,
    };
    let note = match &input.note {
        Some(n) => {
            let n = n.trim().to_string();
            if n.is_empty() {
                None
            } else if n.chars().count() > NOTE_MAX_CHARS {
                return Err(format!(
                    "A contact's note is at most {NOTE_MAX_CHARS} letters."
                ));
            } else {
                Some(n)
            }
        }
        None => None,
    };
    Ok(ContactInput {
        name,
        phones,
        emails,
        address,
        note,
    })
}

pub fn contact_json(c: &Contact) -> Value {
    json!({"id":c.id,"name":c.name,"phones":c.phones,"emails":c.emails,"address":c.address,"note":c.note,"created_at":c.created_at,"updated_at":c.updated_at})
}

fn record_tombstone(data: &mut ContactsData, t: ContactTombstone, now: u64) {
    match data.tombstones.iter_mut().find(|s| s.id == t.id) {
        Some(s) => {
            if t.deleted_at >= s.deleted_at {
                *s = t;
            }
        }
        None => data.tombstones.push(t),
    }
    // prune like planner: only past cap, only older than retention
    let cutoff = now.saturating_sub(TOMBSTONE_RETENTION_SECS);
    let mut owners: Vec<String> = data.tombstones.iter().map(|x| x.owner.clone()).collect();
    owners.sort();
    owners.dedup();
    for owner in owners {
        let count = data.tombstones.iter().filter(|x| x.owner == owner).count();
        if count <= TOMBSTONE_CAP_PER_OWNER {
            continue;
        }
        let mut excess = count - TOMBSTONE_CAP_PER_OWNER;
        let mut cands: Vec<(u64, String)> = data
            .tombstones
            .iter()
            .filter(|x| x.owner == owner && x.deleted_at <= cutoff)
            .map(|x| (x.deleted_at, x.id.clone()))
            .collect();
        cands.sort();
        let mut drop_ids = Vec::new();
        for (_, id) in cands {
            if excess == 0 {
                break;
            }
            drop_ids.push(id);
            excess -= 1;
        }
        data.tombstones.retain(|x| !drop_ids.contains(&x.id));
    }
}

#[derive(Default, Deserialize, Serialize)]
struct ContactsData {
    #[serde(default)]
    contacts: Vec<Contact>,
    #[serde(default)]
    tombstones: Vec<ContactTombstone>,
}

pub struct ContactsStore {
    path: PathBuf,
    inner: Mutex<ContactsData>,
}

pub fn load_contacts_store(base_dir: Option<&Path>) -> AppResult<ContactsStore> {
    let dir = state_dir(base_dir)?;
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    ContactsStore::load_from_path(dir.join(CONTACTS_FILE))
}

impl ContactsStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data: ContactsData = if path.exists() {
            let bytes = crate::state_seal::read(&path)
                .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
            serde_json::from_slice(&bytes)
                .map_err(|e| format!("Could not parse the contacts store: {e}"))?
        } else {
            ContactsData::default()
        };
        Ok(Self {
            path,
            inner: Mutex::new(data),
        })
    }
    fn save(&self, data: &ContactsData) -> AppResult<()> {
        let text = serde_json::to_string_pretty(data)
            .map_err(|e| format!("Could not serialize the contacts store: {e}"))?;
        write_private_file_atomic(&self.path, format!("{text}\n"))
    }
    pub fn create(&self, caller: &str, input: &ContactInput, now: u64) -> AppResult<Contact> {
        let caller = normalize(caller);
        let v = valid_input(input)?;
        let c = Contact {
            id: Uuid::new_v4().to_string(),
            owner: caller,
            name: v.name,
            phones: v.phones,
            emails: v.emails,
            address: v.address,
            note: v.note,
            created_at: now,
            updated_at: now,
        };
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Contacts lock failed".to_string())?;
        data.contacts.push(c.clone());
        self.save(&data)?;
        Ok(c)
    }
    pub fn import_batch(
        &self,
        caller: &str,
        inputs: &[ContactInput],
        now: u64,
    ) -> AppResult<Vec<Contact>> {
        if inputs.len() > BATCH_MAX {
            return Err(format!(
                "A batch import carries at most {BATCH_MAX} contacts."
            ));
        }
        // Validate all first: a bad entry refuses the whole batch, nothing is written.
        let mut validated = Vec::with_capacity(inputs.len());
        for i in inputs {
            validated.push(valid_input(i)?);
        }
        let caller = normalize(caller);
        let mut out = Vec::new();
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Contacts lock failed".to_string())?;
        for v in validated {
            let c = Contact {
                id: Uuid::new_v4().to_string(),
                owner: caller.clone(),
                name: v.name,
                phones: v.phones,
                emails: v.emails,
                address: v.address,
                note: v.note,
                created_at: now,
                updated_at: now,
            };
            data.contacts.push(c.clone());
            out.push(c);
        }
        self.save(&data)?;
        Ok(out)
    }
    pub fn list_for(&self, caller: &str) -> AppResult<Vec<Contact>> {
        let caller = normalize(caller);
        let data = self
            .inner
            .lock()
            .map_err(|_| "Contacts lock failed".to_string())?;
        Ok(data
            .contacts
            .iter()
            .filter(|c| c.owner == caller)
            .cloned()
            .collect())
    }
    pub fn contact_for_owner(&self, id: &str, caller: &str) -> AppResult<Option<Contact>> {
        let caller = normalize(caller);
        let data = self
            .inner
            .lock()
            .map_err(|_| "Contacts lock failed".to_string())?;
        Ok(data
            .contacts
            .iter()
            .find(|c| c.id == id && c.owner == caller)
            .cloned())
    }
    pub fn edit(
        &self,
        caller: &str,
        id: &str,
        input: &ContactInput,
        now: u64,
    ) -> AppResult<Contact> {
        // Full-field edit from a validated input (routes pass merged fields).
        let caller = normalize(caller);
        let v = valid_input(input)?;
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Contacts lock failed".to_string())?;
        let stored = data
            .contacts
            .iter_mut()
            .find(|c| c.id == id && c.owner == caller)
            .ok_or_else(no_such_contact)?;
        stored.name = v.name;
        stored.phones = v.phones;
        stored.emails = v.emails;
        stored.address = v.address;
        stored.note = v.note;
        stored.updated_at = now;
        let out = stored.clone();
        self.save(&data)?;
        Ok(out)
    }
    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    pub fn edit_partial(
        &self,
        caller: &str,
        id: &str,
        name: Option<&str>,
        phones: Option<&[String]>,
        emails: Option<&[String]>,
        address: Option<Option<String>>,
        note: Option<Option<String>>,
        now: u64,
    ) -> AppResult<Contact> {
        let existing = self
            .contact_for_owner(id, caller)?
            .ok_or_else(no_such_contact)?;
        let input = ContactInput {
            name: name.map(|s| s.to_string()).unwrap_or(existing.name.clone()),
            phones: phones
                .map(|s| s.to_vec())
                .unwrap_or(existing.phones.clone()),
            emails: emails
                .map(|s| s.to_vec())
                .unwrap_or(existing.emails.clone()),
            address: match address {
                Some(v) => v,
                None => existing.address.clone(),
            },
            note: match note {
                Some(v) => v,
                None => existing.note.clone(),
            },
        };
        self.edit(caller, id, &input, now)
    }
    pub fn remove(&self, caller: &str, id: &str, now: u64) -> AppResult<Contact> {
        let caller = normalize(caller);
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Contacts lock failed".to_string())?;
        let c = data
            .contacts
            .iter()
            .find(|c| c.id == id && c.owner == caller)
            .cloned()
            .ok_or_else(no_such_contact)?;
        data.contacts.retain(|x| x.id != c.id);
        record_tombstone(
            &mut data,
            ContactTombstone {
                id: c.id.clone(),
                owner: caller,
                deleted_at: now,
            },
            now,
        );
        self.save(&data)?;
        Ok(c)
    }
    pub fn slice_for_owner(&self, owner: &str, since_unix: u64) -> AppResult<ContactsSlice> {
        let owner = normalize(owner);
        let data = self
            .inner
            .lock()
            .map_err(|_| "Contacts lock failed".to_string())?;
        let first = since_unix == 0;
        Ok(ContactsSlice {
            contacts: data
                .contacts
                .iter()
                .filter(|c| c.owner == owner && (first || c.updated_at > since_unix))
                .cloned()
                .collect(),
            tombstones: data
                .tombstones
                .iter()
                .filter(|t| t.owner == owner && (first || t.deleted_at > since_unix))
                .cloned()
                .collect(),
        })
    }
    /// Merge a slice from a sibling of the SAME identity.
    /// Refused wholesale if any entry names another owner.
    pub fn merge_slice(&self, slice: ContactsSlice, own_identity: &str) -> AppResult<()> {
        let Some(owner) = contacts_owner_for_identity(own_identity) else {
            return Ok(());
        };
        self.merge_slice_for_owner(slice, &owner)
    }
    /// Merge a slice for an explicitly named owner — the sync
    /// layer's served-member resolution (see
    /// `crate::sync::sync_owner_for`). Refused wholesale if
    /// any entry names another owner.
    pub fn merge_slice_for_owner(&self, slice: ContactsSlice, owner: &str) -> AppResult<()> {
        let owner = normalize(owner);
        if slice.contacts.iter().any(|c| c.owner != owner)
            || slice.tombstones.iter().any(|t| t.owner != owner)
        {
            return Ok(());
        }
        let mut data = self
            .inner
            .lock()
            .map_err(|_| "Contacts lock failed".to_string())?;
        let mut tomb_by_id: std::collections::HashMap<String, u64> =
            std::collections::HashMap::new();
        for t in data.tombstones.iter().chain(slice.tombstones.iter()) {
            let e = tomb_by_id.entry(t.id.clone()).or_insert(0);
            *e = (*e).max(t.deleted_at);
        }
        let blocked = |id: &str, upd: u64| tomb_by_id.get(id).is_some_and(|d| *d >= upd);
        for incoming in slice.contacts.clone() {
            if blocked(&incoming.id, incoming.updated_at) {
                continue;
            }
            match data.contacts.iter_mut().find(|c| c.id == incoming.id) {
                Some(local) => {
                    if incoming.updated_at > local.updated_at {
                        *local = incoming;
                    }
                }
                None => data.contacts.push(incoming),
            }
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        for t in slice.tombstones {
            data.contacts
                .retain(|c| !(c.id == t.id && t.deleted_at >= c.updated_at));
            record_tombstone(&mut data, t, now);
        }
        self.save(&data)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    fn store() -> ContactsStore {
        ContactsStore::load_from_path(tempdir().expect("t").path().join("contacts.json"))
            .expect("store")
    }
    fn input(name: &str) -> ContactInput {
        ContactInput {
            name: name.to_string(),
            phones: vec!["555-0100".into()],
            emails: vec!["a@example.com".into()],
            address: None,
            note: None,
        }
    }
    #[test]
    fn crud_and_cross_member_no_oracle() {
        let s = store();
        let c = s.create("Knight", &input("Ada"), 100).expect("create");
        assert_eq!(s.list_for("knight").expect("list").len(), 1);
        assert!(s.list_for("dame").expect("list").is_empty());
        assert!(s.contact_for_owner(&c.id, "dame").expect("look").is_none());
        assert!(
            s.contact_for_owner("nonexistent", "dame")
                .expect("look")
                .is_none()
        );
        let err = s
            .edit_partial("dame", &c.id, Some("X"), None, None, None, None, 200)
            .expect_err("cross edit must fail");
        assert_eq!(err, no_such_contact());
        let err2 = s
            .remove("dame", &c.id, 200)
            .expect_err("cross remove must fail");
        assert_eq!(err2, no_such_contact());
        let edited = s
            .edit_partial(
                "knight",
                &c.id,
                Some("Ada Lovelace"),
                None,
                None,
                None,
                None,
                200,
            )
            .expect("edit");
        assert_eq!(edited.name, "Ada Lovelace");
        assert_eq!(edited.updated_at, 200);
        s.remove("knight", &c.id, 300).expect("remove");
        assert!(s.list_for("knight").expect("list").is_empty());
    }
    #[test]
    fn batch_import_caps_and_validates_atomically() {
        let s = store();
        let big: Vec<ContactInput> = (0..=BATCH_MAX).map(|i| input(&format!("P{i}"))).collect();
        assert!(s.import_batch("knight", &big, 100).is_err());
        let bad = vec![input("Good"), input("")];
        assert!(s.import_batch("knight", &bad, 100).is_err());
        assert!(
            s.list_for("knight").expect("list").is_empty(),
            "failed batch writes nothing"
        );
        let ok = s
            .import_batch("knight", &[input("A"), input("B")], 100)
            .expect("import");
        assert_eq!(ok.len(), 2);
        assert_eq!(s.list_for("knight").expect("list").len(), 2);
    }
    #[test]
    fn contacts_never_enter_search() {
        // Documented grep proof pinned as a test: no search/index
        // surface references the contacts store. Search surfaces are
        // the directory search, the nav/launcher search, and the
        // library search — none may name ContactsStore, the contacts
        // file, or the contacts roads.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for rel in [
            "directory.rs",
            "nav.rs",
            "library.rs",
            "routes/directory.rs",
            "routes/nav.rs",
            "podcast_index.rs",
        ] {
            let p = root.join(rel);
            if !p.exists() {
                continue;
            }
            let text = crate::state_seal::read_to_string(&p).expect("read search surface");
            for needle in [
                "ContactsStore",
                "contacts.json",
                "/api/v1/contacts",
                "crate::contacts",
            ] {
                assert!(
                    !text.contains(needle),
                    "{rel} must not reference contacts via {needle}"
                );
            }
        }
    }
}
