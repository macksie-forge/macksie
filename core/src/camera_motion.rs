//! Sentry's motion detector (Phase 7, lane 6): frame differencing
//! on the 160x90 gray feed, in plain integer Rust.
//!
//! - The background is an exponential running average, so slow
//!   light changes (clouds, dusk) are absorbed and never trigger.
//! - A frame is "moving" when the fraction of changed pixels is at
//!   least P; an event starts after K moving frames in a row.
//! - A mask (rectangles to ignore: a window, a TV) is excluded from
//!   both the changed count and the total.
//! - Global-change guard: if more than 60 % of the picture flips at
//!   once (IR cut-filter switch at dusk, an auto-exposure jump), the
//!   frame is ignored, the background is rebased to it, and
//!   detection is held for ~3 s.
//! - An event ends after a quiet cooldown, then a post-roll.

use crate::camera_ingest::{MOTION_FRAME_BYTES, MOTION_H, MOTION_W};

/// Motion frames arrive at 5 a second.
pub const FRAMES_PER_SECOND: u32 = 5;

/// One rectangle to ignore, in 160x90 picture coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MaskRect {
    pub x: u8,
    pub y: u8,
    pub w: u8,
    pub h: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MotionConfig {
    /// 1 (hard to trigger) ..= 10 (very touchy). 5 is the default.
    pub sensitivity: u8,
    pub mask: Vec<MaskRect>,
    /// Consecutive moving frames before an event starts (K).
    pub trigger_frames: u32,
    /// Quiet frames before an event ends (default 10 s).
    pub cooldown_frames: u32,
    /// Frames kept recording after the cooldown (default 4 s).
    pub post_roll_frames: u32,
    /// Longest single clip (default 2 minutes); longer motion splits.
    pub max_event_frames: u32,
}

impl Default for MotionConfig {
    fn default() -> Self {
        Self {
            sensitivity: 5,
            mask: Vec::new(),
            trigger_frames: 3,
            cooldown_frames: 10 * FRAMES_PER_SECOND,
            post_roll_frames: 4 * FRAMES_PER_SECOND,
            max_event_frames: 120 * FRAMES_PER_SECOND,
        }
    }
}

impl MotionConfig {
    /// Per-pixel change threshold T (sensitivity 5 -> 25).
    pub fn pixel_threshold(&self) -> i32 {
        let s = i32::from(self.sensitivity.clamp(1, 10));
        35 - 2 * s
    }
    /// Fraction of the picture that must change, in 1/10 000 (5 -> 1.5 %).
    pub fn area_threshold_bp(&self) -> u32 {
        let s = u32::from(self.sensitivity.clamp(1, 10));
        // 2.5 % at 1, 0.7 % at 10; 1.5 % at 5.
        (250 - 20 * (s - 1)).max(70)
    }
}

/// What one frame looked like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Changed pixels in 1/10 000 of the unmasked picture.
    pub changed_bp: u32,
    pub moving: bool,
    /// The global-change guard fired on this frame (or is holding).
    pub guarded: bool,
}

pub struct Detector {
    config: MotionConfig,
    background: Vec<u16>, // fixed point, value << 4
    seen: u32,
    guard_frames: u32,
    unmasked: Vec<bool>,
    unmasked_count: u32,
}

const WARMUP_FRAMES: u32 = 5;
const GUARD_HOLD_FRAMES: u32 = 3 * FRAMES_PER_SECOND;
const GLOBAL_CHANGE_BP: u32 = 6000;

impl Detector {
    pub fn new(config: MotionConfig) -> Self {
        let mut d = Self {
            config: MotionConfig::default(),
            background: vec![0; MOTION_FRAME_BYTES],
            seen: 0,
            guard_frames: 0,
            unmasked: Vec::new(),
            unmasked_count: 0,
        };
        d.set_config(config);
        d
    }

    pub fn set_config(&mut self, config: MotionConfig) {
        let mut unmasked = vec![true; MOTION_FRAME_BYTES];
        for rect in &config.mask {
            for y in rect.y as usize..(rect.y as usize + rect.h as usize).min(MOTION_H) {
                for x in rect.x as usize..(rect.x as usize + rect.w as usize).min(MOTION_W) {
                    unmasked[y * MOTION_W + x] = false;
                }
            }
        }
        self.unmasked_count = unmasked.iter().filter(|u| **u).count() as u32;
        self.unmasked = unmasked;
        self.config = config;
    }

