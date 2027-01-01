//! Alt+Tab: live pictures of every window, on all workspaces. The one used last comes first, typing looks for one.
use crate::draw::signs::Sign;
use crate::draw::ui::{List, Shot, Ui};
use crate::draw::{rect, Rect};
use crate::logic::i18n::tr;
use crate::logic::search::{other_layout, score, score_exact};
use crate::sources::alttab::Who;
use crate::sources::desk::{Desk, Window};
use crate::state::{Act, Effect, Field, Panel, State};
use std::time::{Duration, Instant};

const PAD: f32 = 16.0;
/// The title above a picture.
const HEAD: f32 = 32.0;
/// The search, once something is typed.
const SEARCH: f32 = 40.0;
/// What the pills beside the panel need.
const BESIDE: f32 = 490.0;
/// Who lets go of Alt sooner than this goes straight there, without seeing anything.
const QUICK: Duration = Duration::from_millis(90);

#[derive(Default)]
pub struct Wins {
    pub who: Who,
    /// The addresses of all there are, and of those that match what is typed.
    all: Vec<String>,
    pub found: Vec<String>,
    pub at: usize,
    /// Alt is down: letting go of it leads to the window that is chosen.
    pub held: bool,
    /// They are not shown yet, but will be then.
    pub due: Option<Instant>,
    /// The one below the pointer.
    pub pointed: Option<String>,
}
impl Wins {
    /// Somebody is choosing a window, whether they see it yet or not.
    pub fn on(&self) -> bool {
        !self.all.is_empty()
    }
    pub fn chosen(&self) -> Option<&String> {
        self.found.get(self.at)
    }
    /// So many further, round and round.
    pub fn turn(&mut self, by: i64) {
        if !self.found.is_empty() {
            self.at = (self.at as i64 + by).rem_euclid(self.found.len() as i64) as usize;
        }
    }
    /// The pointer is on this one, or on none. `true`: that changes something.
    pub fn point(&mut self, to: Option<String>) -> bool {
        let at = to.as_ref().and_then(|a| self.found.iter().position(|f| f == a)).unwrap_or(self.at);
        let new = at != self.at || to != self.pointed;
        (self.at, self.pointed) = (at, to);
        new
    }
}

