//! The list of what was copied, with a closer look at what is selected.
use crate::draw::color::Color;
use crate::draw::paint::{Align, TextStyle};
use crate::draw::signs::Sign;
use crate::draw::ui::{Kind, List, Ui};
use crate::draw::{rect, Rect};
use crate::logic::i18n::{plural, tr};
use crate::logic::stash::{Picture, Sort, Stash, StashItem, StashKind};
use crate::sources::clips::{Ask, Clip, Told};
use crate::state::{Act, Effect, Field, Panel, State};
use skia_safe::Image;
use std::collections::HashMap;

/// So many are shown at once. Whoever wants an older one types a word of it.
pub const MOST: usize = 100;
/// How many rows Page Up and Page Down go.
pub const PAGE: i64 = 6;

const W: f32 = 760.0;
const PAD: f32 = 16.0;
const TOP: f32 = 42.0;
const LIST: f32 = 432.0;
const ROW: f32 = 54.0;
const FOOT: f32 = 20.0;

#[derive(Default)]
pub struct Clips {
    /// Omarchy sends us its shortcut.
    pub ours: bool,
    /// Only while the list is open.
    stash: Stash,
    more: HashMap<u64, (usize, String)>,
    ready: bool,
    pub sort: Sort,
    /// Those that fit what was typed, and the one that is selected.
    pub found: Vec<u64>,
    pub at: usize,
    /// "Delete everything?" has been asked.
    pub asking: bool,
    small: HashMap<String, (Image, Picture)>,
    large: Option<(String, Option<Image>)>,
}
impl Clips {
    pub fn chosen(&self) -> Option<&StashItem> {
        self.found.get(self.at).and_then(|id| self.stash.get(*id))
    }
    fn shown(&self) -> impl Iterator<Item = &StashItem> {
        self.found.iter().take(MOST).filter_map(|id| self.stash.get(*id))
    }
}

