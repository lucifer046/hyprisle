//! What is on the glass, how it moves, and what the pointer and the keys do to it. No Wayland in here: `wl.rs` hands in
//! what happens and gets back what has to be done.
//!
//! The strip is a row of pills. Each has its own glass on its own springs; opening a panel lets one of them grow, and those
//! beside it make room.
use crate::draw::color::Color;
use crate::draw::glass::{self, Glass, Shadow, Shape};
use crate::draw::motion::{Animated, Motion};
use crate::draw::paint::{gradient, light, sk, Fonts, Painter};
use crate::draw::signs::{self, Sign};
use crate::draw::ui::{List, Out, Shot, Spot, Ui};
use crate::draw::{rect, Rect};
use crate::hide::LINE;
use crate::logic::edit::{Move, TextBox};
use crate::panels::strip::{self, Form};
use crate::panels::{quick, views};
use crate::state::{Act, Cmd, Effect, Field, Isle, Panel, Pill, Slide, State};
use skia_safe::canvas::SaveLayerRec;
use skia_safe::{BlendMode, Canvas, Image, Picture, PictureRecorder};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const BANDS: usize = 5;
/// Room below the tallest view, for its shadow and for a spring that goes a little too far.
const ROOM: f32 = glass::REACH + 14.0;
/// How round what hangs from the edge is at the bottom, unless it is the bowl: that is half a circle.
const PANEL_RADIUS: f32 = 28.0;
const PILL_RADIUS: f32 = 24.0;
/// The shoulders of what hangs reach over to the pills beside it, but by then they are thin.
const SHOULDER: f32 = glass::SHOULDER * 0.6;
/// Where the level runs inside of the bowl: how far from its sides, from where, and how thick. In parts of its width.
const RIM: (f32, f32, f32) = (0.065, 0.08, 0.036);
/// Between the strip and the sides of the screen.
const GAP: f32 = 8.0;
/// How long the caret is on, and then off.
const BLINK: Duration = Duration::from_millis(530);
/// How much larger the icon of a program gets under the pointer, and how far that reaches.
const MAGNIFY: f32 = 0.26;
/// How bright the strip is while nobody is there.
const DIM: f32 = 0.22;
const NEAR: f32 = 46.0;

/// How tall the surface has to be, on a screen that has room for it.
pub fn height(margin: f32, screen: f32) -> f32 {
    (views::TALLEST + margin + ROOM).min(screen - 40.0).ceil()
}

/// How tall it is without a panel: there is room for the bowl, also while a key is held, and for its shadow. Another size for each
/// press of a key would take three times the memory for some seconds.
pub fn low(st: &State) -> f32 {
    (views::bowl_size(st).1 * 1.05 + st.cfg.margin as f32 + glass::REACH + 12.0).ceil()
}

/// A view that has been drawn: replayed in every frame, so nothing is laid out while things move.
struct Page {
    /// Tells one view from another. A new one fades in, the same one is only replaced.
    key: (u8, String),
    size: (f32, f32),
    picture: Picture,
    out: Out,
    lists: Vec<(List, Rect, f32, Picture, Vec<Spot>)>,
    /// The list it belongs to, unless it is outside of them, and its place there.
    ring: Option<(Option<List>, Rect, f32)>,
}

/// The light under the pointer.
struct Glow {
    at: [Animated; 5],
    alpha: Animated,
}

struct Bloom {
    x: f32,
    y: f32,
    from: Instant,
}

/// One pill, or the panel it has grown into.
struct Item {
    id: Isle,
    glass: Glass,
    page: Page,
    /// When the view came, and what was there before.
    came: Instant,
    old: Option<Page>,
    /// The same view without the pointer on it, or with it, while one becomes the other, and how far that is.
    other: Option<Page>,
    turn: Animated,
    glow: Glow,
    blooms: Vec<Bloom>,
    /// How much of it there is: a pill that is new fades in, one that goes fades out.
    there: Animated,
    /// How far the icons have made way for the pointer.
    near: Animated,
    /// The frame around what is chosen, on its way.
    ring: [Animated; 4],
}
impl Item {
    fn new(id: Isle, page: Page, to: Shape, now: Instant) -> Item {
        let ring = page.ring.map_or([0.0; 4], |(_, r, _)| [r.x, r.y, r.w, r.h]);
        Item {
            id,
            glass: Glass::new(to),
            page,
            came: now.checked_sub(Duration::from_secs(1)).unwrap_or(now),
            old: None,
            other: None,
            turn: Animated::new(1.0),
            glow: Glow { at: [0.0; 5].map(Animated::new), alpha: Animated::new(0.0) },
            blooms: vec![],
            there: Animated::new(1.0),
            near: Animated::new(0.0),
            ring: ring.map(Animated::new),
        }
    }
    fn going(&self) -> bool {
        self.there.target() == 0.0
    }
    fn alive(&self, now: Instant, m: &Motion) -> bool {
        let moves = self.glow.at.iter().chain([&self.glow.alpha, &self.there, &self.near, &self.turn]).chain(&self.ring);
        !self.glass.settled(now) || self.fading(now, m) < 1.0 || !self.blooms.is_empty() || moves.into_iter().any(|a| !a.settled(now))
    }
    /// How far the new view has come in.
    fn fading(&self, now: Instant, m: &Motion) -> f32 {
        let whole = m.content_out() + m.content_in();
        let gone = now.saturating_duration_since(self.came);
        if gone >= whole {
            1.0
        } else {
            gone.as_secs_f32() / whole.as_secs_f32()
        }
    }
    /// Where the view begins, once the glass has arrived.
    fn origin(&self) -> (f32, f32) {
        let r = self.glass.target().rect;
        (r.x, r.y)
    }
}

/// Only the last milliseconds say how fast fingers were.
const LATELY: u32 = 200;

pub struct Scene {
    pub st: State,
    pub fonts: Fonts,
    pub motion: Motion,
    items: Vec<Item>,
    shadow: Shadow,
    /// Of the surface, which is as wide as the screen.
    width: f32,
    /// How much there is of the line that stays while the strip is away, and how bright all of it is.
    line: Animated,
    light: Animated,
    /// How far the volume or the brightness reaches along the rim, and which of their changes has been seen.
    rim: Animated,
    told: Option<Instant>,
    /// The strip was away the last time.
    was_away: bool,
    /// It has been laid out before.
    begun: bool,
    scrolls: HashMap<List, Animated>,
    /// The list that two fingers move, or that still rolls. Nothing in it is under the pointer until it rests.
    rolls: Option<List>,
    /// When it was moved, in milliseconds, and how far it had come by then.
    trail: Vec<(u32, f32)>,
    /// Programs that have just been opened, and since when.
    hops: HashMap<String, Instant>,
    pub levels: [f32; BANDS],
    /// What windows look like right now, by their address.
    pub shots: HashMap<String, Image>,
    pointer: Option<(f32, f32)>,
    down: Option<Act>,
    /// Where the pointer was when the list of what was copied came up below it, or when a key was used there. It chooses
    /// something only once it has left that place.
    still: Option<(f32, f32)>,
    free: bool,
    /// Since when the caret stands still.
    caret: Instant,
    /// The picture is not what it was, apart from what moves.
    pub stale: bool,
    /// What has to be done outside, because of the pointer or of what was typed.
    pub later: Vec<Effect>,
}

impl Scene {
    pub fn new(mut st: State, scale: f32, width: f32, now: Instant) -> Scene {
        st.wide = width;
        let mut s = Scene {
            items: vec![],
            shadow: Shadow::new(scale, strength(&st)),
            width,
            line: Animated::new(0.0),
            light: Animated::new(1.0),
            rim: Animated::new(0.0),
            told: None,
            was_away: false,
            begun: false,
            scrolls: HashMap::new(),
            rolls: None,
            trail: vec![],
            hops: HashMap::new(),
            levels: [0.0; BANDS],
            shots: HashMap::new(),
            pointer: None,
            down: None,
            still: None,
            free: false,
            caret: now,
            stale: true,
            later: vec![],
            fonts: Fonts::new(&st.cfg.font),
            motion: st.cfg.motion(),
            st,
        };
        s.refresh(now);
        s
    }
    pub fn rescale(&mut self, scale: f32) {
        self.shadow = Shadow::new(scale, strength(&self.st));
    }
    /// The screen is this wide. What is there jumps to its place.
    pub fn resize(&mut self, width: f32, now: Instant) {
        self.st.wide = width;
        if width != self.width {
            self.width = width;
            self.items.clear();
            self.refresh(now);
        }
    }
    /// Something is known now that was not before: draw the views again, and head for their places.
    pub fn refresh(&mut self, now: Instant) {
        self.st.turn(now);
        let (form, row) = layout(&self.st, &self.fonts, self.width);
        let first = !std::mem::replace(&mut self.begun, true);
        let host = self.st.open.map(|p| (self.st.host(p), p));
        let hops = !self.hop().is_zero();
        let (away, corners) = (self.st.tucked(), self.st.cfg.corners.clamp(0, 100) as f32 / 100.0);
        // Out of the way it goes over the edge, and the one in the middle becomes the line.
        let beyond = |id: Isle, r: Rect| match id {
            Isle::Pill => Shape::new(self.st.line(), LINE.1 / 2.0),
            _ => Shape::new(r.offset(0.0, -r.bottom() - 6.0), (r.h / 2.0).min(PILL_RADIUS) * corners),
        };
        for i in self.items.iter_mut().filter(|i| !row.iter().any(|r| r.0 == i.id) && !i.going()) {
            i.there.go(now, 0.0, self.motion.retreat());
            if away {
                i.glass.move_to(beyond(i.id, i.glass.target().rect), self.motion.retreat(), now);
            }
        }
        for (a, to, on) in [
            (&mut self.line, if self.st.traced(now) { 1.0 } else { 0.0 }, if self.st.resting() { self.motion.fade() } else { self.motion.retreat() }),
            (&mut self.light, if self.st.dimmed() { DIM } else { 1.0 }, if self.st.dimmed() { self.motion.fade() } else { self.motion.follow() }),
        ] {
            if first {
                a.set(to);
            } else if a.target() != to {
                a.go(now, to, on);
            }
        }
        let back = std::mem::replace(&mut self.was_away, away);
        let hangs = self.st.hangs();
        let pressed = self.st.level.map(|l| l.1).filter(|t| self.told.replace(*t) != Some(*t)).is_some();
        for (id, r) in &row {
            let panel = host.filter(|h| h.0 == *id).map(|h| h.1);
            let page = record(&self.st, &self.fonts, *id, panel, form, (r.w, r.h));
            let bowl = page.out.level.map(|l| l.0);
            let to = match *id {
                // It is round whatever the corners are: its rim is the level.
                Isle::Pill if bowl.is_some() => Shape { rect: *r, radius: r.w / 2.0, hang: 1.0 },
                Isle::Pill if hangs => Shape { rect: *r, radius: corners * PANEL_RADIUS, hang: 1.0 },
                _ => Shape::new(*r, corners * if panel.is_some() { PANEL_RADIUS } else { (r.h / 2.0).min(PILL_RADIUS) }),
            };
            if let Some(v) = bowl {
                if !self.items.iter().any(|i| i.id == *id && i.page.out.level.is_some()) {
                    self.rim.set(if first { v } else { 0.0 });
                }
                if self.rim.target() != v {
                    self.rim.go(now, v, self.motion.feedback());
                }
            }
            let Some(item) = self.items.iter_mut().find(|i| i.id == *id) else {
                let mut i = Item::new(*id, page, if back { beyond(*id, *r) } else { to }, now);
                if back {
                    i.glass.move_to(to, self.motion.panel(), now);
                }
                if !first || back {
                    i.there = Animated::new(0.0);
                    i.there.go(now, 1.0, self.motion.follow());
                }
                self.items.push(i);
                continue;
            };
            let from = item.glass.target();
            // Those that only make room do it as fast as the one that needs it.
            let on = if self.st.open.is_some() && r.h >= from.rect.h { self.motion.panel() } else { self.motion.retreat() };
            item.glass.move_to(to, on, now);
            // The first time it grows, which says enough.
            if pressed && bowl.is_some() && item.page.out.level.is_some() {
                item.glass.kick(self.motion.retreat(), now);
            }
            if item.going() {
                item.there.go(now, 1.0, self.motion.follow());
            }
            let old = std::mem::replace(&mut item.page, page);
            if let Some((l, r, _)) = item.page.ring {
                let glides = old.key == item.page.key && old.ring.is_some_and(|o| o.0 == l);
                for (a, to) in item.ring.iter_mut().zip([r.x, r.y, r.w, r.h]) {
                    match self.motion.follow() {
                        on if glides && on.is_some() => {
                            if a.target() != to {
                                a.go(now, to, on);
                            }
                        }
                        _ => a.set(to),
                    }
                }
            }
            if old.key != item.page.key {
                if panel.is_some() || !old.lists.is_empty() {
                    self.scrolls.clear();
                }
                item.old = Some(old);
                item.came = now;
                item.other = None;
                item.turn.set(1.0);
            } else if old.out.turns.map(|t| t.1) != item.page.out.turns.map(|t| t.1) {
                // It may turn back halfway.
                let back = 1.0 - item.turn.value(now).clamp(0.0, 1.0);
                item.other = Some(old);
                item.turn.set(back);
                item.turn.go(now, 1.0, self.motion.retreat());
            } else if *id == Isle::Apps {
                let known = |c: &str| old.out.icons.iter().any(|i| i.class == c);
                for i in item.page.out.icons.iter().filter(|i| !known(&i.class) && hops) {
                    self.hops.insert(i.class.clone(), now);
                }
            }
            // A list may be shorter now.
            for (l, r, total, ..) in &item.page.lists {
                if let Some(s) = self.scrolls.get_mut(l) {
                    let most = (total - r.h).max(0.0);
                    if s.target() > most {
                        s.go(now, most, self.motion.follow());
                    }
                }
            }
        }
        self.stale = true;
        self.hover(now);
    }