impl State {
    fn win(&self, address: &str) -> Option<&Window> {
        self.desk.windows.iter().find(|w| w.address == address)
    }
    /// The windows in the order they were used in. Those that were put away come last.
    fn gather(&mut self, held: bool, back: bool, here: bool) {
        let mut v: Vec<&Window> = self.desk.windows.iter().collect();
        v.sort_by_key(|w| (w.minimized, w.recent));
        let all: Vec<String> = v.iter().map(|w| w.address.clone()).collect();
        // Whoever is in a window wants another one; on an empty workspace the last one is what they want.
        let at = if back { all.len().saturating_sub(1) } else { (here && all.len() > 1) as usize };
        self.wins = Wins { who: self.wins.who, found: all.clone(), all, at, held, ..Default::default() };
        self.drafts.remove(&Field::Wins);
    }
    /// Alt+Tab, or with Shift.
    pub fn alt_tab(&mut self, back: bool) -> Vec<Effect> {
        if self.wins.on() {
            self.wins.turn(if back { -1 } else { 1 });
            return vec![];
        }
        let here = !self.desk.active.is_empty() || self.open.is_some();
        let done = self.act(Act::Close);
        self.gather(true, back, here);
        self.wins.due = self.wins.on().then(|| Instant::now() + QUICK);
        done
    }
    /// It took long enough: show them.
    pub fn show_wins(&mut self) {
        if self.wins.due.take_if(|t| *t <= Instant::now() + Duration::from_millis(2)).is_some() {
            (self.open, self.field) = (Some(Panel::Windows), Some(Field::Wins));
        }
    }
    /// Opened by a command: they stay until one is chosen.
    pub fn open_wins(&mut self) {
        self.gather(false, false, !self.desk.active.is_empty());
        self.field = Some(Field::Wins);
    }
    pub fn close_wins(&mut self) {
        self.wins = Wins { who: self.wins.who, ..Default::default() };
        self.drafts.remove(&Field::Wins);
    }
    /// Alt is not down any more.
    pub fn alt_up(&mut self) -> Vec<Effect> {
        if !self.wins.on() || !self.wins.held {
            return vec![];
        }
        let to = self.wins.chosen().cloned();
        self.act(to.map_or(Act::Close, Act::Go))
    }
    pub fn go_to(&mut self, address: String) -> Vec<Effect> {
        let Some(minimized) = self.win(&address).map(|w| w.minimized) else { return self.act(Act::Close) };
        self.leave(Effect::Focus(address, minimized))
    }
    /// Something about the windows has changed.
    pub fn desk_told(&mut self, d: Desk) -> Vec<Effect> {
        self.keyboard_news(d.keyboard.as_ref());
        self.desk = d;
        if !self.wins.on() {
            return vec![];
        }
        let there = |a: &String| self.desk.windows.iter().any(|w| w.address == *a);
        let w = &mut self.wins;
        // The same one stays chosen, or else the one that takes its place.
        let before = w.found[..w.at.min(w.found.len())].iter().filter(|a| !there(a)).count();
        w.all.retain(there);
        w.found.retain(there);
        w.at = (w.at - before).min(w.found.len().saturating_sub(1));
        if w.all.is_empty() {
            return self.act(Act::Close);
        }
        vec![]
    }
    fn wins_sought(&self) -> &str {
        self.drafts.get(&Field::Wins).map_or("", |t| t.text.trim())
    }
    pub fn find_wins(&mut self) {
        let q = self.wins_sought().to_string();
        let other = other_layout(&q);
        let fits = |a: &&String| {
            let Some(w) = self.win(a) else { return false };
            let app = self.apps.get(&w.class).map_or(w.class.as_str(), |a| a.name.as_str());
            let mistaken = |o: &str| score_exact(o, app).or(score_exact(o, &w.title)).is_some();
            q.is_empty() || score(&q, app).or(score_exact(&q, &w.title)).is_some() || other.as_deref().is_some_and(mistaken)
        };
        let found = self.wins.all.iter().filter(fits).cloned().collect();
        (self.wins.found, self.wins.at) = (found, 0);
    }
    /// One row up or down.
    pub fn row_wins(&mut self, by: f32) {
        let all = tiles(self);
        let Some(here) = all.get(self.wins.at).copied() else { return };
        let far = |r: &Rect| (r.y - here.y).abs() * 10.0 + (r.cx() - here.cx()).abs();
        let next = all.iter().enumerate().filter(|(_, r)| (r.y - here.y) * by > 1.0).min_by(|a, b| far(a.1).total_cmp(&far(b.1)));
        if let Some((i, _)) = next {
            self.wins.at = i;
        }
    }
}

/// Columns and the size of a tile for so many windows.
fn grid(n: usize, wide: f32, tall: f32) -> (usize, f32, f32) {
    let n = n.max(1);
    let room = (wide - BESIDE - 2.0 * PAD, tall * 0.86 - 2.0 * PAD - SEARCH);
    let tile = |cols: usize| (room.0 / cols as f32).min(330.0).min((room.1 / n.div_ceil(cols) as f32 - HEAD) * 1.6);
    // A little smaller is fine if it is not as tall then: nine fit 5+4 almost as large as 3+3+3.
    let most = (1..=n.min(9)).map(tile).fold(0.0, f32::max);
    let shape = |cols: usize| {
        let rows = n.div_ceil(cols);
        let w = tile(cols);
        let wide = cols as f32 * w / (rows as f32 * (w / 1.6 + HEAD));
        (wide / 2.6).ln().abs() + 0.75 * (cols * rows - n) as f32 / cols as f32
    };
    let cols = (1..=n.min(9)).filter(|c| tile(*c) >= most * 0.95).min_by(|a, b| shape(*a).total_cmp(&shape(*b))).unwrap_or(1);
    let w = tile(cols).floor();
    (cols, w, (w / 1.6 + HEAD).floor())
}
/// Where each window goes. A last row that is not full stands in the middle.
fn tiles(st: &State) -> Vec<Rect> {
    let n = st.wins.found.len();
    let (cols, w, h) = grid(n, st.wide, st.room);
    let place = |i: usize| {
        let row = i / cols;
        let free = cols - (n - row * cols).min(cols);
        rect(((i % cols) as f32 + free as f32 / 2.0) * w, row as f32 * h, w, h)
    };
    (0..n).map(place).collect()
}

