//! The menu of Omarchy and the programs, in the panel that grows from the first pill. Typing
//! turns it into a search.
use crate::draw::color::Color;
use crate::draw::paint::{Align, TextStyle};
use crate::draw::signs::Sign;
use crate::draw::ui::{Kind, List, Ui};
use crate::draw::{rect, Rect};
use crate::logic::i18n::tr;
use crate::logic::menu::{self, Item, Menu, Row};
use crate::sources::menu::{Ask, Told};
use crate::state::{Act, Effect, Field, Panel, State};
use skia_safe::Image;
use std::collections::HashMap;

/// How many rows Page Up and Page Down go.
pub const PAGE: i64 = 6;
const W: f32 = 692.0;
/// A menu below the first one.
const NARROW: f32 = 420.0;
const PAD: f32 = 16.0;
const TOP: f32 = 42.0;
const ROW: f32 = 44.0;
const ROWS: usize = 9;
const SIDE: f32 = 220.0;
const CELL: (f32, f32) = (84.0, 86.0);
const FOOT: f32 = 20.0;
/// So many results are shown at once.
const MOST: usize = 60;

#[derive(Default)]
pub struct Start {
    /// Omarchy sends us its shortcuts.
    pub ours: bool,
    /// Only while it is open.
    menu: Option<Menu>,
    /// What it was opened with, the menu that is shown, and those before it.
    route: String,
    pub here: String,
    back: Vec<String>,
    /// The list, and the programs beside it.
    pub rows: Vec<Row>,
    pub apps: Vec<String>,
    /// What is chosen, and whether that is one of the programs.
    pub at: Option<usize>,
    pub grid: bool,
    /// "Uninstall it?"
    pub asking: Option<String>,
    /// Somebody still puts a list together.
    waits: bool,
    /// The search knows the lists that are not in the file.
    whole: bool,
    pictures: HashMap<String, Option<Image>>,
}
/// All programs are a menu of their own here, although Omarchy has an action for them.
fn opens(i: &Item) -> bool {
    i.opens() || i.provider == "apps"
}
impl Start {
    pub fn chosen(&self) -> Option<&str> {
        let at = self.at?;
        if self.grid {
            self.apps.get(at).map(String::as_str)
        } else {
            self.rows.get(at).map(|r| r.id.as_str())
        }
    }
    fn item(&self, id: &str) -> Option<&Item> {
        self.menu.as_ref()?.get(id)
    }
    fn dim(&self, id: &str) -> bool {
        self.menu.as_ref().is_some_and(|m| m.dim(id))
    }
    pub fn is_app(&self, id: &str) -> bool {
        self.item(id).is_some_and(|i| i.kind == menu::Kind::App)
    }
    /// It leads to another list.
    pub fn leads(&self, id: &str) -> bool {
        self.item(id).is_some_and(opens)
    }
    pub fn alt(&self, id: &str) -> Option<&Item> {
        self.menu.as_ref()?.alt(id)
    }
    /// How many programs are next to each other.
    fn columns(&self) -> usize {
        let w = if self.rows.is_empty() { W - 2.0 * PAD } else { W - 2.0 * PAD - SIDE - 14.0 };
        (w / CELL.0) as usize
    }
    /// Where the chosen one is in its list.
    pub fn place(&self) -> Option<(List, Rect)> {
        let at = self.at?;
        Some(if self.grid { (List::Grid, rect(0.0, (at / self.columns()) as f32 * CELL.1, 0.0, CELL.1)) } else { (List::Start, rect(0.0, at as f32 * ROW, 0.0, ROW)) })
    }
    /// From here on the next one that can be chosen, round to the other end.
    fn free(&self, from: usize, back: bool) -> Option<usize> {
        let n = self.rows.len();
        (0..n).map(|k| if back { (from + n - k) % n } else { (from + k) % n }).find(|i| !self.dim(&self.rows[*i].id))
    }
    /// The pointer or a key has come to this one. Whether that is a change.
    pub fn choose(&mut self, id: &str) -> bool {
        let before = (self.grid, self.at);
        if let Some(i) = self.rows.iter().position(|r| r.id == id) {
            if !self.dim(id) {
                (self.grid, self.at) = (false, Some(i));
            }
        } else if let Some(i) = self.apps.iter().position(|a| a == id) {
            (self.grid, self.at) = (true, Some(i));
        }
        before != (self.grid, self.at)
    }
    /// So many to the right, and so many down.
    pub fn step(&mut self, x: i64, y: i64) {
        if !self.grid {
            let Some(at) = self.at.filter(|_| !self.rows.is_empty()) else { return };
            let last = self.rows.len() as i64 - 1;
            let to = match y {
                1 if at as i64 == last => 0,
                -1 if at == 0 => last,
                _ => (at as i64).saturating_add(y).clamp(0, last),
            };
            self.at = self.free(to as usize, y < 0);
            return;
        }
        let (n, wide) = (self.apps.len() as i64, self.columns() as i64);
        let at = self.at.unwrap_or(0) as i64;
        if x < 0 && at % wide == 0 && !self.rows.is_empty() {
            return self.other_side();
        }
        let to = at + x + y.clamp(-n, n) * wide;
        // The last row may be a short one.
        let to = if y > 0 && to >= n && at / wide < (n - 1) / wide { n - 1 } else { to };
        if (0..n).contains(&to) {
            self.at = Some(to as usize);
        } else if y.abs() > 1 {
            self.at = Some(if y < 0 { at % wide } else { n - 1 } as usize);
        }
    }
    /// From the menu to the programs beside it, and back.
    pub fn other_side(&mut self) {
        if !self.rows.is_empty() && !self.apps.is_empty() {
            self.grid = !self.grid;
            self.at = if self.grid { Some(0) } else { self.free(0, false) };
        }
    }
}