    /// How long an icon hops, if it does.
    fn hop(&self) -> Duration {
        if self.st.cfg.hop {
            self.motion.hop()
        } else {
            Duration::ZERO
        }
    }

    // ---- drawing ----

    /// Does anything still move?
    pub fn alive(&self, now: Instant) -> bool {
        !self.line.settled(now)
            || !self.light.settled(now)
            || !self.rim.settled(now)
            || self.items.iter().any(|i| i.alive(now, &self.motion))
            || self.scrolls.values().any(|a| !a.settled(now))
            || self.hops.values().any(|t| now.saturating_duration_since(*t) < self.hop())
    }
    /// There is nothing to be seen at all.
    pub fn blank(&self, now: Instant) -> bool {
        self.items.is_empty() && self.line.target() == 0.0 && !self.alive(now)
    }
    /// Where the pointer means us, although there is no glass: the edge that calls the strip, and while it is there because of
    /// that, what is between and above the pills.
    pub fn edges(&self) -> Option<Rect> {
        if self.st.tucked() {
            return self.st.listens().then(|| self.st.edge());
        }
        let all = self.st.away.peek.then(|| self.targets())?;
        let (from, to) = (all.iter().map(|s| s.rect.x).reduce(f32::min)?, all.iter().map(|s| s.rect.right()).reduce(f32::max)?);
        Some(rect(from, 0.0, to - from, self.st.cfg.margin as f32 + strip::H + 6.0))
    }
    /// When the caret blinks next.
    pub fn blinks(&self, now: Instant) -> Option<Duration> {
        let gone = (now - self.caret).as_millis();
        let on = self.items.iter().any(|i| i.page.out.caret.is_some());
        on.then(|| BLINK - Duration::from_millis((gone % BLINK.as_millis()) as u64) + Duration::from_millis(1))
    }
    /// The bars that dance: where they are on the surface, if there are any.
    pub fn wave(&self) -> Option<Rect> {
        self.items.iter().find_map(|i| i.page.out.wave.map(|w| w.0.offset(i.origin().0, i.origin().1)))
    }
    /// Where glass is right now, as it can be seen: for the blur behind it.
    pub fn shapes(&self, now: Instant) -> Vec<Shape> {
        let one = |i: &Item| i.glass.shape(now).scaled(i.glass.scale(now));
        self.items.iter().filter(|i| i.there.value(now) > 0.35).map(one).collect()
    }
    /// Where it is headed: for clicks.
    pub fn targets(&self) -> Vec<Shape> {
        self.items.iter().filter(|i| !i.going()).map(|i| i.glass.target()).collect()
    }