impl State {
    fn wanted(&self) -> &str {
        self.drafts.get(&Field::Clips).map_or("", |t| t.text.trim())
    }
    pub fn open_clips(&mut self) -> Vec<Effect> {
        self.drafts.remove(&Field::Clips);
        self.field = Some(Field::Clips);
        let c = &mut self.clips;
        (c.sort, c.at, c.asking) = (Sort::All, 0, false);
        vec![Effect::Clips(Ask::Load(c.small.keys().cloned().collect()))]
    }
    /// Nothing that was copied stays in the memory when nobody looks.
    pub fn close_clips(&mut self) {
        let c = &mut self.clips;
        (c.stash, c.more, c.found, c.large) = Default::default();
        (c.ready, c.asking) = (false, false);
        self.drafts.remove(&Field::Clips);
    }
    /// What was typed, or the part that is shown, is another one.
    pub fn find_clips(&mut self) -> Vec<Effect> {
        let words = self.wanted().to_string();
        let c = &mut self.clips;
        let on = c.found.get(c.at).copied();
        c.found = c.stash.find(&words, c.sort);
        c.at = on.and_then(|o| c.found.iter().take(MOST).position(|f| *f == o)).unwrap_or(c.at.min(c.last()));
        self.look_closer()
    }
    /// Get the picture of what is selected in a size that is worth looking at.
    fn look_closer(&mut self) -> Vec<Effect> {
        let c = &mut self.clips;
        let Some(face) = c.chosen().and_then(StashItem::face).map(String::from) else {
            c.large = None;
            return vec![];
        };
        if c.large.as_ref().is_some_and(|l| l.0 == face) {
            return vec![];
        }
        c.large = Some((face.clone(), None));
        vec![Effect::Clips(Ask::Large(face))]
    }
    pub fn choose_clip(&mut self, at: usize) -> Vec<Effect> {
        self.clips.at = at.min(self.clips.last());
        self.look_closer()
    }
    pub fn clips_told(&mut self, t: Told) -> Vec<Effect> {
        let open = self.open == Some(Panel::Clips);
        let c = &mut self.clips;
        match t {
            Told::Ours(on) => c.ours = on,
            Told::Copied => self.copied(),
            Told::Changed if open => return vec![Effect::Clips(Ask::Load(c.small.keys().cloned().collect()))],
            Told::All(all) if open => {
                c.more = all.iter().map(|x: &Clip| (x.item.id, (x.chars, x.when.clone()))).collect();
                c.stash.items = all.into_iter().map(|x| x.item).collect();
                let faces: Vec<String> = c.stash.items.iter().filter_map(|i| i.face().map(String::from)).collect();
                c.small.retain(|p, _| faces.contains(p));
                // Whoever is still at the top wants to see what is new.
                if c.at == 0 {
                    c.found.clear();
                }
                c.ready = true;
                return self.find_clips();
            }
            // Omarchy may still know what to do with it.
            Told::Failed if open => {
                let ours = c.ours;
                let mut done = self.act(Act::Close);
                if ours {
                    done.push(Effect::Clips(Ask::Own));
                }
                return done;
            }
            Told::Small(all) => c.small.extend(all.into_iter().map(|(p, i, about)| (p, (i, about)))),
            Told::Large(p, i) => {
                if let Some(l) = c.large.as_mut().filter(|l| l.0 == p) {
                    l.1 = i;
                }
            }
            Told::Changed | Told::All(_) | Told::Failed => {}
        }
        vec![]
    }
    pub fn clip_act(&mut self, a: Act) -> Vec<Effect> {
        let away = |st: &mut State, ask| {
            let mut done = st.act(Act::Close);
            done.push(Effect::Clips(ask));
            done
        };
        match a {
            Act::Clip(id) => {
                self.copies_itself();
                away(self, Ask::Paste(id))
            }
            Act::ClipCopy(id) => away(self, Ask::Copy(id)),
            Act::ClipOpen(id) => away(self, Ask::Open(id)),
            Act::ClipAway(id) => {
                // It is gone at once; Omarchy writes it down a moment later.
                self.clips.stash.remove(id);
                let mut done = vec![Effect::Clips(Ask::Away(id))];
                done.extend(self.find_clips());
                done
            }
            Act::ClipsClear if self.clips.stash.items.is_empty() => vec![],
            Act::ClipsClear if !self.clips.asking => {
                self.clips.asking = true;
                vec![]
            }
            Act::ClipsClear => {
                self.clips.asking = false;
                self.clips.stash.clear();
                let mut done = vec![Effect::Clips(Ask::Clear)];
                done.extend(self.find_clips());
                done
            }
            Act::ClipsKeep => {
                self.clips.asking = false;
                vec![]
            }
            Act::ClipsSort(s) => {
                (self.clips.sort, self.clips.at, self.clips.asking) = (s, 0, false);
                self.clips.found.clear();
                self.find_clips()
            }
            _ => vec![],
        }
    }
}
impl Clips {
    /// The place of the last one that is shown.
    pub fn last(&self) -> usize {
        self.found.len().min(MOST).saturating_sub(1)
    }
    pub fn next_sort(&self, back: bool) -> Sort {
        let at = Sort::ALL.iter().position(|s| *s == self.sort).unwrap_or(0);
        Sort::ALL[(at + if back { 3 } else { 1 }) % 4]
    }
}

// ---------- the view ----------

pub fn size(st: &State) -> (f32, f32) {
    (W, (PAD + TOP + 12.0 + LIST + 12.0 + FOOT + PAD - 2.0).min(st.room))
}
/// Where a row is in the list.
pub fn place(at: usize) -> Rect {
    rect(0.0, at as f32 * ROW, 0.0, ROW)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let k = &st.clips;
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut top = a.cut_top(TOP);
    a.cut_top(12.0);
    sorts(ui, top.cut_right(288.0));
    top.cut_right(10.0);
    if !k.stash.items.is_empty() {
        let b = top.cut_left(TOP);
        top.cut_left(10.0);
        ui.p.fill(b, 14.0, if k.asking { c.warn.alpha(0.3) } else { c.well });
        ui.icon(Sign::Delete, b, 17.0, c.dim);
        ui.spot(b, Some(14.0), if k.asking { Act::ClipsKeep } else { Act::ClipsClear });
    }
    ui.p.fill(top, 14.0, c.raised);
    let mut f = top.inset(14.0, 0.0);
    ui.icon(Sign::Search, f.cut_left(18.0), 17.0, c.dim);
    f.cut_left(9.0);
    ui.spot(top, None, Act::Field(Field::Clips));
    ui.edit(f, Field::Clips, tr("Search what you copied"), 14.5);

    let foot = a.cut_bottom(FOOT);
    a.cut_bottom(10.0);
    keys(ui, foot);
    if k.asking {
        return ask(ui, a);
    }
    let Some(chosen) = k.chosen() else {
        return match st.wanted() {
            // Not yet read, for a blink.
            _ if !k.ready => {}
            "" if k.sort == Sort::All => ui.empty(a, Sign::Clipboard, tr("Nothing here yet"), tr("What you copy waits here for you")),
            "" => ui.empty(a, Sign::Clipboard, tr("Nothing of this kind"), ""),
            words => ui.empty(a, Sign::Search, tr("Nothing found"), words),
        };
    };
    let side = a.cut_right((a.w * 0.44).round());
    a.cut_right(12.0);
    ui.out.lists.push((List::Clips, a, k.found.len().min(MOST) as f32 * ROW));
    closer(ui, chosen, side);
}

