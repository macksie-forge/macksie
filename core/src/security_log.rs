use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fmt,
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

pub const LOG_VERSION: u16 = 1;
pub const MAX_SUMMARY_BYTES: usize = 1_024;
pub const MAX_METADATA_ENTRIES: usize = 64;
pub const MAX_METADATA_KEY_BYTES: usize = 128;
pub const MAX_METADATA_VALUE_BYTES: usize = 2_048;

fn genesis_hash() -> String {
    "0".repeat(64)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Notice,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NewSecurityEvent {
    pub timestamp: u64,
    pub event_id: Uuid,
    pub source: String,
    pub kind: String,
    pub severity: Severity,
    pub summary: String,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SecurityEvent {
    pub version: u16,
    pub sequence: u64,
    pub timestamp: u64,
    pub event_id: Uuid,
    pub source: String,
    pub kind: String,
    pub severity: Severity,
    pub summary: String,
    pub metadata: BTreeMap<String, String>,
    pub previous_hash: String,
    pub event_hash: String,
}

#[derive(Serialize)]
struct CanonicalEvent<'a> {
    version: u16,
    sequence: u64,
    timestamp: u64,
    event_id: Uuid,
    source: &'a str,
    kind: &'a str,
    severity: &'a Severity,
    summary: &'a str,
    metadata: &'a BTreeMap<String, String>,
    previous_hash: &'a str,
}

impl SecurityEvent {
    pub fn calculate_hash(&self) -> Result<String, LedgerError> {
        let canonical = CanonicalEvent {
            version: self.version,
            sequence: self.sequence,
            timestamp: self.timestamp,
            event_id: self.event_id,
            source: &self.source,
            kind: &self.kind,
            severity: &self.severity,
            summary: &self.summary,
            metadata: &self.metadata,
            previous_hash: &self.previous_hash,
        };

        let bytes = serde_json::to_vec(&canonical)?;
        Ok(blake3::hash(&bytes).to_hex().to_string())
    }
}

#[derive(Debug)]
pub enum LedgerError {
    Io(std::io::Error),
    Json(serde_json::Error),
    InvalidInput(String),
    InvalidLedger(String),
}

impl fmt::Display for LedgerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "I/O error: {error}"),
            Self::Json(error) => write!(formatter, "JSON error: {error}"),
            Self::InvalidInput(message) => write!(formatter, "invalid event: {message}"),
            Self::InvalidLedger(message) => write!(formatter, "invalid ledger: {message}"),
        }
    }
}

impl Error for LedgerError {}

impl From<std::io::Error> for LedgerError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for LedgerError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VerificationIssue {
    pub line: usize,
    pub code: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VerificationReport {
    pub valid: bool,
    pub event_count: usize,
    pub issues: Vec<VerificationIssue>,
}

#[derive(Debug, Clone)]
pub struct SecurityLedger {
    path: PathBuf,
}

impl SecurityLedger {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, LedgerError> {
        let path = path.as_ref().to_path_buf();

        if let Ok(metadata) = fs::symlink_metadata(&path) {
            if metadata.file_type().is_symlink() {
                return Err(LedgerError::InvalidLedger(
                    "refusing to open a symbolic-link ledger".to_string(),
                ));
            }
        }

        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;

                #[cfg(unix)]
                fs::set_permissions(parent, fs::Permissions::from_mode(0o700))?;
            }
        }

        let mut options = OpenOptions::new();
        options.create(true).append(true).read(true);

        #[cfg(unix)]
        options.mode(0o600);

        let file = options.open(&path)?;
        drop(file);

