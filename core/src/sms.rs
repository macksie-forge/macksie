//! Texts (SMS) in Talk, through Telnyx (founder 2026-12-16: "Telnyx
//! Macksie number"; 2026-12-18: phone numbers come with a seat at the
//! Round Table, maybe sold cheaply later).
//!
//! Each Macksie number belongs to exactly one member, named in the Core's
//! config (`telnyx_numbers`: number -> member). That member reads and
//! sends that number's texts; nobody else does. The API key lives in a
//! file named by `telnyx_api_key_file` (never in the repo, never in
//! core.json itself). Inbound texts arrive at the webhook only when
//! Telnyx's Ed25519 signature over `timestamp|body` checks out against
//! `telnyx_public_key`, and the timestamp is within five minutes.
//!
//! Unset config means texts are simply not on: every road says so
//! plainly, nothing is faked.

use base64::{Engine as _, engine::general_purpose::STANDARD as B64};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap, fs, io::Write as _, os::unix::fs::OpenOptionsExt, path::PathBuf,
    sync::Mutex,
};

pub const MAX_TEXT: usize = 1600;
pub const MAX_PER_NUMBER: usize = 20_000;
pub const SIGNATURE_WINDOW: u64 = 300;
const TELNYX_MESSAGES: &str = "https://api.telnyx.com/v2/messages";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Text {
    pub id: String,
    /// Our Macksie number.
    pub ours: String,
    /// The other side's number.
    pub peer: String,
    /// "in" or "out".
    pub dir: String,
    pub body: String,
    pub at_unix: u64,
    #[serde(default)]
    pub status: String,
}

#[derive(Default, Serialize, Deserialize)]
struct Data {
    #[serde(default)]
    texts: BTreeMap<String, Vec<Text>>,
}

pub struct SmsDesk {
    path: Option<PathBuf>,
    data: Mutex<Data>,
    /// number -> member
    numbers: BTreeMap<String, String>,
    api_key: Option<String>,
    public_key: Option<VerifyingKey>,
    http: reqwest::Client,
}

/// "+1 (850) 555-0100" -> "+18505550100". A number without a plus is
/// read as North American when it has 10 digits.
pub fn normalize(number: &str) -> Option<String> {
    let digits: String = number.chars().filter(|c| c.is_ascii_digit()).collect();
    let plus = number.trim_start().starts_with('+');
    let full = if plus {
        digits
    } else if digits.len() == 10 {
        format!("1{digits}")
    } else {
        digits
    };
    (8..=15).contains(&full.len()).then(|| format!("+{full}"))
}

fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// A thread: the other side and its texts, newest last.
#[derive(Debug, Clone, Serialize)]
pub struct Thread {
    pub ours: String,
    pub peer: String,
    pub last_at_unix: u64,
    pub texts: Vec<Text>,
}

impl SmsDesk {
    pub fn new(
        path: Option<PathBuf>,
        numbers: &BTreeMap<String, String>,
        api_key_file: Option<&str>,
        public_key: Option<&str>,
        http: reqwest::Client,
    ) -> Self {
        let data = path
            .as_ref()
            .and_then(|p| crate::state_seal::read(p).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let numbers = numbers
            .iter()
            .filter_map(|(n, m)| Some((normalize(n)?, m.trim().to_lowercase())))
            .collect();
        let api_key = api_key_file
            .and_then(|f| crate::state_seal::read_to_string(f).ok())
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty());
        let public_key = public_key
            .and_then(|k| B64.decode(k.trim()).ok())
            .and_then(|bytes| <[u8; 32]>::try_from(bytes.as_slice()).ok())
            .and_then(|bytes| VerifyingKey::from_bytes(&bytes).ok());
        Self {
            path,
            data: Mutex::new(data),
            numbers,
            api_key,
            public_key,
            http,
        }
    }

