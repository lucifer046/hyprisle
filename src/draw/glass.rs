//! A piece of glass: shadow, tint, content and rim that all follow one shape.
//!
//! The shape is six numbers on springs. Everything is drawn from them, so no part can lag behind another. The last one says how
//! far it has melted into the edge of the screen: a pill, a wide U and a round one are the same glass.
//! What is behind the glass is blurred by Hyprland.
use crate::draw::color::Color;
use crate::draw::color::Palette;
use crate::draw::motion::{Animated, Spring};
use crate::draw::paint::{gradient, ink, light, round, sk};
use crate::draw::{rect, Rect};
use skia_safe::{images, paint::Style, AlphaType, Canvas, ClipOp, ColorType, Data, FilterMode, IRect, Image, ImageInfo, Paint, RRect};
use std::time::Instant;

/// How far the shadow reaches, in logical units.
pub const REACH: f32 = 30.0;
const CORNER: f32 = 22.0;
/// How far it falls.
const DROP: f32 = 5.0;
/// The same for a pill that rests in the strip: it ends before the windows below it begin.
const NEAR: (f32, f32, f32) = (7.0, 15.0, 1.0);
/// Up to this height it is a pill, and from the second one on a panel.
const LOW: (f32, f32) = (34.0, 90.0);

/// What hangs from the edge runs into it in curves as large as this.
pub const SHOULDER: f32 = 18.0;
/// How much wider and deeper a nudge makes it, as a part of its size.
const NUDGE: (f32, f32) = (0.012, 0.025);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// The place of what is on it. What can be seen of the glass is `body`.
    pub rect: Rect,
    pub radius: f32,
    /// 0 for a pill, 1 for glass that has melted into the edge of the screen.
    pub hang: f32,
}
/// The curves of a shape: at the top, at the bottom, and into the edge.
struct Curves {
    top: f32,
    bottom: f32,
    shoulder: f32,
}