/// Everything, or only one kind.
fn sorts(ui: &mut Ui, r: Rect) {
    let c = ui.c;
    ui.p.fill(r, 14.0, c.well);
    let names = [tr("All"), tr("Pictures"), tr("Texts"), tr("Files")];
    for ((s, name), r) in Sort::ALL.into_iter().zip(names).zip(r.inset(3.0, 3.0).columns(4, 3.0)) {
        let on = s == ui.st.clips.sort;
        if on {
            ui.p.fill(r, 11.0, c.track);
        }
        ui.center(name, r.inset(4.0, 0.0), 12.5, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        ui.spot(r, Some(11.0), Act::ClipsSort(s));
    }
}
/// What the keys do, and how many there are.
fn keys(ui: &mut Ui, mut r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let n = st.clips.found.len();
    let count = if n > MOST { format!("{MOST} / {n}") } else { plural(n as u64, "item", "items") };
    if n > 0 {
        let w = ui.p.measure(&count, 11.5, 400) + 4.0;
        ui.right(&count, r.cut_right(w), 11.5, 400, c.faint);
    }
    let all: &[(&str, &str)] = match () {
        _ if st.clips.asking => &[("Shift + Del", tr("Delete everything")), ("Esc", tr("Keep"))],
        _ if n == 0 => &[("Esc", tr("Close"))],
        _ => &[("Enter", tr("Paste")), ("Shift + Enter", tr("Only copy")), ("Alt + Enter", tr("Open")), ("Tab", tr("Kind")), ("Del", tr("Delete")), ("Esc", tr("Close"))],
    };
    ui.hints(r, all);
}
fn ask(ui: &mut Ui, a: Rect) {
    let a = a.center(340.0, 150.0);
    ui.empty(rect(a.x, a.y, a.w, 92.0), Sign::Delete, tr("Delete everything you copied?"), tr("It cannot be brought back"));
    let b = rect(a.x, a.y + 108.0, a.w, 36.0).columns(2, 10.0);
    ui.button(b[0], None, tr("Keep"), Kind::Primary, Act::ClipsKeep);
    ui.button(b[1], None, tr("Delete"), Kind::Normal, Act::ClipsClear);
}

pub fn draw_list(ui: &mut Ui) {
    let st = ui.st;
    let w = ui.p.area().w;
    for (n, i) in st.clips.shown().enumerate() {
        row(ui, i, rect(1.0, n as f32 * ROW, w - 2.0, ROW).inset(0.0, 1.5), n == st.clips.at);
    }
}
fn row(ui: &mut Ui, i: &StashItem, q: Rect, on: bool) {
    let c = ui.c;
    let s = ui.spot(q, None, Act::Clip(i.id));
    (s.alt, s.middle) = (Some(Act::ClipCopy(i.id)), Some(Act::ClipAway(i.id)));
    let mut r = q.inset(5.0, 0.0);
    tile(ui, i, r.cut_left(41.0).center(41.0, 41.0), 10.0);
    r.cut_left(12.0);
    r.cut_right(6.0);
    if on {
        ui.out.ring = Some((q, 14.0));
        // What can be done with it without going to the other side.
        for (glyph, act) in [(Sign::Delete, Act::ClipAway(i.id)), (Sign::Copy, Act::ClipCopy(i.id))] {
            ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), glyph, act);
        }
        r.cut_right(4.0);
    }
    let sub = about(ui.st, i);
    let weight = if matches!(i.kind, StashKind::Text(_)) { 400 } else { 600 };
    if sub.is_empty() {
        return ui.text(&title(i), r, 13.0, weight, c.text);
    }
    ui.text(&title(i), rect(r.x, r.cy() - 18.0, r.w, 19.0), 13.0, weight, c.text);
    ui.text(&sub, rect(r.x, r.cy() + 1.0, r.w, 16.0), 11.5, 400, c.dim);
}

