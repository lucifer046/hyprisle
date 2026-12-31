//! The settings: pages at the left, rows at the right. Every change applies at once.
use crate::draw::ui::{g, Kind, List, Ui};
use crate::draw::{rect, Rect};
use crate::logic::i18n::{english, percent, tr, weekday_alone};
use crate::logic::release::{Note, Release, Version};
use crate::logic::search::mentions;
use crate::sources::update::{repo, Ask, Told};
use crate::state::{Act, Effect, Field, Isle, Slide, State};
use toml::Value;

const W: f32 = 780.0;
const H: f32 = 560.0;
const NAV: f32 = 204.0;
const PAD: f32 = 16.0;
const RADIUS: f32 = 14.0;
/// The clearest and the most solid glass.
pub const GLASS: (f32, f32) = (0.3, 0.95);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    General,
    Look,
    Strip,
    Pill,
    Omarchy,
    About,
}
impl Page {
    pub const ALL: [Page; 6] = [Page::General, Page::Look, Page::Strip, Page::Pill, Page::Omarchy, Page::About];
    fn face(self) -> (char, &'static str) {
        match self {
            Page::General => (g::SETTINGS, tr("General")),
            Page::Look => (g::THEME, tr("Appearance")),
            Page::Strip => (g::STRIP, tr("Strip")),
            Page::Pill => (g::PILL, tr("Middle pill")),
            Page::Omarchy => (g::SWAP, tr("In place of Omarchy")),
            Page::About => (g::INFO, tr("About and updates")),
        }
    }
    pub fn beside(self, by: i64) -> Page {
        let at = Page::ALL.iter().position(|p| *p == self).unwrap_or(0) as i64;
        Page::ALL[(at + by).rem_euclid(Page::ALL.len() as i64) as usize]
    }
}

/// How far looking for a new version, and bringing it here, has got.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Looked,
    Silence,
    Fetching(f32),
    Failed(String),
    Ready,
}
#[derive(Clone, Debug, Default)]
pub struct Update {
    pub stage: Stage,
    pub release: Option<Release>,
    /// Why this copy cannot do it by itself.
    pub trouble: Option<&'static str>,
    /// Somebody has asked for it, and waits.
    pub wanted: bool,
}
impl Update {
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Looking | Stage::Fetching(_) | Stage::Ready)
    }
}

impl State {
    /// The settings as they are in the file: there the space above the strip may be left to Hyprland.
    fn chosen(&self) -> crate::config::Config {
        let mut c = self.cfg.clone();
        if self.follow {
            c.margin = -1;
        }
        c
    }
    pub fn set(&mut self, key: &'static str, value: Value) -> Vec<Effect> {
        let Some(mut new) = self.chosen().with(key, &value) else { return vec![] };
        self.follow = new.margin < 0;
        if self.follow {
            // How much that is comes from outside.
            new.margin = self.cfg.margin;
        }
        self.cfg = new;
        vec![Effect::Set(key, value)]
    }
    /// All of them as they were in the beginning, after a question.
    pub fn reset_settings(&mut self) -> Vec<Effect> {
        if !std::mem::replace(&mut self.sure, true) {
            return vec![];
        }
        self.sure = false;
        let all = self.chosen().changes(&Default::default());
        all.into_iter().flat_map(|(k, v)| self.set(k, v)).collect()
    }
    /// Look for a new version, or bring the one that was found.
    pub fn update(&mut self) -> Vec<Effect> {
        if self.update.busy() || self.update.trouble.is_some() {
            return vec![];
        }
        // What went wrong may have been put right there since, so it is read anew.
        let failed = matches!(self.update.stage, Stage::Failed(_));
        self.update.wanted |= failed;
        let ask = match self.update.newer().filter(|_| !failed) {
            Some(r) => {
                let r = r.clone();
                (self.update.stage, self.update.wanted) = (Stage::Fetching(0.0), true);
                Ask::Install(r)
            }
            None => {
                self.update.stage = Stage::Looking;
                Ask::Look
            }
        };
        vec![Effect::Update(ask)]
    }
    /// `again`: this version was here and did not stay up.
    pub fn update_told(&mut self, told: Told, again: impl FnOnce(Version) -> bool) -> Vec<Effect> {
        let u = &mut self.update;
        match told {
            Told::Looking => u.stage = Stage::Looking,
            Told::Silence => (u.stage, u.wanted) = (Stage::Silence, false),
            Told::Fetching(v) => u.stage = Stage::Fetching(v),
            Told::Failed(e) => (u.stage, u.wanted) = (Stage::Failed(e), false),
            Told::Ready => u.stage = Stage::Ready,
            Told::Found(r) => {
                (u.release, u.stage) = (r, Stage::Looked);
                let Some(v) = u.newer().map(|r| r.version) else {
                    u.wanted = false;
                    return vec![];
                };
                if u.wanted {
                    return self.update();
                }
                if self.cfg.updates == "install" && !again(v) {
                    let mut done = self.update();
                    // Nobody waits for it, so it stays quiet and starts when there is a moment.
                    self.update.wanted = false;
                    done.retain(|e| matches!(e, Effect::Update(_)));
                    return done;
                }
                return vec![Effect::Tell(v)];
            }
        }
        vec![]
    }
}