        #[cfg(unix)]
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;

        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn append(&self, new_event: NewSecurityEvent) -> Result<SecurityEvent, LedgerError> {
        validate_new_event(&new_event)?;

        let report = self.verify()?;
        if !report.valid {
            return Err(LedgerError::InvalidLedger(format!(
                "refusing to append to damaged ledger: {} issue(s)",
                report.issues.len()
            )));
        }

        let events = self.read_all_strict()?;
        let sequence = events.len() as u64;
        let previous_hash = events
            .last()
            .map(|event| event.event_hash.clone())
            .unwrap_or_else(genesis_hash);

        let mut event = SecurityEvent {
            version: LOG_VERSION,
            sequence,
            timestamp: new_event.timestamp,
            event_id: new_event.event_id,
            source: new_event.source,
            kind: new_event.kind,
            severity: new_event.severity,
            summary: new_event.summary,
            metadata: new_event.metadata,
            previous_hash,
            event_hash: String::new(),
        };

        event.event_hash = event.calculate_hash()?;

        let mut file = OpenOptions::new().append(true).open(&self.path)?;
        serde_json::to_writer(&mut file, &event)?;
        file.write_all(b"\n")?;
        file.flush()?;
        file.sync_data()?;

        Ok(event)
    }

    pub fn verify(&self) -> Result<VerificationReport, LedgerError> {
        let file = File::open(&self.path)?;
        let reader = BufReader::new(file);

        let mut issues = Vec::new();
        let mut event_count = 0usize;
        let mut expected_sequence = 0u64;
        let mut expected_previous_hash = genesis_hash();
        let mut seen_sequences = HashSet::new();

        for (index, line_result) in reader.lines().enumerate() {
            let line_number = index + 1;
            let line = line_result?;

            if line.trim().is_empty() {
                issues.push(VerificationIssue {
                    line: line_number,
                    code: "EMPTY".to_string(),
                    detail: "empty lines are not valid ledger records".to_string(),
                });
                continue;
            }

            let event: SecurityEvent = match serde_json::from_str(&line) {
                Ok(event) => event,
                Err(error) => {
                    issues.push(VerificationIssue {
                        line: line_number,
                        code: "JSON".to_string(),
                        detail: format!("malformed JSON: {error}"),
                    });
                    continue;
                }
            };

            event_count += 1;

            if event.version != LOG_VERSION {
                issues.push(VerificationIssue {
                    line: line_number,
                    code: "VER".to_string(),
                    detail: format!("unsupported event version {}", event.version),
                });
            }

            if !seen_sequences.insert(event.sequence) {
                issues.push(VerificationIssue {
                    line: line_number,
                    code: "DUP".to_string(),
                    detail: format!("duplicate sequence {}", event.sequence),
                });
            }

            if event.sequence != expected_sequence {
                issues.push(VerificationIssue {
                    line: line_number,
                    code: "SEQ".to_string(),
                    detail: format!(
                        "expected sequence {expected_sequence}, found {}",
                        event.sequence
                    ),
                });
            }

            if event.previous_hash != expected_previous_hash {
                issues.push(VerificationIssue {
                    line: line_number,
                    code: "PRV".to_string(),
                    detail: "previous event hash does not match".to_string(),
                });
            }

            match event.calculate_hash() {
                Ok(calculated) if calculated != event.event_hash => {
                    issues.push(VerificationIssue {
                        line: line_number,
                        code: "HSH".to_string(),
                        detail: "event contents do not match its stored hash".to_string(),
                    });
                }
                Err(error) => {
                    issues.push(VerificationIssue {
                        line: line_number,
                        code: "HSH".to_string(),
                        detail: format!("could not calculate event hash: {error}"),
                    });
                }
                Ok(_) => {}
            }

            expected_previous_hash = event.event_hash;
            expected_sequence = expected_sequence.saturating_add(1);
        }

        Ok(VerificationReport {
            valid: issues.is_empty(),
            event_count,
            issues,
        })
    }

    pub fn read_recent(&self, limit: usize) -> Result<Vec<SecurityEvent>, LedgerError> {
        let mut events = self.read_all_strict()?;
        let start = events.len().saturating_sub(limit);
        Ok(events.split_off(start))
    }

