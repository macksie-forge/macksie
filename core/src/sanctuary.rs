use crate::error::AppResult;
use crate::paths::{state_dir, write_private_file, write_private_file_atomic};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Per-identity account protection rules. The Sanctuary module answers
/// questions that other modules ask — "can this identity be discovered?",
/// "can this identity receive a message from X?" — without leaking any
/// signal that the account belongs to a protected person.
///
/// # Privacy invariant
///
/// No API response from Sanctuary may include "child", "protected",
/// "minor", or any similar flag. An `Invisible` identity is
/// indistinguishable from a nonexistent one to external callers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SanctuaryPolicy {
    pub identity: String,
    pub public_discovery: DiscoveryPolicy,
    pub contact_policy: ContactPolicy,
    pub voice_policy: VoicePolicy,
    pub stream_policy: StreamPolicy,
    pub updated_at_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DiscoveryPolicy {
    Open,
    ApprovedContactsOnly,
    Invisible,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ContactPolicy {
    Open,
    ApprovedOnly,
    AllowList(Vec<String>),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VoicePolicy {
    Disabled,
    ApprovedOnly,
    Open,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StreamPolicy {
    Disabled,
    ApprovedOnly,
    Open,
}

impl Default for SanctuaryPolicy {
    fn default() -> Self {
        Self {
            identity: String::new(),
            public_discovery: DiscoveryPolicy::Invisible,
            contact_policy: ContactPolicy::AllowList(Vec::new()),
            voice_policy: VoicePolicy::Disabled,
            stream_policy: StreamPolicy::Disabled,
            updated_at_unix: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct SanctuaryFile {
    policies: Vec<SanctuaryPolicy>,
}

#[derive(Debug, Clone, Deserialize, Eq, PartialEq, Serialize)]
pub struct SanctuaryFeedPreferences {
    /// Empty means all Plaza topics; otherwise the feed is limited to these IDs.
    pub included_topic_ids: Vec<String>,
    pub muted_authors: Vec<String>,
    pub muted_phrases: Vec<String>,
    /// Restrict the private view to these author-selected language labels.
    /// Empty means all languages, including unlabeled posts.
    #[serde(default)]
    pub included_languages: Vec<String>,
    /// Content warnings are hidden by default in the personal view.
    #[serde(default = "default_hide_adult_content")]
    pub hide_adult_content: bool,
}

fn default_hide_adult_content() -> bool {
    true
}

impl Default for SanctuaryFeedPreferences {
    fn default() -> Self {
        Self {
            included_topic_ids: Vec::new(),
            muted_authors: Vec::new(),
            muted_phrases: Vec::new(),
            included_languages: Vec::new(),
            hide_adult_content: true,
        }
    }
}

impl SanctuaryFeedPreferences {
    pub fn validate(&self) -> AppResult<()> {
        if self.included_topic_ids.len() > 100
            || self.included_languages.len() > 30
            || self.muted_authors.len() > 500
            || self.muted_phrases.len() > 100
        {
            return Err("Sanctuary feed preference limit exceeded".to_string());
        }
        for (label, values, max_bytes) in [
            ("topic ID", &self.included_topic_ids, 256usize),
            ("muted author", &self.muted_authors, 256usize),
            ("muted phrase", &self.muted_phrases, 200usize),
            ("language", &self.included_languages, 35usize),
        ] {
            if values
                .iter()
                .any(|value| value.trim().is_empty() || value.len() > max_bytes)
            {
                return Err(format!(
                    "Sanctuary {label} must be nonempty and at most {max_bytes} bytes"
                ));
            }
        }
        Ok(())
    }
}

pub struct SanctuaryStore {
    path: PathBuf,
    feed_path: PathBuf,
    policies: Mutex<Vec<SanctuaryPolicy>>,
    feed_preferences: Mutex<SanctuaryFeedPreferences>,
}

pub fn load_sanctuary_store(base_dir: Option<&Path>) -> AppResult<SanctuaryStore> {
    let dir = state_dir(base_dir)?;
    SanctuaryStore::load_from_path(dir.join("sanctuary.json"))
}

impl SanctuaryStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let file = if path.exists() {
            let data = crate::state_seal::read_to_string(&path)
                .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
            serde_json::from_str::<SanctuaryFile>(&data)
                .map_err(|error| format!("Could not parse {}: {error}", path.display()))?
        } else {
            SanctuaryFile::default()
        };
        let feed_path = path.with_file_name(format!(
            "{}.feed.json",
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("sanctuary")
        ));
        let feed_preferences = if feed_path.exists() {
            let data = crate::state_seal::read_to_string(&feed_path)
                .map_err(|error| format!("Could not read {}: {error}", feed_path.display()))?;
            serde_json::from_str::<SanctuaryFeedPreferences>(&data)
                .map_err(|error| format!("Could not parse {}: {error}", feed_path.display()))?
        } else {
            SanctuaryFeedPreferences::default()
        };
        feed_preferences.validate()?;

        Ok(Self {
            path,
            feed_path,
            policies: Mutex::new(file.policies),
            feed_preferences: Mutex::new(feed_preferences),
        })
    }

    pub fn feed_preferences(&self) -> AppResult<SanctuaryFeedPreferences> {
        self.feed_preferences
            .lock()
            .map(|preferences| preferences.clone())
            .map_err(|_| "Sanctuary feed preference lock failed".to_string())
    }

    pub fn set_feed_preferences(
        &self,
        preferences: SanctuaryFeedPreferences,
    ) -> AppResult<SanctuaryFeedPreferences> {
        preferences.validate()?;
        let encoded = serde_json::to_vec_pretty(&preferences)
            .map_err(|error| format!("Could not serialize Sanctuary feed preferences: {error}"))?;
        let mut current = self
            .feed_preferences
            .lock()
            .map_err(|_| "Sanctuary feed preference lock failed".to_string())?;
        write_private_file_atomic(&self.feed_path, [encoded.as_slice(), b"\n"].concat())?;
        *current = preferences.clone();
        Ok(preferences)
    }

    fn save(&self) -> AppResult<()> {
        let policies = self
            .policies
            .lock()
            .map_err(|_| "Sanctuary lock failed".to_string())?
            .clone();

        let file = SanctuaryFile { policies };
        let json = serde_json::to_string_pretty(&file)
            .map_err(|error| format!("Could not serialize sanctuary: {error}"))?;

        write_private_file(&self.path, json)
    }

    pub fn get_policy(&self, identity: &str) -> SanctuaryPolicy {
        let policies = match self.policies.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };

        policies
            .iter()
            .find(|p| p.identity == identity)
            .cloned()
            .unwrap_or_else(|| SanctuaryPolicy {
                identity: identity.to_string(),
                ..SanctuaryPolicy::default()
            })
    }

    pub fn set_policy(&self, policy: SanctuaryPolicy) -> AppResult<()> {
        let mut policies = self
            .policies
            .lock()
            .map_err(|_| "Sanctuary lock failed".to_string())?;

        if let Some(existing) = policies.iter_mut().find(|p| p.identity == policy.identity) {
            *existing = policy;
        } else {
            policies.push(policy);
        }

        drop(policies);
        self.save()
    }

    pub fn is_discoverable_by(&self, target_identity: &str, caller_identity: Option<&str>) -> bool {
        let policy = self.get_policy(target_identity);
        match policy.public_discovery {
            DiscoveryPolicy::Open => true,
            DiscoveryPolicy::ApprovedContactsOnly => caller_identity.is_some(),
            DiscoveryPolicy::Invisible => false,
        }
    }

    pub fn can_receive_from(&self, target_identity: &str, sender_identity: &str) -> bool {
        let policy = self.get_policy(target_identity);
        match &policy.contact_policy {
            ContactPolicy::Open => true,
            ContactPolicy::ApprovedOnly => false,
            ContactPolicy::AllowList(allowed) => allowed.iter().any(|id| id == sender_identity),
        }
    }

    pub fn can_join_voice(&self, identity: &str) -> bool {
        let policy = self.get_policy(identity);
        matches!(
            policy.voice_policy,
            VoicePolicy::Open | VoicePolicy::ApprovedOnly
        )
    }

    pub fn can_view_stream_from(&self, viewer_identity: &str, _host_identity: &str) -> bool {
        let policy = self.get_policy(viewer_identity);
        match policy.stream_policy {
            StreamPolicy::Disabled => false,
            StreamPolicy::ApprovedOnly => true,
            StreamPolicy::Open => true,
        }
    }

    pub fn is_invisible(&self, identity: &str) -> bool {
        let policy = self.get_policy(identity);
        policy.public_discovery == DiscoveryPolicy::Invisible
    }

    pub fn remove_contact_from_allowlists(&self, contact_identity: &str) -> AppResult<()> {
        let mut policies = self
            .policies
            .lock()
            .map_err(|_| "Sanctuary lock failed".to_string())?;

        let mut changed = false;
        for policy in policies.iter_mut() {
            if let ContactPolicy::AllowList(ref mut allowed) = policy.contact_policy {
                let len = allowed.len();
                allowed.retain(|id| id != contact_identity);
                if allowed.len() != len {
                    changed = true;
                }
            }
        }

        drop(policies);
        if changed {
            self.save()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store() -> SanctuaryStore {
        let path =
            std::env::temp_dir().join(format!("sanctuary-test-{}.json", uuid::Uuid::new_v4()));
        SanctuaryStore::load_from_path(path).unwrap()
    }

    #[test]
    fn default_policy_is_most_restrictive() {
        let store = temp_store();
        let policy = store.get_policy("anyone@example.com");
        assert_eq!(policy.public_discovery, DiscoveryPolicy::Invisible);
        assert_eq!(
            policy.contact_policy,
            ContactPolicy::AllowList(Vec::<String>::new())
        );
        assert_eq!(policy.voice_policy, VoicePolicy::Disabled);
        assert_eq!(policy.stream_policy, StreamPolicy::Disabled);
    }

    #[test]
    fn invisible_identity_not_discoverable() {
        let store = temp_store();
        assert!(!store.is_discoverable_by("hidden@example.com", Some("observer@example.com")));
        assert!(!store.is_discoverable_by("hidden@example.com", None));
    }

    #[test]
    fn open_identity_is_discoverable() {
        let store = temp_store();
        store
            .set_policy(SanctuaryPolicy {
                identity: "public@example.com".to_string(),
                public_discovery: DiscoveryPolicy::Open,
                ..SanctuaryPolicy::default()
            })
            .unwrap();
        assert!(store.is_discoverable_by("public@example.com", Some("anyone")));
        assert!(store.is_discoverable_by("public@example.com", None));
    }

    #[test]
    fn approved_contacts_only_rejects_anonymous() {
        let store = temp_store();
        store
            .set_policy(SanctuaryPolicy {
                identity: "semi@example.com".to_string(),
                public_discovery: DiscoveryPolicy::ApprovedContactsOnly,
                ..SanctuaryPolicy::default()
            })
            .unwrap();
        assert!(!store.is_discoverable_by("semi@example.com", None));
        assert!(store.is_discoverable_by("semi@example.com", Some("friend@example.com")));
    }

    #[test]
    fn allow_list_only_permits_listed() {
        let store = temp_store();
        store
            .set_policy(SanctuaryPolicy {
                identity: "picky@example.com".to_string(),
                contact_policy: ContactPolicy::AllowList(vec!["alice@example.com".to_string()]),
                ..SanctuaryPolicy::default()
            })
            .unwrap();
        assert!(store.can_receive_from("picky@example.com", "alice@example.com"));
        assert!(!store.can_receive_from("picky@example.com", "bob@example.com"));
    }

    #[test]
    fn open_contact_policy_allows_anyone() {
        let store = temp_store();
        store
            .set_policy(SanctuaryPolicy {
                identity: "friendly@example.com".to_string(),
                contact_policy: ContactPolicy::Open,
                ..SanctuaryPolicy::default()
            })
            .unwrap();
        assert!(store.can_receive_from("friendly@example.com", "anyone"));
    }

    #[test]
    fn approved_only_rejects_unknown_senders() {
        let store = temp_store();
        store
            .set_policy(SanctuaryPolicy {
                identity: "hidden@example.com".to_string(),
                contact_policy: ContactPolicy::ApprovedOnly,
                ..SanctuaryPolicy::default()
            })
            .unwrap();
        assert!(!store.can_receive_from("hidden@example.com", "anyone"));
        assert!(!store.can_receive_from("hidden@example.com", "alice@example.com"));
    }

    #[test]
    fn voice_disabled_rejects() {
        let store = temp_store();
        assert!(!store.can_join_voice("muted@example.com"));
    }

    #[test]
    fn voice_open_allows() {
        let store = temp_store();
        store
            .set_policy(SanctuaryPolicy {
                identity: "loud@example.com".to_string(),
                voice_policy: VoicePolicy::Open,
                ..SanctuaryPolicy::default()
            })
            .unwrap();
        assert!(store.can_join_voice("loud@example.com"));
    }

    #[test]
    fn stream_disabled_rejects() {
        let store = temp_store();
        assert!(!store.can_view_stream_from("nowatch@example.com", "host@example.com"));
    }

    #[test]
    fn stream_approved_only_allows() {
        let store = temp_store();
        store
            .set_policy(SanctuaryPolicy {
                identity: "viewer@example.com".to_string(),
                stream_policy: StreamPolicy::ApprovedOnly,
                ..SanctuaryPolicy::default()
            })
            .unwrap();
        assert!(store.can_view_stream_from("viewer@example.com", "host@example.com"));
    }

    #[test]
    fn policy_persists_across_reload() {
        let path =
            std::env::temp_dir().join(format!("sanctuary-persist-{}.json", uuid::Uuid::new_v4()));
        {
            let store = SanctuaryStore::load_from_path(path.clone()).unwrap();
            store
                .set_policy(SanctuaryPolicy {
                    identity: "persist@example.com".to_string(),
                    public_discovery: DiscoveryPolicy::Open,
                    contact_policy: ContactPolicy::Open,
                    voice_policy: VoicePolicy::Open,
                    stream_policy: StreamPolicy::Open,
                    updated_at_unix: 1234567890,
                })
                .unwrap();
        }
        let store = SanctuaryStore::load_from_path(path).unwrap();
        let policy = store.get_policy("persist@example.com");
        assert_eq!(policy.public_discovery, DiscoveryPolicy::Open);
        assert_eq!(policy.contact_policy, ContactPolicy::Open);
        assert_eq!(policy.voice_policy, VoicePolicy::Open);
        assert_eq!(policy.stream_policy, StreamPolicy::Open);
        assert_eq!(policy.updated_at_unix, 1234567890);
    }

    #[test]
    fn remove_contact_from_allowlists() {
        let store = temp_store();
        store
            .set_policy(SanctuaryPolicy {
                identity: "a@example.com".to_string(),
                contact_policy: ContactPolicy::AllowList(vec![
                    "bob@example.com".to_string(),
                    "carol@example.com".to_string(),
                ]),
                ..SanctuaryPolicy::default()
            })
            .unwrap();
        store
            .set_policy(SanctuaryPolicy {
                identity: "b@example.com".to_string(),
                contact_policy: ContactPolicy::AllowList(vec!["bob@example.com".to_string()]),
                ..SanctuaryPolicy::default()
            })
            .unwrap();

        store
            .remove_contact_from_allowlists("bob@example.com")
            .unwrap();

        let policy_a = store.get_policy("a@example.com");
        if let ContactPolicy::AllowList(ref allowed) = policy_a.contact_policy {
            assert_eq!(allowed, &vec!["carol@example.com".to_string()]);
        } else {
            panic!("Expected AllowList");
        }

        let policy_b = store.get_policy("b@example.com");
        if let ContactPolicy::AllowList(ref allowed) = policy_b.contact_policy {
            assert!(allowed.is_empty());
        } else {
            panic!("Expected AllowList");
        }
    }

    #[test]
    fn is_invisible_helpers() {
        let store = temp_store();
        assert!(store.is_invisible("nobody@example.com"));

        store
            .set_policy(SanctuaryPolicy {
                identity: "somebody@example.com".to_string(),
                public_discovery: DiscoveryPolicy::Open,
                ..SanctuaryPolicy::default()
            })
            .unwrap();
        assert!(!store.is_invisible("somebody@example.com"));
    }
}