    pub fn config(&self) -> &MotionConfig {
        &self.config
    }

    fn rebase(&mut self, frame: &[u8]) {
        for (b, p) in self.background.iter_mut().zip(frame) {
            *b = u16::from(*p) << 4;
        }
    }

    /// Feed one gray frame (160x90 bytes). Frames of any other size
    /// are ignored (a restart can deliver a short read).
    pub fn feed(&mut self, frame: &[u8]) -> Sample {
        if frame.len() != MOTION_FRAME_BYTES || self.unmasked_count == 0 {
            return Sample {
                changed_bp: 0,
                moving: false,
                guarded: false,
            };
        }
        if self.seen == 0 {
            self.rebase(frame);
        }
        self.seen += 1;
        let threshold = self.config.pixel_threshold();
        let mut changed = 0u32;
        for i in 0..MOTION_FRAME_BYTES {
            if !self.unmasked[i] {
                continue;
            }
            let bg = i32::from(self.background[i] >> 4);
            if (i32::from(frame[i]) - bg).abs() > threshold {
                changed += 1;
            }
        }
        let changed_bp = changed * 10_000 / self.unmasked_count;

        // Global-change guard: rebase and hold.
        if changed_bp > GLOBAL_CHANGE_BP && self.seen > 1 {
            self.rebase(frame);
            self.guard_frames = GUARD_HOLD_FRAMES;
            return Sample {
                changed_bp,
                moving: false,
                guarded: true,
            };
        }
        // Background follows the scene slowly (alpha = 1/16).
        for (b, p) in self.background.iter_mut().zip(frame) {
            let cur = i32::from(*p) << 4;
            let old = i32::from(*b);
            *b = (old + (cur - old) / 16) as u16;
        }
        if self.guard_frames > 0 {
            self.guard_frames -= 1;
            return Sample {
                changed_bp,
                moving: false,
                guarded: true,
            };
        }
        if self.seen <= WARMUP_FRAMES {
            return Sample {
                changed_bp,
                moving: false,
                guarded: false,
            };
        }
        Sample {
            changed_bp,
            moving: changed_bp >= self.config.area_threshold_bp(),
            guarded: false,
        }
    }
}

/// What the tracker tells the clip engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beat {
    Nothing,
    /// An event began (pre-roll comes from the ring).
    Start,
    /// The event is over (cooldown and post-roll served).
    End,
    /// Hard cap: end this clip and begin a linked one at once.
    Split,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Idle,
    Active,
    PostRoll,
}

pub struct Tracker {
    config: MotionConfig,
    phase: Phase,
    moving_run: u32,
    quiet_run: u32,
    event_frames: u32,
    post_left: u32,
}

impl Tracker {
    pub fn new(config: MotionConfig) -> Self {
        Self {
            config,
            phase: Phase::Idle,
            moving_run: 0,
            quiet_run: 0,
            event_frames: 0,
            post_left: 0,
        }
    }

    pub fn set_config(&mut self, config: MotionConfig) {
        self.config = config;
    }

    pub fn in_event(&self) -> bool {
        self.phase != Phase::Idle
    }

