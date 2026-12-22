//! Tally — the polling app (app #34; founder order 2026-12-13).
//!
//! "Ask a question, let people vote, watch the count together."
//! A tally is a count, and the old tally sticks were split so both
//! sides held proof of it. This store keeps every poll made
//! anywhere in Macksie in one place, and keeps the count honest.
//!
//! THE FAIRNESS LAW (canon): counts are counts. There is no
//! weighting, no boosting, no sponsored poll, and no ranking by
//! engagement. Every listing is ordered by time alone — newest
//! first, or soonest-closing first. A vote is worth one.
//!
//! ONE MEMBER, ONE VOTE: votes are kept in a map keyed by the
//! member's account name, so a second vote from the same member
//! *replaces* the first (when changing is allowed) and can never
//! add to it. The key is taken from the session by the route,
//! never from a body, and this store has no road that writes a
//! vote without a member name. Unsaved trolls cannot vote (they
//! are free to mint, so a vote from one would not be one member's
//! vote); a saved troll is a member account and votes like any.
//!
//! Who may post the Daily Question (a knight or dame — a founding
//! account) is read by the route from `crate::accounts`, never from
//! a request. Round Table *seats* are deliberately not used: sitting
//! is voluntary, so a seat is self-assigned.

use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Mutex,
};
use uuid::Uuid;

pub const TALLY_FILE: &str = "tally.json";
pub const MIN_CHOICES: usize = 2;
pub const MAX_CHOICES: usize = 6;
pub const MAX_QUESTION_BYTES: usize = 500;
pub const MAX_LABEL_BYTES: usize = 120;
pub const MAX_PENDING_SUGGESTIONS: usize = 12;
pub const SCALE_MAX: u32 = 100;
pub const HOUR: u64 = 3600;
pub const DAY: u64 = 86_400;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    PickOne,
    PickMany,
    Ranked,
    Rate,
    Scale,
}