    pub fn draw(&mut self, canvas: &Canvas, now: Instant) {
        let (bloom, hop) = (self.motion.bloom(), self.hop());
        self.hops.retain(|_, t| now.saturating_duration_since(*t) < hop);
        self.items.retain(|i| !(i.going() && i.there.settled(now)));
        for i in &mut self.items {
            i.blooms.retain(|b| now.saturating_duration_since(b.from) < bloom);
            if i.fading(now, &self.motion) >= 1.0 {
                i.old = None;
            }
            if i.turn.settled(now) {
                i.other = None;
            }
        }
        let light = self.light.value(now).clamp(0.0, 1.0);
        if light < 0.999 {
            canvas.save_layer_alpha_f(None, light);
        }
        self.trace(canvas, now);
        // The one that is open lies on top of the others.
        let host = self.st.open.map(|p| self.st.host(p));
        for i in self.items.iter().filter(|i| Some(i.id) != host).chain(self.items.iter().filter(|i| Some(i.id) == host)) {
            self.item(canvas, i, now);
        }
        if light < 0.999 {
            canvas.restore();
        }
    }
    /// The line that says that there is something. It is not as bright as it could be, for the sake of the screen.
    fn trace(&self, canvas: &Canvas, now: Instant) {
        let a = self.line.value(now).clamp(0.0, 1.0);
        if a > 0.004 {
            let (r, p) = (self.st.line(), Painter { canvas, fonts: &self.fonts, size: (self.width, strip::H) });
            // On a white window as well as on a black one.
            p.fill(r.inset(-1.0, -1.0), r.h / 2.0 + 1.0, Color::BLACK.alpha(0.3 * a));
            p.fill(r, r.h / 2.0, self.st.pal.accent.alpha(0.7 * a));
        }
    }
    fn item(&self, canvas: &Canvas, i: &Item, now: Instant) {
        let (s, scale) = (i.glass.shape(now), i.glass.scale(now));
        let there = i.there.value(now).clamp(0.0, 1.0);
        if there <= 0.0 {
            return;
        }
        if there < 1.0 {
            canvas.save_layer_alpha_f(sk(s.body().inset(-glass::REACH, -glass::REACH - 6.0)), there);
        }
        let t = i.fading(now, &self.motion);
        // First the old one goes, then the new one comes.
        let part = self.motion.content_out().as_secs_f32() / (self.motion.content_out() + self.motion.content_in()).as_secs_f32().max(0.001);
        glass::draw(canvas, s, scale * (0.9 + 0.1 * there), &self.shadow, &self.st.pal, |c| {
            let place = |p: &Page| (s.rect.cx() - p.size.0 / 2.0, s.rect.y);
            let layer = |alpha: f32, draw: &dyn Fn()| match alpha {
                a if a <= 0.0 => {}
                a if a >= 1.0 => draw(),
                a => {
                    c.save_layer_alpha_f(sk(s.body()), a);
                    draw();
                    c.restore();
                }
            };
            let whole = |p: &Page, live: bool| {
                let Some((_, col, over)) = p.out.level else {
                    return if live { self.turning(c, i, place(p), now) } else { self.page(c, i, p, place(p), now, false) };
                };
                // The sign and the number grow with the bowl, or they would lie on its rim while it is still flat.
                let k = s.rect.h / p.size.1;
                c.save();
                c.translate((s.rect.cx(), s.rect.y)).scale((k, k));
                self.page(c, i, p, (-p.size.0 / 2.0, 0.0), now, live);
                c.restore();
                let (v, p, w) = (self.rim.value(now), &self.st.pal, p.size.0);
                let rim = (RIM.0 * w, RIM.1 * w, RIM.2 * w);
                s.trail(c, rim, 1.0, p.panel.1.alpha(1.0).mix(p.track.alpha(1.0), p.track.a));
                // What is beyond all of it runs over it again. Less than this is nothing, or the spring would leave a dot there.
                for (v, col) in [(v, col), (v - 1.0, over)].into_iter().filter(|x| x.0 > 0.004) {
                    s.trail(c, rim, v, col);
                }
            };
            if let Some(old) = &i.old {
                layer(1.0 - t / part, &|| whole(old, false));
            }
            let alpha = if i.old.is_some() { ((t - part) / (1.0 - part)).clamp(0.0, 1.0) } else { 1.0 };
            layer(alpha, &|| whole(&i.page, true));
            for b in &i.blooms {
                self.bloom(c, b, s.rect, now);
            }
        });
        if there < 1.0 {
            canvas.restore();
        }
    }
    /// The view that is there. Where it is another under the pointer, one melts into the other, and nothing else moves.
    fn turning(&self, c: &Canvas, i: &Item, at: (f32, f32), now: Instant) {
        let (p, k) = (&i.page, i.turn.value(now).clamp(0.0, 1.0));
        let Some((other, (x, _))) = i.other.as_ref().zip(p.out.turns) else { return self.page(c, i, p, at, now, true) };
        let area = sk(rect(at.0 + x, at.1, p.size.0 - x, p.size.1));
        c.save();
        c.clip_rect(area, skia_safe::ClipOp::Difference, false);
        self.page(c, i, p, at, now, true);
        c.restore();
        c.save();
        c.clip_rect(area, None, false);
        c.save_layer_alpha_f(area, 1.0);
        c.save_layer_alpha_f(area, 1.0 - k);
        self.page(c, i, other, at, now, false);
        c.restore();
        // Added up, so that what is the same in both is as bright as before all the way.
        let mut sum = crate::draw::paint::ink(Color::WHITE.alpha(k));
        sum.set_blend_mode(BlendMode::Plus);
        c.save_layer(&SaveLayerRec::default().bounds(&area).paint(&sum));
        self.page(c, i, p, at, now, true);
        c.restore();
        c.restore();
        c.restore();
    }
    fn page(&self, c: &Canvas, i: &Item, p: &Page, at: (f32, f32), now: Instant, live: bool) {
        c.save();
        c.translate(at);
        c.draw_picture(&p.picture, None, None);
        if let Some((_, _, q)) = p.ring.filter(|r| live && r.0.is_none()) {
            let [x, y, w, h] = std::array::from_fn(|k| i.ring[k].value(now));
            frame(c, rect(x, y, w, h), q, self.st.pal.accent);
        }
        for (l, r, total, picture, _) in &p.lists {
            let y = if live { self.scrolls.get(l).map_or(0.0, |s| s.value(now)) } else { 0.0 };
            let ring = p.ring.filter(|r| live && r.0 == Some(*l)).map(|(_, _, q)| {
                let [x, y, w, h] = std::array::from_fn(|k| i.ring[k].value(now));
                (rect(x, y, w, h), q, self.st.pal.accent)
            });
            list(c, *r, *total, y, picture, ring);
        }
        self.windows(c, p);
        if live {
            let a = i.glow.alpha.value(now);
            if a > 0.004 {
                let [x, y, w, h, q] = std::array::from_fn(|k| i.glow.at[k].value(now));
                let p = Painter { canvas: c, fonts: &self.fonts, size: p.size };
                let col = self.st.pal.glow;
                p.fill(rect(x, y, w, h), q, col.alpha(col.a * a));
            }
            let on = (now - self.caret).as_millis() / BLINK.as_millis() % 2 == 0;
            if let Some(r) = p.out.caret.filter(|_| on) {
                c.draw_rrect(crate::draw::paint::round(r, 1.0), &crate::draw::paint::ink(self.st.pal.accent));
            }
        }
        if !p.out.icons.is_empty() {
            self.icons(c, i, p, at.0, now);
        }
        if let Some((r, col)) = p.out.wave {
            bars(c, r, col, self.levels, self.st.music().is_some_and(|t| t.playing));
        }
        c.restore();
    }
    /// Live pictures, in every frame as they are then.
    fn windows(&self, c: &Canvas, p: &Page) {
        let painter = Painter { canvas: c, fonts: &self.fonts, size: p.size };
        for s in &p.out.shots {
            if !self.shots.contains_key(&s.window) {
                painter.fill(s.r, 11.0, self.st.pal.well);
            }
            match (self.shots.get(&s.window), &s.icon) {
                (Some(i), _) => {
                    let (w, h) = crate::panels::windows::fit((s.r.w, s.r.h), (i.width() as f32, i.height() as f32));
                    painter.image(i, s.r.center(w, h), 9.0);
                }
                (None, Some(i)) => painter.image(i, s.r.center(48.0, 48.0), 0.0),
                (None, None) => signs::draw(&painter, &self.st.pal, self.st.cfg.signs(), Sign::App, s.r, 34.0, self.st.pal.faint),
            }
        }
    }
    /// Which windows have to have a picture, and how much room there is for it.
    pub fn wanted(&self) -> Vec<crate::draw::shots::Wish> {
        self.items.iter().flat_map(|i| &i.page.out.shots).map(|s| (s.window.clone(), (s.r.w, s.r.h))).collect()
    }
    /// The programs: the nearer the pointer, the larger. One that has just been opened hops.
    fn icons(&self, c: &Canvas, i: &Item, p: &Page, left: f32, now: Instant) {
        let near = i.near.value(now);
        let x = self.pointer.map_or(-1e4, |p| p.0 - left);
        let painter = Painter { canvas: c, fonts: &self.fonts, size: p.size };
        for icon in &p.out.icons {
            let far = ((x - icon.r.cx()).abs() / NEAR).min(1.0);
            let k = 1.0 + MAGNIFY * near * (1.0 - far * far).max(0.0);
            let hop = self.hops.get(&icon.class).map_or(0.0, |t| {
                let t = (now.saturating_duration_since(*t).as_secs_f32() / self.hop().as_secs_f32().max(0.001)).min(1.0);
                // Up and down again, and a small one after it.
                if t < 0.65 {
                    (t / 0.65 * std::f32::consts::PI).sin() * 9.0
                } else {
                    ((t - 0.65) / 0.35 * std::f32::consts::PI).sin() * 2.5
                }
            });
            let side = icon.r.w * k;
            painter.image(&icon.image, icon.r.center(side, side).offset(0.0, -hop), 0.0);
        }
    }
    /// Light that spreads from a click.
    fn bloom(&self, c: &Canvas, b: &Bloom, area: Rect, now: Instant) {
        let t = (now.saturating_duration_since(b.from).as_secs_f32() / self.motion.bloom().as_secs_f32().max(0.001)).min(1.0);
        let out = 1.0 - (1.0 - t).powi(3);
        let far = 26.0 + out * area.w.max(area.h).min(300.0) * 0.55;
        let col = self.st.pal.accent.mix(Color::WHITE, 0.55);
        let a = 0.26 * (1.0 - t).powf(1.4);
        let p = light(&[(0.0, 1.0), (0.35, 0.62), (0.7, 0.18), (1.0, 0.0)].map(|(at, k)| (at, col.alpha(a * k))), (b.x, b.y), far);
        c.draw_circle((b.x, b.y), far, &p);
    }

    // ---- the pointer ----