    fn save(&self, data: &Data) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let bytes = serde_json::to_vec(data).map_err(|e| e.to_string())?;
        let temp = path.with_extension("json.tmp");
        let mut file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(&temp)
            .map_err(|e| format!("Could not save texts: {e}"))?;
        file.write_all(&bytes)
            .map_err(|e| format!("Could not save texts: {e}"))?;
        file.sync_all().ok();
        fs::rename(&temp, path).map_err(|e| format!("Could not save texts: {e}"))
    }

    /// The member's own Macksie numbers.
    pub fn numbers_of(&self, member: &str) -> Vec<String> {
        let member = member.trim().to_lowercase();
        self.numbers
            .iter()
            .filter(|(_, m)| **m == member)
            .map(|(n, _)| n.clone())
            .collect()
    }

    pub fn can_send(&self) -> bool {
        self.api_key.is_some()
    }

    pub fn can_receive(&self) -> bool {
        self.public_key.is_some()
    }

    /// Threads on the member's numbers, most recent first.
    pub fn threads(&self, member: &str) -> Vec<Thread> {
        let mine = self.numbers_of(member);
        let data = self.data.lock().expect("sms lock");
        let mut by: BTreeMap<(String, String), Vec<Text>> = BTreeMap::new();
        for number in &mine {
            for t in data.texts.get(number).into_iter().flatten() {
                by.entry((t.ours.clone(), t.peer.clone()))
                    .or_default()
                    .push(t.clone());
            }
        }
        let mut out: Vec<Thread> = by
            .into_iter()
            .map(|((ours, peer), mut texts)| {
                texts.sort_by_key(|t| t.at_unix);
                let last = texts.last().map(|t| t.at_unix).unwrap_or(0);
                Thread {
                    ours,
                    peer,
                    last_at_unix: last,
                    texts,
                }
            })
            .collect();
        out.sort_by(|a, b| b.last_at_unix.cmp(&a.last_at_unix));
        out
    }

    fn keep(&self, text: Text) -> Result<Text, String> {
        let mut data = self
            .data
            .lock()
            .map_err(|_| "Texts are busy.".to_string())?;
        let list = data.texts.entry(text.ours.clone()).or_default();
        list.push(text.clone());
        if list.len() > MAX_PER_NUMBER {
            let extra = list.len() - MAX_PER_NUMBER;
            list.drain(0..extra);
        }
        self.save(&data)?;
        Ok(text)
    }

    /// Check a send before anything leaves: the member owns `from`, `to`
    /// is a number, the words fit.
    pub fn check_send(
        &self,
        member: &str,
        from: Option<&str>,
        to: &str,
        body: &str,
    ) -> Result<(String, String, String), String> {
        let mine = self.numbers_of(member);
        if mine.is_empty() {
            return Err(
                "You have no Macksie number yet. Numbers come with a seat at the Round Table."
                    .to_string(),
            );
        }
        let from = match from {
            Some(f) => normalize(f)
                .filter(|f| mine.contains(f))
                .ok_or("That number is not yours.".to_string())?,
            None => mine[0].clone(),
        };
        let to = normalize(to).ok_or("That is not a phone number.".to_string())?;
        let body = body.trim();
        if body.is_empty() {
            return Err("Write something first.".to_string());
        }
        if body.chars().count() > MAX_TEXT {
            return Err(format!("A text holds up to {MAX_TEXT} characters."));
        }
        if !self.can_send() {
            return Err("Texts are not switched on yet: the house has no Telnyx key.".to_string());
        }
        Ok((from, to, body.to_string()))
    }

    /// Send through Telnyx, then keep it. The words leave the house only
    /// here, to Telnyx, as any text message must.
    pub async fn send(
        &self,
        member: &str,
        from: Option<&str>,
        to: &str,
        body: &str,
        now: u64,
    ) -> Result<Text, String> {
        let (from, to, body) = self.check_send(member, from, to, body)?;
        let key = self.api_key.clone().unwrap_or_default();
        let response = self
            .http
            .post(TELNYX_MESSAGES)
            .bearer_auth(key)
            .json(&serde_json::json!({ "from": from, "to": to, "text": body }))
            .send()
            .await
            .map_err(|_| "Telnyx could not be reached just now.".to_string())?;
        let status = response.status();
        if !status.is_success() {
            let detail: serde_json::Value = response.json().await.unwrap_or_default();
            let words = detail["errors"][0]["detail"]
                .as_str()
                .unwrap_or("the text was refused");
            return Err(format!("Telnyx refused the text: {words}"));
        }
        self.keep(Text {
            id: new_id(),
            ours: from,
            peer: to,
            dir: "out".into(),
            body,
            at_unix: now,
            status: "sent".into(),
        })
    }

    /// Verify a Telnyx webhook: Ed25519 over `timestamp|body`, fresh.
    pub fn verify(
        &self,
        signature_b64: &str,
        timestamp: &str,
        body: &[u8],
        now: u64,
    ) -> Result<(), String> {
        let key = self
            .public_key
            .as_ref()
            .ok_or("Texts are not switched on yet.".to_string())?;
        let ts: u64 = timestamp
            .trim()
            .parse()
            .map_err(|_| "Bad timestamp.".to_string())?;
        if now.abs_diff(ts) > SIGNATURE_WINDOW {
            return Err("Stale webhook.".to_string());
        }
        let sig_bytes = B64
            .decode(signature_b64.trim())
            .map_err(|_| "Bad signature.".to_string())?;
        let sig = Signature::from_slice(&sig_bytes).map_err(|_| "Bad signature.".to_string())?;
        let mut signed = Vec::with_capacity(timestamp.len() + 1 + body.len());
        signed.extend_from_slice(timestamp.trim().as_bytes());
        signed.push(b'|');
        signed.extend_from_slice(body);
        key.verify(&signed, &sig)
            .map_err(|_| "Bad signature.".to_string())
    }

    /// Take a verified `message.received` event. Other events, and texts
    /// to numbers that are not ours, are ignored (answered, not kept).
    pub fn receive(
        &self,
        event: &serde_json::Value,
        now: u64,
    ) -> Result<Option<(String, Text)>, String> {
        let data = &event["data"];
        if data["event_type"].as_str() != Some("message.received") {
            return Ok(None);
        }
        let p = &data["payload"];
        let from = p["from"]["phone_number"].as_str().and_then(normalize);
        let to = p["to"][0]["phone_number"].as_str().and_then(normalize);
        let (Some(peer), Some(ours)) = (from, to) else {
            return Ok(None);
        };
        let Some(member) = self.numbers.get(&ours).cloned() else {
            return Ok(None);
        };
        let body: String = p["text"]
            .as_str()
            .unwrap_or("")
            .chars()
            .take(MAX_TEXT)
            .collect();
        let text = self.keep(Text {
            id: new_id(),
            ours,
            peer,
            dir: "in".into(),
            body,
            at_unix: now,
            status: "received".into(),
        })?;
        Ok(Some((member, text)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn desk(public: Option<&str>) -> SmsDesk {
        let mut numbers = BTreeMap::new();
        numbers.insert("+1 850 555 0100".to_string(), "Maxwell".to_string());
        SmsDesk::new(None, &numbers, None, public, reqwest::Client::new())
    }

    #[test]
    fn numbers_normalize_and_belong_to_one_member() {
        assert_eq!(normalize("(850) 555-0100").as_deref(), Some("+18505550100"));
        assert_eq!(
            normalize("+44 20 7946 0958").as_deref(),
            Some("+442079460958")
        );
        assert!(normalize("123").is_none());
        let d = desk(None);
        assert_eq!(d.numbers_of("maxwell"), vec!["+18505550100"]);
        assert!(d.numbers_of("alyssa").is_empty());
        assert!(
            d.check_send("alyssa", None, "+15551234567", "hi")
                .unwrap_err()
                .contains("no Macksie number")
        );
        assert!(
            d.check_send("maxwell", Some("+15550000000"), "+15551234567", "hi")
                .unwrap_err()
                .contains("not yours")
        );
        assert!(
            d.check_send("maxwell", None, "+15551234567", "hi")
                .unwrap_err()
                .contains("not switched on"),
            "no key, no send"
        );
    }

    #[test]
    fn only_signed_fresh_webhooks_are_taken_and_only_for_our_numbers() {
        let signing = SigningKey::from_bytes(&[7u8; 32]);
        let public = B64.encode(signing.verifying_key().to_bytes());
        let d = desk(Some(&public));
        let body = br#"{"data":{"event_type":"message.received","payload":{"from":{"phone_number":"+15551234567"},"to":[{"phone_number":"+18505550100"}],"text":"hello"}}}"#;
        let ts = "1800000000";
        let mut signed = ts.as_bytes().to_vec();
        signed.push(b'|');
        signed.extend_from_slice(body);
        let sig = B64.encode(signing.sign(&signed).to_bytes());
        assert!(d.verify(&sig, ts, body, 1_800_000_010).is_ok());
        assert!(
            d.verify(&sig, ts, body, 1_800_000_000 + SIGNATURE_WINDOW + 1)
                .is_err(),
            "stale refused"
        );
        assert!(
            d.verify(&sig, ts, b"{}", 1_800_000_010).is_err(),
            "tampered refused"
        );
        let event: serde_json::Value = serde_json::from_slice(body).unwrap();
        let (member, text) = d.receive(&event, 5).unwrap().unwrap();
        assert_eq!(member, "maxwell");
        assert_eq!(text.body, "hello");
        let threads = d.threads("maxwell");
        assert_eq!(threads.len(), 1);
        assert_eq!(threads[0].peer, "+15551234567");
        assert!(d.threads("alyssa").is_empty());
        let stranger: serde_json::Value = serde_json::from_str(r#"{"data":{"event_type":"message.received","payload":{"from":{"phone_number":"+15551234567"},"to":[{"phone_number":"+19999999999"}],"text":"x"}}}"#).unwrap();
        assert!(d.receive(&stranger, 6).unwrap().is_none());
    }
}
