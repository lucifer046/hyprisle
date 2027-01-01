//! When the strip leaves by itself and what brings it back. `scene.rs` draws it, and `app.rs` gives it its place on the screen.
//!
//! It is made for OLED screens too: nothing that nobody looks at stays where it is for long.
use crate::draw::{rect, Rect};
use crate::sources::desk::Cover;
use crate::state::{Isle, State};
use std::time::{Duration, Instant};

/// The line that is there instead, and the part of the edge that calls the strip.
pub const LINE: (f32, f32) = (120.0, 3.0);
const EDGE: (f32, f32) = (340.0, 4.0);
/// How long it stays once the pointer has gone.
const STAY: Duration = Duration::from_millis(700);
/// The ways of the strip against burning in, in units, and for how many seconds each of them stays.
const ORBIT: [(f32, f32); 8] = [(0.0, 0.0), (1.0, 0.0), (2.0, 1.0), (1.0, 2.0), (0.0, 2.0), (-1.0, 2.0), (-2.0, 1.0), (-1.0, 0.0)];
const EACH: i64 = 180;

#[derive(Clone, Copy, Debug, Default)]
pub struct Hiding {
    /// Somebody has called the strip, although it should be out of the way.
    pub peek: bool,
    /// The pointer is on us.
    pub near: bool,
    /// Nobody has used the computer for a while.
    pub idle: bool,
    /// When the pointer has been at the edge for long enough, and when it has been gone for long enough.
    touch: Option<Instant>,
    leave: Option<Instant>,
    /// Only the line is there, and until when.
    resting: bool,
    trace: Option<Instant>,
}

