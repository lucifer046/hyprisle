//! What comes out of the middle for a few seconds, because something has just happened: what is news and what is not, and how it is
//! drawn. Like the rest of the state it touches nothing itself.
use crate::draw::paint::Fonts;
use crate::draw::rect;
use crate::draw::signs::{self, Cell, Sign};
use crate::draw::ui::{Flow, Kind, Ui};
use crate::logic::date::{clock, countdown, minutes};
use crate::logic::i18n::{self, tr};
use crate::panels::strip;
use crate::panels::views::{self, unit, PILL_H};
use crate::sources::desk::Cover;
use crate::sources::devices::{Battery, Bluetooth, Net, Power};
use crate::sources::volume::Sound;
use crate::state::{Act, Level, Panel, Slide, State, Timer, Track};
use std::time::{Duration, Instant};

/// How long one of them stays.
const STAY: Duration = Duration::from_secs(3);
/// That something was copied is said in passing.
const BRIEF: Duration = Duration::from_secs(1);
/// The end of a timer is counted down from here.
const LAST: Duration = Duration::from_secs(10);
/// On the way from one antenna to the next a network is gone for a moment. Only after this time it is really lost.
const LOST: Duration = Duration::from_secs(3);
/// A recording that is older than this was there before us.
const FRESH: Duration = Duration::from_secs(5);
/// So many seconds before something in the calendar it is announced.
const AHEAD: [i64; 2] = [600, 60];
pub const STOP: &[&str] = &["omarchy-capture-screenrecording", "--stop-recording"];

#[derive(Clone, Debug, PartialEq)]
pub enum Moment {
    Song,
    /// What it is called, and where it is on the bus.
    Headphones(String, String),
    Charger,
    Timer,
    Recording,
    /// The language before, and the one now.
    Keyboard(String, String),
    /// When it starts, and what it is.
    Calendar(i64, String),
    Joined(String),
    Lost(String),
    Copied,
}
impl Moment {
    /// What it is called in the settings.
    fn name(&self) -> &'static str {
        match self {
            Moment::Song => "song",
            Moment::Headphones(..) => "headphones",
            Moment::Charger => "charger",
            Moment::Timer => "timer",
            Moment::Recording => "recording",
            Moment::Keyboard(..) => "keyboard",
            Moment::Calendar(..) => "calendar",
            Moment::Joined(_) | Moment::Lost(_) => "wifi",
            Moment::Copied => "copied",
        }
    }
    /// Nobody has just asked for it, so it can wait for a better time.
    fn idle(&self) -> bool {
        matches!(self, Moment::Song | Moment::Calendar(..) | Moment::Joined(_) | Moment::Lost(_) | Moment::Copied)
    }
    /// Tells one view from another.
    pub fn key(&self) -> String {
        match self {
            Moment::Headphones(name, _) => format!("headphones {name}"),
            Moment::Keyboard(_, to) => format!("keyboard {to}"),
            Moment::Calendar(at, _) => format!("calendar {at}"),
            Moment::Joined(name) => format!("joined {name}"),
            Moment::Lost(name) => format!("lost {name}"),
            m => m.name().into(),
        }
    }
    /// Where a click leads.
    fn leads(&self) -> Act {
        match self {
            Moment::Headphones(..) => Act::Open(Panel::Bluetooth),
            Moment::Charger => Act::Open(Panel::Battery),
            Moment::Joined(_) | Moment::Lost(_) => Act::Open(Panel::Wifi),
            Moment::Copied => Act::Open(Panel::Clips),
            _ => Act::Toggle,
        }
    }
}

/// What has just happened, and what is needed to tell news from what was there before.
#[derive(Default)]
pub struct News {
    shown: Option<(Moment, Instant, Instant)>,
    /// The song that played last.
    song: String,
    /// The network that has gone, and when that is certain.
    lost: Option<(String, Instant)>,
    /// What is copied until then comes from us.
    own: Option<Instant>,
    /// Since when the screen is recorded.
    pub recording: Option<Instant>,
}

