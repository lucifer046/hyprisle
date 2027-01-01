//! The settings: pages at the left, rows at the right. Every change applies at once.
use crate::config::{MOMENTS, STATUS};
use crate::draw::color::Color;
use crate::draw::signs::{self, Cell, Set, Sign, SETS};
use crate::draw::ui::{Kind, List, Ui};
use crate::draw::{rect, Rect};
use crate::logic::edit::TextBox;
use crate::logic::i18n::{self, english, percent, tr, weekday_alone};
use crate::logic::release::{Note, Release, Version};
use crate::logic::search::mentions;
use crate::sources::update::{repo, Ask, Told};
use crate::state::{Act, Effect, Field, Isle, Slide, State, Switch};
use toml::Value;

// The measures are those of Smooth, whose settings these follow.
const W: f32 = 880.0;
const H: f32 = 620.0;
const NAV: f32 = 216.0;
const PAD: f32 = 16.0;
const RADIUS: f32 = 14.0;
/// One line of a list to choose from.
const LINE: f32 = 34.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    General,
    Look,
    Strip,
    Pills,
    Pill,
    Alerts,
    Screen,
    Omarchy,
    About,
}
impl Page {
    pub const ALL: [Page; 9] = [Page::General, Page::Look, Page::Strip, Page::Pills, Page::Pill, Page::Alerts, Page::Screen, Page::Omarchy, Page::About];
    fn face(self) -> (Sign, &'static str) {
        match self {
            Page::General => (Sign::Settings, tr("General")),
            Page::Look => (Sign::Theme, tr("Appearance")),
            Page::Strip => (Sign::Strip, tr("Strip")),
            Page::Pills => (Sign::Pills, tr("Pills")),
            Page::Pill => (Sign::Pill, tr("Middle pill")),
            Page::Alerts => (Sign::Bell, tr("Notifications")),
            Page::Screen => (Sign::Screen, tr("Screen care")),
            Page::Omarchy => (Sign::Swap, tr("In place of Omarchy")),
            Page::About => (Sign::Info, tr("About and updates")),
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
        if key == "name" && self.field != Some(Field::Name) {
            self.drafts.insert(Field::Name, TextBox::new(&self.cfg.name));
        }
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
    (W.min(st.wide - 16.0).max(NAV + 420.0), H.min(st.room))
}
fn finding(st: &State) -> &str {
    st.drafts.get(&Field::Find).map_or("", |t| t.text.trim())
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let whole = ui.p.area();
    let mut a = whole;
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(24.0).center(24.0, 24.0));
    top.cut_left(10.0);
    ui.text(crate::logic::APP, top, 15.0, 600, c.text);
    nav.cut_top(4.0);
    let f = nav.cut_top(34.0);
    ui.p.fill(f, 14.0, if st.field == Some(Field::Find) { c.raised } else { c.well });
    let mut inner = f.inset(14.0, 0.0);
    ui.icon(Sign::Search, inner.cut_left(16.0), 15.0, c.dim);
    inner.cut_left(8.0);
    ui.spot(f, None, Act::Field(Field::Find));
    ui.edit(inner, Field::Find, tr("Find a setting"), 13.0);
    nav.cut_top(8.0);
    let find = !finding(st).is_empty();
    let step = ((nav.h - 20.0) / Page::ALL.len() as f32).min(38.0);
    for p in Page::ALL {
        let r = nav.cut_top(step).inset(0.0, 1.0);
        let on = p == st.page && !find;
        let (glyph, name) = p.face();
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, Some(12.0), Act::Settings(p));
        let mut q = r.inset(11.0, 0.0);
        ui.sign(glyph, q.cut_left(18.0), 17.0, if on { c.accent } else { c.dim });
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if p == Page::About && st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.text(&Version::own().to_string(), nav.cut_bottom(18.0).inset(11.0, 0.0), 11.5, 400, c.faint);
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), Sign::Close, Act::Close);
    ui.text(if find { tr("Find a setting") } else { st.page.face().1 }, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    let high = fill(ui, a.w, true);
    if find && high == 0.0 {
        return ui.center(tr("Nothing found"), a.center(a.w, 60.0), 13.5, 400, c.dim);
    }
    ui.out.lists.push((List::Settings, a, high + 12.0));
    // What there is to choose from lies on top, at the button it belongs to.
    if let Some((key, y)) = st.choice {
        let all = choices(ui, key);
        let w = all.iter().map(|i| ui.p.measure(&i.0, 13.0, 600)).fold(120.0, f32::max) + 58.0;
        let h = (all.len() as f32 * LINE + 12.0).min(whole.h - 40.0).min(8.5 * LINE + 12.0);
        let r = rect(a.right() - PAD - w, y.min(whole.h - 20.0 - h).max(20.0), w, h);
        ui.out.lists.push((List::Under, r, h));
        ui.out.lists.push((List::Choice, r.inset(6.0, 6.0), all.len() as f32 * LINE));
    }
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
/// What is below a list to choose from: nothing shines through it.
pub fn draw_under(ui: &mut Ui) {
    let (r, c) = (ui.p.area(), ui.c);
    ui.p.fill(r, 16.0, c.solid);
    ui.p.fill(r, 16.0, c.raised);
    ui.p.fill(r.inset(1.0, 1.0), 15.0, c.solid);
    ui.p.fill(r.inset(1.0, 1.0), 15.0, c.card);
    ui.spot(r, None, Act::None);
}
pub fn draw_choices(ui: &mut Ui) {
    let Some((key, _)) = ui.st.choice else { return };
    let (mut a, c) = (ui.p.area(), ui.c);
    for (name, on, value) in choices(ui, key) {
        let r = a.cut_top(LINE).inset(0.0, 1.0);
        if on {
            ui.icon(Sign::Check, rect(r.right() - 28.0, r.y, 18.0, r.h), 15.0, c.accent);
        }
        ui.spot(r, Some(10.0), Act::Set(key, value));
        ui.text(&name, rect(r.x + 12.0, r.y, r.w - 42.0, r.h), 13.0, if on { 600 } else { 400 }, c.text);
    }
}
/// What there is for a setting with many choices: its name, whether it is this one, and what stands in the file.
fn choices(ui: &Ui, key: &str) -> Vec<(String, bool, Value)> {
    let cfg = &ui.st.cfg;
    let mut all: Vec<(String, String)> = vec![];
    let now = match key {
        "language" => {
            all.push((tr("Automatic").into(), String::new()));
            all.extend(i18n::languages().into_iter().map(|(code, name)| (name.into(), code.into())));
            &cfg.language
        }
        _ => {
            all.push((tr("Automatic").into(), String::new()));
            all.extend(ui.p.fonts.there.iter().map(|f| (f.clone(), f.clone())));
            // One that is only named in the file is a choice too.
            if !all.iter().any(|f| f.1.eq_ignore_ascii_case(&cfg.font)) {
                all.push((cfg.font.clone(), cfg.font.clone()));
            }
            &cfg.font
        }
    };
    all.into_iter().map(|(name, v)| (name, v.eq_ignore_ascii_case(now), Value::from(v))).collect()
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
        Page::Pills => pills(l),
        Page::Pill => pill(l),
        Page::Alerts => alerts(l),
        Page::Screen => screen(l),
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
    fn head(&mut self, s: &str) -> Rect {
        self.y += 8.0;
        let r = self.cut(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
        r
    }
    fn section(&mut self, s: &'static str) {
        match &mut self.find {
            Some(f) => f.1 = s,
            None => drop(self.head(s)),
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
            // A click leads to that page.
            let name = p.face().1;
            let r = self.head(name);
            if !self.dry {
                let w = self.ui.p.measure(name, 12.5, 600);
                self.ui.icon(Sign::Right, rect(r.x + 7.0 + w, r.y, 14.0, r.h), 13.0, self.ui.c.dim);
                self.ui.spot(rect(r.x - 4.0, r.y + 2.0, w + 30.0, r.h - 4.0), Some(9.0), Act::Settings(p));
            }
        }
        true
    }
    /// A card with a title, and room at its right end. `None` while only measuring.
    fn row(&mut self, title: &str, sub: &str, room: f32) -> Option<Rect> {
        if !self.wanted(title, sub) {
            return None;
        }
        // Away from its page a row says where it belongs.
        let sub = self.find.as_ref().filter(|_| sub.is_empty()).map_or(sub, |f| f.1);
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
        self.switch(title, sub, on, Act::Set(key, (!on).into()));
    }
    /// The whole card is the switch.
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(q) = self.row(title, sub, 44.0) {
            self.ui.spot(q.inset(-PAD, 0.0), Some(RADIUS), act.clone());
            self.ui.toggle(rect(q.right() - 42.0, q.y, 42.0, q.h), on, act);
        }
    }
    /// A few to choose from, side by side: equal parts, as long as that leaves room for the title.
    fn pick(&mut self, key: &'static str, title: &str, sub: &str, items: &[(&str, bool, Value)]) {
        let need: Vec<f32> = items.iter().map(|i| self.ui.p.measure(i.0, 12.5, 600) + 26.0).collect();
        let most = (self.w - 2.0 * PAD) * 0.62;
        let even = need.iter().copied().fold(0.0, f32::max) * items.len() as f32;
        let w = if even <= most { even } else { need.iter().sum::<f32>().min(most) };
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let items: Vec<_> = items.iter().map(|(name, on, v)| (*name, *on, Act::Set(key, v.clone()))).collect();
        self.ui.segments(r, &items);
    }
    /// One of many. They open as a list on top.
    fn select(&mut self, key: &'static str, title: &str, sub: &str, label: &str, room: f32) {
        let w = (room + 58.0).min((self.w - 2.0 * PAD) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let (r, c) = (rect(q.right() - w, q.cy() - 16.0, w, 32.0), self.ui.c);
        self.ui.button(r, None, "", Kind::Normal, Act::Choose(key));
        self.ui.center(label, rect(r.x + 14.0, r.y, r.w - 44.0, r.h), 13.0, 600, c.text);
        self.ui.icon(Sign::Down, rect(r.right() - 30.0, r.y, 20.0, r.h), 16.0, c.dim);
    }
    /// The sets of signs side by side, each with some of them.
    fn sets(&mut self, key: &'static str, title: &str, now: &str, draw: impl Fn(&mut Ui, Set, Rect)) {
        if !self.wanted(title, "") {
            return;
        }
        let mut r = self.cut(118.0).inset(0.0, 3.0);
        if self.dry {
            return;
        }
        let (c, now, icons) = (self.ui.c, Set::of(now), self.st().cfg.signs());
        self.ui.p.fill(r, RADIUS, c.card);
        self.ui.text(title, r.cut_top(38.0).inset(PAD, 0.0), 13.5, 400, c.text);
        let mut a = rect(r.x + 8.0, r.y, r.w - 16.0, r.h - 8.0);
        let w = (a.w - 6.0 * (SETS.len() - 1) as f32) / SETS.len() as f32;
        for (name, set) in SETS {
            let q = a.cut_left(w);
            a.cut_left(6.0);
            self.ui.p.fill(q, 11.0, if set == now { c.raised } else { c.well });
            // The battery goes along with the others again if it is drawn like them.
            let value = if key == "battery_icon" && set == icons { "" } else { name };
            self.ui.spot(q, Some(11.0), Act::Set(key, value.into()));
            draw(self.ui, set, rect(q.x, q.y + 7.0, q.w, 26.0));
            self.ui.center(set_name(set), rect(q.x, q.y + 38.0, q.w, 20.0), 12.0, if set == now { 600 } else { 400 }, if set == now { c.text } else { c.dim });
        }
    }
    /// A slider with the number it stands for.
    fn amount(&mut self, key: &'static str, title: &str, sub: &str, label: &str) {
        let at = self.st().cfg.amount(key);
        let Some(q) = self.row(title, sub, 250.0) else { return };
        self.ui.thin_slider(rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0), at, Slide::Amount(key));
        let color = self.ui.c.text;
        self.ui.right(label, rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
    }
    /// A number with a step down and a step up.
    fn number(&mut self, title: &str, sub: &str, says: &str, less: Option<Act>, more: Option<Act>) {
        let Some(q) = self.row(title, sub, 132.0) else { return };
        let c = self.ui.c;
        let mut r = rect(q.right() - 128.0, q.cy() - 17.0, 128.0, 34.0);
        self.ui.p.fill(r, 12.0, c.well);
        for (b, glyph, act) in [(r.cut_left(34.0), Sign::Minus, less), (r.cut_right(34.0), Sign::Add, more)] {
            self.ui.icon(glyph, b, 15.0, if act.is_some() { c.text } else { c.faint });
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
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.w - 2.0 * PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            let (r, c) = (rect(q.right() - w, q.cy() - 17.0, w, 34.0), self.ui.c);
            self.ui.p.fill(r, 14.0, if self.ui.st.field == Some(f) { c.raised } else { c.well });
            self.ui.spot(r, None, Act::Field(f));
            self.ui.edit(r.inset(14.0, 0.0), f, hint, 13.0);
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
    fn widest<'s>(&self, all: impl Iterator<Item = &'s str>) -> f32 {
        all.map(|n| self.ui.p.measure(n, 13.0, 600)).fold(0.0, f32::max)
    }
}

/// The choices of a setting that is a word: those with their names, and which of them it is.
fn words<'n, const N: usize>(now: &str, all: [(&'n str, &str); N]) -> [(&'n str, bool, Value); N] {
    // What nobody knows counts as the usual one, which `Config` treats it as too.
    all.map(|(name, k)| (name, now == k, Value::from(k)))
}

fn general(l: &mut Rows) {
    let cfg = &l.st().cfg;
    l.section(tr("Basics"));
    let all = i18n::languages();
    let label = all.iter().find(|a| a.0 == cfg.language).map_or(tr("Automatic"), |a| a.1);
    let room = l.widest(all.iter().map(|a| a.1).chain([tr("Automatic")]));
    l.select("language", tr("Language"), "", label, room);
    l.field(tr("What to call you"), "", Field::Name, tr("Name"));
    l.pick("h24", tr("Clock"), "", &[(tr("24 h"), cfg.h24, true.into()), (tr("12 h"), !cfg.h24, false.into())]);
    let days = [("monday", 0), ("saturday", 5), ("sunday", 6)].map(|(k, n)| (i18n::capital(weekday_alone(n)), k));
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
    l.section(tr("Icons"));
    let every = |ui: &mut Ui, set, r: Rect| {
        let c = ui.c;
        let mut at = rect(r.cx() - 46.0, r.y, 23.0, r.h);
        for s in [Sign::Wifi(2), Sign::Bluetooth, Sign::Sound(0.5), Sign::Bell] {
            signs::draw(ui.p, &c, set, s, at, 16.0, c.text);
            at.x += 23.0;
        }
    };
    l.sets("icons", tr("Icons in the strip"), &cfg.icons, every);
    let cells = |ui: &mut Ui, set, r: Rect| {
        let c = ui.c;
        for (x, plugged, col) in [(-19.0, false, c.text), (19.0, true, c.good)] {
            signs::battery(ui.p, &c, set, Cell { full: 0.78, plugged, number: true }, rect(r.cx() + x - 15.0, r.y, 30.0, r.h), 18.0, col);
        }
    };
    l.sets("battery_icon", tr("Battery"), if cfg.battery_icon.is_empty() { &cfg.icons } else { &cfg.battery_icon }, cells);
    l.section(tr("Glass"));
    // Black glass has the one tint it has.
    if !cfg.black || !l.st().pal.dark {
        if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
            let v = cfg.amount("glass");
            l.ui.slider(rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0), v, Sign::Drop, Slide::Amount("glass"), &percent((v * 100.0).round() as i32));
        }
    } else {
        l.note(tr("The glass is black, so it has no tint. That is under Screen care."));
    }
    l.amount("shadows", tr("Shadows"), "", &percent(cfg.shadows));
    l.amount("corners", tr("Round corners"), "", &percent(cfg.corners));
    l.pick("border", tr("Border"), "", &words(&cfg.border, [(tr("Off"), "off"), (tr("Normal"), "normal"), (tr("Clearer"), "clear")]));
    accent(l);
    let label = if cfg.font.is_empty() { tr("Automatic") } else { &cfg.font };
    let room = l.widest([label].into_iter()).max(100.0);
    l.select("font", tr("Typeface"), "", label, room);
    l.section(tr("Motion"));
    l.toggle("animations", tr("Animations"), "", cfg.animations);
    if cfg.animations {
        l.pick("style", tr("Character"), "", &[(tr("Springy"), cfg.style != "calm", "springy".into()), (tr("Calm"), cfg.style == "calm", "calm".into())]);
        l.pick("speed", tr("Speed"), "", &words(&cfg.speed, [(tr("Relaxed"), "relaxed"), (tr("Normal"), "normal"), (tr("Snappy"), "snappy")]));
        if cfg.style != "calm" {
            l.toggle("hop", tr("Icons hop"), tr("When a program is opened"), cfg.hop);
        }
    }
    l.toggle("magnify", tr("Icons grow under the pointer"), "", cfg.magnify);
}
fn set_name(s: Set) -> &'static str {
    match s {
        Set::Line => tr("Line"),
        Set::Solid => tr("Solid"),
        Set::Two => tr("Two-tone"),
        Set::Live => tr("Live"),
        Set::Badge => tr("Badge"),
    }
}
/// The colour of the theme, or one of these.
fn accent(l: &mut Rows) {
    const ALL: [&str; 10] = ["", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf", "#ffffff"];
    let (now, c) = (&l.st().cfg.accent, l.ui.c);
    let Some(q) = l.row(tr("Accent"), tr("A is the colour of your Omarchy theme"), 29.0 * ALL.len() as f32 + 2.0) else { return };
    let mut x = q.right();
    for hex in ALL.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 29.0;
        let on = now.eq_ignore_ascii_case(hex);
        match Color::parse(hex) {
            Some(col) => {
                // It would be lost on light glass.
                l.ui.p.circle(r.cx(), r.cy(), 10.6, c.track);
                l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
            }
            None => {
                l.ui.p.circle(r.cx(), r.cy(), 10.0, if now.is_empty() { c.accent } else { c.track });
                l.ui.center("A", r, 11.0, 600, if now.is_empty() { c.on_accent } else { c.text });
            }
        }
        if on {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        l.ui.spot(r, Some(13.0), Act::Set("accent", (*hex).into()));
    }
}

fn strip(l: &mut Rows) {
    let st = l.st();
    let cfg = &st.cfg;
    l.section(tr("Position"));
    let far = |n: i64| (n == cfg.margin as i64 && !st.follow, Value::from(n));
    let mut all = vec![(tr("Like windows"), st.follow, Value::from(-1))];
    let names = ["0", "4", "8", "12"];
    all.extend(names.iter().zip([0, 4, 8, 12]).map(|(s, n)| (*s, far(n).0, far(n).1)));
    l.pick("margin", tr("Distance from the edge"), tr("Like windows: the same gap as theirs"), &all);
    l.amount("gap", tr("Between the pills"), "", &format!("{} px", cfg.gap));
    if cfg.hide != "always" {
        l.toggle("reserve", tr("Keep space for the strip"), tr("Windows end below it"), cfg.reserve);
    }
    l.section(tr("Hiding"));
    let ways = [(tr("Never"), "never"), (tr("Full screen"), "filled"), (tr("Any window"), "windows"), (tr("Always"), "always")];
    l.pick("hide", tr("Hide by itself"), tr("Touch the screen edge to bring it back"), &words(&cfg.hide, ways));
    match cfg.hide.as_str() {
        "never" => return l.note(tr("The strip stays, and only a window in full screen covers it.")),
        "always" => l.note(tr("The middle pill still comes out for notifications, codes and the volume.")),
        "windows" => l.note(tr("The strip is there while a workspace is empty. The middle pill still comes out for notifications, codes and the volume.")),
        _ => l.note(tr("The strip leaves while a window fills the screen. The middle pill still comes out for notifications, codes and the volume.")),
    }
    l.pick("line", tr("Thin line while hidden"), tr("Shows where the strip comes out"), &words(&cfg.line, [(tr("Off"), "off"), (tr("Fades out"), "fade"), (tr("Stays"), "stay")]));
    if cfg.line == "fade" {
        l.amount("line_seconds", tr("Fades out after"), "", &format!("{} {}", cfg.line_seconds, tr("s")));
    } else if cfg.line == "stay" {
        l.note(tr("On an OLED screen a line that stays can burn in."));
    }
    let wait = |name, ms: i32| (name, cfg.touch == ms, Value::from(ms));
    l.pick("touch", tr("The edge answers"), tr("Later is better if tabs of a browser are up there"), &[wait(tr("At once"), 0), wait(tr("Soon"), 150), wait(tr("Later"), 400)]);
    l.toggle("over_film", tr("Over films and games"), tr("Off can make games a little faster"), cfg.over_film);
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
fn pills(l: &mut Rows) {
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
            l.ui.toggle(rect(b.right() - 42.0, b.y, 42.0, b.h), at.is_some(), order(&switched(&on, i)));
        }
        q.cut_right(8.0);
        let Some(at) = at else { continue };
        for (glyph, to) in [(Sign::Down, Some(at + 1).filter(|t| *t < on.len())), (Sign::Up, at.checked_sub(1))] {
            let b = q.cut_right(30.0).center(28.0, 28.0);
            l.ui.icon(glyph, b, 17.0, if to.is_some() { l.ui.c.dim } else { l.ui.c.track });
            if let Some(to) = to {
                let mut v = on.clone();
                v.swap(at, to);
                l.ui.spot(b, Some(14.0), order(&v));
            }
        }
    }
    if !st.extras.is_empty() {
        let names: Vec<_> = st.extras.iter().map(|e| e.name.as_str()).collect();
        l.note(&tr("From your Omarchy bar: {}").replace("{}", &names.join(", ")));
    }
    l.pick("compact", tr("Meters"), tr("Processor and memory"), &[(tr("Full"), !cfg.compact, false.into()), (tr("Compact"), cfg.compact, true.into())]);
    let n = cfg.workspaces;
    let step = |to: i64| (1..=10).contains(&to).then(|| Act::Set("workspaces", to.into()));
    l.number(tr("Workspaces always shown"), tr("Others appear while they are in use"), &n.to_string(), step(n - 1), step(n + 1));
    l.section(isle_name(Isle::Status));
    l.toggle("same_bar", tr("Like your Omarchy bar"), tr("The same icons in the same order"), cfg.same_bar);
    for what in STATUS {
        let name = match what {
            "weather" => tr("Weather"),
            "keyboard" => tr("Keyboard language"),
            "network" => tr("Network"),
            "bluetooth" => "Bluetooth",
            "sound" => tr("Sound"),
            "microphone" => tr("Microphone"),
            "display" => tr("Display"),
            "quick" => tr("Quick settings"),
            "battery" => tr("Battery"),
            "percent" => tr("Battery percentage"),
            "date" => tr("Date"),
            _ => tr("Clock"),
        };
        if what == "percent" && !cfg.shows("battery") {
            continue;
        }
        let on = cfg.shows(what);
        let sub = if st.place(what).is_none() { tr("Not on your Omarchy bar") } else { "" };
        l.switch(name, sub, on, Act::Set("status", cfg.status_with(what, !on)));
    }
    l.note(tr("A right click on the clock opens the quick settings."));
}

