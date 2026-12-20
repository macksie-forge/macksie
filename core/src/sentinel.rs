//! Sentinel report intake and owner-local review trail.
//!
//! Reports and decisions are private to this Core and stored atomically.
//! This is an intake/review record, not a federation-wide moderation system.

use crate::{
    crypto::DeviceKeys,
    error::AppResult,
    paths::{state_dir, write_private_file_atomic},
};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

const MAX_IDENTITY_BYTES: usize = 256;
const MAX_SOURCE_BYTES: usize = 128;
const MAX_REFERENCE_BYTES: usize = 512;
const MAX_REASON_BYTES: usize = 256;
const MAX_DETAILS_BYTES: usize = 8192;
const MAX_DECISION_NOTE_BYTES: usize = 4096;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportDisposition {
    Dismissed,
    NeedsFollowUp,
    Referred,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SentinelReport {
    pub report_id: String,
    pub reporter_identity: String,
    pub target_identity: String,
    pub source: String,
    pub source_reference: Option<String>,
    pub reason: String,
    pub details: Option<String>,
    pub received_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SentinelDecision {
    pub decision_id: String,
    pub report_id: String,
    pub disposition: ReportDisposition,
    pub note: String,
    pub reviewer_identity: String,
    pub decided_at_unix: u64,
    pub signature: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SentinelInboxItem {
    pub report: SentinelReport,
    pub decision: Option<SentinelDecision>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
struct SentinelFile {
    #[serde(default)]
    reports: Vec<SentinelReport>,
    #[serde(default)]
    decisions: Vec<SentinelDecision>,
}

pub struct SentinelStore {
    path: PathBuf,
    state: Mutex<SentinelFile>,
}

pub fn load_sentinel_store(base_dir: Option<&Path>) -> AppResult<SentinelStore> {
    SentinelStore::load_from_path(state_dir(base_dir)?.join("sentinel.json"))
}

impl SentinelStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let state = if path.exists() {
            let text = crate::state_seal::read_to_string(&path).map_err(|error| {
                format!("Could not read Sentinel state {}: {error}", path.display())
            })?;
            serde_json::from_str(&text)
                .map_err(|error| format!("Invalid Sentinel state {}: {error}", path.display()))?
        } else {
            SentinelFile::default()
        };
        Ok(Self {
            path,
            state: Mutex::new(state),
        })
    }

    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    pub fn record_report(
        &self,
        reporter_identity: &str,
        target_identity: String,
        source: String,
        source_reference: Option<String>,
        reason: String,
        details: Option<String>,
        received_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<SentinelReport> {
        validate_report(
            reporter_identity,
            &target_identity,
            &source,
            source_reference.as_deref(),
            &reason,
            details.as_deref(),
        )?;
        let report_id = Uuid::new_v4().to_string();
        let proof = serde_json::to_vec(&serde_json::json!({
            "report_id": report_id,
            "reporter_identity": reporter_identity,
            "target_identity": target_identity,
            "source": source,
            "source_reference": source_reference,
            "reason": reason,
            "details": details,
            "received_at_unix": received_at_unix,
        }))
        .map_err(|error| format!("Could not serialize Sentinel report proof: {error}"))?;
        let report = SentinelReport {
            report_id,
            reporter_identity: reporter_identity.to_string(),
            target_identity,
            source,
            source_reference,
            reason,
            details,
            received_at_unix,
            signature: keys.sign_base64(&proof),
        };
        let mut state = self.lock()?;
        let mut next = state.clone();
        next.reports.push(report.clone());
        self.persist(&next)?;
        *state = next;
        Ok(report)
    }

    pub fn decide(
        &self,
        report_id: &str,
        disposition: ReportDisposition,
        note: String,
        reviewer_identity: &str,
        decided_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<SentinelDecision> {
        if note.trim().is_empty() || note.len() > MAX_DECISION_NOTE_BYTES {
            return Err(format!(
                "Decision note must be nonempty and at most {MAX_DECISION_NOTE_BYTES} bytes"
            ));
        }
        let mut state = self.lock()?;
        if !state
            .reports
            .iter()
            .any(|report| report.report_id == report_id)
        {
            return Err("Sentinel report not found".to_string());
        }
        if state.decisions.iter().any(|decision| {
            decision.report_id == report_id
                && decision.disposition != ReportDisposition::NeedsFollowUp
        }) {
            return Err("Sentinel report already has a final decision".to_string());
        }
        let decision_id = Uuid::new_v4().to_string();
        let proof = serde_json::to_vec(&serde_json::json!({
            "decision_id": decision_id,
            "report_id": report_id,
            "disposition": disposition,
            "note": note,
            "reviewer_identity": reviewer_identity,
            "decided_at_unix": decided_at_unix,
        }))
        .map_err(|error| format!("Could not serialize Sentinel decision proof: {error}"))?;
        let decision = SentinelDecision {
            decision_id,
            report_id: report_id.to_string(),
            disposition,
            note,
            reviewer_identity: reviewer_identity.to_string(),
            decided_at_unix,
            signature: keys.sign_base64(&proof),
        };
        let mut next = state.clone();
        next.decisions.push(decision.clone());
        self.persist(&next)?;
        *state = next;
        Ok(decision)
    }

    pub fn inbox(&self) -> AppResult<Vec<SentinelInboxItem>> {
        let state = self.lock()?;
        let mut reports = state.reports.clone();
        reports.sort_by_key(|report| std::cmp::Reverse(report.received_at_unix));
        Ok(reports
            .into_iter()
            .map(|report| {
                let decision = state
                    .decisions
                    .iter()
                    .filter(|decision| decision.report_id == report.report_id)
                    .max_by_key(|decision| decision.decided_at_unix)
                    .cloned();
                SentinelInboxItem { report, decision }
            })
            .collect())
    }

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, SentinelFile>> {
        self.state
            .lock()
            .map_err(|_| "Sentinel store lock failed".to_string())
    }

    fn persist(&self, state: &SentinelFile) -> AppResult<()> {
        let encoded = serde_json::to_vec_pretty(state)
            .map_err(|error| format!("Could not serialize Sentinel state: {error}"))?;
        write_private_file_atomic(&self.path, [encoded.as_slice(), b"\n"].concat())
    }
}

fn validate_report(
    reporter: &str,
    target: &str,
    source: &str,
    source_reference: Option<&str>,
    reason: &str,
    details: Option<&str>,
) -> AppResult<()> {
    if reporter.trim().is_empty() || reporter.len() > MAX_IDENTITY_BYTES {
        return Err("Reporter identity is required and must be at most 256 bytes".to_string());
    }
    if target.trim().is_empty() || target.len() > MAX_IDENTITY_BYTES {
        return Err("Target identity is required and must be at most 256 bytes".to_string());
    }
    if source.trim().is_empty() || source.len() > MAX_SOURCE_BYTES {
        return Err("Report source is required and must be at most 128 bytes".to_string());
    }
    if source_reference.is_some_and(|value| value.len() > MAX_REFERENCE_BYTES) {
        return Err("Source reference exceeds 512 bytes".to_string());
    }
    if reason.trim().is_empty() || reason.len() > MAX_REASON_BYTES {
        return Err("Report reason is required and must be at most 256 bytes".to_string());
    }
    if details.is_some_and(|value| value.len() > MAX_DETAILS_BYTES) {
        return Err("Report details exceed 8192 bytes".to_string());
    }
    Ok(())
}