impl News {
    /// Something else has the middle now.
    pub fn hush(&mut self) {
        self.shown = None;
    }
}
impl State {
    /// A film or a game covers the screen, and somebody wants to have it quiet then.
    fn film(&self) -> bool {
        self.cfg.film_quiet && (self.desk.full || self.desk.cover == Cover::Full)
    }
    fn tell(&mut self, m: Moment) {
        let now = Instant::now();
        // What is there already goes on, and this is not kept for later.
        let busy = self.open.is_some() || self.deck.front().is_some() || self.toast.as_ref().is_some_and(|t| now < t.until);
        if !self.cfg.tells(m.name()) || busy || self.film() || self.switches.quiet && m.idle() {
            return;
        }
        let stays = if m == Moment::Copied { BRIEF } else { STAY };
        self.news.shown = Some((m, now, now + stays));
    }
    /// What there is to say right now.
    pub fn moment(&self) -> Option<Moment> {
        if self.open.is_some() {
            return None;
        }
        let told = self.news.shown.as_ref().filter(|s| Instant::now() < s.2);
        match (told, self.ending()) {
            (Some(s), Some(from)) if s.1 < from => Some(Moment::Timer),
            (Some(s), _) => Some(s.0.clone()),
            (None, end) => end.map(|_| Moment::Timer),
        }
    }
    /// Since when a timer is in its last seconds.
    fn ending(&self) -> Option<Instant> {
        let t = self.timer.as_ref().filter(|t| !t.counts_up() && t.paused.is_none())?;
        // As it is shown, in full seconds.
        let last = t.left().as_secs_f32().ceil() <= LAST.as_secs_f32();
        (last && self.cfg.tells("timer") && !self.film()).then(|| t.ends.checked_sub(LAST)).flatten()
    }
    /// Since when the screen is recorded, if that is to be seen in the middle.
    pub fn records(&self) -> Option<Instant> {
        self.news.recording.filter(|_| self.cfg.tells("recording"))
    }
    /// Somebody records the screen, or shares it.
    pub fn recorded(&self) -> bool {
        self.desk.cast || self.news.recording.is_some()
    }
    /// When one of them goes, or is certain.
    pub fn news_next(&self) -> [Option<Instant>; 2] {
        [self.news.shown.as_ref().map(|s| s.2), self.news.lost.as_ref().map(|l| l.1)]
    }

    // ---- what is news ----