impl State {
    fn sought(&self) -> &str {
        self.drafts.get(&Field::Start).map_or("", |t| t.text.trim())
    }
    /// Omarchy wants its menu to open at this place, or close if it is there already.
    pub fn start_called(&mut self, route: &str, menu: Menu) -> Vec<Effect> {
        let mut id = menu.resolve(route);
        let open = self.open == Some(Panel::Start);
        if open && self.start.route == id {
            return self.act(Act::Close);
        }
        let found = menu.get(&id);
        if found.is_some_and(|i| !opens(i)) {
            return self.leave(Effect::Menu(Ask::Run(id)));
        }
        let route = std::mem::take(&mut id);
        let here = menu.get(&route).map_or("root", Item::leads).to_string();
        let mut done = if open { vec![] } else { self.act(Act::Open(Panel::Start)) };
        let s = &mut self.start;
        (s.menu, s.route, s.asking, s.whole) = (Some(menu), route, None, false);
        s.back.clear();
        self.field = Some(Field::Start);
        done.extend(self.enter(here));
        done
    }
    /// What only the shell of Omarchy knows has changed. `false`: nobody looks.
    pub fn start_news(&mut self, text: &str) -> Option<Vec<Effect>> {
        let open = self.open == Some(Panel::Start);
        let m = self.start.menu.as_mut().filter(|_| open)?;
        m.tell(text);
        self.start.waits = false;
        Some(self.list_start(false))
    }
    pub fn close_start(&mut self) {
        self.start = Start { ours: self.start.ours, ..Default::default() };
        self.drafts.remove(&Field::Start);
    }
    pub fn start_told(&mut self, t: Told) {
        match t {
            Told::Ours(on) => self.start.ours = on,
            Told::Pictures(all) if self.open == Some(Panel::Start) => self.start.pictures.extend(all),
            Told::Pictures(_) => {}
        }
    }
    fn enter(&mut self, id: String) -> Vec<Effect> {
        self.drafts.remove(&Field::Start);
        let s = &mut self.start;
        let provider = s.item(&id).map(|i| i.provider.clone()).unwrap_or_default();
        s.waits = !provider.is_empty() && provider != "apps";
        let mut done = if s.waits { vec![Effect::Menu(Ask::Fill(id.clone()))] } else { vec![] };
        s.here = id;
        done.extend(self.list_start(true));
        done
    }
    /// Something else is looked for.
    pub fn search_start(&mut self) -> Vec<Effect> {
        let mut done = vec![];
        self.start.asking = None;
        if !self.sought().is_empty() && !std::mem::replace(&mut self.start.whole, true) {
            done.push(Effect::Menu(Ask::Fill(String::new())));
        }
        done.extend(self.list_start(true));
        done
    }
    /// Put the lists together. `fresh`: begin at the top, otherwise the same one stays chosen.
    fn list_start(&mut self, fresh: bool) -> Vec<Effect> {
        let words = self.sought().to_string();
        let s = &mut self.start;
        let Some(m) = &s.menu else { return vec![] };
        let kept = s.chosen().filter(|_| !fresh && s.at != Some(0)).map(String::from);
        let all = |id: &str| m.list(id).into_iter().map(|r| r.id).collect::<Vec<_>>();
        let (rows, apps) = match s.here.as_str() {
            here if !words.is_empty() => (m.find(here, &words), vec![]),
            "apps" => (vec![], all("apps")),
            "root" => (m.list("root"), all("apps")),
            here => (m.list(here), vec![]),
        };
        (s.rows, s.apps) = (rows, apps);
        s.rows.truncate(MOST);
        if fresh || s.rows.is_empty() || s.apps.is_empty() {
            s.grid = s.rows.is_empty();
        }
        if !kept.is_some_and(|id| s.choose(&id) || s.chosen() == Some(&id)) {
            s.at = if s.grid { (!s.apps.is_empty()).then_some(0) } else { s.free(0, false) };
        }
        let ids: Vec<String> = s.apps.iter().chain(s.rows.iter().map(|r| &r.id)).filter(|id| s.is_app(id) && !s.pictures.contains_key(*id)).cloned().collect();
        if ids.is_empty() {
            return vec![];
        }
        // Nobody asks twice.
        s.pictures.extend(ids.iter().map(|id| (id.clone(), None)));
        let ask = ids.into_iter().filter_map(|id| s.item(&id).map(|i| (id.clone(), i.picture.clone()))).collect();
        vec![Effect::Menu(Ask::Pictures(ask))]
    }
    pub fn start_act(&mut self, a: Act) -> Vec<Effect> {
        let s = &mut self.start;
        match a {
            Act::Pick(id) => {
                let Some(i) = s.item(&id).filter(|_| !s.dim(&id)) else { return vec![] };
                if opens(i) {
                    let to = i.leads().to_string();
                    s.back.push(s.here.clone());
                    return self.enter(to);
                }
                let ask = if i.kind == menu::Kind::App { Ask::App(id) } else { Ask::Run(id) };
                self.leave(Effect::Menu(ask))
            }
            Act::StartBack => {
                if s.asking.take().is_some() || s.here == "root" {
                    return vec![];
                }
                let from = s.here.clone();
                let to = s.back.pop().or_else(|| s.item(&from).map(|i| i.parent.clone())).filter(|p| s.item(p).is_some()).unwrap_or("root".into());
                let done = self.enter(to);
                // One is where one was.
                self.start.choose(&from);
                done
            }
            Act::AppAway(id) => {
                if s.asking.as_deref() != Some(&id) {
                    s.asking = s.is_app(&id).then_some(id);
                    return vec![];
                }
                self.leave(Effect::Menu(Ask::Remove(id)))
            }
            Act::AppStays => {
                s.asking = None;
                vec![]
            }
            _ => vec![],
        }
    }
}

