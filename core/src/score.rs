//! THE SCORE (docs/APPS-PLAN.md, "Money, the Score, and members as
//! owners"): one number per person across every app. It goes up for
//! things that make Macksie better and down for things that hurt it,
//! and every change is written down with its reason, so anyone can
//! see exactly how their Score was made. No hidden factors.
//!
//! The Score is earned, never bought, and never traded. No money
//! moves here: the profit share it will one day weigh waits on the
//! founder's legal choice. This file only keeps the honest ledger.
//!
//! Farming is capped: each kind of gain counts at most a few times a
//! day, so a hundred empty posts earn no more than a handful.
//!
//! Storage: `score.json` in the state dir (0600, tmp+rename through
//! the atomic private-file helper), entries append-only.

use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::paths::write_private_file_atomic;

/// What moved a Score. The words are what the person reads.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Posted,
    Cheered,
    Uncheered,
    Answered,
    ReportUpheld,
    HeldByTable,
    Founder,
    Adjusted,
}

impl Kind {
    pub fn points(self) -> i64 {
        match self {
            Kind::Posted => 2,
            Kind::Cheered => 1,
            Kind::Uncheered => -1,
            Kind::Answered => 1,
            Kind::ReportUpheld => -25,
            Kind::HeldByTable => -5,
            Kind::Founder => 100,
            Kind::Adjusted => 0,
        }
    }