impl Kind {
    pub fn parse(raw: &str) -> Option<Kind> {
        match raw {
            "pick_one" => Some(Kind::PickOne),
            "pick_many" => Some(Kind::PickMany),
            "ranked" => Some(Kind::Ranked),
            "rate" => Some(Kind::Rate),
            "scale" => Some(Kind::Scale),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Choice {
    pub id: String,
    pub label: String,
    /// A choice can be a photo: a Pic/Library reference, kept as given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<String>,
    /// Suggested by another member; hidden until the asker approves.
    #[serde(default)]
    pub suggested_by: Option<String>,
    pub approved: bool,
}

/// Where a poll was attached: a Plaza post, a Commons topic, or a Room.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Attach {
    /// `plaza`, `commons`, or `room`.
    pub surface: String,
    pub target_id: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Answer {
    /// Choice ids: exactly one for pick-one, one or more for pick-many.
    Choices(Vec<String>),
    /// Every approved choice id, best first.
    Ranking(Vec<String>),
    /// 1–5.
    Rating(u32),
    /// 0–100.
    Scale(u32),
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Vote {
    pub answer: Answer,
    pub voted_at_unix: u64,
    #[serde(default)]
    pub changed: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Poll {
    pub poll_id: String,
    pub asker: String,
    pub question: String,
    pub kind: Kind,
    /// One-tap Yes/No: a pick-one whose two choices are Yes and No.
    #[serde(default)]
    pub yes_no: bool,
    pub choices: Vec<Choice>,
    pub created_at_unix: u64,
    /// The printed deadline; `None` means it never closes.
    #[serde(default)]
    pub closes_at_unix: Option<u64>,
    /// Set when the poll closed (by hand or by its deadline). A
    /// closed poll is stamped FINAL and never changes again.
    #[serde(default)]
    pub closed_at_unix: Option<u64>,
    /// May voters change their vote before it closes?
    pub allow_change: bool,
    /// Named votes show on the voter's Wall; quiet polls count only.
    pub named: bool,
    /// Results hidden until the member has voted.
    pub hide_until_voted: bool,
    #[serde(default)]
    pub attach: Option<Attach>,
    /// The Daily Question's day (`unix / 86400`), when this is one.
    #[serde(default)]
    pub daily_day: Option<u64>,
    #[serde(default)]
    pub pinned: bool,
    /// One vote per member — the key is the account name.
    #[serde(default)]
    pub votes: BTreeMap<String, Vote>,
}

impl Poll {
    pub fn is_closed(&self) -> bool {
        self.closed_at_unix.is_some()
    }

    pub fn approved_choices(&self) -> impl Iterator<Item = &Choice> {
        self.choices.iter().filter(|c| c.approved)
    }
}

#[derive(Debug, Deserialize)]
pub struct NewPoll {
    pub question: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default)]
    pub yes_no: bool,
    #[serde(default)]
    pub choices: Vec<NewChoice>,
    /// `hour`, `day`, `week`, or `never`.
    #[serde(default)]
    pub closes_in: Option<String>,
    #[serde(default = "yes")]
    pub allow_change: bool,
    #[serde(default)]
    pub named: bool,
    #[serde(default)]
    pub hide_until_voted: bool,
    #[serde(default)]
    pub attach: Option<Attach>,
}

#[derive(Debug, Deserialize)]
pub struct NewChoice {
    pub label: String,
    #[serde(default)]
    pub photo: Option<String>,
}

fn default_kind() -> String {
    "pick_one".to_string()
}
fn yes() -> bool {
    true
}

pub fn closes_in_seconds(word: &str) -> AppResult<Option<u64>> {
    match word {
        "hour" => Ok(Some(HOUR)),
        "day" => Ok(Some(DAY)),
        "week" => Ok(Some(7 * DAY)),
        "never" => Ok(None),
        _ => Err("Closes in: choose hour, day, week, or never.".to_string()),
    }
}

#[derive(Default, Deserialize, Serialize)]
struct TallyFile {
    #[serde(default)]
    polls: Vec<Poll>,
}

pub struct TallyStore {
    path: PathBuf,
    data: Mutex<TallyFile>,
}

pub fn load_tally_store(base_dir: Option<&Path>) -> AppResult<TallyStore> {
    let path = match base_dir {
        Some(dir) => dir.join(TALLY_FILE),
        None => PathBuf::from(TALLY_FILE),
    };
    TallyStore::load_from_path(path)
}

fn clean(text: &str, max: usize, what: &str) -> AppResult<String> {
    let text = text.trim();
    if text.is_empty() || text.len() > max {
        return Err(format!("{what} must be between 1 and {max} bytes."));
    }
    Ok(text.to_string())
}

/// Close every poll whose deadline has passed. The close is
/// stamped at the deadline itself, so the FINAL time is the printed one.
fn sweep(file: &mut TallyFile, now: u64) -> bool {
    let mut changed = false;
    for poll in &mut file.polls {
        if poll.closed_at_unix.is_none()
            && let Some(deadline) = poll.closes_at_unix
            && deadline <= now
        {
            poll.closed_at_unix = Some(deadline);
            changed = true;
        }
    }
    changed
}

impl TallyStore {
    pub fn load_from_path(path: PathBuf) -> AppResult<Self> {
        let data = load_json::<TallyFile>(&path)?;
        Ok(Self {
            path,
            data: Mutex::new(data),
        })
    }

    /// Lock, sweep deadlines, and save if the sweep closed anything.
    fn open(&self, now: u64) -> AppResult<std::sync::MutexGuard<'_, TallyFile>> {
        let mut data = self
            .data
            .lock()
            .map_err(|error| format!("Lock poisoned: {error}"))?;
        if sweep(&mut data, now) {
            save_json(&self.path, &*data)?;
        }
        Ok(data)
    }

    fn save(&self, data: &TallyFile) -> AppResult<()> {
        save_json(&self.path, data)
    }

    pub fn create_poll(
        &self,
        asker: &str,
        new: NewPoll,
        daily_day: Option<u64>,
        now: u64,
    ) -> AppResult<Poll> {
        let question = clean(&new.question, MAX_QUESTION_BYTES, "The question")?;
        let kind = Kind::parse(&new.kind).ok_or_else(|| {
            "Kind: choose pick_one, pick_many, ranked, rate, or scale.".to_string()
        })?;
        let closes_at = match new.closes_in.as_deref() {
            None => None,
            Some(word) => closes_in_seconds(word)?.map(|secs| now + secs),
        };
        let mut choices: Vec<Choice> = Vec::new();
        let yes_no = new.yes_no;
        if yes_no {
            if kind != Kind::PickOne {
                return Err("A Yes/No poll is a pick-one.".to_string());
            }
            for label in ["Yes", "No"] {
                choices.push(Choice {
                    id: Uuid::new_v4().to_string(),
                    label: label.to_string(),
                    photo: None,
                    suggested_by: None,
                    approved: true,
                });
            }
        } else if matches!(kind, Kind::Rate | Kind::Scale) {
            if !new.choices.is_empty() {
                return Err("A rating or a scale has no choices — just the question.".to_string());
            }
        } else {
            if new.choices.len() < MIN_CHOICES || new.choices.len() > MAX_CHOICES {
                return Err(format!(
                    "Give between {MIN_CHOICES} and {MAX_CHOICES} choices."
                ));
            }
            for choice in &new.choices {
                choices.push(Choice {
                    id: Uuid::new_v4().to_string(),
                    label: clean(&choice.label, MAX_LABEL_BYTES, "A choice")?,
                    photo: choice.photo.clone().filter(|p| !p.trim().is_empty()),
                    suggested_by: None,
                    approved: true,
                });
            }
            let mut seen: Vec<String> = choices.iter().map(|c| c.label.to_lowercase()).collect();
            seen.sort();
            seen.dedup();
            if seen.len() != choices.len() {
                return Err("Two choices say the same thing.".to_string());
            }
        }
        let poll = Poll {
            poll_id: Uuid::new_v4().to_string(),
            asker: asker.to_string(),
            question,
            kind,
            yes_no,
            choices,
            created_at_unix: now,
            closes_at_unix: closes_at,
            closed_at_unix: None,
            allow_change: new.allow_change,
            named: new.named,
            hide_until_voted: new.hide_until_voted,
            attach: new.attach,
            daily_day,
            pinned: false,
            votes: BTreeMap::new(),
        };
        let mut data = self.open(now)?;
        if let Some(day) = daily_day
            && data.polls.iter().any(|p| p.daily_day == Some(day))
        {
            return Err("Today's Daily Question is already posted.".to_string());
        }
        data.polls.push(poll.clone());
        self.save(&data)?;
        Ok(poll)
    }

    pub fn get(&self, poll_id: &str, now: u64) -> AppResult<Option<Poll>> {
        let data = self.open(now)?;
        Ok(data.polls.iter().find(|p| p.poll_id == poll_id).cloned())
    }

    /// Every poll, in store (creation) order. Routes filter by
    /// what the caller may see and order by time only.
    pub fn all(&self, now: u64) -> AppResult<Vec<Poll>> {
        Ok(self.open(now)?.polls.clone())
    }

    pub fn daily_for(&self, day: u64, now: u64) -> AppResult<Option<Poll>> {
        let data = self.open(now)?;
        Ok(data
            .polls
            .iter()
            .find(|p| p.daily_day == Some(day))
            .cloned())
    }

    /// Cast or change a vote. `member` is the session's account
    /// name; the vote is keyed by it, so it is one member, one vote.
    pub fn cast_vote(
        &self,
        poll_id: &str,
        member: &str,
        answer: Answer,
        now: u64,
    ) -> AppResult<Poll> {
        let mut data = self.open(now)?;
        let poll = data
            .polls
            .iter_mut()
            .find(|p| p.poll_id == poll_id)
            .ok_or_else(|| "No such poll.".to_string())?;
        if poll.is_closed() {
            return Err("This poll is closed. Its count is final.".to_string());
        }
        validate_answer(poll, &answer)?;
        let changed = match poll.votes.get(member) {
            Some(_) if !poll.allow_change => {
                return Err("You already voted, and the asker has locked votes.".to_string());
            }
            Some(_) => true,
            None => false,
        };
        poll.votes.insert(
            member.to_string(),
            Vote {
                answer,
                voted_at_unix: now,
                changed,
            },
        );
        let poll = poll.clone();
        self.save(&data)?;
        Ok(poll)
    }

    /// Anyone may suggest an extra choice; it stays hidden until
    /// the asker approves it.
    pub fn suggest(
        &self,
        poll_id: &str,
        member: &str,
        label: &str,
        photo: Option<String>,
        now: u64,
    ) -> AppResult<Choice> {
        let label = clean(label, MAX_LABEL_BYTES, "A choice")?;
        let mut data = self.open(now)?;
        let poll = data
            .polls
            .iter_mut()
            .find(|p| p.poll_id == poll_id)
            .ok_or_else(|| "No such poll.".to_string())?;
        if poll.is_closed() {
            return Err("This poll is closed.".to_string());
        }
        if !matches!(poll.kind, Kind::PickOne | Kind::PickMany | Kind::Ranked) || poll.yes_no {
            return Err("This poll takes no extra choices.".to_string());
        }
        if poll
            .choices
            .iter()
            .any(|c| c.label.to_lowercase() == label.to_lowercase())
        {
            return Err("That choice is already there.".to_string());
        }
        let pending = poll.choices.iter().filter(|c| !c.approved).count();
        if pending >= MAX_PENDING_SUGGESTIONS {
            return Err("Too many suggestions are waiting on the asker.".to_string());
        }
        let choice = Choice {
            id: Uuid::new_v4().to_string(),
            label,
            photo: photo.filter(|p| !p.trim().is_empty()),
            suggested_by: Some(member.to_string()),
            approved: false,
        };
        poll.choices.push(choice.clone());
        self.save(&data)?;
        Ok(choice)
    }

    /// The asker approves or declines a suggestion. Approval never
    /// disturbs votes already cast. A Ranked poll's existing rankings
    /// stay valid: a ranking missing the newcomer counts it last.
    pub fn decide_suggestion(
        &self,
        poll_id: &str,
        asker: &str,
        choice_id: &str,
        approve: bool,
        now: u64,
    ) -> AppResult<Poll> {
        let mut data = self.open(now)?;
        let poll = data
            .polls
            .iter_mut()
            .find(|p| p.poll_id == poll_id && p.asker == asker)
            .ok_or_else(|| "No such poll.".to_string())?;
        if poll.is_closed() {
            return Err("This poll is closed.".to_string());
        }
        let position = poll
            .choices
            .iter()
            .position(|c| c.id == choice_id && !c.approved)
            .ok_or_else(|| "No such suggestion.".to_string())?;
        if approve {
            if poll.approved_choices().count() >= MAX_CHOICES {
                return Err(format!("A poll holds at most {MAX_CHOICES} choices."));
            }
            poll.choices[position].approved = true;
        } else {
            poll.choices.remove(position);
        }
        let poll = poll.clone();
        self.save(&data)?;
        Ok(poll)
    }

    /// Set a poll's deadline once, at creation (the Daily Question's
    /// end of day). A poll that already has a deadline keeps it.
    pub fn set_deadline(&self, poll_id: &str, at: u64, now: u64) -> AppResult<Poll> {
        let mut data = self.open(now)?;
        let poll = data
            .polls
            .iter_mut()
            .find(|p| p.poll_id == poll_id)
            .ok_or_else(|| "No such poll.".to_string())?;
        if poll.closes_at_unix.is_none() && !poll.is_closed() {
            poll.closes_at_unix = Some(at);
        }
        let poll = poll.clone();
        self.save(&data)?;
        Ok(poll)
    }

    pub fn close(&self, poll_id: &str, asker: &str, now: u64) -> AppResult<Poll> {
        let mut data = self.open(now)?;
        let poll = data
            .polls
            .iter_mut()
            .find(|p| p.poll_id == poll_id && p.asker == asker)
            .ok_or_else(|| "No such poll.".to_string())?;
        if poll.closed_at_unix.is_none() {
            poll.closed_at_unix = Some(now);
        }
        let poll = poll.clone();
        self.save(&data)?;
        Ok(poll)
    }

    /// The asker pins a FINAL result to their Wall (or takes it down).
    pub fn pin(&self, poll_id: &str, asker: &str, pinned: bool, now: u64) -> AppResult<Poll> {
        let mut data = self.open(now)?;
        let poll = data
            .polls
            .iter_mut()
            .find(|p| p.poll_id == poll_id && p.asker == asker)
            .ok_or_else(|| "No such poll.".to_string())?;
        if !poll.is_closed() {
            return Err("Only a closed poll, with its FINAL count, can be pinned.".to_string());
        }
        poll.pinned = pinned;
        let poll = poll.clone();
        self.save(&data)?;
        Ok(poll)
    }
}

fn validate_answer(poll: &Poll, answer: &Answer) -> AppResult<()> {
    let ids: Vec<&str> = poll.approved_choices().map(|c| c.id.as_str()).collect();
    match (poll.kind, answer) {
        (Kind::PickOne, Answer::Choices(picked)) => {
            if picked.len() != 1 || !ids.contains(&picked[0].as_str()) {
                return Err("Pick exactly one of the choices.".to_string());
            }
        }
        (Kind::PickMany, Answer::Choices(picked)) => {
            let mut unique = picked.clone();
            unique.sort();
            unique.dedup();
            if picked.is_empty()
                || unique.len() != picked.len()
                || picked.iter().any(|id| !ids.contains(&id.as_str()))
            {
                return Err("Pick one or more of the choices, each once.".to_string());
            }
        }
        (Kind::Ranked, Answer::Ranking(order)) => {
            let mut unique = order.clone();
            unique.sort();
            unique.dedup();
            if order.is_empty()
                || unique.len() != order.len()
                || order.iter().any(|id| !ids.contains(&id.as_str()))
            {
                return Err("Rank the choices in order, each once.".to_string());
            }
        }
        (Kind::Rate, Answer::Rating(stars)) => {
            if !(1..=5).contains(stars) {
                return Err("Rate from 1 to 5.".to_string());
            }
        }
        (Kind::Scale, Answer::Scale(at)) => {
            if *at > SCALE_MAX {
                return Err(format!("Slide between 0 and {SCALE_MAX}."));
            }
        }
        _ => return Err("That answer does not fit this kind of poll.".to_string()),
    }
    Ok(())
}

/// The honest count of a poll — plain numbers, no weighting. The
/// route decides whether the caller may see it.
pub fn count(poll: &Poll) -> serde_json::Value {
    use serde_json::json;
    let voters = poll.votes.len();
    match poll.kind {
        Kind::PickOne | Kind::PickMany => {
            let rows: Vec<_> = poll
                .approved_choices()
                .map(|c| {
                    let n = poll
                        .votes
                        .values()
                        .filter(
                            |v| matches!(&v.answer, Answer::Choices(ids) if ids.contains(&c.id)),
                        )
                        .count();
                    json!({ "choice_id": c.id, "label": c.label, "votes": n })
                })
                .collect();
            json!({ "voters": voters, "choices": rows })
        }
        Kind::Ranked => {
            // Borda: with n approved choices a first place is worth n,
            // the last 1; an unranked choice is worth 0. Each ballot
            // is worth the same total possible, one ballot one voice.
            let approved: Vec<&Choice> = poll.approved_choices().collect();
            let n = approved.len();
            let rows: Vec<_> = approved
                .iter()
                .map(|c| {
                    let (mut points, mut firsts) = (0usize, 0usize);
                    for vote in poll.votes.values() {
                        if let Answer::Ranking(order) = &vote.answer
                            && let Some(place) = order.iter().position(|id| id == &c.id)
                        {
                            points += n - place;
                            if place == 0 {
                                firsts += 1;
                            }
                        }
                    }
                    json!({ "choice_id": c.id, "label": c.label, "first_places": firsts, "points": points })
                })
                .collect();
            json!({ "voters": voters, "choices": rows })
        }
        Kind::Rate => {
            let mut hist = [0usize; 5];
            let mut sum = 0u64;
            for vote in poll.votes.values() {
                if let Answer::Rating(s) = vote.answer {
                    hist[(s - 1) as usize] += 1;
                    sum += u64::from(s);
                }
            }
            let average = if voters == 0 {
                0.0
            } else {
                sum as f64 / voters as f64
            };
            json!({ "voters": voters, "stars": hist, "average": (average * 100.0).round() / 100.0 })
        }
        Kind::Scale => {
            let mut hist = [0usize; 10];
            let mut sum = 0u64;
            for vote in poll.votes.values() {
                if let Answer::Scale(at) = vote.answer {
                    hist[((at as usize) / 10).min(9)] += 1;
                    sum += u64::from(at);
                }
            }
            let average = if voters == 0 {
                0.0
            } else {
                sum as f64 / voters as f64
            };
            json!({ "voters": voters, "bands": hist, "average": (average * 10.0).round() / 10.0 })
        }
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

    fn store() -> (tempfile::TempDir, TallyStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = TallyStore::load_from_path(dir.path().join("tally.json")).expect("store");
        (dir, store)
    }

    fn pick(question: &str, kind: &str) -> NewPoll {
        NewPoll {
            question: question.to_string(),
            kind: kind.to_string(),
            yes_no: false,
            choices: vec![
                NewChoice {
                    label: "Red".into(),
                    photo: None,
                },
                NewChoice {
                    label: "Blue".into(),
                    photo: None,
                },
                NewChoice {
                    label: "Green".into(),
                    photo: None,
                },
            ],
            closes_in: Some("day".into()),
            allow_change: true,
            named: false,
            hide_until_voted: false,
            attach: None,
        }
    }

    #[test]
    fn one_member_one_vote_a_second_vote_replaces_never_adds() {
        let (_d, s) = store();
        let poll = s
            .create_poll("knight", pick("Colour?", "pick_one"), None, 100)
            .unwrap();
        let (red, blue) = (poll.choices[0].id.clone(), poll.choices[1].id.clone());
        s.cast_vote(
            &poll.poll_id,
            "dame",
            Answer::Choices(vec![red.clone()]),
            101,
        )
        .unwrap();
        let after = s
            .cast_vote(
                &poll.poll_id,
                "dame",
                Answer::Choices(vec![blue.clone()]),
                102,
            )
            .unwrap();
        assert_eq!(after.votes.len(), 1);
        let c = count(&after);
        assert_eq!(c["voters"], 1);
        assert_eq!(c["choices"][0]["votes"], 0);
        assert_eq!(c["choices"][1]["votes"], 1);
        assert!(after.votes["dame"].changed);
    }

    #[test]
    fn locked_polls_refuse_a_change_and_closed_polls_refuse_everything() {
        let (_d, s) = store();
        let mut new = pick("Colour?", "pick_one");
        new.allow_change = false;
        let poll = s.create_poll("knight", new, None, 100).unwrap();
        let red = poll.choices[0].id.clone();
        s.cast_vote(
            &poll.poll_id,
            "dame",
            Answer::Choices(vec![red.clone()]),
            101,
        )
        .unwrap();
        assert!(
            s.cast_vote(
                &poll.poll_id,
                "dame",
                Answer::Choices(vec![red.clone()]),
                102
            )
            .is_err()
        );
        // The deadline passes: closed at the printed time, FINAL.
        let closed = s.get(&poll.poll_id, 100 + DAY + 5).unwrap().unwrap();
        assert_eq!(closed.closed_at_unix, Some(100 + DAY));
        assert!(
            s.cast_vote(
                &poll.poll_id,
                "page",
                Answer::Choices(vec![red]),
                100 + DAY + 6
            )
            .is_err()
        );
    }

    #[test]
    fn answers_must_fit_the_kind() {
        let (_d, s) = store();
        let poll = s
            .create_poll("knight", pick("Colour?", "pick_one"), None, 1)
            .unwrap();
        let ids: Vec<String> = poll.choices.iter().map(|c| c.id.clone()).collect();
        assert!(
            s.cast_vote(&poll.poll_id, "a", Answer::Choices(ids.clone()), 2)
                .is_err()
        );
        assert!(
            s.cast_vote(&poll.poll_id, "a", Answer::Rating(3), 2)
                .is_err()
        );
        assert!(
            s.cast_vote(&poll.poll_id, "a", Answer::Choices(vec!["nope".into()]), 2)
                .is_err()
        );
        let many = s
            .create_poll("knight", pick("Which?", "pick_many"), None, 1)
            .unwrap();
        let mids: Vec<String> = many.choices.iter().map(|c| c.id.clone()).collect();
        assert!(
            s.cast_vote(&many.poll_id, "a", Answer::Choices(mids[..2].to_vec()), 2)
                .is_ok()
        );
        assert!(
            s.cast_vote(
                &many.poll_id,
                "b",
                Answer::Choices(vec![mids[0].clone(), mids[0].clone()]),
                2
            )
            .is_err()
        );
    }

    #[test]
    fn ranked_rate_scale_and_yes_no_count_plainly() {
        let (_d, s) = store();
        let ranked = s
            .create_poll("k", pick("Rank?", "ranked"), None, 1)
            .unwrap();
        let r: Vec<String> = ranked.choices.iter().map(|c| c.id.clone()).collect();
        s.cast_vote(
            &ranked.poll_id,
            "a",
            Answer::Ranking(vec![r[0].clone(), r[1].clone(), r[2].clone()]),
            2,
        )
        .unwrap();
        let p = s
            .cast_vote(
                &ranked.poll_id,
                "b",
                Answer::Ranking(vec![r[1].clone(), r[0].clone()]),
                2,
            )
            .unwrap();
        let c = count(&p);
        assert_eq!(c["choices"][0]["points"], 3 + 2);
        assert_eq!(c["choices"][1]["first_places"], 1);

        let rate = s
            .create_poll(
                "k",
                NewPoll {
                    choices: vec![],
                    ..pick("Stars?", "rate")
                },
                None,
                1,
            )
            .unwrap();
        s.cast_vote(&rate.poll_id, "a", Answer::Rating(5), 2)
            .unwrap();
        let p = s
            .cast_vote(&rate.poll_id, "b", Answer::Rating(2), 2)
            .unwrap();
        assert_eq!(count(&p)["average"], 3.5);
        assert!(
            s.cast_vote(&rate.poll_id, "c", Answer::Rating(6), 2)
                .is_err()
        );

        let scale = s
            .create_poll(
                "k",
                NewPoll {
                    choices: vec![],
                    ..pick("How much?", "scale")
                },
                None,
                1,
            )
            .unwrap();
        let p = s
            .cast_vote(&scale.poll_id, "a", Answer::Scale(100), 2)
            .unwrap();
        assert_eq!(count(&p)["bands"][9], 1);

        let yn = s
            .create_poll(
                "k",
                NewPoll {
                    yes_no: true,
                    choices: vec![],
                    ..pick("Ok?", "pick_one")
                },
                None,
                1,
            )
            .unwrap();
        assert_eq!(yn.choices.len(), 2);
        assert_eq!(yn.choices[0].label, "Yes");
    }

    #[test]
    fn suggestions_wait_for_the_asker() {
        let (_d, s) = store();
        let poll = s
            .create_poll("knight", pick("Colour?", "pick_one"), None, 1)
            .unwrap();
        let choice = s.suggest(&poll.poll_id, "dame", "Pink", None, 2).unwrap();
        let seen = s.get(&poll.poll_id, 3).unwrap().unwrap();
        assert_eq!(seen.approved_choices().count(), 3);
        assert!(
            s.cast_vote(
                &poll.poll_id,
                "p",
                Answer::Choices(vec![choice.id.clone()]),
                3
            )
            .is_err()
        );
        // Only the asker decides.
        assert!(
            s.decide_suggestion(&poll.poll_id, "dame", &choice.id, true, 4)
                .is_err()
        );
        let approved = s
            .decide_suggestion(&poll.poll_id, "knight", &choice.id, true, 4)
            .unwrap();
        assert_eq!(approved.approved_choices().count(), 4);
        assert!(
            s.cast_vote(&poll.poll_id, "p", Answer::Choices(vec![choice.id]), 5)
                .is_ok()
        );
    }

    #[test]
    fn the_daily_question_is_one_a_day_and_pinning_needs_final() {
        let (_d, s) = store();
        let day = 20_000;
        s.create_poll("knight", pick("Today?", "pick_one"), Some(day), 1)
            .unwrap();
        assert!(
            s.create_poll("dame", pick("Again?", "pick_one"), Some(day), 2)
                .is_err()
        );
        assert!(s.daily_for(day, 3).unwrap().is_some());
        let poll = s
            .create_poll("knight", pick("Pin?", "pick_one"), None, 1)
            .unwrap();
        assert!(s.pin(&poll.poll_id, "knight", true, 2).is_err());
        s.close(&poll.poll_id, "knight", 3).unwrap();
        assert!(s.close(&poll.poll_id, "dame", 4).is_err());
        assert!(s.pin(&poll.poll_id, "knight", true, 5).unwrap().pinned);
    }

    #[test]
    fn choice_bounds_hold() {
        let (_d, s) = store();
        let mut one = pick("x?", "pick_one");
        one.choices.truncate(1);
        assert!(s.create_poll("k", one, None, 1).is_err());
        let mut seven = pick("x?", "pick_one");
        for n in 0..4 {
            seven.choices.push(NewChoice {
                label: format!("c{n}"),
                photo: None,
            });
        }
        assert!(s.create_poll("k", seven, None, 1).is_err());
    }
}
