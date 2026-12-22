//! Tip jars (founder 2026-12-18: "there needs to be monetization and
//! tips with real money... we can also incorporate bitcoin value for
//! value"). Each person may list how to tip them: a Lightning address,
//! a Bitcoin address, and up to four pay links of their own (a page
//! they already use). Tips go straight from the fan to the maker.
//!
//! Macksie never holds, routes or touches the money: this store keeps
//! only the public strings a person chose to show, so there is nothing
//! here to steal and no payment company in between. Real Macksie
//! credits wait for the founder's choice of a payment company.

use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap, fs, io::Write as _, os::unix::fs::OpenOptionsExt, path::PathBuf,
    sync::Mutex,
};

pub const MAX_LINKS: usize = 4;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PayLink {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct TipJar {
    #[serde(default)]
    pub lightning: String,
    #[serde(default)]
    pub bitcoin: String,
    #[serde(default)]
    pub links: Vec<PayLink>,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub updated_at_unix: u64,
}

impl TipJar {
    pub fn is_empty(&self) -> bool {
        self.lightning.is_empty() && self.bitcoin.is_empty() && self.links.is_empty()
    }
}

/// A Lightning address looks like an email: name@domain.tld.
fn clean_lightning(s: &str) -> Result<String, String> {
    let s = s.trim().to_lowercase();
    if s.is_empty() {
        return Ok(s);
    }
    let ok = s.len() <= 120
        && s.split_once('@').is_some_and(|(user, host)| {
            !user.is_empty()
                && user
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-+".contains(c))
                && host.contains('.')
                && !host.starts_with('.')
                && !host.ends_with('.')
                && host
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || ".-".contains(c))
        });
    if ok {
        Ok(s)
    } else {
        Err("A Lightning address looks like name@wallet.com.".to_string())
    }
}

fn clean_link(l: &PayLink) -> Result<PayLink, String> {
    let label: String = l
        .label
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(40)
        .collect();
    let url = l.url.trim();
    if !url.starts_with("https://")
        || url.len() > 300
        || url.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err("A pay link is a web address starting with https://".to_string());
    }
    let host = url[8..].split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() || !host.contains('.') || host.contains('@') {
        return Err("That pay link does not look right.".to_string());
    }
    Ok(PayLink {
        label: if label.is_empty() {
            host.trim_start_matches("www.").to_string()
        } else {
            label
        },
        url: url.to_string(),
    })
}

pub fn clean(jar: &TipJar, now: u64) -> Result<TipJar, String> {
    if jar.links.len() > MAX_LINKS {
        return Err(format!("Up to {MAX_LINKS} pay links."));
    }
    let bitcoin = jar.bitcoin.trim().to_string();
    if !bitcoin.is_empty() {
        crate::bank::validate_bank_address(&bitcoin)
            .map_err(|_| "That Bitcoin address does not look right.".to_string())?;
    }
    Ok(TipJar {
        lightning: clean_lightning(&jar.lightning)?,
        bitcoin,
        links: jar.links.iter().map(clean_link).collect::<Result<_, _>>()?,
        note: jar
            .note
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(200)
            .collect(),
        updated_at_unix: now,
    })
}

pub struct TipJars {
    path: Option<PathBuf>,
    data: Mutex<BTreeMap<String, TipJar>>,
}

impl TipJars {
    pub fn load(path: Option<PathBuf>) -> Self {
        let data = path
            .as_ref()
            .and_then(|p| crate::state_seal::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            path,
            data: Mutex::new(data),
        }
    }

    pub fn get(&self, name: &str) -> Option<TipJar> {
        self.data
            .lock()
            .ok()?
            .get(&name.trim().to_lowercase())
            .cloned()
    }

    pub fn set(&self, name: &str, jar: &TipJar, now: u64) -> Result<TipJar, String> {
        let jar = clean(jar, now)?;
        let mut data = self
            .data
            .lock()
            .map_err(|_| "The tip jars are busy.".to_string())?;
        let key = name.trim().to_lowercase();
        if jar.is_empty() {
            data.remove(&key);
        } else {
            data.insert(key, jar.clone());
        }
        if let Some(path) = &self.path {
            let bytes = serde_json::to_vec(&*data)
                .map_err(|e| format!("Could not save the tip jar: {e}"))?;
            let bytes = crate::state_seal::seal_for(path, &bytes)?; // sealed at rest (state_seal)
            let tmp = path.with_extension("json.tmp");
            let mut f = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&tmp)
                .map_err(|e| format!("Could not save the tip jar: {e}"))?;
            f.write_all(&bytes)
                .and_then(|_| f.sync_all())
                .map_err(|e| format!("Could not save the tip jar: {e}"))?;
            fs::rename(&tmp, path).map_err(|e| format!("Could not save the tip jar: {e}"))?;
        }
        Ok(jar)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tip_jar_keeps_only_clean_public_strings() {
        let jars = TipJars::load(None);
        let jar = TipJar {
            lightning: " Ann@Getalby.com ".into(),
            bitcoin: "bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh".into(),
            links: vec![PayLink {
                label: "".into(),
                url: "https://www.ko-fi.com/ann".into(),
            }],
            note: "Thank you\u{0007}!".into(),
            updated_at_unix: 0,
        };
        let saved = jars.set("Ann", &jar, 5).unwrap();
        assert_eq!(saved.lightning, "ann@getalby.com");
        assert_eq!(saved.links[0].label, "ko-fi.com");
        assert_eq!(saved.note, "Thank you!");
        assert_eq!(jars.get("ann").unwrap().updated_at_unix, 5);
        for bad in [
            TipJar {
                lightning: "not an address".into(),
                ..Default::default()
            },
            TipJar {
                bitcoin: "bc1q".into(),
                ..Default::default()
            },
            TipJar {
                links: vec![PayLink {
                    label: "x".into(),
                    url: "http://pay.example.com".into(),
                }],
                ..Default::default()
            },
            TipJar {
                links: vec![PayLink {
                    label: "x".into(),
                    url: "javascript:alert(1)".into(),
                }],
                ..Default::default()
            },
            TipJar {
                links: vec![PayLink {
                    label: "x".into(),
                    url: "https://user@evil".into(),
                }],
                ..Default::default()
            },
            TipJar {
                links: vec![PayLink::default(); 5],
                ..Default::default()
            },
        ] {
            assert!(jars.set("ann", &bad, 6).is_err(), "{bad:?}");
        }
        jars.set("ann", &TipJar::default(), 7).unwrap();
        assert!(jars.get("ann").is_none(), "an emptied jar is gone");
    }
}
