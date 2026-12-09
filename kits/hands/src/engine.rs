//! The pure crossing engine (DESIGN §2/§3/§7).
//!
//! Everything here is a pure function or a small pure state
//! machine over plain values — no I/O, no clocks of its own
//! (callers pass timestamps in). This is the heart of Hands:
//! given a row of screens and pointer positions, it decides
//! when the pointer crosses, where it lands, how motion is
//! coalesced, and when a silent peer counts as gone.

/// One screen in the row: a machine's whole logical desktop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screen {
    pub name: String,
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
}

/// An ordered row of screens, left to right (DESIGN §2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub screens: Vec<Screen>,
}

impl Layout {
    pub fn new(screens: Vec<Screen>) -> Self {
        Layout { screens }
    }

    /// Virtual x offset where screen `idx` starts.
    pub fn offset_x(&self, idx: usize) -> i64 {
        self.screens[..idx.min(self.screens.len())]
            .iter()
            .map(|s| s.w as i64)
            .sum()
    }

    /// Total virtual width.
    pub fn virtual_width(&self) -> i64 {
        self.screens.iter().map(|s| s.w as i64).sum()
    }

    /// The tallest screen height (screens sit on a shared top
    /// edge in v1's single row).
    pub fn virtual_height(&self) -> u32 {
        self.screens.iter().map(|s| s.h).max().unwrap_or(0)
    }

    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.screens.iter().position(|s| s.name == name)
    }

    pub fn neighbour(&self, idx: usize, edge: Edge) -> Option<usize> {
        match edge {
            Edge::Left => idx.checked_sub(1),
            Edge::Right => {
                if idx + 1 < self.screens.len() {
                    Some(idx + 1)
                } else {
                    None
                }
            }
        }
    }
}

/// Proportional mapping along a shared edge (DESIGN §2):
/// a y in the source screen maps to the same fraction of the
/// target screen's height, clamped inside it.
pub fn map_edge_y(y: i32, src_h: u32, dst_h: u32) -> i32 {
    if src_h == 0 || dst_h == 0 {
        return 0;
    }
    let clamped = y.clamp(0, src_h as i32 - 1);
    // Nearest-pixel proportional mapping, so the bottom of
    // one screen lands on the bottom of the other.
    let mapped = (clamped as i64 * dst_h as i64 + src_h as i64 / 2) / src_h as i64;
    (mapped as i32).clamp(0, dst_h as i32 - 1)
}

/// Clamps a position into a screen's logical bounds.
pub fn clamp_to_screen(x: i32, y: i32, screen: &Screen) -> (i32, i32) {
    (
        x.clamp(0, screen.w.saturating_sub(1) as i32),
        y.clamp(0, screen.h.saturating_sub(1) as i32),
    )
}

/// The result of a pointer reaching a screen edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crossing {
    /// Screen the pointer lands on.
    pub target: usize,
    /// Landing position in the target screen's logical coords.
    pub x: i32,
    pub y: i32,
}

/// Decides a crossing: the pointer on screen `from`, at local
/// position (x, y), pushing out through `edge`. Answers where
/// it lands on the neighbour, or None when there is no
/// neighbour that way. The position is clamped first, because
/// activation positions can sit past the edge (DESIGN §7.4).
pub fn crossing_at(layout: &Layout, from: usize, edge: Edge, x: i32, y: i32) -> Option<Crossing> {
    let src = layout.screens.get(from)?;
    let target = layout.neighbour(from, edge)?;
    let dst = &layout.screens[target];
    let (_cx, cy) = clamp_to_screen(x, y, src);
    let y2 = map_edge_y(cy, src.h, dst.h);
    let x2 = match edge {
        Edge::Right => 0,
        Edge::Left => dst.w.saturating_sub(1) as i32,
    };
    Some(Crossing { target, x: x2, y: y2 })
}

