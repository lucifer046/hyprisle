//! The pills beside the one in the middle, with what there is on a desktop with Hyprland.
use crate::draw::color::{Color, Palette};
use crate::draw::paint::Fonts;
use crate::draw::rect;
use crate::draw::ui::{g, Flow, Icon, Ui};
use crate::logic::date::{clock, minutes, Date};
use crate::logic::i18n::{percent, weekday_short};
use crate::sources::devices::{Battery, Bluetooth, Net};
use crate::state::{Act, Isle, Panel, State, Switch};

/// All pills are as high, so that the space above and below is the same everywhere.
pub const H: f32 = crate::panels::views::PILL_H;
/// The room for the icon of a program.
pub const SLOT: f32 = 31.0;

/// How much is left out when there is no room for all of it: 0 is everything, each step is a little less.
pub type Form = u8;
pub const LEAST: Form = 5;

/// The pills that are there in a form, from left to right.
pub fn there(st: &State, form: Form) -> Vec<Isle> {
    let mut v = st.isles();
    v.retain(|i| match i {
        Isle::Cpu | Isle::Memory => form < 3,
        Isle::Extras => form < 4 && (st.extras().next().is_some() || !st.tray.is_empty()),
        Isle::Apps => form < 5 && !st.desk.windows.is_empty(),
        _ => true,
    });
    v
}
/// How wide a pill is.
pub fn width(st: &State, fonts: &Fonts, i: Isle, form: Form) -> f32 {
    let mut f = Flow { ui: None, fonts, x: 0.0, h: H };
    lay(&mut f, st, i, form);
    f.x.ceil()
}
pub fn draw(ui: &mut Ui, i: Isle, form: Form) {
    let (st, fonts) = (ui.st, ui.p.fonts);
    lay(&mut Flow { ui: Some(ui), fonts, x: 0.0, h: H }, st, i, form);
}
fn lay(f: &mut Flow, st: &State, i: Isle, form: Form) {
    match i {
        Isle::Start => start(f, st, form),
        Isle::Apps => apps(f, st),
        Isle::Cpu => cpu(f, st, form),
        Isle::Memory => memory(f, st, form),
        Isle::Extras => extras(f, st),
        Isle::Status => status(f, st, form),
        Isle::Pill => {}
    }
}

// ---------- menu and workspaces ----------

fn start(f: &mut Flow, st: &State, form: Form) {
    let c = st.pal;
    f.gap(4.0);
    f.add(28.0, |ui, r| {
        // Four little squares, two of them a shade lighter.
        for (i, (x, y)) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].into_iter().enumerate() {
            let col = if i % 3 == 0 { c.accent } else { c.accent.mix(c.text, 0.45) };
            ui.p.fill(rect(r.cx() + x * 4.0, r.cy() + y * 4.0, 0.0, 0.0).center(6.4, 6.4), 2.0, col);
        }
        ui.spot(r.center(26.0, 24.0), Some(12.0), Act::OmarchyMenu("root")).alt = Some(Act::OmarchyMenu("apps"));
    });
    f.gap(3.0);
    let used = |n: i64| st.desk.windows.iter().any(|w| w.workspace == n);
    let most = st.desk.windows.iter().map(|w| w.workspace).chain([st.desk.workspace, st.cfg.workspaces]).max().unwrap_or(1).clamp(1, 20);
    for n in (1..=most).filter(|n| *n == st.desk.workspace || used(*n) || (form < 2 && *n <= st.cfg.workspaces)) {
        let on = n == st.desk.workspace;
        f.add(if on { 29.0 } else { 22.0 }, |ui, r| {
            let b = r.center(r.w - 3.0, 20.0);
            if on {
                ui.p.fill(b, 10.0, c.accent);
            }
            let col = if on {
                c.on_accent
            } else if used(n) {
                c.text
            } else {
                c.faint
            };
            ui.center(&n.to_string(), b, 12.0, 600, col);
            ui.spot(r.center(r.w, 24.0), (!on).then_some(11.0), Act::Workspace(n));
        });
    }
    if let Some(ui) = &mut f.ui {
        ui.out.wheel = Some((Act::Beside(-1), Act::Beside(1)));
    }
    f.gap(6.0);
}

// ---------- programs ----------

