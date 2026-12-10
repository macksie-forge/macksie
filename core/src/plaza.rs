//! Plaza — the public forum primitive from the medieval module vision:
//! topics founded and ruled by whoever creates them (each founder a knight
//! or dame of their own topic — no kings here, and no one central admin), posts within a topic, and a distinct "troll flag"
//! signal separate from an ordinary downvote.
//!
//! Deliberately narrow, same posture as `value.rs`/`compute.rs`: signed data
//! model and file persistence only. No feed ranking, no moderation actions,
//! no charter enforcement — those are Round Table/governance concerns this
//! module can be wired to later, not duplicated here.

use crate::{crypto::DeviceKeys, error::AppResult};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const PLAZA_PROTOCOL_VERSION: u8 = 1;
pub const PLAZA_POST_PROTOCOL_VERSION: u8 = 2;
/// Post protocol v3 (Run #10, Lane C): a post may name the post it
/// replies to. Only a reply carries v3; every older post keeps its
/// own version and its own proof, byte for byte.
pub const PLAZA_POST_REPLY_PROTOCOL_VERSION: u8 = 3;
/// The words a refused Plaza author name is answered with (run
/// #22): the speaking roads sign as the Plaza publisher, or as
/// the member this house serves when a request names them —
/// never as anyone else.
pub const PLAZA_AUTHOR_WORDS: &str = "This house can only post on the Plaza as its own people: the Plaza publisher, or the member this house serves. Name one of them, or leave the name out to post as the publisher.";
const MAX_TOPIC_NAME_BYTES: usize = 128;
const MAX_TOPIC_RULES_BYTES: usize = 8 * 1024;
const MAX_POST_BODY_BYTES: usize = 16 * 1024;
/// The most posts one page request may ask for. A larger `limit` is
/// clamped to this, so a caller cannot pull a huge topic in one go.
pub const MAX_POSTS_PAGE_LIMIT: usize = 500;

/// The page a caller gets when they name no limit at all
/// (phase 6): bounded like every other page, so omitting `limit`
/// can no longer pull a whole topic in one answer.
pub const DEFAULT_POSTS_PAGE_LIMIT: usize = 100;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SignedTopic {
    pub protocol_version: u8,
    pub topic_id: String,
    pub name: String,
    pub founder_identity: String,
    pub rules: String,
    pub created_at_unix: u64,
    pub signature: String,
}

#[derive(Serialize)]
struct TopicProof<'a> {
    protocol_version: u8,
    topic_id: &'a str,
    name: &'a str,
    founder_identity: &'a str,
    rules: &'a str,
    created_at_unix: u64,
}

