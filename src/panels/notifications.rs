//! The notifications: which one is on the strip and for how long, which only wait in the list, and what a click on one does.
//! Like the rest of the state it touches nothing itself.
use crate::logic::i18n::tr;
use crate::sources::desk::Window;
use crate::sources::devices::{Ask, SAVER};
use crate::sources::notes::{self, Button, Deed, Face, Note, Order, Say};
use crate::state::{Act, Effect, Panel, State};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// So many wait behind the one that is shown, apart from those that stay until they are seen.
const WAITING: usize = 5;
/// The same words again within this time, in seconds, are the same notification: from a second tab, for example.
const AGAIN: i64 = 2;
/// One that comes back into view, or that the pointer has left, stays at least this long.
const LEAST: Duration = Duration::from_millis(2500);
/// Whoever clicks right when it appears wanted to click on something else.
const GUARD: Duration = Duration::from_millis(450);
/// How long a window of the sender may come forward after a click.
const RAISE: Duration = Duration::from_secs(3);

struct Up {
    key: u64,
    /// `None`: until somebody has seen it.
    left: Option<Duration>,
}

/// Everything about notifications.
#[derive(Default)]
pub struct Deck {
    /// Something hands them to us; without it Omarchy shows them itself.
    pub on: bool,
    /// The newest first.
    pub all: Vec<Note>,
    pub faces: HashMap<u64, Face>,
    /// On the strip. The first one is shown, the others wait behind it.
    up: Vec<Up>,
    /// Since when the time of the first one runs; it stands still under the pointer.
    since: Option<Instant>,
    /// When the first one appeared.
    came: Option<Instant>,
    next: u64,
    /// Which one in the list the keys are on.
    pub pick: Option<usize>,
    /// When the plugin said hello: right after that it tells what it still has, and most of it is known.
    pub greeted: Option<Instant>,
    /// Whose window may come forward, and until when.
    raise: Option<(Instant, Note)>,
}

impl Deck {
    pub fn new(all: Vec<Note>) -> Deck {
        Deck { next: all.iter().map(|n| n.key).max().unwrap_or(0) + 1, all, ..Default::default() }
    }
    pub fn get(&self, key: u64) -> Option<&Note> {
        self.all.iter().find(|n| n.key == key)
    }
    fn edit(&mut self, key: u64) -> Option<&mut Note> {
        self.all.iter_mut().find(|n| n.key == key)
    }
    /// The one that is shown.
    pub fn front(&self) -> Option<&Note> {
        self.get(self.up.first()?.key)
    }
    pub fn shown(&self) -> usize {
        self.up.len()
    }
    pub fn unseen(&self) -> usize {
        self.all.iter().filter(|n| !n.seen && !self.up.iter().any(|u| u.key == n.key)).count()
    }
    /// It has just appeared under the pointer.
    pub fn fresh(&self, now: Instant) -> bool {
        self.came.is_some_and(|c| now.saturating_duration_since(c) < GUARD)
    }
    /// How long until the first one has been there long enough.
    pub fn wakes(&self) -> Option<Duration> {
        Some(self.up.first()?.left?.saturating_sub(self.since?.elapsed()) + Duration::from_millis(2))
    }

    // ---- time ----

    fn pause(&mut self) {
        if let (Some(t), Some(u)) = (self.since.take(), self.up.first_mut()) {
            u.left = u.left.map(|l| l.saturating_sub(t.elapsed()));
        }
    }
    fn run(&mut self, over: bool) {
        self.since = (!over && !self.up.is_empty()).then(Instant::now);
    }
    /// The pointer has come to it, or left it.
    pub fn hover(&mut self, over: bool) {
        self.pause();
        if let Some(l) = self.up.first_mut().filter(|_| !over).and_then(|u| u.left.as_mut()) {
            *l = (*l).max(LEAST);
        }
        self.run(over);
    }

    // ---- coming and going ----