    /// The pill under a place on the surface. A panel comes first.
    fn item_at(&self, x: f32, y: f32) -> Option<usize> {
        let hit = |i: &&(usize, &Item)| !i.1.going() && i.1.glass.target().body().contains(x, y);
        let all: Vec<(usize, &Item)> = self.items.iter().enumerate().collect();
        let tallest = all.iter().filter(hit).max_by(|a, b| a.1.page.size.1.total_cmp(&b.1.page.size.1));
        tallest.map(|i| i.0)
    }
    /// What is there: the pill, and the spot with its place in the view.
    fn spot_at(&self, x: f32, y: f32) -> Option<(usize, Spot)> {
        let at = self.item_at(x, y)?;
        let i = &self.items[at];
        let o = i.origin();
        // At the edge of the screen it is the same as a little below it, or one would have to aim.
        let (x, y) = (x - o.0, (y - o.1).max(0.0));
        for (l, r, _, _, spots) in i.page.lists.iter().rev() {
            if r.contains(x, y) {
                if self.rolls == Some(*l) {
                    return None;
                }
                let up = self.scrolls.get(l).map_or(0.0, |s| s.target());
                let hit = spots.iter().rfind(|s| s.r.contains(x - r.x, y - r.y + up))?;
                return Some((at, Spot { r: hit.r.offset(r.x, r.y - up), ..hit.clone() }));
            }
        }
        i.page.out.spots.iter().rfind(|s| s.r.contains(x, y)).cloned().map(|s| (at, s))
    }
    fn hover(&mut self, now: Instant) {
        let (on, grows) = (self.motion.follow(), self.st.cfg.magnify);
        let under = self.pointer.and_then(|(x, y)| self.item_at(x, y));
        let hit = self.pointer.and_then(|(x, y)| self.spot_at(x, y)).filter(|s| s.1.glow.is_some());
        for (n, i) in self.items.iter_mut().enumerate() {
            let near = if grows && under == Some(n) && !i.page.out.icons.is_empty() { 1.0 } else { 0.0 };
            if i.near.target() != near {
                i.near.go(now, near, on);
            }
            // The icons follow the pointer, wherever it goes.
            self.stale |= near > 0.0;
            let Some((_, s)) = hit.as_ref().filter(|h| h.0 == n) else {
                if i.glow.alpha.target() != 0.0 {
                    i.glow.alpha.go(now, 0.0, on);
                }
                continue;
            };
            let to = [s.r.x, s.r.y, s.r.w, s.r.h, s.glow.unwrap_or(0.0)];
            // Where there was no light it appears in place; otherwise it glides there.
            let fresh = i.glow.alpha.value(now) < 0.05;
            for (a, to) in i.glow.at.iter_mut().zip(to) {
                if fresh || on.is_none() {
                    self.stale |= a.target() != to;
                    a.set(to);
                } else if a.target() != to {
                    a.go(now, to, on);
                }
            }
            if i.glow.alpha.target() != 1.0 {
                i.glow.alpha.go(now, 1.0, on);
            }
        }
    }
    /// Can be clicked: the pointer should show it.
    pub fn over(&self) -> Option<Act> {
        self.pointer.and_then(|(x, y)| self.spot_at(x, y)).map(|s| s.1.act)
    }
    pub fn moved(&mut self, x: f32, y: f32, now: Instant) -> Vec<Effect> {
        self.pointer = Some((x, y));
        // One finger again, so the two are gone.
        if self.rolls.is_some_and(|l| !self.scrolls.get(&l).is_some_and(Animated::coasting)) {
            self.rolls = None;
        }
        if self.st.pointed(self.pointer, self.item_at(x, y).is_some(), now) {
            self.refresh(now);
        }
        if let Some(Act::Slide(s)) = self.down {
            let done = self.slide(s, x);
            self.refresh(now);
            return done;
        }
        // What the pointer comes to is chosen. Only when it moves: a list that scrolls below it chooses nothing.
        let from = *self.still.get_or_insert((x, y));
        self.free |= (x - from.0).hypot(y - from.1) > 4.0;
        if let Some(Act::Clip(id)) = self.over().filter(|_| self.free) {
            if let Some(at) = self.st.clips.found.iter().position(|f| *f == id).filter(|at| *at != self.st.clips.at) {
                let done = self.st.choose_clip(at);
                self.later.extend(done);
                self.refresh(now);
            }
        }
        if let Some(Act::Pick(id)) = self.over().filter(|_| self.free) {
            if self.st.start.choose(&id) {
                self.refresh(now);
            }
        }
        if self.st.wins.on() && self.free {
            let to = self.over().and_then(|a| if let Act::Go(w) | Act::Shut(w) = a { Some(w) } else { None });
            if self.st.wins.point(to) {
                self.refresh(now);
            }
        }
        let over = self.item_at(x, y).is_some_and(|i| self.items[i].id == Isle::Pill);
        if self.st.over != over {
            self.st.hover(over);
            self.refresh(now);
        } else {
            self.hover(now);
        }
        vec![]
    }
    pub fn left(&mut self, now: Instant) {
        self.pointer = None;
        self.halt(now);
        self.st.pointed(None, false, now);
        self.st.wins.pointed = None;
        self.st.hover(false);
        self.down = None;
        self.st.sliding = None;
        self.let_go(now);
        self.refresh(now);
    }
    fn let_go(&mut self, now: Instant) {
        let on = self.motion.bounce();
        self.items.iter_mut().for_each(|i| i.glass.press(false, on, now));
    }
    fn slide(&mut self, s: Slide, x: f32) -> Vec<Effect> {
        let here = |all: &[Spot]| all.iter().find(|p| p.act == Act::Slide(s)).map(|p| p.r);
        let find = |i: &Item| {
            let inside = || i.page.lists.iter().find_map(|l| Some((i.origin().0 + l.1.x, here(&l.4)?)));
            here(&i.page.out.spots).map(|r| (i.origin().0, r)).or_else(inside)
        };
        let Some((left, r)) = self.items.iter().find_map(find) else { return vec![] };
        // The thick ones have round ends that do not count.
        let end = if s == Slide::Song { 0.0 } else { r.h / 2.0 };
        let v = ((x - left - r.x - end) / (r.w - 2.0 * end)).clamp(0.0, 1.0);
        self.st.sliding = Some((s, v));
        self.st.slid(s, v)
    }
    pub fn pressed(&mut self, now: Instant) -> Vec<Effect> {
        let Some((x, y)) = self.pointer else { return vec![] };
        self.halt(now);
        // A notification that has only just come was not what this click was for.
        let fresh = |a: &Act| matches!(a, Act::Note(_) | Act::NotePress(..) | Act::NoteAway(_)) && self.st.open.is_none() && self.st.deck.fresh(now);
        let hit = self.spot_at(x, y).filter(|h| !fresh(&h.1.act));
        self.down = hit.as_ref().map(|h| h.1.act.clone());
        match hit {
            Some((_, Spot { act: Act::Slide(s), .. })) => {
                let done = self.slide(s, x);
                self.refresh(now);
                return done;
            }
            Some((_, Spot { act: Act::Field(f), .. })) => {
                self.st.act(Act::Field(f));
                self.place(f, x, false);
                self.caret = now;
                self.refresh(now);
            }
            Some((i, _)) => {
                let i = &mut self.items[i];
                i.blooms.push(Bloom { x, y, from: now });
                // A panel stays where it is, a pill gives way.
                if i.page.size.1 < 100.0 {
                    i.glass.press(true, self.motion.feedback(), now);
                }
            }
            // Beside everything: whoever was typing is done.
            None if matches!(self.st.open, Some(Panel::Clips | Panel::Start | Panel::Windows)) => {}
            None => {
                (self.st.field, self.st.choice) = (None, None);
                self.st.call(now);
                self.refresh(now);
            }
        }
        vec![]
    }
    /// The right or the middle button.
    pub fn other(&mut self, middle: bool, now: Instant) -> Vec<Effect> {
        let Some((x, y)) = self.pointer else { return vec![] };
        self.halt(now);
        let act = self.spot_at(x, y).and_then(|(_, s)| if middle { s.middle } else { s.alt });
        // Anywhere in the menu the right button leads back.
        let start = || self.st.open == Some(Panel::Start) && self.item_at(x, y).is_some_and(|i| self.items[i].id == self.st.host(Panel::Start));
        let act = act.or_else(|| (!middle && start()).then_some(Act::StartBack));
        act.map(|a| self.act(a, now)).unwrap_or_default()
    }
    pub fn released(&mut self, now: Instant) -> Vec<Effect> {
        self.let_go(now);
        let Some(down) = self.down.take() else { return vec![] };
        let done = match down {
            Act::Slide(s) => {
                let to = self.st.sliding.take();
                if let (Slide::Amount(key), Some((_, v))) = (s, to) {
                    self.refresh(now);
                    return vec![Effect::Set(key, crate::config::Config::at(key, v))];
                }
                let Some((t, (_, v))) = self.st.track.as_mut().zip(to).filter(|_| s == Slide::Song) else {
                    self.refresh(now);
                    return vec![];
                };
                let secs = v as f64 * t.duration;
                // It jumps at once, the player says so a little later.
                (t.position, t.at) = (secs, now);
                vec![Effect::Media(Cmd::Seek(secs))]
            }
            Act::Field(_) => return vec![],
            // Only where it was pressed: one can still think twice.
            a if self.over().as_ref() == Some(&a) => {
                self.begin_at_the_top(&a);
                let done = self.st.act(a.clone());
                // Below its button, which may have been scrolled.
                if matches!(a, Act::Choose(_)) {
                    let below = self.pointer.and_then(|(x, y)| self.spot_at(x, y)).map_or(0.0, |s| s.1.r.bottom() + 6.0);
                    self.scrolls.remove(&List::Choice);
                    self.st.choice = self.st.choice.map(|c| (c.0, below));
                }
                done
            }
            _ => return vec![],
        };
        self.caret = now;
        self.refresh(now);
        done
    }
    /// A list that rolls stays where it is now, as when somebody puts a finger on it.
    pub fn halt(&mut self, now: Instant) {
        if self.rolls.take().is_some() {
            for s in self.scrolls.values_mut().filter(|s| s.coasting()) {
                s.set(s.value(now));
            }
            self.trail.clear();
            self.stale = true;
            self.hover(now);
        }
    }
    /// Two fingers have moved it, `at` this many milliseconds.
    pub fn drag(&mut self, by: f32, at: u32, now: Instant) -> Vec<Effect> {
        if self.rolls.is_some_and(|l| self.scrolls.get(&l).is_some_and(Animated::coasting)) {
            self.halt(now);
        }
        let far = self.trail.last().map_or(0.0, |t| t.1) + by;
        self.trail.retain(|t| at.wrapping_sub(t.0) <= LATELY);
        self.trail.push((at, far));
        if let Some((x, y)) = self.pointer {
            let inside = |i: &Item| i.page.lists.iter().rfind(|l| l.2 > l.1.h && l.1.contains(x - i.origin().0, y - i.origin().1)).map(|l| l.0);
            self.rolls = self.item_at(x, y).and_then(|i| inside(&self.items[i]));
        }
        self.wheel(by, false, now)
    }
    /// The fingers are gone, and it goes on as fast as they were.
    pub fn lift(&mut self, at: u32, now: Instant) {
        let trail = std::mem::take(&mut self.trail);
        let Some(l) = self.rolls else { return };
        let most = self.items.iter().flat_map(|i| &i.page.lists).find(|x| x.0 == l).map_or(0.0, |x| (x.2 - x.1.h).max(0.0));
        let speed = if self.motion.reduced { 0.0 } else { speed(&trail, at) };
        if let Some(s) = self.scrolls.get_mut(&l) {
            s.coast(now, speed, (0.0, most));
        }
        self.rest(now);
    }
    /// What the pointer is on counts again once nothing rolls below it.
    pub fn rest(&mut self, now: Instant) {
        if self.trail.is_empty() && self.rolls.is_some_and(|l| self.scrolls.get(&l).is_none_or(|s| s.settled(now))) {
            self.halt(now);
        }
    }
    /// `by`: units downwards, `notch`: a wheel that clicks.
    pub fn wheel(&mut self, by: f32, notch: bool, now: Instant) -> Vec<Effect> {
        let Some((x, y)) = self.pointer else { return vec![] };
        let Some(i) = self.item_at(x, y).map(|i| &self.items[i]) else { return vec![] };
        let o = i.origin();
        let (x, y) = (x - o.0, y - o.1);
        let hit = i.page.lists.iter().rfind(|l| l.1.contains(x, y)).map(|l| (l.0, (l.2 - l.1.h).max(0.0)));
        if let Some((l, most)) = hit.filter(|h| h.1 > 0.0) {
            // What was open at one of its buttons would stay behind.
            if l == List::Settings {
                self.st.choice = None;
            }
            let s = self.scrolls.entry(l).or_insert_with(|| Animated::new(0.0));
            let to = (s.target() + by).clamp(0.0, most);
            // A touchpad moves it by itself, and smoothly.
            if notch {
                let _ = s.go(now, to, self.motion.scroll());
            } else {
                s.set(to)
            }
            self.stale = true;
            self.hover(now);
        } else if notch && by != 0.0 {
            if i.page.out.leaves.is_some_and(|r| r.contains(x, y)) {
                return self.act(Act::Day(views::leaf(&self.st, by.signum() as i64)), now);
            }
            let part = i.page.out.wheels.iter().find(|w| w.0.contains(x, y)).map(|w| (w.1.clone(), w.2.clone()));
            if let Some((up, down)) = part.or_else(|| i.page.out.wheel.clone()) {
                return self.act(if by < 0.0 { up } else { down }, now);
            }
        }
        vec![]
    }

    // ---- the keys ----

