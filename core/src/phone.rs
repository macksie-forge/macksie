//! PHONE NUMBERS (Run #14) — a member's phone number as part of
//! their Macksie identity, ready to go and honestly switched
//! off until the founder turns a real provider on.
//!
//! The shape of the whole thing:
//!
//! - The number rests on the member's own account record
//!   (`crate::accounts::PhoneRecord`), never anywhere else. Its
//!   states are `none` → `pending` → `verified`. The full
//!   number is served ONLY to the member's own session on their
//!   own settings read; every other payload in the house sees
//!   at most `{ state, last4 }` (see [`own_phone_json`] and
//!   [`public_phone_json`]).
//! - Sending the verification text goes through the
//!   [`PhoneProvider`] trait. Two implementations ship:
//!   [`LabPhoneProvider`], whose code is deterministic and whose
//!   "sent" texts land in a lab outbox file in the state dir
//!   (the mail spool's idiom — a file a test can read back), and
//!   [`UnconfiguredPhoneProvider`], the shipped default: it
//!   sends nothing and says so in plain words. Core's config
//!   names no provider (`phone_provider` unset), so a shipped
//!   Core never pretends a text was sent. No provider account
//!   exists, no number is provisioned, no money moves — that
//!   step is the founder's, when he chooses it.
//! - Trolls never get a number while trolls: the roads refuse
//!   on `AccountsStore::is_troll_state` before anything else
//!   (canon; both troll kinds — a mask has no member session to
//!   begin with, and a demoted account is refused at the road).

use crate::{
    accounts::{AccountsStore, PhoneRecord},
    error::AppResult,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{fs::OpenOptions, io::Write, path::PathBuf, sync::Mutex};

/// The lab outbox file: one JSON line per "sent" text, resting
/// in the state dir beside the other lab spools.
pub const LAB_OUTBOX_FILE: &str = "phone-lab-outbox.jsonl";

/// The plain words every surface uses when phone numbers are
/// not switched on — the shipped default state of the world.
pub const NOT_SWITCHED_ON: &str = "Phone numbers are not switched on yet. When they are, you will be able to add your number here.";

/// Check a number's shape before anything is stored or sent:
/// an optional leading `+`, then 7 to 15 digits (the E.164
/// envelope). Spaces and dashes are forgiven and stripped.
/// Anything else is refused in plain words.
pub fn normalize_phone_number(raw: &str) -> AppResult<String> {
    let stripped: String = raw
        .trim()
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '(' | ')'))
        .collect();
    let digits = stripped.strip_prefix('+').unwrap_or(&stripped);
    if digits.len() < 7 || digits.len() > 15 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return Err(
            "That does not look like a phone number. Type the full number with its country code, like +1 555 123 4567."
                .to_string(),
        );
    }
    Ok(if stripped.starts_with('+') {
        stripped
    } else {
        format!("+{stripped}")
    })
}

/// The last four digits — the only piece of a number any
/// payload beyond the owner's own settings read may carry.
pub fn last4(number: &str) -> String {
    let digits: String = number.chars().filter(|c| c.is_ascii_digit()).collect();
    digits
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect()
}

/// The state word the payloads speak: "none" | "pending" |
/// "verified".
pub fn phone_state(record: Option<&PhoneRecord>) -> &'static str {
    match record {
        None => "none",
        Some(record) if record.verified => "verified",
        Some(_) => "pending",
    }
}

/// The public shape of a member's phone standing — state and
/// last four only. This is the ONLY phone shape that may ride
/// a payload read by anyone but the owner (Talk's faces carry
/// it for the reader's own standing; see the routes).
pub fn public_phone_json(record: Option<&PhoneRecord>) -> serde_json::Value {
    serde_json::json!({
        "state": phone_state(record),
        "last4": record.map(|record| last4(&record.number)),
    })
}

/// The owner's own settings shape: the public shape plus the
/// full number, which is served ONLY here — the member's own
/// session reading their own record.
pub fn own_phone_json(record: Option<&PhoneRecord>) -> serde_json::Value {
    let mut value = public_phone_json(record);
    value["number"] = match record {
        Some(record) => serde_json::Value::String(record.number.clone()),
        None => serde_json::Value::Null,
    };
    value
}