pub fn size(st: &State) -> (f32, f32) {
    (W, H.min(st.room))
}
fn finding(st: &State) -> &str {
    st.drafts.get(&Field::Find).map_or("", |t| t.text.trim())
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(40.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(24.0).center(24.0, 24.0));
    top.cut_left(9.0);
    ui.text(crate::logic::APP, top, 15.0, 600, c.text);
    nav.cut_top(4.0);
    let f = nav.cut_top(34.0);
    ui.p.fill(f, 14.0, if st.field == Some(Field::Find) { c.raised } else { c.well });
    let mut inner = f.inset(12.0, 0.0);
    ui.p.icon(g::SEARCH, inner.cut_left(16.0), 15.0, c.dim);
    inner.cut_left(8.0);
    ui.spot(f, None, Act::Field(Field::Find));
    ui.edit(inner, Field::Find, tr("Find a setting"), 13.0);
    nav.cut_top(10.0);
    let find = !finding(st).is_empty();
    for p in Page::ALL {
        let r = nav.cut_top(38.0).inset(0.0, 1.5);
        let on = p == st.page && !find;
        let (glyph, name) = p.face();
        if on {
            ui.p.fill(r, 12.0, c.accent.alpha(0.24));
        }
        ui.spot(r, Some(12.0), Act::Settings(p));
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(glyph, q.cut_left(18.0), 16.0, if on { c.accent } else { c.dim });
        q.cut_left(10.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if p == Page::About && st.update.newer().is_some() {
            ui.p.circle(r.right() - 13.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.text(&Version::own().to_string(), nav.cut_bottom(20.0).inset(11.0, 0.0), 11.5, 400, c.faint);
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(22.0, 14.0);
    let mut head = a.cut_top(38.0);
    ui.icon_button(head.cut_right(32.0).center(32.0, 32.0), g::CLOSE, Act::Close);
    ui.text(if find { tr("Find a setting") } else { st.page.face().1 }, head.inset(4.0, 0.0), 19.0, 600, c.text);
    a.cut_top(4.0);
    let high = fill(ui, a.w, true);
    if find && high == 0.0 {
        return ui.center(tr("Nothing found"), a.center(a.w, 60.0), 13.5, 400, c.dim);
    }
    ui.out.lists.push((List::Settings, a, high + 6.0));
}
/// The same as `packaging/hyprisle.svg`, in the colours of the theme: an h that is a lighthouse, on the strip.
fn mark(ui: &Ui, r: Rect) {
    let c = ui.c;
    ui.p.fill(r, r.h * 0.28, c.accent.alpha(0.22));
    ui.p.shape("M27 23v-3.5a6.5 6.5 0 0 1 13 0V23z", r, 96.0, c.accent);
    ui.p.shape("M27 26h13v16.5c3.5-3 7.8-4.5 12.5-4.5C64 38 71 45.5 71 57v9H58v-8.5c0-5-3-8-8-8-5.5 0-10 3.5-10 9.5v7H27z", r, 96.0, c.text);
    for (x, w) in [(17.0, 13.0), (34.0, 28.0), (66.0, 13.0)] {
        let k = r.h / 96.0;
        ui.p.fill(rect(r.x + x * k, r.y + 71.0 * k, w * k, 9.5 * k), 4.75 * k, c.accent);
    }
}

pub fn draw_list(ui: &mut Ui) {
    let w = ui.p.area().w;
    fill(ui, w, false);
}
/// The rows of a page, or those of all pages that have to do with what is looked for. Returns how tall they are.
fn fill(ui: &mut Ui, w: f32, dry: bool) -> f32 {
    let find = !finding(ui.st).is_empty();
    let page = ui.st.page;
    let mut l = Rows { ui, w, y: 0.0, dry, find: None };
    if !find {
        rows(&mut l, page);
        return l.y;
    }
    for p in Page::ALL {
        l.find = Some((Some(p), ""));
        rows(&mut l, p);
    }
    l.y
}
fn rows(l: &mut Rows, p: Page) {
    match p {
        Page::General => general(l),
        Page::Look => look(l),
        Page::Strip => strip(l),
        Page::Pill => pill(l),
        Page::Omarchy => omarchy(l),
        Page::About => about(l),
    }
}

struct Rows<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    w: f32,
    y: f32,
    /// Only to see how tall it gets.
    dry: bool,
    /// While something is looked for: the page whose name goes above the next row, and the part of it.
    find: Option<(Option<Page>, &'static str)>,
}
impl<'a> Rows<'_, 'a, '_> {
    fn st(&self) -> &'a State {
        self.ui.st
    }
    fn cut(&mut self, h: f32) -> Rect {
        self.y += h;
        rect(0.0, self.y - h, self.w, h)
    }
    fn head(&mut self, s: &str) {
        self.y += if self.y > 0.0 { 8.0 } else { 0.0 };
        let r = self.cut(26.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    fn section(&mut self, s: &'static str) {
        match &mut self.find {
            Some(f) => f.1 = s,
            None => self.head(s),
        }
    }
    fn wanted(&mut self, title: &str, sub: &str) -> bool {
        let Some((page, section)) = &mut self.find else { return true };
        // Those who read about a setting in English find it in every language.
        let texts: Vec<&str> = [title, sub, section].iter().flat_map(|t| [*t, english(t).unwrap_or("")]).collect();
        if !mentions(finding(self.ui.st), &texts) {
            return false;
        }
        if let Some(p) = page.take() {
            self.head(p.face().1);
        }
        true
    }
    /// A card with a title, and room at its right end. `None` while only measuring.
    fn row(&mut self, title: &str, sub: &str, room: f32) -> Option<Rect> {
        if !self.wanted(title, sub) {
            return None;
        }
        let r = self.cut(if sub.is_empty() { 50.0 } else { 62.0 }).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, RADIUS, c.card);
        let q = r.inset(PAD, 0.0);
        let w = q.w - room - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(q)
    }
    fn toggle(&mut self, key: &'static str, title: &str, sub: &str, on: bool) {
        if let Some(q) = self.row(title, sub, 44.0) {
            let act = Act::Set(key, (!on).into());
            self.ui.spot(q.inset(-PAD, 0.0), Some(RADIUS), act.clone());
            self.ui.toggle(rect(q.right() - 40.0, q.y, 40.0, q.h), on, act);
        }
    }
    /// A few to choose from, side by side.
    fn pick(&mut self, key: &'static str, title: &str, sub: &str, items: &[(&str, bool, Value)]) {
        let need: Vec<f32> = items.iter().map(|i| self.ui.p.measure(i.0, 12.5, 600) + 24.0).collect();
        let w = need.iter().sum::<f32>() + 6.0;
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        let c = self.ui.c;
        self.ui.p.fill(r, 12.0, c.well);
        let mut left = r.inset(3.0, 3.0);
        for ((label, on, value), need) in items.iter().zip(need) {
            let cell = left.cut_left(need);
            if *on {
                self.ui.p.fill(cell, 9.5, c.raised);
            }
            self.ui.center(label, cell, 12.5, if *on { 600 } else { 400 }, if *on { c.text } else { c.dim });
            self.ui.spot(cell, Some(9.5), Act::Set(key, value.clone()));
        }
    }
    /// A number with a step down and a step up.
    fn number(&mut self, title: &str, sub: &str, says: &str, less: Option<Act>, more: Option<Act>) {
        let Some(q) = self.row(title, sub, 132.0) else { return };
        let c = self.ui.c;
        let mut r = rect(q.right() - 128.0, q.cy() - 16.0, 128.0, 32.0);
        self.ui.p.fill(r, 12.0, c.well);
        for (b, glyph, act) in [(r.cut_left(32.0), g::MINUS, less), (r.cut_right(32.0), g::ADD, more)] {
            self.ui.p.icon(glyph, b, 15.0, if act.is_some() { c.text } else { c.faint });
            if let Some(a) = act {
                self.ui.spot(b.inset(3.0, 3.0), Some(9.5), a);
            }
        }
        self.ui.center(says, r, 12.5, 600, c.text);
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, kind: Kind, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, kind, act);
        }
    }
    fn words(&mut self, s: &str, x: f32, size: f32, gap: f32) -> Option<Rect> {
        let w = self.w - 8.0 - x;
        let h = self.ui.p.fonts.lines(s, size, w, 12).0.ceil();
        let r = self.cut(h + gap);
        if self.dry {
            return None;
        }
        let r = rect(r.x + 4.0 + x, r.y + gap / 2.0, w, h);
        self.ui.p.lines(s, r, size, 12, self.ui.c.dim);
        Some(r)
    }
    fn note(&mut self, s: &str) {
        if self.find.is_none() {
            self.words(s, 0.0, 12.5, 12.0);
        }
    }
}

fn general(l: &mut Rows) {
    let cfg = &l.st().cfg;
    l.section(tr("Basics"));
    l.pick("h24", tr("Clock"), "", &[(tr("24 h"), cfg.h24, true.into()), (tr("12 h"), !cfg.h24, false.into())]);
    let days = [("monday", 0), ("saturday", 5), ("sunday", 6)].map(|(k, n)| (crate::logic::i18n::capital(weekday_alone(n)), k));
    let days: Vec<_> = days.iter().map(|(name, k)| (name.as_str(), cfg.week_starts == *k, Value::from(*k))).collect();
    l.pick("week_starts", tr("First day of the week"), "", &days);
    l.pick("fahrenheit", tr("Temperature"), "", &[("°C", !cfg.fahrenheit, false.into()), ("°F", cfg.fahrenheit, true.into())]);
    l.section(tr("Timer and focus"));
    let n = cfg.focus_minutes as i64;
    let min = |n: i64| format!("{n} {}", tr("min"));
    let step = |to: i64| (5..=120).contains(&to).then(|| Act::Set("focus_minutes", to.into()));
    // On to the next full five minutes, whatever is in the file.
    l.number(tr("Length of a focus"), "", &min(n), step((n - 1).div_euclid(5) * 5), step(n.div_euclid(5) * 5 + 5));
    for (i, name) in [tr("First timer button"), tr("Second timer button")].into_iter().enumerate() {
        let Some(n) = cfg.timers.get(i).map(|n| *n as i64) else { continue };
        let set = |to: i64| {
            let all = cfg.timers.iter().enumerate().map(|(j, m)| Value::from(if j == i { to } else { *m as i64 }));
            (1..=180).contains(&to).then(|| Act::Set("timers", Value::Array(all.collect())))
        };
        let by = |n: i64| if n < 10 { 1 } else { 5 };
        l.number(name, "", &min(n), set(n - by(n - 1)), set(n + by(n)));
    }
    l.toggle("sound", tr("A sound when a timer ends"), "", cfg.sound);
}

fn look(l: &mut Rows) {
    let cfg = &l.st().cfg;
    l.section(tr("Glass"));
    let v = l.st().slide(Slide::Glass, (cfg.glass - GLASS.0) / (GLASS.1 - GLASS.0)).clamp(0.0, 1.0);
    if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
        let says = percent((v * 100.0).round() as i32);
        l.ui.slider(rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0), v, g::DROP, Slide::Glass, &says);
    }
    l.note(tr("The colours are those of your Omarchy theme."));
    let mut fonts: Vec<(&str, &str)> = vec![(tr("Automatic"), "")];
    let there = &l.ui.p.fonts.there;
    fonts.extend(there.iter().map(|f| (f.as_str(), f.as_str())));
    // One that is only named in the file is a choice too.
    if !fonts.iter().any(|f| f.1.eq_ignore_ascii_case(&cfg.font)) {
        fonts.push((&cfg.font, &cfg.font));
    }
    let fonts: Vec<_> = fonts.iter().map(|(name, f)| (*name, f.eq_ignore_ascii_case(&cfg.font), Value::from(*f))).collect();
    l.pick("font", tr("Typeface"), "", &fonts);
    l.section(tr("Motion"));
    l.toggle("animations", tr("Animations"), "", cfg.animations);
    if cfg.animations {
        l.pick("style", tr("Character"), "", &[(tr("Springy"), cfg.style != "calm", "springy".into()), (tr("Calm"), cfg.style == "calm", "calm".into())]);
        let speed = |name, k: &str| (name, cfg.speed == k, Value::from(k));
        l.pick("speed", tr("Speed"), "", &[speed(tr("Relaxed"), "relaxed"), speed(tr("Normal"), "normal"), speed(tr("Snappy"), "snappy")]);
    }
}