    fn show(&mut self, key: u64, over: bool) {
        self.pause();
        self.up.retain(|u| u.key != key);
        let Some(n) = self.get(key) else { return };
        let left = (!n.stays()).then(|| n.time());
        self.up.insert(0, Up { key, left });
        if let Some(n) = self.edit(key) {
            n.up = true;
        }
        self.came = Some(Instant::now());
        self.run(over);
    }
    /// Off the strip. What is left of it for its sender and for the list.
    fn off(&mut self, key: u64) -> Vec<Effect> {
        let first = self.up.first().is_some_and(|u| u.key == key);
        if first {
            self.pause();
        }
        self.up.retain(|u| u.key != key);
        let mut done = vec![];
        if let Some(n) = self.edit(key) {
            n.up = false;
            if let Some(id) = n.live {
                if n.listens() {
                    done.push(Effect::Note(Say::Keep(id)));
                } else {
                    let seen = n.seen;
                    n.live = None;
                    done.push(Effect::Note(Say::Close(id, seen)));
                }
            }
            if n.transient {
                self.forget(key);
            }
        }
        done.push(Effect::SaveNotes);
        done
    }
    /// The next one comes into view.
    fn on(&mut self, over: bool) {
        if let Some(l) = self.up.first_mut().and_then(|u| u.left.as_mut()) {
            *l = (*l).max(LEAST);
        }
        self.came = (!self.up.is_empty()).then(Instant::now);
        self.run(over);
    }
    fn forget(&mut self, key: u64) {
        self.all.retain(|n| n.key != key);
        self.faces.remove(&key);
    }
    /// Has it been there long enough?
    pub fn tick(&mut self, now: i64) -> Vec<Effect> {
        let mut done = vec![];
        let over = |d: &Deck| d.up.first().zip(d.since).is_some_and(|(u, t)| u.left.is_some_and(|l| t.elapsed() >= l));
        if over(self) {
            let key = self.up[0].key;
            done = self.off(key);
            // Those behind it that have been seen for most of their time do not come back.
            while self.up.first().is_some_and(|u| u.left.is_some_and(|l| l < Duration::from_secs(2))) {
                let key = self.up[0].key;
                done.extend(self.off(key));
            }
            self.on(false);
        }
        done.extend(self.trim(now));
        done
    }
    /// Only so many are kept, and only for a day.
    fn trim(&mut self, now: i64) -> Vec<Effect> {
        let before: Vec<(u64, Option<u32>)> = self.all.iter().map(|n| (n.key, n.live)).collect();
        notes::recent(&mut self.all, now);
        let gone: Vec<_> = before.into_iter().filter(|b| self.get(b.0).is_none()).collect();
        if gone.is_empty() {
            return vec![];
        }
        self.up.retain(|u| !gone.iter().any(|g| g.0 == u.key));
        self.faces.retain(|k, _| !gone.iter().any(|g| g.0 == *k));
        gone.into_iter().filter_map(|g| Some(Effect::Note(Say::Close(g.1?, false)))).chain([Effect::SaveNotes]).collect()
    }
    /// Somebody has seen those in the list.
    pub fn seen(&mut self) -> Vec<Effect> {
        self.pick = None;
        let mut any = false;
        for n in self.all.iter_mut().filter(|n| !n.seen && !self.up.iter().any(|u| u.key == n.key)) {
            (n.seen, any) = (true, true);
        }
        if any {
            vec![Effect::SaveNotes]
        } else {
            vec![]
        }
    }
    /// The list is open, so nothing has to be on the strip.
    pub fn tidy(&mut self) -> Vec<Effect> {
        let all: Vec<u64> = self.up.iter().map(|u| u.key).collect();
        all.into_iter().flat_map(|k| self.off(k)).collect()
    }
    /// The shell has gone, or starts again: nobody listens any more.
    pub fn alone(&mut self) {
        self.all.iter_mut().for_each(|n| n.live = None);
    }
}