/// The Talk faces' phone shape: the member's own standing plus
/// one plain sentence saying where phone calls and texts
/// stand, so the clients can show the number's place honestly.
pub fn talk_phone_json(
    accounts: &AccountsStore,
    member: &str,
    provider_on: bool,
) -> serde_json::Value {
    let record = accounts.phone_record(member);
    let mut value = public_phone_json(record.as_ref());
    let note = match (phone_state(record.as_ref()), provider_on) {
        ("verified", _) => {
            "Your phone number is on your account. Phone calls and texts will work from here once numbers are switched on."
        }
        ("pending", _) => {
            "Your number is waiting for its code. Type the code from the text to finish adding it."
        }
        (_, false) => {
            "No phone number yet — phone calls and texts will work from here once numbers are switched on."
        }
        (_, true) => {
            "No phone number yet. Add yours in your settings to use phone calls and texts here."
        }
    };
    value["note"] = serde_json::Value::String(note.to_string());
    value
}

/// SHA-256 hex of a verification code — the only form of a
/// code the accounts store ever holds.
pub fn code_hash(code: &str) -> String {
    let digest = Sha256::digest(code.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A fresh six-digit code for a real provider's road. (The lab
/// provider never uses this — its code is deterministic, see
/// [`LabPhoneProvider::code_for`].)
pub fn fresh_code() -> String {
    let value = uuid::Uuid::new_v4().as_u128() % 1_000_000;
    format!("{value:06}")
}

/// One "sent" text, as the lab outbox records it.
#[derive(Clone, Debug, Serialize)]
pub struct LabSentText {
    pub to: String,
    pub code: String,
    pub body: String,
    pub at_unix: u64,
}

/// The provider road: Core hands a number and a code to the
/// provider; the provider's whole job is to get a text to that
/// number. Implementations must never pretend: a send that did
/// not happen is an error in plain words, never an Ok.
pub trait PhoneProvider: Send + Sync {
    /// Whether sending is switched on at all. When this is
    /// false the add/change road answers honestly that phone
    /// setup is not switched on yet, and stores nothing.
    fn switched_on(&self) -> bool;
    /// The provider's name, for logs and the lab outbox.
    fn name(&self) -> &'static str;
    /// The deterministic code for a number, when the provider
    /// has one (the lab). Real providers return `None` — their
    /// codes are freshly drawn per send ([`fresh_code`]).
    fn deterministic_code(&self, _number: &str) -> Option<String> {
        None
    }
    /// Send the verification text. Err carries plain words safe
    /// to show the member.
    fn send_verification(&self, number: &str, code: &str, now: u64) -> AppResult<()>;
}

/// The LAB provider: deterministic code, and every "sent" text
/// appended to the lab outbox file so a test can read the
/// whole flow back end to end with no carrier anywhere. Only
/// a lab build turns this on (`phone_provider = "lab"` in the
/// config, or a test's own state) — never a shipped default.
pub struct LabPhoneProvider {
    outbox_path: PathBuf,
    sent: Mutex<Vec<LabSentText>>,
}

impl LabPhoneProvider {
    pub fn new(outbox_path: PathBuf) -> Self {
        Self {
            outbox_path,
            sent: Mutex::new(Vec::new()),
        }
    }

    /// The lab's deterministic code for a number: the same
    /// number always draws the same six digits, so a test can
    /// know the code without any carrier — and the outbox
    /// record proves the "send" happened.
    pub fn code_for(number: &str) -> String {
        let digest = Sha256::digest(format!("macksie-lab-phone:{number}").as_bytes());
        let value = u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]) % 1_000_000;
        format!("{value:06}")
    }

    /// The texts this provider has "sent" in this process —
    /// the in-memory twin of the outbox file.
    pub fn sent_texts(&self) -> Vec<LabSentText> {
        self.sent.lock().expect("lab phone outbox lock").clone()
    }
}

impl PhoneProvider for LabPhoneProvider {
    fn switched_on(&self) -> bool {
        true
    }

