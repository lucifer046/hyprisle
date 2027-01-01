//! The controls. A view is a function that draws itself and says, in the same pass, what can be clicked. The record is what
//! clicks and hovering go by, so nothing can disagree with the picture.
use crate::draw::color::{Color, Palette};
use crate::draw::paint::{Align, Fonts, Painter, TextStyle};
use crate::draw::signs::{self, Set, Sign};
use crate::draw::{rect, Rect};
use crate::logic::edit::TextBox;
use crate::state::{Act, Field, Slide, State};

#[derive(Clone, Debug)]
pub struct Spot {
    pub r: Rect,
    pub act: Act,
    /// Corner radius of the light under the pointer; `None`: no light.
    pub glow: Option<f32>,
    /// What the right and the middle button do.
    pub alt: Option<Act>,
    pub middle: Option<Act>,
}

/// The icon of a program. It is drawn in every frame, because it grows under the pointer.
#[derive(Clone, Debug)]
pub struct Icon {
    pub r: Rect,
    pub image: skia_safe::Image,
    pub class: String,
}

/// The live picture of a window. Until there is one, the icon of its program is there.
#[derive(Clone, Debug)]
pub struct Shot {
    pub r: Rect,
    pub window: String,
    pub icon: Option<skia_safe::Image>,
}

/// A list that may be longer than its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum List {
    Todos,
    Day,
    Notes,
    Networks,
    Devices,
    Outputs,
    Menu,
    Clips,
    Start,
    /// The programs in the menu.
    Grid,
    Windows,
    Agents,
    Settings,
    /// What there is to choose from for one of them, and what lies below that.
    Choice,
    Under,
}

/// Everything a view says besides what it paints.
#[derive(Default, Clone, Debug)]
pub struct Out {
    pub spots: Vec<Spot>,
    /// Which lists go where, and how tall they are.
    pub lists: Vec<(List, Rect, f32)>,
    pub caret: Option<Rect>,
    /// The frame around what is chosen in a list, and its corner radius. It glides from one row to the next.
    pub ring: Option<(Rect, f32)>,
    pub wave: Option<(Rect, Color)>,
    /// From here to the right it is another under the pointer, and whether this is that one. What is left of it stays as it is.
    pub turns: Option<(f32, bool)>,
    /// The level on the rim of the glass: how much, its colour, and that of what is beyond all of it.
    pub level: Option<(f32, Color, Color)>,
    /// Text fields: where the text begins, its place, its size.
    pub edits: Vec<(Field, Rect, f32)>,
    /// Where the wheel turns the leaves of the calendar.
    pub leaves: Option<Rect>,
    pub icons: Vec<Icon>,
    pub shots: Vec<Shot>,
    /// What the wheel does here, up and down.
    pub wheel: Option<(Act, Act)>,
    /// What it does instead over a part of it.
    pub wheels: Vec<(Rect, Act, Act)>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Normal,
}

pub struct Ui<'a, 'p> {
    pub p: &'a Painter<'p>,
    pub st: &'a State,
    pub c: Palette,
    pub out: Out,
}

