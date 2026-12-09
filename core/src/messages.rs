//! Talk — direct messages between the members of the world.
//!
//! The two-person test world holds exactly two accounts, so the
//! conversation is the pair: a member sends to the other member,
//! and listing shows everything the pair has said, oldest first,
//! with a `since` cursor (the last message id seen) for polling.
//! The sender is never a claim in a request — the routes resolve
//! it from the accounts session (see `routes::messages`) — and the
//! store below is only the record: who from, who to, the words,
//! and when.
//!
//! Persistence mirrors `seeds.rs`: one JSON file in the state dir
//! (`talk-messages.json`), a `Mutex`-guarded in-memory copy, mode
//! 0600, rewritten whole on each send — the right size for two
//! people talking.
//!
//! Deliberately NOT here: transcription, group conversations,
//! read receipts, editing, and a member's own deletion of words
//! already sent. The record is append-only — with ONE exception,
//! below. Live voice and video calls are not this store's either:
//! they ride their own road (`routes::calls` — /call, /call/respond,
//! /call/signal, /call/ice), which sets a call up between the pair
//! and carries none of its media through this record.
//!
//! VANISHING (EXPANSION.md §1, the founder's 2026-11-27 pillar):
//! a sender may give a message a fuse — an hour, a day, or a
//! week — chosen before sending and shown to both sides. When
//! the fuse ends the message is GONE: the record leaves this
//! store and any recording it carried leaves the media store
//! (see [`MessageStore::sweep_expired`], ridden by the sweep
//! spawned at boot and by the Talk reads themselves). There is
//! no tombstone in the store: what remains is nothing. The one
//! preservation is the standing report rule — words brought
//! before the Table are snapshotted into the case at the flag
//! (see `crate::table`), so a reported message's evidence
//! survives its vanishing exactly as EXPANSION §1 says, and
//! abuse cannot vanish out from under a report already made.
//! The "after first view" fuse EXPANSION names is NOT built:
//! Talk has no read receipts (above, deliberately), and a fuse
//! lit by a first view would need one. Vanishing is refused in
//! the family version at the road (see `routes::messages`):
//! a kid's words rest in the pair's thread like anyone's.
//! Voice notes — a recording carried by a message, held by the
//! media store below — arrived in v2 and live beside the words.

use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    fs::OpenOptions,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
};

pub const MESSAGES_PROTOCOL_VERSION: u8 = 1;

/// The most words one message may carry: 4 KiB of UTF-8. A message
/// is a letter, not a document — longer texts belong to Mail and
/// the commons.
pub const MAX_MESSAGE_BODY_BYTES: usize = 4 * 1024;

/// The fuses a sender may choose (EXPANSION.md §1): an hour, a
/// day, or a week. No other lifetime is a message's to carry —
/// the set is small and plain on purpose, not a settings maze.
pub const VANISH_AFTER_AN_HOUR: u64 = 3_600;
pub const VANISH_AFTER_A_DAY: u64 = 86_400;
pub const VANISH_AFTER_A_WEEK: u64 = 604_800;

/// Whether `seconds` is one of the three fuses.
pub fn vanish_lifetime_supported(seconds: u64) -> bool {
    matches!(
        seconds,
        VANISH_AFTER_AN_HOUR | VANISH_AFTER_A_DAY | VANISH_AFTER_A_WEEK
    )
}

/// The sentence the roads speak when a fuse is not one of the
/// three — the store and the road share it so they cannot drift.
pub const VANISH_FUSE_WORDS: &str =
    "A message can vanish after an hour, a day, or a week — or stay. No other fuse is lit.";

/// The sentence the road speaks when a vanishing message is
/// offered in the family version (KIDS-MODE.md §2, space 1:
/// vanishing messages OFF there; EXPANSION.md §1: vanishing is
/// disabled in the kids' experience).
pub const VANISH_FAMILY_WORDS: &str = "Vanishing messages are not part of the family version. In the family version, words stay where they were spoken.";

/// How often the vanishing sweep wakes (beside the planner
/// sweep's sixty seconds).
pub const VANISH_SWEEP_SECONDS: u64 = 60;

const MAX_NAME_BYTES: usize = 128;

/// A recording carried by a message: the media store's id for
/// the bytes, the shape they were spoken in, and their size. The
/// bytes themselves live in the media store (see
/// [`TalkMediaStore`]); the message only points at them.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct AttachmentRef {
    pub id: String,
    pub mime: String,
    pub size_bytes: u64,
}

/// A proposal carried by a message (MEET-COURTING-PROPOSAL §7):
/// the ceremony's delivery into the pair's own Talk thread. The
/// message names the proposal and the stone its maker chose; the
/// letter rides as the message's words. The Core's bond record
/// (see `crate::accounts`) is the authority on how the proposal
/// stands — this is only the knock on the thread's door, and it
/// is visible to the pair and no one else, ever.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ProposalRef {
    pub proposal_id: String,
    pub stone: String,
}

/// One message between two members. `id` is the store's own
/// sequence (1, 2, 3, …): it orders the conversation and doubles
/// as the polling cursor — a reader asks for everything after the
/// last id it saw.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct DirectMessage {
    pub id: u64,
    pub from: String,
    pub to: String,
    pub body: String,
    pub sent_at_unix: u64,
    /// The recording this message carries, if it is a voice note.
    /// Absent — and omitted from the JSON — for plain words, so a
    /// text message serializes exactly as it did in v1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachment: Option<AttachmentRef>,
    /// The proposal this message delivers, if it is one (§7): a
    /// message of the proposal kind, carrying the proposal's id
    /// and its stone, its words the proposer's letter. Absent —
    /// and omitted from the JSON — for every other message, so
    /// they serialize exactly as they did before the Proposal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<ProposalRef>,
    /// Judged at the Round Table and removed: the words are
    /// withheld from listings (see `list_for`), and the record
    /// itself stays — the Table's ledger holds the case, and the
    /// world keeps what it judged. Absent from the JSON while
    /// false, so an unjudged message serializes exactly as it
    /// did before the Table stood up.
    #[serde(default, skip_serializing_if = "is_false")]
    pub removed: bool,
    /// Held by the Hunt: quarantined on a duty-holder's 🔥 mark,
    /// before any verdict (see `crate::table`). The words are
    /// withheld from listings exactly as a removal's are, and
    /// the state is reversible by the review panel alone — a
    /// keep verdict restores them (see `mark_restored`). Absent
    /// from the JSON while false, like `removed`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub quarantined: bool,
    /// A notice, not a member's words: spoken by the house
    /// itself (the Table's Hunt ping, from [`TABLE_SENDER`]),
    /// carried in the pair's stream so it is read where the
    /// members read everything. Absent from the JSON while
    /// false.
    #[serde(default, skip_serializing_if = "is_false")]
    pub system: bool,
    /// The fuse the sender chose, in seconds (EXPANSION.md §1):
    /// one of the three in [`vanish_lifetime_supported`], chosen
    /// before sending and shown to both sides. Absent — and
    /// omitted from the JSON — for a message that stays, so a
    /// message written before vanishing existed, or sent without
    /// a fuse, serializes exactly as it always did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vanish_after_seconds: Option<u64>,
    /// When this message vanishes: `sent_at_unix` plus the fuse.
    /// Stored beside the fuse so the sweep and every reader
    /// agree on the moment without re-deriving it. Absent for a
    /// message that stays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vanishes_at_unix: Option<u64>,
}