fn pill(l: &mut Rows) {
    let cfg = &l.st().cfg;
    l.section(tr("While nothing is going on"));
    l.toggle("title", tr("Title of the window"), tr("Of the one in use"), cfg.title);
    l.pick("rest", tr("Without a title"), "", &words(&cfg.rest, [(tr("Greeting"), "greeting"), (tr("Date"), "date"), (tr("Only a dot"), "dot")]));
    l.section(tr("What it shows"));
    l.toggle("music", tr("Music"), "", cfg.music);
    if cfg.music {
        l.toggle("wave", tr("Bars that dance to the music"), "", cfg.wave);
    }
    l.toggle("events", tr("What comes next"), tr("Ten minutes before something in your calendar"), cfg.events);
    l.toggle("volume", tr("Changes of the volume"), tr("In place of Omarchy's own display"), cfg.volume);
    l.toggle("brightness", tr("Changes of the brightness"), tr("In place of Omarchy's own display"), cfg.brightness);
    l.section(tr("Pop-ups"));
    for what in MOMENTS {
        let (name, there) = match what {
            "song" => (tr("Music"), cfg.music),
            "headphones" => (tr("Headphones"), true),
            "charger" => (tr("Charging"), true),
            "timer" => (tr("Timer"), true),
            "microphone" => (tr("Microphone"), true),
            "recording" => (tr("Recording"), true),
            "keyboard" => (tr("Keyboard language"), true),
            "calendar" => (tr("Calendar"), cfg.events),
            "wifi" => (tr("Wi-Fi"), true),
            _ => (tr("Copied"), true),
        };
        // What the pill should say nothing about does not come out of it either.
        if there {
            let on = cfg.tells(what);
            l.switch(name, "", on, Act::Set("moments", cfg.moments_with(what, !on)));
        }
    }
}

