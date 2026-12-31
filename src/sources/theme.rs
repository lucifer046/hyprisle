//! The colours of the Omarchy theme, also when another one is chosen.
use super::{thread, Msg, Post};
use crate::config::{theme_dir, Config};
use crate::draw::color::{readable, rgb, Color, Palette};
use inotify::{Inotify, WatchMask};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

/// What the settings say about the glass.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// How much body it has.
    pub strength: f32,
    pub black: bool,
    /// Instead of the one of the theme.
    pub accent: Option<Color>,
    /// How strong the line around it is; 1 is as usual.
    pub border: f32,
}
impl From<&Config> for Look {
    fn from(c: &Config) -> Look {
        let border = match c.border.as_str() {
            "off" => 0.0,
            "clear" => 2.4,
            _ => 1.0,
        };
        Look { strength: c.glass, black: c.black, accent: Color::parse(&c.accent), border }
    }
}
static LOOK: Mutex<Option<Look>> = Mutex::new(None);
/// How it looks from now on.
pub fn set_look(l: Look) {
    *LOOK.lock().unwrap_or_else(|e| e.into_inner()) = Some(l);
}
fn look() -> Look {
    LOOK.lock().unwrap_or_else(|e| e.into_inner()).unwrap_or_else(|| (&Config::default()).into())
}
static BLURRED: AtomicBool = AtomicBool::new(false);
/// Whether Hyprland blurs what is behind the glass. Omarchy has that switched off, as a rule. The answer: whether that is new.
pub fn set_blurred(v: bool) -> bool {
    BLURRED.swap(v, Ordering::Relaxed) != v
}
pub fn load(look: Look) -> Palette {
    let text = std::fs::read_to_string(theme_dir().join("theme/colors.toml")).unwrap_or_default();
    let mut p = palette(&text, look);
    p.settle(BLURRED.load(Ordering::Relaxed));
    p
}
fn palette(text: &str, look: Look) -> Palette {
    let all: toml::Table = text.parse().unwrap_or_default();
    let color = |name: &str| all.get(name).and_then(|v| v.as_str()).and_then(Color::parse);
    let back = color("background");
    let dark = match all.get("mode").and_then(|v| v.as_str()) {
        Some(m) => m != "light",
        None => back.is_none_or(|b| b.luminance() < 0.3),
    };
    let accent = look.accent.or(color("accent")).or(color("blue")).unwrap_or(rgb(0x7aa2f7));
    let mut p = Palette::new(dark, if dark { readable(accent) } else { accent }, look.strength);
    if let Some(back) = back {
        let deep = color("dark_background").unwrap_or(back.mix(Color::BLACK, 0.25));
        // Glass is a little darker than a window of the theme, or lighter: it lies on top of them.
        let top = if dark { back.mix(deep, 0.55) } else { back.mix(Color::WHITE, 0.35) };
        let bottom = if dark { deep.mix(Color::BLACK, 0.12) } else { back };
        p.tint = (top.alpha(p.tint.0.a), bottom.alpha(p.tint.1.a));
        p.solid = top;
    }
    if look.black && dark {
        // All of it: nothing shines through, so those pixels are really off.
        (p.tint, p.solid) = ((Color::BLACK, Color::BLACK), Color::BLACK);
    }
    p.rim = (p.rim.0.alpha((p.rim.0.a * look.border).min(1.0)), p.rim.1.alpha((p.rim.1.a * look.border).min(1.0)));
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
        let mut last = load(look());
        while i.read_events_blocking(&mut buffer).is_ok() {
            // It comes as many small changes.
            std::thread::sleep(Duration::from_millis(150));
            let new = load(look());
            if (new.accent, new.text, new.tint) != (last.accent, last.text, last.tint) {
                last = new;
                if post.send(Msg::Theme(Box::new(new))).is_err() {
                    return;
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn glass(strength: f32) -> Look {
        Look { strength, black: false, accent: None, border: 1.0 }
    }
    #[test]
    fn colours_come_from_the_theme() {
        let p = palette("mode = \"dark\"\naccent = \"#7fbbb3\"\nbackground = \"#2d353b\"\ndark_background = \"#21272c\"\nforeground = \"#d3c6aa\"", glass(0.72));
        assert!(p.dark && p.text == rgb(0xd3c6aa));
        assert!(p.text.contrast(p.tint.0.alpha(1.0)) > 7.0 && p.accent.contrast(p.tint.0.alpha(1.0)) > 4.5);
    }
    /// All that is written on a panel, with the worst behind it, in some themes and in those that are installed here.
    #[test]
    fn a_panel_can_be_read_whatever_is_behind_it() {
        let some = [
            "",
            "mode = \"dark\"\naccent = \"#7daea3\"\nbackground = \"#282828\"\ndark_background = \"#1e1e1e\"\nforeground = \"#d4be98\"\nred = \"#ea6962\"",
            "mode = \"dark\"\naccent = \"#444444\"\nbackground = \"#121212\"\nforeground = \"#a4a4a8\"\nred = \"#5f1010\"",
            "mode = \"light\"\naccent = \"#1e66f5\"\nbackground = \"#eff1f5\"\nforeground = \"#4c4f69\"\nyellow = \"#df8e1d\"\ngreen = \"#40a02b\"",
        ];
        let installed = std::fs::read_dir("/usr/share/omarchy/themes").into_iter().flatten().flatten().filter_map(|e| std::fs::read_to_string(e.path().join("colors.toml")).ok());
        let on = |c: Color, below: Color| below.mix(c.alpha(1.0), c.a);
        for text in some.map(String::from).into_iter().chain(installed) {
            for (strength, blurred, black) in [(0.3, false, false), (0.72, false, false), (0.3, true, false), (0.72, true, false), (0.95, true, false), (0.72, false, true), (0.72, true, true)] {
                let mut p = palette(&text, Look { black, ..glass(strength) });
                p.settle(blurred);
                for behind in [Color::WHITE, Color::BLACK] {
                    for glass in [p.panel.0, p.panel.1] {
                        let glass = on(glass, behind);
                        for below in [glass, on(p.card, glass), on(p.well, glass)] {
                            let of = |c: Color| on(c, below).contrast(below);
                            let all = [of(p.text), of(p.dim), of(p.faint), of(p.good), of(p.warn), of(p.bad)];
                            let least = [5.0, 4.4, 3.4, 3.4, 3.4, 3.4];
                            assert!(all.iter().zip(least).all(|(a, l)| *a >= l), "{all:?} blurred {blurred} strength {strength} {:?}\n{text}", p.panel);
                        }
                    }
                }
                assert!(blurred || p.panel.0.a >= 0.98 && p.panel.1.a >= 0.98, "sharp letters would shine through");
                assert!(black && p.dark || p.tint.0.a < 0.98, "the pills stay as they are");
                assert!(p.faint.a < p.dim.a && p.dim.a < 0.97, "the greys can be told apart, and from the text: {} {}\n{text}", p.faint.a, p.dim.a);
            }
        }
    }
    #[test]
    fn a_light_theme_is_light() {
        let p = palette("mode = \"light\"\naccent = \"#286983\"\nbackground = \"#faf4ed\"\nforeground = \"#575279\"", glass(0.72));
        assert!(!p.dark && p.text.contrast(p.tint.0.alpha(1.0)) > 4.5);
    }
    #[test]
    fn without_a_theme_it_still_looks_right() {
        for text in ["", "this is no theme", "accent = 5"] {
            assert!(palette(text, glass(0.72)).dark);
        }
        // Text that nobody could read is not taken over.
        assert_ne!(palette("background = \"#202020\"\nforeground = \"#303030\"", glass(0.72)).text, rgb(0x303030));
    }
    #[test]
    fn somebody_may_want_it_otherwise() {
        let text = "mode = \"dark\"\naccent = \"#7fbbb3\"\nbackground = \"#2d353b\"\nforeground = \"#d3c6aa\"";
        let own = palette(text, Look { black: true, accent: Some(rgb(0xf472b6)), border: 0.0, ..glass(0.72) });
        assert!(own.accent == rgb(0xf472b6) && own.tint.0.alpha(1.0) == Color::BLACK && own.rim.0.a == 0.0);
        assert!(palette("mode = \"light\"", Look { black: true, ..glass(0.72) }).tint.0.luminance() > 0.5, "a light theme stays light");
    }
}