/// Which screen a virtual-space point is on, and its local
/// position there. The point is clamped into the virtual
/// layout first (fast flicks can report positions past the
/// outer edges — DESIGN §7.4), and y is clamped into the
/// screen it lands on (screens in the row differ in height).
pub fn screen_at_virtual(layout: &Layout, vx: i64, vy: i64) -> Option<(usize, i32, i32)> {
    if layout.screens.is_empty() {
        return None;
    }
    let vx = vx.clamp(0, layout.virtual_width() - 1);
    let mut rest = vx;
    for (idx, s) in layout.screens.iter().enumerate() {
        if rest < s.w as i64 {
            let (lx, ly) = clamp_to_screen(rest as i32, vy.clamp(0, i64::from(u32::MAX)) as i32, s);
            return Some((idx, lx, ly));
        }
        rest -= s.w as i64;
    }
    let last = layout.screens.len() - 1;
    let s = &layout.screens[last];
    let (lx, ly) = clamp_to_screen(s.w.saturating_sub(1) as i32, vy as i32, s);
    Some((last, lx, ly))
}

/// Return-crossing detection: the pointer is on `active`
/// (not the `origin` screen control came from) and has reached
/// the edge that leads back toward `origin`.
pub fn crossed_back(
    layout: &Layout,
    origin: usize,
    active: usize,
    x: i32,
    y: i32,
) -> Option<Crossing> {
    if active == origin {
        return None;
    }
    let screen = layout.screens.get(active)?;
    let (cx, cy) = clamp_to_screen(x, y, screen);
    if active > origin && cx <= 0 {
        // Came from the left; leaving through the left edge.
        crossing_at(layout, active, Edge::Left, cx, cy)
    } else if active < origin && cx >= screen.w as i32 - 1 {
        crossing_at(layout, active, Edge::Right, cx, cy)
    } else {
        None
    }
}

/// Motion coalescing (DESIGN §3): while crossed, the host
/// sends the newest position at most every `MIN_INTERVAL_MS`.
/// A pure decision machine over caller-supplied timestamps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MotionCoalescer {
    pub min_interval_ms: u64,
    last_sent_ms: Option<u64>,
    pending: Option<(i32, i32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionDecision {
    /// Send this position now.
    SendNow(i32, i32),
    /// Too soon; the position is held as the pending newest.
    Held,
}

impl MotionCoalescer {
    pub const DEFAULT_MIN_INTERVAL_MS: u64 = 4;

    pub fn new() -> Self {
        Self::with_interval(Self::DEFAULT_MIN_INTERVAL_MS)
    }

    pub fn with_interval(min_interval_ms: u64) -> Self {
        MotionCoalescer { min_interval_ms, last_sent_ms: None, pending: None }
    }

    /// Offers a new position at time `now_ms`. Newest wins:
    /// a held position is replaced, never queued behind.
    pub fn offer(&mut self, now_ms: u64, x: i32, y: i32) -> MotionDecision {
        match self.last_sent_ms {
            None => {
                self.last_sent_ms = Some(now_ms);
                MotionDecision::SendNow(x, y)
            }
            Some(last) if now_ms.saturating_sub(last) >= self.min_interval_ms => {
                self.last_sent_ms = Some(now_ms);
                self.pending = None;
                MotionDecision::SendNow(x, y)
            }
            Some(_) => {
                self.pending = Some((x, y));
                MotionDecision::Held
            }
        }
    }

    /// Takes the held position if the interval has passed.
    pub fn take_due(&mut self, now_ms: u64) -> Option<(i32, i32)> {
        let last = self.last_sent_ms?;
        if now_ms.saturating_sub(last) >= self.min_interval_ms {
            let p = self.pending.take()?;
            self.last_sent_ms = Some(now_ms);
            Some(p)
        } else {
            None
        }
    }

    pub fn pending(&self) -> Option<(i32, i32)> {
        self.pending
    }
}

impl Default for MotionCoalescer {
    fn default() -> Self {
        Self::new()
    }
}

/// Ping cadence (DESIGN §3): 1 s while crossed, 5 s idle.
pub fn ping_interval_ms(crossed: bool) -> u64 {
    if crossed { 1_000 } else { 5_000 }
}

/// Dead-man check (DESIGN §2/§3): a crossed session that
/// misses two pings is torn down; so is an idle one. Pure
/// check over timestamps: true means "tear it down now".
pub fn is_dead(last_seen_ms: u64, now_ms: u64, crossed: bool) -> bool {
    now_ms.saturating_sub(last_seen_ms) >= 2 * ping_interval_ms(crossed)
}

/// The crossing state machine's bookkeeping: which screen
/// holds the pointer, and which screen control must return to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Focus {
    /// The home (host) screen index.
    pub home: usize,
    /// The screen the pointer is on now.
    pub active: usize,
    last_seen_ms: u64,
}