/// The name the house speaks under when the Table itself has
/// something to say in Talk: nobody's account, never a
/// recipient a member can choose, and the sender of the
/// Hunt's founders-only ping (see `routes::table`).
pub const TABLE_SENDER: &str = "the-table";

fn is_false(value: &bool) -> bool {
    !value
}

/// Whether a message's fuse has ended by `now`. A message with
/// no fuse never expires.
fn message_expired(message: &DirectMessage, now: u64) -> bool {
    message
        .vanishes_at_unix
        .map(|at| at <= now)
        .unwrap_or(false)
}

/// One pass of the vanishing sweep over the running Core's
/// stores: expired messages leave the message store, and the
/// recordings they carried leave the media store — bytes, index
/// entry, all of it. The Talk reads run this same pass first
/// (the Split's read-catch-up idiom), so a reader never waits
/// on the sweep's minute to see a true answer.
pub(crate) fn sweep_vanished_once(state: &crate::server::AppState, now: u64) {
    let carried = match state.talk_messages.sweep_expired(now) {
        Ok(carried) => carried,
        Err(error) => {
            eprintln!("messages: the vanishing sweep could not read the store: {error}");
            return;
        }
    };
    for attachment in &carried {
        if let Err(error) = state.talk_media.delete(&attachment.id) {
            eprintln!("messages: a vanished note's bytes would not leave: {error}");
        }
    }
}

/// The vanishing sweep, spawned at boot beside the planner's
/// reminder sweep: a tokio interval over [`sweep_vanished_once`].
/// It answers to nothing but the stores themselves — no wake
/// server, no config gate: a fuse lit is a promise kept whether
/// or not anyone is listening.
pub(crate) fn spawn_vanish_sweep(state: std::sync::Arc<crate::server::AppState>) {
    println!("messages: the vanishing sweep wakes every {VANISH_SWEEP_SECONDS}s");
    tokio::spawn(async move {
        let mut ticker =
            tokio::time::interval(std::time::Duration::from_secs(VANISH_SWEEP_SECONDS));
        loop {
            ticker.tick().await;
            let now = crate::accounts::now_seconds();
            sweep_vanished_once(&state, now);
        }
    });
}

#[derive(Default, Deserialize, Serialize)]
struct MessagesFile {
    /// The next id to hand out. Zero only in a file that predates
    /// the counter; `send` treats it as 1.
    next_id: u64,
    items: Vec<DirectMessage>,
}

/// File-backed store for the pair's messages. Mirrors `SeedStore`'s
/// persistence pattern (one JSON file, `Mutex`-guarded in-memory
/// copy, 0600).
pub struct MessageStore {
    path: PathBuf,
    file: Mutex<MessagesFile>,
}

pub fn load_message_store(base_dir: Option<&Path>) -> AppResult<MessageStore> {
    let path = crate::paths::state_dir(base_dir)?.join("talk-messages.json");
    MessageStore::load_from_path(path)
}