const ISLES: [(Isle, &str); 7] = [(Isle::Start, "start"), (Isle::Apps, "apps"), (Isle::Cpu, "cpu"), (Isle::Memory, "memory"), (Isle::Pill, "pill"), (Isle::Extras, "extras"), (Isle::Status, "status")];
fn isle_name(i: Isle) -> &'static str {
    match i {
        Isle::Start => tr("Menu and workspaces"),
        Isle::Apps => tr("Apps"),
        Isle::Cpu => tr("Processor"),
        Isle::Memory => tr("Memory"),
        Isle::Pill => tr("Middle pill"),
        Isle::Extras => tr("Tray and agents"),
        Isle::Status => tr("Clock and status"),
    }
}
/// The order with one more pill, where it belongs, or without it.
fn switched(all: &[Isle], i: Isle) -> Vec<Isle> {
    let mut v = all.to_vec();
    match v.iter().position(|x| *x == i) {
        Some(at) => drop(v.remove(at)),
        None => {
            let rank = |i: Isle| ISLES.iter().position(|x| x.0 == i);
            let at = v.iter().position(|x| rank(*x) > rank(i)).unwrap_or(v.len());
            v.insert(at, i);
        }
    }
    v
}
fn order(all: &[Isle]) -> Act {
    let name = |i: &Isle| ISLES.iter().find(|x| x.0 == *i).map(|x| Value::from(x.1));
    Act::Set("order", Value::Array(all.iter().filter_map(name).collect()))
}
fn strip(l: &mut Rows) {
    let st = l.st();
    let cfg = &st.cfg;
    l.section(tr("Pills, from left to right"));
    let on = st.row();
    let off = ISLES.iter().map(|x| x.0).filter(|i| !on.contains(i));
    for i in on.iter().copied().chain(off) {
        let at = on.iter().position(|x| *x == i);
        let Some(mut q) = l.row(isle_name(i), "", 120.0) else { continue };
        let b = q.cut_right(44.0);
        // The one in the middle carries the panels and notifications, so it always stays.
        if i != Isle::Pill {
            l.ui.toggle(rect(b.right() - 40.0, b.y, 40.0, b.h), at.is_some(), order(&switched(&on, i)));
        }
        q.cut_right(8.0);
        let Some(at) = at else { continue };
        for (glyph, to) in [(g::DOWN, Some(at + 1).filter(|t| *t < on.len())), (g::UP, at.checked_sub(1))] {
            let b = q.cut_right(30.0).center(28.0, 28.0);
            l.ui.p.icon(glyph, b, 17.0, if to.is_some() { l.ui.c.dim } else { l.ui.c.track });
            if let Some(to) = to {
                let mut v = on.clone();
                v.swap(at, to);
                l.ui.spot(b, Some(14.0), order(&v));
            }
        }
    }
    l.section(tr("Workspaces"));
    let n = cfg.workspaces;
    let step = |to: i64| (1..=10).contains(&to).then(|| Act::Set("workspaces", to.into()));
    l.number(tr("Always shown"), tr("Others appear while they are in use"), &n.to_string(), step(n - 1), step(n + 1));
    l.section(tr("Position"));
    let far = |n: i64| (n == cfg.margin as i64 && !st.follow, Value::from(n));
    let mut all = vec![(tr("Like windows"), st.follow, Value::from(-1))];
    let names = ["0", "4", "8", "12"];
    all.extend(names.iter().zip([0, 4, 8, 12]).map(|(s, n)| (*s, far(n).0, far(n).1)));
    l.pick("margin", tr("Space above the strip"), tr("Like windows: as much as Hyprland leaves around them"), &all);
    l.toggle("reserve", tr("Keep windows below the strip"), "", cfg.reserve);
}