impl Shape {
    pub fn new(rect: Rect, radius: f32) -> Shape {
        Shape { rect, radius, hang: 0.0 }
    }
    /// First it reaches the edge, and then the shoulders grow.
    fn up(&self) -> f32 {
        (self.hang * 2.0).clamp(0.0, 1.0)
    }
    /// Only what has nearly reached it has a shadow that goes on beyond the edge.
    fn stuck(&self) -> f32 {
        ((self.up() - 0.7) / 0.3).max(0.0)
    }
    pub fn body(&self) -> Rect {
        let top = self.rect.y * (1.0 - self.up());
        rect(self.rect.x, top, self.rect.w, self.rect.bottom() - top)
    }
    fn curves(&self) -> Curves {
        let (up, tall) = (self.up(), self.body().h);
        let shoulder = (SHOULDER.min(self.radius * 0.75) * (self.hang * 2.0 - 1.0).clamp(0.0, 1.0)).min(tall);
        let bottom = self.radius.min(self.rect.w / 2.0).min(tall / (2.0 - up)).min(tall - shoulder).max(0.0);
        Curves { top: bottom * (1.0 - up), bottom, shoulder }
    }
    /// The point that stays put when it gives way.
    fn hold(&self) -> (f32, f32) {
        (self.rect.cx(), self.rect.cy() * (1.0 - self.hang))
    }
    pub fn scaled(&self, k: f32) -> Shape {
        let ((x, y), r) = (self.hold(), self.rect);
        Shape { rect: rect(x - r.w * k / 2.0, y + (r.y - y) * k, r.w * k, r.h * k), radius: self.radius * k, hang: self.hang }
    }
    /// The sides with the corners at the bottom, and those with the corners at the top, so much smaller. Together they are all of a
    /// shape without shoulders. What hangs has no edge at the top.
    fn halves(&self, inset: f32) -> [RRect; 2] {
        let (b, c) = (self.body(), self.curves());
        let [t, q] = [c.top, c.bottom].map(|q| (q - inset).max(0.0));
        // The line at the top goes out of sight with the edge, and that of the lower half is never seen.
        [([0.0, 0.0, q, q], b.y - 4.0), ([t, t, 0.0, 0.0], b.y - self.up())].map(|(q, top)| {
            let r = rect(b.x + inset, top + inset, (b.w - 2.0 * inset).max(0.0), (b.bottom() - top - 2.0 * inset).max(0.0));
            RRect::new_rect_radii(sk(r), &q.map(|q| (q, q).into()))
        })
    }
    /// What is beside the shoulders, at the left and at the right: there the glass is hollow, so the rest is round.
    fn beside(&self) -> [RRect; 2] {
        let (b, s) = (self.body(), self.curves().shoulder);
        let (far, no) = (1e3, 0.0);
        [(b.x - far, [no, s, no, no]), (b.right(), [s, no, no, no])].map(|(x, q)| RRect::new_rect_radii(sk(rect(x, 0.0, far, far)), &q.map(|q| (q, q).into())))
    }
    /// Do something with each part of the outline. They are cut so that each is a rectangle with round corners or lies between two
    /// of them. The graphics chip draws these at once, and for a free path it would need large pictures of its own.
    fn with(&self, canvas: &Canvas, each: impl Fn(Part)) {
        if self.hang <= 0.0 {
            canvas.save();
            each(Part::Whole);
            canvas.restore();
            return;
        }
        let c = self.curves();
        let upper = sk(rect(self.rect.x - 1e3, -1e3, self.rect.w + 2e3, 1e3 + self.body().y + c.shoulder.max(c.top)));
        for (op, part) in [(ClipOp::Intersect, if c.shoulder > 0.0 { Part::Shoulders } else { Part::Upper }), (ClipOp::Difference, Part::Lower)] {
            canvas.save();
            // Without soft edges, so that the two meet without a seam.
            canvas.clip_rect(upper, op, false);
            each(part);
            canvas.restore();
        }
    }
    fn fill(&self, canvas: &Canvas, ink: &Paint) {
        self.with(canvas, |part| {
            match part {
                Part::Whole => canvas.draw_rrect(round(self.rect, self.radius), ink),
                Part::Lower => canvas.draw_rrect(self.halves(0.0)[0], ink),
                Part::Upper => canvas.draw_rrect(self.halves(0.0)[1], ink),
                Part::Shoulders => {
                    let (b, s) = (self.body(), self.curves().shoulder);
                    for r in self.beside() {
                        canvas.clip_rrect(r, ClipOp::Difference, true);
                    }
                    canvas.draw_rect(sk(rect(b.x - s, 0.0, b.w + 2.0 * s, s + 1.0)), ink)
                }
            };
        });
    }
    /// A line of one unit along the inside of the edge.
    fn border(&self, canvas: &Canvas, ink: &mut Paint) {
        ink.set_style(Style::Stroke).set_stroke_width(1.0);
        let fill = ink.clone().set_style(Style::Fill).clone();
        self.with(canvas, |part| {
            match part {
                Part::Whole => canvas.draw_rrect(round(self.rect.inset(0.5, 0.5), self.radius - 0.5), ink),
                Part::Lower => canvas.draw_drrect(self.halves(0.0)[0], self.halves(1.0)[0], &fill),
                Part::Upper => canvas.draw_drrect(self.halves(0.0)[1], self.halves(1.0)[1], &fill),
                Part::Shoulders => {
                    let (b, s) = (self.body(), self.curves().shoulder);
                    let r = s + 0.5;
                    canvas.draw_arc(sk(rect(b.x - s - r, s - r, 2.0 * r, 2.0 * r)), -90.0, 90.0, false, ink);
                    canvas.draw_arc(sk(rect(b.right() + s - r, s - r, 2.0 * r, 2.0 * r)), 180.0, 90.0, false, ink)
                }
            };
        });
    }
    /// Only what is on the glass.
    fn clip(&self, canvas: &Canvas) {
        if self.hang <= 0.0 {
            canvas.clip_rrect(round(self.rect, self.radius), None, true);
        } else {
            // Nothing is ever on the shoulders.
            self.halves(0.0).iter().for_each(|r| _ = canvas.clip_rrect(r, None, true));
        }
    }
    /// And only what is around it.
    fn around(&self, canvas: &Canvas, draw: impl Fn()) {
        self.with(canvas, |part| {
            let out = |r: RRect| _ = canvas.clip_rrect(r, ClipOp::Difference, true);
            match part {
                Part::Whole => out(round(self.rect, self.radius)),
                Part::Lower => out(self.halves(0.0)[0]),
                Part::Upper => out(self.halves(0.0)[1]),
                Part::Shoulders => {
                    for r in self.beside() {
                        canvas.save();
                        canvas.clip_rrect(r, None, true);
                        draw();
                        canvas.restore();
                    }
                    return;
                }
            }
            draw();
        });
    }
    /// A thick line that follows the sides and the bottom, `by` inside of them, from `high` down and up again. `v`: how much of it, from
    /// the left end. The colour must not let anything through, because the parts lie over each other.
    pub fn trail(&self, canvas: &Canvas, (by, high, wide): (f32, f32, f32), v: f32, col: Color) {
        let (b, q) = (self.body(), (self.curves().bottom - by).max(4.0));
        let (left, right) = (b.x + by, b.right() - by);
        // While it is still flat there is only the bottom.
        let low = (b.bottom() - by - q).max(high);
        let (side, bend, flat) = (low - high, q * std::f32::consts::FRAC_PI_2, (right - left - 2.0 * q).max(0.0));
        let fill = ink(col);
        let mut line = ink(col);
        line.set_style(Style::Stroke).set_stroke_width(wide);
        let mut rest = v.min(1.0) * (2.0 * (side + bend) + flat);
        // So much of the next part.
        let mut next = |long: f32| {
            let part = rest.clamp(0.0, long);
            rest -= long;
            part
        };
        let h = wide / 2.0;
        let dot = |x: f32, y: f32| _ = canvas.draw_circle((x, y), h, &fill);
        let bar = |x: f32, y: f32, w: f32, h: f32| _ = canvas.draw_rect(sk(rect(x, y, w, h)), &fill);
        let arc = |x: f32, from: f32, far: f32| _ = canvas.draw_arc(sk(rect(x - q, low - q, 2.0 * q, 2.0 * q)), from, -far.to_degrees(), false, &line);
        let (a, b1, c, d, e) = (next(side), next(bend) / q, next(flat), next(bend) / q, next(side));
        dot(left, high);
        bar(left - h, high, wide, a);
        let mut end = (left, high + a);
        if b1 > 0.0 {
            arc(left + q, 180.0, b1);
            end = (left + q - q * b1.cos(), low + q * b1.sin());
        }
        if c > 0.0 {
            bar(left + q - 0.5, low + q - h, c + 0.5, wide);
            end = (left + q + c, low + q);
        }
        if d > 0.0 {
            arc(right - q, 90.0, d);
            end = (right - q + q * d.sin(), low + q * d.cos());
        }
        if e > 0.0 {
            bar(right - h, low - e, wide, e + 0.5);
            end = (right, low - e);
        }
        dot(end.0, end.1);
    }
}
enum Part {
    /// Of a pill.
    Whole,
    Lower,
    Upper,
    Shoulders,
}