impl MessageStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let file = load_json::<MessagesFile>(&path)?;
        Ok(Self {
            path,
            file: Mutex::new(file),
        })
    }

    fn save(&self, file: &MessagesFile) -> AppResult<()> {
        save_json(&self.path, file)
    }

    /// Record a message from `from` to `to`. The store's rules are
    /// the shape of the thing itself: a member does not write to
    /// themselves, and a message carries some words but not a
    /// document's worth. Whether `to` is a real account is the
    /// routes' check (they hold the accounts store), exactly as
    /// planting checks the invitee there.
    pub fn send(
        &self,
        from: &str,
        to: &str,
        body: &str,
        sent_at_unix: u64,
    ) -> AppResult<DirectMessage> {
        self.send_inner(from, to, body, None, false, None, None, sent_at_unix)
    }

    /// Record a message carrying a fuse (EXPANSION.md §1): the
    /// words vanish — record and all — when the fuse ends. The
    /// fuse must be one of the three; anything else is refused
    /// in the shared sentence ([`VANISH_FUSE_WORDS`]).
    pub fn send_vanishing(
        &self,
        from: &str,
        to: &str,
        body: &str,
        vanish_after_seconds: u64,
        sent_at_unix: u64,
    ) -> AppResult<DirectMessage> {
        self.send_inner(
            from,
            to,
            body,
            None,
            false,
            None,
            Some(vanish_after_seconds),
            sent_at_unix,
        )
    }

    /// Record a notice from the house itself: the Table
    /// speaking in the pair's stream (see [`TABLE_SENDER`]).
    /// The notice is addressed to one member and appears in
    /// their listing like any word spoken to them; it is
    /// marked `system` so a reader can set it apart, and it
    /// is never a member's claim — only the Core writes these,
    /// from its own machinery, never from a route a member
    /// can call.
    pub fn send_system_notice(
        &self,
        to: &str,
        body: &str,
        sent_at_unix: u64,
    ) -> AppResult<DirectMessage> {
        self.send_inner(TABLE_SENDER, to, body, None, true, None, None, sent_at_unix)
    }

    /// Record a voice note: a message whose payload is a recording
    /// already held by the media store (see [`TalkMediaStore`]).
    /// The words become a caption — they may be absent, and they
    /// obey the same cap as any message.
    pub fn send_voice(
        &self,
        from: &str,
        to: &str,
        body: &str,
        attachment: AttachmentRef,
        sent_at_unix: u64,
    ) -> AppResult<DirectMessage> {
        self.send_inner(
            from,
            to,
            body,
            Some(attachment),
            false,
            None,
            None,
            sent_at_unix,
        )
    }

    /// Record a voice note carrying a fuse: when the fuse ends
    /// the message and its recording both leave their stores.
    pub fn send_voice_vanishing(
        &self,
        from: &str,
        to: &str,
        body: &str,
        attachment: AttachmentRef,
        vanish_after_seconds: u64,
        sent_at_unix: u64,
    ) -> AppResult<DirectMessage> {
        self.send_inner(
            from,
            to,
            body,
            Some(attachment),
            false,
            None,
            Some(vanish_after_seconds),
            sent_at_unix,
        )
    }

    /// Record a proposal's delivery (§7): a message of the
    /// proposal kind in the pair's own thread, carrying the
    /// proposal's id and stone, its words the proposer's letter
    /// (which may be absent — a stone can speak alone, so the
    /// words may be empty). Only the bond roads write these, from
    /// the bond record the accounts store just laid down; the
    /// record is the authority, this is the ceremony's knock.
    pub fn send_proposal(
        &self,
        from: &str,
        to: &str,
        proposal_id: &str,
        stone: &str,
        letter: &str,
        sent_at_unix: u64,
    ) -> AppResult<DirectMessage> {
        self.send_inner(
            from,
            to,
            letter,
            None,
            false,
            Some(ProposalRef {
                proposal_id: proposal_id.to_string(),
                stone: stone.to_string(),
            }),
            None,
            sent_at_unix,
        )
    }

    /// Record a system line inside a pair's own thread: spoken
    /// by the house, in the conversation, visible to both members
    /// at once. The bond's ending leaves exactly one ("The bond
    /// is ended."), so neither member learns it from a stranger's
    /// screen (§6). Unlike [`MessageStore::send_system_notice`]
    /// — the Table addressing one member — the line stands
    /// between the pair, from the member whose act occasioned it,
    /// marked `system` so a reader can set it apart from their
    /// words.
    pub fn send_system_line(
        &self,
        from: &str,
        to: &str,
        body: &str,
        sent_at_unix: u64,
    ) -> AppResult<DirectMessage> {
        self.send_inner(from, to, body, None, true, None, None, sent_at_unix)
    }

    #[allow(clippy::too_many_arguments)] // deliberate signature; a parameter struct is a design change, not a lint fix
    fn send_inner(
        &self,
        from: &str,
        to: &str,
        body: &str,
        attachment: Option<AttachmentRef>,
        system: bool,
        proposal: Option<ProposalRef>,
        vanish_after_seconds: Option<u64>,
        sent_at_unix: u64,
    ) -> AppResult<DirectMessage> {
        if let Some(seconds) = vanish_after_seconds
            && !vanish_lifetime_supported(seconds)
        {
            return Err(VANISH_FUSE_WORDS.to_string());
        }
        require_name(from, "Sender")?;
        require_name(to, "Recipient")?;
        if from == to {
            return Err("A member does not send messages to themselves".to_string());
        }
        match (&attachment, &proposal) {
            // A text message must carry words — the v1 rule, unchanged.
            (None, None) => require_text(body, "Message", MAX_MESSAGE_BODY_BYTES)?,
            // A voice note's caption may be empty, but a caption is
            // still not a document.
            (Some(attachment), _) => {
                if body.len() > MAX_MESSAGE_BODY_BYTES {
                    return Err(format!("Message exceeds {MAX_MESSAGE_BODY_BYTES} bytes"));
                }
                require_attachment(attachment)?;
            }
            // A proposal's letter may be absent — the stone can
            // speak alone — but a letter is still not a document.
            (None, Some(_)) => {
                if body.len() > MAX_MESSAGE_BODY_BYTES {
                    return Err(format!("Message exceeds {MAX_MESSAGE_BODY_BYTES} bytes"));
                }
            }
        }

        let mut file = self
            .file
            .lock()
            .map_err(|_| "Messages lock failed".to_string())?;
        let id = if file.next_id == 0 { 1 } else { file.next_id };
        let message = DirectMessage {
            id,
            from: from.to_string(),
            to: to.to_string(),
            body: body.to_string(),
            sent_at_unix,
            attachment,
            proposal,
            removed: false,
            quarantined: false,
            system,
            vanish_after_seconds,
            vanishes_at_unix: vanish_after_seconds
                .map(|seconds| sent_at_unix.saturating_add(seconds)),
        };
        file.items.push(message.clone());
        file.next_id = id + 1;
        self.save(&file)?;
        Ok(message)
    }

    /// The conversation as `member` sees it at `now`: every
    /// message the member sent or received with an id after
    /// `since`, oldest first. In the two-member world that is
    /// the whole pair conversation; a name outside it sees
    /// nothing. A message the Round Table removed keeps its
    /// place in the order — id, author, recipient, the removed
    /// mark — but its words and any recording it carried are
    /// withheld. A message whose fuse has ended is not in the
    /// answer at all: no words, no place, no count — as if it
    /// had never been spoken (the sweep makes the store itself
    /// match this answer; see [`MessageStore::sweep_expired`]).
    pub fn list_for(&self, member: &str, since: u64, now: u64) -> AppResult<Vec<DirectMessage>> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Messages lock failed".to_string())?;
        Ok(file
            .items
            .iter()
            .filter(|message| {
                message.id > since
                    && (message.from == member || message.to == member)
                    && !message_expired(message, now)
            })
            .cloned()
            .map(|mut message| {
                if message.removed || message.quarantined {
                    message.body.clear();
                    message.attachment = None;
                    message.proposal = None;
                }
                message
            })
            .collect())
    }

    /// How many messages this pair has exchanged — the
    /// Meet photo threshold's count (see `crate::meet_photo`).
    /// Both directions count: a message either member sent the
    /// other is an exchange. Only standing messages count —
    /// a message the Table removed or the Hunt quarantined
    /// has its words withheld everywhere, and a vanished
    /// message is gone from the store entirely; neither stands
    /// as texting. House lines (system notices, the Table's
    /// own voice) are not a member's texting and never count.
    pub fn exchanged_between(&self, a: &str, b: &str, now: u64) -> AppResult<usize> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Messages lock failed".to_string())?;
        Ok(file
            .items
            .iter()
            .filter(|message| {
                !message.system
                    && !message.removed
                    && !message.quarantined
                    && !message_expired(message, now)
                    && ((message.from == a && message.to == b)
                        || (message.from == b && message.to == a))
            })
            .count())
    }

    /// One message by its id, exactly as recorded — words and
    /// all. The Round Table's flag resolves its case through
    /// this: the case snapshots the words from the record, even
    /// words a listing would withhold.
    pub fn message_by_id(&self, id: u64) -> AppResult<Option<DirectMessage>> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Messages lock failed".to_string())?;
        Ok(file.items.iter().find(|message| message.id == id).cloned())
    }

    /// Mark a message removed — the Round Table's remove
    /// verdict, carried out. The record is NOT deleted and its
    /// words stay in the file; listings withhold them from
    /// this moment (see `list_for`). Marking twice is the same
    /// as marking once.
    pub fn mark_removed(&self, id: u64) -> AppResult<()> {
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Messages lock failed".to_string())?;
        let message = file
            .items
            .iter_mut()
            .find(|message| message.id == id)
            .ok_or_else(|| "No message by that number".to_string())?;
        message.removed = true;
        self.save(&file)
    }

    /// Mark a message quarantined — the Hunt's fast lane,
    /// carried out: a duty-holder's 🔥 has landed, and the
    /// words are withheld from listings from this moment
    /// while the record stays whole, preserved as the case's
    /// evidence. Marking twice is the same as marking once.
    pub fn mark_quarantined(&self, id: u64) -> AppResult<()> {
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Messages lock failed".to_string())?;
        let message = file
            .items
            .iter_mut()
            .find(|message| message.id == id)
            .ok_or_else(|| "No message by that number".to_string())?;
        message.quarantined = true;
        self.save(&file)
    }

    /// Restore a message: the panel has spoken the words back
    /// into the open — a Hunt review's keep verdict reversing
    /// a quarantine, or an appeal's restore verdict undoing a
    /// removal. Both holds lift; the words stand in listings
    /// again, exactly as recorded. The Table's ledger keeps
    /// the whole road the words travelled.
    pub fn mark_restored(&self, id: u64) -> AppResult<()> {
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Messages lock failed".to_string())?;
        let message = file
            .items
            .iter_mut()
            .find(|message| message.id == id)
            .ok_or_else(|| "No message by that number".to_string())?;
        message.removed = false;
        message.quarantined = false;
        self.save(&file)
    }

    /// Purge a message's words — the Talk half of an
    /// illegality removal's execution at the Centre: the
    /// record keeps its place, its author, and its removed
    /// mark, and gives up the words and any attachment whole,
    /// so what the law forbids exists nowhere afterwards.
    /// (An ordinary removal only withholds; see
    /// `mark_removed`. This is the stronger sentence, spoken
    /// only on a decided removal whose ground is illegality.)
    pub fn purge_words(&self, id: u64) -> AppResult<()> {
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Messages lock failed".to_string())?;
        let message = file
            .items
            .iter_mut()
            .find(|message| message.id == id)
            .ok_or_else(|| "No message by that number".to_string())?;
        message.body = String::new();
        message.attachment = None;
        message.removed = true;
        message.quarantined = false;
        self.save(&file)
    }

    /// The newest message id in the store (0 when the pair has
    /// never spoken) — the cursor a caught-up reader holds.
    pub fn latest_id(&self) -> AppResult<u64> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Messages lock failed".to_string())?;
        Ok(file.items.last().map(|message| message.id).unwrap_or(0))
    }

    /// The sweep's pass (EXPANSION.md §1): every message whose
    /// fuse has ended by `now` LEAVES the store — the record is
    /// deleted, not hidden, and the file is rewritten without
    /// it. The answer names the recordings the vanished messages
    /// carried, so the caller can take their bytes out of the
    /// media store too (see [`TalkMediaStore::delete`]): a
    /// vanished voice note leaves no bytes behind. Messages
    /// without a fuse are never the sweep's business.
    /// (Words already snapshotted into a Table case at a flag
    /// live in the case, not here; see the module's headnote.)
    pub fn sweep_expired(&self, now: u64) -> AppResult<Vec<AttachmentRef>> {
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Messages lock failed".to_string())?;
        let carried: Vec<AttachmentRef> = file
            .items
            .iter()
            .filter(|message| message_expired(message, now))
            .filter_map(|message| message.attachment.clone())
            .collect();
        let before = file.items.len();
        file.items.retain(|message| !message_expired(message, now));
        if file.items.len() != before {
            self.save(&file)?;
        }
        Ok(carried)
    }

    /// The message carrying the voice note `media_id`, if any —
    /// the download route's way of asking who may hear a
    /// recording: its sender and its recipient, and no one else.
    pub fn message_with_attachment(&self, media_id: &str) -> AppResult<Option<DirectMessage>> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Messages lock failed".to_string())?;
        Ok(file
            .items
            .iter()
            .find(|message| {
                message
                    .attachment
                    .as_ref()
                    .map(|attachment| attachment.id == media_id)
                    .unwrap_or(false)
            })
            .cloned())
    }
}