fn apps(f: &mut Flow, st: &State) {
    let c = st.pal;
    f.gap(6.0);
    let here = st.window().map(|w| w.class.as_str());
    for (class, n) in st.programs() {
        f.add(SLOT, |ui, r| {
            let place = r.center(19.0, 19.0).offset(0.0, -1.5);
            match st.apps.get(class) {
                Some(a) if a.icon.is_some() => ui.out.icons.extend(a.icon.clone().map(|image| Icon { r: place, image, class: class.into() })),
                a => {
                    // The first letter stands in for an icon.
                    let name = a.map_or(class, |a| &a.name);
                    ui.p.fill(place, 6.0, c.track);
                    ui.center(&name.chars().take(1).collect::<String>().to_uppercase(), place, 11.5, 600, c.text);
                }
            }
            // The line below it: long for the one in use, a dot for each window otherwise.
            let on = here == Some(class);
            let w = if on {
                12.0
            } else if n > 1 {
                7.0
            } else {
                3.0
            };
            ui.p.fill(rect(r.cx() - w / 2.0, r.h - 4.4, w, 2.2), 1.1, if on { c.accent } else { c.faint });
            let s = ui.spot(r.center(29.0, 28.0), None, Act::Window(class.into()));
            s.middle = Some(Act::CloseWindow(class.into()));
        });
    }
    f.gap(6.0);
}

// ---------- processor and memory ----------

pub fn load_color(c: &Palette, v: f32) -> Color {
    match v {
        v if v > 0.92 => c.bad,
        v if v > 0.8 => c.warn,
        _ => c.accent,
    }
}
pub fn part(v: f32) -> String {
    percent((v * 100.0).round() as i32)
}
/// `7.4 GB`
pub fn bytes(n: u64) -> String {
    let gb = n as f64 / (1u64 << 30) as f64;
    if gb >= 100.0 {
        format!("{gb:.0} GB")
    } else {
        format!("{gb:.1} GB")
    }
}
fn gauge(f: &mut Flow, v: f32, glyph: char, c: Palette) {
    f.add(20.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 9.0, 2.0, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 9.5, c.dim);
    });
}
fn whole(f: &mut Flow) {
    let r = rect(0.0, 0.0, f.x, f.h);
    if let Some(ui) = &mut f.ui {
        ui.spot(r, None, Act::Open(Panel::System)).alt = Some(Act::Run(crate::panels::quick::ACTIVITY));
    }
}
fn cpu(f: &mut Flow, st: &State, form: Form) {
    let (c, s) = (st.pal, &st.stats);
    if form >= 1 {
        f.gap(8.0);
        gauge(f, s.cpu, g::CPU, c);
        f.gap(7.0);
        f.sized(&part(s.cpu), "88%", 12.5, 600, c.text);
        f.gap(12.0);
        return whole(f);
    }
    f.gap(13.0);
    f.icon(15.0, g::CPU, 15.0, c.dim);
    f.gap(7.0);
    f.sized(&part(s.cpu), "88%", 12.5, 600, c.text);
    f.gap(8.0);
    f.add(50.0, |ui, r| ui.p.chart(rect(r.x, 8.0, r.w, r.h - 16.0), &lately(st, 24), 1.6, load_color(&c, s.cpu)));
    f.gap(14.0);
    whole(f);
}
/// The last `n` loads, and nothing for the time before.
pub fn lately(st: &State, n: usize) -> Vec<f32> {
    let l = &st.stats.lately;
    std::iter::repeat_n(0.0, n.saturating_sub(l.len())).chain(l.iter().skip(l.len().saturating_sub(n)).copied()).collect()
}
fn memory(f: &mut Flow, st: &State, form: Form) {
    let (c, s) = (st.pal, &st.stats);
    f.gap(8.0);
    gauge(f, s.memory(), g::MEMORY, c);
    f.gap(7.0);
    f.sized(&part(s.memory()), "88%", 12.5, 600, c.text);
    if form < 1 {
        f.gap(6.0);
        f.sized(&bytes(s.used), "8.8 GB", 12.0, 400, c.dim);
    }
    f.gap(13.0);
    whole(f);
}

// ---------- the tray, and what has a panel in Omarchy ----------

fn extras(f: &mut Flow, st: &State) {
    let c = st.pal;
    f.gap(6.0);
    for i in &st.tray {
        f.add(27.0, |ui, r| {
            match &i.icon {
                Some(image) => ui.p.image(image, r.center(16.0, 16.0), 0.0),
                None => ui.p.icon(g::APP, r, 15.0, c.dim),
            }
            ui.spot(r.center(26.0, 24.0), Some(12.0), Act::Tray(i.key.clone())).alt = Some(Act::TrayMenu(i.key.clone()));
        });
    }
    for e in st.extras() {
        f.add(27.0, |ui, r| {
            ui.p.icon(e.glyph, r, 15.5, if e.glyph == g::CAMERA { c.warn } else { c.text });
            let theirs = Act::OmarchyPanel(e.id.clone());
            let r = r.center(26.0, 24.0);
            if e.glyph == g::AGENT {
                // We have one for these. The right button still opens the one of Omarchy.
                ui.spot(r, Some(12.0), Act::Open(Panel::Agents)).alt = Some(theirs);
            } else {
                ui.spot(r, Some(12.0), theirs);
            }
        });
    }
    f.gap(6.0);
}