    /// Put the caret where the pointer is.
    fn place(&mut self, f: Field, x: f32, extend: bool) {
        let find = |i: &Item| Some((i.origin().0, *i.page.out.edits.iter().find(|e| e.0 == f)?));
        let Some((o, (_, r, size))) = self.items.iter().find_map(find) else { return };
        let t = self.st.drafts.entry(f).or_default();
        t.place(self.fonts.char_at(&t.text, size, 400, x - o - r.x), extend);
    }
    /// The text field that is being typed into.
    fn edit(&mut self, now: Instant, f: impl FnOnce(&mut TextBox)) {
        if let Some(field) = self.st.field {
            let t = self.st.drafts.entry(field).or_default();
            let before = t.text.clone();
            f(t);
            if t.text != before {
                match field {
                    Field::Clips => self.search(now),
                    Field::Wins => {
                        self.hold();
                        self.st.find_wins();
                    }
                    Field::Start => {
                        self.hold();
                        let done = self.st.search_start();
                        self.later.extend(done);
                        self.reveal(List::Start, rect(0.0, 0.0, 0.0, 0.0), now);
                    }
                    Field::Find => {
                        self.scrolls.remove(&List::Settings);
                    }
                    Field::Name => {
                        let done = self.st.set("name", self.st.drafts[&Field::Name].text.trim().into());
                        self.later.extend(done);
                    }
                    _ => {}
                }
            }
            self.caret = now;
            self.refresh(now);
        }
    }
    /// The keys have it now, until the pointer moves.
    fn hold(&mut self) {
        (self.still, self.free) = (self.pointer, false);
    }
    /// Something else is looked for: the best is at the top.
    fn search(&mut self, now: Instant) {
        self.hold();
        (self.st.clips.at, self.st.clips.asking) = (0, false);
        self.st.clips.found.clear();
        let done = self.st.find_clips();
        self.later.extend(done);
        self.reveal(List::Clips, crate::panels::clipboard::place(0), now);
    }
    pub fn typed(&mut self, text: &str, now: Instant) {
        self.edit(now, |t| t.insert(text));
    }
    pub fn go(&mut self, to: Move, select: bool, now: Instant) {
        self.edit(now, |t| t.go(to, select));
    }
    pub fn delete(&mut self, to: Move, now: Instant) {
        self.edit(now, |t| t.delete(to));
    }
    pub fn select_all(&mut self, now: Instant) {
        self.edit(now, |t| t.select_all());
    }
    pub fn selected(&self) -> String {
        self.st.field.and_then(|f| self.st.drafts.get(&f)).map(|t| t.selected()).unwrap_or_default()
    }
    pub fn act(&mut self, a: Act, now: Instant) -> Vec<Effect> {
        self.hold();
        self.begin_at_the_top(&a);
        let done = self.st.act(a);
        self.caret = now;
        self.refresh(now);
        done
    }
    /// Another page of the settings begins at its beginning.
    fn begin_at_the_top(&mut self, a: &Act) {
        if matches!(a, Act::Settings(_) | Act::Open(Panel::Settings)) {
            self.scrolls.remove(&List::Settings);
        }
    }
    /// The letters and the way things move, as the settings have them now.
    pub fn restyle(&mut self, now: Instant) {
        self.fonts = Fonts::new(&self.st.cfg.font);
        self.motion = self.st.cfg.motion();
        self.shadow = Shadow::new(self.shadow.scale(), strength(&self.st));
        self.refresh(now);
    }
    /// Up or down in the list of notifications, with the one that is chosen in view.
    pub fn pick(&mut self, by: i64, now: Instant) {
        let most = self.st.deck.all.len() as i64 - 1;
        if most < 0 {
            return;
        }
        let at = self.st.deck.pick.map_or(0, |p| (p as i64 + by).clamp(0, most)) as usize;
        self.st.deck.pick = Some(at);
        self.refresh(now);
        if let Some((_, r)) = views::rows(&self.st).get(at).copied() {
            self.reveal(List::Notes, r, now);
        }
    }
    /// Up or down in what was copied. One step beyond the end leads to the other end.
    pub fn pick_clip(&mut self, by: i64, now: Instant) {
        self.hold();
        let (at, last) = (self.st.clips.at as i64, self.st.clips.last() as i64);
        let to = match by {
            1 if at == last => 0,
            -1 if at == 0 => last,
            _ => at.saturating_add(by).clamp(0, last),
        } as usize;
        let done = self.st.choose_clip(to);
        self.later.extend(done);
        self.refresh(now);
        self.reveal(List::Clips, crate::panels::clipboard::place(to), now);
    }
    /// Omarchy opens its menu here. The keys have it at first, wherever the pointer is.
    pub fn start_called(&mut self, route: &str, menu: crate::logic::menu::Menu, now: Instant) -> Vec<Effect> {
        self.hold();
        let done = self.st.start_called(route, menu);
        self.caret = now;
        self.refresh(now);
        done
    }
    /// Alt+Tab, or with Shift.
    pub fn alt_tab(&mut self, back: bool, now: Instant) -> Vec<Effect> {
        self.hold();
        let done = self.st.alt_tab(back);
        self.refresh(now);
        done
    }
    pub fn alt_up(&mut self, now: Instant) -> Vec<Effect> {
        let done = self.st.alt_up();
        self.refresh(now);
        done
    }
    /// Another window is chosen by a key.
    pub fn pick_win(&mut self, f: impl FnOnce(&mut State), now: Instant) -> Vec<Effect> {
        self.hold();
        f(&mut self.st);
        self.refresh(now);
        vec![]
    }
    /// Something else in the menu is chosen by a key.
    pub fn pick_start(&mut self, f: impl FnOnce(&mut crate::panels::start::Start), now: Instant) {
        self.hold();
        f(&mut self.st.start);
        self.refresh(now);
        if let Some((l, r)) = self.st.start.place() {
            self.reveal(l, r, now);
        }
    }
    /// Scroll as far as it takes to see this part of a list.
    fn reveal(&mut self, l: List, r: Rect, now: Instant) {
        let Some(tall) = self.items.iter().find_map(|i| i.page.lists.iter().find(|x| x.0 == l).map(|x| x.1.h)) else { return };
        let s = self.scrolls.entry(l).or_insert_with(|| Animated::new(0.0));
        let to = s.target().min(r.y).max(r.bottom() - tall);
        if to != s.target() {
            s.go(now, to, self.motion.follow());
        }
        self.stale = true;
    }
    /// On to the next text field.
    pub fn tab(&mut self, now: Instant) {
        if self.st.open != Some(Panel::Home) {
            return;
        }
        let next = match self.st.field {
            Some(Field::Timer) => Field::Todo,
            Some(Field::Todo) => Field::Agenda,
            _ => Field::Timer,
        };
        // While a timer runs there is nowhere to type a new one.
        let there = |f: Field| self.items.iter().any(|i| i.page.out.edits.iter().any(|e| e.0 == f));
        self.act(Act::Field(if there(next) { next } else { Field::Todo }), now);
    }
}