impl State {
    /// A new one, or an old one that says something else now.
    pub fn arrive(&mut self, mut n: Note, face: Face) -> Vec<Effect> {
        if n.low_battery() && n.buttons.is_empty() && self.power.mode != SAVER && self.power.modes.iter().any(|m| m == SAVER) {
            n.buttons.push(Button { label: tr("Save power").into(), deed: Deed::SavePower });
        }
        let d = &mut self.deck;
        let mut done = vec![];
        // A card that Omarchy has handed over, and its sender has told us of it already.
        if n.live.is_none() && d.all.iter().any(|o| o.live.is_some() && o.says(&n)) {
            return done;
        }
        let known = d.all.iter().position(|o| o.live.is_some() && o.live == n.live);
        let greeted = d.greeted.is_some_and(|g| g.elapsed() < Duration::from_secs(2));
        let twin = || d.all.iter().position(|o| greeted && o.says(&n) || (n.at - o.at).abs() <= AGAIN && o.like(&n));
        n.key = match known.or_else(twin) {
            // Told once more after a new start, and not waiting for anybody.
            Some(i) if greeted && d.all[i].live.is_none() && !n.stays() => {
                (d.all[i].live, d.all[i].opens, d.all[i].buttons) = (n.live, n.opens, n.buttons);
                let key = d.all[i].key;
                d.faces.insert(key, face);
                return d.off(key);
            }
            Some(i) => {
                let old = d.all.remove(i);
                if old.live != n.live {
                    done.extend(old.live.map(|id| Effect::Note(Say::Close(id, false))));
                }
                old.key
            }
            None => {
                d.next += 1;
                d.next - 1
            }
        };
        let (key, live) = (n.key, n.live);
        let was_up = d.up.iter().any(|u| u.key == key);
        let quiet = (self.switches.quiet || self.desk.full && self.cfg.film_quiet) && !n.through();
        if quiet && n.passing() && !was_up {
            // Nobody would look for it later.
            d.faces.remove(&key);
            done.extend(live.map(|id| Effect::Note(Say::Close(id, false))));
            return done;
        }
        // The next one of a conversation takes the place of the one before.
        let same = |o: &&Note| !n.passing() && !o.stays() && o.app == n.app && o.site == n.site && o.title == n.title;
        let before: Vec<u64> = d.up.iter().filter_map(|u| d.get(u.key)).filter(same).map(|o| o.key).collect();
        d.faces.insert(key, face);
        d.all.insert(0, n);
        // Whoever has the list open sees it there.
        let looking = self.open == Some(Panel::Home) && self.tab == Tab::Notes;
        if (quiet && !was_up) || looking {
            done.extend(d.off(key));
            return done;
        }
        for k in before {
            done.extend(d.off(k));
        }
        self.news.hush();
        d.show(key, self.over);
        while d.up.iter().filter(|u| u.left.is_some()).count() > WAITING + 1 {
            let Some(last) = d.up.iter().rfind(|u| u.left.is_some()).map(|u| u.key) else { break };
            done.extend(d.off(last));
        }
        done.push(Effect::SaveNotes);
        done
    }
    /// The sender has taken it back, or has seen to it that it was read somewhere else.
    pub fn taken_back(&mut self, id: u32) -> Vec<Effect> {
        let Some(n) = self.deck.all.iter_mut().find(|n| n.live == Some(id)) else { return vec![] };
        n.live = None;
        n.buttons.retain(|b| !matches!(b.deed, Deed::Reply(_)));
        n.opens = false;
        let key = n.key;
        if !self.deck.up.iter().any(|u| u.key == key) {
            return vec![];
        }
        let first = self.deck.up[0].key == key;
        // It may just have been sent and closed at once, as some do: then it still has its time.
        if first && !self.deck.get(key).is_some_and(Note::stays) {
            return vec![];
        }
        let done = self.deck.off(key);
        if first {
            self.deck.on(self.over);
        }
        done
    }
    /// It goes: from the strip into the list, or out of the list.
    fn away(&mut self, key: u64) -> Vec<Effect> {
        let over = self.over;
        let d = &mut self.deck;
        let first = d.up.first().is_some_and(|u| u.key == key);
        let Some(n) = d.edit(key) else { return vec![] };
        n.seen = true;
        let mut done: Vec<Effect> = n.live.take().map(|id| Effect::Note(Say::Close(id, true))).into_iter().collect();
        if d.up.iter().any(|u| u.key == key) {
            done.extend(d.off(key));
            if first {
                d.on(over);
            }
        } else {
            d.forget(key);
            d.pick = d.pick.map(|p| p.min(d.all.len().saturating_sub(1))).filter(|_| !d.all.is_empty());
            done.push(Effect::SaveNotes);
        }
        done
    }
    /// All of them, off the strip.
    fn all_away(&mut self) -> Vec<Effect> {
        let all: Vec<u64> = self.deck.up.iter().map(|u| u.key).collect();
        all.into_iter().flat_map(|k| self.away(k)).collect()
    }
    /// The windows of whoever has sent it, the best guess first and the one used last before others.
    fn windows_of(&self, n: &Note) -> Vec<&Window> {
        let mut found: Vec<&Window> = self.desk.windows.iter().filter(|w| n.pid > 0 && w.pid == n.pid).collect();
        if found.is_empty() {
            found = self.desk.windows.iter().filter(|w| shows(w, if n.site.is_empty() { &n.app } else { &n.site })).collect();
        }
        if found.is_empty() && !n.site.is_empty() {
            found = self.desk.windows.iter().filter(|w| tab(w, &n.site)).collect();
        }
        if found.is_empty() && n.site.is_empty() && !n.passing() {
            found = self.desk.windows.iter().filter(|w| self.apps.get(&w.class).is_some_and(|a| a.name.eq_ignore_ascii_case(&n.app))).collect();
        }
        found.sort_by_key(|w| w.recent);
        found
    }
    /// A click on it: its own command first, then what the sender does, then its window, then its site.
    fn open_note(&mut self, key: u64) -> Vec<Effect> {
        let Some(n) = self.deck.get(key).cloned() else { return vec![] };
        self.deck.raise = None;
        let mut done = vec![];
        let mut told = false;
        if !n.exec.is_empty() {
            done.push(Effect::Note(Say::Exec(n.exec.clone())));
        } else if let Some(id) = n.live.filter(|_| n.opens) {
            done.push(Effect::Note(Say::Invoke(id, "default".into())));
            self.deck.raise = Some((Instant::now() + RAISE, n.clone()));
            told = true;
        } else if let Some(w) = self.windows_of(&n).first() {
            done.push(focus(&w.address));
        } else if !n.site.is_empty() {
            done.push(Effect::Note(Say::Open(format!("https://{}/", n.site))));
        } else if !n.link.is_empty() {
            done.push(Effect::Note(Say::Open(n.link.clone())));
        }
        done.extend(self.dealt_with(key, told));
        done
    }
    /// The button at this place.
    fn press(&mut self, key: u64, i: usize) -> Vec<Effect> {
        let Some(n) = self.deck.get(key).cloned() else { return vec![] };
        let Some(b) = n.buttons.get(i) else { return vec![] };
        self.deck.raise = None;
        let (e, told) = match &b.deed {
            Deed::Copy(code) => (Effect::Secret(code.clone()), false),
            Deed::Run(argv) => (Effect::Note(Say::Exec(argv.clone())), false),
            Deed::SavePower => {
                self.power.mode = SAVER.into();
                (Effect::Devices(Ask::Mode(SAVER.into())), false)
            }
            Deed::Reply(action) => {
                let Some(id) = n.live else { return vec![] };
                self.deck.raise = Some((Instant::now() + RAISE, n.clone()));
                (Effect::Note(Say::Invoke(id, action.clone())), true)
            }
        };
        let mut done = vec![e];
        done.extend(self.dealt_with(key, told));
        done
    }
    /// `told`: its sender knows already, and closes it.
    fn dealt_with(&mut self, key: u64, told: bool) -> Vec<Effect> {
        let mut done = vec![];
        if self.open.is_some() {
            done.extend(self.act(Act::Close));
        }
        if let Some(n) = self.deck.edit(key).filter(|_| told) {
            n.live = None;
            n.opens = false;
            n.buttons.retain(|b| !matches!(b.deed, Deed::Reply(_)));
        }
        if self.deck.up.iter().any(|u| u.key == key) {
            done.extend(self.away(key));
        } else if let Some(n) = self.deck.edit(key) {
            n.seen = true;
            done.extend(n.live.take().map(|id| Effect::Note(Say::Close(id, true))));
            done.push(Effect::SaveNotes);
        }
        done
    }
    /// Does a click do something of its own?
    fn clickable(&self, n: &Note) -> bool {
        !n.exec.is_empty() || n.live.is_some() && n.opens || !n.site.is_empty() || !n.link.is_empty() || !self.windows_of(n).is_empty()
    }
    /// A window wants to be looked at. If that is the answer to a click here, it may.
    pub fn urgent(&mut self, address: &str) -> Vec<Effect> {
        let Some((_, n)) = self.deck.raise.as_ref().filter(|r| Instant::now() < r.0) else { return vec![] };
        if !self.windows_of(n).iter().any(|w| w.address == address) {
            return vec![];
        }
        self.deck.raise = None;
        vec![focus(address)]
    }
    /// The list, in the home panel.
    fn list(&mut self, pick: bool) -> Vec<Effect> {
        let mut done = if self.open == Some(Panel::Home) { vec![] } else { self.act(Act::Open(Panel::Home)) };
        done.extend(self.act(Act::Tab(Tab::Notes)));
        self.deck.pick = (pick && !self.deck.all.is_empty()).then_some(0);
        done
    }
    /// What a shortcut of Omarchy, or another program, asks for.
    pub fn order(&mut self, o: Order) -> Vec<Effect> {
        let same = |n: &Note| matches!(&n.buttons[..], [b] if b.deed == Deed::Run(n.exec.clone()));
        // A click that does what the only button does is not a second thing to choose.
        let front = self.deck.front().map(|n| (n.key, n.buttons.len(), self.clickable(n) && !same(n)));
        match (o, front) {
            (Order::Act, Some((key, buttons, click))) => match (buttons, click) {
                (0, false) => self.away(key),
                (0, true) => self.open_note(key),
                (1, false) => self.press(key, 0),
                // More than one thing: whoever pressed the keys can choose.
                _ => self.list(true),
            },
            (Order::Open, Some((key, ..))) => self.open_note(key),
            (Order::Press(i), Some((key, ..))) => self.press(key, i),
            (Order::Dismiss, Some((key, ..))) => self.away(key),
            (Order::DismissAll, _) => self.all_away(),
            (Order::DismissLike(part), _) if !part.is_empty() => {
                let up = |k: &u64| self.deck.up.iter().any(|u| u.key == *k);
                let hit: Vec<u64> = self.deck.all.iter().filter(|n| n.title.contains(&part)).map(|n| n.key).filter(up).collect();
                hit.into_iter().flat_map(|k| self.away(k)).collect()
            }
            (Order::Keyboard, _) if self.open == Some(Panel::Home) && self.deck.pick.is_some() => self.act(Act::Close),
            (Order::Keyboard, _) => self.list(true),
            (Order::List, _) => self.list(false),
            _ => vec![],
        }
    }
    pub fn note_act(&mut self, a: Act) -> Vec<Effect> {
        match a {
            Act::Note(key) => self.open_note(key),
            Act::NotePress(key, i) => self.press(key, i),
            Act::NoteAway(key) => self.away(key),
            Act::Notes => {
                if self.open == Some(Panel::Home) && self.tab == Tab::Notes {
                    self.act(Act::Close)
                } else {
                    self.list(false)
                }
            }
            Act::NotesClear => {
                let done = self.deck.all.iter().filter_map(|n| Some(Effect::Note(Say::Close(n.live?, true)))).chain([Effect::SaveNotes]).collect();
                self.deck = Deck { on: self.deck.on, next: self.deck.next, ..Default::default() };
                done
            }
            _ => vec![],
        }
    }
}