// ---------------------------------------------------------------------------
// Voice-note media
//
// A voice note is spoken once, as one small file: the upload is a
// single POST of the raw bytes — no chunking, because at this size
// a reassembly protocol would be machinery without a purpose —
// kept as one file per note under `talk-media/` in the state dir,
// mode 0600 like everything the Keep holds. An index beside the
// messages (`talk-media.json`, the same JSON-snapshot pattern)
// records who spoke each note, its shape and size, and the message
// it ended up carrying. The server never decodes the audio: it
// checks the declared shape and the file's magic prefix, and
// otherwise treats the bytes as opaque.
//
// The cap is 3 MiB. A voice note is a few spoken minutes — about
// three minutes of the recorder's 128 kbps AAC, twice that at
// 64 kbps — and the size is also chosen against the door: the
// relay refuses request bodies over 4 MiB, so a note at the cap
// still rides home through the door with room to spare.

/// The largest recording one voice note may be.
pub const MAX_VOICE_NOTE_BYTES: usize = 3 * 1024 * 1024;

/// The shapes a voice note may be spoken in: the Android
/// recorder's m4a/AAC (`audio/mp4`) and ogg/opus (`audio/ogg`).
/// Nothing else is a voice note.
pub fn voice_note_mime_supported(mime: &str) -> bool {
    voice_note_extension(mime).is_some()
}

fn voice_note_extension(mime: &str) -> Option<&'static str> {
    match mime {
        "audio/mp4" => Some("m4a"),
        "audio/ogg" => Some("ogg"),
        _ => None,
    }
}

/// The magic-prefix check: an m4a wears `ftyp` at offset 4, an ogg
/// opens with `OggS`. This is not decoding — it is refusing to
/// store a lie about what the bytes are.
fn voice_note_magic_matches(mime: &str, bytes: &[u8]) -> bool {
    match mime {
        "audio/mp4" => bytes.len() >= 8 && &bytes[4..8] == b"ftyp",
        "audio/ogg" => bytes.len() >= 4 && &bytes[0..4] == b"OggS",
        _ => false,
    }
}