pub struct Glass {
    /// Middle of the top edge, width, height, corner radius, how far it hangs. That point stays put while the glass grows.
    values: [Animated; 6],
    /// It gives way a little under the finger.
    press: Animated,
    /// And it swells a little when what it shows changes.
    nudge: Animated,
}

impl Glass {
    pub fn new(s: Shape) -> Glass {
        Glass { values: Self::numbers(s).map(Animated::new), press: Animated::new(1.0), nudge: Animated::new(0.0) }
    }
    fn numbers(s: Shape) -> [f32; 6] {
        [s.rect.cx(), s.rect.y, s.rect.w, s.rect.h, s.radius, s.hang]
    }
    fn from([cx, y, w, h, r, hang]: [f32; 6]) -> Shape {
        let (w, h, hang) = (w.max(1.0), h.max(1.0), hang.clamp(0.0, 1.0));
        // What hangs is round only at the bottom, so there is room for more.
        let most = if hang > 0.0 { f32::MAX } else { w.min(h) / 2.0 };
        Shape { rect: rect(cx - w / 2.0, y, w, h), radius: r.clamp(0.0, most), hang }
    }
    /// Head for a shape from where it is, with the speed it has. `None` jumps there.
    pub fn move_to(&mut self, s: Shape, on: Option<Spring>, now: Instant) {
        for (v, to) in self.values.iter_mut().zip(Self::numbers(s)) {
            if v.target() == to && (on.is_some() || v.settled(now)) {
                continue;
            }
            match on {
                Some(_) => _ = v.go(now, to, on),
                None => v.set(to),
            }
        }
    }
    pub fn press(&mut self, down: bool, on: Option<Spring>, now: Instant) {
        let to = if down { 0.955 } else { 1.0 };
        if self.press.target() != to {
            match on {
                Some(_) => _ = self.press.go(now, to, on),
                None => self.press.set(to),
            }
        }
    }
    /// A key was pressed again. However fast they come, it only stays a little larger. The spring must not swing.
    pub fn kick(&mut self, on: Option<Spring>, now: Instant) {
        if let Some(s) = on {
            self.nudge.push(now, std::f32::consts::E * s.omega * (1.0 - self.nudge.value(now).clamp(0.0, 1.0)), s);
        }
    }
    /// Where it is right now.
    pub fn shape(&self, now: Instant) -> Shape {
        let mut all: [f32; 6] = std::array::from_fn(|i| self.values[i].value(now));
        let n = self.nudge.value(now);
        (all[2], all[3]) = (all[2] * (1.0 + n * NUDGE.0), all[3] * (1.0 + n * NUDGE.1));
        Self::from(all)
    }
    pub fn target(&self) -> Shape {
        Self::from(std::array::from_fn(|i| self.values[i].target()))
    }
    pub fn scale(&self, now: Instant) -> f32 {
        self.press.value(now)
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.values.iter().chain([&self.press, &self.nudge]).all(|v| v.settled(now))
    }
}