// ---------- the view ----------

pub fn size(st: &State) -> (f32, f32) {
    let s = &st.start;
    let wide = !st.sought().is_empty() || ["root", "apps", ""].contains(&s.here.as_str());
    let rows = if wide { ROWS } else { s.rows.len().clamp(3, ROWS) };
    (if wide { W } else { NARROW }, (PAD + TOP + 12.0 + rows as f32 * ROW + 10.0 + FOOT + PAD - 2.0).min(st.room))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let s = &st.start;
    let mut a = ui.p.area().inset(PAD, PAD);
    let top = a.cut_top(TOP);
    a.cut_top(12.0);
    ui.p.fill(top, 14.0, c.raised);
    ui.spot(top, None, Act::Field(Field::Start));
    let mut f = top.inset(14.0, 0.0);
    let sign = f.cut_left(18.0);
    f.cut_left(9.0);
    let title = s.menu.as_ref().map_or("", |m| m.title(&s.here));
    if ["root", ""].contains(&s.here.as_str()) {
        ui.icon(Sign::Search, sign, 17.0, c.dim);
        ui.edit(f, Field::Start, tr("Search apps and settings"), 14.5);
    } else {
        ui.icon_button(sign.center(30.0, 30.0), Sign::Left, Act::StartBack);
        ui.edit(f, Field::Start, &format!("{title}…"), 14.5);
    }
    let foot = a.cut_bottom(FOOT);
    a.cut_bottom(8.0);
    hints(ui, foot);
    if s.menu.is_none() {
        return;
    }
    if let Some(id) = &s.asking {
        return ask(ui, a, id);
    }
    let tall = s.rows.len() as f32 * ROW;
    if !st.sought().is_empty() {
        let Some(id) = s.chosen().or(s.rows.first().map(|r| r.id.as_str())) else {
            return ui.empty(a, Sign::Search, tr("Nothing found"), st.sought());
        };
        let card = a.cut_right((a.w * 0.4).round());
        a.cut_right(12.0);
        ui.out.lists.push((List::Start, a, tall));
        return closer(ui, id, card);
    }
    if s.rows.is_empty() && s.apps.is_empty() {
        return if s.waits { ui.center("…", a, 18.0, 600, c.faint) } else { ui.empty(a, Sign::App, tr("Nothing here"), "") };
    }
    if !s.rows.is_empty() {
        let mut list = a;
        if !s.apps.is_empty() {
            list = a.cut_left(SIDE);
            a.cut_left(14.0);
        }
        ui.out.lists.push((List::Start, list, tall));
    }
    if !s.apps.is_empty() {
        ui.out.lists.push((List::Grid, a, s.apps.len().div_ceil(s.columns()) as f32 * CELL.1));
    }
}
fn hints(ui: &mut Ui, r: Rect) {
    let s = &ui.st.start;
    if s.asking.is_some() {
        return ui.hints(r, &[("Shift + Del", tr("Uninstall")), ("Esc", tr("Keep"))]);
    }
    let mut all = vec![];
    if let Some(id) = s.chosen() {
        all.push(("Enter", tr("Open")));
        if let Some(o) = s.alt(id) {
            all.push(("Alt + Enter", o.label.as_str()));
        }
        if s.is_app(id) {
            all.push(("Del", tr("Uninstall")));
        }
    }
    if !s.rows.is_empty() && !s.apps.is_empty() {
        all.push(("Tab", if s.grid { tr("Menu") } else { tr("Apps") }));
    }
    if s.here != "root" && ui.st.sought().is_empty() {
        all.push(("⌫", tr("Back")));
    }
    all.push(("Esc", tr("Close")));
    ui.hints(r, &all);
}
fn ask(ui: &mut Ui, a: Rect, id: &str) {
    let name = ui.st.start.item(id).map_or("", |i| i.label.as_str());
    let a = a.center(340.0, 150.0);
    ui.empty(rect(a.x, a.y, a.w, 92.0), Sign::Delete, tr("Uninstall this app?"), name);
    let b = rect(a.x, a.y + 108.0, a.w, 36.0).columns(2, 10.0);
    ui.button(b[0], None, tr("Keep"), Kind::Primary, Act::AppStays);
    ui.button(b[1], None, tr("Uninstall"), Kind::Normal, Act::AppAway(id.into()));
}