impl SignedTopic {
    pub fn signed(
        name: String,
        founder_identity: String,
        rules: String,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Self> {
        require_label(&name, "Topic name", MAX_TOPIC_NAME_BYTES)?;
        if rules.len() > MAX_TOPIC_RULES_BYTES {
            return Err(format!(
                "Topic rules exceed {MAX_TOPIC_RULES_BYTES} byte limit"
            ));
        }
        let mut topic = Self {
            protocol_version: PLAZA_PROTOCOL_VERSION,
            topic_id: Uuid::new_v4().to_string(),
            name,
            founder_identity,
            rules,
            created_at_unix,
            signature: String::new(),
        };
        topic.signature = keys.sign_base64(&topic.proof_bytes()?);
        Ok(topic)
    }

    pub fn verify(&self, founder_public_key_base64: &str) -> AppResult<()> {
        verify_signature(
            founder_public_key_base64,
            &self.signature,
            &self.proof_bytes()?,
            "Topic",
        )
    }

    fn proof_bytes(&self) -> AppResult<Vec<u8>> {
        serde_json::to_vec(&TopicProof {
            protocol_version: self.protocol_version,
            topic_id: &self.topic_id,
            name: &self.name,
            founder_identity: &self.founder_identity,
            rules: &self.rules,
            created_at_unix: self.created_at_unix,
        })
        .map_err(|error| format!("Could not serialize topic proof: {error}"))
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SignedPost {
    pub protocol_version: u8,
    pub post_id: String,
    pub topic_id: String,
    /// The post this post replies to (Run #10, Lane C): the boards
    /// reply road. `None` — and absent from the record — for every
    /// top-level post, including every post written before replies
    /// existed, so old board posts load and render exactly as
    /// before. Part of the signed proof on v3 posts only, in the
    /// same conditional shape v2 gave the language and adult
    /// labels, so a v1/v2 post's proof never changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_post_id: Option<String>,
    pub author_identity: String,
    pub body: String,
    /// Author-selected BCP-47 language label; absent means unlabelled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Explicit adult-content label. This is a user-facing content warning,
    /// not an age-verification or legal-compliance signal.
    #[serde(default, skip_serializing_if = "is_false")]
    pub adult_content: bool,
    pub created_at_unix: u64,
    pub signature: String,
    /// The demotion mask's mark (MODERATION.md §2.5): a post by
    /// a demoted member is born held — kept in the record,
    /// withheld from public reads — until a seated Table
    /// member places it. Not part of the signed proof: holding
    /// is the Table's act on the post, never the author's
    /// words, so the author's signature stands untouched.
    /// Absent (false) in every post written before demotion
    /// existed.
    #[serde(default)]
    pub held: bool,
    /// The seated member who placed a held post, named on the
    /// post itself — placement is attributed, like every Table
    /// act.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placed_by: Option<String>,
    /// The seated member who refused a held post. A refused
    /// post stays held; the refusal is the record's, in the
    /// open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused_by: Option<String>,
}

#[derive(Serialize)]
struct PostProof<'a> {
    protocol_version: u8,
    post_id: &'a str,
    topic_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    parent_post_id: Option<&'a str>,
    author_identity: &'a str,
    body: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    language: Option<&'a str>,
    #[serde(skip_serializing_if = "is_false")]
    adult_content: bool,
    created_at_unix: u64,
}

impl SignedPost {
    pub fn signed(
        topic_id: String,
        author_identity: String,
        body: String,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Self> {
        Self::signed_labeled(
            topic_id,
            author_identity,
            body,
            None,
            false,
            created_at_unix,
            keys,
        )
    }

    pub fn signed_labeled(
        topic_id: String,
        author_identity: String,
        body: String,
        language: Option<String>,
        adult_content: bool,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Self> {
        if body.trim().is_empty() || body.len() > MAX_POST_BODY_BYTES {
            return Err(format!(
                "Post body must be between 1 and {MAX_POST_BODY_BYTES} bytes"
            ));
        }
        let language = language.map(|value| value.trim().to_ascii_lowercase());
        if language.as_deref().is_some_and(|value| {
            value.is_empty()
                || value.len() > 35
                || !value
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                || value.starts_with('-')
                || value.ends_with('-')
        }) {
            return Err("Language must be a valid short BCP-47-style label".to_string());
        }
        let mut post = Self {
            protocol_version: if language.is_some() || adult_content {
                PLAZA_POST_PROTOCOL_VERSION
            } else {
                PLAZA_PROTOCOL_VERSION
            },
            post_id: Uuid::new_v4().to_string(),
            topic_id,
            parent_post_id: None,
            author_identity,
            body,
            language,
            adult_content,
            created_at_unix,
            signature: String::new(),
            held: false,
            placed_by: None,
            refused_by: None,
        };
        post.signature = keys.sign_base64(&post.proof_bytes()?);
        Ok(post)
    }

    /// A signed reply to another post in the same topic (Run #10,
    /// Lane C). The reply is a post in its own right — it stands
    /// in the topic's list, carries the demotion hold exactly like
    /// a top-level post, and names its parent in its signed proof
    /// (protocol v3). Replies stand one level deep, as comments do
    /// everywhere in the kingdom: the store refuses a reply whose
    /// parent is itself a reply.
    pub fn signed_reply(
        topic_id: String,
        parent_post_id: String,
        author_identity: String,
        body: String,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Self> {
        let mut post = Self::signed(topic_id, author_identity, body, created_at_unix, keys)?;
        post.parent_post_id = Some(parent_post_id);
        post.protocol_version = PLAZA_POST_REPLY_PROTOCOL_VERSION;
        post.signature = keys.sign_base64(&post.proof_bytes()?);
        Ok(post)
    }

    pub fn verify(&self, author_public_key_base64: &str) -> AppResult<()> {
        verify_signature(
            author_public_key_base64,
            &self.signature,
            &self.proof_bytes()?,
            "Post",
        )
    }

    fn proof_bytes(&self) -> AppResult<Vec<u8>> {
        serde_json::to_vec(&PostProof {
            protocol_version: self.protocol_version,
            post_id: &self.post_id,
            topic_id: &self.topic_id,
            parent_post_id: if self.protocol_version >= PLAZA_POST_REPLY_PROTOCOL_VERSION {
                self.parent_post_id.as_deref()
            } else {
                None
            },
            author_identity: &self.author_identity,
            body: &self.body,
            language: if self.protocol_version >= PLAZA_POST_PROTOCOL_VERSION {
                self.language.as_deref()
            } else {
                None
            },
            adult_content: self.protocol_version >= PLAZA_POST_PROTOCOL_VERSION
                && self.adult_content,
            created_at_unix: self.created_at_unix,
        })
        .map_err(|error| format!("Could not serialize post proof: {error}"))
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// A distinct "this is trolling" signal — separate from an ordinary
/// downvote, tracked publicly, played for fun rather than punishment (per
/// the vision: a troll score is a social signal, not a moderation action).
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SignedTrollFlag {
    pub protocol_version: u8,
    pub flag_id: String,
    pub post_id: String,
    pub flagged_identity: String,
    pub flagger_identity: String,
    pub created_at_unix: u64,
    pub signature: String,
}

#[derive(Serialize)]
struct TrollFlagProof<'a> {
    protocol_version: u8,
    flag_id: &'a str,
    post_id: &'a str,
    flagged_identity: &'a str,
    flagger_identity: &'a str,
    created_at_unix: u64,
}

impl SignedTrollFlag {
    pub fn signed(
        post: &SignedPost,
        flagger_identity: String,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Self> {
        if flagger_identity == post.author_identity {
            return Err("Cannot troll-flag your own post".to_string());
        }
        let mut flag = Self {
            protocol_version: PLAZA_PROTOCOL_VERSION,
            flag_id: Uuid::new_v4().to_string(),
            post_id: post.post_id.clone(),
            flagged_identity: post.author_identity.clone(),
            flagger_identity,
            created_at_unix,
            signature: String::new(),
        };
        flag.signature = keys.sign_base64(&flag.proof_bytes()?);
        Ok(flag)
    }

    fn proof_bytes(&self) -> AppResult<Vec<u8>> {
        serde_json::to_vec(&TrollFlagProof {
            protocol_version: self.protocol_version,
            flag_id: &self.flag_id,
            post_id: &self.post_id,
            flagged_identity: &self.flagged_identity,
            flagger_identity: &self.flagger_identity,
            created_at_unix: self.created_at_unix,
        })
        .map_err(|error| format!("Could not serialize troll flag proof: {error}"))
    }
}

const MAX_COMMENT_BODY_BYTES: usize = 8 * 1024;

/// A signed reply to a post or another comment. `parent_comment_id` is
/// `None` for top-level replies to the post itself, forming a two-level
/// thread (post → comments → replies) that mirrors the milestone's
/// "posts, comments, replies" requirement without unbounded nesting.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SignedComment {
    pub protocol_version: u8,
    pub comment_id: String,
    pub post_id: String,
    pub parent_comment_id: Option<String>,
    pub author_identity: String,
    pub body: String,
    pub created_at_unix: u64,
    pub signature: String,
}

#[derive(Serialize)]
struct CommentProof<'a> {
    protocol_version: u8,
    comment_id: &'a str,
    post_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    parent_comment_id: Option<&'a str>,
    author_identity: &'a str,
    body: &'a str,
    created_at_unix: u64,
}

impl SignedComment {
    pub fn signed(
        post_id: String,
        parent_comment_id: Option<String>,
        author_identity: String,
        body: String,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<Self> {
        if body.trim().is_empty() || body.len() > MAX_COMMENT_BODY_BYTES {
            return Err(format!(
                "Comment body must be between 1 and {MAX_COMMENT_BODY_BYTES} bytes"
            ));
        }
        let mut comment = Self {
            protocol_version: PLAZA_PROTOCOL_VERSION,
            comment_id: Uuid::new_v4().to_string(),
            post_id,
            parent_comment_id,
            author_identity,
            body,
            created_at_unix,
            signature: String::new(),
        };
        comment.signature = keys.sign_base64(&comment.proof_bytes()?);
        Ok(comment)
    }

    pub fn verify(&self, author_public_key_base64: &str) -> AppResult<()> {
        verify_signature(
            author_public_key_base64,
            &self.signature,
            &self.proof_bytes()?,
            "Comment",
        )
    }

    fn proof_bytes(&self) -> AppResult<Vec<u8>> {
        serde_json::to_vec(&CommentProof {
            protocol_version: self.protocol_version,
            comment_id: &self.comment_id,
            post_id: &self.post_id,
            parent_comment_id: self.parent_comment_id.as_deref(),
            author_identity: &self.author_identity,
            body: &self.body,
            created_at_unix: self.created_at_unix,
        })
        .map_err(|error| format!("Could not serialize comment proof: {error}"))
    }
}

fn require_label(value: &str, label: &str, max_bytes: usize) -> AppResult<()> {
    if value.trim().is_empty() || value.len() > max_bytes {
        return Err(format!(
            "{label} must contain between 1 and {max_bytes} bytes"
        ));
    }
    Ok(())
}

fn verify_signature(
    public_key_base64: &str,
    signature_base64: &str,
    proof: &[u8],
    label: &str,
) -> AppResult<()> {
    let public_key_bytes: [u8; 32] = STANDARD
        .decode(public_key_base64)
        .map_err(|error| format!("Invalid public key encoding: {error}"))?
        .try_into()
        .map_err(|_| "Public key must contain 32 bytes".to_string())?;
    let verifying_key = VerifyingKey::from_bytes(&public_key_bytes)
        .map_err(|error| format!("Invalid Ed25519 key: {error}"))?;
    let signature = Signature::from_slice(
        &STANDARD
            .decode(signature_base64)
            .map_err(|error| format!("Invalid signature encoding: {error}"))?,
    )
    .map_err(|error| format!("Invalid signature: {error}"))?;

    verifying_key
        .verify_strict(proof, &signature)
        .map_err(|_| format!("{label} signature verification failed"))
}

#[derive(Default, Deserialize, Serialize)]
struct TopicFile {
    items: Vec<SignedTopic>,
}

#[derive(Default, Deserialize, Serialize)]
struct PostFile {
    items: Vec<SignedPost>,
}

#[derive(Default, Deserialize, Serialize)]
struct TrollFlagFile {
    items: Vec<SignedTrollFlag>,
}

#[derive(Default, Deserialize, Serialize)]
struct CommentFile {
    items: Vec<SignedComment>,
}

/// File-backed store for topics, posts, comments, and troll flags. Mirrors
/// `GovernanceStore`'s persistence pattern (JSON file per collection,
/// `Mutex`-guarded in-memory copy, 0600 permissions).
pub struct PlazaStore {
    topics_path: PathBuf,
    posts_path: PathBuf,
    troll_flags_path: PathBuf,
    comments_path: PathBuf,
    topics: Mutex<Vec<SignedTopic>>,
    posts: Mutex<Vec<SignedPost>>,
    troll_flags: Mutex<Vec<SignedTrollFlag>>,
    comments: Mutex<Vec<SignedComment>>,
}

impl PlazaStore {
    pub fn load_from_paths(
        topics_path: PathBuf,
        posts_path: PathBuf,
        troll_flags_path: PathBuf,
        comments_path: PathBuf,
    ) -> AppResult<Self> {
        let topics = load_json::<TopicFile>(&topics_path)?.items;
        let posts = load_json::<PostFile>(&posts_path)?.items;
        let troll_flags = load_json::<TrollFlagFile>(&troll_flags_path)?.items;
        let comments = load_json::<CommentFile>(&comments_path)?.items;
        Ok(Self {
            topics_path,
            posts_path,
            troll_flags_path,
            comments_path,
            topics: Mutex::new(topics),
            posts: Mutex::new(posts),
            troll_flags: Mutex::new(troll_flags),
            comments: Mutex::new(comments),
        })
    }

    pub fn create_topic(
        &self,
        name: String,
        founder_identity: &str,
        rules: String,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<SignedTopic> {
        let topic = SignedTopic::signed(
            name,
            founder_identity.to_string(),
            rules,
            created_at_unix,
            keys,
        )?;
        let mut topics = self
            .topics
            .lock()
            .map_err(|_| "Topics lock failed".to_string())?;
        topics.push(topic.clone());
        save_json(
            &self.topics_path,
            &TopicFile {
                items: topics.clone(),
            },
        )?;
        Ok(topic)
    }

    pub fn list_topics(&self) -> AppResult<Vec<SignedTopic>> {
        Ok(self
            .topics
            .lock()
            .map_err(|_| "Topics lock failed".to_string())?
            .clone())
    }

    pub fn create_post(
        &self,
        topic_id: String,
        author_identity: &str,
        body: String,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<SignedPost> {
        self.create_post_labeled(
            topic_id,
            author_identity,
            body,
            None,
            false,
            created_at_unix,
            keys,
        )
    }

    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    pub fn create_post_labeled(
        &self,
        topic_id: String,
        author_identity: &str,
        body: String,
        language: Option<String>,
        adult_content: bool,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<SignedPost> {
        {
            let topics = self
                .topics
                .lock()
                .map_err(|_| "Topics lock failed".to_string())?;
            if !topics.iter().any(|t| t.topic_id == topic_id) {
                return Err("Topic not found".to_string());
            }
        }
        let post = SignedPost::signed_labeled(
            topic_id,
            author_identity.to_string(),
            body,
            language,
            adult_content,
            created_at_unix,
            keys,
        )?;
        let mut posts = self
            .posts
            .lock()
            .map_err(|_| "Posts lock failed".to_string())?;
        posts.push(post.clone());
        save_json(
            &self.posts_path,
            &PostFile {
                items: posts.clone(),
            },
        )?;
        Ok(post)
    }

    /// Speak a reply on a topic (Run #10, Lane C): the parent
    /// must stand in the same topic, must not itself be a reply
    /// (replies stand one level deep), and must not stand held —
    /// a held parent's thread is not public yet, so it takes no
    /// replies until it is placed.
    pub fn create_post_reply(
        &self,
        topic_id: String,
        parent_post_id: String,
        author_identity: &str,
        body: String,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<SignedPost> {
        {
            let topics = self
                .topics
                .lock()
                .map_err(|_| "Topics lock failed".to_string())?;
            if !topics.iter().any(|t| t.topic_id == topic_id) {
                return Err("Topic not found".to_string());
            }
        }
        {
            let posts = self
                .posts
                .lock()
                .map_err(|_| "Posts lock failed".to_string())?;
            let parent = posts
                .iter()
                .find(|p| p.post_id == parent_post_id)
                .ok_or_else(|| "Parent post not found".to_string())?;
            if parent.topic_id != topic_id {
                return Err("Parent post belongs to a different topic".to_string());
            }
            if parent.parent_post_id.is_some() {
                return Err("Replies stand one level deep".to_string());
            }
            if parent.held {
                return Err("Parent post stands held".to_string());
            }
        }
        let post = SignedPost::signed_reply(
            topic_id,
            parent_post_id,
            author_identity.to_string(),
            body,
            created_at_unix,
            keys,
        )?;
        let mut posts = self
            .posts
            .lock()
            .map_err(|_| "Posts lock failed".to_string())?;
        posts.push(post.clone());
        save_json(
            &self.posts_path,
            &PostFile {
                items: posts.clone(),
            },
        )?;
        Ok(post)
    }

    /// One post, by its id — the placement road's way of
    /// finding the held words it judges.
    pub fn post_by_id(&self, post_id: &str) -> AppResult<Option<SignedPost>> {
        let posts = self
            .posts
            .lock()
            .map_err(|_| "Posts lock failed".to_string())?;
        Ok(posts.iter().find(|post| post.post_id == post_id).cloned())
    }

    /// Hold a post: the demotion mask's birth-mark on a board
    /// post, laid by the boards road in the same breath that
    /// creates it (a demoted member's new post is born held).
    pub fn hold_post(&self, post_id: &str) -> AppResult<SignedPost> {
        let mut posts = self
            .posts
            .lock()
            .map_err(|_| "Posts lock failed".to_string())?;
        let post = posts
            .iter_mut()
            .find(|post| post.post_id == post_id)
            .ok_or_else(|| "Post not found".to_string())?;
        post.held = true;
        let post = post.clone();
        save_json(
            &self.posts_path,
            &PostFile {
                items: posts.clone(),
            },
        )?;
        Ok(post)
    }

    /// A seated Table member places a held post, or refuses
    /// it (POST /api/v1/boards/place): placing lifts the hold
    /// and names the placer on the post; refusing keeps the
    /// hold and names the refuser. Either way the act is
    /// attributed on the record itself.
    pub fn place_post(&self, post_id: &str, member: &str, place: bool) -> AppResult<SignedPost> {
        let mut posts = self
            .posts
            .lock()
            .map_err(|_| "Posts lock failed".to_string())?;
        let post = posts
            .iter_mut()
            .find(|post| post.post_id == post_id)
            .ok_or_else(|| "Post not found".to_string())?;
        if !post.held {
            return Err("That post does not stand held".to_string());
        }
        if place {
            post.held = false;
            post.placed_by = Some(member.to_string());
        } else {
            post.refused_by = Some(member.to_string());
        }
        let post = post.clone();
        save_json(
            &self.posts_path,
            &PostFile {
                items: posts.clone(),
            },
        )?;
        Ok(post)
    }

    pub fn list_posts(&self, topic_id: &str) -> AppResult<Vec<SignedPost>> {
        let posts = self
            .posts
            .lock()
            .map_err(|_| "Posts lock failed".to_string())?;
        Ok(posts
            .iter()
            .filter(|p| p.topic_id == topic_id)
            .cloned()
            .collect())
    }

    /// One page of a topic's posts, in the same order as `list_posts`.
    /// `offset` skips that many posts from the start (past the end gives
    /// an empty page). `limit` caps how many come back after the offset;
    /// `None` means no cap, and `Some(0)` gives an empty page. A limit
    /// above `MAX_POSTS_PAGE_LIMIT` is clamped to it, so one request can
    /// never ask for an unbounded number of rows.
    pub fn list_posts_page(
        &self,
        topic_id: &str,
        offset: usize,
        limit: Option<usize>,
    ) -> AppResult<Vec<SignedPost>> {
        let posts = self
            .posts
            .lock()
            .map_err(|_| "Posts lock failed".to_string())?;
        let in_topic = posts.iter().filter(|p| p.topic_id == topic_id).skip(offset);
        let limit = limit
            .unwrap_or(DEFAULT_POSTS_PAGE_LIMIT)
            .min(MAX_POSTS_PAGE_LIMIT);
        Ok(in_topic.take(limit).cloned().collect())
    }

    /// Every post across every topic, unfiltered by `topic_id` — for
    /// protocol reconcile, which needs "everything that changed" rather
    /// than one topic's posts at a time.
    pub fn list_all_posts(&self) -> AppResult<Vec<SignedPost>> {
        Ok(self
            .posts
            .lock()
            .map_err(|_| "Posts lock failed".to_string())?
            .clone())
    }

    pub fn create_comment(
        &self,
        post_id: String,
        parent_comment_id: Option<String>,
        author_identity: &str,
        body: String,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<SignedComment> {
        {
            let posts = self
                .posts
                .lock()
                .map_err(|_| "Posts lock failed".to_string())?;
            if !posts.iter().any(|p| p.post_id == post_id) {
                return Err("Post not found".to_string());
            }
        }
        if let Some(ref parent_id) = parent_comment_id {
            let comments = self
                .comments
                .lock()
                .map_err(|_| "Comments lock failed".to_string())?;
            let parent = comments
                .iter()
                .find(|c| c.comment_id == *parent_id)
                .ok_or_else(|| "Parent comment not found".to_string())?;
            if parent.post_id != post_id {
                return Err("Parent comment belongs to a different post".to_string());
            }
            if parent.parent_comment_id.is_some() {
                return Err("Cannot nest replies deeper than two levels".to_string());
            }
        }
        let comment = SignedComment::signed(
            post_id,
            parent_comment_id,
            author_identity.to_string(),
            body,
            created_at_unix,
            keys,
        )?;
        let mut comments = self
            .comments
            .lock()
            .map_err(|_| "Comments lock failed".to_string())?;
        comments.push(comment.clone());
        save_json(
            &self.comments_path,
            &CommentFile {
                items: comments.clone(),
            },
        )?;
        Ok(comment)
    }

    pub fn list_comments(&self, post_id: &str) -> AppResult<Vec<SignedComment>> {
        let comments = self
            .comments
            .lock()
            .map_err(|_| "Comments lock failed".to_string())?;
        Ok(comments
            .iter()
            .filter(|c| c.post_id == post_id)
            .cloned()
            .collect())
    }

    /// Every comment across every post, unfiltered by `post_id` — for
    /// protocol reconcile, same rationale as `list_all_posts`.
    pub fn list_all_comments(&self) -> AppResult<Vec<SignedComment>> {
        Ok(self
            .comments
            .lock()
            .map_err(|_| "Comments lock failed".to_string())?
            .clone())
    }

    pub fn troll_flag_post(
        &self,
        post_id: &str,
        flagger_identity: &str,
        created_at_unix: u64,
        keys: &DeviceKeys,
    ) -> AppResult<SignedTrollFlag> {
        let post = {
            let posts = self
                .posts
                .lock()
                .map_err(|_| "Posts lock failed".to_string())?;
            posts
                .iter()
                .find(|p| p.post_id == post_id)
                .cloned()
                .ok_or_else(|| "Post not found".to_string())?
        };

        let mut flags = self
            .troll_flags
            .lock()
            .map_err(|_| "Troll flags lock failed".to_string())?;

        if flags
            .iter()
            .any(|f| f.post_id == post_id && f.flagger_identity == flagger_identity)
        {
            return Err("Already troll-flagged this post".to_string());
        }

        let flag =
            SignedTrollFlag::signed(&post, flagger_identity.to_string(), created_at_unix, keys)?;
        flags.push(flag.clone());
        save_json(
            &self.troll_flags_path,
            &TrollFlagFile {
                items: flags.clone(),
            },
        )?;
        Ok(flag)
    }

    /// Distinct active troll flags against an identity, deduplicated by
    /// flagger — the same "count of signal, not verdict" shape as the
    /// universal block signal in docs/MODERATION_GOVERNANCE_V1.md.
    pub fn troll_score(&self, identity: &str) -> AppResult<usize> {
        let flags = self
            .troll_flags
            .lock()
            .map_err(|_| "Troll flags lock failed".to_string())?;
        let mut flaggers = std::collections::HashSet::new();
        for flag in flags.iter().filter(|f| f.flagged_identity == identity) {
            flaggers.insert(flag.flagger_identity.clone());
        }
        Ok(flaggers.len())
    }
}

pub fn load_plaza_store(base_dir: Option<&Path>) -> AppResult<PlazaStore> {
    let dir = crate::paths::state_dir(base_dir)?;
    PlazaStore::load_from_paths(
        dir.join("topics.json"),
        dir.join("posts.json"),
        dir.join("troll_flags.json"),
        dir.join("comments.json"),
    )
}

fn load_json<T: Default + for<'de> Deserialize<'de>>(path: &Path) -> AppResult<T> {
    if !path.exists() {
        return Ok(T::default());
    }
    let text = fs::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("Invalid file {}: {error}", path.display()))
}

fn save_json<T: Serialize>(path: &Path, data: &T) -> AppResult<()> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid path: {}", path.display()))?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;

    let text = serde_json::to_string_pretty(data)
        .map_err(|error| format!("Could not serialize: {error}"))?;

    let mut file = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| format!("Could not open {}: {error}", path.display()))?;

    file.write_all(format!("{text}\n").as_bytes())
        .map_err(|error| format!("Could not write {}: {error}", path.display()))?;

    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("Could not secure {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::load_or_create_device_keys;
    use tempfile::tempdir;

    fn keys(name: &str) -> DeviceKeys {
        let directory = tempdir().expect("temporary directory");
        let path = directory.path().join(format!("{name}-keys.json"));
        load_or_create_device_keys(&path).expect("create keys")
    }

    fn test_store() -> (tempfile::TempDir, PlazaStore) {
        let directory = tempdir().expect("temporary directory");
        let store = PlazaStore::load_from_paths(
            directory.path().join("topics.json"),
            directory.path().join("posts.json"),
            directory.path().join("troll_flags.json"),
            directory.path().join("comments.json"),
        )
        .expect("plaza store");
        (directory, store)
    }

    #[test]
    fn creates_and_lists_topic() {
        let (_dir, store) = test_store();
        let keys = keys("maxwell");

        let topic = store
            .create_topic(
                "Tech Talk".to_string(),
                "maxwell.macksie.com",
                "Be kind".to_string(),
                1_800_000_000,
                &keys,
            )
            .expect("create topic");

        assert_eq!(topic.founder_identity, "maxwell.macksie.com");
        topic.verify(&keys.public_key_base64()).expect("verifies");
        assert_eq!(store.list_topics().expect("list").len(), 1);
    }

    #[test]
    fn creates_post_only_in_existing_topic() {
        let (_dir, store) = test_store();
        let keys = keys("maxwell");

        let error = store
            .create_post(
                "nonexistent".to_string(),
                "maxwell.macksie.com",
                "hello".to_string(),
                1_800_000_000,
                &keys,
            )
            .expect_err("must reject unknown topic");
        assert_eq!(error, "Topic not found");

        let topic = store
            .create_topic(
                "Tech".to_string(),
                "maxwell.macksie.com",
                String::new(),
                1_800_000_000,
                &keys,
            )
            .expect("create topic");

        let post = store
            .create_post(
                topic.topic_id.clone(),
                "maxwell.macksie.com",
                "hello".to_string(),
                1_800_000_001,
                &keys,
            )
            .expect("create post");

        assert_eq!(
            store.list_posts(&topic.topic_id).expect("list posts").len(),
            1
        );
        post.verify(&keys.public_key_base64()).expect("verifies");
    }

    /// Makes a topic with `count` posts (bodies "post 0", "post 1", ...)
    /// and returns its id.
    fn topic_with_posts(store: &PlazaStore, count: usize) -> String {
        let keys = keys("maxwell");
        let topic = store
            .create_topic(
                "Tech".to_string(),
                "maxwell.macksie.com",
                String::new(),
                1,
                &keys,
            )
            .expect("create topic");
        for i in 0..count {
            store
                .create_post(
                    topic.topic_id.clone(),
                    "maxwell.macksie.com",
                    format!("post {i}"),
                    2 + i as u64,
                    &keys,
                )
                .expect("create post");
        }
        topic.topic_id
    }

    fn bodies(posts: &[SignedPost]) -> Vec<String> {
        posts.iter().map(|p| p.body.clone()).collect()
    }

    #[test]
    fn list_posts_page_without_paging_returns_everything_in_order() {
        let (_dir, store) = test_store();
        let topic_id = topic_with_posts(&store, 5);

        let page = store.list_posts_page(&topic_id, 0, None).expect("page");
        let all = store.list_posts(&topic_id).expect("list");
        assert_eq!(bodies(&page), bodies(&all));
        assert_eq!(page.len(), 5);
    }

    #[test]
    fn list_posts_page_without_a_limit_is_bounded_by_the_default() {
        let (_dir, store) = test_store();
        let topic_id = topic_with_posts(&store, 105);
        let page = store.list_posts_page(&topic_id, 0, None).expect("page");
        assert_eq!(page.len(), DEFAULT_POSTS_PAGE_LIMIT);
        // The rest is one offset away, not gone.
        let rest = store.list_posts_page(&topic_id, 100, None).expect("rest");
        assert_eq!(rest.len(), 5);
    }

    #[test]
    fn list_posts_page_returns_the_offset_and_limit_slice() {
        let (_dir, store) = test_store();
        let topic_id = topic_with_posts(&store, 5);

        let page = store.list_posts_page(&topic_id, 1, Some(2)).expect("page");
        assert_eq!(bodies(&page), ["post 1", "post 2"]);

        // A limit that runs past the end just returns what is left.
        let tail = store.list_posts_page(&topic_id, 3, Some(10)).expect("tail");
        assert_eq!(bodies(&tail), ["post 3", "post 4"]);

        // Offset alone skips from the start with no cap.
        let rest = store.list_posts_page(&topic_id, 2, None).expect("rest");
        assert_eq!(bodies(&rest), ["post 2", "post 3", "post 4"]);
    }

    #[test]
    fn list_posts_page_past_the_end_is_empty() {
        let (_dir, store) = test_store();
        let topic_id = topic_with_posts(&store, 3);

        assert!(
            store
                .list_posts_page(&topic_id, 3, Some(5))
                .expect("at end")
                .is_empty()
        );
        assert!(
            store
                .list_posts_page(&topic_id, 99, None)
                .expect("past end")
                .is_empty()
        );
    }

    #[test]
    fn list_posts_page_limit_zero_is_empty() {
        let (_dir, store) = test_store();
        let topic_id = topic_with_posts(&store, 3);

        assert!(
            store
                .list_posts_page(&topic_id, 0, Some(0))
                .expect("zero")
                .is_empty()
        );
    }

    #[test]
    fn list_posts_page_clamps_limit_to_the_maximum() {
        let (_dir, store) = test_store();
        let topic_id = topic_with_posts(&store, MAX_POSTS_PAGE_LIMIT + 5);

        let page = store
            .list_posts_page(&topic_id, 0, Some(1_000_000))
            .expect("page");
        assert_eq!(page.len(), MAX_POSTS_PAGE_LIMIT);
        assert_eq!(page[0].body, "post 0");

        // Exactly the maximum is allowed as asked.
        let exact = store
            .list_posts_page(&topic_id, 0, Some(MAX_POSTS_PAGE_LIMIT))
            .expect("exact");
        assert_eq!(exact.len(), MAX_POSTS_PAGE_LIMIT);
    }

    #[test]
    fn list_all_posts_spans_every_topic() {
        let (_dir, store) = test_store();
        let keys = keys("maxwell");

        let tech = store
            .create_topic(
                "Tech".to_string(),
                "maxwell.macksie.com",
                String::new(),
                1,
                &keys,
            )
            .expect("create tech topic");
        let sports = store
            .create_topic(
                "Sports".to_string(),
                "maxwell.macksie.com",
                String::new(),
                1,
                &keys,
            )
            .expect("create sports topic");

        store
            .create_post(
                tech.topic_id.clone(),
                "maxwell.macksie.com",
                "hello".to_string(),
                2,
                &keys,
            )
            .expect("create tech post");
        store
            .create_post(
                sports.topic_id.clone(),
                "maxwell.macksie.com",
                "go team".to_string(),
                3,
                &keys,
            )
            .expect("create sports post");

        // list_posts stays scoped to one topic...
        assert_eq!(store.list_posts(&tech.topic_id).expect("list").len(), 1);
        // ...while list_all_posts sees both, which is what reconcile needs.
        assert_eq!(store.list_all_posts().expect("list all").len(), 2);
    }

    #[test]
    fn list_all_comments_spans_every_post() {
        let (_dir, store) = test_store();
        let keys = keys("maxwell");

        let topic = store
            .create_topic(
                "Tech".to_string(),
                "maxwell.macksie.com",
                String::new(),
                1,
                &keys,
            )
            .expect("create topic");
        let post_a = store
            .create_post(
                topic.topic_id.clone(),
                "maxwell.macksie.com",
                "first".to_string(),
                2,
                &keys,
            )
            .expect("create post a");
        let post_b = store
            .create_post(
                topic.topic_id,
                "maxwell.macksie.com",
                "second".to_string(),
                3,
                &keys,
            )
            .expect("create post b");

        store
            .create_comment(
                post_a.post_id,
                None,
                "maxwell.macksie.com",
                "nice".to_string(),
                4,
                &keys,
            )
            .expect("comment on post a");
        store
            .create_comment(
                post_b.post_id,
                None,
                "maxwell.macksie.com",
                "cool".to_string(),
                5,
                &keys,
            )
            .expect("comment on post b");

        assert_eq!(store.list_all_comments().expect("list all").len(), 2);
    }

    #[test]
    fn troll_flag_deduplicates_by_flagger_and_blocks_self_flag() {
        let (_dir, store) = test_store();
        let author_keys = keys("maxwell");
        let flagger_keys = keys("scarlett");

        let topic = store
            .create_topic(
                "Tech".to_string(),
                "maxwell.macksie.com",
                String::new(),
                1_800_000_000,
                &author_keys,
            )
            .expect("create topic");
        let post = store
            .create_post(
                topic.topic_id,
                "maxwell.macksie.com",
                "hot take".to_string(),
                1_800_000_001,
                &author_keys,
            )
            .expect("create post");

        let self_flag_error = store
            .troll_flag_post(
                &post.post_id,
                "maxwell.macksie.com",
                1_800_000_002,
                &author_keys,
            )
            .expect_err("author cannot flag own post");
        assert!(self_flag_error.contains("own post"));

        store
            .troll_flag_post(
                &post.post_id,
                "scarlett.macksie.com",
                1_800_000_002,
                &flagger_keys,
            )
            .expect("flag post");

        let duplicate_error = store
            .troll_flag_post(
                &post.post_id,
                "scarlett.macksie.com",
                1_800_000_003,
                &flagger_keys,
            )
            .expect_err("duplicate flag from same flagger must be rejected");
        assert!(duplicate_error.contains("Already troll-flagged"));

        assert_eq!(store.troll_score("maxwell.macksie.com").expect("score"), 1);
    }

    #[test]
    fn comments_thread_two_levels() {
        let (_dir, store) = test_store();
        let author_keys = keys("maxwell");
        let replier_keys = keys("scarlett");

        let topic = store
            .create_topic(
                "Discussion".to_string(),
                "maxwell.macksie.com",
                String::new(),
                1_800_000_000,
                &author_keys,
            )
            .expect("create topic");
        let post = store
            .create_post(
                topic.topic_id,
                "maxwell.macksie.com",
                "What do you think?".to_string(),
                1_800_000_001,
                &author_keys,
            )
            .expect("create post");

        let comment = store
            .create_comment(
                post.post_id.clone(),
                None,
                "scarlett.macksie.com",
                "Love it!".to_string(),
                1_800_000_002,
                &replier_keys,
            )
            .expect("create comment");
        comment
            .verify(&replier_keys.public_key_base64())
            .expect("verifies");

        let reply = store
            .create_comment(
                post.post_id.clone(),
                Some(comment.comment_id.clone()),
                "maxwell.macksie.com",
                "Thanks!".to_string(),
                1_800_000_003,
                &author_keys,
            )
            .expect("create reply");
        reply
            .verify(&author_keys.public_key_base64())
            .expect("verifies");

        let deep_error = store
            .create_comment(
                post.post_id.clone(),
                Some(reply.comment_id),
                "scarlett.macksie.com",
                "Too deep".to_string(),
                1_800_000_004,
                &replier_keys,
            )
            .expect_err("must reject third-level nesting");
        assert!(deep_error.contains("two levels"));

        let all = store.list_comments(&post.post_id).expect("list");
        assert_eq!(all.len(), 2);

        let bad_post = store
            .create_comment(
                "nonexistent".to_string(),
                None,
                "maxwell.macksie.com",
                "orphan".to_string(),
                1_800_000_005,
                &author_keys,
            )
            .expect_err("must reject unknown post");
        assert_eq!(bad_post, "Post not found");
    }

    #[test]
    fn persists_across_reload() {
        let directory = tempdir().expect("temporary directory");
        let topics_path = directory.path().join("topics.json");
        let posts_path = directory.path().join("posts.json");
        let flags_path = directory.path().join("flags.json");
        let comments_path = directory.path().join("comments.json");
        let keys = keys("maxwell");

        {
            let store = PlazaStore::load_from_paths(
                topics_path.clone(),
                posts_path.clone(),
                flags_path.clone(),
                comments_path.clone(),
            )
            .expect("plaza store");
            store
                .create_topic(
                    "Tech".to_string(),
                    "maxwell.macksie.com",
                    String::new(),
                    1_800_000_000,
                    &keys,
                )
                .expect("create topic");
        }

        let reloaded =
            PlazaStore::load_from_paths(topics_path, posts_path, flags_path, comments_path)
                .expect("reload store");
        assert_eq!(reloaded.list_topics().expect("list").len(), 1);
    }
}