/// The shadows are computed once and stretched like a frame.
pub struct Shadow {
    panel: Image,
    pill: Image,
    scale: f32,
    strength: f32,
}

impl Shadow {
    pub fn new(scale: f32, strength: f32) -> Shadow {
        let image = |reach: f32, corner: f32| {
            let (reach, corner) = ((reach * scale).round(), (corner * scale).round());
            let n = ((reach + corner) * 2.0) as i32 + 2;
            let info = ImageInfo::new((n, n), ColorType::Alpha8, AlphaType::Premul, None);
            images::raster_from_data(&info, Data::new_copy(&shadow_pixels(n as u32, reach, corner, strength)), n as usize).expect("a small picture in memory")
        };
        Shadow { panel: image(REACH, CORNER), pill: image(NEAR.0, NEAR.1), scale, strength }
    }
    pub fn scale(&self) -> f32 {
        self.scale
    }
    /// Only around the shape: the glass lets things through, and would look dirty with it underneath.
    fn draw(&self, canvas: &Canvas, s: Shape) {
        s.around(canvas, || {
            let (b, k) = (s.body(), s.stuck());
            let deep = depth(b.h);
            if s.hang <= 0.0 {
                self.stretched(canvas, b, 1.0 - deep, deep);
            } else {
                // Below, its corners are soon rounder than those of the picture.
                let w = (s.hang * 8.0).min(1.0);
                let upper = sk(rect(b.x - 1e3, -1e3, b.w + 2e3, 1e3 + b.bottom() - s.curves().bottom));
                for (op, w) in [(ClipOp::Intersect, 0.0), (ClipOp::Difference, w)] {
                    canvas.save();
                    canvas.clip_rect(upper, op, false);
                    let (near, far) = ((1.0 - deep) * (1.0 - k), deep * (1.0 - k));
                    self.stretched(canvas, b, near * (1.0 - w), far * (1.0 - w));
                    self.hanging(canvas, &s, near * w, NEAR.0, NEAR.2);
                    self.hanging(canvas, &s, far * w + k, REACH, DROP);
                    canvas.restore();
                }
            }
        });
    }
    /// `near`: how much of the shadow of a pill, `far`: and of that of a panel.
    fn stretched(&self, canvas: &Canvas, r: Rect, near: f32, far: f32) {
        let k = self.scale;
        canvas.save();
        canvas.scale((1.0 / k, 1.0 / k));
        for (image, reach, drop, there) in [(&self.pill, NEAR.0, NEAR.2, near), (&self.panel, REACH, DROP, far)] {
            if there <= 0.0 {
                continue;
            }
            let mid = image.width() / 2;
            let to = rect((r.x - reach) * k, (r.y - reach + drop) * k, (r.w + 2.0 * reach) * k, (r.h + 2.0 * reach) * k);
            let mut ink = Paint::default();
            ink.set_alpha_f(there);
            canvas.draw_image_nine(image, IRect::new(mid - 1, mid - 1, mid + 1, mid + 1), sk(to), FilterMode::Linear, Some(&ink));
        }
        canvas.restore();
    }
    /// The corners of what hangs can be of any size, which a picture that is stretched cannot follow.
    fn hanging(&self, canvas: &Canvas, s: &Shape, much: f32, reach: f32, drop: f32) {
        const STEPS: usize = 14;
        // So far inside it begins: it falls down a little, and is seen there too.
        let inner = drop + 1.0;
        let (r, q) = (s.body().offset(0.0, drop), s.curves().bottom.max(inner));
        if much <= 0.0 {
            return;
        }
        // From inside of the edge to where it ends. Most of it happens near the edge.
        let one = |i: usize| {
            let t = (i as f32 / (STEPS - 1) as f32).powf(1.6);
            (t, Color::BLACK.alpha(much * self.strength * fall(t * (inner + reach) - inner, reach)))
        };
        let side: Vec<(f32, Color)> = (0..STEPS).map(one).collect();
        let part = |r: Rect, mut ink: Paint| {
            ink.set_anti_alias(false);
            canvas.draw_rect(sk(r), &ink);
        };
        let (low, x) = (r.bottom() - q, (r.x + q, r.right() - q));
        part(rect(r.x - reach, 0.0, reach + inner, low), gradient(&side, (r.x + inner, 0.0), (r.x - reach, 0.0)));
        part(rect(r.right() - inner, 0.0, reach + inner, low), gradient(&side, (r.right() - inner, 0.0), (r.right() + reach, 0.0)));
        part(rect(x.0, r.bottom() - inner, x.1 - x.0, reach + inner), gradient(&side, (0.0, r.bottom() - inner), (0.0, r.bottom() + reach)));
        let from = (q - inner) / (q + reach);
        let corner: Vec<(f32, Color)> = side.iter().map(|(t, c)| (from + t * (1.0 - from), *c)).collect();
        part(rect(r.x - reach, low, reach + q, reach + q), light(&corner, (x.0, low), q + reach));
        part(rect(x.1, low, reach + q, reach + q), light(&corner, (x.1, low), q + reach));
    }
}
/// How much of a panel it is already, by its height.
fn depth(h: f32) -> f32 {
    ((h - LOW.0) / (LOW.1 - LOW.0)).clamp(0.0, 1.0)
}