/// The picture of a program, or the sign of an entry.
fn face(ui: &Ui, i: &Item, r: Rect, side: f32, col: Color) {
    let c = ui.c;
    if i.kind == menu::Kind::App {
        let r = r.center(side, side);
        return match ui.st.start.pictures.get(&i.id) {
            Some(Some(p)) => ui.p.image(p, r, 0.0),
            _ => {
                // The first letter stands in for it.
                ui.p.fill(r, side * 0.28, c.track);
                ui.center(&i.label.chars().take(1).collect::<String>().to_uppercase(), r, side * 0.46, 600, c.text);
            }
        };
    }
    match i.icon.chars().next() {
        // What the fonts for signs have. Anything else is a letter, a flag, a face.
        Some(s) if matches!(s as u32, 0xE000..=0xF8FF | 0xF0000..) => ui.sign(Sign::of(s), r, side * 0.72, col),
        Some(_) => ui.center(i.icon.trim(), r.inset(-8.0, 0.0), side * 0.6, 400, col),
        None => {}
    }
}

pub fn draw_list(ui: &mut Ui) {
    let (st, c, w) = (ui.st, ui.c, ui.p.area().w);
    let s = &st.start;
    let mut deeper = s.rows.first().is_some_and(|r| r.deeper);
    for (n, row) in s.rows.iter().enumerate() {
        let Some(i) = s.item(&row.id) else { continue };
        let q = rect(1.0, n as f32 * ROW, w - 2.0, ROW).inset(0.0, 1.5);
        if row.deeper && !deeper {
            // Here begins what is further down.
            deeper = true;
            ui.p.fill(rect(q.x + 12.0, q.y - 2.0, q.w - 24.0, 1.0), 0.5, c.track);
        }
        let dim = s.dim(&row.id);
        let ink = if dim { c.faint } else { c.text };
        ui.spot(q, None, if dim { Act::None } else { Act::Pick(row.id.clone()) }).alt = Some(Act::StartBack);
        if !s.grid && s.at == Some(n) {
            ui.p.fill(q, 13.0, c.card);
            ui.out.ring = Some((q, 13.0));
        }
        let mut r = q.inset(8.0, 0.0);
        face(ui, i, r.cut_left(30.0), 26.0, if dim { c.faint } else { c.accent });
        r.cut_left(10.0);
        if opens(i) {
            ui.icon(Sign::Right, r.cut_right(18.0), 16.0, c.faint);
        }
        if s.menu.as_ref().is_some_and(|m| m.marked(&row.id)) {
            ui.p.check(r.cut_right(20.0).center(18.0, 18.0), 2.0, if dim { c.faint } else { c.accent });
        }
        if row.detail.is_empty() {
            ui.text(&i.label, r, 13.5, 400, ink);
            continue;
        }
        ui.text(&i.label, rect(r.x, r.cy() - 17.0, r.w, 18.0), 13.0, 600, ink);
        ui.text(&row.detail, rect(r.x, r.cy() + 1.0, r.w, 15.0), 11.0, 400, if dim { c.faint } else { c.dim });
    }
}
pub fn draw_grid(ui: &mut Ui) {
    let (st, c, w) = (ui.st, ui.c, ui.p.area().w);
    let s = &st.start;
    let wide = s.columns();
    for (n, id) in s.apps.iter().enumerate() {
        let Some(i) = s.item(id) else { continue };
        let r = rect((n % wide) as f32 * w / wide as f32, (n / wide) as f32 * CELL.1, w / wide as f32, CELL.1).inset(1.5, 1.5);
        ui.spot(r, None, Act::Pick(id.clone())).alt = Some(Act::StartBack);
        if s.grid && s.at == Some(n) {
            ui.p.fill(r, 15.0, c.card);
            ui.out.ring = Some((r, 15.0));
        }
        face(ui, i, rect(r.x, r.y + 11.0, r.w, 38.0), 38.0, c.text);
        ui.center(&i.label, rect(r.x + 4.0, r.bottom() - 27.0, r.w - 8.0, 18.0), 11.5, 400, c.text);
    }
}
/// A closer look at what the search has found.
fn closer(ui: &mut Ui, id: &str, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let s = &st.start;
    let Some(i) = s.item(id) else { return };
    ui.p.fill(a, 18.0, c.card);
    let mut a = a.inset(14.0, 14.0);
    let mut row = a.cut_bottom(36.0);
    if i.kind == menu::Kind::App {
        ui.icon_button(row.cut_right(36.0).center(34.0, 34.0), Sign::Delete, Act::AppAway(id.into()));
        row.cut_right(6.0);
    }
    ui.button(row, None, tr("Open"), Kind::Primary, Act::Pick(id.into()));
    if let Some(o) = s.alt(id) {
        a.cut_bottom(8.0);
        let (r, label, to) = (a.cut_bottom(36.0), o.label.clone(), o.id.clone());
        ui.button(r, None, &label, Kind::Normal, Act::Pick(to));
    }
    a.cut_bottom(8.0);
    let about = &i.description;
    let path = s.rows.iter().find(|r| r.id == id).map(|r| r.detail.as_str()).filter(|d| d != about).unwrap_or("");
    let h = if about.is_empty() { 0.0 } else { ui.p.fonts.measure(about, 12.5, 400, Some(a.w)).1.min(90.0) };
    let mut a = a.center(a.w, (76.0 + 16.0 + 24.0 + 20.0 + 10.0 + h).min(a.h));
    let pic = a.cut_top(76.0);
    if i.kind == menu::Kind::App {
        face(ui, i, pic, 72.0, c.text);
    } else {
        ui.p.fill(pic.center(72.0, 72.0), 20.0, c.track);
        face(ui, i, pic, 46.0, c.accent);
    }
    a.cut_top(16.0);
    ui.center(&i.label, a.cut_top(24.0), 17.0, 600, c.text);
    ui.center(path, a.cut_top(20.0), 12.0, 400, c.dim);
    a.cut_top(10.0);
    ui.p.text(about, a, TextStyle { size: 12.5, weight: 400, align: Align::Center, color: c.dim, wrap: true });
}

