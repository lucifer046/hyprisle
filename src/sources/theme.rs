//! The colours of the Omarchy theme, also when another one is chosen.
use super::{thread, Msg, Post};
use crate::config::theme_dir;
use crate::draw::color::{readable, rgb, Color, Palette};
use inotify::{Inotify, WatchMask};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

static STRENGTH: AtomicU32 = AtomicU32::new(0);
/// How much body the glass has from now on.
pub fn set_strength(v: f32) {
    STRENGTH.store(v.to_bits(), Ordering::Relaxed);
}
fn strength() -> f32 {
    f32::from_bits(STRENGTH.load(Ordering::Relaxed))
}
/// `strength`: how much body the glass has.
pub fn load(strength: f32) -> Palette {
    let text = std::fs::read_to_string(theme_dir().join("theme/colors.toml")).unwrap_or_default();
    palette(&text, strength)
}
fn palette(text: &str, strength: f32) -> Palette {
    let all: toml::Table = text.parse().unwrap_or_default();
    let color = |name: &str| all.get(name).and_then(|v| v.as_str()).and_then(Color::parse);
    let back = color("background");
    let dark = match all.get("mode").and_then(|v| v.as_str()) {
        Some(m) => m != "light",
        None => back.is_none_or(|b| b.luminance() < 0.3),
    };
    let accent = color("accent").or(color("blue")).unwrap_or(rgb(0x7aa2f7));
    let mut p = Palette::new(dark, if dark { readable(accent) } else { accent }, strength);
    if let Some(back) = back {
        let deep = color("dark_background").unwrap_or(back.mix(Color::BLACK, 0.25));
        // Glass is a little darker than a window of the theme, or lighter: it lies on top of them.
        let top = if dark { back.mix(deep, 0.55) } else { back.mix(Color::WHITE, 0.35) };
        let bottom = if dark { deep.mix(Color::BLACK, 0.12) } else { back };
        p.tint = (top.alpha(p.tint.0.a), bottom.alpha(p.tint.1.a));
        p.solid = top;
    }
    if let Some(f) = color("bright_foreground").or(color("foreground")).filter(|f| back.is_none_or(|b| f.contrast(b) >= 4.5)) {
        p.text = f;
        (p.dim, p.faint) = (f.alpha(p.dim.a), f.alpha(p.faint.a));
        if dark {
            (p.card, p.track, p.well, p.raised, p.glow, p.line) = (f.alpha(0.065), f.alpha(0.13), f.alpha(0.065), f.alpha(0.17), f.alpha(0.075), f.alpha(0.09));
        }
    }
    for (to, name) in [(&mut p.good, "green"), (&mut p.warn, "yellow"), (&mut p.bad, "red")] {
        *to = color(name).unwrap_or(*to);
    }
    p
}

pub fn watch(post: Post) {
    thread("theme", move || {
        // The theme is a folder that is replaced as a whole, so its parent is watched.
        let Ok(mut i) = Inotify::init() else { return };
        let what = WatchMask::CREATE | WatchMask::MOVED_TO | WatchMask::CLOSE_WRITE | WatchMask::DELETE;
        if i.watches().add(theme_dir(), what).is_err() {
            return;
        }
        let mut buffer = [0u8; 4096];
        let mut last = load(strength());
        while i.read_events_blocking(&mut buffer).is_ok() {
            // It comes as many small changes.
            std::thread::sleep(Duration::from_millis(150));
            let new = load(strength());
            if (new.accent, new.text, new.tint) != (last.accent, last.text, last.tint) {
                last = new;
                if post.send(Msg::Theme(new)).is_err() {
                    return;
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colours_come_from_the_theme() {
        let p = palette("mode = \"dark\"\naccent = \"#7fbbb3\"\nbackground = \"#2d353b\"\ndark_background = \"#21272c\"\nforeground = \"#d3c6aa\"", 0.72);
        assert!(p.dark && p.text == rgb(0xd3c6aa));
        assert!(p.text.contrast(p.tint.0.alpha(1.0)) > 7.0 && p.accent.contrast(p.tint.0.alpha(1.0)) > 4.5);
    }
    #[test]
    fn a_light_theme_is_light() {
        let p = palette("mode = \"light\"\naccent = \"#286983\"\nbackground = \"#faf4ed\"\nforeground = \"#575279\"", 0.72);
        assert!(!p.dark && p.text.contrast(p.tint.0.alpha(1.0)) > 4.5);
    }
    #[test]
    fn without_a_theme_it_still_looks_right() {
        for text in ["", "this is no theme", "accent = 5"] {
            assert!(palette(text, 0.72).dark);
        }
        // Text that nobody could read is not taken over.
        assert_ne!(palette("background = \"#202020\"\nforeground = \"#303030\"", 0.72).text, rgb(0x303030));
    }
}