impl<'a, 'p> Ui<'a, 'p> {
    pub fn new(p: &'a Painter<'p>, st: &'a State) -> Self {
        Ui { p, st, c: st.pal, out: Out::default() }
    }
    fn style(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
        TextStyle { size, weight, align, color, wrap: false }
    }
    pub fn text(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Left));
    }
    pub fn center(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Center));
    }
    pub fn right(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Right));
    }
    /// A sign as it is in the strip.
    pub fn sign(&self, s: Sign, r: Rect, size: f32, col: Color) {
        signs::draw(self.p, &self.c, self.st.cfg.signs(), s, r, size, col);
    }
    /// The same without anything round behind it, for buttons and for what has a form behind it already.
    pub fn icon(&self, s: Sign, r: Rect, size: f32, col: Color) {
        let set = self.st.cfg.signs();
        signs::draw(self.p, &self.c, if set == Set::Badge { Set::Solid } else { set }, s, r, size, col);
    }
    /// Make an area clickable.
    pub fn spot(&mut self, r: Rect, glow: Option<f32>, act: Act) -> &mut Spot {
        self.out.spots.push(Spot { r, act, glow, alt: None, middle: None });
        self.out.spots.last_mut().expect("the one that was just put there")
    }
    pub fn icon_button(&mut self, r: Rect, sign: Sign, act: Act) {
        self.icon(sign, r, 17.0_f32.min(r.h * 0.66), self.c.dim);
        self.spot(r, Some(r.h / 2.0), act);
    }
    pub fn button(&mut self, r: Rect, sign: Option<Sign>, label: &str, kind: Kind, act: Act) {
        let (bg, fg) = match kind {
            Kind::Primary => (self.c.accent, self.c.on_accent),
            Kind::Normal => (self.c.track, self.c.text),
        };
        let q = (r.h / 2.0).min(14.0);
        self.p.fill(r, q, bg);
        match sign {
            Some(s) => {
                let w = self.p.measure(label, 13.0, 600) + 23.0;
                let mut row = r.center(w.min(r.w - 12.0), r.h);
                self.icon(s, row.cut_left(16.0), 16.0, fg);
                row.cut_left(6.0);
                self.text(label, row, 13.0, 600, fg);
            }
            None => self.center(label, r.inset(4.0, 0.0), 13.0, 600, fg),
        }
        self.spot(r, Some(q), act);
    }
    pub fn field(&mut self, r: Rect, f: Field, placeholder: &str) {
        let on = self.st.field == Some(f);
        self.p.fill(r, (r.h / 2.0).min(14.0), if on { self.c.raised } else { self.c.well });
        let mut a = r.inset(14.0, 0.0);
        self.icon(if f == Field::Secret { Sign::Lock } else { Sign::Add }, a.cut_left(18.0), 17.0, self.c.dim);
        a.cut_left(8.0);
        self.spot(r, None, Act::Field(f));
        // A plus adds what was typed, like Enter.
        if self.st.drafts.get(&f).is_some_and(|t| !t.text.trim().is_empty()) {
            let side = r.h - 8.0;
            self.spot(rect(r.x + 23.0, r.cy(), 0.0, 0.0).center(side, side), Some(side / 2.0), Act::Submit(f));
        }
        self.edit(a, f, placeholder, 13.0);
    }
    /// The text of a field, its selection and the caret.
    pub fn edit(&mut self, a: Rect, f: Field, placeholder: &str, size: f32) {
        let on = self.st.field == Some(f);
        let empty = Default::default();
        let hidden;
        let mut t = self.st.drafts.get(&f).unwrap_or(&empty);
        if f == Field::Secret {
            hidden = TextBox { text: "•".repeat(t.len()), caret: t.caret, anchor: t.anchor, preedit: None };
            t = &hidden;
        }
        if t.text.is_empty() {
            self.text(placeholder, a, size, 400, self.c.faint);
        }
        let fonts = self.p.fonts;
        let at = |i| fonts.caret_at(&t.text, size, 400, i);
        let caret = at(t.caret);
        // Keep the caret in view.
        let shift = (caret - a.w + 4.0).max(0.0);
        self.out.edits.push((f, rect(a.x - shift, a.y, a.w + shift, a.h), size));
        let (from, to) = t.selection();
        self.p.clipped(a.inset(-1.0, 0.0), || {
            if on && from != to {
                self.p.fill(rect(a.x + at(from) - shift, a.cy() - size * 0.75, at(to) - at(from), size * 1.5), 4.0, self.c.accent.alpha(0.35));
            }
            if !t.text.is_empty() {
                self.p.typed(&t.text, a.x - shift, a, size, 400, self.c.text);
            }
        });
        if on {
            self.out.caret = Some(rect(a.x + caret - shift, a.cy() - size * 0.7, 1.6, size * 1.4));
        }
    }
    /// What the keys do, as far as there is room for it.
    pub fn hints(&self, mut r: Rect, all: &[(&str, &str)]) {
        let c = self.c;
        for (key, what) in all {
            let (kw, ww) = (self.p.measure(key, 11.0, 600) + 12.0, self.p.measure(what, 11.5, 400));
            if r.w < kw + ww + 7.0 {
                break;
            }
            let k = r.cut_left(kw);
            self.p.fill(k, 6.0, c.track);
            self.center(key, k, 11.0, 600, c.dim);
            r.cut_left(7.0);
            self.text(what, r.cut_left(ww + 3.0), 11.5, 400, c.faint);
            r.cut_left(12.0);
        }
    }
    pub fn empty(&self, r: Rect, sign: Sign, title: &str, sub: &str) {
        if r.h < 78.0 {
            return self.center(title, r, 13.0, 600, self.c.dim);
        }
        let a = r.center(r.w - 40.0, 78.0);
        self.sign(sign, rect(a.x, a.y, a.w, 26.0), 24.0, self.c.faint);
        self.center(title, rect(a.x, a.y + 32.0, a.w, 20.0), 13.0, 600, self.c.dim);
        self.center(sub, rect(a.x, a.y + 52.0, a.w, 18.0), 12.0, 400, self.c.faint);
    }
    /// A wide slider that is filled up to its value.
    pub fn slider(&mut self, r: Rect, v: f32, sign: Sign, what: Slide, says: &str) {
        let (c, q) = (self.c, r.h / 2.0);
        self.p.fill(r, q, c.track);
        let full = r.h + (r.w - r.h) * v.clamp(0.0, 1.0);
        self.p.clipped(rect(r.x, r.y, full, r.h), || self.p.fill(rect(r.x, r.y, full.max(r.h), r.h), q, c.accent));
        self.icon(sign, rect(r.x, r.y, r.h, r.h), 17.0, c.on_accent);
        let place = r.inset(14.0, 0.0);
        // The number keeps its contrast where the filled part ends below it.
        self.p.clipped(rect(r.x, r.y, full, r.h), || self.right(says, place, 12.5, 600, c.on_accent));
        self.p.clipped(rect(r.x + full, r.y, r.w - full, r.h), || self.right(says, place, 12.5, 600, c.text));
        self.spot(r, None, Act::Slide(what));
    }
    /// One that is filled up to its value and says nothing itself.
    pub fn thin_slider(&mut self, r: Rect, v: f32, what: Slide) {
        let (c, q) = (self.c, r.h / 2.0);
        self.p.fill(r, q, c.track);
        self.p.fill(rect(r.x, r.y, r.h + (r.w - r.h) * v.clamp(0.0, 1.0), r.h), q, c.accent);
        self.spot(r, None, Act::Slide(what));
    }
    /// A few to choose from, side by side: equal parts, unless one of the texts needs more. Then the others give of what they
    /// have to spare.
    pub fn segments(&mut self, r: Rect, items: &[(&str, bool, Act)]) {
        let c = self.c;
        self.p.fill(r, 12.0, c.well);
        let mut left = r.inset(3.0, 3.0);
        let need: Vec<f32> = items.iter().map(|i| self.p.measure(i.0, 12.5, 600) + 10.0).collect();
        let n = items.len() as f32;
        let even = (left.w - 3.0 * (n - 1.0)) / n;
        let spare = even - need.iter().sum::<f32>() / n;
        let fair = spare < 0.0 || need.iter().all(|w| *w <= even);
        for ((label, on, act), need) in items.iter().zip(need) {
            let cell = left.cut_left(if fair { even } else { need + spare });
            left.cut_left(3.0);
            if *on {
                self.p.fill(cell, 9.5, c.raised);
            }
            self.center(label, cell.inset(4.0, 0.0), 12.5, if *on { 600 } else { 400 }, if *on { c.text } else { c.dim });
            self.spot(cell, Some(9.5), act.clone());
        }
    }
    pub fn toggle(&mut self, r: Rect, on: bool, act: Act) {
        let b = r.center(42.0, 24.0);
        self.p.fill(b, 12.0, if on { self.c.accent } else { self.c.track });
        let x = if on { b.right() - 12.0 } else { b.x + 12.0 };
        self.p.circle(x, b.cy(), 8.5, if on { self.c.on_accent } else { self.c.dim });
        self.spot(b.inset(-4.0, -4.0), Some(16.0), act);
    }
}