fn pill(l: &mut Rows) {
    let cfg = &l.st().cfg;
    l.section(tr("What it shows"));
    l.toggle("title", tr("Title of the window"), tr("When there is nothing else to say. Otherwise it greets you"), cfg.title);
    l.toggle("volume", tr("Changes of the volume"), tr("Omarchy has its own display for this too"), cfg.volume);
    l.toggle("brightness", tr("Changes of the brightness"), tr("Omarchy has its own display for this too"), cfg.brightness);
    l.toggle("wave", tr("Bars that dance to the music"), "", cfg.wave);
}

fn omarchy(l: &mut Rows) {
    let cfg = &l.st().cfg;
    l.section(tr("What Hyprisle does while it runs"));
    l.toggle("replace_bar", tr("Bar"), tr("Hides the bar of Omarchy"), cfg.replace_bar);
    l.toggle("replace_dock", tr("Dock"), tr("Switches the dock of Omarchy off"), cfg.replace_dock);
    l.toggle("notifications", tr("Notifications"), tr("They grow out of the middle pill"), cfg.notifications);
    l.toggle("clipboard", tr("Clipboard"), tr("Opens with Super + Ctrl + V"), cfg.clipboard);
    l.toggle("menu", tr("Menu and apps"), tr("Opens with Super + Space"), cfg.menu);
    l.toggle("switcher", "Alt + Tab", tr("Shows live pictures of all windows"), cfg.switcher);
    l.note(tr("What is off here, Omarchy does as before. All of it goes back to Omarchy when Hyprisle ends."));
    l.section("Omarchy");
    l.button(tr("Settings of Omarchy"), tr("Wi-Fi, screens, shortcuts, the look of everything else"), tr("Open"), Kind::Normal, Act::OmarchyMenu("setup"));
}