/// One stored recording, as the index remembers it.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct MediaEntry {
    pub id: String,
    pub owner: String,
    pub mime: String,
    pub size_bytes: u64,
    pub file_name: String,
    /// The message this note rides on, once sent. An upload is
    /// attached to exactly one message; before that it is the
    /// owner's alone.
    pub attached_message: Option<u64>,
    pub created_at_unix: u64,
}

#[derive(Default, Deserialize, Serialize)]
struct MediaFile {
    items: Vec<MediaEntry>,
}

/// File-backed store for Talk's voice notes: one directory of
/// recordings plus one JSON index, mirroring the messages store's
/// persistence pattern (a `Mutex`-guarded in-memory copy, 0600).
pub struct TalkMediaStore {
    index_path: PathBuf,
    dir: PathBuf,
    file: Mutex<MediaFile>,
}

pub fn load_talk_media_store(base_dir: Option<&Path>) -> AppResult<TalkMediaStore> {
    let state = crate::paths::state_dir(base_dir)?;
    TalkMediaStore::load_from_paths(state.join("talk-media.json"), state.join("talk-media"))
}

impl TalkMediaStore {
    pub fn load_from_paths(index_path: PathBuf, dir: PathBuf) -> AppResult<Self> {
        let file = load_json::<MediaFile>(&index_path)?;
        Ok(Self {
            index_path,
            dir,
            file: Mutex::new(file),
        })
    }

    fn save(&self, file: &MediaFile) -> AppResult<()> {
        save_json(&self.index_path, file)
    }

    /// Hold a recording spoken by `owner`. The rules are the
    /// shape of the thing: an accepted mime, bytes that wear that
    /// shape, and no more than the cap.
    pub fn store_upload(
        &self,
        owner: &str,
        mime: &str,
        bytes: &[u8],
        created_at_unix: u64,
    ) -> AppResult<MediaEntry> {
        require_name(owner, "Speaker")?;
        let extension = voice_note_extension(mime)
            .ok_or_else(|| format!("A voice note is spoken as m4a or ogg — '{mime}' is neither"))?;
        if bytes.is_empty() {
            return Err("Voice note is empty".to_string());
        }
        if bytes.len() > MAX_VOICE_NOTE_BYTES {
            return Err(format!("Voice note exceeds {MAX_VOICE_NOTE_BYTES} bytes"));
        }
        if !voice_note_magic_matches(mime, bytes) {
            return Err(format!("The bytes do not wear the shape of {mime}"));
        }

        let id = uuid::Uuid::new_v4().to_string();
        let file_name = format!("{id}.{extension}");
        fs::create_dir_all(&self.dir)
            .map_err(|error| format!("Could not create {}: {error}", self.dir.display()))?;
        let path = self.dir.join(&file_name);
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&path)
            .map_err(|error| format!("Could not open {}: {error}", path.display()))?;
        file.write_all(bytes)
            .map_err(|error| format!("Could not write {}: {error}", path.display()))?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
            .map_err(|error| format!("Could not secure {}: {error}", path.display()))?;

        let entry = MediaEntry {
            id,
            owner: owner.to_string(),
            mime: mime.to_string(),
            size_bytes: bytes.len() as u64,
            file_name,
            attached_message: None,
            created_at_unix,
        };
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Media lock failed".to_string())?;
        file.items.push(entry.clone());
        self.save(&file)?;
        Ok(entry)
    }

    /// The index's memory of one recording, if it exists.
    pub fn entry(&self, id: &str) -> AppResult<Option<MediaEntry>> {
        let file = self
            .file
            .lock()
            .map_err(|_| "Media lock failed".to_string())?;
        Ok(file.items.iter().find(|entry| entry.id == id).cloned())
    }

    /// Vouch for an upload as a message's attachment: it must
    /// exist, belong to the sender, and not already ride another
    /// message. The answer is the reference the message carries.
    pub fn claim(&self, owner: &str, id: &str) -> AppResult<AttachmentRef> {
        let entry = self
            .entry(id)?
            .ok_or_else(|| "No voice note by that name".to_string())?;
        if entry.owner != owner {
            return Err("That voice note is not yours to send".to_string());
        }
        if entry.attached_message.is_some() {
            return Err("That voice note has already been sent".to_string());
        }
        Ok(AttachmentRef {
            id: entry.id,
            mime: entry.mime,
            size_bytes: entry.size_bytes,
        })
    }

    /// Record that a note now rides on message `message_id`.
    pub fn mark_attached(&self, id: &str, message_id: u64) -> AppResult<()> {
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Media lock failed".to_string())?;
        let entry = file
            .items
            .iter_mut()
            .find(|entry| entry.id == id)
            .ok_or_else(|| "No voice note by that name".to_string())?;
        if let Some(existing) = entry.attached_message {
            if existing != message_id {
                return Err("That voice note has already been sent".to_string());
            }
            return Ok(());
        }
        entry.attached_message = Some(message_id);
        self.save(&file)
    }

    /// The recording's bytes, for the download route.
    pub fn read(&self, entry: &MediaEntry) -> AppResult<Vec<u8>> {
        let path = self.dir.join(&entry.file_name);
        fs::read(&path).map_err(|error| format!("Could not read {}: {error}", path.display()))
    }

    /// Take a recording out of the store entirely — the index
    /// entry and the bytes both (the vanishing sweep's media
    /// half). A name the store does not hold is not an error:
    /// gone is gone, asked twice or once.
    pub fn delete(&self, id: &str) -> AppResult<()> {
        let mut file = self
            .file
            .lock()
            .map_err(|_| "Media lock failed".to_string())?;
        let Some(position) = file.items.iter().position(|entry| entry.id == id) else {
            return Ok(());
        };
        let entry = file.items.remove(position);
        self.save(&file)?;
        let path = self.dir.join(&entry.file_name);
        if path.exists() {
            fs::remove_file(&path)
                .map_err(|error| format!("Could not remove {}: {error}", path.display()))?;
        }
        Ok(())
    }
}

fn require_name(value: &str, label: &str) -> AppResult<()> {
    if value.trim().is_empty() {
        return Err(format!("{label} name is empty"));
    }
    if value.len() > MAX_NAME_BYTES {
        return Err(format!("{label} name exceeds {MAX_NAME_BYTES} bytes"));
    }
    Ok(())
}