/// How dark the shadow is. It lies on a wallpaper, so it must not be too dark.
fn strength(st: &State) -> f32 {
    let full = if st.pal.dark { 0.5 } else { 0.3 };
    full * st.cfg.shadows.clamp(0, 100) as f32 / 100.0
}
/// Where every pill goes, and how much of them there is room for. A panel stands where its pill was, as far as the screen
/// allows it, and the others move only as far as they have to.
fn layout(st: &State, fonts: &Fonts, width: f32) -> (Form, Vec<(Isle, Rect)>) {
    // What hangs from the edge is like a small panel: only what is in its way moves.
    let hangs = st.hangs();
    let own = || hangs.then(|| (Isle::Pill, views::pill_size(st, fonts)));
    let host = st.open.map(|p| (st.host(p), quick::size(st, p))).or_else(own);
    // It is in the middle of the screen, and not of the strip.
    let middle = hangs && host.is_some_and(|h| h.0 == Isle::Pill);
    let (mut form, gap, shift) = (0, st.cfg.gap.clamp(0, 40) as f32, st.shift());
    let mut shoulder = if hangs { SHOULDER } else { 0.0 };
    loop {
        let aside = |i: Isle| if i == Isle::Pill { shoulder } else { 0.0 };
        let mut all = strip::there(st, form);
        if let Some((h, _)) = host.filter(|h| !all.contains(&h.0)) {
            // Its pill has gone to make room, but the panel needs its place in the row.
            all = st.isles().into_iter().filter(|i| all.contains(i) || *i == h).collect();
        }
        let size = |i: &Isle| match *i {
            Isle::Pill if middle => views::rest_size(st, fonts),
            Isle::Pill => views::pill_size(st, fonts),
            i => (strip::width(st, fonts, i, form), strip::H),
        };
        let sizes: Vec<(f32, f32)> = all.iter().map(size).collect();
        let sum = |w: &[f32]| w.iter().sum::<f32>() + gap * (w.len() as f32 - 1.0);
        let at = host.and_then(|h| all.iter().position(|i| *i == h.0));
        // With the room for shoulders, where there are some.
        let shut: Vec<f32> = all.iter().zip(&sizes).map(|(i, s)| s.0 + if middle { 0.0 } else { 2.0 * aside(*i) }).collect();
        let mut wide = shut.clone();
        if let (Some(at), Some((h, s))) = (at, host) {
            wide[at] = s.0 + 2.0 * aside(h);
        }
        let room = width - 2.0 * GAP;
        // In the middle there has to be room at both sides of it.
        let tight = |at: usize| sum(&wide[..=at]).max(sum(&wide[at..])) - wide[at] / 2.0 > room / 2.0;
        if (sum(&wide) > room || at.is_some_and(|at| middle && tight(at))) && form < strip::LEAST {
            form += 1;
            continue;
        }
        // On a small screen the others come closer, before one of them would be over its edge.
        if sum(&wide) > room && shoulder > 0.0 {
            shoulder = 0.0;
            continue;
        }
        // The strip as it is without a panel, in the middle.
        let mut x = ((width - sum(&shut)) / 2.0).round() + shift.0;
        let mut left: Vec<f32> = shut.iter().map(|w| (x, x += w + gap).0).collect();
        if let Some(at) = at {
            left[at] = if middle { (width - wide[at]) / 2.0 } else { (left[at] + (shut[at] - wide[at]) / 2.0).round() };
            for i in at + 1..all.len() {
                left[i] = left[i].max(left[i - 1] + wide[i - 1] + gap);
            }
            for i in (0..at).rev() {
                left[i] = left[i].min(left[i + 1] - gap - wide[i]);
            }
        }
        // Back in from the sides of the screen.
        let mut from = GAP;
        for i in 0..all.len() {
            left[i] = left[i].max(from);
            from = left[i] + wide[i] + gap;
        }
        let mut to = width - GAP;
        for i in (0..all.len()).rev() {
            left[i] = left[i].min(to - wide[i]);
            to = left[i] - gap;
        }
        let margin = st.cfg.margin as f32;
        let place = |i: usize| {
            let (w, h) = host.filter(|_| at == Some(i)).map_or(sizes[i], |h| h.1);
            let down = if hangs && all[i] == Isle::Pill { 0.0 } else { shift.1 };
            rect(left[i] + aside(all[i]), margin + down, w, h)
        };
        let row = all.iter().enumerate().map(|(i, id)| (*id, place(i))).collect();
        return (form, row);
    }
}
fn key(st: &State, id: Isle, panel: Option<Panel>, form: Form) -> (u8, String) {
    if let Some(p) = panel {
        // Another menu is another view.
        let which = match p {
            Panel::Start => st.start.here.clone(),
            _ => String::new(),
        };
        return (100 + p as u8, which);
    }
    if id != Isle::Pill {
        return (50 + form, String::new());
    }
    match st.pill() {
        Pill::Idle => (1, String::new()),
        Pill::Media => (2, st.track.as_ref().map(|t| t.title.clone()).unwrap_or_default()),
        Pill::Timer => (4, String::new()),
        Pill::Toast => (5, String::new()),
        Pill::Note(key) => (9, key.to_string()),
        Pill::Next(_, title) => (6, title),
        Pill::Level(crate::state::Level::Volume { .. }) => (7, String::new()),
        Pill::Level(crate::state::Level::Light(_)) => (8, String::new()),
        Pill::Level(crate::state::Level::Mic { deaf }) => (10, deaf.to_string()),
        Pill::Recording(_) => (11, String::new()),
        Pill::Moment(m) => (12, m.key()),
    }
}
fn record(st: &State, fonts: &Fonts, id: Isle, panel: Option<Panel>, form: Form, size: (f32, f32)) -> Page {
    let (picture, mut out) = play(st, fonts, size, |ui| match (panel, id) {
        (Some(p), _) => quick::draw(ui, p),
        (_, Isle::Pill) => views::draw_pill(ui),
        _ => strip::draw(ui, id, form),
    });
    let mut ring = out.ring.map(|(r, q)| (None, r, q));
    let mut shots = vec![];
    let lists = out.lists.iter().map(|(l, r, total)| {
        let (p, o) = play(st, fonts, (r.w, *total), |ui| views::draw_list(ui, *l));
        ring = ring.or(o.ring.map(|(r, q)| (Some(*l), r, q)));
        shots.extend(o.shots.into_iter().map(|s| Shot { r: s.r.offset(r.x, r.y), ..s }));
        (*l, *r, *total, p, o.spots)
    });
    let lists = lists.collect();
    out.shots = shots;
    // Two forms of a pill that look the same are the same.
    let form = match id {
        Isle::Cpu | Isle::Memory => form.min(1),
        Isle::Status if form > 5 => form,
        Isle::Start | Isle::Status => form.min(2) / 2,
        _ => 0,
    };
    Page { key: key(st, id, panel, form), size, picture, lists, ring, out }
}
fn play(st: &State, fonts: &Fonts, size: (f32, f32), view: impl FnOnce(&mut Ui)) -> (Picture, Out) {
    let mut r = PictureRecorder::new();
    let canvas = r.begin_recording(sk(rect(0.0, 0.0, size.0, size.1)), false);
    let p = Painter { canvas, fonts, size };
    let mut ui = Ui::new(&p, st);
    view(&mut ui);
    let out = ui.out;
    (r.finish_recording_as_picture(None).expect("a recording that was begun"), out)
}
/// The frame around what is chosen.
fn frame(c: &Canvas, r: Rect, q: f32, col: Color) {
    let mut p = crate::draw::paint::ink(col);
    p.set_style(skia_safe::PaintStyle::Stroke).set_stroke_width(1.8);
    c.draw_rrect(crate::draw::paint::round(r.inset(0.9, 0.9), q), &p);
}
/// A list in its place. Where it goes on, it fades out instead of being cut off.
/// How fast fingers were at the end: a straight line through where they had been. If they rested before they left, it is nothing.
fn speed(trail: &[(u32, f32)], at: u32) -> f32 {
    let last: Vec<(f32, f32)> = trail.iter().map(|t| (at.wrapping_sub(t.0), t.1)).filter(|t| t.0 <= LATELY).map(|t| (-(t.0 as f32) / 1000.0, t.1)).collect();
    let n = last.len() as f32;
    let (t, y) = last.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0 / n, s.1 + p.1 / n));
    let (up, down) = last.iter().fold((0.0, 0.0), |s, p| (s.0 + (p.0 - t) * (p.1 - y), s.1 + (p.0 - t).powi(2)));
    if down > 1e-9 {
        up / down
    } else {
        0.0
    }
}
fn list(c: &Canvas, r: Rect, total: f32, y: f32, picture: &Picture, ring: Option<(Rect, f32, Color)>) {
    const SOFT: f32 = 16.0;
    // On whole points of the screen, or letters would be blurred.
    let k = c.local_to_device_as_3x3().scale_y().max(0.1);
    let y = (y * k).round() / k;
    c.save();
    c.clip_rect(sk(r), None, true);
    let most = (total - r.h).max(0.0);
    let soft = most > 0.5;
    if soft {
        c.save_layer_alpha_f(sk(r), 1.0);
    }
    c.save();
    c.translate((r.x, r.y - y));
    c.draw_picture(picture, None, None);
    if let Some((r, q, col)) = ring {
        frame(c, r, q, col);
    }
    c.restore();
    if soft {
        let ends = [((y / SOFT).clamp(0.0, 1.0), r.y, r.y + SOFT), (((most - y) / SOFT).clamp(0.0, 1.0), r.bottom(), r.bottom() - SOFT)];
        for (k, from, to) in ends {
            let mut p = gradient(&[(0.0, Color::BLACK.alpha(k)), (1.0, Color::BLACK.alpha(0.0))], (0.0, from), (0.0, to));
            p.set_blend_mode(BlendMode::DstOut);
            c.draw_rect(sk(rect(r.x, from.min(to), r.w, SOFT)), &p);
        }
        c.restore();
    }
    c.restore();
}
/// Bars that dance. Without sound they are dots.
fn bars(c: &Canvas, r: Rect, col: Color, levels: [f32; BANDS], playing: bool) {
    let p = crate::draw::paint::ink(if playing { col } else { col.alpha(0.6) });
    for (b, v) in r.columns(BANDS, 2.6).into_iter().zip(levels) {
        let h = 3.2 + (r.h - 3.2) * if playing { v.clamp(0.0, 1.0) } else { 0.0 };
        c.draw_rrect(crate::draw::paint::round(rect(b.x, r.cy() - h / 2.0, b.w, h), b.w / 2.0), &p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::store::Todo;
    use crate::render::busy;
    use crate::sources::notes::{Face, Note};
    use crate::state::tests::{song, state};
    use crate::state::{Level, Toast};

    const WIDE: f32 = 1440.0;
    fn scene(st: State, now: Instant) -> Scene {
        Scene::new(st, 1.0, WIDE, now)
    }
    #[test]
    fn the_space_above_and_below_is_the_same_everywhere() {
        let mut st = state();
        busy(&mut st);
        for note in [false, true] {
            if note {
                st.play(Some(song(true)));
            }
            for r in layout(&st, &Fonts::new(""), WIDE).1.iter().map(|i| i.1) {
                assert_eq!((r.y, r.bottom()), (st.cfg.margin as f32, st.cfg.margin as f32 + views::PILL_H));
            }
        }
    }
    #[test]
    fn agents_have_a_panel_of_ours() {
        let (mut st, now) = (state(), Instant::now());
        busy(&mut st);
        let theirs = Act::OmarchyPanel("omarchy.agents".into());
        let mut s = scene(st, now);
        let all: Vec<&Spot> = s.items.iter().flat_map(|i| &i.page.out.spots).collect();
        assert_eq!(all.iter().find(|p| p.act == Act::Open(Panel::Agents)).expect("the robot").alt, Some(theirs.clone()));
        assert!(!all.iter().any(|p| p.act == theirs));
        // Also when the widget is not on the bar of Omarchy, and there is nothing else beside it.
        for extras in [true, false] {
            if !extras {
                s.st.extras.clear();
            }
            s.st.open = None;
            s.act(Act::Open(Panel::Agents), now);
            s.refresh(now);
            let (x, w) = s.targets().iter().map(|t| (t.rect.x, t.rect.w)).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            assert!(w == 400.0 && x >= 0.0 && x + w <= WIDE, "{x} {w}");
        }
    }
    #[test]
    fn a_pointer_that_rests_chooses_nothing() {
        let now = Instant::now();
        let mut s = scene(state(), now);
        s.act(Act::Open(Panel::Clips), now);
        crate::panels::clipboard::sample(&mut s.st, crate::render::large_picture().unwrap());
        s.refresh(now);
        let i = s.items.iter().find(|i| !i.page.lists.is_empty()).unwrap();
        let (o, l) = (i.origin(), i.page.lists[0].1);
        let at = |n: f32| (o.0 + l.x + 90.0, o.1 + l.y + n * crate::panels::clipboard::place(1).y + 20.0);
        // The list came up below it.
        s.moved(at(4.0).0, at(4.0).1, now);
        s.moved(at(4.0).0 + 1.0, at(4.0).1, now);
        assert_eq!(s.st.clips.at, 0);
        s.moved(at(5.0).0, at(5.0).1, now);
        assert_eq!(s.st.clips.at, 5, "it was moved");
        // A key takes over, and the same place does not take it back.
        s.pick_clip(-1, now);
        s.moved(at(5.0).0, at(5.0).1, now);
        assert_eq!(s.st.clips.at, 4);
    }
    /// Where something that can be clicked is on the surface.
    fn find(s: &Scene, act: &Act) -> Rect {
        let one = |i: &Item| Some(i.page.out.spots.iter().find(|x| x.act == *act)?.r.offset(i.origin().0, i.origin().1));
        s.items.iter().filter(|i| !i.going()).find_map(one).unwrap_or_else(|| panic!("no {act:?}"))
    }
    fn item(s: &Scene, id: Isle) -> &Item {
        s.items.iter().find(|i| i.id == id).unwrap()
    }
    fn click(s: &mut Scene, act: Act, now: Instant) -> Vec<Effect> {
        let r = find(s, &act);
        s.moved(r.cx(), r.cy(), now);
        s.pressed(now);
        s.released(now)
    }
    fn paint(s: &mut Scene, now: Instant) {
        let mut to = skia_safe::surfaces::raster_n32_premul((WIDE as i32, 900)).unwrap();
        s.draw(to.canvas(), now);
    }
    /// The pills in order, without gaps smaller than there should be, and inside of the screen.
    fn tidy(st: &State, width: f32) -> Vec<(Isle, Rect)> {
        let (_, row) = layout(st, &Fonts::new(""), width);
        for w in row.windows(2) {
            assert!(w[1].1.x - w[0].1.right() >= GAP - 0.1, "{width}: {w:?}");
        }
        assert!(row[0].1.x >= GAP - 0.1 && row.last().unwrap().1.right() <= width - GAP + 0.1, "{width}: {row:?}");
        row
    }

    #[test]
    fn a_click_opens_the_panel_and_then_all_is_quiet() {
        let now = Instant::now();
        let mut st = state();
        busy(&mut st);
        let mut s = scene(st, now);
        assert!(!s.alive(now), "nothing moves at first");
        for (act, id) in [(Act::Toggle, Isle::Pill), (Act::Open(Panel::Quick), Isle::Status), (Act::Open(Panel::System), Isle::Cpu)] {
            click(&mut s, act, now);
            assert!(s.st.open.is_some() && s.alive(now));
            assert!(item(&s, id).glass.target().rect.h > 200.0, "{id:?}");
            let mut t = now;
            while s.alive(t) {
                paint(&mut s, t);
                t += Duration::from_millis(8);
                assert!(t - now < Duration::from_secs(3), "it never comes to rest");
            }
            assert!(t - now > Duration::from_millis(200));
            assert!(s.items.iter().all(|i| i.old.is_none() && !i.going()));
            s.pointer = None;
            s.act(Act::Close, now);
        }
    }
    #[test]
    fn under_the_pointer_only_the_keys_of_the_music_change() {
        let now = Instant::now();
        let at = |ms: u64| now + Duration::from_millis(ms);
        // From the cover to the end of the title, without the line of the time below them.
        let words = |s: &mut Scene, r: Rect, now: Instant| {
            let mut all = skia_safe::surfaces::raster_n32_premul((WIDE as i32, 60)).unwrap();
            s.draw(all.canvas(), now);
            let info = skia_safe::ImageInfo::new_n32_premul((60, 20), None);
            let mut px = vec![0u8; 60 * 20 * 4];
            assert!(all.read_pixels(&info, &mut px, 60 * 4, (r.x as i32 + 6, r.y as i32 + 4)));
            px
        };
        // A layer may round otherwise.
        let same = |a: &[u8], b: &[u8]| a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= 1);
        for keys in [false, true] {
            let mut st = state();
            st.play(Some(crate::state::Track { can_prev: keys, can_next: keys, ..song(true) }));
            let mut s = scene(st, now);
            let r = item(&s, Isle::Pill).glass.target().rect;
            let before = words(&mut s, r, now);
            assert!(before.iter().any(|b| *b != before[0]), "there is something to compare");
            s.moved(r.x + 20.0, r.cy(), now);
            assert!(s.alive(now), "the keys fade in");
            for ms in [0, 30, 80, 120, 200, 3000] {
                assert!(same(&words(&mut s, r, at(ms)), &before), "{keys}, after {ms} ms");
            }
            assert!(!s.alive(at(3000)));
            s.left(at(3000));
            for ms in [3000, 3080, 3200] {
                assert!(same(&words(&mut s, r, at(ms)), &before), "{keys}, back after {ms} ms");
            }
            // Away again halfway: it goes on from what can be seen.
            s.moved(r.x + 20.0, r.cy(), at(6000));
            let seen = item(&s, Isle::Pill).turn.value(at(6060));
            s.left(at(6060));
            let now = item(&s, Isle::Pill).turn.value(at(6060));
            assert!((0.1..0.9).contains(&seen) && (seen + now - 1.0).abs() < 0.01, "{seen}, {now}");
        }
    }
    #[test]
    fn the_strip_fits_on_every_screen() {
        let mut st = state();
        busy(&mut st);
        st.play(Some(song(true)));
        for width in [1024.0, 1280.0, 1440.0, 1920.0, 2560.0] {
            for p in [None, Some(Panel::Home), Some(Panel::Quick), Some(Panel::System), Some(Panel::Menu)] {
                st.open = p;
                let row = tidy(&st, width);
                assert!(row.iter().any(|r| r.0 == Isle::Status), "the clock is always there");
            }
        }
        st.open = None;
        let row = tidy(&st, 1920.0);
        let middle = (row[0].1.x + row.last().unwrap().1.right()) / 2.0;
        assert!((middle - 960.0).abs() <= 1.0, "in the middle of the screen");
    }
    #[test]
    fn a_panel_moves_only_what_is_in_its_way() {
        let mut st = state();
        busy(&mut st);
        let before = tidy(&st, 2560.0);
        st.open = Some(Panel::System);
        let after = tidy(&st, 2560.0);
        let at = before.iter().position(|r| r.0 == Isle::Cpu).unwrap();
        assert!((before[at].1.cx() - after[at].1.cx()).abs() <= 1.0, "it grows where it is");
        assert!(after[at + 1].1.x > before[at + 1].1.x && after[at - 1].1.x < before[at - 1].1.x);
    }
    fn loud(value: f32) -> Level {
        Level::Volume { value, muted: false }
    }
    fn toast() -> Toast {
        Toast { title: "Time is up".into(), body: "10m".into(), until: Instant::now() + Duration::from_secs(60) }
    }
    #[test]
    fn what_hangs_is_in_the_exact_middle() {
        type Make = fn(&mut State);
        let all: [(&str, Make); 10] = [
            ("microphone", |st| st.show_level(Level::Mic { deaf: true })),
            ("wifi", |st| st.show_lost("A network with a rather long name")),
            ("volume", |st| st.show_level(loud(0.5))),
            ("brightness", |st| st.show_level(Level::Light(0.5))),
            ("timer", |st| st.toast = Some(toast())),
            ("note", |st| drop(st.arrive(Note { live: Some(1), title: "Ann".into(), ..Default::default() }, Face::default()))),
            ("home", |st| drop(st.act(Act::Toggle))),
            ("clipboard", |st| drop(st.act(Act::Open(Panel::Clips)))),
            ("windows", |st| st.open = Some(Panel::Windows)),
            ("settings", |st| drop(st.act(Act::Open(Panel::Settings)))),
        ];
        for (name, make) in all {
            for width in [1280.0, 1440.0, 1920.0, 2560.0] {
                let mut st = state();
                busy(&mut st);
                // Nothing at the left and a lot at the right, and the other way round.
                for order in [&["start", "apps", "cpu", "memory", "pill", "extras", "status"][..], &["pill", "apps", "extras", "status"], &["start", "apps", "cpu", "memory", "status", "pill"]] {
                    st.cfg.order = order.iter().map(|i| i.to_string()).collect();
                    (st.open, st.level, st.toast, st.cfg.shift) = (None, None, None, true);
                    st.news.hush();
                    // These need the most room.
                    st.cfg.icons = "line".into();
                    st.now = 5 * 180;
                    make(&mut st);
                    assert!(st.hangs(), "{name}");
                    let row = tidy(&st, width);
                    let at = row.iter().position(|r| r.0 == Isle::Pill).unwrap();
                    let r = row[at].1;
                    // The widest panel on a small screen, and every pill at one side of it: there even the clock alone is in the way.
                    let most = if name == "settings" && width == 1280.0 && order.len() == 6 { 20.0 } else { 0.51 };
                    assert!((r.cx() - width / 2.0).abs() < most, "{name} on {width}: {row:?}");
                    assert_eq!(r.y, st.cfg.margin as f32);
                    for (_, n) in row.iter().enumerate().filter(|(i, _)| *i != at).map(|x| x.1) {
                        assert!(n.right() <= r.x - SHOULDER || n.x >= r.right() + SHOULDER, "{name}: room for the shoulders");
                    }
                }
            }
        }
    }
    #[test]
    fn a_timer_ends_while_another_panel_is_open() {
        let mut st = state();
        busy(&mut st);
        for width in [1024.0, 1440.0, 2560.0] {
            (st.open, st.toast) = (Some(Panel::Quick), Some(toast()));
            let row = tidy(&st, width);
            assert!(st.hangs() && row.iter().any(|r| r.0 == Isle::Pill && r.1.h == views::TOAST_H));
            assert_eq!(st.host(Panel::Quick), Isle::Status);
        }
        let s = scene(st, Instant::now());
        assert_eq!((item(&s, Isle::Pill).glass.target().hang, item(&s, Isle::Status).glass.target().hang), (1.0, 0.0));
    }
    #[test]
    fn the_volume_fills_the_bowl_and_then_all_is_quiet() {
        let now = Instant::now();
        let after = |ms: u64| now + Duration::from_millis(ms);
        let mut s = scene(state(), now);
        let (before, bowl) = (item(&s, Isle::Pill).glass.target(), views::bowl_size(&s.st));
        s.st.show_level(loud(0.4));
        s.refresh(now);
        let to = item(&s, Isle::Pill).glass.target();
        assert_eq!((to.hang, to.rect.w, to.rect.h, before.rect.h), (1.0, bowl.0, bowl.1, views::PILL_H));
        assert!(s.rim.value(now) == 0.0 && s.rim.target() == 0.4);
        let mut t = now;
        while s.alive(t) {
            paint(&mut s, t);
            t += Duration::from_millis(8);
            assert!(t < after(3000), "it never comes to rest");
        }
        // Another press: it swells a little, even if nothing is left to be raised, and does not swing.
        for v in [1.0, 1.0, 1.4] {
            t += Duration::from_secs(4);
            s.st.show_level(loud(v));
            s.refresh(t);
            let deep = |s: &Scene, ms: u64| item(s, Isle::Pill).glass.shape(t + Duration::from_millis(ms)).rect.h;
            let most = (0..600).step_by(5).map(|ms| deep(&s, ms)).fold(0.0, f32::max);
            assert!(s.alive(t) && most > bowl.1 + 1.0 && most < bowl.1 * 1.04 && deep(&s, 3000) == bowl.1, "{v}: {most}");
            assert!((0..600).all(|ms| deep(&s, ms) >= bowl.1));
            assert_eq!(s.rim.value(t + Duration::from_secs(3)), v);
            s.refresh(t + Duration::from_secs(3));
            assert!(!s.alive(t + Duration::from_secs(3)), "something else has changed, and that is no press");
        }
        s.st.level = None;
        s.refresh(t);
        assert_eq!(item(&s, Isle::Pill).glass.target(), before);
    }
    #[test]
    fn what_has_happened_comes_and_goes_without_swinging() {
        let now = Instant::now();
        let mut s = scene(state(), now);
        let rest = item(&s, Isle::Pill).glass.target();
        s.st.copied();
        s.refresh(now);
        let to = item(&s, Isle::Pill).glass.target();
        assert!(to.hang == 1.0 && to.rect.h > rest.rect.h && to.rect.bottom() + glass::REACH < low(&s.st));
        let mut t = now;
        while s.alive(t) {
            assert!(item(&s, Isle::Pill).glass.shape(t).rect.h <= to.rect.h + 0.01, "it goes too far");
            paint(&mut s, t);
            t += Duration::from_millis(8);
            assert!(t - now < Duration::from_secs(2), "it never comes to rest");
        }
        s.st.news.hush();
        s.refresh(t);
        assert_eq!(item(&s, Isle::Pill).glass.target(), rest);
    }
    #[test]
    fn the_bowl_needs_no_taller_surface() {
        let now = Instant::now();
        let mut s = scene(state(), now);
        let (low, bowl, mut deep) = (low(&s.st), views::bowl_size(&s.st).1, 0.0f32);
        for ms in (0..3000).step_by(4) {
            let t = now + Duration::from_millis(ms);
            if ms % 32 == 0 {
                s.st.show_level(loud(ms as f32 / 3000.0));
                s.refresh(t);
            }
            deep = s.shapes(t).iter().chain(&s.targets()).map(|s| s.rect.bottom()).fold(deep, f32::max);
        }
        assert!(deep > bowl && deep + glass::REACH <= low, "{deep} {low}");
    }
    #[test]
    fn without_animations_the_bowl_is_there_at_once() {
        let now = Instant::now();
        let mut st = state();
        st.cfg.animations = false;
        let mut s = scene(st, now);
        for v in [0.3, 0.6] {
            s.st.show_level(loud(v));
            s.refresh(now);
            assert!(!s.alive(now + Duration::from_millis(1)) && s.rim.value(now) == v);
            assert_eq!(item(&s, Isle::Pill).glass.shape(now).hang, 1.0);
        }
    }
    #[test]
    fn corners_count_for_the_notch_and_not_for_the_bowl() {
        let now = Instant::now();
        let mut st = state();
        st.cfg.corners = 0;
        st.toast = Some(toast());
        let mut s = scene(st, now);
        assert_eq!(item(&s, Isle::Pill).glass.target().radius, 0.0);
        s.st.show_level(loud(0.5));
        s.refresh(now);
        assert_eq!(item(&s, Isle::Pill).glass.target().radius, views::bowl_size(&s.st).0 / 2.0);
    }
    #[test]
    fn the_edge_above_a_notification_belongs_to_it() {
        let now = Instant::now();
        let mut st = state();
        st.arrive(Note { live: Some(1), title: "Ann".into(), ..Default::default() }, Face::default());
        let key = st.deck.front().unwrap().key;
        let mut s = scene(st, now);
        s.moved(WIDE / 2.0, 0.0, now);
        assert_eq!(s.over(), Some(Act::Note(key)));
        // A pill at rest leaves the edge alone.
        s.st.act(Act::NoteAway(key));
        s.refresh(now);
        s.moved(WIDE / 2.0, 1.0, now);
        assert_eq!(s.over(), None);
    }
    #[test]
    fn it_comes_out_of_the_line_and_goes_back() {
        let now = Instant::now();
        let mut st = state();
        (st.cfg.hide, st.wide) = ("always".into(), WIDE);
        let mut s = scene(st, now);
        assert!(s.items.is_empty());
        s.st.show_level(loud(0.5));
        s.refresh(now);
        let i = item(&s, Isle::Pill);
        assert!(i.glass.shape(now).rect.h <= LINE.1 && i.glass.target().body().y == 0.0);
        s.st.level = None;
        let t = now + Duration::from_secs(3);
        s.refresh(t);
        assert!(item(&s, Isle::Pill).going() && item(&s, Isle::Pill).glass.target().rect == s.st.line());
    }
    #[test]
    fn a_pill_that_comes_and_one_that_goes() {
        let now = Instant::now();
        let mut st = state();
        busy(&mut st);
        let windows = std::mem::take(&mut st.desk.windows);
        let mut s = scene(st, now);
        assert!(!s.items.iter().any(|i| i.id == Isle::Apps));
        s.st.desk.windows = windows;
        s.refresh(now);
        assert!(item(&s, Isle::Apps).there.value(now) < 0.1 && s.alive(now), "it fades in");
        s.st.desk.windows.clear();
        s.refresh(now + Duration::from_secs(1));
        assert!(item(&s, Isle::Apps).going());
        paint(&mut s, now + Duration::from_secs(3));
        assert!(!s.items.iter().any(|i| i.id == Isle::Apps));
    }
    #[test]
    fn without_animations_everything_is_there_at_once() {
        let now = Instant::now();
        let mut st = state();
        st.cfg.animations = false;
        let mut s = scene(st, now);
        click(&mut s, Act::Toggle, now);
        paint(&mut s, now + Duration::from_millis(1));
        assert!(!s.alive(now + Duration::from_millis(1)));
    }
    #[test]
    fn dragging_the_song_seeks_once() {
        let now = Instant::now();
        let mut st = state();
        st.play(Some(song(true)));
        st.act(Act::Toggle);
        let mut s = scene(st, now);
        let r = find(&s, &Act::Slide(Slide::Song));
        s.moved(r.x + 1.0, r.cy(), now);
        s.pressed(now);
        assert_eq!(s.moved(r.cx(), 500.0, now), []);
        assert_eq!(s.st.sliding, Some((Slide::Song, 0.5)));
        assert_eq!(s.released(now), [Effect::Media(Cmd::Seek(120.0))]);
        assert!(s.st.sliding.is_none() && (s.st.track.as_ref().unwrap().position - 120.0).abs() < 0.01);
    }
    #[test]
    fn dragging_the_volume_is_heard_at_once() {
        let now = Instant::now();
        let mut st = state();
        st.act(Act::Open(Panel::Quick));
        let mut s = scene(st, now);
        let r = find(&s, &Act::Slide(Slide::Volume));
        s.moved(r.cx(), r.cy(), now);
        assert_eq!(s.pressed(now), [Effect::Volume(0.5)]);
        assert_eq!(s.moved(r.right() + 90.0, r.cy(), now), [Effect::Volume(1.0)]);
        assert_eq!((s.released(now), s.st.sliding, s.st.sound.volume), (vec![], None, 1.0));
    }
    #[test]
    fn a_pointer_that_changes_nothing_draws_nothing() {
        let now = Instant::now();
        let mut s = scene(state(), now);
        let r = item(&s, Isle::Pill).glass.target().rect;
        s.moved(r.cx(), r.cy(), now);
        s.stale = false;
        s.moved(r.cx() + 3.0, r.cy(), now);
        assert!(!s.stale && !s.alive(now));
    }
    #[test]
    fn letting_go_somewhere_else_does_nothing() {
        let now = Instant::now();
        let mut st = state();
        st.act(Act::Toggle);
        let mut s = scene(st, now);
        let r = find(&s, &Act::Focus);
        s.moved(r.cx(), r.cy(), now);
        s.pressed(now);
        s.moved(r.cx(), 30.0, now);
        assert_eq!(s.released(now), []);
        assert!(s.st.timer.is_none());
    }
    #[test]
    fn the_other_buttons_have_their_own_meaning() {
        let now = Instant::now();
        let mut st = state();
        busy(&mut st);
        let class = st.desk.windows[0].class.clone();
        let mut s = scene(st, now);
        let r = find(&s, &Act::Window(class));
        s.moved(r.cx(), r.cy(), now);
        assert_eq!(s.other(false, now), []);
        assert!(matches!(&s.other(true, now)[..], [Effect::Desk(_, old)] if old.starts_with("closewindow")));
    }
    #[test]
    fn a_list_scrolls_and_its_rows_go_with_it() {
        let now = Instant::now();
        let mut st = state();
        st.todos = (0..12).map(|i| Todo { text: format!("Thing {i}"), done: false, day: st.day }).collect();
        st.act(Act::Toggle);
        let mut s = scene(st, now);
        let i = item(&s, Isle::Pill);
        let (_, r, total, ..) = i.page.lists[0];
        let o = i.origin();
        s.moved(o.0 + r.x + 40.0, o.1 + r.y + 5.0, now);
        assert_eq!(s.over(), Some(Act::TodoDone(0)));
        s.wheel(72.0, true, now);
        assert_eq!(s.over(), Some(Act::TodoDone(2)));
        s.wheel(9000.0, false, now);
        assert_eq!(s.scrolls[&List::Todos].target(), total - r.h);
        s.st.todos.truncate(1);
        s.refresh(now);
        assert_eq!(s.scrolls[&List::Todos].target(), 0.0, "a list that got short is seen from its beginning");
    }
    #[test]
    fn a_list_rolls_on_and_a_click_stops_it() {
        let now = Instant::now();
        let after = |ms: u64| now + Duration::from_millis(ms);
        let mut st = state();
        st.todos = (0..80).map(|i| Todo { text: format!("Thing {i}"), done: false, day: st.day }).collect();
        st.act(Act::Toggle);
        let mut s = scene(st, now);
        let (r, o) = (item(&s, Isle::Pill).page.lists[0].1, item(&s, Isle::Pill).origin());
        s.moved(o.0 + r.x + 40.0, o.1 + r.y + 5.0, now);
        for i in 0..10 {
            s.drag(12.0, 1000 + i * 8, after(i as u64 * 8));
        }
        assert_eq!((s.scrolls[&List::Todos].target(), s.over()), (120.0, None));
        s.lift(1080, after(80));
        // 12 units in 8 milliseconds.
        assert!((s.scrolls[&List::Todos].at(after(80)).1 - 1500.0).abs() < 5.0 && s.alive(after(100)));
        s.rest(after(200));
        assert_eq!(s.over(), None, "it still rolls");
        s.pressed(after(200));
        let at = s.scrolls[&List::Todos].target();
        assert!(at > 200.0 && at < 330.0 && s.scrolls[&List::Todos].value(after(900)) == at, "{at}");
        assert!(matches!(s.over(), Some(Act::TodoDone(n)) if n > 4), "the click is for what was to be seen");
        s.released(after(200));
        // Fingers that rested before they left.
        s.drag(-12.0, 5000, after(4000));
        s.drag(-12.0, 5008, after(4008));
        s.lift(5400, after(4400));
        assert!(!s.scrolls[&List::Todos].coasting() && s.rolls.is_none());
        // And it comes to rest by itself.
        s.drag(-30.0, 6000, after(5000));
        s.drag(-30.0, 6008, after(5008));
        s.lift(6010, after(5010));
        assert!(s.rolls.is_some());
        s.rest(after(9000));
        assert!(s.rolls.is_none() && s.over().is_some() && s.scrolls[&List::Todos].target() == 0.0);
    }
    #[test]
    fn typing_makes_a_todo() {
        let now = Instant::now();
        let mut st = state();
        st.act(Act::Toggle);
        let mut s = scene(st, now);
        s.typed("lost", now);
        assert!(s.st.drafts.is_empty(), "nobody asked for it");
        click(&mut s, Act::Field(Field::Todo), now);
        s.typed("Milk", now);
        assert!(item(&s, Isle::Pill).page.out.caret.is_some() && s.blinks(now).is_some());
        assert_eq!(s.act(Act::Submit(Field::Todo), now), [Effect::SaveTodos]);
        assert_eq!(s.st.todos[0].text, "Milk");
    }
    #[test]
    fn it_all_fits_on_a_small_screen() {
        let mut st = state();
        busy(&mut st);
        st.play(Some(song(true)));
        st.day = crate::logic::date::Date::new(2026, 8, 14);
        st.month = true;
        for screen in [768.0, 900.0, 1080.0] {
            st.room = height(5.0, screen) - 5.0 - 14.0;
            assert!(views::home_size(&st).1 <= st.room, "{screen}: {}", views::home_size(&st).1);
            for p in [Panel::Quick, Panel::Weather, Panel::System] {
                assert!(quick::size(&st, p).1 < st.room, "{p:?} on {screen}");
            }
        }
    }
}