/// For the views that are drawn without a desktop, and for tests. The programs are made up.
pub fn sample(st: &mut State, menu: Option<Menu>) {
    const FILE: &str = r#"{
        "apps": {"icon":"󰀻","label":"Apps","provider":"apps","action":"x"},
        "setup": {"icon":"󰒓","label":"Setup","aliases":["settings"]},
        "setup.font": {"icon":"󰛖","label":"Font","provider":"fonts"},
        "setup.dns": {"icon":"󰇖","label":"DNS","description":"Who finds the names of sites","action":"dns"},
        "install": {"icon":"󰉉","label":"Install"},
        "install.editor": {"icon":"󰷈","label":"Editor","disabled":"x","action":"a"},
        "install.browser": {"icon":"󰖟","label":"Browser","action":"b"},
        "system": {"icon":"󰐥","label":"System"},
        "system.reboot": {"icon":"󰜉","label":"Reboot","alt":"system.firmware","action":"r"},
        "system.firmware": {"icon":"󰘚","label":"Reboot to BIOS","action":"f"}
    }"#;
    let mut m = menu.or_else(|| Menu::read(FILE, "", "")).expect("a menu");
    let names = [
        ("Browser", "google-chrome"),
        ("Calculator", ""),
        ("Camera", ""),
        ("Files", "org.gnome.Nautilus"),
        ("Harbour Map", ""),
        ("Letters", ""),
        ("Lighthouse", ""),
        ("Music", ""),
        ("Notes", "obsidian"),
        ("Paint", ""),
        ("Pictures", ""),
        ("Terminal", "foot"),
        ("Tides", ""),
        ("Weather", ""),
    ];
    let rows: Vec<String> = names
        .iter()
        .map(|(n, _)| format!(r#"{{"id":"apps.{n}","parent":"apps","kind":"app","label":"{n}","description":"{}","appIcon":"x"}}"#, if *n == "Terminal" { "Commands" } else { "" }))
        .collect();
    m.tell(&format!(r#"{{"dim":["install.editor"],"rows":[{}]}}"#, rows.join(",")));
    st.start_called("root", m);
    let pictures = names.iter().map(|(n, class)| (format!("apps.{n}"), st.apps.get(*class).and_then(|a| a.icon.clone())));
    st.start_told(Told::Pictures(pictures.collect()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::state;

    pub fn open() -> State {
        let mut st = state();
        sample(&mut st, None);
        st
    }
    fn typed(st: &mut State, t: &str) -> Vec<Effect> {
        st.drafts.entry(Field::Start).or_default().insert(t);
        st.search_start()
    }
    fn run(id: &str) -> Vec<Effect> {
        vec![Effect::Menu(Ask::Run(id.into()))]
    }
    fn again(st: &State) -> Menu {
        let mut other = state();
        sample(&mut other, None);
        let _ = st;
        other.start.menu.take().unwrap()
    }
    #[test]
    fn down_into_a_menu_and_back() {
        let mut st = open();
        assert_eq!((st.start.here.as_str(), st.start.chosen(), st.start.apps.len()), ("root", Some("apps"), 14));
        assert!(st.act(Act::Pick("install".into())).is_empty());
        assert_eq!(st.start.chosen(), Some("install.browser"), "the first one is there already");
        assert!(st.act(Act::Pick("install.editor".into())).is_empty() && st.open.is_some());
        st.act(Act::StartBack);
        assert_eq!((st.start.here.as_str(), st.start.chosen()), ("root", Some("install")));
        st.act(Act::StartBack);
        assert_eq!(st.act(Act::Pick("install.browser".into())), run("install.browser"));
        assert!(st.open.is_none() && st.start.menu.is_none() && st.start.pictures.is_empty(), "nothing stays");
        assert!(st.start_news("{}").is_none(), "nobody looks");
    }
    #[test]
    fn a_shortcut_leads_to_its_place_and_closes_it_again() {
        let mut st = open();
        let m = again(&st);
        assert!(st.start_called("settings", m).is_empty());
        assert_eq!((st.start.here.as_str(), st.start.back.len()), ("setup", 0));
        st.act(Act::StartBack);
        assert_eq!(st.start.here, "root");
        let m = again(&st);
        st.start_called("setup", m);
        assert!(st.open.is_none(), "the same one closes it");
        let m = again(&st);
        assert_eq!(st.start_called("setup.dns", m), run("setup.dns"));
        assert!(st.open.is_none());
        let m = again(&st);
        st.start_called("nowhere", m);
        assert_eq!(st.start.here, "root");
    }
    #[test]
    fn searching_and_starting() {
        let mut st = open();
        let all = typed(&mut st, "e");
        assert_eq!(all, [Effect::Menu(Ask::Fill(String::new()))], "the lists that are not in the file are needed now");
        assert!(typed(&mut st, "di").is_empty() && st.start.rows.is_empty(), "what is there already is not found");
        st.drafts.remove(&Field::Start);
        typed(&mut st, "term");
        assert_eq!(st.start.chosen(), Some("apps.Terminal"));
        assert_eq!(st.act(Act::Pick("apps.Terminal".into())), [Effect::Menu(Ask::App("apps.Terminal".into()))]);
    }
    #[test]
    fn a_list_that_comes_later() {
        let mut st = open();
        assert_eq!(st.act(Act::Pick("setup.font".into())), [Effect::Menu(Ask::Fill("setup.font".into()))]);
        assert!(st.start.waits && st.start.rows.is_empty());
        let row = |n: &str| format!(r#"{{"id":"setup.font.{n}","parent":"setup.font","kind":"action","label":"{n}"}}"#);
        st.start_news(&format!(r#"{{"rows":[{},{}]}}"#, row("a"), row("b")));
        st.start.choose("setup.font.b");
        st.start_news(&format!(r#"{{"on":["setup.font.b"],"rows":[{},{},{}]}}"#, row("0"), row("a"), row("b")));
        assert_eq!((st.start.chosen(), st.start.at), (Some("setup.font.b"), Some(2)), "one stays where one was");
    }
    #[test]
    fn uninstalling_only_after_a_question() {
        let mut st = open();
        let away = Act::AppAway("apps.Paint".into());
        assert!(st.act(away.clone()).is_empty() && st.start.asking.is_some());
        st.act(Act::AppStays);
        assert!(st.act(away.clone()).is_empty());
        assert_eq!(st.act(away), [Effect::Menu(Ask::Remove("apps.Paint".into()))]);
        let mut st = open();
        st.act(Act::AppAway("system.reboot".into()));
        assert!(st.start.asking.is_none(), "only programs can go");
    }
    #[test]
    fn the_keys_go_through_both_lists() {
        let mut st = open();
        let s = &mut st.start;
        s.step(0, -1);
        assert_eq!(s.chosen(), Some("system"), "round to the other end");
        s.other_side();
        assert_eq!((s.chosen(), s.columns()), (Some("apps.Browser"), 5));
        s.step(1, 0);
        s.step(0, 1);
        assert_eq!(s.chosen(), Some("apps.Lighthouse"));
        s.step(0, 1);
        s.step(0, 1);
        assert_eq!(s.chosen(), Some("apps.Terminal"), "it ends there");
        s.step(1, 0);
        s.step(1, 0);
        s.step(1, 0);
        assert_eq!(s.chosen(), Some("apps.Weather"));
        s.step(0, -99);
        assert_eq!(s.at, Some(3));
        for _ in 0..4 {
            s.step(-1, 0);
        }
        assert!(!s.grid && s.chosen() == Some("apps"));
        st.act(Act::Pick("apps".into()));
        assert!(st.start.grid && st.start.columns() == 7);
    }
}