fn require_text(value: &str, label: &str, max_bytes: usize) -> AppResult<()> {
    if value.trim().is_empty() {
        return Err(format!("{label} is empty"));
    }
    if value.len() > max_bytes {
        return Err(format!("{label} exceeds {max_bytes} bytes"));
    }
    Ok(())
}

fn require_attachment(attachment: &AttachmentRef) -> AppResult<()> {
    if attachment.id.trim().is_empty() {
        return Err("Voice note names no recording".to_string());
    }
    if !voice_note_mime_supported(&attachment.mime) {
        return Err(format!(
            "Voice note wears an unaccepted shape: {}",
            attachment.mime
        ));
    }
    if attachment.size_bytes == 0 || attachment.size_bytes > MAX_VOICE_NOTE_BYTES as u64 {
        return Err(format!("Voice note exceeds {MAX_VOICE_NOTE_BYTES} bytes"));
    }
    Ok(())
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
    use tempfile::tempdir;

    fn store() -> (tempfile::TempDir, MessageStore) {
        let dir = tempdir().expect("tempdir");
        let store =
            MessageStore::load_from_path(dir.path().join("talk-messages.json")).expect("store");
        (dir, store)
    }

    #[test]
    fn send_and_list_in_order_with_cursor() {
        let (_dir, store) = store();
        let first = store.send("knight", "dame", "Good morrow.", 100).unwrap();
        let second = store
            .send("dame", "knight", "And to you, knight.", 200)
            .unwrap();
        let third = store
            .send("knight", "dame", "The door holds.", 300)
            .unwrap();
        assert_eq!((first.id, second.id, third.id), (1, 2, 3));
        assert_eq!(store.latest_id().unwrap(), 3);

        // Both members see the whole pair conversation, oldest first.
        for member in ["knight", "dame"] {
            let all = store.list_for(member, 0, 1_000).unwrap();
            assert_eq!(
                all.iter().map(|m| m.id).collect::<Vec<_>>(),
                vec![1, 2, 3],
                "{member} should see the whole conversation"
            );
        }

        // The cursor returns only what is newer than it.
        let newer = store.list_for("dame", first.id, 1_000).unwrap();
        assert_eq!(newer.iter().map(|m| m.id).collect::<Vec<_>>(), vec![2, 3]);
        assert!(
            store
                .list_for("knight", third.id, 1_000)
                .unwrap()
                .is_empty()
        );

        // A name outside the pair has no conversation here.
        assert!(store.list_for("linz", 0, 1_000).unwrap().is_empty());
    }

    #[test]
    fn send_refuses_self_empty_and_oversized() {
        let (_dir, store) = store();
        assert!(store.send("knight", "knight", "Hello?", 1).is_err());
        assert!(store.send("knight", "dame", "", 1).is_err());
        assert!(store.send("knight", "dame", "   ", 1).is_err());
        let oversized = "x".repeat(MAX_MESSAGE_BODY_BYTES + 1);
        assert!(store.send("knight", "dame", &oversized, 1).is_err());
        // Exactly at the cap is a message, not an error.
        let at_cap = "x".repeat(MAX_MESSAGE_BODY_BYTES);
        assert!(store.send("knight", "dame", &at_cap, 1).is_ok());
        // The refusals recorded nothing.
        assert_eq!(store.list_for("knight", 0, 1_000).unwrap().len(), 1);
    }

    #[test]
    fn messages_survive_a_reload() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("talk-messages.json");
        {
            let store = MessageStore::load_from_path(path.clone()).expect("store");
            store.send("knight", "dame", "First words.", 42).unwrap();
            store.send("dame", "knight", "First answer.", 43).unwrap();
        }
        let reopened = MessageStore::load_from_path(path).expect("reopened store");
        let all = reopened.list_for("knight", 0, 1_000).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].body, "First words.");
        assert_eq!(all[1].from, "dame");
        // The id sequence continues where the last life left it.
        let next = reopened.send("knight", "dame", "Again.", 44).unwrap();
        assert_eq!(next.id, 3);
    }

    #[test]
    fn quarantine_withholds_and_restore_returns_the_words() {
        let (_dir, store) = store();
        let message = store.send("dame", "knight", "Held words.", 100).unwrap();
        store.mark_quarantined(message.id).unwrap();
        // The listing keeps the place and the mark, not the words.
        let listing = store.list_for("knight", 0, 1_000).unwrap();
        assert_eq!(listing.len(), 1);
        assert!(listing[0].quarantined);
        assert_eq!(listing[0].body, "");
        // The record itself keeps them whole.
        let record = store.message_by_id(message.id).unwrap().expect("record");
        assert_eq!(record.body, "Held words.");
        // Restoration returns them to the listing, and also
        // lifts a removal: one verb for the panel's word.
        store.mark_restored(message.id).unwrap();
        let listing = store.list_for("knight", 0, 1_000).unwrap();
        assert!(!listing[0].quarantined);
        assert_eq!(listing[0].body, "Held words.");
        store.mark_removed(message.id).unwrap();
        store.mark_restored(message.id).unwrap();
        let listing = store.list_for("dame", 0, 1_000).unwrap();
        assert!(!listing[0].removed);
        assert_eq!(listing[0].body, "Held words.");
    }

    #[test]
    fn a_table_notice_lands_in_the_listing_marked_system() {
        let (_dir, store) = store();
        store.send("knight", "dame", "Good morrow.", 100).unwrap();
        let notice = store
            .send_system_notice("dame", "🔥 The Hunt rides.", 200)
            .unwrap();
        assert_eq!(notice.from, TABLE_SENDER);
        assert!(notice.system);
        let listing = store.list_for("dame", 0, 1_000).unwrap();
        assert_eq!(listing.len(), 2);
        assert!(listing[1].system);
        assert_eq!(listing[1].body, "🔥 The Hunt rides.");
        // The notice is addressed: the other member's listing
        // does not carry dame's copy.
        let listing = store.list_for("knight", 0, 1_000).unwrap();
        assert_eq!(listing.len(), 1);
    }

    fn media_store() -> (tempfile::TempDir, TalkMediaStore) {
        let dir = tempdir().expect("tempdir");
        let store = TalkMediaStore::load_from_paths(
            dir.path().join("talk-media.json"),
            dir.path().join("talk-media"),
        )
        .expect("media store");
        (dir, store)
    }

    /// Minimal bytes that wear the m4a shape: a size word, then ftyp.
    fn tiny_m4a() -> Vec<u8> {
        let mut bytes = vec![0u8, 0, 0, 24];
        bytes.extend_from_slice(b"ftyp");
        bytes.extend_from_slice(b"M4A ");
        bytes.extend_from_slice(&[0u8; 12]);
        bytes
    }

    /// Minimal bytes that wear the ogg shape: the capture pattern.
    fn tiny_ogg() -> Vec<u8> {
        let mut bytes = b"OggS".to_vec();
        bytes.extend_from_slice(&[0u8; 24]);
        bytes
    }

    #[test]
    fn media_upload_claim_attach_and_read_round_trip() {
        let (dir, media) = media_store();
        let bytes = tiny_m4a();
        let entry = media
            .store_upload("knight", "audio/mp4", &bytes, 10)
            .unwrap();
        assert_eq!(entry.size_bytes, bytes.len() as u64);
        assert_eq!(entry.attached_message, None);

        // Only the owner may send it, and only onto one message.
        assert!(media.claim("dame", &entry.id).is_err());
        let reference = media.claim("knight", &entry.id).unwrap();
        assert_eq!(reference.id, entry.id);
        assert_eq!(reference.mime, "audio/mp4");
        media.mark_attached(&entry.id, 7).unwrap();
        assert!(media.claim("knight", &entry.id).is_err());
        assert!(media.mark_attached(&entry.id, 8).is_err());

        // The bytes come back exactly as spoken.
        let stored = media.entry(&entry.id).unwrap().unwrap();
        assert_eq!(stored.attached_message, Some(7));
        assert_eq!(media.read(&stored).unwrap(), bytes);

        // The recording on disk is owner-only.
        let path = dir.path().join("talk-media").join(&stored.file_name);
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);

        // And the index survives a reload.
        let reopened = TalkMediaStore::load_from_paths(
            dir.path().join("talk-media.json"),
            dir.path().join("talk-media"),
        )
        .expect("reopened media store");
        assert_eq!(reopened.entry(&entry.id).unwrap().unwrap(), stored);
    }

    #[test]
    fn media_refuses_wrong_mime_bad_magic_and_oversize() {
        let (dir, media) = media_store();
        // A shape Talk does not speak at all.
        assert!(
            media
                .store_upload("knight", "audio/wav", &tiny_m4a(), 1)
                .is_err()
        );
        // The right name on the wrong bytes, and vice versa.
        assert!(
            media
                .store_upload("knight", "audio/mp4", b"plain words, no ftyp", 1)
                .is_err()
        );
        assert!(
            media
                .store_upload("knight", "audio/ogg", &tiny_m4a(), 1)
                .is_err()
        );
        // Nothing at all.
        assert!(media.store_upload("knight", "audio/mp4", &[], 1).is_err());
        // Over the cap, however well-formed.
        let mut oversized = tiny_m4a();
        oversized.resize(MAX_VOICE_NOTE_BYTES + 1, 0);
        assert!(
            media
                .store_upload("knight", "audio/mp4", &oversized, 1)
                .is_err()
        );
        // Ogg is welcome when it wears the shape.
        let ogg = media
            .store_upload("knight", "audio/ogg", &tiny_ogg(), 1)
            .unwrap();

        // Only the ogg was kept — on disk and in the index.
        let kept: Vec<_> = fs::read_dir(dir.path().join("talk-media"))
            .unwrap()
            .collect();
        assert_eq!(kept.len(), 1);
        let reopened = TalkMediaStore::load_from_paths(
            dir.path().join("talk-media.json"),
            dir.path().join("talk-media"),
        )
        .expect("reopened media store");
        assert!(reopened.entry(&ogg.id).unwrap().is_some());
    }

    #[test]
    fn voice_notes_carry_their_recording() {
        let (_dir, store) = store();
        let (_mdir, media) = media_store();

        // A voice note needs no words at all.
        let entry = media
            .store_upload("knight", "audio/mp4", &tiny_m4a(), 5)
            .unwrap();
        let reference = media.claim("knight", &entry.id).unwrap();
        let note = store
            .send_voice("knight", "dame", "", reference, 100)
            .unwrap();
        assert_eq!(note.attachment.as_ref().unwrap().id, entry.id);
        assert!(note.body.is_empty());

        // A caption may ride along, within the same cap as words.
        let entry2 = media
            .store_upload("dame", "audio/ogg", &tiny_ogg(), 6)
            .unwrap();
        let reference2 = media.claim("dame", &entry2.id).unwrap();
        let captioned = store
            .send_voice("dame", "knight", "Hear this.", reference2, 200)
            .unwrap();
        assert_eq!(captioned.body, "Hear this.");

        // The note is findable by its recording; an unknown id
        // finds nothing, and a text message carries no attachment —
        // and serializes without the field, exactly as in v1.
        let found = store.message_with_attachment(&entry.id).unwrap().unwrap();
        assert_eq!(found.id, note.id);
        assert!(
            store
                .message_with_attachment("no-such-note")
                .unwrap()
                .is_none()
        );
        let words = store.send("knight", "dame", "Words only.", 300).unwrap();
        assert!(words.attachment.is_none());
        let json = serde_json::to_string(&words).unwrap();
        assert!(
            !json.contains("attachment"),
            "text JSON changed shape: {json}"
        );

        // The caption cap holds, and plain words still demand words.
        let entry3 = media
            .store_upload("knight", "audio/mp4", &tiny_m4a(), 7)
            .unwrap();
        let reference3 = media.claim("knight", &entry3.id).unwrap();
        let long_caption = "x".repeat(MAX_MESSAGE_BODY_BYTES + 1);
        assert!(
            store
                .send_voice("knight", "dame", &long_caption, reference3, 400)
                .is_err()
        );
        assert!(store.send("knight", "dame", "", 500).is_err());

        // A pre-v2 record (no attachment field) still loads.
        let legacy = r#"{"id": 9, "from": "knight", "to": "dame",
            "body": "From before voice.", "sent_at_unix": 1}"#;
        let parsed: DirectMessage = serde_json::from_str(legacy).unwrap();
        assert!(parsed.attachment.is_none());
    }

    #[test]
    fn removal_withholds_the_words_but_keeps_the_record() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("talk-messages.json");
        let store = MessageStore::load_from_path(path.clone()).expect("store");
        let judged = store
            .send("dame", "knight", "Words that will be judged.", 100)
            .unwrap();
        let spared = store.send("knight", "dame", "Spared words.", 200).unwrap();
        // An unjudged message serializes without the mark,
        // exactly as before the Table stood up.
        let json = serde_json::to_string(&spared).unwrap();
        assert!(
            !json.contains("removed"),
            "unjudged JSON changed shape: {json}"
        );

        store.mark_removed(judged.id).unwrap();
        // Marking twice is marking once; a missing message refuses.
        store.mark_removed(judged.id).unwrap();
        assert!(store.mark_removed(99).is_err());

        // The listing keeps the message's place and mark, and
        // withholds its words — for both members.
        for member in ["knight", "dame"] {
            let all = store.list_for(member, 0, 1_000).unwrap();
            assert_eq!(all.len(), 2);
            assert!(all[0].removed);
            assert!(all[0].body.is_empty(), "{member} saw removed words");
            assert_eq!(all[0].from, "dame");
            assert!(!all[1].removed);
            assert_eq!(all[1].body, "Spared words.");
        }

        // The record itself is untouched: by id, the words are
        // still there for the Table's case snapshot.
        let record = store.message_by_id(judged.id).unwrap().unwrap();
        assert_eq!(record.body, "Words that will be judged.");
        assert!(record.removed);
        assert!(store.message_by_id(99).unwrap().is_none());

        // And the mark survives a reload.
        let reopened = MessageStore::load_from_path(path).expect("reopened store");
        let all = reopened.list_for("knight", 0, 1_000).unwrap();
        assert!(all[0].removed && all[0].body.is_empty());
    }

    #[test]
    fn a_vanishing_message_round_trips_and_then_is_gone() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("talk-messages.json");
        let store = MessageStore::load_from_path(path.clone()).expect("store");
        // Sent at 1_000 with a day's fuse: it stands until 87_400.
        let lit = store
            .send_vanishing(
                "knight",
                "dame",
                "Burn after a day.",
                VANISH_AFTER_A_DAY,
                1_000,
            )
            .unwrap();
        assert_eq!(lit.vanish_after_seconds, Some(VANISH_AFTER_A_DAY));
        assert_eq!(lit.vanishes_at_unix, Some(1_000 + VANISH_AFTER_A_DAY));
        let staying = store.send("dame", "knight", "I stay.", 1_100).unwrap();
        // A staying message serializes exactly as it did in v1:
        // no fuse fields on the wire at all.
        let json = serde_json::to_string(&staying).unwrap();
        assert!(
            !json.contains("vanish"),
            "unfused JSON changed shape: {json}"
        );

        // Before the fuse ends, both members read the words.
        for member in ["knight", "dame"] {
            let all = store.list_for(member, 0, 87_399).unwrap();
            assert_eq!(
                all.len(),
                2,
                "{member} should see both before the fuse ends"
            );
            assert_eq!(all[0].body, "Burn after a day.");
        }
        // At the fuse's end the listing answers as if the words
        // were never spoken: no body, no place, no count.
        for member in ["knight", "dame"] {
            let all = store.list_for(member, 0, 87_400).unwrap();
            assert_eq!(all.len(), 1);
            assert_eq!(all[0].body, "I stay.");
        }
        // The sweep makes the store itself match: the record is
        // deleted, and a reload does not resurrect it.
        let carried = store.sweep_expired(87_400).unwrap();
        assert!(carried.is_empty(), "a text message carries no recording");
        assert!(store.message_by_id(lit.id).unwrap().is_none());
        let reopened = MessageStore::load_from_path(path).expect("reopened store");
        assert_eq!(reopened.list_for("knight", 0, 87_400).unwrap().len(), 1);
        // The staying message is never the sweep's business.
        assert_eq!(reopened.sweep_expired(u64::MAX - 1).unwrap().len(), 0);
        assert_eq!(reopened.list_for("knight", 0, 0).unwrap().len(), 1);
    }

    #[test]
    fn only_the_three_fuses_are_lit() {
        let (_dir, store) = store();
        for bad in [0u64, 59, 3_601, 90_000, u64::MAX] {
            let refused = store.send_vanishing("knight", "dame", "Words.", bad, 100);
            assert!(refused.is_err(), "fuse {bad} must be refused");
            assert_eq!(refused.unwrap_err(), VANISH_FUSE_WORDS);
        }
        for good in [
            VANISH_AFTER_AN_HOUR,
            VANISH_AFTER_A_DAY,
            VANISH_AFTER_A_WEEK,
        ] {
            assert!(
                store
                    .send_vanishing("knight", "dame", "Words.", good, 100)
                    .is_ok()
            );
        }
        // The refusals recorded nothing.
        assert_eq!(store.list_for("knight", 0, 100).unwrap().len(), 3);
    }

    #[test]
    fn a_vanishing_voice_note_takes_its_bytes_with_it() {
        let (dir, media) = media_store();
        let messages = MessageStore::load_from_path(dir.path().join("talk-messages.json"))
            .expect("messages store");
        let bytes = tiny_m4a();
        let entry = media
            .store_upload("knight", "audio/mp4", &bytes, 10)
            .unwrap();
        let reference = media.claim("knight", &entry.id).unwrap();
        let note = messages
            .send_voice_vanishing("knight", "dame", "", reference, VANISH_AFTER_AN_HOUR, 1_000)
            .unwrap();
        media.mark_attached(&entry.id, note.id).unwrap();
        // Before the fuse ends the note stands and its bytes read.
        assert_eq!(messages.list_for("dame", 0, 4_599).unwrap().len(), 1);
        let held = media.entry(&entry.id).unwrap().expect("entry");
        assert_eq!(media.read(&held).unwrap(), bytes);
        // The sweep names the recording; deleting it takes the
        // index entry and the file both.
        let carried = messages.sweep_expired(4_600).unwrap();
        assert_eq!(carried.len(), 1);
        assert_eq!(carried[0].id, entry.id);
        media.delete(&carried[0].id).unwrap();
        assert!(media.entry(&entry.id).unwrap().is_none());
        assert!(!dir.path().join("talk-media").join(&held.file_name).exists());
        // Gone is gone, asked twice or once.
        media.delete(&entry.id).unwrap();
        assert!(messages.list_for("dame", 0, 4_600).unwrap().is_empty());
    }

    #[test]
    fn old_messages_without_a_fuse_load_unchanged() {
        // A file written before vanishing existed: no fuse
        // fields anywhere. It loads, lists, and never expires.
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("talk-messages.json");
        std::fs::write(
            &path,
            r#"{"next_id":2,"items":[{"id":1,"from":"knight","to":"dame","body":"Old words.","sent_at_unix":50}]}"#,
        )
        .unwrap();
        let store = MessageStore::load_from_path(path).expect("store");
        let all = store.list_for("dame", 0, u64::MAX - 1).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].body, "Old words.");
        assert_eq!(all[0].vanish_after_seconds, None);
        assert!(store.sweep_expired(u64::MAX - 1).unwrap().is_empty());
    }
}