    pub fn step(&mut self, sample: Sample) -> Beat {
        match self.phase {
            Phase::Idle => {
                if sample.moving {
                    self.moving_run += 1;
                    if self.moving_run >= self.config.trigger_frames {
                        self.phase = Phase::Active;
                        self.moving_run = 0;
                        self.quiet_run = 0;
                        self.event_frames = 0;
                        return Beat::Start;
                    }
                } else {
                    self.moving_run = 0;
                }
                Beat::Nothing
            }
            Phase::Active | Phase::PostRoll => {
                self.event_frames += 1;
                if self.phase == Phase::PostRoll {
                    if sample.moving && !sample.guarded {
                        // Motion came back during the post-roll: same event.
                        self.phase = Phase::Active;
                        self.quiet_run = 0;
                    } else {
                        self.post_left = self.post_left.saturating_sub(1);
                        if self.post_left == 0 {
                            self.phase = Phase::Idle;
                            return Beat::End;
                        }
                    }
                } else if sample.moving {
                    self.quiet_run = 0;
                } else {
                    self.quiet_run += 1;
                    if self.quiet_run >= self.config.cooldown_frames {
                        self.phase = Phase::PostRoll;
                        self.post_left = self.config.post_roll_frames.max(1);
                    }
                }
                if self.event_frames >= self.config.max_event_frames && self.phase != Phase::Idle {
                    self.event_frames = 0;
                    self.quiet_run = 0;
                    self.phase = Phase::Active;
                    return Beat::Split;
                }
                Beat::Nothing
            }
        }
    }