pub fn size(st: &State) -> (f32, f32) {
    let n = st.wins.found.len();
    let search = if st.wins_sought().is_empty() { 0.0 } else { SEARCH };
    if n == 0 {
        return (380.0, 130.0 + search);
    }
    let (cols, w, h) = grid(n, st.wide, st.room);
    ((cols as f32 * w + 2.0 * PAD).max(260.0), n.div_ceil(cols) as f32 * h + 2.0 * PAD + search)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    if !st.wins_sought().is_empty() {
        let mut f = a.cut_top(SEARCH - 6.0);
        a.cut_top(6.0);
        ui.icon(Sign::Search, f.cut_left(28.0), 16.0, c.dim);
        ui.edit(f, Field::Wins, "", 14.0);
    }
    if st.wins.found.is_empty() {
        return ui.empty(a, Sign::App, tr("No windows"), if st.wins_sought().is_empty() { "" } else { tr("Nothing matches") });
    }
    let wide = tiles(st).iter().map(Rect::right).fold(0.0, f32::max);
    ui.out.lists.push((List::Windows, a.center(wide, a.h), a.h));
}
pub fn draw_list(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    for (i, (address, r)) in st.wins.found.iter().zip(tiles(st)).enumerate() {
        let Some(w) = st.win(address) else { continue };
        let r = r.inset(4.0, 4.0);
        let on = i == st.wins.at;
        if on {
            ui.p.fill(r, 16.0, c.raised);
            ui.out.ring = Some((r, 16.0));
        }
        ui.spot(r, None, Act::Go(address.clone())).middle = Some(Act::Shut(address.clone()));
        let icon = st.apps.get(&w.class).and_then(|a| a.icon.clone());
        let mut t = rect(r.x + 10.0, r.y + 5.0, r.w - 14.0, 22.0);
        let place = t.cut_left(18.0).center(17.0, 17.0);
        match &icon {
            Some(i) => ui.p.image(i, place, 0.0),
            None => ui.icon(Sign::App, place, 16.0, c.dim),
        }
        t.cut_left(7.0);
        if st.wins.pointed.as_ref() == Some(address) {
            ui.icon_button(t.cut_right(24.0).center(24.0, 24.0), Sign::Close, Act::Shut(address.clone()));
        } else if i < 9 && st.wins_sought().is_empty() {
            ui.center(&(i + 1).to_string(), t.cut_right(18.0), 11.0, 600, c.faint);
        }
        ui.text(if w.title.is_empty() { &w.class } else { &w.title }, t, 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        let shot = rect(r.x + 7.0, r.y + 30.0, r.w - 14.0, r.h - 37.0);
        ui.out.shots.push(Shot { r: shot, window: address.clone(), icon });
    }
}

/// How large the picture of a window is in its place.
pub fn fit(place: (f32, f32), window: (f32, f32)) -> (f32, f32) {
    let k = (place.0 / window.0.max(1.0)).min(place.1 / window.1.max(1.0));
    ((window.0 * k).max(1.0), (window.1 * k).max(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::busy;
    use crate::state::tests::state;

    fn st() -> State {
        let mut st = state();
        busy(&mut st);
        (st.wide, st.room) = (1440.0, 800.0);
        st
    }
    fn focus(a: &str) -> Vec<Effect> {
        vec![Effect::Focus(a.into(), false)]
    }
    #[test]
    fn a_quick_press_goes_back_to_the_window_before() {
        let mut st = st();
        assert_eq!(st.alt_tab(false), []);
        assert!(st.open.is_none() && st.wins.on(), "nothing to see yet");
        assert_eq!(st.alt_up(), focus("0x1"));
        assert!(!st.wins.on() && st.alt_up().is_empty(), "and only once");
    }
    #[test]
    fn further_presses_go_on_and_back() {
        let mut st = st();
        st.alt_tab(false);
        st.alt_tab(false);
        assert_eq!(st.alt_up(), focus("0x3"));
        st.alt_tab(true);
        assert_eq!(st.wins.chosen().unwrap(), "0x5", "backwards it begins at the end");
        st.alt_tab(false);
        assert_eq!(st.wins.chosen().unwrap(), "0x2", "and round");
    }
    #[test]
    fn it_shows_itself_after_a_moment() {
        let mut st = st();
        st.alt_tab(false);
        st.show_wins();
        assert!(st.open.is_none() && st.wakes().is_some_and(|d| d <= QUICK + Duration::from_millis(3)));
        st.wins.due = Some(Instant::now());
        st.show_wins();
        assert_eq!((st.open, st.wins.due), (Some(Panel::Windows), None));
        st.act(Act::Close);
        assert!(!st.wins.on());
    }
    #[test]
    fn on_an_empty_workspace_the_last_window_is_the_first_choice() {
        let mut st = st();
        st.desk.active.clear();
        st.alt_tab(false);
        assert_eq!(st.alt_up(), focus("0x2"));
        // With a panel open Hyprland says that no window is in use, but there is one.
        st.act(Act::Open(Panel::Home));
        st.alt_tab(false);
        assert_eq!(st.alt_up(), focus("0x1"));
    }
    #[test]
    fn what_was_put_away_comes_last_and_comes_back() {
        let mut st = st();
        st.desk.windows[0].minimized = true;
        st.alt_tab(true);
        assert_eq!(st.alt_up(), [Effect::Focus("0x1".into(), true)]);
    }
    #[test]
    fn opened_by_a_command_it_does_not_wait_for_alt() {
        let mut st = st();
        st.act(Act::Open(Panel::Windows));
        assert!(st.alt_up().is_empty() && st.open == Some(Panel::Windows));
        assert_eq!(st.act(Act::Go("0x4".into())), focus("0x4"));
    }
    #[test]
    fn a_window_that_is_gone_leaves() {
        let mut st = st();
        st.act(Act::Open(Panel::Windows));
        st.wins.at = 2;
        let chosen = st.wins.chosen().cloned();
        let mut d = st.desk.clone();
        d.windows.retain(|w| w.address != "0x2");
        st.desk_told(d);
        assert_eq!((st.wins.found.len(), st.wins.chosen().cloned()), (4, chosen), "the same one stays chosen");
        st.desk_told(Desk::default());
        assert!(st.open.is_none(), "without windows there is nothing to choose");
        st.alt_tab(false);
        assert!(!st.wins.on() && st.wins.due.is_none());
    }
    #[test]
    fn up_and_down_lead_to_the_nearest_one() {
        let mut st = st();
        st.act(Act::Open(Panel::Windows));
        assert_eq!(grid(5, st.wide, st.room).0, 3);
        st.wins.at = 0;
        st.row_wins(1.0);
        assert_eq!(st.wins.at, 3);
        st.row_wins(1.0);
        assert_eq!(st.wins.at, 3, "there is no third row");
        st.row_wins(-1.0);
        assert_eq!(st.wins.at, 0);
    }
    #[test]
    fn any_number_of_windows_fits_the_screen() {
        for (w, h) in [(1920.0, 1000.0), (1366.0, 700.0), (1080.0, 900.0), (1440.0, 840.0)] {
            for n in 1..60 {
                let (cols, tw, th) = grid(n, w, h);
                assert!(cols as f32 * tw + 2.0 * PAD <= w - BESIDE && n.div_ceil(cols) as f32 * th + 2.0 * PAD + SEARCH <= h * 0.87, "{n} on {w}x{h}");
                assert!(tw > 40.0, "{n} on {w}x{h}: {tw}");
            }
        }
    }
    #[test]
    fn the_pills_beside_it_stay_on_the_screen() {
        for w in [1280.0, 1440.0, 1920.0] {
            let mut st = st();
            st.wide = w;
            st.act(Act::Open(Panel::Windows));
            let s = crate::scene::Scene::new(st, 1.0, w, Instant::now());
            assert!(s.targets().iter().all(|t| t.rect.x >= 0.0 && t.rect.right() <= w), "{w}");
        }
    }
    #[test]
    fn over_a_window_that_covers_the_screen_it_is_on_top_and_alone() {
        let mut st = st();
        st.desk.full = true;
        assert!(!st.above());
        for p in [Panel::Windows, Panel::Home, Panel::Clips] {
            st.act(Act::Open(p));
            assert!(st.above() && st.isles() == [st.host(p)], "{p:?}");
        }
    }
    #[test]
    fn a_picture_keeps_its_shape() {
        assert_eq!(fit((300.0, 200.0), (1200.0, 400.0)), (300.0, 100.0));
        assert_eq!(fit((300.0, 200.0), (400.0, 1200.0)).1, 200.0);
    }
}