/// How much of the body of a panel it has. A notification is lower than a panel and has as much to read.
fn body(h: f32) -> f32 {
    ((h - LOW.0) / (crate::panels::views::TOAST_H - LOW.0)).clamp(0.0, 1.0)
}

/// How dark it is so far from the glass: a wide soft fall-off, and a tight one where the glass touches.
fn fall(d: f32, reach: f32) -> f32 {
    let soft = (1.0 - (d / reach + 0.12).clamp(0.0, 1.0)).powi(3) * 0.62;
    let tight = (1.0 - (d / (reach * 0.22)).clamp(0.0, 1.0)).powi(2) * 0.30;
    soft + tight
}
/// How dark it is at each place.
fn shadow_pixels(n: u32, reach: f32, corner: f32, strength: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half - reach;
    let mut out = Vec::with_capacity((n * n) as usize);
    for y in 0..n {
        for x in 0..n {
            let (px, py) = ((x as f32 + 0.5 - half).abs(), (y as f32 + 0.5 - half).abs());
            let (qx, qy) = (px - edge + corner, py - edge + corner);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            out.push(((fall(d, reach) * strength).clamp(0.0, 1.0) * 255.0).round() as u8);
        }
    }
    out
}

/// Draw the glass with `content` clipped to it.
pub fn draw(canvas: &Canvas, s: Shape, scale: f32, shadow: &Shadow, p: &Palette, content: impl FnOnce(&Canvas)) {
    canvas.save();
    if scale != 1.0 {
        let (x, y) = s.hold();
        canvas.translate((x, y)).scale((scale, scale)).translate((-x, -y));
    }
    shadow.draw(canvas, s);
    let b = s.body();
    let (top, bottom) = ((0.0, b.y), (0.0, b.bottom()));
    let full = body(s.rect.h);
    let tint = (p.tint.0.mix(p.panel.0, full), p.tint.1.mix(p.panel.1, full));
    let fill = gradient(&[(0.0, tint.0), (1.0, tint.1)], top, bottom);
    s.fill(canvas, &fill);
    canvas.save();
    s.clip(canvas);
    content(canvas);
    canvas.restore();
    let mut line = gradient(&[(0.0, p.rim.0), (1.0, p.rim.1)], top, bottom);
    s.border(canvas, &mut line);
    canvas.restore();
}