fn weight(bytes: u64) -> String {
    match bytes {
        ..1_000_000 => format!("{} KB", bytes.div_ceil(1000)),
        _ => format!("{:.1} MB", bytes as f64 / 1e6),
    }
}
fn base(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or(path)
}
fn title(i: &StashItem) -> String {
    match &i.kind {
        StashKind::Text(_) => match i.link() {
            Some(l) => l.split_once("://").map_or(l, |x| x.1).trim_start_matches("www.").trim_end_matches('/').to_string(),
            None => i.line(),
        },
        StashKind::Files(f) if f.len() > 1 => format!("{} +{}", base(&f[0]), f.len() - 1),
        StashKind::Files(f) => f.first().map(|f| base(f).to_string()).unwrap_or_default(),
        StashKind::Image(_) if i.shot() => tr("Screenshot").into(),
        StashKind::Image(_) => tr("Picture").into(),
        StashKind::Code { code, .. } => code.clone(),
    }
}
/// A few words more, as far as there is something to say.
fn about(st: &State, i: &StashItem) -> String {
    let more = st.clips.more.get(&i.id);
    match &i.kind {
        StashKind::Image(p) => {
            let size = st.clips.small.get(p).map(|(_, p)| format!("{} × {}", p.w, p.h));
            [more.map(|m| m.1.clone()), size].into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
        }
        StashKind::Files(f) => f.first().and_then(|f| f.rsplit_once('/')).map(|(dir, _)| base(dir).to_string()).unwrap_or_default(),
        StashKind::Text(_) => match more.map_or(0, |m| m.0) {
            n if n > 60 && i.link().is_none() => plural(n as u64, "character", "characters"),
            _ => String::new(),
        },
        StashKind::Code { .. } => String::new(),
    }
}
/// The small picture of it: itself, its colour, or a sign.
fn tile(ui: &Ui, i: &StashItem, r: Rect, radius: f32) {
    let c = ui.c;
    let sign = match &i.kind {
        _ if i.face().is_some() => match i.face().and_then(|p| ui.st.clips.small.get(p)) {
            Some((b, _)) => return ui.p.image(b, r, radius),
            None => Sign::Picture,
        },
        StashKind::Text(_) if i.link().is_some() => Sign::Link,
        StashKind::Text(_) => match i.color() {
            Some(col) => return ui.p.fill(r, radius, col),
            None => Sign::Text,
        },
        StashKind::Files(f) if f.len() > 1 => Sign::Files,
        StashKind::Files(_) => Sign::File,
        StashKind::Image(_) => Sign::Picture,
        StashKind::Code { .. } => Sign::Text,
    };
    ui.p.fill(r, radius, c.track);
    ui.icon(sign, r, (r.h * 0.44).min(28.0), c.dim);
}