    /// The most times a day this kind may raise one person's Score.
    /// Losses and the Table's own marks are never capped.
    fn daily_cap(self) -> Option<usize> {
        match self {
            Kind::Posted => Some(5),
            Kind::Cheered => Some(50),
            Kind::Answered => Some(10),
            _ => None,
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Kind::Posted => "You posted on the Plaza",
            Kind::Cheered => "Someone cheered your post",
            Kind::Uncheered => "A cheer was taken back",
            Kind::Answered => "You answered a post",
            Kind::ReportUpheld => "The Table upheld a report on your post",
            Kind::HeldByTable => "The Table held your post",
            Kind::Founder => "Founding member",
            Kind::Adjusted => "Set by the Table",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub kind: Kind,
    pub points: i64,
    /// What it was about (a post id), when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// A plain note, for the Table's adjustments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub at_unix: u64,
}

#[derive(Default, Serialize, Deserialize)]
struct Data {
    #[serde(default)]
    people: BTreeMap<String, Vec<Entry>>,
}

pub struct ScoreStore {
    path: Option<PathBuf>,
    data: Mutex<Data>,
}

/// The Score's levels: a badge on your hex. Names are medieval, plain.
pub fn level(total: i64) -> &'static str {
    match total {
        i64::MIN..=-1 => "In the stocks",
        0..=49 => "Traveller",
        50..=249 => "Villager",
        250..=999 => "Squire",
        1000..=4999 => "Knight-errant",
        _ => "Paragon",
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

const DAY: u64 = 86_400;
/// The newest entries a person's Score page shows.
pub const RECENT: usize = 100;

impl ScoreStore {
    pub fn load(path: Option<PathBuf>) -> Self {
        let data = path
            .as_ref()
            .and_then(|p| crate::state_seal::read(p).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            path,
            data: Mutex::new(data),
        }
    }

    fn save(&self, data: &Data) {
        if let Some(path) = &self.path {
            if let Ok(bytes) = serde_json::to_vec(data) {
                let _ = write_private_file_atomic(path, &bytes);
            }
        }
    }

    /// Writes one change. Returns false when a daily cap or a repeat
    /// (the same Founder mark twice) kept it from counting.
    pub fn record(&self, who: &str, kind: Kind, about: Option<&str>) -> bool {
        self.record_at(who, kind, about, None, kind.points(), now_unix())
    }

    /// The Table sets a Score by hand, with its reason in the open.
    pub fn adjust(&self, who: &str, points: i64, note: &str) -> bool {
        let note = note.trim();
        if note.is_empty() || points == 0 {
            return false;
        }
        self.record_at(who, Kind::Adjusted, None, Some(note), points, now_unix())
    }

    fn record_at(
        &self,
        who: &str,
        kind: Kind,
        about: Option<&str>,
        note: Option<&str>,
        points: i64,
        at_unix: u64,
    ) -> bool {
        let who = who.trim();
        if who.is_empty() {
            return false;
        }
        let mut data = self.data.lock().expect("score lock");
        let entries = data.people.entry(who.to_string()).or_default();
        if kind == Kind::Founder && entries.iter().any(|e| e.kind == Kind::Founder) {
            return false;
        }
        if let Some(cap) = kind.daily_cap() {
            let today = entries
                .iter()
                .rev()
                .take_while(|e| at_unix.saturating_sub(e.at_unix) < DAY)
                .filter(|e| e.kind == kind)
                .count();
            if today >= cap {
                return false;
            }
        }
        entries.push(Entry {
            kind,
            points,
            about: about.map(str::to_string),
            note: note.map(|n| n.chars().take(200).collect()),
            at_unix,
        });
        self.save(&data);
        true
    }

    pub fn total(&self, who: &str) -> i64 {
        let data = self.data.lock().expect("score lock");
        data.people
            .get(who)
            .map(|e| e.iter().map(|x| x.points).sum())
            .unwrap_or(0)
    }

    /// The total and the newest entries, newest first.
    pub fn page(&self, who: &str) -> (i64, Vec<Entry>) {
        let data = self.data.lock().expect("score lock");
        let entries = data.people.get(who).cloned().unwrap_or_default();
        let total = entries.iter().map(|x| x.points).sum();
        let recent = entries.into_iter().rev().take(RECENT).collect();
        (total, recent)
    }

    /// Everyone's totals, highest first (the leaderboard and, one day,
    /// the share each would get).
    pub fn board(&self, limit: usize) -> Vec<(String, i64)> {
        let data = self.data.lock().expect("score lock");
        let mut all: Vec<(String, i64)> = data
            .people
            .iter()
            .map(|(name, e)| (name.clone(), e.iter().map(|x| x.points).sum()))
            .collect();
        all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        all.truncate(limit);
        all
    }

    /// What a pot of `pot` would pay each person, in proportion to their
    /// Score (only positive Scores share). Shown publicly as "would pay"
    /// until the legal shape is chosen; nothing is ever paid from here.
    pub fn would_pay(&self, pot: u64) -> Vec<(String, i64, u64)> {
        let board = self.board(usize::MAX);
        let sum: i64 = board.iter().map(|(_, s)| (*s).max(0)).sum();
        if sum <= 0 {
            return Vec::new();
        }
        board
            .into_iter()
            .filter(|(_, s)| *s > 0)
            .map(|(name, s)| {
                let share = ((pot as u128) * (s as u128) / (sum as u128)) as u64;
                (name, s, share)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gains_and_losses_add_up_with_reasons() {
        let s = ScoreStore::load(None);
        assert!(s.record("ada", Kind::Posted, Some("p1")));
        assert!(s.record("ada", Kind::Cheered, Some("p1")));
        assert!(s.record("ada", Kind::Uncheered, Some("p1")));
        assert!(s.record("ada", Kind::HeldByTable, Some("p2")));
        assert_eq!(s.total("ada"), 2 + 1 - 1 - 5);
        let (total, recent) = s.page("ada");
        assert_eq!(total, -3);
        assert_eq!(recent[0].kind, Kind::HeldByTable);
        assert_eq!(level(total), "In the stocks");
    }

    #[test]
    fn posting_is_capped_per_day() {
        let s = ScoreStore::load(None);
        for i in 0..5 {
            assert!(s.record("bo", Kind::Posted, Some(&format!("p{i}"))));
        }
        assert!(!s.record("bo", Kind::Posted, Some("p5")));
        assert_eq!(s.total("bo"), 10);
        // A day later it counts again.
        let later = now_unix() + DAY + 1;
        assert!(s.record_at("bo", Kind::Posted, None, None, 2, later));
    }

    #[test]
    fn losses_are_never_capped_and_founder_counts_once() {
        let s = ScoreStore::load(None);
        for _ in 0..8 {
            assert!(s.record("cy", Kind::HeldByTable, None));
        }
        assert_eq!(s.total("cy"), -40);
        assert!(s.record("cy", Kind::Founder, None));
        assert!(!s.record("cy", Kind::Founder, None));
        assert_eq!(s.total("cy"), 60);
    }

    #[test]
    fn adjustments_need_a_reason() {
        let s = ScoreStore::load(None);
        assert!(!s.adjust("di", 10, "  "));
        assert!(!s.adjust("di", 0, "nothing"));
        assert!(s.adjust("di", 10, "Ran the game night"));
        assert_eq!(
            s.page("di").1[0].note.as_deref(),
            Some("Ran the game night")
        );
    }

    #[test]
    fn would_pay_splits_by_positive_score() {
        let s = ScoreStore::load(None);
        s.adjust("a", 300, "x");
        s.adjust("b", 100, "x");
        s.adjust("c", -50, "x");
        let pay = s.would_pay(1000);
        assert_eq!(pay, vec![("a".into(), 300, 750), ("b".into(), 100, 250)]);
        assert_eq!(s.board(2)[0], ("a".to_string(), 300));
    }

    #[test]
    fn it_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("score-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("score.json");
        {
            let s = ScoreStore::load(Some(path.clone()));
            s.record("ed", Kind::Posted, None);
        }
        let again = ScoreStore::load(Some(path));
        assert_eq!(again.total("ed"), 2);
        let _ = std::fs::remove_dir_all(dir);
    }
}
