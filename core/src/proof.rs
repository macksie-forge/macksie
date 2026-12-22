//! Proof — the fact-checking app (app #35; founder order 2026-12-13).
//!
//! "People bring claims here. Together we find the proof and stamp
//! the answer."
//!
//! THE LOOP: ASK (a claim is born GATHERING) → GATHER (evidence,
//! each piece labelled by kind) → VOTE (the claim's poll is a
//! *Tally* poll — this store keeps no votes of its own) → STAMP (a
//! knight or dame, with linked evidence) → SETTLE (the Book of
//! Proof) → REOPEN (new evidence; the old stamp is never erased).
//!
//! THE HOUSE RULES (canon), enforced here:
//! - **No source, no stamp.** `stamp` refuses a claim with no
//!   evidence and refuses a stamp that names no key evidence.
//! - **No algorithm.** Every list is time order. Evidence is
//!   newest-first; a "solid" mark is a count that never moves a
//!   piece in the list. No listing here sorts by marks, votes, or
//!   talk.
//! - **Nothing is memory-holed.** A stamp, once worn, stays in the
//!   claim's `stamps` for good. Reopening marks it; it does not
//!   remove it. There is no road that deletes a claim, a piece of
//!   evidence, or a stamp.
//!
//! The vote is a Tally poll: `Claim::poll_id` points at a poll in
//! the Tally store (True / False / Mixed / Unproven), asked by the
//! house (`HOUSE`), so no member can close, pin, or reshape it.
//! Who may stamp (a founding account — knight or dame) is read by
//! the route from `crate::accounts`, never from a request.

use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const PROOF_FILE: &str = "proof.json";
/// The asker of every claim's Tally poll. Account names cannot
/// carry a colon, so no member is ever this name.
pub const HOUSE: &str = "proof:house";
pub const MAX_CLAIM_BYTES: usize = 500;
pub const MAX_CONTEXT_BYTES: usize = 2_000;
pub const MAX_NOTE_BYTES: usize = 1_000;
pub const MAX_URL_BYTES: usize = 500;
pub const MAX_STAMP_NOTE_BYTES: usize = 500;
pub const MAX_KEY_EVIDENCE: usize = 10;
pub const POLL_WORDS: [&str; 4] = ["True", "False", "Mixed", "Unproven"];

/// The kinds a reader weighs a piece of evidence by.
pub const KINDS: [&str; 5] = [
    "original_source",
    "news_report",
    "document",
    "photo",
    "someones_post",
];

/// The five plain verdict words.
pub const VERDICTS: [&str; 5] = ["TRUE", "FALSE", "MIXED", "UNPROVEN", "OUTDATED"];

pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        "original_source" => "Original source",
        "news_report" => "News report",
        "document" => "Document",
        "photo" => "Photo",
        _ => "Someone's post",
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Evidence {
    pub evidence_id: String,
    pub member: String,
    pub kind: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub note: String,
    pub added_at_unix: u64,
    /// Members who marked this piece "solid". A count only — it
    /// never reorders anything.
    #[serde(default)]
    pub solid_by: BTreeSet<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Stamp {
    pub stamp_id: String,
    /// TRUE / FALSE / MIXED / UNPROVEN / OUTDATED.
    pub verdict: String,
    pub stamped_by: String,
    pub stamped_at_unix: u64,
    /// The key evidence linked under the stamp (never empty).
    pub key_evidence: Vec<String>,
    #[serde(default)]
    pub note: String,
    /// The people's Tally count when the stamp was struck, printed
    /// beside it. The live count keeps running beside this one.
    #[serde(default)]
    pub people_at_stamp: serde_json::Value,
    #[serde(default)]
    pub reopened_at_unix: Option<u64>,
    #[serde(default)]
    pub reopened_by: Option<String>,
    /// The new evidence the reopening brought.
    #[serde(default)]
    pub reopened_with: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Claim {
    pub claim_id: String,
    pub asker: String,
    /// "Is it true that …?" — the claim itself.
    pub text: String,
    /// The pasted post, headline, or where it was seen.
    #[serde(default)]
    pub context: String,
    /// "Check this": the Plaza post this claim was carried from.
    #[serde(default)]
    pub plaza_post_id: Option<String>,
    #[serde(default)]
    pub plaza_topic_id: Option<String>,
    pub created_at_unix: u64,
    /// The claim's Tally poll (True / False / Mixed / Unproven).
    pub poll_id: String,
    /// Every piece of evidence, oldest first in the store; routes
    /// show newest first. Never deleted.
    #[serde(default)]
    pub evidence: Vec<Evidence>,
    /// Every stamp the claim has ever worn, oldest first.
    #[serde(default)]
    pub stamps: Vec<Stamp>,
}

impl Claim {
    /// The stamp the claim wears now: the latest, if not reopened.
    pub fn current_stamp(&self) -> Option<&Stamp> {
        self.stamps.last().filter(|s| s.reopened_at_unix.is_none())
    }

    pub fn is_settled(&self) -> bool {
        self.current_stamp().is_some()
    }

    /// When the claim last changed state, for "recently settled".
    pub fn settled_at(&self) -> Option<u64> {
        self.current_stamp().map(|s| s.stamped_at_unix)
    }
}

#[derive(Debug, Deserialize)]
pub struct NewClaim {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub context: String,
    #[serde(default)]
    pub plaza_post_id: Option<String>,
    #[serde(default)]
    pub plaza_topic_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct NewEvidence {
    pub kind: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub note: String,
}

#[derive(Default, Deserialize, Serialize)]
struct ProofFile {
    #[serde(default)]
    claims: Vec<Claim>,
}

pub struct ProofStore {
    path: PathBuf,
    data: Mutex<ProofFile>,
}

pub fn load_proof_store(base_dir: Option<&Path>) -> AppResult<ProofStore> {
    let path = match base_dir {
        Some(dir) => dir.join(PROOF_FILE),
        None => PathBuf::from(PROOF_FILE),
    };
    ProofStore::load_from_path(path)
}

fn clean(text: &str, max: usize, what: &str) -> AppResult<String> {
    let text = text.trim();
    if text.is_empty() || text.len() > max {
        return Err(format!("{what} must be between 1 and {max} bytes."));
    }
    Ok(text.to_string())
}

fn clean_optional(text: &str, max: usize, what: &str) -> AppResult<String> {
    let text = text.trim();
    if text.len() > max {
        return Err(format!("{what} must be at most {max} bytes."));
    }
    Ok(text.to_string())
}

fn build_evidence(member: &str, new: NewEvidence, now: u64) -> AppResult<Evidence> {
    if !KINDS.contains(&new.kind.as_str()) {
        return Err(
            "Label the evidence: original source, news report, document, photo, or someone's post."
                .to_string(),
        );
    }
    let url = new
        .url
        .map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty());
    if let Some(url) = &url
        && (url.len() > MAX_URL_BYTES
            || !(url.starts_with("https://") || url.starts_with("http://"))
            || url.chars().any(char::is_whitespace))
    {
        return Err("A link must start with http:// or https:// and have no spaces.".to_string());
    }
    let note = clean_optional(&new.note, MAX_NOTE_BYTES, "The note")?;
    if url.is_none() && note.is_empty() {
        return Err("Evidence needs a link or a few words about where it is from.".to_string());
    }
    Ok(Evidence {
        evidence_id: Uuid::new_v4().to_string(),
        member: member.to_string(),
        kind: new.kind,
        url,
        note,
        added_at_unix: now,
        solid_by: BTreeSet::new(),
    })
}

impl ProofStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data = load_json::<ProofFile>(&path)?;
        Ok(Self {
            path,
            data: Mutex::new(data),
        })
    }

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, ProofFile>> {
        self.data
            .lock()
            .map_err(|error| format!("Lock poisoned: {error}"))
    }

    fn save(&self, data: &ProofFile) -> AppResult<()> {
        save_json(&self.path, data)
    }

    /// Bring a claim. It is born GATHERING (no stamp).
    pub fn ask(
        &self,
        asker: &str,
        new: NewClaim,
        claim_id: String,
        poll_id: String,
        now: u64,
    ) -> AppResult<Claim> {
        let claim = Claim {
            claim_id,
            asker: asker.to_string(),
            text: clean(&new.text, MAX_CLAIM_BYTES, "The claim")?,
            context: clean_optional(&new.context, MAX_CONTEXT_BYTES, "The pasted text")?,
            plaza_post_id: new.plaza_post_id.filter(|s| !s.trim().is_empty()),
            plaza_topic_id: new.plaza_topic_id.filter(|s| !s.trim().is_empty()),
            created_at_unix: now,
            poll_id,
            evidence: Vec::new(),
            stamps: Vec::new(),
        };
        let mut data = self.lock()?;
        data.claims.push(claim.clone());
        self.save(&data)?;
        Ok(claim)
    }

    pub fn get(&self, claim_id: &str) -> AppResult<Option<Claim>> {
        Ok(self
            .lock()?
            .claims
            .iter()
            .find(|c| c.claim_id == claim_id)
            .cloned())
    }

    pub fn by_poll(&self, poll_id: &str) -> AppResult<Option<Claim>> {
        Ok(self
            .lock()?
            .claims
            .iter()
            .find(|c| c.poll_id == poll_id)
            .cloned())
    }

    /// Every claim in creation order. Routes order by time only.
    pub fn all(&self) -> AppResult<Vec<Claim>> {
        Ok(self.lock()?.claims.clone())
    }

    pub fn evidence_count(&self, claim_id: &str) -> AppResult<usize> {
        Ok(self
            .lock()?
            .claims
            .iter()
            .find(|c| c.claim_id == claim_id)
            .map_or(0, |c| c.evidence.len()))
    }

    /// Anyone may bring evidence, to a gathering or a settled claim.
    pub fn add_evidence(
        &self,
        claim_id: &str,
        member: &str,
        new: NewEvidence,
        now: u64,
    ) -> AppResult<Evidence> {
        let evidence = build_evidence(member, new, now)?;
        let mut data = self.lock()?;
        let claim = data
            .claims
            .iter_mut()
            .find(|c| c.claim_id == claim_id)
            .ok_or_else(|| "No such claim.".to_string())?;
        claim.evidence.push(evidence.clone());
        self.save(&data)?;
        Ok(evidence)
    }

    /// Mark a piece "solid" (or take the mark back). A member's
    /// mark counts once; marking your own evidence does not count.
    pub fn mark_solid(
        &self,
        claim_id: &str,
        evidence_id: &str,
        member: &str,
        solid: bool,
    ) -> AppResult<Claim> {
        let mut data = self.lock()?;
        let claim = data
            .claims
            .iter_mut()
            .find(|c| c.claim_id == claim_id)
            .ok_or_else(|| "No such claim.".to_string())?;
        let piece = claim
            .evidence
            .iter_mut()
            .find(|e| e.evidence_id == evidence_id)
            .ok_or_else(|| "No such evidence.".to_string())?;
        if piece.member == member {
            return Err("You cannot mark your own evidence solid.".to_string());
        }
        if solid {
            piece.solid_by.insert(member.to_string());
        } else {
            piece.solid_by.remove(member);
        }
        let claim = claim.clone();
        self.save(&data)?;
        Ok(claim)
    }

    /// Strike an official stamp. NO SOURCE, NO STAMP: the claim
    /// must hold evidence and the stamp must link key evidence from
    /// it. The caller (the route) has already checked the stamper
    /// is a knight or dame.
    #[allow(clippy::too_many_arguments)]
    pub fn stamp(
        &self,
        claim_id: &str,
        stamper: &str,
        verdict: &str,
        key_evidence: Vec<String>,
        note: &str,
        people_now: serde_json::Value,
        now: u64,
    ) -> AppResult<Claim> {
        let verdict = verdict.trim().to_uppercase();
        if !VERDICTS.contains(&verdict.as_str()) {
            return Err("The verdict is TRUE, FALSE, MIXED, UNPROVEN, or OUTDATED.".to_string());
        }
        let note = clean_optional(note, MAX_STAMP_NOTE_BYTES, "The stamp note")?;
        let mut data = self.lock()?;
        let claim = data
            .claims
            .iter_mut()
            .find(|c| c.claim_id == claim_id)
            .ok_or_else(|| "No such claim.".to_string())?;
        if claim.is_settled() {
            return Err(
                "This claim already wears a stamp. Reopen it with new evidence first.".to_string(),
            );
        }
        if claim.evidence.is_empty() {
            return Err("No source, no stamp. Bring evidence first.".to_string());
        }
        let mut keys = key_evidence;
        keys.sort();
        keys.dedup();
        if keys.is_empty() {
            return Err("No source, no stamp. Link the key evidence under the stamp.".to_string());
        }
        if keys.len() > MAX_KEY_EVIDENCE {
            return Err(format!(
                "Link at most {MAX_KEY_EVIDENCE} key pieces of evidence."
            ));
        }
        if keys
            .iter()
            .any(|id| !claim.evidence.iter().any(|e| &e.evidence_id == id))
        {
            return Err("Key evidence must be evidence on this claim.".to_string());
        }
        claim.stamps.push(Stamp {
            stamp_id: Uuid::new_v4().to_string(),
            verdict,
            stamped_by: stamper.to_string(),
            stamped_at_unix: now,
            key_evidence: keys,
            note,
            people_at_stamp: people_now,
            reopened_at_unix: None,
            reopened_by: None,
            reopened_with: None,
        });
        let claim = claim.clone();
        self.save(&data)?;
        Ok(claim)
    }

    /// Reopen a settled claim. It takes NEW evidence in the same
    /// act: no new evidence, no reopening. The old stamp stays in
    /// the history, marked reopened and dated.
    pub fn reopen(
        &self,
        claim_id: &str,
        member: &str,
        new: NewEvidence,
        now: u64,
    ) -> AppResult<Claim> {
        let evidence = build_evidence(member, new, now)?;
        let mut data = self.lock()?;
        let claim = data
            .claims
            .iter_mut()
            .find(|c| c.claim_id == claim_id)
            .ok_or_else(|| "No such claim.".to_string())?;
        if !claim.is_settled() {
            return Err("This claim is not settled, so there is nothing to reopen.".to_string());
        }
        let evidence_id = evidence.evidence_id.clone();
        claim.evidence.push(evidence);
        if let Some(stamp) = claim.stamps.last_mut() {
            stamp.reopened_at_unix = Some(now);
            stamp.reopened_by = Some(member.to_string());
            stamp.reopened_with = Some(evidence_id);
        }
        let claim = claim.clone();
        self.save(&data)?;
        Ok(claim)
    }
}