/// A closer look at what is selected, and what can be done with it.
fn closer(ui: &mut Ui, i: &StashItem, a: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(a, 18.0, c.card);
    let mut a = a.inset(12.0, 12.0);
    let mut row = a.cut_bottom(36.0);
    for (glyph, act) in [(Sign::Delete, Act::ClipAway(i.id)), (if i.link().is_some() { Sign::Globe } else { Sign::Open }, Act::ClipOpen(i.id)), (Sign::Copy, Act::ClipCopy(i.id))] {
        ui.icon_button(row.cut_right(36.0).center(34.0, 34.0), glyph, act);
    }
    row.cut_right(6.0);
    ui.button(row, None, tr("Paste"), Kind::Primary, Act::Clip(i.id));
    a.cut_bottom(10.0);
    let mut facts = about(st, i);
    if let Some((_, p)) = i.face().and_then(|p| st.clips.small.get(p)) {
        facts += &format!(" · {}", weight(p.bytes));
    }
    if !facts.is_empty() {
        ui.center(&facts, a.cut_bottom(18.0), 11.5, 400, c.dim);
    }
    if !matches!(i.kind, StashKind::Text(_)) {
        ui.center(&title(i), a.cut_bottom(22.0), 14.0, 600, c.text);
    }
    a.cut_bottom(8.0);
    let wrapped = |size, align, color| TextStyle { size, weight: 400, align, color, wrap: true };
    if let Some(p) = i.face() {
        // The small one is a square, so it does not stand in for the large one.
        return match st.clips.large.as_ref().filter(|l| l.0 == p) {
            Some((_, Some(b))) => framed(ui, b, a),
            _ => ui.icon(Sign::Picture, a, 34.0, c.faint),
        };
    }
    match &i.kind {
        StashKind::Text(t) => match i.color() {
            Some(col) => {
                ui.p.fill(a, 12.0, col);
                let ink = if col.luminance() > 0.4 { Color::BLACK } else { Color::WHITE };
                ui.center(t.trim(), a, 22.0, 600, ink);
            }
            None if i.link().is_some() => {
                let (t, w) = (t.trim(), a.w - 16.0);
                let h = ui.p.fonts.measure(t, 12.5, 400, Some(w)).1.min(120.0);
                let mut a = a.center(w, 72.0 + 16.0 + 24.0 + 4.0 + h);
                tile(ui, i, a.cut_top(72.0).center(72.0, 72.0), 20.0);
                a.cut_top(16.0);
                let site = title(i);
                ui.center(site.split(['/', '?', '#']).next().unwrap_or(&site), a.cut_top(24.0), 17.0, 600, c.text);
                a.cut_top(4.0);
                ui.p.text(t, a, wrapped(12.5, Align::Center, c.accent));
            }
            // A few words get the whole place.
            None if t.trim().chars().count() <= 90 && t.trim().lines().count() <= 3 => {
                let (t, w) = (t.trim(), a.w - 16.0);
                let h = ui.p.fonts.measure(t, 19.0, 400, Some(w)).1.min(a.h);
                ui.p.text(t, a.center(w, h + 2.0), wrapped(19.0, Align::Center, c.text));
            }
            None => {
                let t: String = t.trim_matches(['\r', '\n']).replace('\t', "    ").chars().take(1600).collect();
                ui.p.text(&t, a.inset(3.0, 2.0), wrapped(13.0, Align::Left, c.text));
            }
        },
        StashKind::Files(f) if f.len() > 1 => {
            for f in f {
                if a.h < 30.0 {
                    break;
                }
                let mut r = a.cut_top(30.0);
                ui.icon(Sign::File, r.cut_left(24.0), 17.0, c.dim);
                r.cut_left(8.0);
                ui.text(base(f), r, 12.5, 400, c.text);
            }
        }
        _ => tile(ui, i, a.center(88.0, 88.0), 22.0),
    }
}
/// A picture as large as fits, but a small one is not blown up much.
fn framed(ui: &Ui, b: &Image, a: Rect) {
    let (w, h) = (b.width() as f32, b.height() as f32);
    let k = (a.w / w).min(a.h / h).min(1.0);
    let r = a.center((w * k).round(), (h * k).round());
    ui.p.image(b, r, 12.0f32.min(r.w.min(r.h) / 4.0));
}