    /// Another song. The same one after a pause is none, and neither is what played before we came.
    pub fn song_news(&mut self, t: Option<&Track>) {
        let Some(t) = t.filter(|t| !t.title.is_empty() && (t.playing || self.news.song.is_empty())) else { return };
        let name = format!("{}\n{}", t.title, t.artist);
        // Some players know who plays it only a little later.
        let same = self.news.song.split('\n').next() == Some(t.title.as_str());
        let before = std::mem::replace(&mut self.news.song, name);
        if !before.is_empty() && !same && self.cfg.music {
            self.tell(Moment::Song);
        }
    }
    pub fn bluetooth_told(&mut self, new: Bluetooth) {
        let old = std::mem::replace(&mut self.bluetooth, new);
        if old.on.is_none() {
            return;
        }
        let was = |path: &str| old.devices.iter().any(|d| d.path == path && d.connected);
        let fresh = self.bluetooth.devices.iter().find(|d| d.connected && d.kind.contains("audio") && !was(&d.path)).map(|d| (d.name.clone(), d.path.clone()));
        if let Some((name, path)) = fresh {
            self.tell(Moment::Headphones(name, path));
        }
        // Gone again before it was read.
        if let Some((Moment::Headphones(_, path), ..)) = &self.news.shown {
            if !self.bluetooth.devices.iter().any(|d| d.path == *path && d.connected) {
                self.news.hush();
            }
        }
    }
    pub fn power_told(&mut self, new: Power) {
        let old = std::mem::replace(&mut self.power, new);
        match (old.battery.map(|b| b.plugged), self.power.battery.as_ref().map(|b| b.plugged)) {
            (Some(false), Some(true)) => self.tell(Moment::Charger),
            (_, Some(false)) if matches!(self.news.shown, Some((Moment::Charger, ..))) => self.news.hush(),
            _ => {}
        }
    }
    /// `changed`: the volume of the output that is used.
    pub fn sound_told(&mut self, new: Sound, changed: bool) {
        // While it is dragged the slider knows better than the sound server, which is a little behind.
        let own = self.sliding.is_some_and(|s| s.0 == Slide::Volume);
        let old = std::mem::replace(&mut self.sound, new);
        if own {
            (self.sound.volume, self.sound.muted) = (old.volume, old.muted);
        } else if changed && self.cfg.volume && self.open.is_none() {
            self.show_level(Level::Volume { value: self.sound.volume, muted: self.sound.muted });
        }
        // Another microphone is not one that was switched.
        let same = !old.input.is_empty() && old.input == self.sound.input;
        if same && old.deaf != self.sound.deaf && self.cfg.tells("microphone") && self.open.is_none() {
            self.show_level(Level::Mic { deaf: self.sound.deaf });
        }
    }
    pub fn net_told(&mut self, new: Net) {
        let old = std::mem::replace(&mut self.net, new);
        if old.radio.is_none() {
            return;
        }
        match (old.wifi.map(|w| w.0), self.net.wifi.as_ref().map(|w| w.0.clone())) {
            (Some(was), None) => self.news.lost = Some((was, Instant::now() + LOST)),
            (was, Some(name)) => {
                let back = self.news.lost.take().is_some_and(|l| l.0 == name);
                if was.as_ref() != Some(&name) && !back {
                    self.tell(Moment::Joined(name));
                }
            }
            _ => {}
        }
    }
    pub fn keyboard_news(&mut self, new: Option<&String>) {
        if let (Some(old), Some(new)) = (&self.desk.keyboard, new) {
            if old != new {
                self.tell(Moment::Keyboard(old.clone(), new.clone()));
            }
        }
    }
    /// The screen is recorded for so long already, or not any more.
    pub fn recording_told(&mut self, since: Option<Duration>) {
        let now = Instant::now();
        self.news.recording = since.map(|s| now.checked_sub(s).unwrap_or(now));
        match since {
            Some(s) if s < FRESH => self.tell(Moment::Recording),
            None if matches!(self.news.shown, Some((Moment::Recording, ..))) => self.news.hush(),
            _ => {}
        }
    }
    /// For the pictures, without waiting.
    pub fn show_lost(&mut self, name: &str) {
        self.tell(Moment::Lost(name.into()));
    }
    /// Something was copied. If it came out of our own list, everybody knows.
    pub fn copied(&mut self) {
        if self.news.own.take().is_none_or(|t| Instant::now() > t) {
            self.tell(Moment::Copied);
        }
    }
    pub fn copies_itself(&mut self) {
        self.news.own = Some(Instant::now() + Duration::from_secs(2));
    }
    /// It was `before`, and now it is later: what comes in the calendar, and a network that did not come back.
    pub fn time_news(&mut self, before: i64) {
        if self.cfg.events {
            let due = |e: &&crate::logic::store::OwnEvent| minutes(e.start) != 0 && e.start > self.now && AHEAD.iter().any(|a| (before + 1..=self.now).contains(&(e.start - a)));
            if let Some((at, title)) = self.own.iter().filter(due).min_by_key(|e| e.start).map(|e| (e.start, e.title.clone())) {
                self.tell(Moment::Calendar(at, title));
            }
        }
        if let Some((name, _)) = self.news.lost.take_if(|l| Instant::now() >= l.1) {
            // Whoever switches it off knows that.
            if self.net.wifi.is_none() && self.net.radio == Some(true) {
                self.tell(Moment::Lost(name));
            }
        }
    }
}