    /// Camera switched off mid-event: the engine finalises and keeps.
    pub fn abort(&mut self) -> bool {
        let was = self.in_event();
        self.phase = Phase::Idle;
        self.moving_run = 0;
        was
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(value: u8) -> Vec<u8> {
        vec![value; MOTION_FRAME_BYTES]
    }

    /// A gray field with a bright blob whose left edge is at `x`.
    fn blob(x: usize) -> Vec<u8> {
        let mut f = flat(100);
        for y in 30..50 {
            for xx in x..(x + 20).min(MOTION_W) {
                f[y * MOTION_W + xx] = 240;
            }
        }
        f
    }

    fn run(config: MotionConfig, frames: &[Vec<u8>]) -> Vec<Beat> {
        let mut d = Detector::new(config.clone());
        let mut t = Tracker::new(config);
        frames.iter().map(|f| t.step(d.feed(f))).collect()
    }

    fn quiet(n: usize) -> Vec<Vec<u8>> {
        vec![flat(100); n]
    }

    #[test]
    fn a_moving_blob_starts_an_event_and_cooldown_plus_post_roll_ends_it() {
        let mut frames = quiet(12);
        frames.extend((0..30).map(|i| blob(10 + i * 4)));
        frames.extend(quiet(120));
        let beats = run(MotionConfig::default(), &frames);
        let starts = beats.iter().filter(|b| **b == Beat::Start).count();
        let ends = beats.iter().filter(|b| **b == Beat::End).count();
        assert_eq!((starts, ends), (1, 1), "{beats:?}");
        let start_at = beats.iter().position(|b| *b == Beat::Start).unwrap();
        let end_at = beats.iter().position(|b| *b == Beat::End).unwrap();
        assert!(
            (12..20).contains(&start_at),
            "starts within K frames of the motion: {start_at}"
        );
        // Motion ends at frame 42; cooldown 50 + post-roll 20 later.
        assert!(
            end_at >= 42 + 50 + 20 - 2,
            "cooldown and post-roll served: {end_at}"
        );
    }

    #[test]
    fn a_slow_gradient_never_triggers() {
        // +1 brightness every 2 frames over 400 frames: dusk coming on.
        let frames: Vec<Vec<u8>> = (0..400).map(|i| flat(60 + (i / 2) as u8 / 2)).collect();
        let beats = run(MotionConfig::default(), &frames);
        assert!(beats.iter().all(|b| *b == Beat::Nothing), "{beats:?}");
    }

    #[test]
    fn a_global_flip_is_guarded_not_an_event() {
        // The IR cut-filter clicks: the whole picture jumps at once.
        let mut frames = quiet(20);
        frames.extend(vec![flat(230); 60]);
        let mut d = Detector::new(MotionConfig::default());
        let mut t = Tracker::new(MotionConfig::default());
        let mut guarded_seen = false;
        for f in &frames {
            let s = d.feed(f);
            guarded_seen |= s.guarded;
            assert_eq!(t.step(s), Beat::Nothing);
        }
        assert!(guarded_seen, "the guard must have fired");
    }

    #[test]
    fn real_motion_right_after_a_flip_is_held_for_three_seconds_then_seen() {
        let mut d = Detector::new(MotionConfig::default());
        for f in quiet(20) {
            d.feed(&f);
        }
        d.feed(&flat(230));
        // Motion during the 3 s hold is not reported...
        let during = d.feed(&{
            let mut f = flat(230);
            f[0..2000].fill(20);
            f
        });
        assert!(!during.moving && during.guarded);
        for _ in 0..16 {
            d.feed(&flat(230));
        }
        // ...and after the hold the detector works again.
        let mut moving = false;
        for i in 0..4 {
            let mut f = flat(230);
            for y in 30..50 {
                for x in (10 + i * 8)..(30 + i * 8) {
                    f[y * MOTION_W + x] = 40;
                }
            }
            moving |= d.feed(&f).moving;
        }
        assert!(moving);
    }

    #[test]
    fn a_blip_shorter_than_k_frames_does_not_start_an_event() {
        let mut frames = quiet(15);
        frames.push(blob(30));
        frames.push(blob(34));
        frames.extend(quiet(40));
        let beats = run(MotionConfig::default(), &frames);
        assert!(beats.iter().all(|b| *b == Beat::Nothing), "{beats:?}");
    }

    #[test]
    fn the_mask_ignores_a_window() {
        let mut config = MotionConfig::default();
        config.mask = vec![MaskRect {
            x: 0,
            y: 25,
            w: 160,
            h: 30,
        }];
        let mut frames = quiet(12);
        frames.extend((0..30).map(|i| blob(10 + i * 4)));
        let beats = run(config, &frames);
        assert!(
            beats.iter().all(|b| *b == Beat::Nothing),
            "masked motion must not trigger"
        );
        // A mask that covers everything is just silence, never a crash.
        let mut all = MotionConfig::default();
        all.mask = vec![MaskRect {
            x: 0,
            y: 0,
            w: 255,
            h: 255,
        }];
        assert!(run(all, &frames).iter().all(|b| *b == Beat::Nothing));
    }

    #[test]
    fn sensitivity_changes_what_counts() {
        // A small blob (about 1 % of the picture).
        let small = |x: usize| {
            let mut f = flat(100);
            for y in 40..52 {
                for xx in x..x + 12 {
                    f[y * MOTION_W + xx] = 200;
                }
            }
            f
        };
        let mut frames = quiet(12);
        frames.extend((0..20).map(|i| small(10 + i * 5)));
        let touchy = MotionConfig {
            sensitivity: 10,
            ..MotionConfig::default()
        };
        let stiff = MotionConfig {
            sensitivity: 1,
            ..MotionConfig::default()
        };
        let touchy_events = run(touchy, &frames)
            .iter()
            .filter(|b| **b == Beat::Start)
            .count();
        let stiff_events = run(stiff, &frames)
            .iter()
            .filter(|b| **b == Beat::Start)
            .count();
        assert_eq!(touchy_events, 1);
        assert_eq!(stiff_events, 0);
    }

    #[test]
    fn the_hard_cap_splits_long_motion_and_motion_in_post_roll_extends_the_event() {
        let config = MotionConfig {
            max_event_frames: 60,
            ..MotionConfig::default()
        };
        let mut frames = quiet(12);
        frames.extend((0..200).map(|i| blob(5 + (i % 100))));
        let beats = run(config, &frames);
        assert!(
            beats.iter().filter(|b| **b == Beat::Split).count() >= 2,
            "{beats:?}"
        );
        // Motion returning during the post-roll keeps ONE event.
        let mut frames = quiet(12);
        frames.extend((0..10).map(|i| blob(10 + i * 4)));
        frames.extend(quiet(55)); // cooldown (50) served, now in post-roll
        frames.extend((0..10).map(|i| blob(10 + i * 4)));
        frames.extend(quiet(130));
        let beats = run(MotionConfig::default(), &frames);
        assert_eq!(
            beats.iter().filter(|b| **b == Beat::Start).count(),
            1,
            "{beats:?}"
        );
        assert_eq!(beats.iter().filter(|b| **b == Beat::End).count(), 1);
    }

    #[test]
    fn short_or_wrong_sized_frames_are_ignored() {
        let mut d = Detector::new(MotionConfig::default());
        assert!(!d.feed(&[1, 2, 3]).moving);
    }
}