// ---------- how things are ----------

/// The sky for a code of the World Weather service, and its colour.
pub fn sky(code: u32, night: bool, c: &Palette) -> (char, Color) {
    let sun = c.warn;
    match code {
        113 if night => ('\u{F0594}', c.text),
        113 => ('\u{F0599}', sun),
        116 if night => ('\u{F0F31}', c.text),
        116 => ('\u{F0595}', sun),
        143 | 248 | 260 => ('\u{F0591}', c.dim),
        200 | 386 | 389 | 392 | 395 => ('\u{F0593}', sun),
        179 | 227 | 230 | 320..=338 | 350 | 368 | 371 | 374 | 377 => ('\u{F0598}', c.text),
        305 | 308 | 356 | 359 => ('\u{F0596}', c.accent),
        176 | 182 | 185 | 263..=317 | 353 | 362 | 365 => ('\u{F0597}', c.accent),
        _ => ('\u{F0590}', c.text),
    }
}
pub fn night(st: &State, minute: i64) -> bool {
    st.weather.as_ref().is_some_and(|w| !(w.sunrise..w.sunset).contains(&minute.rem_euclid(1440)))
}
pub fn net_glyph(n: &Net) -> char {
    match &n.wifi {
        _ if n.wired => g::WIRED,
        Some((_, bars)) => g::WIFI[(*bars as usize).min(4)],
        None => g::WIFI_OFF,
    }
}
pub fn volume_glyph(st: &State) -> char {
    if st.sound.muted {
        g::MUTE
    } else {
        g::VOLUME[((st.sound.volume * 3.0) as usize).min(2)]
    }
}
pub fn battery_glyph(b: &Battery) -> char {
    match b {
        b if b.charging => g::CHARGING,
        b if b.plugged => g::PLUGGED,
        b => g::BATTERY[(b.percent as usize + 5) / 10 % 11],
    }
}
pub fn battery_color(b: &Battery, c: &Palette, rest: Color) -> Color {
    match b {
        b if b.percent <= 10 && !b.plugged => c.bad,
        b if b.percent <= 20 && !b.plugged => c.warn,
        b if b.charging => c.good,
        _ => rest,
    }
}
pub fn device_glyph(kind: &str) -> char {
    match kind {
        k if k.contains("head") => g::HEADPHONES,
        k if k.contains("audio") => g::SPEAKER,
        k if k.contains("mouse") => g::MOUSE,
        k if k.contains("keyboard") => g::KEYBOARD,
        k if k.contains("phone") => g::PHONE,
        _ => g::BLUETOOTH,
    }
}
fn blue(b: &Bluetooth) -> Option<char> {
    match b.on? {
        false => Some(g::BLUETOOTH_OFF),
        true => Some(g::BLUETOOTH),
    }
}

/// What stands out for a while, each with what a click does: something listens, a switch is on, there is an update.
fn notes(st: &State) -> Vec<(char, Color, Act)> {
    let (s, c) = (&st.switches, st.pal);
    let mut v = vec![];
    let mut add = |on: bool, glyph, col, act| {
        if on {
            v.push((glyph, col, act));
        }
    };
    add(st.desk.cast, g::CAST, c.bad, Act::Run(&["omarchy-capture-screenrecording", "--stop-recording"]));
    add(!st.sound.listening.is_empty(), g::MIC, c.warn, Act::Open(Panel::Sound));
    // Omarchy's widget for the camera appears by itself, if it is there.
    add(s.camera && !st.extras().any(|e| e.glyph == g::CAMERA), g::CAMERA, c.warn, Act::Open(Panel::Quick));
    add(st.deck.unseen() > 0, g::BELL, c.accent, Act::Notes);
    add(s.update, g::UPDATE, c.accent, Act::Run(crate::panels::quick::UPDATE));
    add(st.update.newer().is_some() && !st.update.busy() && st.cfg.updates != "off", g::GIFT, c.accent, Act::Settings(crate::panels::settings::Page::About));
    add(s.reminders > 0, g::REMINDER, c.accent, Act::Run(&["omarchy-reminder", "show"]));
    add(s.quiet, g::QUIET, c.dim, Act::Switch(Switch::Quiet));
    add(s.night, g::NIGHT, c.dim, Act::Switch(Switch::Night));
    add(s.awake, g::AWAKE, c.dim, Act::Switch(Switch::Awake));
    add(s.sudo || s.login, g::UNLOCKED, c.warn, Act::OmarchyMenu("setup"));
    v
}

