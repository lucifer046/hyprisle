//! The painter, on Skia. Places and sizes are in logical units; the canvas is scaled for the screen.
use crate::draw::color::Color;
use crate::draw::{rect, Rect};
use skia_safe::gradient::{shaders, Colors, Gradient, Interpolation};
use skia_safe::textlayout::{FontCollection, Paragraph, ParagraphBuilder, ParagraphStyle, RectHeightStyle, RectWidthStyle, TextAlign, TextStyle as SkTextStyle};
use skia_safe::{font_style::*, paint, BlendMode, Canvas, Color4f, Font, FontMgr, FontStyle, Image, Paint, PaintCap, PathBuilder, RRect, SamplingOptions, TileMode, Typeface};
use std::cell::RefCell;
use std::collections::HashMap;

pub fn sk(r: Rect) -> skia_safe::Rect {
    skia_safe::Rect::from_xywh(r.x, r.y, r.w, r.h)
}
pub fn round(r: Rect, radius: f32) -> RRect {
    let q = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    RRect::new_rect_xy(sk(r), q, q)
}
pub fn c4(c: Color) -> Color4f {
    Color4f::new(c.r, c.g, c.b, c.a)
}
pub fn ink(c: Color) -> Paint {
    let mut p = Paint::new(c4(c), None);
    p.set_anti_alias(true);
    p
}
fn shaded(stops: &[(f32, Color)], how: impl FnOnce(&Gradient) -> Option<skia_safe::Shader>) -> Paint {
    let colors: Vec<_> = stops.iter().map(|s| c4(s.1)).collect();
    let at: Vec<f32> = stops.iter().map(|s| s.0).collect();
    let mut p = Paint::default();
    p.set_anti_alias(true);
    p.set_shader(how(&Gradient::new(Colors::new(&colors, Some(&at), TileMode::Clamp, None), Interpolation::default())));
    p
}
/// From one colour to the next, along a line.
pub fn gradient(stops: &[(f32, Color)], from: (f32, f32), to: (f32, f32)) -> Paint {
    shaded(stops, |g| shaders::linear_gradient((from, to), g, None))
}
/// From the middle outwards.
pub fn light(stops: &[(f32, Color)], at: (f32, f32), radius: f32) -> Paint {
    shaded(stops, |g| shaders::radial_gradient((at, radius), g, None))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug)]
pub struct TextStyle {
    pub size: f32,
    pub weight: u16,
    pub align: Align,
    pub color: Color,
    pub wrap: bool,
}

/// Text, size, weight and width for breaking lines, to width and height.
type Sizes = HashMap<(String, u32, u16, u32), (f32, f32)>;

/// The fonts, and what is known about the size of texts. One for the whole program.
pub struct Fonts {
    all: FontCollection,
    family: String,
    /// Those of our own list that are installed, to choose from.
    pub there: Vec<String>,
    icons: Option<Typeface>,
    /// Omarchy's own signs, which lie where other fonts have others.
    marks: Option<Typeface>,
    sizes: RefCell<Sizes>,
}

/// Families that look right, best first. The first one that is installed is taken.
const FAMILIES: [&str; 5] = ["Inter", "Inter Variable", "Adwaita Sans", "Noto Sans", "Cantarell"];
const ICONS: [&str; 4] = ["Symbols Nerd Font", "JetBrainsMono Nerd Font", "JetBrainsMono NF", "CaskaydiaMono Nerd Font"];