/// Lays things out from left to right. Without a `Ui` it only measures.
pub struct Flow<'u, 'a, 'p> {
    pub ui: Option<&'u mut Ui<'a, 'p>>,
    pub fonts: &'u Fonts,
    pub x: f32,
    pub h: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    pub fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, 0.0, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    pub fn gap(&mut self, w: f32) {
        self.x += w;
    }
    pub fn wide(&self, s: &str, size: f32, weight: u16) -> f32 {
        self.fonts.measure(s, size, weight, None).0.ceil() + 1.0
    }
    pub fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the pill does not twitch with every digit.
    pub fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.wide(s, size, weight).max(self.wide(like, size, weight));
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    /// A part that can be clicked as a whole, with a little room at its sides.
    pub fn chunk(&mut self, act: Act, alt: Option<Act>, draw: impl FnOnce(&mut Self)) {
        self.wrap(9.0, act, alt, None, draw);
    }
    /// The same for one of several icons side by side.
    pub fn part(&mut self, act: Act, alt: Option<Act>, middle: Option<Act>, draw: impl FnOnce(&mut Self)) {
        self.wrap(5.0, act, alt, middle, draw);
    }
    /// What the wheel does over the part that was drawn last.
    pub fn turns(&mut self, up: Act, down: Act) {
        if let Some(ui) = &mut self.ui {
            if let Some(r) = ui.out.spots.last().map(|s| s.r) {
                ui.out.wheels.push((r, up, down));
            }
        }
    }
    fn wrap(&mut self, room: f32, act: Act, alt: Option<Act>, middle: Option<Act>, draw: impl FnOnce(&mut Self)) {
        let from = self.x;
        self.gap(room);
        draw(self);
        self.gap(room);
        let r = rect(from, 3.0, self.x - from, self.h - 6.0);
        if let Some(ui) = &mut self.ui {
            let s = ui.spot(r, Some(12.0), act);
            (s.alt, s.middle) = (alt, middle);
        }
    }
}