fn alerts(l: &mut Rows) {
    let st = l.st();
    let cfg = &st.cfg;
    l.section(tr("Notifications"));
    l.toggle("notifications", tr("Show them here"), tr("They grow out of the middle pill. Off: Omarchy shows them"), cfg.notifications);
    l.switch(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), st.switches.quiet, Act::Switch(Switch::Quiet));
    if cfg.notifications {
        l.toggle("film_quiet", tr("Quiet over films and games"), tr("Only sign-in codes and what is urgent show there"), cfg.film_quiet);
    }
}

fn screen(l: &mut Rows) {
    let cfg = &l.st().cfg;
    l.section(tr("For OLED screens"));
    l.note(tr("What stays in one place for months can burn into an OLED screen. This keeps the strip from doing that."));
    l.toggle("black", tr("Black glass"), tr("Those pixels are off. In a dark theme"), cfg.black);
    l.toggle("shift", tr("Pixel shift"), tr("The strip moves by a pixel every three minutes"), cfg.shift);
    let after = |name, n: i32| (name, cfg.dim == n, Value::from(n));
    l.pick("dim", tr("Dim the strip"), tr("After so many minutes without you"), &[after(tr("Never"), 0), after("1", 1), after("2", 2), after("5", 5), after("10", 10)]);
    l.note(tr("How the strip hides, and how its line fades out, is under Strip."));
}