/// What the home panel shows in its upper part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tab {
    #[default]
    Todos,
    Notes,
}

fn focus(address: &str) -> Effect {
    Effect::Desk(format!("hl.dsp.focus({{ window = \"address:{address}\" }})"), format!("focuswindow address:{address}"))
}
fn slug(s: &str) -> String {
    s.to_lowercase().chars().filter(char::is_ascii_alphanumeric).collect()
}
/// Is this a window of that site, or of that program? Only whole names count: `slack` is not `slackline`.
fn shows(w: &Window, who: &str) -> bool {
    let (class, who) = (w.class.to_lowercase(), who.to_lowercase());
    if who.contains('.') && !who.contains(' ') {
        return class == who || class.starts_with("chrome-") && class.contains(&who);
    }
    let name = slug(&who);
    if name.len() < 4 {
        return false;
    }
    let parts: Vec<&str> = class.split(|c: char| !c.is_ascii_alphanumeric()).filter(|p| !p.is_empty()).collect();
    let words: Vec<&str> = who.split(|c: char| !c.is_ascii_alphanumeric()).filter(|p| !p.is_empty()).collect();
    let page = class.strip_prefix("chrome-").and_then(|c| c.split("__").next()).is_some_and(|host| host.split('.').any(|l| l == name));
    slug(&class) == name || page || (!class.starts_with("chrome-") && parts.ends_with(&words))
}
/// A tab of a browser says in the title of its window what it shows.
fn tab(w: &Window, site: &str) -> bool {
    const BROWSERS: [&str; 9] = ["google-chrome", "chromium", "firefox", "zen", "brave", "microsoft-edge", "vivaldi", "helium", "librewolf"];
    const COMMON: [&str; 13] = ["www", "app", "web", "mail", "com", "org", "net", "dev", "site", "info", "chat", "google", "http"];
    let class = w.class.to_lowercase();
    if !BROWSERS.iter().any(|b| class.starts_with(b)) {
        return false;
    }
    // Every title of a browser ends with its own name.
    let title = w.title.to_lowercase();
    let title = title.rsplit_once(" - ").or_else(|| title.rsplit_once(" — ")).map_or("", |t| t.0);
    let words: Vec<&str> = title.split(|c: char| !c.is_alphanumeric()).collect();
    site.split('.').filter(|l| l.len() >= 4 && !COMMON.contains(l)).any(|l| words.contains(&l))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{tests::state, Pill};

    fn note(id: u32, app: &str, title: &str) -> Note {
        Note { live: Some(id), app: app.into(), title: title.into(), urgency: 1, at: 1_000_000 + id as i64 * 10, ..Default::default() }
    }
    fn come(st: &mut State, n: Note) -> u64 {
        st.arrive(n, Face::default());
        st.deck.all[0].key
    }
    /// Its time is over.
    fn over(st: &mut State) -> Vec<Effect> {
        st.deck.since = Instant::now().checked_sub(Duration::from_secs(40));
        st.deck.tick(1_000_100)
    }
    fn window(address: &str, class: &str, title: &str, pid: i64) -> Window {
        Window { address: address.into(), class: class.into(), title: title.into(), workspace: 1, recent: 1, pid, ..Default::default() }
    }

    #[test]
    fn it_shows_for_a_while_and_stays_in_the_list() {
        let mut st = state();
        come(&mut st, note(1, "Mail", "Hello"));
        assert!(matches!(st.pill(), Pill::Note(_)) && st.wakes().is_some_and(|w| w <= Duration::from_secs(9)));
        assert_eq!(st.deck.tick(1_000_100), [], "not yet");
        assert_eq!(over(&mut st), [Effect::Note(Say::Close(1, false)), Effect::SaveNotes]);
        assert_eq!((st.pill(), st.deck.unseen(), st.deck.all.len()), (Pill::Idle, 1, 1));
        st.act(Act::Toggle);
        assert_eq!(st.tab, Tab::Notes, "that is what somebody wants to see");
        st.act(Act::Close);
        assert_eq!(st.deck.unseen(), 0);
        st.act(Act::Toggle);
        assert_eq!(st.tab, Tab::Todos);
    }
    #[test]
    fn a_low_battery_can_be_helped() {
        let mut st = state();
        let low = || Note { icon: "battery-caution".into(), ..note(1, "omarchy-action", "Battery is low") };
        come(&mut st, low());
        assert!(st.deck.front().unwrap().buttons.is_empty() && low().warns(), "there is no such mode");
        (st.power.modes, st.power.mode) = (vec![SAVER.into(), "balanced".into()], "balanced".into());
        st.desk.full = true;
        let key = come(&mut st, Note { live: Some(2), at: 2_000_000, ..low() });
        assert!(matches!(st.pill(), Pill::Note(_)), "also over a film");
        assert_eq!(st.act(Act::NotePress(key, 0))[0], Effect::Devices(Ask::Mode(SAVER.into())));
        assert_eq!(st.power.mode, SAVER);
    }
    #[test]
    fn a_warning_waits_until_it_is_seen() {
        let mut st = state();
        let key = come(&mut st, Note { urgency: 2, ..note(1, "x", "Battery") });
        come(&mut st, note(2, "Mail", "Hello"));
        assert_eq!(st.deck.front().unwrap().title, "Hello");
        over(&mut st);
        assert_eq!((st.deck.front().unwrap().key, st.deck.wakes()), (key, None));
        assert_eq!(st.act(Act::NoteAway(key)), [Effect::Note(Say::Close(1, true)), Effect::SaveNotes]);
        assert_eq!((st.deck.shown(), st.deck.all.len(), st.deck.unseen()), (0, 2, 1), "it is still in the list, as seen");
        st.act(Act::NoteAway(key));
        assert_eq!(st.deck.all.len(), 1, "and goes from there with a second one");
    }
    #[test]
    fn the_time_stands_still_under_the_pointer() {
        let mut st = state();
        come(&mut st, note(1, "Mail", "Hello"));
        st.hover(true);
        assert_eq!((st.deck.wakes(), over(&mut st).len()), (None, 2));
        come(&mut st, note(2, "Mail", "Again"));
        st.deck.up[0].left = Some(Duration::from_millis(100));
        st.hover(false);
        assert!(st.deck.wakes().unwrap() > Duration::from_secs(2));
    }
    #[test]
    fn a_change_takes_the_place_of_what_was_there() {
        let mut st = state();
        let key = come(&mut st, note(1, "Copy", "10 %"));
        assert_eq!(come(&mut st, note(1, "Copy", "20 %")), key);
        assert_eq!((st.deck.all.len(), st.deck.shown()), (1, 1));
        // A second tab says the same.
        let done = st.arrive(Note { at: 1_000_011, ..note(2, "Copy", "20 %") }, Face::default());
        assert!(done.contains(&Effect::Note(Say::Close(1, false))) && st.deck.all.len() == 1);
        // Later the same words are a second message.
        come(&mut st, note(9, "Copy", "20 %"));
        assert_eq!((st.deck.all.len(), st.deck.shown()), (2, 1), "one conversation, one place on the strip");
    }
    #[test]
    fn it_comes_back_after_a_new_start() {
        let mut st = state();
        let call = |id: Option<u32>| Note { live: id, urgency: 2, ..note(1, "x", "Battery") };
        // Kept from before, told by the plugin, and read from the cards: that is one.
        st.deck = Deck::new(vec![Note { key: 4, ..call(None) }]);
        st.deck.greeted = Some(Instant::now());
        st.arrive(call(Some(9)), Face::default());
        st.arrive(call(None), Face::default());
        assert_eq!((st.deck.all.len(), st.deck.shown(), st.deck.front().unwrap().live), (1, 1, Some(9)));
        // One that would only have been there for a moment is not shown twice.
        let quick = |id: Option<u32>| Note { live: id, ..note(2, "Mail", "Hello") };
        st.deck.all.push(Note { key: 5, ..quick(None) });
        st.arrive(quick(Some(3)), Face::default());
        assert_eq!((st.deck.all.len(), st.deck.shown()), (2, 1));
    }
    #[test]
    fn many_at_once_do_not_last_for_ever() {
        let mut st = state();
        for i in 0..40 {
            come(&mut st, note(i + 1, "Mail", &format!("Letter {i}")));
        }
        assert_eq!((st.deck.shown(), st.deck.all.len(), st.deck.unseen()), (WAITING + 1, 40, 34));
        for i in 0..40 {
            come(&mut st, note(i + 100, "Mail", &format!("Other {i}")));
        }
        st.deck.tick(1_000_100);
        assert_eq!(st.deck.all.len(), 60);
        assert_eq!(st.act(Act::NotesClear).last(), Some(&Effect::SaveNotes));
        assert_eq!((st.deck.shown(), st.deck.all.len(), st.deck.wakes()), (0, 0, None));
    }
    #[test]
    fn quiet_means_quiet() {
        let mut st = state();
        st.switches.quiet = true;
        come(&mut st, note(1, "Mail", "Hello"));
        assert_eq!((st.deck.shown(), st.deck.unseen()), (0, 1));
        st.arrive(note(2, "notify-send", "Gone"), Face::default());
        assert_eq!(st.deck.all.len(), 1, "nobody would look for it later");
        for n in [note(3, "omarchy-action", "Update"), Note { urgency: 2, ..note(4, "notify-send", "Hot") }, Note { code: "1234".into(), ..note(5, "Mail", "Code") }] {
            come(&mut st, n);
            assert!(st.deck.fresh(Instant::now()) && st.deck.shown() == 1);
            st.order(Order::DismissAll);
        }
        come(&mut st, Note { urgency: 2, ..note(6, "Chat", "Look at me") });
        assert_eq!(st.deck.shown(), 0, "anybody can say that they are important");
        // A film is no less quiet.
        (st.switches.quiet, st.desk.full) = (false, true);
        come(&mut st, note(7, "Mail", "Hello again"));
        assert!(st.deck.shown() == 0 && !st.above());
        come(&mut st, note(8, "omarchy-action", "Battery"));
        assert!(st.above() && st.isles() == [crate::state::Isle::Pill]);
    }
    #[test]
    fn a_click_does_what_the_sender_wants() {
        let mut st = state();
        st.desk.windows = vec![window("0x1", "foot", "sh", 10), window("0x2", "Slack", "general", 11), window("0x3", "google-chrome", "Inbox - Example - Google Chrome", 12)];
        let a = come(&mut st, Note { opens: true, ..note(1, "Slack", "Ann") });
        assert_eq!(st.act(Act::Note(a))[0], Effect::Note(Say::Invoke(1, "default".into())));
        assert_eq!(st.urgent("0x1"), [], "somebody else");
        assert!(matches!(&st.urgent("0x2")[..], [Effect::Desk(new, _)] if new.contains("0x2")));
        assert_eq!(st.urgent("0x2"), [], "only once");
        let a = come(&mut st, note(2, "slack", "Ben"));
        assert!(matches!(&st.act(Act::Note(a))[0], Effect::Desk(new, _) if new.contains("0x2")));
        let a = come(&mut st, Note { site: "www.example.com".into(), ..note(3, "Google Chrome", "News") });
        assert!(matches!(&st.act(Act::Note(a))[0], Effect::Desk(new, _) if new.contains("0x3")), "its tab");
        let a = come(&mut st, Note { site: "elsewhere.example".into(), ..note(4, "Google Chrome", "News") });
        assert_eq!(st.act(Act::Note(a))[0], Effect::Desk("hl.dsp.focus({ window = \"address:0x3\" })".into(), "focuswindow address:0x3".into()));
        st.desk.windows.clear();
        let a = come(&mut st, Note { site: "elsewhere.org".into(), ..note(5, "Google Chrome", "News") });
        assert_eq!(st.act(Act::Note(a))[0], Effect::Note(Say::Open("https://elsewhere.org/".into())));
        let a = come(&mut st, Note { exec: vec!["open".into()], opens: true, ..note(6, "omarchy-action", "Shot") });
        assert_eq!(st.act(Act::Note(a))[0], Effect::Note(Say::Exec(vec!["open".into()])));
        assert_eq!(st.deck.shown(), 0);
    }
    #[test]
    fn one_from_the_list_can_still_be_answered() {
        let mut st = state();
        let key = come(&mut st, Note { opens: true, ..note(1, "Chat", "Ann") });
        assert_eq!(over(&mut st)[0], Effect::Note(Say::Keep(1)));
        st.act(Act::Notes);
        assert_eq!(st.act(Act::Note(key))[0], Effect::Note(Say::Invoke(1, "default".into())));
        assert_eq!((st.open, st.deck.all[0].live), (None, None));
        // When the shell starts again, nobody listens.
        come(&mut st, Note { opens: true, ..note(2, "Chat", "Ben") });
        st.deck.alone();
        assert!(st.deck.all.iter().all(|n| !n.listens()));
    }
    #[test]
    fn the_shortcut_does_the_one_thing_there_is() {
        let mut st = state();
        assert_eq!(st.order(Order::Act), []);
        come(&mut st, note(1, "Nobody", "Hello"));
        assert_eq!(st.order(Order::Act)[0], Effect::Note(Say::Close(1, true)));
        let copy = Button { label: "Copy".into(), deed: Deed::Copy("1234".into()) };
        come(&mut st, Note { buttons: vec![copy.clone()], ..note(2, "Nobody", "Code") });
        assert_eq!(st.order(Order::Act)[0], Effect::Secret("1234".into()));
        let go = Button { label: "Go".into(), deed: Deed::Run(vec!["go".into()]) };
        come(&mut st, Note { exec: vec!["go".into()], buttons: vec![go], ..note(8, "omarchy-action", "Go") });
        assert_eq!(st.order(Order::Act)[0], Effect::Note(Say::Exec(vec!["go".into()])));
        come(&mut st, Note { buttons: vec![copy.clone(), copy], ..note(3, "Nobody", "Choose") });
        st.order(Order::Act);
        assert_eq!((st.open, st.tab, st.deck.pick), (Some(Panel::Home), Tab::Notes, Some(0)));
        st.order(Order::Keyboard);
        assert_eq!(st.open, None);
        come(&mut st, note(4, "Nobody", "Update ready"));
        assert_eq!(st.order(Order::DismissLike("nothing".into())), []);
        st.order(Order::DismissLike("Update".into()));
        assert!(!st.deck.front().is_some_and(|n| n.title.contains("Update")));
    }
    #[test]
    fn one_that_was_taken_back() {
        let mut st = state();
        come(&mut st, Note { urgency: 2, ..note(1, "x", "Call") });
        assert!(st.taken_back(1).contains(&Effect::SaveNotes));
        assert_eq!((st.deck.shown(), st.taken_back(77).len()), (0, 0));
        come(&mut st, note(2, "x", "Short"));
        st.taken_back(2);
        assert_eq!(st.deck.shown(), 1, "there is still time to read it");
    }
    #[test]
    fn whose_window_is_that() {
        let w = |class: &str, title: &str| window("0x1", class, title, 0);
        for (class, who, yes) in [
            ("Slack", "Slack", true),
            ("slackline", "Slack", false),
            ("org.telegram.desktop", "Telegram Desktop", true),
            ("chrome-chat.example.com__-Default", "chat.example.com", true),
            ("chrome-app.slack.com__-Default", "Slack", true),
            ("vim", "vi", false),
            ("google-chrome", "Google Chrome", true),
        ] {
            assert_eq!(shows(&w(class, ""), who), yes, "{class} {who}");
        }
        assert!(tab(&w("firefox", "Example news — Mozilla Firefox"), "www.example.com"));
        assert!(!tab(&w("google-chrome", "Something - Google Chrome"), "www.google.com"), "every window of it says that");
        assert!(!tab(&w("code", "example - Code"), "example.com"), "that is the name of a file");
    }
}
