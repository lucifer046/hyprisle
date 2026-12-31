//! A piece of glass: shadow, tint, content and rim that all follow one shape.
//!
//! The shape is five numbers on springs. Everything is drawn from them, so no part can lag behind another.
//! What is behind the glass is blurred by Hyprland.
use crate::draw::color::Palette;
use crate::draw::motion::{Animated, Spring};
use crate::draw::paint::{gradient, round, sk};
use crate::draw::{rect, Rect};
use skia_safe::{images, AlphaType, Canvas, ClipOp, ColorType, Data, FilterMode, IRect, Image, ImageInfo, Paint};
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub rect: Rect,
    pub radius: f32,
}

pub struct Glass {
    /// Middle of the top edge, width, height, corner radius. That point stays put while the glass grows.
    values: [Animated; 5],
    /// It gives way a little under the finger.
    press: Animated,
}

impl Glass {
    pub fn new(s: Shape) -> Glass {
        Glass { values: Self::numbers(s).map(Animated::new), press: Animated::new(1.0) }
    }
    fn numbers(s: Shape) -> [f32; 5] {
        [s.rect.cx(), s.rect.y, s.rect.w, s.rect.h, s.radius]
    }
    fn from([cx, y, w, h, r]: [f32; 5]) -> Shape {
        let (w, h) = (w.max(1.0), h.max(1.0));
        Shape { rect: rect(cx - w / 2.0, y, w, h), radius: r.clamp(0.0, w.min(h) / 2.0) }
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
    /// Where it is right now.
    pub fn shape(&self, now: Instant) -> Shape {
        Self::from(std::array::from_fn(|i| self.values[i].value(now)))
    }
    pub fn target(&self) -> Shape {
        Self::from(std::array::from_fn(|i| self.values[i].target()))
    }
    pub fn scale(&self, now: Instant) -> f32 {
        self.press.value(now)
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.values.iter().all(|v| v.settled(now)) && self.press.settled(now)
    }
}

/// The shadows are computed once and stretched like a frame.
pub struct Shadow {
    panel: Image,
    pill: Image,
    scale: f32,
}

impl Shadow {
    pub fn new(scale: f32, strength: f32) -> Shadow {
        let image = |reach: f32, corner: f32| {
            let (reach, corner) = ((reach * scale).round(), (corner * scale).round());
            let n = ((reach + corner) * 2.0) as i32 + 2;
            let info = ImageInfo::new((n, n), ColorType::Alpha8, AlphaType::Premul, None);
            images::raster_from_data(&info, Data::new_copy(&shadow_pixels(n as u32, reach, corner, strength)), n as usize).expect("a small picture in memory")
        };
        Shadow { panel: image(REACH, CORNER), pill: image(NEAR.0, NEAR.1), scale }
    }
    pub fn scale(&self) -> f32 {
        self.scale
    }
    /// Only around the shape: the glass lets things through, and would look dirty with it underneath.
    fn draw(&self, canvas: &Canvas, s: Shape) {
        let k = self.scale;
        let deep = depth(s.rect.h);
        canvas.save();
        canvas.clip_rrect(round(s.rect, s.radius), ClipOp::Difference, true);
        canvas.scale((1.0 / k, 1.0 / k));
        for (image, reach, drop, there) in [(&self.pill, NEAR.0, NEAR.2, 1.0 - deep), (&self.panel, REACH, DROP, deep)] {
            if there <= 0.0 {
                continue;
            }
            let mid = image.width() / 2;
            let to = rect((s.rect.x - reach) * k, (s.rect.y - reach + drop) * k, (s.rect.w + 2.0 * reach) * k, (s.rect.h + 2.0 * reach) * k);
            let mut ink = Paint::default();
            ink.set_alpha_f(there);
            canvas.draw_image_nine(image, IRect::new(mid - 1, mid - 1, mid + 1, mid + 1), sk(to), FilterMode::Linear, Some(&ink));
        }
        canvas.restore();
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

/// How dark it is at each place: a wide soft fall-off, and a tight one where the glass touches.
fn shadow_pixels(n: u32, reach: f32, corner: f32, strength: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half - reach;
    let mut out = Vec::with_capacity((n * n) as usize);
    for y in 0..n {
        for x in 0..n {
            let (px, py) = ((x as f32 + 0.5 - half).abs(), (y as f32 + 0.5 - half).abs());
            let (qx, qy) = (px - edge + corner, py - edge + corner);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            let soft = (1.0 - (d / reach + 0.12).clamp(0.0, 1.0)).powi(3) * 0.62;
            let tight = (1.0 - (d / (reach * 0.22)).clamp(0.0, 1.0)).powi(2) * 0.30;
            out.push((((soft + tight) * strength).clamp(0.0, 1.0) * 255.0).round() as u8);
        }
    }
    out
}

/// Draw the glass with `content` clipped to it.
pub fn draw(canvas: &Canvas, s: Shape, scale: f32, shadow: &Shadow, p: &Palette, content: impl FnOnce(&Canvas)) {
    canvas.save();
    if scale != 1.0 {
        let (x, y) = s.rect.center_point();
        canvas.translate((x, y)).scale((scale, scale)).translate((-x, -y));
    }
    shadow.draw(canvas, s);
    let (top, bottom) = ((0.0, s.rect.y), (0.0, s.rect.bottom()));
    let full = body(s.rect.h);
    let tint = (p.tint.0.mix(p.panel.0, full), p.tint.1.mix(p.panel.1, full));
    canvas.draw_rrect(round(s.rect, s.radius), &gradient(&[(0.0, tint.0), (1.0, tint.1)], top, bottom));
    canvas.save();
    canvas.clip_rrect(round(s.rect, s.radius), None, true);
    content(canvas);
    canvas.restore();
    let mut line = gradient(&[(0.0, p.rim.0), (1.0, p.rim.1)], top, bottom);
    line.set_style(skia_safe::paint::Style::Stroke).set_stroke_width(1.0);
    canvas.draw_rrect(round(s.rect.inset(0.5, 0.5), s.radius - 0.5), &line);
    canvas.restore();
}

/// The shape as rectangles in whole units, for the blur behind it and for clicks. `inset`: how much smaller.
pub fn pieces(s: Shape, inset: f32) -> Vec<(i32, i32, i32, i32)> {
    let r = s.rect.inset(inset, inset);
    let q = (s.radius - inset).max(0.0);
    let (top, bottom) = (r.y.ceil() as i32, r.bottom().floor() as i32);
    let mut out: Vec<(i32, i32, i32, i32)> = vec![];
    for y in top..bottom {
        // How far the corner cuts into this line, at the end of it that is cut more.
        let deep = (r.y + q - y as f32).max(y as f32 + 1.0 - (r.bottom() - q)).clamp(0.0, q);
        let cut = q - (q * q - deep * deep).max(0.0).sqrt();
        let (x, right) = ((r.x + cut).ceil() as i32, (r.right() - cut).floor() as i32);
        match out.last_mut() {
            Some(l) if (l.0, l.2) == (x, right - x) => l.3 += 1,
            _ if right > x => out.push((x, y, right - x, 1)),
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
        let small = Shape { rect: rect(100.0, 6.0, 120.0, 46.0), radius: 23.0 };
        let mut g = Glass::new(small);
        g.move_to(Shape { rect: rect(0.0, 6.0, 320.0, 500.0), radius: 28.0 }, Motion::default().panel(), now);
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
        let (small, large) = (Shape { rect: rect(100.0, 6.0, 120.0, 46.0), radius: 23.0 }, Shape { rect: rect(0.0, 6.0, 320.0, 500.0), radius: 28.0 });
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
        let s = Shape { rect: rect(10.4, 6.0, 140.3, 46.0), radius: 23.0 };
        let all = pieces(s, 0.0);
        assert_eq!(all.iter().map(|p| p.3).sum::<i32>(), 46);
        for (x, y, w, h) in all {
            for (px, py) in [(x, y), (x + w, y), (x, y + h), (x + w, y + h)] {
                let (dx, dy) = ((px as f32 - s.rect.cx()).abs() - (s.rect.w / 2.0 - 23.0), (py as f32 - s.rect.cy()).abs());
                assert!(dx.max(0.0).hypot(dy) <= 23.01, "{px} {py}");
            }
        }
    }
}