impl State {
    /// Should the strip be out of the way?
    pub fn leaves(&self) -> bool {
        match self.cfg.hide.as_str() {
            "never" => false,
            "always" => true,
            "windows" => self.desk.cover != Cover::None || self.desk.here > 0,
            _ => self.desk.cover != Cover::None,
        }
    }
    /// It is out of the way. What there is to say still comes out in the middle.
    pub fn tucked(&self) -> bool {
        self.leaves() && !self.away.peek
    }
    /// Is there something to see, apart from the strip itself?
    fn speaks(&self) -> bool {
        let now = Instant::now();
        self.open.is_some() || self.deck.front().is_some() || self.level.is_some_and(|l| now < l.1) || self.toast.as_ref().is_some_and(|t| now < t.until) || self.moment().is_some()
    }
    pub fn resting(&self) -> bool {
        self.tucked() && !self.speaks()
    }
    /// Does the edge of the screen call it? On top of a film only if somebody wants that.
    pub fn listens(&self) -> bool {
        self.leaves() && (self.desk.cover != Cover::Full || self.cfg.over_film)
    }
    /// Has it to lie on top of a window that covers the screen?
    pub fn above(&self) -> bool {
        let speaks = self.open.is_some() || self.deck.front().is_some() || self.level.is_some_and(|l| Instant::now() < l.1) || self.moment().is_some();
        (self.desk.full || self.desk.cover == Cover::Full) && speaks || self.desk.cover == Cover::Full && self.listens()
    }
    /// The pills there are, in their order. The one in the middle is always there, everything else can be left out.
    pub fn isles(&self) -> Vec<Isle> {
        if self.resting() {
            return vec![];
        }
        if self.tucked() || self.above() && !self.away.peek {
            return vec![Isle::Pill];
        }
        self.row()
    }
    /// Do windows end below the strip? While one fills the screen it gets all of it. To one that covers the screen this means
    /// nothing, and those behind it need not move.
    pub fn reserves(&self) -> bool {
        let there = match self.cfg.hide.as_str() {
            "never" => true,
            "always" => false,
            "windows" => !self.leaves(),
            _ => self.desk.cover != Cover::Filled,
        };
        self.cfg.reserve && there
    }
    /// Time has passed, or something has changed.
    pub fn turn(&mut self, now: Instant) {
        let (leaves, open) = (self.leaves(), self.open.is_some());
        let a = &mut self.away;
        if !leaves {
            (a.peek, a.touch, a.leave) = (false, None, None);
        }
        if a.touch.is_some_and(|t| now >= t) {
            (a.peek, a.touch) = (true, None);
        }
        if a.near || open {
            a.leave = None;
        } else if a.peek {
            let at = *a.leave.get_or_insert(now + STAY);
            if now >= at {
                (a.peek, a.leave) = (false, None);
            }
        }
        self.away.trace = self.away.trace.filter(|t| now < *t);
        let resting = self.resting();
        if resting != self.away.resting {
            let long = Duration::from_secs(self.cfg.line_seconds.clamp(1, 60) as u64);
            (self.away.resting, self.away.trace) = (resting, resting.then(|| now + long));
        }
    }
    /// The pointer is here, or it has left. Returns whether that changes something.
    pub fn pointed(&mut self, at: Option<(f32, f32)>, on_a_pill: bool, now: Instant) -> bool {
        let edge = at.is_some_and(|(x, y)| self.edge().contains(x, y)) && !on_a_pill && self.tucked() && self.listens();
        let wait = Duration::from_millis(self.cfg.touch.clamp(0, 2000) as u64);
        let was = (self.away.near, self.away.touch.is_some(), self.away.peek);
        self.away.near = at.is_some();
        self.away.touch = edge.then(|| self.away.touch.unwrap_or(now + wait));
        self.turn(now);
        was != (self.away.near, self.away.touch.is_some(), self.away.peek)
    }
    /// A click there needs no patience.
    pub fn call(&mut self, now: Instant) {
        if self.away.touch.is_some() {
            self.away.touch = Some(now);
            self.turn(now);
        }
    }
    pub fn edge(&self) -> Rect {
        rect((self.wide - EDGE.0) / 2.0, 0.0, EDGE.0, EDGE.1)
    }
    /// Where the line is, and whether it can be seen now.
    pub fn line(&self) -> Rect {
        let (x, y) = self.shift();
        rect((self.wide - LINE.0) / 2.0 + x, 1.0 + y, LINE.0, LINE.1)
    }
    pub fn traced(&self, now: Instant) -> bool {
        let there = match self.cfg.line.as_str() {
            "off" => false,
            "stay" => true,
            _ => self.away.trace.is_some_and(|t| now < t),
        };
        there && self.resting() && self.listens()
    }
    /// When something of this happens by itself.
    pub fn hides_next(&self) -> Option<Instant> {
        [self.away.touch, self.away.leave, self.away.trace].into_iter().flatten().min()
    }
    /// How far the strip is from its place, so that nothing burns in. It moves with the minutes, for which it wakes anyway.
    pub fn shift(&self) -> (f32, f32) {
        if self.cfg.shift && self.open.is_none() {
            ORBIT[self.now.div_euclid(EACH).rem_euclid(ORBIT.len() as i64) as usize]
        } else {
            (0.0, 0.0)
        }
    }
    /// Nobody is there, so it need not be bright.
    pub fn dimmed(&self) -> bool {
        self.away.idle && self.cfg.dim > 0 && self.open.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::state;
    use crate::state::{Act, Level, Panel};

    fn st(hide: &str, cover: Cover) -> State {
        let mut st = state();
        st.cfg.hide = hide.into();
        (st.desk.cover, st.desk.full, st.wide) = (cover, cover == Cover::Full, 1440.0);
        st
    }
    #[test]
    fn it_leaves_when_somebody_wants_that() {
        for (hide, none, filled, full) in [("never", false, false, false), ("filled", false, true, true), ("windows", false, true, true), ("always", true, true, true)] {
            let of = |c| st(hide, c).leaves();
            assert_eq!((of(Cover::None), of(Cover::Filled), of(Cover::Full)), (none, filled, full), "{hide}");
        }
        let mut s = st("windows", Cover::None);
        s.desk.here = 1;
        assert!(s.leaves() && !s.reserves());
    }
    #[test]
    fn a_window_that_fills_the_screen_gets_the_room() {
        assert!(st("filled", Cover::None).reserves() && !st("filled", Cover::Filled).reserves());
        assert!(st("filled", Cover::Full).reserves(), "nothing moves behind a film");
        assert!(st("never", Cover::Filled).reserves() && !st("always", Cover::None).reserves());
        let mut s = st("filled", Cover::Filled);
        s.away.peek = true;
        assert!(!s.reserves(), "a look at it moves no window");
    }
    #[test]
    fn the_edge_calls_it_and_it_goes_again() {
        let (mut s, t) = (st("filled", Cover::Filled), Instant::now());
        let ms = |n| t + Duration::from_millis(n);
        s.turn(t);
        assert!(s.isles().is_empty());
        // On the way to a tab of a browser.
        s.pointed(Some((720.0, 1.0)), false, t);
        s.pointed(Some((720.0, 30.0)), false, ms(60));
        s.turn(ms(400));
        assert!(!s.away.peek);
        s.pointed(Some((720.0, 1.0)), false, ms(500));
        s.pointed(Some((730.0, 0.0)), false, ms(600));
        s.turn(ms(651));
        assert!(s.away.peek && s.isles() == s.row(), "moving along the edge does not begin anew");
        s.turn(ms(9000));
        assert!(s.away.peek, "as long as the pointer is there");
        s.pointed(None, false, ms(9000));
        s.pointed(Some((700.0, 20.0)), true, ms(9300));
        s.turn(ms(9900));
        assert!(s.away.peek, "between two pills there is nothing");
        s.pointed(None, false, ms(10_000));
        s.turn(ms(10_701));
        assert!(!s.away.peek && s.hides_next() == Some(ms(12_701)), "then only the line fades");
        s.pointed(Some((100.0, 1.0)), false, ms(11_000));
        s.turn(ms(12_000));
        assert!(!s.away.peek, "only in the middle");
    }
    #[test]
    fn a_panel_keeps_it_there() {
        let (mut s, t) = (st("filled", Cover::Filled), Instant::now());
        s.away.peek = true;
        s.act(Act::Open(Panel::Quick));
        s.pointed(None, false, t);
        s.turn(t + Duration::from_secs(60));
        assert!(s.away.peek && s.host(Panel::Quick) == Isle::Status);
        s.act(Act::Close);
        s.turn(t + Duration::from_secs(60));
        s.turn(t + Duration::from_secs(61));
        assert!(!s.away.peek);
        // By a shortcut it opens in the middle, and nothing else comes.
        s.act(Act::Open(Panel::Quick));
        assert!(s.isles() == [Isle::Pill] && s.host(Panel::Quick) == Isle::Pill);
    }
    #[test]
    fn the_line_fades_and_the_volume_comes_out_of_it() {
        let (mut s, t) = (st("filled", Cover::Filled), Instant::now());
        s.turn(t);
        assert!(s.traced(t) && !s.traced(t + Duration::from_millis(2001)));
        s.show_level(Level::Light(0.5));
        s.turn(t);
        assert!(s.isles() == [Isle::Pill] && !s.traced(t));
        s.cfg.line = "stay".into();
        s.level = None;
        s.turn(t);
        assert!(s.traced(t + Duration::from_secs(600)));
        s.cfg.line = "off".into();
        assert!(!s.traced(t));
    }
    #[test]
    fn over_a_film_only_if_somebody_wants_it() {
        let mut s = st("filled", Cover::Full);
        assert!(s.above() && s.listens());
        s.cfg.over_film = false;
        s.turn(Instant::now());
        assert!(!s.above() && !s.traced(Instant::now()));
        let mut s = st("never", Cover::Full);
        assert!(!s.above(), "as it was before");
        s.show_level(Level::Light(0.5));
        assert!(s.above() && s.isles() == [Isle::Pill]);
    }
    #[test]
    fn nothing_stays_in_one_place_for_ever() {
        let mut s = st("never", Cover::None);
        s.cfg.shift = true;
        let mut all = vec![];
        for n in 0..8 {
            s.now = n * EACH;
            let (x, y) = s.shift();
            assert!(x.abs() <= 2.0 && (0.0..=2.0).contains(&y));
            all.push((x as i32, y as i32));
        }
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 8);
        s.open = Some(Panel::Home);
        assert_eq!(s.shift(), (0.0, 0.0), "what somebody uses stands still");
    }
}