impl Fonts {
    /// `wish`: the family somebody asked for, or nothing.
    pub fn new(wish: &str) -> Fonts {
        let mgr = FontMgr::new();
        // Asked for a family that is not there, the system hands out another one, so its list is what counts.
        let there: Vec<String> = mgr.family_names().collect();
        let has = |name: &&str| there.iter().any(|t| t.eq_ignore_ascii_case(name));
        let family = std::iter::once(wish).chain(FAMILIES).find(has).unwrap_or("sans-serif").to_string();
        let mut good: Vec<String> = FAMILIES.iter().filter(|f| has(f)).map(|f| f.to_string()).collect();
        if good.iter().any(|f| f == "Inter") {
            good.retain(|f| f != "Inter Variable");
        }
        let any = || there.iter().find(|n| n.contains("Nerd Font")).cloned();
        let icons = ICONS.iter().find(|n| has(n)).map(|n| n.to_string()).or_else(any);
        let icons = icons.and_then(|n| mgr.match_family_style(n, FontStyle::normal()));
        let marks = has(&"omarchy").then(|| mgr.match_family_style("omarchy", FontStyle::normal())).flatten();
        let mut all = FontCollection::new();
        all.set_default_font_manager(mgr, None);
        Fonts { all, family, there: good, icons, marks, sizes: Default::default() }
    }
    fn layout(&self, s: &str, t: TextStyle, width: f32) -> Paragraph {
        self.lay(s, t, width, if t.wrap { usize::MAX } else { 1 })
    }
    fn lay(&self, s: &str, t: TextStyle, width: f32, lines: usize) -> Paragraph {
        let mut style = SkTextStyle::new();
        style.set_font_families(&[&self.family]).set_font_size(t.size).set_foreground_paint(&ink(t.color));
        style.set_font_style(FontStyle::new(Weight::from(t.weight as i32), Width::NORMAL, Slant::Upright));
        style.set_subpixel(true).set_font_hinting(skia_safe::FontHinting::None);
        // Digits of the same width, so that a clock does not twitch.
        if s.contains(|c: char| c.is_ascii_digit()) {
            style.add_font_feature("tnum", 1);
        }
        // Some fonts pull a pair like 11 together all the same.
        if !s.chars().any(char::is_alphabetic) {
            style.add_font_feature("kern", 0);
        }
        let mut p = ParagraphStyle::new();
        p.set_text_style(&style).set_apply_rounding_hack(false);
        p.set_text_align(match t.align {
            Align::Left => TextAlign::Left,
            Align::Center => TextAlign::Center,
            Align::Right => TextAlign::Right,
        });
        if lines < usize::MAX {
            p.set_max_lines(lines).set_ellipsis("…");
        }
        let mut b = ParagraphBuilder::new(&p, self.all.clone());
        b.push_style(&style).add_text(s);
        let mut l = b.build();
        l.layout(width);
        l
    }
    /// Width and height. `wrap`: the width at which lines are broken.
    pub fn measure(&self, s: &str, size: f32, weight: u16, wrap: Option<f32>) -> (f32, f32) {
        let key = (s.to_string(), size.to_bits(), weight, wrap.map_or(0, f32::to_bits));
        if let Some(v) = self.sizes.borrow().get(&key) {
            return *v;
        }
        let t = TextStyle { size, weight, align: Align::Left, color: Color::WHITE, wrap: true };
        let l = self.layout(s, t, wrap.unwrap_or(f32::MAX));
        let v = (if wrap.is_some() { l.longest_line() } else { l.max_intrinsic_width() }, l.height());
        let mut all = self.sizes.borrow_mut();
        // A clock with seconds would fill it for ever.
        if all.len() > 600 {
            all.clear();
        }
        all.insert(key, v);
        v
    }
    /// How tall a text is in so many lines at the most, and whether that is all of it.
    pub fn lines(&self, s: &str, size: f32, width: f32, most: usize) -> (f32, bool) {
        let l = self.lay(s, TextStyle { size, weight: 400, align: Align::Left, color: Color::WHITE, wrap: true }, width, most);
        (l.height(), !l.did_exceed_max_lines())
    }
    /// How far from its beginning the caret stands before character `at`.
    pub fn caret_at(&self, s: &str, size: f32, weight: u16, at: usize) -> f32 {
        let units = s.chars().take(at).map(char::len_utf16).sum::<usize>();
        if units == 0 {
            return 0.0;
        }
        let l = self.layout(s, TextStyle { size, weight, align: Align::Left, color: Color::WHITE, wrap: true }, f32::MAX);
        l.get_rects_for_range(0..units, RectHeightStyle::Max, RectWidthStyle::Tight).iter().map(|b| b.rect.right).fold(0.0, f32::max)
    }
    /// Before which character a click at `x` puts the caret.
    pub fn char_at(&self, s: &str, size: f32, weight: u16, x: f32) -> usize {
        let l = self.layout(s, TextStyle { size, weight, align: Align::Left, color: Color::WHITE, wrap: true }, f32::MAX);
        let units = l.get_glyph_position_at_coordinate((x, 2.0)).position.max(0) as usize;
        let mut seen = 0;
        s.chars().take_while(|c| (seen + c.len_utf16() <= units).then(|| seen += c.len_utf16()).is_some()).count()
    }
}

/// So wide is the end of a text that fades out.
pub const SOFT: f32 = 22.0;

pub struct Painter<'a> {
    pub canvas: &'a Canvas,
    pub fonts: &'a Fonts,
    pub size: (f32, f32),
}