    fn name(&self) -> &'static str {
        "lab"
    }

    fn deterministic_code(&self, number: &str) -> Option<String> {
        Some(Self::code_for(number))
    }

    fn send_verification(&self, number: &str, code: &str, now: u64) -> AppResult<()> {
        let record = LabSentText {
            to: number.to_string(),
            code: code.to_string(),
            body: format!("Your Macksie code is {code}. It works once, for this number only."),
            at_unix: now,
        };
        let line = serde_json::to_string(&record)
            .map_err(|error| format!("Could not record the lab text: {error}"))?;
        if let Some(parent) = self.outbox_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("Could not make the lab outbox folder: {error}"))?;
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.outbox_path)
            .map_err(|error| format!("Could not open the lab phone outbox: {error}"))?;
        file.write_all(format!("{line}\n").as_bytes())
            .map_err(|error| format!("Could not write the lab phone outbox: {error}"))?;
        self.sent
            .lock()
            .expect("lab phone outbox lock")
            .push(record);
        Ok(())
    }
}

/// The REAL-provider slot, shipped UNCONFIGURED: no provider
/// is named, nothing is sent, and the roads that would use it
/// answer with [`NOT_SWITCHED_ON`]. When the founder chooses a
/// provider and puts its name in the config, a real
/// implementation takes this slot — until then this is the
/// honest whole story.
pub struct UnconfiguredPhoneProvider;

impl PhoneProvider for UnconfiguredPhoneProvider {
    fn switched_on(&self) -> bool {
        false
    }

    fn name(&self) -> &'static str {
        "none"
    }

    fn send_verification(&self, _number: &str, _code: &str, _now: u64) -> AppResult<()> {
        Err(NOT_SWITCHED_ON.to_string())
    }
}

/// Build the provider the config names: `"lab"` and only
/// `"lab"` turns the lab provider on; anything else — unset
/// above all — is the unconfigured slot. A shipped Core names
/// no provider, so a shipped Core sends nothing.
pub fn provider_from_config(
    config: &crate::config::CoreConfig,
    base_dir: Option<&std::path::Path>,
) -> std::sync::Arc<dyn PhoneProvider> {
    match config.phone_provider.as_deref().map(str::trim) {
        Some("lab") => {
            let dir = crate::paths::state_dir(base_dir).unwrap_or_else(|_| std::env::temp_dir());
            std::sync::Arc::new(LabPhoneProvider::new(dir.join(LAB_OUTBOX_FILE)))
        }
        _ => std::sync::Arc::new(UnconfiguredPhoneProvider),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_shapes_are_checked_in_plain_words() {
        assert_eq!(
            normalize_phone_number("+1 555 123 4567").unwrap(),
            "+15551234567"
        );
        assert_eq!(normalize_phone_number("5551234567").unwrap(), "+5551234567");
        assert!(normalize_phone_number("123").is_err());
        assert!(normalize_phone_number("call me maybe").is_err());
        assert!(normalize_phone_number("+1-800-FLOWERS").is_err());
        assert!(normalize_phone_number("").is_err());
    }

    #[test]
    fn last4_keeps_only_the_last_four_digits() {
        assert_eq!(last4("+15551234567"), "4567");
        assert_eq!(last4("+44 20 7946 0958"), "0958");
    }

    #[test]
    fn lab_code_is_deterministic_and_outbox_records_the_send() {
        let directory = tempfile::tempdir().expect("tempdir");
        let provider = LabPhoneProvider::new(directory.path().join(LAB_OUTBOX_FILE));
        let number = "+15551234567";
        let code = provider.deterministic_code(number).expect("lab code");
        assert_eq!(code, LabPhoneProvider::code_for(number));
        assert_eq!(code.len(), 6);
        assert!(code.chars().all(|c| c.is_ascii_digit()));
        provider
            .send_verification(number, &code, 123)
            .expect("lab send");
        let sent = provider.sent_texts();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].to, number);
        assert_eq!(sent[0].code, code);
        let file = crate::state_seal::read_to_string(directory.path().join(LAB_OUTBOX_FILE))
            .expect("outbox file");
        assert!(file.contains(number) && file.contains(&code));
    }

    #[test]
    fn unconfigured_provider_sends_nothing_and_says_so() {
        let provider = UnconfiguredPhoneProvider;
        assert!(!provider.switched_on());
        let error = provider
            .send_verification("+15551234567", "123456", 0)
            .expect_err("no send without a provider");
        assert_eq!(error, NOT_SWITCHED_ON);
    }
}