/// The shape as rectangles in whole units, for the blur behind it and for clicks. `inset`: how much smaller.
pub fn pieces(s: Shape, inset: f32) -> Vec<(i32, i32, i32, i32)> {
    let (b, c) = (s.body(), s.curves());
    let (left, right, low) = (b.x + inset, b.right() - inset, b.bottom() - inset);
    // At the edge of the screen there is nothing to stay away from.
    let high = b.y + inset * (1.0 - s.up());
    let cut = |q: f32, deep: f32| q - (q * q - deep.clamp(0.0, q).powi(2)).max(0.0).sqrt();
    let (t, q) = ((c.top - inset).max(0.0), (c.bottom - inset).max(0.0));
    let mut out: Vec<(i32, i32, i32, i32)> = vec![];
    for y in high.ceil() as i32..low.floor() as i32 {
        // How far the corner cuts into this line, at the end of it that is cut more.
        let mut in_by = cut(t, high + t - y as f32).max(cut(q, y as f32 + 1.0 - (low - q)));
        if c.shoulder > 0.0 {
            let (round, deep) = (c.shoulder + inset, (c.shoulder - y as f32 - 1.0).max(0.0));
            in_by += (round * round - deep * deep).max(0.0).sqrt() - round;
        }
        let (x, end) = ((left + in_by).ceil() as i32, (right - in_by).floor() as i32);
        match out.last_mut() {
            Some(l) if (l.0, l.2) == (x, end - x) => l.3 += 1,
            _ if end > x => out.push((x, y, end - x, 1)),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::motion::Motion;
    use std::time::Duration;

    #[test]
    fn it_grows_from_the_middle_of_its_top_edge() {
        let now = Instant::now();
        let small = Shape::new(rect(100.0, 6.0, 120.0, 46.0), 23.0);
        let mut g = Glass::new(small);
        g.move_to(Shape::new(rect(0.0, 6.0, 320.0, 500.0), 28.0), Motion::default().panel(), now);
        for ms in (0..900).step_by(8) {
            let s = g.shape(now + Duration::from_millis(ms));
            assert!((s.rect.cx() - 160.0).abs() < 0.01 && (s.rect.y - 6.0).abs() < 0.01, "{s:?}");
            assert!(s.radius <= s.rect.h.min(s.rect.w) / 2.0);
        }
        assert!(g.settled(now + Duration::from_secs(2)));
    }
    #[test]
    fn the_shadow_of_a_pill_ends_above_the_windows() {
        assert_eq!((depth(crate::panels::views::PILL_H), depth(300.0)), (0.0, 1.0));
        // Straight below the middle, 5 units away.
        let k = 4.0;
        let (reach, corner) = (NEAR.0 * k, NEAR.1 * k);
        let n = ((reach + corner) * 2.0) as u32 + 2;
        let all = shadow_pixels(n, reach, corner, 0.5);
        let at = |d: f32| all[((n as f32 - reach + (d - NEAR.2) * k) as u32 * n + n / 2) as usize];
        assert!(at(5.0) < 5 && at(1.2) > 40, "{} {}", at(5.0), at(1.2));
    }
    #[test]
    fn whatever_has_to_be_read_has_the_body_of_a_panel() {
        use crate::panels::views::{PILL_H, TOAST_H};
        assert_eq!((body(PILL_H), body(TOAST_H), body(400.0)), (0.0, 1.0, 1.0));
    }
    #[test]
    fn it_turns_round_without_a_jump() {
        let now = Instant::now();
        let (small, large) = (Shape::new(rect(100.0, 6.0, 120.0, 46.0), 23.0), Shape::new(rect(0.0, 6.0, 320.0, 500.0), 28.0));
        let mut g = Glass::new(small);
        g.move_to(large, Motion::default().panel(), now);
        let half = now + Duration::from_millis(90);
        let before = g.shape(half);
        g.move_to(small, Motion::default().retreat(), half);
        let after = g.shape(half + Duration::from_micros(100));
        assert!((before.rect.h - after.rect.h).abs() < 1.0 && before.rect.h > 60.0, "{before:?} {after:?}");
    }
    #[test]
    fn the_pieces_stay_inside_of_the_shape() {
        let s = Shape::new(rect(10.4, 6.0, 140.3, 46.0), 23.0);
        let all = pieces(s, 0.0);
        assert_eq!(all.iter().map(|p| p.3).sum::<i32>(), 46);
        for (x, y, w, h) in all {
            for (px, py) in [(x, y), (x + w, y), (x, y + h), (x + w, y + h)] {
                let (dx, dy) = ((px as f32 - s.rect.cx()).abs() - (s.rect.w / 2.0 - 23.0), (py as f32 - s.rect.cy()).abs());
                assert!(dx.max(0.0).hypot(dy) <= 23.01, "{px} {py}");
            }
        }
    }
    fn bowl() -> Shape {
        Shape { rect: rect(613.0, 5.0, 214.0, 125.0), radius: 107.0, hang: 1.0 }
    }
    #[test]
    fn what_hangs_begins_at_the_edge_and_its_contents_stay() {
        let now = Instant::now();
        let mut g = Glass::new(Shape::new(rect(620.0, 5.0, 200.0, 30.0), 15.0));
        g.move_to(bowl(), Motion::default().panel(), now);
        let mut last = g.shape(now);
        for ms in (0..1200).step_by(4) {
            // It changes its mind on the way.
            let t = now + Duration::from_millis(ms);
            if ms == 100 {
                g.move_to(Shape::new(rect(620.0, 5.0, 200.0, 30.0), 15.0), Motion::default().retreat(), t);
            } else if ms == 180 {
                g.move_to(bowl(), Motion::default().panel(), t);
            }
            let s = g.shape(t);
            let (a, b, c) = (last.body(), s.body(), s.curves());
            assert!((s.rect.y - 5.0).abs() < 0.01 && (0.0..=5.01).contains(&b.y), "{s:?}");
            assert!((a.y - b.y).abs() < 1.0 && (a.w - b.w).abs() < 4.0 && (a.bottom() - b.bottom()).abs() < 8.0, "a jump at {ms}: {last:?} {s:?}");
            assert!(c.bottom + c.top.max(c.shoulder) <= b.h + 0.01 && c.bottom <= b.w / 2.0 + 0.01);
            last = s;
        }
        let c = last.curves();
        assert_eq!((last.body(), c.top, c.bottom, c.shoulder), (rect(613.0, 0.0, 214.0, 130.0), 0.0, 107.0, SHOULDER));
        assert!(g.settled(now + Duration::from_secs(3)));
    }
    #[test]
    fn the_blur_stays_inside_of_what_hangs() {
        for hang in [0.1, 0.3, 0.5, 0.7, 0.9, 1.0] {
            for (radius, h) in [(107.0, 125.0), (28.0, 90.3), (0.0, 62.0), (15.0, 31.0)] {
                let s = Shape { rect: rect(613.4, 5.0, 214.3, h), radius, hang };
                // Painted, and then looked up: both have to come from the same outline.
                let mut to = skia_safe::surfaces::raster_n32_premul((1440, 200)).unwrap();
                let canvas = to.canvas();
                s.fill(canvas, &ink(Color::WHITE));
                let seen = to.image_snapshot();
                let pixels = seen.peek_pixels().unwrap();
                let all = pieces(s, 0.0);
                let inside: i32 = all.iter().map(|p| p.2 * p.3).sum();
                for (x, y, w, h) in all {
                    for (px, py) in [(x, y), (x + w - 1, y), (x, y + h - 1), (x + w - 1, y + h - 1)] {
                        // Skia draws its curves to about a tenth of a pixel.
                        assert!(pixels.get_color((px, py)).a() > 225, "{px} {py} of {s:?}");
                    }
                }
                let white = (0..200).flat_map(|y| (0..1440).map(move |x| (x, y))).filter(|p| pixels.get_color(*p).a() > 250).count() as i32;
                assert!(white - inside < 2 * 200 && inside > 0, "{white} {inside}: nearly all of it is blurred");
            }
        }
    }
    #[test]
    fn a_key_that_is_held_does_not_shake_it_apart() {
        let (now, on) = (Instant::now(), Motion::default().retreat());
        let mut g = Glass::new(bowl());
        let (mut most, mut least) = (0.0f32, 125.0f32);
        for ms in (0..3000).step_by(3) {
            let t = now + Duration::from_millis(ms);
            if ms % 33 == 0 {
                g.kick(on, t);
            }
            let h = g.shape(t).rect.h;
            (most, least) = (most.max(h - 125.0), least.min(h));
        }
        assert!(most > 1.0 && most < 1.5 * 125.0 * NUDGE.1 && least >= 125.0, "{most} {least}: it swells, and never swings back");
        assert!(!g.settled(now + Duration::from_millis(3000)) && g.settled(now + Duration::from_secs(6)));
        g.kick(None, now);
        assert_eq!(Glass::new(bowl()).shape(now), bowl());
    }
}