fn about(l: &mut Rows) {
    let st = l.st();
    let (cfg, u) = (&st.cfg, &st.update);
    l.section(crate::logic::APP);
    let title = format!("{} {}", tr("Version"), Version::own());
    let look = |l: &mut Rows, sub: &str| l.button(&title, sub, tr("Look for a new one"), Kind::Normal, Act::Update);
    match (&u.stage, u.newer()) {
        _ if u.trouble.is_some() => drop(l.row(&title, u.trouble.unwrap_or(""), 0.0)),
        (Stage::Fetching(v), _) => {
            if let Some(q) = l.row(&title, tr("Fetching the new version"), 190.0) {
                let (c, b) = (l.ui.c, rect(q.right() - 180.0, q.cy() - 3.0, 180.0, 6.0));
                l.ui.p.fill(b, 3.0, c.track);
                l.ui.p.fill(rect(b.x, b.y, (b.w * v).max(6.0), b.h), 3.0, c.accent);
            }
        }
        (Stage::Ready, _) => drop(l.row(&title, tr("The new version is in place and starts in a moment"), 0.0)),
        (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
        (Stage::Failed(e), Some(_)) => l.button(&title, e, tr("Try again"), Kind::Primary, Act::Update),
        (_, Some(r)) => l.button(&title, &tr("Hyprisle {} is here").replace("{}", &r.version.to_string()), tr("Update now"), Kind::Primary, Act::Update),
        (Stage::Failed(e), None) => look(l, e),
        (Stage::Silence, None) => look(l, tr("GitHub did not answer")),
        (Stage::Looked, None) => look(l, tr("This is the newest version")),
        (Stage::Rest, None) => look(l, ""),
    }
    let way = |name, k: &str| (name, cfg.updates == k, Value::from(k));
    l.pick("updates", tr("New versions"), tr("From GitHub, looked for a few times a day"), &[way(tr("Install"), "install"), way(tr("Only tell me"), "tell"), way(tr("Off"), "off")]);
    if let Some(r) = u.newer().filter(|_| l.find.is_none()) {
        l.head(&tr("New in {}").replace("{}", &r.version.to_string()));
        for n in r.notes.iter().take(30) {
            match n {
                Note::Head(t) => drop(l.words(t, 0.0, 12.5, 10.0)),
                Note::Text(t) => drop(l.words(t, 0.0, 12.5, 6.0)),
                Note::Item(t) => {
                    if let Some(at) = l.words(t, 14.0, 12.5, 6.0) {
                        l.ui.p.circle(at.x - 9.0, at.y + 8.5, 2.0, l.ui.c.accent);
                    }
                }
            }
        }
    }
    l.section(tr("More"));
    if repo().is_some() {
        l.button("GitHub", tr("The code, all versions, and a place for questions"), tr("Open"), Kind::Normal, Act::Page);
    }
    l.button(tr("Settings file"), "~/.config/hyprisle/config.toml", tr("Edit"), Kind::Normal, Act::SettingsFile);
    let (label, kind) = if st.sure { (tr("Really reset?"), Kind::Primary) } else { (tr("Reset"), Kind::Normal) };
    l.button(tr("Reset all settings"), tr("To-dos, events and notifications stay"), label, kind, Act::SettingsReset);
    l.note(tr("Free software under the GPL 3.0 licence. Inspired by Smooth, a shell for Windows by fursonek."));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::paint::Fonts;
    use crate::state::tests::state;
    use crate::state::Panel;

    fn release(v: Version) -> Release {
        Release { version: v, notes: vec![Note::Item("Faster".into())], url: String::new(), size: 1, sum: String::new(), page: String::new() }
    }
    const NEXT: Version = Version(99, 0, 0);

    /// Every row of every page, without a screen.
    fn all_acts(st: &mut State) -> Vec<Act> {
        let fonts = Fonts::new("");
        let mut all = vec![];
        for p in Page::ALL {
            st.page = p;
            let mut r = skia_safe::PictureRecorder::new();
            let canvas = r.begin_recording(skia_safe::Rect::from_wh(500.0, 2000.0), false);
            let painter = crate::draw::paint::Painter { canvas, fonts: &fonts, size: (500.0, 2000.0) };
            let mut ui = Ui::new(&painter, st);
            let (dry, wet) = (fill(&mut ui, 500.0, true), fill(&mut ui, 500.0, false));
            assert_eq!(dry, wet, "{p:?}");
            assert!(ui.out.spots.iter().all(|s| s.r.x >= 0.0 && s.r.right() <= 500.0), "{p:?}");
            all.extend(ui.out.spots.iter().map(|s| s.act.clone()));
        }
        all
    }
    #[test]
    fn every_setting_has_a_row_and_every_choice_is_valid() {
        let mut st = state();
        let all = all_acts(&mut st);
        for k in crate::config::KEYS.iter().filter(|k| **k != "glass") {
            assert!(all.iter().any(|a| matches!(a, Act::Set(key, _) if key == k)), "{k}");
        }
        assert!(all.contains(&Act::Slide(Slide::Glass)));
        for a in all {
            if let Act::Set(k, v) = a {
                assert_eq!(state().set(k, v.clone()), [Effect::Set(k, v)], "{k}");
            }
        }
    }
    #[test]
    fn a_setting_applies_at_once() {
        let mut st = state();
        assert_eq!(st.act(Act::Set("h24", false.into())).len(), 1);
        assert!(!st.cfg.h24);
        // Left to Hyprland the number stays until it is known.
        st.act(Act::Set("margin", (-1).into()));
        assert!(st.follow && st.cfg.margin == 5);
        st.act(Act::Set("margin", 8.into()));
        assert!(!st.follow && st.cfg.margin == 8);
        assert!(st.act(Act::Set("h24", "yes".into())).is_empty() && st.act(Act::Set("nothing", 1.into())).is_empty());
    }
    #[test]
    fn starting_over_asks_first() {
        let mut st = state();
        st.follow = true;
        st.set("style", "calm".into());
        assert!(st.act(Act::SettingsReset).is_empty() && st.sure && st.cfg.style == "calm");
        // Something else in between is a no.
        st.act(Act::Settings(Page::Look));
        assert!(!st.sure);
        st.act(Act::SettingsReset);
        assert_eq!(st.act(Act::SettingsReset), [Effect::Set("style", "springy".into())]);
        assert!(!st.sure && st.follow);
    }
    #[test]
    fn a_pill_goes_and_comes_back_to_its_place() {
        let all = [Isle::Start, Isle::Cpu, Isle::Pill, Isle::Status];
        let less = switched(&all, Isle::Cpu);
        assert_eq!(less, [Isle::Start, Isle::Pill, Isle::Status]);
        assert_eq!(switched(&less, Isle::Cpu), all);
        assert_eq!(switched(&[Isle::Status], Isle::Extras), [Isle::Extras, Isle::Status]);
    }
    #[test]
    fn new_versions_by_themselves_or_not() {
        let found = || Told::Found(Some(release(NEXT)));
        let mut st = state();
        assert!(matches!(st.update_told(found(), |_| false)[..], [Effect::Update(Ask::Install(_))]) && !st.update.wanted);
        // One that did not stay up is only offered.
        let mut st = state();
        assert_eq!(st.update_told(found(), |_| true), [Effect::Tell(NEXT)]);
        assert!(matches!(st.act(Act::Update)[..], [Effect::Update(Ask::Install(_))]) && st.update.wanted);
        assert!(st.act(Act::Update).is_empty(), "once is enough");
        // After a failure it asks GitHub again, and goes on by itself.
        st.update_told(Told::Failed("because".into()), |_| false);
        assert_eq!(st.act(Act::Update), [Effect::Update(Ask::Look)]);
        assert!(matches!(st.update_told(found(), |_| true)[..], [Effect::Update(Ask::Install(_))]));
        let mut st = state();
        st.cfg.updates = "tell".into();
        assert_eq!(st.update_told(found(), |_| false), [Effect::Tell(NEXT)]);
        // The same version, or an older one, is none.
        let mut st = state();
        assert!(st.update_told(Told::Found(Some(release(Version::own()))), |_| false).is_empty() && st.update.newer().is_none());
        st.update.trouble = Some("because");
        assert!(st.act(Act::Update).is_empty());
    }
    #[test]
    fn a_setting_is_found_by_what_it_is_about() {
        let mut st = state();
        st.act(Act::Open(Panel::Settings));
        st.drafts.entry(Field::Find).or_default().insert("volume");
        let fonts = Fonts::new("");
        let mut r = skia_safe::PictureRecorder::new();
        let canvas = r.begin_recording(skia_safe::Rect::from_wh(500.0, 2000.0), false);
        let painter = crate::draw::paint::Painter { canvas, fonts: &fonts, size: (500.0, 2000.0) };
        let mut ui = Ui::new(&painter, &st);
        fill(&mut ui, 500.0, false);
        assert!(ui.out.spots.iter().all(|s| matches!(s.act, Act::Set("volume", _))) && !ui.out.spots.is_empty());
        drop(ui);
        st.act(Act::Close);
        assert!(!st.drafts.contains_key(&Field::Find));
    }
}