fn omarchy(l: &mut Rows) {
    let cfg = &l.st().cfg;
    l.section(tr("What Hyprisle does while it runs"));
    l.toggle("replace_bar", tr("Bar"), tr("Hides the bar of Omarchy"), cfg.replace_bar);
    l.toggle("replace_dock", tr("Dock"), tr("Switches the dock of Omarchy off"), cfg.replace_dock);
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
            let canvas = r.begin_recording(skia_safe::Rect::from_wh(612.0, 2000.0), false);
            let painter = crate::draw::paint::Painter { canvas, fonts: &fonts, size: (612.0, 2000.0) };
            let mut ui = Ui::new(&painter, st);
            let (dry, wet) = (fill(&mut ui, 612.0, true), fill(&mut ui, 612.0, false));
            assert_eq!(dry, wet, "{p:?}");
            assert!(ui.out.spots.iter().all(|s| s.r.x >= 0.0 && s.r.right() <= 612.0), "{p:?}");
            all.extend(ui.out.spots.iter().map(|s| s.act.clone()));
        }
        all
    }
    #[test]
    fn every_setting_has_a_row_and_every_choice_is_valid() {
        let mut st = state();
        let mut all = all_acts(&mut st);
        for k in crate::config::KEYS {
            let sets = |a: &Act| matches!(a, Act::Set(key, _) | Act::Choose(key) | Act::Slide(Slide::Amount(key)) if *key == k) || k == "name" && *a == Act::Field(Field::Name);
            assert!(all.iter().any(sets), "{k}");
        }
        // And what is in the lists to choose from.
        for key in ["language", "font"] {
            st.choice = Some((key, 0.0));
            let fonts = Fonts::new("");
            let mut r = skia_safe::PictureRecorder::new();
            let canvas = r.begin_recording(skia_safe::Rect::from_wh(300.0, 2000.0), false);
            let painter = crate::draw::paint::Painter { canvas, fonts: &fonts, size: (300.0, 2000.0) };
            let mut ui = Ui::new(&painter, &st);
            draw_choices(&mut ui);
            assert!(ui.out.spots.len() > 1 || key == "font", "{key}");
            all.extend(ui.out.spots.iter().map(|s| s.act.clone()));
        }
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
    fn a_slider_sets_full_steps() {
        let mut st = state();
        for (key, v, is) in [("glass", 0.5, Value::from(0.63)), ("shadows", 0.52, 50.into()), ("gap", 0.0, 2.into()), ("line_seconds", 1.0, 10.into())] {
            assert_eq!(crate::config::Config::at(key, v), is, "{key}");
            assert_eq!(st.set(key, is.clone()).len(), 1, "{key}");
        }
        assert!((st.cfg.amount("glass") - 0.5).abs() < 0.02 && st.cfg.amount("line_seconds") == 1.0);
    }
    #[test]
    fn a_list_to_choose_from_opens_and_closes() {
        let mut st = state();
        st.act(Act::Settings(Page::General));
        st.act(Act::Choose("language"));
        assert!(st.choice.is_some());
        st.act(Act::None);
        assert!(st.choice.is_some(), "a click beside its lines does nothing");
        st.act(Act::Set("language", "de".into()));
        assert!(st.choice.is_none() && st.cfg.language == "de");
        st.act(Act::Choose("font"));
        st.act(Act::Choose("font"));
        assert!(st.choice.is_none());
    }
    #[test]
    fn starting_over_asks_first() {
        let mut st = state();
        (st.follow, st.cfg.shift) = (true, true);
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
        let canvas = r.begin_recording(skia_safe::Rect::from_wh(612.0, 2000.0), false);
        let painter = crate::draw::paint::Painter { canvas, fonts: &fonts, size: (612.0, 2000.0) };
        let mut ui = Ui::new(&painter, &st);
        fill(&mut ui, 612.0, false);
        let (pages, rows): (Vec<_>, Vec<_>) = ui.out.spots.iter().map(|s| s.act.clone()).partition(|a| matches!(a, Act::Settings(_)));
        assert!(pages == [Act::Settings(Page::Pill)] && !rows.is_empty() && rows.iter().all(|a| matches!(a, Act::Set("volume", _))), "{pages:?} {rows:?}");
        drop(ui);
        st.act(Act::Close);
        assert!(!st.drafts.contains_key(&Field::Find));
    }
}