// ---------- the view ----------

/// The microphone is not one of them, because it answers a key like the volume and comes before everything else. It looks like one.
pub enum What<'a> {
    Moment(&'a Moment),
    Mic { deaf: bool },
}
pub fn size(st: &State, fonts: &Fonts, what: &What) -> (f32, f32) {
    let h = (2.07 * unit(st)).round();
    let mut f = Flow { ui: None, fonts, x: 0.0, h };
    lay(&mut f, st, what);
    (f.x.ceil(), h)
}
pub fn draw(ui: &mut Ui, what: &What) {
    let (st, fonts, a) = (ui.st, ui.p.fonts, ui.p.area());
    ui.spot(
        a,
        None,
        match what {
            What::Moment(m) => m.leads(),
            What::Mic { .. } => Act::Open(Panel::Sound),
        },
    );
    lay(&mut Flow { ui: Some(ui), fonts, x: 0.0, h: a.h }, st, what);
}
/// Everything is measured in pills, so it grows and shrinks as one.
struct Row<'f, 'u, 'a, 'p> {
    f: &'f mut Flow<'u, 'a, 'p>,
    st: &'f State,
    u: f32,
}
impl Row<'_, '_, '_, '_> {
    fn gap(&mut self, n: f32) {
        self.f.gap(n * self.u);
    }
    /// A sign on a soft ground of its colour.
    fn sign(&mut self, s: Sign, col: crate::draw::color::Color) {
        let u = self.u;
        self.f.add(1.27 * u, |ui, r| {
            let r = r.center(1.27 * u, 1.27 * u);
            ui.p.fill(r, r.h * 0.32, col.alpha(0.18));
            ui.sign(s, r, 0.72 * u, col);
        });
    }
    /// What it is, and something about it below.
    fn words(&mut self, title: &str, sub: &str) {
        let (u, c) = (self.u, self.st.pal);
        let (large, small) = (0.47 * u, 0.41 * u);
        let w = self.f.wide(title, large, 600).max(self.f.wide(sub, small, 400)).clamp(2.6 * u, 7.0 * u);
        self.f.add(w, |ui, r| {
            let top = r.cy() - 0.68 * u;
            ui.text(title, rect(r.x, top, r.w, 0.7 * u), large, 600, c.text);
            ui.text(sub, rect(r.x, top + 0.7 * u, r.w, 0.62 * u), small, 400, c.dim);
        });
    }
    fn large(&mut self, s: &str, col: crate::draw::color::Color) {
        let w = self.f.wide(s, 0.8 * self.u, 600);
        let size = 0.8 * self.u;
        self.f.add(w, |ui, r| ui.text(s, r, size, 600, col));
    }
}
fn lay(f: &mut Flow, st: &State, what: &What) {
    let (c, u) = (st.pal, unit(st));
    let mut r = Row { f, st, u };
    r.gap(0.6);
    let m = match what {
        What::Mic { deaf } => {
            r.sign(if *deaf { Sign::MicOff } else { Sign::Mic }, if *deaf { c.bad } else { c.good });
            r.gap(0.43);
            r.words(tr("Microphone"), if *deaf { tr("Muted") } else { tr("On") });
            return r.gap(0.8);
        }
        What::Moment(m) => *m,
    };
    match m {
        Moment::Song => {
            let Some(t) = &st.track else { return };
            r.f.add(1.4 * u, |ui, q| views::cover(ui, q.center(1.4 * u, 1.4 * u), 0.33 * u));
            r.gap(0.43);
            r.words(&t.title, if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist });
            r.gap(0.6);
            r.f.add(u, |ui, q| ui.out.wave = Some((q.center(u, 0.72 * u), st.music_color())));
        }
        Moment::Headphones(name, path) => {
            let charge = st.bluetooth.devices.iter().find(|d| d.path == *path).and_then(|d| d.battery);
            let kind = st.bluetooth.devices.iter().find(|d| d.path == *path).map_or(Sign::Headphones, |d| strip::device_sign(&d.kind));
            match charge {
                Some(n) => r.f.add(1.4 * u, |ui, q| {
                    let col = if n <= 20 { c.bad } else { c.good };
                    ui.p.ring(q.cx(), q.cy(), 0.64 * u, 0.11 * u, n as f32 / 100.0, col, c.track);
                    ui.sign(kind, q, 0.6 * u, c.text);
                }),
                None => r.sign(kind, c.accent),
            }
            r.gap(0.43);
            r.words(name, tr("Connected"));
            if let Some(n) = charge {
                r.gap(0.5);
                r.large(&i18n::percent(n as i32), c.text);
            }
        }
        Moment::Charger => {
            let Some(b) = &st.power.battery else { return };
            charge(&mut r, b);
        }
        Moment::Timer => {
            let Some(t) = &st.timer else { return };
            last(&mut r, t);
        }
        Moment::Recording => {
            r.f.add(0.7 * u, |ui, q| dot(ui, q, u));
            r.gap(0.3);
            let title = tr("Recording");
            let w = r.f.wide(title, 0.47 * u, 600);
            r.f.add(w, |ui, q| ui.text(title, q, 0.47 * u, 600, c.text));
            r.gap(0.7);
            let w = r.f.wide(tr("Stop"), 13.0, 600) + 26.0;
            r.f.add(w, |ui, q| ui.button(q.center(w, 28.0), None, tr("Stop"), Kind::Primary, Act::Run(STOP)));
            return r.gap(0.55);
        }
        Moment::Keyboard(from, to) => {
            r.sign(Sign::Keyboard, c.accent);
            r.gap(0.5);
            r.large(from, c.faint);
            r.gap(0.25);
            r.f.add(0.6 * u, |ui, q| ui.icon(Sign::ArrowRight, q, 0.5 * u, c.dim));
            r.gap(0.25);
            r.large(to, c.text);
        }
        Moment::Calendar(at, title) => {
            let min = (at - st.now + 59).div_euclid(60).max(0);
            r.sign(Sign::Calendar, c.accent);
            r.gap(0.43);
            r.words(title, &clock(minutes(*at), st.cfg.h24));
            r.gap(0.6);
            r.large(&if min > 0 { format!("{min} {}", tr("min")) } else { tr("now").into() }, c.accent);
        }
        Moment::Joined(name) => {
            let bars = st.net.wifi.as_ref().map_or(4, |w| w.1 as u32);
            r.sign(Sign::Wifi(bars), c.accent);
            r.gap(0.43);
            r.words(name, tr("Connected"));
        }
        Moment::Lost(name) => {
            r.sign(Sign::WifiOff, c.bad);
            r.gap(0.43);
            r.words(name, tr("Not connected"));
        }
        Moment::Copied => {
            r.sign(Sign::Check, c.good);
            r.gap(0.43);
            let (s, size) = (tr("Copied"), 0.47 * u);
            let w = r.f.wide(s, size, 600);
            r.f.add(w, |ui, q| ui.text(s, q, size, 600, c.text));
        }
    }
    r.gap(0.8);
}
fn charge(r: &mut Row, b: &Battery) {
    let (u, set, c) = (r.u, r.st.cfg.battery_signs(), r.st.pal);
    let cell = Cell { full: b.percent as f32 / 100.0, plugged: true, number: false };
    let w = signs::battery_wide(set, 1.25 * u);
    r.f.add(w, |ui, q| signs::battery(ui.p, &c, set, cell, q, 1.25 * u, c.good));
    r.gap(0.45);
    r.large(&i18n::percent(b.percent as i32), c.text);
    if b.charging {
        r.gap(0.35);
        r.f.text(tr("Charging"), 0.43 * u, 400, c.dim);
    }
}
fn last(r: &mut Row, t: &Timer) {
    let (u, c) = (r.u, r.st.pal);
    let left = t.left().as_secs_f32().ceil();
    r.f.add(1.5 * u, |ui, q| {
        ui.p.ring(q.cx(), q.cy(), 0.7 * u, 0.13 * u, left / LAST.as_secs_f32(), c.accent, c.track);
        ui.center(&format!("{left:.0}"), q, 0.72 * u, 600, c.text);
    });
    r.gap(0.43);
    r.words(views::kind(t), &i18n::exact(t.total));
}
fn dot(ui: &Ui, q: crate::draw::Rect, u: f32) {
    ui.p.circle(q.cx(), q.cy(), 0.3 * u, ui.c.bad.alpha(0.28));
    ui.p.circle(q.cx(), q.cy(), 0.19 * u, ui.c.bad);
}
/// While the screen is recorded: an ordinary pill with the time.
pub fn recording(f: &mut Flow, st: &State, since: Instant) {
    let c = st.pal;
    let time = countdown(since.elapsed().as_secs() as i64);
    f.gap(8.0);
    f.add(18.0, |ui, r| dot(ui, r, PILL_H));
    f.gap(7.0);
    f.sized(&time, &time.replace(|c: char| c.is_ascii_digit(), "0"), 13.0, 600, c.text);
    f.gap(8.0);
    f.text(tr("Recording"), 12.0, 400, c.dim);
    f.gap(7.0);
    f.add(24.0, |ui, r| {
        let b = r.center(24.0, 24.0);
        ui.p.fill(b.center(9.0, 9.0), 2.2, c.text);
        ui.spot(b, Some(12.0), Act::Run(STOP));
    });
    f.gap(5.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::MOMENTS;
    use crate::logic::store::OwnEvent;
    use crate::sources::devices::Device;
    use crate::sources::notes::{Face, Note};
    use crate::state::tests::{song, state};
    use crate::state::{Pill, Toast};

    fn headset(connected: bool) -> Bluetooth {
        Bluetooth { on: Some(true), devices: vec![Device { path: "/a".into(), name: "Buds".into(), kind: "audio-headset".into(), connected, battery: None }] }
    }
    fn mains(plugged: bool) -> Power {
        Power { battery: Some(Battery { percent: 50, plugged, charging: plugged, minutes: None }), ..Default::default() }
    }
    fn wifi(name: Option<&str>) -> Net {
        Net { radio: Some(true), wifi: name.map(|n| (n.into(), 3)), wired: false }
    }
    fn mic(deaf: bool) -> Sound {
        Sound { input: "m".into(), deaf, ..Default::default() }
    }
    fn titled(title: &str, playing: bool) -> Option<Track> {
        Some(Track { title: title.into(), ..song(playing) })
    }
    #[test]
    fn what_was_there_before_us_is_no_news() {
        let mut st = state();
        st.play(Some(song(true)));
        st.bluetooth_told(headset(true));
        st.power_told(mains(true));
        st.net_told(wifi(Some("Lighthouse")));
        st.sound_told(mic(true), false);
        st.keyboard_news(Some(&"DE".to_string()));
        st.recording_told(Some(Duration::from_secs(60)));
        assert!(st.moment().is_none() && st.level.is_none(), "{:?}", st.moment());
        assert!(matches!(st.pill(), Pill::Recording(_)), "but it is recorded");
    }
    #[test]
    fn what_has_just_happened_is() {
        let mut st = state();
        st.play(titled("One", true));
        st.play(titled("One", false));
        st.play(titled("One", true));
        assert_eq!(st.moment(), None, "the same one after a pause");
        st.play(titled("Two", true));
        assert_eq!(st.moment(), Some(Moment::Song));
        st.news.hush();
        st.play(Some(Track { artist: "Ann".into(), ..titled("Two", true).unwrap() }));
        assert_eq!(st.moment(), None, "only now it is known who plays it");

        st.bluetooth_told(headset(false));
        st.bluetooth_told(headset(true));
        assert_eq!(st.moment(), Some(Moment::Headphones("Buds".into(), "/a".into())));
        st.bluetooth_told(headset(false));
        assert_eq!(st.moment(), None, "gone again");
        st.power_told(mains(false));
        st.power_told(mains(true));
        assert_eq!(st.moment(), Some(Moment::Charger));
        st.power_told(mains(false));
        assert_eq!(st.moment(), None);

        st.desk.keyboard = Some("EN".into());
        st.keyboard_news(Some(&"DE".to_string()));
        assert_eq!(st.moment(), Some(Moment::Keyboard("EN".into(), "DE".into())));
        st.copied();
        assert_eq!(st.moment(), Some(Moment::Copied), "the newer one takes its place");
        st.news.hush();
        st.copies_itself();
        st.copied();
        assert_eq!(st.moment(), None, "pasted from our own list");
    }
    #[test]
    fn a_network_that_is_gone_for_a_moment_is_not_lost() {
        let mut st = state();
        st.net_told(wifi(Some("A")));
        st.net_told(wifi(None));
        assert!(st.wakes().is_some_and(|w| w <= LOST + Duration::from_millis(5)));
        st.net_told(wifi(Some("A")));
        assert_eq!((st.moment(), st.news_next()), (None, [None, None]));
        st.net_told(wifi(Some("B")));
        assert_eq!(st.moment(), Some(Moment::Joined("B".into())));
        st.news.hush();
        for (radio, told) in [(Some(false), None), (Some(true), Some(Moment::Lost("B".into())))] {
            st.net = wifi(Some("B"));
            st.net_told(Net { radio, ..wifi(None) });
            st.news.lost.as_mut().unwrap().1 = Instant::now();
            st.time_news(st.now);
            assert_eq!(st.moment(), told, "whoever switches it off knows that");
        }
    }
    #[test]
    fn the_microphone_answers_like_the_volume() {
        let mut st = state();
        st.sound_told(mic(false), false);
        st.arrive(Note { live: Some(1), title: "Ann".into(), ..Default::default() }, Face::default());
        st.desk.full = true;
        st.sound_told(mic(true), false);
        assert_eq!(st.pill(), Pill::Level(Level::Mic { deaf: true }), "over a notification and over a film");
        assert!(st.hangs() && st.above());
        st.level = None;
        st.sound_told(Sound { input: "other".into(), ..mic(false) }, false);
        assert!(st.level.is_none(), "another microphone was not switched");
        st.cfg.moments.retain(|m| m != "microphone");
        st.sound_told(Sound { input: "other".into(), ..mic(true) }, false);
        assert!(st.level.is_none() && !st.level_told(Level::Mic { deaf: true }), "then Omarchy shows it");
    }
    #[test]
    fn the_calendar_speaks_twice() {
        let mut st = state();
        let start = st.now + 1200;
        st.own = vec![OwnEvent { title: "Lunch".into(), start }];
        for (left, told) in [(900, false), (600, true), (540, false), (60, true), (0, false)] {
            st.news.hush();
            st.tick(start - left);
            assert_eq!(st.moment().is_some(), told, "{left}");
        }
        // The computer has slept over it.
        (st.now, st.news.shown) = (start - 900, None);
        st.tick(start + 300);
        assert_eq!(st.moment(), None);
    }
    #[test]
    fn a_timer_counts_its_last_seconds() {
        let mut st = state();
        st.timer = Some(Timer::new(60, false));
        assert_eq!(st.pill(), Pill::Timer);
        st.timer.as_mut().unwrap().ends = Instant::now() + Duration::from_millis(9500);
        assert_eq!(st.pill(), Pill::Moment(Moment::Timer));
        assert!(st.wakes().is_some_and(|w| w < Duration::from_secs(1)));
        // What happens meanwhile is newer.
        st.tell(Moment::Copied);
        assert_eq!(st.moment(), Some(Moment::Copied));
        st.news.hush();
        st.timer.as_mut().unwrap().paused = Some(Duration::from_secs(5));
        assert_eq!(st.pill(), Pill::Timer);
    }
    #[test]
    fn a_recording_goes_on_as_a_pill() {
        let mut st = state();
        st.timer = Some(Timer::new(600, false));
        st.recording_told(Some(Duration::ZERO));
        assert_eq!(st.pill(), Pill::Moment(Moment::Recording));
        st.news.hush();
        assert!(matches!(st.pill(), Pill::Recording(_)) && !st.hangs());
        assert!(st.wakes().is_some_and(|w| w <= Duration::from_millis(1002)));
        st.cfg.moments.clear();
        assert_eq!(st.pill(), Pill::Timer);
        st.recording_told(None);
        assert!(st.news.recording.is_none());
    }
    #[test]
    fn they_keep_to_themselves_at_the_wrong_time() {
        type Make = fn(&mut State);
        let busy: [(&str, Make); 5] = [
            ("a panel", |st| st.open = Some(Panel::Quick)),
            ("a notification", |st| drop(st.arrive(Note { live: Some(1), title: "Ann".into(), ..Default::default() }, Face::default()))),
            ("a timer that ended", |st| st.toast = Some(Toast { title: "Over".into(), body: String::new(), until: Instant::now() + Duration::from_secs(60) })),
            ("a film", |st| st.desk.full = true),
            ("the settings", |st| st.cfg.moments.clear()),
        ];
        for (name, make) in busy {
            let mut st = state();
            make(&mut st);
            st.tell(Moment::Charger);
            assert!(st.news.shown.is_none(), "{name}");
        }
        let mut st = state();
        st.switches.quiet = true;
        st.tell(Moment::Song);
        assert!(st.moment().is_none());
        st.tell(Moment::Charger);
        assert!(st.moment().is_some(), "somebody has just done that");
        st.act(Act::Open(Panel::Quick));
        st.act(Act::Close);
        assert!(st.moment().is_none(), "it does not come back after a panel");
        // And one that arrives takes its place.
        st.tell(Moment::Charger);
        st.switches.quiet = false;
        st.arrive(Note { live: Some(1), title: "Ann".into(), ..Default::default() }, Face::default());
        assert!(matches!(st.pill(), Pill::Note(_)) && st.news.shown.is_none());
    }
    #[test]
    fn each_has_a_switch_and_fits() {
        let all = [
            Moment::Song,
            Moment::Headphones("A name that is much longer than anybody would ever want to read".into(), "/a".into()),
            Moment::Charger,
            Moment::Timer,
            Moment::Recording,
            Moment::Keyboard("EN".into(), "DE".into()),
            Moment::Calendar(0, "Lunch".into()),
            Moment::Joined("Lighthouse".into()),
            Moment::Lost("Lighthouse".into()),
            Moment::Copied,
        ];
        assert!(MOMENTS.iter().all(|n| *n == "microphone" || all.iter().any(|m| m.name() == *n)) && all.iter().all(|m| MOMENTS.contains(&m.name())));
        let fonts = Fonts::new("");
        let mut st = state();
        (st.track, st.timer, st.power) = (Some(song(true)), Some(Timer::new(10, false)), mains(true));
        for wide in [1024.0, 1440.0, 2560.0] {
            st.wide = wide;
            for what in all.iter().map(What::Moment).chain([What::Mic { deaf: true }, What::Mic { deaf: false }]) {
                let (w, h) = size(&st, &fonts, &what);
                assert!(w > 2.0 * h && w < 0.4 * wide && h < views::bowl_size(&st).1, "{w} {h} on {wide}");
            }
        }
    }
}
