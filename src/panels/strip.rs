//! The pills beside the one in the middle, with what there is on a desktop with Hyprland.
use crate::draw::color::{Color, Palette};
use crate::draw::paint::Fonts;
use crate::draw::rect;
use crate::draw::signs::{self, Cell, Sign};
use crate::draw::ui::{Flow, Icon, Ui};
use crate::logic::date::{clock, minutes, Date};
use crate::logic::i18n::{self, weekday_short};
use crate::panels::moments::STOP;
use crate::sources::devices::{Battery, Bluetooth, Net};
use crate::state::{Act, Isle, Panel, State, Switch};

/// All pills are as high, so that the space above and below is the same everywhere.
pub const H: f32 = crate::panels::views::PILL_H;
/// The room for the icon of a program.
pub const SLOT: f32 = 31.0;

/// How much is left out when there is no room for all of it: 0 is everything, each step is a little less.
pub type Form = u8;
pub const LEAST: Form = 7;

/// The pills that are there in a form, from left to right.
pub fn there(st: &State, form: Form) -> Vec<Isle> {
    let mut v = st.isles();
    v.retain(|i| match i {
        Isle::Cpu | Isle::Memory => form < 3,
        Isle::Extras => form < 4 && (st.extras().next().is_some() || !st.tray.is_empty()),
        Isle::Apps => form < 5 && !st.desk.windows.is_empty(),
        // With nothing in it there is no pill.
        Isle::Status => !st.cfg.status.is_empty() || st.desk.keyboard.is_some() && st.cfg.shows("keyboard") || !notes(st).is_empty(),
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
        Isle::Cpu => cpu(f, st, if st.cfg.compact { form.max(1) } else { form }),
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
        ui.sign(Sign::Menu, r, 16.0, c.text);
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
    i18n::percent((v * 100.0).round() as i32)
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
fn gauge(f: &mut Flow, st: &State, v: f32, sign: Sign) {
    let c = st.pal;
    f.add(20.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 9.0, 2.0, v, load_color(&c, v), c.track);
        ui.sign(sign, r, 10.0, c.dim);
    });
}
/// A sign with the room it needs in the set that is used.
fn sign(f: &mut Flow, st: &State, s: Sign, size: f32, col: Color) {
    let set = st.cfg.signs();
    f.add(signs::wide(set, size), |ui, r| signs::draw(ui.p, &st.pal, set, s, r, size, col));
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
        gauge(f, st, s.cpu, Sign::Cpu);
        f.gap(7.0);
        f.sized(&part(s.cpu), "88%", 12.5, 600, c.text);
        f.gap(12.0);
        return whole(f);
    }
    f.gap(13.0);
    sign(f, st, Sign::Cpu, 16.0, c.text);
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
    if form >= 1 || st.cfg.compact {
        f.gap(8.0);
        gauge(f, st, s.memory(), Sign::Memory(s.memory()));
    } else {
        f.gap(13.0);
        sign(f, st, Sign::Memory(s.memory()), 16.0, c.text);
    }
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
                None => ui.icon(Sign::App, r, 15.0, c.dim),
            }
            ui.spot(r.center(26.0, 24.0), Some(12.0), Act::Tray(i.key.clone())).alt = Some(Act::TrayMenu(i.key.clone()));
        });
    }
    for e in st.extras() {
        f.add(27.0, |ui, r| {
            let agents = e.sign == Sign::Agents;
            match &e.image {
                Some(image) => ui.p.image(image, r.center(17.0, 17.0), 0.0),
                None => ui.sign(e.sign, r, 16.0, if e.sign == Sign::Camera { c.warn } else { c.text }),
            }
            let theirs = Act::OmarchyPanel(e.id.clone());
            let r = r.center(26.0, 24.0);
            if agents {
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
pub fn night(st: &State, minute: i64) -> bool {
    st.weather.as_ref().is_some_and(|w| !(w.sunrise..w.sunset).contains(&minute.rem_euclid(1440)))
}
pub fn battery_color(b: &Battery, c: &Palette, rest: Color) -> Color {
    match b {
        b if b.percent <= 10 && !b.plugged => c.bad,
        b if b.percent <= 20 && !b.plugged => c.warn,
        b if b.charging => c.good,
        _ => rest,
    }
}
fn blue(b: &Bluetooth) -> Option<Sign> {
    match b.on? {
        false => Some(Sign::BluetoothOff),
        true => Some(Sign::Bluetooth),
    }
}
pub fn sky(code: u32, night: bool) -> Sign {
    match code {
        113 if night => Sign::Moon,
        113 => Sign::Sun,
        116 if night => Sign::CloudMoon,
        116 => Sign::CloudSun,
        143 | 248 | 260 => Sign::Fog,
        200 | 386 | 389 | 392 | 395 => Sign::Storm,
        179 | 227 | 230 | 320..=338 | 350 | 368 | 371 | 374 | 377 => Sign::Snow,
        305 | 308 | 356 | 359 => Sign::Pour,
        176 | 182 | 185 | 263..=317 | 353 | 362 | 365 => Sign::Rain,
        _ => Sign::Cloud,
    }
}
pub fn net_sign(n: &Net) -> Sign {
    match &n.wifi {
        _ if n.wired => Sign::Wired,
        Some((_, bars)) => Sign::Wifi((*bars as u32).min(4)),
        None => Sign::WifiOff,
    }
}
pub fn device_sign(kind: &str) -> Sign {
    match kind {
        k if k.contains("head") => Sign::Headphones,
        k if k.contains("audio") => Sign::Speaker,
        k if k.contains("mouse") => Sign::Mouse,
        k if k.contains("keyboard") => Sign::Keyboard,
        k if k.contains("phone") => Sign::Phone,
        _ => Sign::Bluetooth,
    }
}
pub fn sound_sign(st: &State) -> Sign {
    if st.sound.muted {
        Sign::Mute
    } else {
        Sign::Sound(st.sound.volume)
    }
}
/// The sun shines in its own colour.
pub fn sky_color(s: Sign, c: &Palette) -> Color {
    if s == Sign::Sun {
        c.warn
    } else {
        c.text
    }
}

/// What stands out for a while, each with what a click does: something listens, a switch is on, there is an update.
fn notes(st: &State) -> Vec<(Sign, Color, Act)> {
    let (s, c) = (&st.switches, st.pal);
    let mut v = vec![];
    let mut add = |on: bool, glyph, col, act| {
        if on {
            v.push((glyph, col, act));
        }
    };
    // Unless the pill in the middle says it.
    add(st.recorded() && st.records().is_none(), Sign::Record, c.bad, Act::Run(STOP));
    add(!st.sound.listening.is_empty(), Sign::Mic, c.warn, Act::Open(Panel::Sound));
    // Omarchy's widget for the camera appears by itself, if it is there.
    add(s.camera && !st.extras().any(|e| e.sign == Sign::Camera), Sign::Camera, c.warn, Act::Open(Panel::Quick));
    add(st.deck.unseen() > 0, Sign::Bell, c.accent, Act::Notes);
    add(s.update, Sign::Update, c.accent, Act::Run(crate::panels::quick::UPDATE));
    add(st.update.newer().is_some() && !st.update.busy() && st.cfg.updates != "off", Sign::Gift, c.accent, Act::Settings(crate::panels::settings::Page::About));
    add(s.reminders > 0, Sign::Alarm, c.accent, Act::Run(&["omarchy-reminder", "show"]));
    add(s.quiet, Sign::Quiet, c.dim, Act::Switch(Switch::Quiet));
    add(s.night, Sign::Moon, c.dim, Act::Switch(Switch::Night));
    add(s.awake, Sign::Awake, c.dim, Act::Switch(Switch::Awake));
    add(s.sudo || s.login, Sign::Unlocked, c.warn, Act::OmarchyMenu("setup"));
    v
}

/// One of the icons of what belongs to the computer.
fn device(f: &mut Flow, st: &State, what: &str, form: Form) {
    let c = st.pal;
    let theirs = |kind: &str| Some(Act::OmarchyPanel(kind.into()));
    let quick = Some(Act::Open(Panel::Quick));
    match what {
        "microphone" => {
            let col = if st.sound.deaf { c.faint } else { c.text };
            f.part(Act::Deaf, Some(Act::Open(Panel::Sound)), theirs("microphone"), |f| sign(f, st, Sign::Mic, 15.5, col));
        }
        "network" => {
            let col = if st.net.online() { c.text } else { c.faint };
            f.part(Act::Open(Panel::Wifi), quick, theirs("network"), |f| sign(f, st, net_sign(&st.net), 16.0, col));
        }
        "bluetooth" => {
            let Some(b) = blue(&st.bluetooth) else { return };
            let used = st.bluetooth.devices.iter().find(|d| d.connected);
            f.part(Act::Open(Panel::Bluetooth), Some(Act::Bluetooth(b != Sign::Bluetooth)), theirs("bluetooth"), |f| {
                // Headphones that say how full they are get a ring instead of the sign.
                match used.and_then(|d| Some((d, d.battery?))) {
                    Some((d, v)) => f.add(20.0, |ui, r| {
                        let v = v as f32 / 100.0;
                        ui.p.ring(r.cx(), r.cy(), 8.8, 1.9, v, if v <= 0.2 { c.warn } else { c.accent }, c.track);
                        ui.sign(device_sign(&d.kind), r, 10.0, c.text);
                    }),
                    None => sign(f, st, b, 15.5, if used.is_some() { c.text } else { c.faint }),
                }
            });
        }
        "sound" => {
            let col = if st.sound.muted { c.faint } else { c.text };
            f.part(Act::Open(Panel::Sound), Some(Act::Mute), theirs("audio"), |f| sign(f, st, sound_sign(st), 16.5, col));
        }
        "display" if form < 3 => {
            f.part(Act::Open(Panel::Display), quick, theirs("monitor"), |f| sign(f, st, Sign::Screen, 15.5, c.text));
            f.turns(Act::Brighter(5), Act::Brighter(-5));
        }
        "battery" => {
            let Some(b) = &st.power.battery else { return };
            let percent = st.cfg.shows("percent");
            let turned = st.cfg.status_with("percent", !percent);
            f.part(Act::Open(Panel::Battery), Some(Act::Set("status", turned)), theirs("power"), |f| {
                let set = st.cfg.battery_signs();
                let cell = Cell { full: b.percent as f32 / 100.0, plugged: b.charging || b.plugged, number: percent };
                f.add(signs::battery_wide(set, 17.0), |ui, r| signs::battery(ui.p, &c, set, cell, r, 17.0, battery_color(b, &c, c.text)));
                if percent && !signs::numbered(set) {
                    f.gap(4.0);
                    f.sized(&i18n::percent(b.percent), "88%", 12.0, 400, c.dim);
                }
            });
        }
        _ => {}
    }
}
fn status(f: &mut Flow, st: &State, form: Form) {
    let c = st.pal;
    f.gap(6.0);
    let shows = |what: &str| st.shows(what);
    if let Some(w) = st.weather.as_ref().filter(|_| shows("weather") && form < 6) {
        let above = sky(w.code, night(st, minutes(st.now)));
        f.chunk(Act::Open(Panel::Weather), None, |f| {
            sign(f, st, above, 17.0, sky_color(above, &c));
            f.gap(6.0);
            f.text(&format!("{}°", w.temp), 12.5, 600, c.text);
        });
    }
    if let Some(k) = st.desk.keyboard.as_ref().filter(|_| shows("keyboard")) {
        f.chunk(Act::Language, None, |f| f.text(k, 12.0, 600, c.dim));
    }
    for (s, col, act) in notes(st) {
        f.add(25.0, |ui, r| {
            ui.sign(s, r, 15.5, col);
            ui.spot(r.center(24.0, 24.0), Some(12.0), act);
        });
    }
    // Each opens its own panel, and the middle button the one of Omarchy, which may be a copy that somebody has changed.
    let mut all = ["microphone", "network", "bluetooth", "sound", "display", "battery"].map(|w| (w, st.place(w)));
    all.sort_by_key(|w| w.1);
    f.gap(3.0);
    for (what, _) in all.into_iter().filter(|w| shows(w.0) && form < 7) {
        device(f, st, what, form);
    }
    if shows("quick") && form < 3 {
        f.part(Act::Open(Panel::Quick), None, None, |f| sign(f, st, Sign::Tune, 15.5, c.text));
    }
    f.gap(3.0);
    if let Some(ui) = &mut f.ui {
        ui.out.wheel = Some((Act::Louder(5), Act::Louder(-5)));
    }
    let (date, time) = (shows("date") && (form < 2 || !shows("clock")), shows("clock"));
    if date || time {
        // Without the signs beside it this is the way to the quick settings.
        f.chunk(Act::Toggle, Some(Act::Open(Panel::Quick)), |f| {
            if date {
                let d = Date::of(st.now);
                f.text(&format!("{} {}", weekday_short(d.weekday()), d.d), 12.0, 400, c.dim);
            }
            if date && time {
                f.gap(8.0);
            }
            if time {
                f.text(&clock(minutes(st.now), st.cfg.h24), 12.8, 600, c.text);
            }
        });
    }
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
    fn nothing_known_is_no_reason_to_fail() {
        let (st, fonts) = (state(), Fonts::new(""));
        assert_eq!(there(&st, 0), [Isle::Start, Isle::Cpu, Isle::Memory, Isle::Pill, Isle::Status]);
        assert!(width(&st, &fonts, Isle::Status, 0) > 80.0);
    }
}