fn status(f: &mut Flow, st: &State, form: Form) {
    let c = st.pal;
    f.gap(6.0);
    if let Some(w) = &st.weather {
        let (glyph, col) = sky(w.code, night(st, minutes(st.now)), &c);
        f.chunk(Act::Open(Panel::Weather), None, |f| {
            f.icon(17.0, glyph, 16.0, col);
            f.gap(6.0);
            f.text(&format!("{}°", w.temp), 12.5, 600, c.text);
        });
    }
    if let Some(k) = &st.desk.keyboard {
        f.chunk(Act::Language, None, |f| f.text(k, 12.0, 600, c.dim));
    }
    for (glyph, col, act) in notes(st) {
        f.add(24.0, |ui, r| {
            ui.p.icon(glyph, r, 14.5, col);
            ui.spot(r.center(24.0, 24.0), Some(12.0), act);
        });
    }
    f.chunk(Act::Open(Panel::Quick), Some(Act::Mute), |f| {
        f.icon(16.0, net_glyph(&st.net), 15.0, if st.net.online() { c.text } else { c.faint });
        if let Some(b) = blue(&st.bluetooth) {
            f.gap(8.0);
            let used = st.bluetooth.devices.iter().find(|d| d.connected);
            // Headphones that say how full they are get a ring instead of the sign.
            match used.and_then(|d| Some((d, d.battery?))) {
                Some((d, v)) => f.add(20.0, |ui, r| {
                    let v = v as f32 / 100.0;
                    ui.p.ring(r.cx(), r.cy(), 8.8, 1.9, v, if v <= 0.2 { c.warn } else { c.accent }, c.track);
                    ui.p.icon(device_glyph(&d.kind), r, 9.5, c.text);
                }),
                None => f.icon(14.0, b, 15.0, if used.is_some() { c.text } else { c.faint }),
            }
        }
        f.gap(8.0);
        f.icon(17.0, volume_glyph(st), 15.5, if st.sound.muted { c.faint } else { c.text });
        if let Some(b) = &st.power.battery {
            f.gap(9.0);
            f.icon(15.0, battery_glyph(b), 15.0, battery_color(b, &c, c.text));
            f.gap(4.0);
            f.sized(&percent(b.percent), "88%", 12.0, 400, c.dim);
        }
        if let Some(ui) = &mut f.ui {
            ui.out.wheel = Some((Act::Louder(5), Act::Louder(-5)));
        }
    });
    f.chunk(Act::Toggle, None, |f| {
        if form < 2 {
            let d = Date::of(st.now);
            f.text(&format!("{} {}", weekday_short(d.weekday()), d.d), 12.0, 400, c.dim);
            f.gap(8.0);
        }
        f.text(&clock(minutes(st.now), st.cfg.h24), 12.8, 600, c.text);
    });
    f.gap(7.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::busy;
    use crate::state::tests::state;

    #[test]
    fn each_step_takes_less_room() {
        let (mut st, fonts) = (state(), Fonts::new(""));
        busy(&mut st);
        let wide = |form| there(&st, form).into_iter().map(|i| width(&st, &fonts, i, form)).sum::<f32>();
        let all: Vec<f32> = (0..=LEAST).map(wide).collect();
        assert!(all.windows(2).all(|w| w[1] < w[0]), "{all:?}");
        assert!(there(&st, LEAST).contains(&Isle::Status) && there(&st, LEAST).contains(&Isle::Pill), "the clock never goes");
    }
    #[test]
    fn a_battery_that_is_full_has_a_sign() {
        let b = |percent| Battery { percent, plugged: false, charging: false, minutes: None };
        assert_eq!((battery_glyph(&b(100)), battery_glyph(&b(0)), battery_glyph(&b(54))), (g::BATTERY[10], g::BATTERY[0], g::BATTERY[5]));
    }
    #[test]
    fn nothing_known_is_no_reason_to_fail() {
        let (st, fonts) = (state(), Fonts::new(""));
        assert_eq!(there(&st, 0), [Isle::Start, Isle::Cpu, Isle::Memory, Isle::Pill, Isle::Status]);
        assert!(width(&st, &fonts, Isle::Status, 0) > 80.0);
    }
}