impl Focus {
    pub fn new(home: usize, now_ms: u64) -> Self {
        Focus { home, active: home, last_seen_ms: now_ms }
    }

    pub fn crossed(&self) -> bool {
        self.active != self.home
    }

    /// Moves focus to `target` (a crossing happened).
    pub fn enter(&mut self, target: usize) {
        self.active = target;
    }

    /// Returns focus home (return crossing, disconnect, or
    /// dead-man teardown all land here).
    pub fn release(&mut self) {
        self.active = self.home;
    }

    pub fn note_seen(&mut self, now_ms: u64) {
        self.last_seen_ms = now_ms;
    }

    /// True when the peer has been silent too long and control
    /// must be released (DESIGN §7 dead-man rule).
    pub fn dead_man_tripped(&self, now_ms: u64) -> bool {
        self.crossed() && is_dead(self.last_seen_ms, now_ms, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two() -> Layout {
        Layout::new(vec![
            Screen { name: "megadesk".into(), w: 1600, h: 900 },
            Screen { name: "minidesk".into(), w: 1920, h: 1080 },
        ])
    }
    fn three() -> Layout {
        Layout::new(vec![
            Screen { name: "tinydesk".into(), w: 1280, h: 1024 },
            Screen { name: "megadesk".into(), w: 1600, h: 900 },
            Screen { name: "minidesk".into(), w: 1920, h: 1080 },
        ])
    }

    #[test]
    fn crossing_right_lands_on_left_edge_proportionally() {
        let l = two();
        let c = crossing_at(&l, 0, Edge::Right, 1599, 450).unwrap();
        assert_eq!(c.target, 1);
        assert_eq!(c.x, 0);
        assert_eq!(c.y, 540); // half of 900 -> half of 1080
    }

    #[test]
    fn crossing_left_lands_on_right_edge() {
        let l = two();
        let c = crossing_at(&l, 1, Edge::Left, 0, 1080 - 1).unwrap();
        assert_eq!(c.target, 0);
        assert_eq!(c.x, 1599);
        assert_eq!(c.y, 899);
    }

    #[test]
    fn no_neighbour_no_crossing() {
        let l = two();
        assert!(crossing_at(&l, 0, Edge::Left, 0, 0).is_none());
        assert!(crossing_at(&l, 1, Edge::Right, 1919, 0).is_none());
    }

    #[test]
    fn different_heights_map_by_fraction_not_pixels() {
        assert_eq!(map_edge_y(0, 900, 1080), 0);
        assert_eq!(map_edge_y(899, 900, 1080), 1079);
        assert_eq!(map_edge_y(225, 900, 1080), 270);
        // Shorter target: bottom of a tall screen is the
        // bottom of the short one, not past it.
        assert_eq!(map_edge_y(1079, 1080, 900), 899);
        assert_eq!(map_edge_y(540, 1080, 900), 450);
    }

    #[test]
    fn three_screens_offsets_and_middle_crossings() {
        let l = three();
        assert_eq!(l.offset_x(0), 0);
        assert_eq!(l.offset_x(1), 1280);
        assert_eq!(l.offset_x(2), 2880);
        assert_eq!(l.virtual_width(), 4800);
        let c = crossing_at(&l, 1, Edge::Left, 0, 450).unwrap();
        assert_eq!(l.screens[c.target].name, "tinydesk");
        assert_eq!(c.y, 512); // 450/900 of 1024
        let c = crossing_at(&l, 1, Edge::Right, 1599, 450).unwrap();
        assert_eq!(l.screens[c.target].name, "minidesk");
    }

    #[test]
    fn fast_flick_positions_past_the_edge_are_clamped() {
        let l = two();
        // Activation reported past the right edge and below
        // the screen (DESIGN §7.4): still a clean crossing.
        let c = crossing_at(&l, 0, Edge::Right, 1750, 5000).unwrap();
        assert_eq!(c.target, 1);
        assert_eq!(c.y, 1079);
        let c = crossing_at(&l, 0, Edge::Right, -50, -50).unwrap();
        assert_eq!(c.y, 0);
        // Virtual-space lookup clamps the same way.
        let (idx, x, y) = screen_at_virtual(&l, 999_999, 999_999).unwrap();
        assert_eq!(idx, 1);
        assert_eq!((x, y), (1919, 1079));
        let (idx, x, y) = screen_at_virtual(&l, -100, -100).unwrap();
        assert_eq!(idx, 0);
        assert_eq!((x, y), (0, 0));
    }

    #[test]
    fn virtual_lookup_picks_the_right_screen() {
        let l = three();
        assert_eq!(screen_at_virtual(&l, 0, 0).unwrap().0, 0);
        assert_eq!(screen_at_virtual(&l, 1279, 0).unwrap().0, 0);
        assert_eq!(screen_at_virtual(&l, 1280, 0).unwrap().0, 1);
        assert_eq!(screen_at_virtual(&l, 2879, 0).unwrap().0, 1);
        assert_eq!(screen_at_virtual(&l, 2880, 0).unwrap().0, 2);
        // y taller than the middle screen clamps into it.
        let (_, _, y) = screen_at_virtual(&l, 1280, 2000).unwrap();
        assert_eq!(y, 899);
    }

    #[test]
    fn return_crossing_only_at_the_edge_back() {
        let l = three();
        // Focus crossed from megadesk (1) to minidesk (2):
        // only the left edge of minidesk leads back.
        let mut f = Focus::new(1, 0);
        f.enter(2);
        assert!(f.crossed());
        let back = crossed_back(&l, 1, 2, 0, 540).unwrap();
        assert_eq!(back.target, 1);
        assert_eq!(back.y, 450); // 540/1080 of 900
        assert!(crossed_back(&l, 1, 2, 500, 540).is_none());
        f.release();
        assert!(!f.crossed());
        assert!(crossed_back(&l, 1, 1, 0, 0).is_none());
    }

    #[test]
    fn motion_coalescing_keeps_only_the_newest() {
        let mut c = MotionCoalescer::new();
        assert_eq!(c.offer(0, 1, 1), MotionDecision::SendNow(1, 1));
        assert_eq!(c.offer(1, 2, 2), MotionDecision::Held);
        assert_eq!(c.offer(2, 3, 3), MotionDecision::Held);
        assert_eq!(c.pending(), Some((3, 3))); // newest wins
        assert_eq!(c.take_due(3), None); // 4 ms not yet up
        assert_eq!(c.take_due(4), Some((3, 3)));
        assert_eq!(c.offer(5, 4, 4), MotionDecision::Held);
        assert_eq!(c.offer(9, 5, 5), MotionDecision::SendNow(5, 5));
        assert_eq!(c.pending(), None);
    }

    #[test]
    fn dead_man_trips_after_two_missed_pings() {
        assert!(!is_dead(0, 1_999, true));
        assert!(is_dead(0, 2_000, true));
        assert!(!is_dead(0, 9_999, false));
        assert!(is_dead(0, 10_000, false));
        let mut f = Focus::new(0, 1_000);
        f.enter(1);
        f.note_seen(1_000);
        assert!(!f.dead_man_tripped(2_999));
        assert!(f.dead_man_tripped(3_000));
        // At home there is nothing to release.
        f.release();
        assert!(!f.dead_man_tripped(999_999));
    }
}