fn load_json<T: Default + for<'de> Deserialize<'de>>(path: &Path) -> AppResult<T> {
    if !path.exists() {
        return Ok(T::default());
    }
    let bytes = crate::state_seal::read(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    if bytes.is_empty() {
        return Ok(T::default());
    }
    serde_json::from_slice(&bytes)
        .map_err(|error| format!("Could not parse {}: {error}", path.display()))
}

fn save_json<T: Serialize>(path: &Path, data: &T) -> AppResult<()> {
    // Sealed at rest when this Core's device key is open (state_seal).
    let bytes = serde_json::to_vec_pretty(data)
        .map_err(|error| format!("Could not serialize {}: {error}", path.display()))?;
    crate::paths::write_private_file_atomic(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn store() -> (tempfile::TempDir, ProofStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = ProofStore::load_from_path(dir.path().join("proof.json")).expect("store");
        (dir, store)
    }

    fn claim(s: &ProofStore) -> Claim {
        s.ask(
            "page",
            NewClaim {
                text: "Is it true that cats land on their feet?".into(),
                context: String::new(),
                plaza_post_id: None,
                plaza_topic_id: None,
            },
            "claim-1".into(),
            "poll-1".into(),
            10,
        )
        .unwrap()
    }

    fn piece(kind: &str) -> NewEvidence {
        NewEvidence {
            kind: kind.into(),
            url: Some("https://example.org/study".into()),
            note: "The study".into(),
        }
    }

    #[test]
    fn a_new_claim_is_gathering_and_has_no_stamp() {
        let (_d, s) = store();
        let c = claim(&s);
        assert!(!c.is_settled());
        assert!(c.evidence.is_empty());
    }

    #[test]
    fn no_source_no_stamp() {
        let (_d, s) = store();
        let c = claim(&s);
        // No evidence at all.
        let none = s.stamp(
            &c.claim_id,
            "knight",
            "TRUE",
            vec!["x".into()],
            "",
            json!({}),
            20,
        );
        assert!(none.unwrap_err().contains("No source, no stamp"));
        let e = s
            .add_evidence(&c.claim_id, "dame", piece("document"), 21)
            .unwrap();
        // Evidence exists but the stamp links none.
        assert!(
            s.stamp(&c.claim_id, "knight", "TRUE", vec![], "", json!({}), 22)
                .is_err()
        );
        // Linking evidence that is not on this claim is refused.
        assert!(
            s.stamp(
                &c.claim_id,
                "knight",
                "TRUE",
                vec!["nope".into()],
                "",
                json!({}),
                22
            )
            .is_err()
        );
        // A word that is not a verdict is refused.
        assert!(
            s.stamp(
                &c.claim_id,
                "knight",
                "MAYBE",
                vec![e.evidence_id.clone()],
                "",
                json!({}),
                22
            )
            .is_err()
        );
        let done = s
            .stamp(
                &c.claim_id,
                "knight",
                "true",
                vec![e.evidence_id],
                "Clear.",
                json!({}),
                23,
            )
            .unwrap();
        assert_eq!(done.current_stamp().unwrap().verdict, "TRUE");
    }

    #[test]
    fn evidence_must_be_labelled_and_carry_something() {
        let (_d, s) = store();
        let c = claim(&s);
        let bad_kind = NewEvidence {
            kind: "rumor".into(),
            url: Some("https://a.b".into()),
            note: String::new(),
        };
        assert!(s.add_evidence(&c.claim_id, "dame", bad_kind, 1).is_err());
        let empty = NewEvidence {
            kind: "photo".into(),
            url: None,
            note: "  ".into(),
        };
        assert!(s.add_evidence(&c.claim_id, "dame", empty, 1).is_err());
        let bad_link = NewEvidence {
            kind: "photo".into(),
            url: Some("javascript:alert(1)".into()),
            note: String::new(),
        };
        assert!(s.add_evidence(&c.claim_id, "dame", bad_link, 1).is_err());
        for kind in KINDS {
            assert!(s.add_evidence(&c.claim_id, "dame", piece(kind), 2).is_ok());
        }
    }

    #[test]
    fn solid_marks_count_once_and_never_reorder() {
        let (_d, s) = store();
        let c = claim(&s);
        let first = s
            .add_evidence(&c.claim_id, "dame", piece("document"), 20)
            .unwrap();
        let second = s
            .add_evidence(&c.claim_id, "page", piece("photo"), 21)
            .unwrap();
        assert!(
            s.mark_solid(&c.claim_id, &first.evidence_id, "dame", true)
                .is_err()
        );
        s.mark_solid(&c.claim_id, &first.evidence_id, "page", true)
            .unwrap();
        s.mark_solid(&c.claim_id, &first.evidence_id, "page", true)
            .unwrap();
        let after = s
            .mark_solid(&c.claim_id, &first.evidence_id, "knight", true)
            .unwrap();
        assert_eq!(after.evidence[0].solid_by.len(), 2);
        // Store order is still time order: the marked piece did not move.
        assert_eq!(after.evidence[0].evidence_id, first.evidence_id);
        assert_eq!(after.evidence[1].evidence_id, second.evidence_id);
    }

    #[test]
    fn reopening_needs_new_evidence_and_keeps_every_stamp() {
        let (_d, s) = store();
        let c = claim(&s);
        let e = s
            .add_evidence(&c.claim_id, "dame", piece("document"), 20)
            .unwrap();
        assert!(
            s.reopen(&c.claim_id, "page", piece("photo"), 25).is_err(),
            "not settled yet"
        );
        s.stamp(
            &c.claim_id,
            "knight",
            "FALSE",
            vec![e.evidence_id.clone()],
            "",
            json!({}),
            30,
        )
        .unwrap();
        // Already stamped: a second stamp needs a reopening first.
        assert!(
            s.stamp(
                &c.claim_id,
                "knight",
                "TRUE",
                vec![e.evidence_id.clone()],
                "",
                json!({}),
                31
            )
            .is_err()
        );
        // Reopening with nothing new is refused.
        let nothing = NewEvidence {
            kind: "photo".into(),
            url: None,
            note: String::new(),
        };
        assert!(s.reopen(&c.claim_id, "page", nothing, 32).is_err());
        let reopened = s
            .reopen(&c.claim_id, "page", piece("original_source"), 40)
            .unwrap();
        assert!(!reopened.is_settled());
        assert_eq!(reopened.evidence.len(), 2);
        let newer = reopened.evidence[1].evidence_id.clone();
        let again = s
            .stamp(
                &c.claim_id,
                "dame",
                "OUTDATED",
                vec![newer],
                "",
                json!({}),
                50,
            )
            .unwrap();
        // Both stamps are still there, dated, the first marked reopened.
        assert_eq!(again.stamps.len(), 2);
        assert_eq!(again.stamps[0].verdict, "FALSE");
        assert_eq!(again.stamps[0].reopened_at_unix, Some(40));
        assert_eq!(again.current_stamp().unwrap().verdict, "OUTDATED");
    }
}