impl Painter<'_> {
    pub fn area(&self) -> Rect {
        rect(0.0, 0.0, self.size.0, self.size.1)
    }
    pub fn fill(&self, a: Rect, radius: f32, col: Color) {
        self.canvas.draw_rrect(round(a, radius), &ink(col));
    }
    pub fn fill_gradient(&self, a: Rect, radius: f32, stops: &[(f32, Color)]) {
        self.canvas.draw_rrect(round(a, radius), &gradient(stops, (a.x, a.y), (a.right(), a.y)));
    }
    /// The line lies inside of the shape.
    pub fn stroke(&self, a: Rect, radius: f32, width: f32, col: Color) {
        let mut p = ink(col);
        p.set_style(paint::Style::Stroke).set_stroke_width(width);
        self.canvas.draw_rrect(round(a.inset(width / 2.0, width / 2.0), radius - width / 2.0), &p);
    }
    pub fn circle(&self, x: f32, y: f32, radius: f32, col: Color) {
        self.canvas.draw_circle((x, y), radius, &ink(col));
    }
    /// It begins at the top and runs like a clock. `to` is a part of the whole way round.
    pub fn arc(&self, x: f32, y: f32, radius: f32, width: f32, to: f32, col: Color) {
        if to <= 0.002 {
            return;
        }
        let mut p = ink(col);
        p.set_style(paint::Style::Stroke).set_stroke_width(width).set_stroke_cap(PaintCap::Round);
        if to >= 0.999 {
            self.canvas.draw_circle((x, y), radius, &p);
        } else {
            self.canvas.draw_arc(sk(rect(x - radius, y - radius, radius * 2.0, radius * 2.0)), -90.0, to * 360.0, false, &p);
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn ring(&self, x: f32, y: f32, radius: f32, width: f32, value: f32, col: Color, track: Color) {
        self.arc(x, y, radius, width, 1.0, track);
        self.arc(x, y, radius, width, value.clamp(0.0, 1.0), col);
    }
    /// One line in the middle of `a`, cut off with dots where it is too long; or wrapped from the top.
    pub fn text(&self, s: &str, a: Rect, t: TextStyle) {
        if s.is_empty() || a.w <= 0.0 {
            return;
        }
        // A hair more, or a text that was measured for its place loses its last letter to rounding.
        let l = self.fonts.layout(s, t, a.w + 0.5);
        let y = if t.wrap { a.y } else { a.cy() - l.height() / 2.0 };
        if t.wrap {
            self.clipped(a, || l.paint(self.canvas, (a.x, y)));
        } else {
            l.paint(self.canvas, (a.x, y));
        }
    }
    /// So many lines at the most, from the top; the last one ends in dots if there is more.
    pub fn lines(&self, s: &str, a: Rect, size: f32, most: usize, color: Color) {
        self.fonts.lay(s, TextStyle { size, weight: 400, align: Align::Left, color, wrap: true }, a.w, most).paint(self.canvas, (a.x, a.y));
    }
    /// What somebody has typed: whole, however long it is.
    pub fn typed(&self, s: &str, x: f32, a: Rect, size: f32, weight: u16, color: Color) {
        let l = self.fonts.layout(s, TextStyle { size, weight, align: Align::Left, color, wrap: true }, f32::MAX);
        l.paint(self.canvas, (x, a.cy() - l.height() / 2.0));
    }
    pub fn measure(&self, s: &str, size: f32, weight: u16) -> f32 {
        self.fonts.measure(s, size, weight, None).0
    }
    /// A glyph of the icon font. It is centred by what can be seen of it, because these fonts place their glyphs differently.
    pub fn icon(&self, glyph: char, a: Rect, size: f32, col: Color) {
        let own = self.fonts.marks.as_ref().filter(|_| matches!(glyph as u32, 0xE900..=0xE9FF));
        let Some(face) = own.or(self.fonts.icons.as_ref()) else { return };
        let mut font = Font::from_typeface(face, size);
        font.set_subpixel(true).set_hinting(skia_safe::FontHinting::None);
        let id = font.unichar_to_glyph(glyph as i32);
        let mut b = [skia_safe::Rect::default()];
        font.get_bounds(&[id], &mut b, None);
        let at = (a.cx() - b[0].center_x(), a.cy() - b[0].center_y());
        self.canvas.draw_str(glyph.to_string(), at, &font, &ink(col));
    }
    /// A form written as in an SVG file, there in a square of `side`.
    pub fn shape(&self, path: &str, a: Rect, side: f32, col: Color) {
        let Some(path) = skia_safe::Path::from_svg(path) else { return };
        self.canvas.save();
        self.canvas.translate((a.x, a.y));
        self.canvas.scale((a.w / side, a.h / side));
        self.canvas.draw_path(&path, &ink(col));
        self.canvas.restore();
    }
    /// A picture that fills its place; what sticks out is cut off.
    pub fn image(&self, i: &Image, a: Rect, radius: f32) {
        let (w, h) = (i.width() as f32, i.height() as f32);
        let k = (a.w / w).max(a.h / h);
        let (sw, sh) = (a.w / k, a.h / k);
        let src = sk(rect((w - sw) / 2.0, (h - sh) / 2.0, sw, sh));
        self.canvas.save();
        self.canvas.clip_rrect(round(a, radius), None, true);
        let sampling = SamplingOptions::new(skia_safe::FilterMode::Linear, skia_safe::MipmapMode::Linear);
        self.canvas.draw_image_rect_with_sampling_options(i, Some((&src, skia_safe::canvas::SrcRectConstraint::Fast)), sk(a), sampling, &Paint::default());
        self.canvas.restore();
    }
    /// A curve of values from 0 to 1, with a soft light below it.
    pub fn chart(&self, a: Rect, values: &[f32], width: f32, col: Color) {
        if values.len() < 2 {
            return;
        }
        let step = a.w / (values.len() - 1) as f32;
        let at = |i: usize| (a.x + i as f32 * step, a.bottom() - values[i].clamp(0.0, 1.0) * a.h);
        let mut line = PathBuilder::new();
        line.move_to(at(0));
        for i in 1..values.len() {
            let (from, to) = (at(i - 1), at(i));
            let middle = (from.0 + to.0) / 2.0;
            line.cubic_to((middle, from.1), (middle, to.1), to);
        }
        let line = line.detach();
        let mut below = PathBuilder::new_path(&line);
        below.line_to((a.right(), a.bottom())).line_to((a.x, a.bottom())).close();
        self.canvas.draw_path(&below.detach(), &gradient(&[(0.0, col.alpha(col.a * 0.35)), (1.0, col.alpha(0.0))], (a.x, a.y), (a.x, a.bottom())));
        let mut p = ink(col);
        p.set_style(paint::Style::Stroke).set_stroke_width(width).set_stroke_cap(PaintCap::Round);
        self.canvas.draw_path(&line, &p);
    }
    pub fn check(&self, a: Rect, width: f32, col: Color) {
        let mut b = PathBuilder::new();
        b.move_to((a.x + a.w * 0.26, a.y + a.h * 0.53)).line_to((a.x + a.w * 0.43, a.y + a.h * 0.69)).line_to((a.x + a.w * 0.75, a.y + a.h * 0.34));
        let mut p = ink(col);
        p.set_style(paint::Style::Stroke).set_stroke_width(width).set_stroke_cap(PaintCap::Round).set_stroke_join(skia_safe::PaintJoin::Round);
        self.canvas.draw_path(&b.detach(), &p);
    }
    /// What is `w` wide and begins at the left of `a`. If it does not fit, it fades out towards the right end.
    pub fn fading(&self, a: Rect, w: f32, draw: impl FnOnce()) {
        if w <= a.w {
            return draw();
        }
        self.canvas.save_layer_alpha_f(sk(a), 1.0);
        self.canvas.clip_rect(sk(a), None, true);
        draw();
        let mut p = gradient(&[(0.0, Color::WHITE), (1.0, Color::WHITE.alpha(0.0))], (a.right() - SOFT, 0.0), (a.right(), 0.0));
        p.set_blend_mode(BlendMode::DstIn);
        self.canvas.draw_rect(sk(a), &p);
        self.canvas.restore();
    }
    pub fn clipped(&self, a: Rect, draw: impl FnOnce()) {
        self.canvas.save();
        self.canvas.clip_rect(sk(a), None, true);
        draw();
        self.canvas.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_caret_moves_with_the_text_and_back() {
        let f = Fonts::new("");
        for text in ["lunch 13:00", "नमस्ते", "日本語"] {
            let n = text.chars().count();
            assert_eq!(f.caret_at(text, 13.0, 400, 0), 0.0);
            assert!((f.caret_at(text, 13.0, 400, n) - f.measure(text, 13.0, 400, None).0).abs() < 1.0, "{text}");
        }
        let text = "lunch 13:00";
        for i in 0..=text.len() {
            assert_eq!(f.char_at(text, 13.0, 400, f.caret_at(text, 13.0, 400, i)), i);
        }
    }
    #[test]
    fn a_font_that_is_not_there_is_not_taken() {
        assert_ne!(Fonts::new("No Such Font 123").family, "No Such Font 123");
    }
    #[test]
    fn digits_are_all_as_wide() {
        let f = Fonts::new("");
        for w in [400, 600] {
            let all: Vec<f32> = ["11:11", "08:48", "17:41", "00:00"].iter().map(|s| f.measure(s, 13.0, w, None).0).collect();
            assert!(all.iter().all(|v| (v - all[0]).abs() < 0.05), "{} {w}: {all:?}", f.family);
        }
    }
}