    fn read_all_strict(&self) -> Result<Vec<SecurityEvent>, LedgerError> {
        let report = self.verify()?;
        if !report.valid {
            return Err(LedgerError::InvalidLedger(format!(
                "ledger contains {} verification issue(s)",
                report.issues.len()
            )));
        }

        let file = File::open(&self.path)?;
        let reader = BufReader::new(file);
        let mut events = Vec::new();

        for line in reader.lines() {
            let line = line?;
            if !line.trim().is_empty() {
                events.push(serde_json::from_str(&line)?);
            }
        }

        Ok(events)
    }
}

fn validate_new_event(event: &NewSecurityEvent) -> Result<(), LedgerError> {
    if event.source.is_empty() || event.source.len() > 128 {
        return Err(LedgerError::InvalidInput(
            "source must contain between 1 and 128 bytes".to_string(),
        ));
    }

    if event.kind.is_empty() || event.kind.len() > 128 {
        return Err(LedgerError::InvalidInput(
            "kind must contain between 1 and 128 bytes".to_string(),
        ));
    }

    if event.summary.is_empty() || event.summary.len() > MAX_SUMMARY_BYTES {
        return Err(LedgerError::InvalidInput(format!(
            "summary must contain between 1 and {MAX_SUMMARY_BYTES} bytes"
        )));
    }

    if event.metadata.len() > MAX_METADATA_ENTRIES {
        return Err(LedgerError::InvalidInput(format!(
            "metadata may contain at most {MAX_METADATA_ENTRIES} entries"
        )));
    }

    for (key, value) in &event.metadata {
        if key.is_empty() || key.len() > MAX_METADATA_KEY_BYTES {
            return Err(LedgerError::InvalidInput(format!(
                "metadata keys must contain between 1 and {MAX_METADATA_KEY_BYTES} bytes"
            )));
        }

        if value.len() > MAX_METADATA_VALUE_BYTES {
            return Err(LedgerError::InvalidInput(format!(
                "metadata values may contain at most {MAX_METADATA_VALUE_BYTES} bytes"
            )));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn sample_event(number: u64) -> NewSecurityEvent {
        let mut metadata = BTreeMap::new();
        metadata.insert("test".to_string(), number.to_string());

        NewSecurityEvent {
            timestamp: 1_700_000_000 + number,
            event_id: Uuid::new_v4(),
            source: "macksie-core".to_string(),
            kind: "test.event".to_string(),
            severity: Severity::Info,
            summary: format!("Test event {number}"),
            metadata,
        }
    }

    fn ledger_with_events(count: u64) -> (tempfile::TempDir, SecurityLedger) {
        let directory = tempdir().expect("temporary directory");
        let ledger =
            SecurityLedger::open(directory.path().join("events.jsonl")).expect("open ledger");

        for number in 0..count {
            ledger.append(sample_event(number)).expect("append event");
        }

        (directory, ledger)
    }

    fn read_lines(path: &Path) -> Vec<String> {
        fs::read_to_string(path)
            .expect("read ledger")
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn write_lines(path: &Path, lines: &[String]) {
        let mut contents = lines.join("\n");
        contents.push('\n');
        fs::write(path, contents).expect("write ledger");
    }

    #[test]
    fn empty_ledger_is_valid() {
        let directory = tempdir().unwrap();
        let ledger = SecurityLedger::open(directory.path().join("events.jsonl")).unwrap();
        let report = ledger.verify().unwrap();

        assert!(report.valid);
        assert_eq!(report.event_count, 0);
    }

    #[test]
    fn appends_and_reopens_events() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("events.jsonl");

        let ledger = SecurityLedger::open(&path).unwrap();
        ledger.append(sample_event(1)).unwrap();
        ledger.append(sample_event(2)).unwrap();
        ledger.append(sample_event(3)).unwrap();

        let reopened = SecurityLedger::open(&path).unwrap();
        let report = reopened.verify().unwrap();

        assert!(report.valid);
        assert_eq!(report.event_count, 3);
        assert_eq!(reopened.read_recent(2).unwrap().len(), 2);
    }

    #[test]
    fn detects_edited_event() {
        let (_directory, ledger) = ledger_with_events(3);
        let mut lines = read_lines(ledger.path());

        let mut event: serde_json::Value = serde_json::from_str(&lines[0]).unwrap();
        event["summary"] = serde_json::Value::String("tampered".to_string());
        lines[0] = serde_json::to_string(&event).unwrap();
        write_lines(ledger.path(), &lines);

        let report = ledger.verify().unwrap();
        assert!(!report.valid);
        assert!(report.issues.iter().any(|issue| issue.code == "HSH"));
    }

    #[test]
    fn detects_deleted_middle_event() {
        let (_directory, ledger) = ledger_with_events(3);
        let mut lines = read_lines(ledger.path());
        lines.remove(1);
        write_lines(ledger.path(), &lines);

        let report = ledger.verify().unwrap();
        assert!(!report.valid);
        assert!(report.issues.iter().any(|issue| issue.code == "SEQ"));
    }

    #[test]
    fn detects_reordered_events() {
        let (_directory, ledger) = ledger_with_events(3);
        let mut lines = read_lines(ledger.path());
        lines.swap(0, 1);
        write_lines(ledger.path(), &lines);

        let report = ledger.verify().unwrap();
        assert!(!report.valid);
        assert!(report.issues.iter().any(|issue| issue.code == "SEQ"));
    }

    #[test]
    fn detects_corrupt_json() {
        let (_directory, ledger) = ledger_with_events(2);
        let mut lines = read_lines(ledger.path());
        lines[0] = "{not-json".to_string();
        write_lines(ledger.path(), &lines);

        let report = ledger.verify().unwrap();
        assert!(!report.valid);
        assert!(report.issues.iter().any(|issue| issue.code == "JSON"));
    }

    #[test]
    fn detects_duplicate_sequence() {
        let (_directory, ledger) = ledger_with_events(3);
        let mut lines = read_lines(ledger.path());

        let mut event: serde_json::Value = serde_json::from_str(&lines[2]).unwrap();
        event["sequence"] = serde_json::Value::from(1u64);
        lines[2] = serde_json::to_string(&event).unwrap();
        write_lines(ledger.path(), &lines);

        let report = ledger.verify().unwrap();
        assert!(!report.valid);
        assert!(report.issues.iter().any(|issue| issue.code == "DUP"));
    }

    #[test]
    fn detects_wrong_previous_hash() {
        let (_directory, ledger) = ledger_with_events(2);
        let mut lines = read_lines(ledger.path());

        let mut event: serde_json::Value = serde_json::from_str(&lines[1]).unwrap();
        event["previous_hash"] = serde_json::Value::String("f".repeat(64));
        lines[1] = serde_json::to_string(&event).unwrap();
        write_lines(ledger.path(), &lines);

        let report = ledger.verify().unwrap();
        assert!(!report.valid);
        assert!(report.issues.iter().any(|issue| issue.code == "PRV"));
    }

    #[test]
    fn enforces_summary_limit() {
        let directory = tempdir().unwrap();
        let ledger = SecurityLedger::open(directory.path().join("events.jsonl")).unwrap();

        let mut event = sample_event(1);
        event.summary = "x".repeat(MAX_SUMMARY_BYTES + 1);

        assert!(matches!(
            ledger.append(event),
            Err(LedgerError::InvalidInput(_))
        ));
    }

    #[cfg(unix)]
    #[test]
    fn ledger_permissions_are_private() {
        let directory = tempdir().unwrap();
        let ledger = SecurityLedger::open(directory.path().join("events.jsonl")).unwrap();
        let mode = fs::metadata(ledger.path()).unwrap().permissions().mode() & 0o777;

        assert_eq!(mode, 0o600);
    }
}