/// For the views that are drawn without a desktop. Nothing in it is real.
pub fn sample(st: &mut State, picture: Image) {
    let clip = |id: u64, kind, picture: Option<Picture>, when: &str| {
        let chars = if let StashKind::Text(t) = &kind { t.chars().count() } else { 0 };
        Clip { item: StashItem { id, at: 0, pinned: false, kind, picture }, chars, when: when.into() }
    };
    let text = |id, t: &str| clip(id, StashKind::Text(t.into()), None, "");
    if st.open != Some(Panel::Clips) {
        st.act(Act::Open(Panel::Clips));
    }
    let all = vec![
        text(1, "https://www.rust-lang.org/learn"),
        clip(2, StashKind::Image("/x/1.png".into()), Some(Picture { shot: true, ..Default::default() }), "Thursday 10:21"),
        text(3, "The harbour office opens at eight. Bring the blue folder and both keys, and ask for the pilot before you go down to the boat.\n\nThe tide turns at half past nine."),
        text(4, "#2f7cf6"),
        clip(5, StashKind::Files(vec!["/home/me/Pictures/Harbour map.pdf".into(), "/home/me/Pictures/Tides.txt".into()]), None, ""),
        text(6, "Meet at the north entrance, 13:00"),
        text(7, "cargo run --profile fast -- --render out"),
        text(8, "Lighthouse Lane 4"),
        text(9, "Water the plants, answer the letter"),
        text(10, "0.62"),
    ];
    st.clips_told(Told::All(all));
    st.clips_told(Told::Small(vec![("/x/1.png".into(), picture, Picture { w: 2880, h: 1800, bytes: 1_240_000, shot: true })]));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::large_picture;
    use crate::state::tests::state;

    fn open() -> State {
        let mut st = state();
        sample(&mut st, large_picture().unwrap());
        st
    }
    fn typed(st: &mut State, t: &str) -> Vec<Effect> {
        st.drafts.entry(Field::Clips).or_default().insert(t);
        st.find_clips()
    }
    #[test]
    fn choosing_pastes_and_nothing_stays() {
        let mut st = open();
        assert_eq!((st.clips.at, st.clips.found.len(), st.field), (0, 10, Some(Field::Clips)));
        assert_eq!(st.act(Act::Clip(6)), [Effect::Clips(Ask::Paste(6))]);
        assert!(st.open.is_none() && st.clips.stash.items.is_empty() && st.clips.found.is_empty() && st.clips.large.is_none());
        assert!(st.clips_told(Told::Changed).is_empty(), "nobody looks");
        assert_eq!(st.act(Act::Open(Panel::Clips)), [Effect::Clips(Ask::Load(vec!["/x/1.png".into()]))]);
    }
    #[test]
    fn searching_and_sorting() {
        let mut st = open();
        typed(&mut st, "HARBOUR");
        assert_eq!(st.clips.found, [3, 5]);
        typed(&mut st, " eight");
        assert_eq!(st.clips.found, [3]);
        typed(&mut st, " whale");
        assert!(st.clips.chosen().is_none());
        st.drafts.remove(&Field::Clips);
        // The large picture is only asked for when somebody comes to it.
        assert_eq!(st.act(Act::ClipsSort(Sort::Pictures)), [Effect::Clips(Ask::Large("/x/1.png".into()))]);
        assert_eq!(st.clips.found, [2]);
        assert_eq!((st.clips.next_sort(false), st.clips.next_sort(true)), (Sort::Texts, Sort::All));
    }
    #[test]
    fn one_goes_and_the_next_is_chosen() {
        let mut st = open();
        st.choose_clip(9);
        assert_eq!(st.act(Act::ClipAway(10)), [Effect::Clips(Ask::Away(10))]);
        assert_eq!((st.clips.found.len(), st.clips.chosen().unwrap().id), (9, 9));
        st.choose_clip(2);
        st.act(Act::ClipAway(3));
        assert_eq!(st.clips.chosen().unwrap().id, 4);
    }
    #[test]
    fn everything_only_after_a_question() {
        let mut st = open();
        assert!(st.act(Act::ClipsClear).is_empty() && st.clips.asking);
        assert!(st.act(Act::ClipsKeep).is_empty() && !st.clips.asking && st.clips.found.len() == 10);
        st.act(Act::ClipsClear);
        assert_eq!(st.act(Act::ClipsClear), [Effect::Clips(Ask::Clear)]);
        assert!(st.clips.found.is_empty() && st.act(Act::ClipsClear).is_empty() && !st.clips.asking);
    }
    #[test]
    fn what_is_new_while_it_is_open() {
        let mut st = open();
        let one = |id| Clip { item: StashItem { id, at: 0, pinned: false, kind: StashKind::Text(id.to_string()), picture: None }, chars: 2, when: String::new() };
        st.clips_told(Told::All(vec![one(1), one(2)]));
        st.clips_told(Told::All(vec![one(3), one(1), one(2)]));
        assert_eq!(st.clips.chosen().unwrap().id, 3, "from the top one sees what is new");
        st.choose_clip(2);
        st.clips_told(Told::All(vec![one(4), one(3), one(1), one(2)]));
        assert_eq!(st.clips.chosen().unwrap().id, 2, "and further down one stays where one was");
    }
    #[test]
    fn how_large_a_picture_is() {
        assert_eq!([0, 1, 81_200, 1_240_000].map(weight), ["0 KB", "1 KB", "82 KB", "1.2 MB"]);
    }
    #[test]
    fn a_list_nobody_can_read_is_left_to_omarchy() {
        let mut st = open();
        st.clips.ours = true;
        assert_eq!(st.clips_told(Told::Failed), [Effect::Clips(Ask::Own)]);
        assert!(st.open.is_none());
    }
}
