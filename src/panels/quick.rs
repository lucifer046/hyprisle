//! The panels the pills at the sides grow into.
use crate::draw::signs::{self, Cell, Sign};
use crate::draw::ui::{Kind, List, Ui};
use crate::draw::{rect, Rect};
use crate::logic::date::{clock, minutes, Date};
use crate::logic::i18n::{capital, percent, span, tr, weekday_short};
use crate::panels::strip::{battery_color, bytes, device_sign, lately, load_color, net_sign, night, part, sky, sky_color, sound_sign};
use crate::sources::devices::{self, Network};
use crate::state::{Act, Field, Panel, Slide, State, Switch};

const W: f32 = 384.0;
const PAD: f32 = 16.0;
pub const WIDE: f32 = 62.0;
const SMALL: f32 = 66.0;
pub const GAP: f32 = 8.0;
const ROW: f32 = 48.0;
const LINE: f32 = 34.0;
const RULE: f32 = 11.0;

pub const ACTIVITY: &[&str] = &["omarchy-launch-or-focus-tui", "btop"];
pub const UPDATE: &[&str] = &["omarchy-launch-floating-terminal-with-presentation", "omarchy-update"];
/// The panel has to be gone from the picture first.
const SHOT: &[&str] = &["sh", "-c", "sleep 0.5; exec omarchy-capture-screenshot"];
const PICKER: &[&str] = &["sh", "-c", "sleep 0.5; exec hyprpicker -a"];

pub fn size(st: &State, p: Panel) -> (f32, f32) {
    let rows = |n: usize| 48.0 + n.clamp(2, 7) as f32 * ROW + 46.0;
    let h = match p {
        Panel::Quick => 2.0 * (WIDE + GAP) + 2.0 + if st.light.is_some() { 48.0 } else { 0.0 } + 48.0 + 2.0 * (SMALL + GAP) + 4.0 + 36.0,
        Panel::Wifi => {
            let joins = if st.joins.is_some() { 72.0 } else { 0.0 };
            let link = if st.net.online() { WIDE + GAP + 36.0 + 10.0 } else { 0.0 };
            rows(st.networks.as_ref().map_or(3, Vec::len)) + joins + link
        }
        Panel::Bluetooth => rows(st.bluetooth.devices.len() + st.near.len()),
        Panel::Display => super::device::display_height(st),
        Panel::Battery => super::device::battery_height(st),
        Panel::Sound => 48.0 + 48.0 + sound_height(st).clamp(2.0 * ROW, 480.0) + 46.0 + if st.sound.listening.is_empty() { 0.0 } else { 26.0 },
        Panel::Weather => {
            let cities = if st.cities.is_empty() { 0.0 } else { 34.0 + st.cities.len().min(6) as f32 * 30.0 };
            if st.weather.is_some() {
                74.0 + 86.0 + 3.0 * 32.0 + 10.0 + cities
            } else {
                90.0 + cities
            }
        }
        Panel::System => 124.0 + 10.0 + (2 + extra(st).len().div_ceil(2)) as f32 * (WIDE + GAP) + 2.0 + WIDE + 10.0 + 36.0,
        Panel::Menu => {
            let lines = st.menu.as_ref().map_or(0.0, |m| menu_height(&m.1));
            return (280.0, 28.0 + lines.clamp(LINE, 480.0) + 20.0);
        }
        Panel::Home => return crate::panels::views::home_size(st),
        Panel::Clips => return crate::panels::clipboard::size(st),
        Panel::Start => return crate::panels::start::size(st),
        Panel::Windows => return crate::panels::windows::size(st),
        Panel::Agents => return crate::panels::agents::size(st),
        Panel::Settings => return crate::panels::settings::size(st),
    };
    (W, (h + 2.0 * PAD).min(st.room))
}
pub fn draw(ui: &mut Ui, p: Panel) {
    let a = ui.p.area().inset(PAD, PAD);
    match p {
        Panel::Quick => quick(ui, a),
        Panel::Wifi => wifi(ui, a),
        Panel::Bluetooth => bluetooth(ui, a),
        Panel::Display => super::device::display(ui, a),
        Panel::Battery => super::device::battery(ui, a),
        Panel::Sound => sound(ui, a),
        Panel::Weather => weather(ui, a),
        Panel::System => system(ui, a),
        Panel::Menu => menu(ui, ui.p.area().inset(10.0, 10.0)),
        Panel::Home => crate::panels::views::draw_home(ui),
        Panel::Clips => crate::panels::clipboard::draw(ui),
        Panel::Start => crate::panels::start::draw(ui),
        Panel::Windows => crate::panels::windows::draw(ui),
        Panel::Agents => crate::panels::agents::draw(ui),
        Panel::Settings => crate::panels::settings::draw(ui),
    }
}

// ---------- parts ----------

/// A wide tile: the left part switches, the arrow leads further.
#[allow(clippy::too_many_arguments)]
pub fn wide(ui: &mut Ui, r: Rect, sign: Sign, title: &str, sub: &str, on: bool, act: Act, more: Option<Act>) {
    let c = ui.c;
    ui.p.fill(r, 17.0, if on { c.accent.alpha(0.24) } else { c.card });
    ui.spot(r, Some(17.0), act).alt = more.clone();
    let mut a = r.inset(11.0, 0.0);
    let i = a.cut_left(36.0).center(36.0, 36.0);
    ui.p.circle(i.cx(), i.cy(), 18.0, if on { c.accent } else { c.track });
    ui.icon(sign, i, 18.0, if on { c.on_accent } else { c.text });
    a.cut_left(10.0);
    if let Some(m) = more {
        let b = a.cut_right(22.0);
        ui.icon(Sign::Right, b, 16.0, c.dim);
        ui.spot(rect(b.x - 6.0, r.y, r.right() - b.x + 6.0, r.h), Some(17.0), m);
    }
    ui.text(title, rect(a.x, a.cy() - 18.0, a.w, 18.0), 13.0, 600, c.text);
    ui.text(sub, rect(a.x, a.cy() + 1.0, a.w, 16.0), 11.5, 400, c.dim);
}
fn small(ui: &mut Ui, r: Rect, sign: Sign, label: &str, lit: bool, act: Act) {
    let c = ui.c;
    ui.p.fill(r, 15.0, if lit { c.accent } else { c.card });
    ui.sign(sign, rect(r.x, r.y + 9.0, r.w, 24.0), 19.0, if lit { c.on_accent } else { c.text });
    ui.center(label, rect(r.x + 2.0, r.bottom() - 25.0, r.w - 4.0, 16.0), 10.8, 400, if lit { c.on_accent } else { c.dim });
    ui.spot(r, Some(15.0), act);
}
pub fn head(ui: &mut Ui, a: &mut Rect, title: &str, switch: Option<(bool, Act)>) {
    let mut h = a.cut_top(36.0);
    a.cut_top(12.0);
    ui.icon_button(h.cut_left(34.0).center(32.0, 32.0), Sign::Left, Act::Open(Panel::Quick));
    h.cut_left(8.0);
    if let Some((on, act)) = switch {
        ui.toggle(h.cut_right(46.0), on, act);
    }
    ui.text(title, h, 15.0, 600, ui.c.text);
}
/// The button at the end that leads to the panel of Omarchy, where there is everything else.
pub fn more(ui: &mut Ui, a: &mut Rect, label: &str, kind: &str) {
    let r = a.cut_bottom(36.0);
    a.cut_bottom(10.0);
    ui.button(r, None, label, Kind::Normal, Act::OmarchyPanel(kind.into()));
}
pub fn mode(m: &str) -> (Sign, &'static str) {
    match m {
        "power-saver" => (Sign::Saver, tr("Power saver")),
        "performance" => (Sign::Fast, tr("Performance")),
        _ => (Sign::Balanced, tr("Balanced")),
    }
}
fn output(st: &State) -> &str {
    st.sound.outputs.iter().find(|o| o.0 == st.sound.output).map_or("", |o| &o.1)
}
fn volume(ui: &mut Ui, r: Rect) {
    let st = ui.st;
    let v = st.slide(Slide::Volume, if st.sound.muted { 0.0 } else { st.sound.volume });
    let says = if st.sound.muted { tr("Muted").to_string() } else { part(v) };
    ui.slider(r, v, sound_sign(st), Slide::Volume, &says);
    ui.spot(rect(r.x, r.y, r.h, r.h), None, Act::Mute);
}

// ---------- quick settings ----------

fn quick(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let row = a.cut_top(WIDE).columns(2, GAP);
    a.cut_top(GAP);
    let on = st.net.radio.unwrap_or(false);
    let name = match &st.net.wifi {
        _ if st.net.wired => tr("Wired").to_string(),
        Some(w) => w.0.clone(),
        None => tr(if on { "Not connected" } else { "Off" }).to_string(),
    };
    wide(ui, row[0], net_sign(&st.net), "Wi-Fi", &name, on, Act::Radio(!on), Some(Act::Open(Panel::Wifi)));
    let b = &st.bluetooth;
    let on = b.on.unwrap_or(false);
    let used = b.devices.iter().find(|d| d.connected);
    let says = match used {
        _ if !on => tr("Off").to_string(),
        Some(d) => d.name.clone(),
        None => tr("On").to_string(),
    };
    wide(ui, row[1], if on { Sign::Bluetooth } else { Sign::BluetoothOff }, "Bluetooth", &says, on, Act::Bluetooth(!on), Some(Act::Open(Panel::Bluetooth)));
    let row = a.cut_top(WIDE).columns(2, GAP);
    a.cut_top(GAP + 2.0);
    wide(ui, row[0], if st.sound.muted { Sign::Mute } else { Sign::Speaker }, tr("Sound"), output(st), !st.sound.muted, Act::Mute, Some(Act::Open(Panel::Sound)));
    let (glyph, label) = mode(&st.power.mode);
    wide(ui, row[1], glyph, tr("Power"), label, st.power.mode == "performance", Act::Mode, Some(Act::Open(Panel::Battery)));
    if let Some(v) = st.light {
        let v = st.slide(Slide::Light, v);
        let mut r = a.cut_top(38.0);
        let b = r.cut_right(38.0);
        r.cut_right(GAP);
        ui.slider(r, v, Sign::Sun, Slide::Light, &part(v));
        ui.p.fill(b, 19.0, c.card);
        ui.icon_button(b, Sign::Screen, Act::Open(Panel::Display));
        a.cut_top(10.0);
    }
    volume(ui, a.cut_top(38.0));
    a.cut_top(10.0);
    let s = &st.switches;
    let first = [
        (Sign::Quiet, tr("Quiet"), s.quiet, Act::Switch(Switch::Quiet)),
        (Sign::Moon, tr("Night light"), s.night, Act::Switch(Switch::Night)),
        (Sign::Awake, tr("Stay awake"), s.awake, Act::Switch(Switch::Awake)),
        (Sign::Shot, tr("Screenshot"), false, Act::Run(SHOT)),
    ];
    let second = [
        (Sign::Picker, tr("Colour picker"), false, Act::Run(PICKER)),
        (Sign::Record, tr("Record"), st.desk.cast, if st.desk.cast { Act::Run(&["omarchy-capture-screenrecording", "--stop-recording"]) } else { Act::OmarchyMenu("trigger.capture.screenrecord") }),
        (Sign::Theme, tr("Look"), false, Act::OmarchyMenu("style")),
        (Sign::Update, tr("Update"), s.update, Act::Run(UPDATE)),
    ];
    for tiles in [first, second] {
        for ((glyph, label, on, act), r) in tiles.into_iter().zip(a.cut_top(SMALL).columns(4, GAP)) {
            small(ui, r, glyph, label, on, act);
        }
        a.cut_top(GAP);
    }
    a.cut_top(4.0);
    let mut foot = a.cut_top(36.0);
    ui.icon_button(foot.cut_right(36.0), Sign::Power, Act::OmarchyMenu("system"));
    ui.icon_button(foot.cut_right(36.0), Sign::Settings, Act::Open(Panel::Settings));
    if let Some(s) = ui.out.spots.last_mut() {
        // Those of Omarchy, as before.
        s.alt = Some(Act::OmarchyMenu("setup"));
    }
    ui.icon_button(foot.cut_right(36.0), Sign::Lock, Act::Run(&["omarchy-system-lock"]));
    if let Some(b) = &st.power.battery {
        let cell = Cell { full: b.percent as f32 / 100.0, plugged: b.charging || b.plugged, number: false };
        signs::battery(ui.p, &c, st.cfg.battery_signs(), cell, foot.cut_left(26.0), 20.0, battery_color(b, &c, c.text));
        foot.cut_left(6.0);
        let left = b.minutes.map(|m| format!(" · {}", span(m * 60))).unwrap_or_default();
        ui.text(&(percent(b.percent) + &left), foot, 12.5, 400, c.dim);
    }
}

// ---------- Wi-Fi, Bluetooth, sound ----------

fn wifi(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let on = st.net.radio.unwrap_or(false);
    head(ui, &mut a, "Wi-Fi", st.net.radio.map(|on| (on, Act::Radio(!on))));
    more(ui, &mut a, tr("More about the network"), "network");
    if st.net.online() {
        let three = a.cut_bottom(36.0).columns(3, GAP);
        a.cut_bottom(GAP);
        let summon = |what: &'static [&'static str]| Act::Entry(what);
        ui.button(three[0], None, tr("Speed test"), Kind::Normal, summon(&["omarchy-shell", "shell", "summon", "omarchy.speedtest"]));
        ui.button(three[1], None, tr("QR code"), Kind::Normal, summon(&["omarchy-shell", "shell", "summon", "omarchy.wifiqr"]));
        ui.button(three[2], None, "DNS", Kind::Normal, Act::OmarchyMenu("setup.network.dns"));
        let two = a.cut_bottom(WIDE).columns(2, GAP);
        a.cut_bottom(10.0);
        let l = &st.link;
        let ms = |v: Option<f64>| v.map_or("–".into(), |v| format!("{v:.0} ms"));
        let or = |t: &str| if t.is_empty() { "–".to_string() } else { t.to_string() };
        for (r, sign, name, says) in [(two[0], Sign::Globe, or(&l.ip), or(&l.gateway)), (two[1], Sign::Pulse, or(&l.speed), format!("{} · {}", ms(l.near), ms(l.far)))] {
            ui.p.fill(r, 17.0, c.card);
            let mut i = r.inset(12.0, 0.0);
            ui.sign(sign, i.cut_left(24.0), 19.0, c.dim);
            i.cut_left(8.0);
            ui.text(&name, rect(i.x, i.cy() - 18.0, i.w, 18.0), 12.5, 600, c.text);
            ui.text(&says, rect(i.x, i.cy() + 1.0, i.w, 16.0), 11.5, 400, c.dim);
        }
    }
    if let Some(name) = &st.joins {
        ui.text(&tr("Password for {}").replace("{}", name), a.cut_top(22.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        let mut r = a.cut_top(40.0);
        a.cut_top(10.0);
        let label = tr("Connect");
        let w = ui.p.measure(label, 13.0, 600) + 32.0;
        ui.button(r.cut_right(w), None, label, Kind::Primary, Act::Submit(Field::Secret));
        r.cut_right(GAP);
        ui.field(r, Field::Secret, tr("Password"));
    }
    match &st.networks {
        _ if !on => ui.empty(a, Sign::WifiOff, tr("Wi-Fi is off"), ""),
        None => ui.empty(a, Sign::Wifi(4), tr("Looking for networks…"), ""),
        Some(n) if n.is_empty() => ui.empty(a, Sign::Wifi(0), tr("No networks here"), ""),
        Some(n) => ui.out.lists.push((List::Networks, a, n.len() as f32 * ROW)),
    }
}
fn bluetooth(ui: &mut Ui, mut a: Rect) {
    let (st, b) = (ui.st, &ui.st.bluetooth);
    head(ui, &mut a, "Bluetooth", b.on.map(|on| (on, Act::Bluetooth(!on))));
    let mut foot = a.cut_bottom(36.0);
    a.cut_bottom(10.0);
    if b.on == Some(true) {
        let half = foot.cut_left((foot.w - GAP) / 2.0);
        foot.cut_left(GAP);
        let seeks = st.busy.as_deref() == Some(devices::SCAN);
        let label = match () {
            _ if seeks => tr("Looking around…"),
            _ if st.failed.as_deref() == Some(devices::SCAN) => tr("That did not work"),
            _ => tr("Add a device"),
        };
        ui.button(half, None, label, Kind::Primary, Act::Scan);
    }
    ui.button(foot, None, tr("More"), Kind::Normal, Act::OmarchyPanel("bluetooth".into()));
    match b.devices.len() + st.near.len() {
        _ if b.on != Some(true) => ui.empty(a, Sign::BluetoothOff, tr("Bluetooth is off"), ""),
        0 => ui.empty(a, Sign::Bluetooth, tr("No devices yet"), ""),
        n => ui.out.lists.push((List::Devices, a, n as f32 * ROW)),
    }
}
const CAPTION: f32 = 32.0;
/// The outputs, then the microphone, then what plays.
fn sound_height(st: &State) -> f32 {
    let s = &st.sound;
    let mics = if s.inputs.is_empty() { 0.0 } else { CAPTION + 46.0 + if s.inputs.len() > 1 { s.inputs.len() as f32 * ROW } else { 0.0 } };
    let plays = if s.programs.is_empty() { 0.0 } else { CAPTION + s.programs.len() as f32 * PLAYS };
    s.outputs.len() as f32 * ROW + mics + plays
}
const PLAYS: f32 = 42.0;
fn sound(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    head(ui, &mut a, tr("Sound"), None);
    more(ui, &mut a, tr("More about the sound"), "audio");
    volume(ui, a.cut_top(38.0));
    a.cut_top(10.0);
    if !st.sound.listening.is_empty() {
        let mut r = a.cut_top(26.0);
        ui.icon(Sign::Mic, r.cut_left(26.0), 15.0, ui.c.warn);
        ui.text(&tr("{} is listening").replace("{}", &st.sound.listening.join(", ")), r, 12.5, 400, ui.c.dim);
    }
    ui.out.lists.push((List::Outputs, a, sound_height(st)));
}
fn sound_list(ui: &mut Ui) {
    let (s, c, w) = (&ui.st.sound, ui.c, ui.p.area().w);
    let mut y = 0.0;
    for (id, name) in &s.outputs {
        let sign = if id.starts_with("bluez") { Sign::Headphones } else { Sign::Speaker };
        row_at(ui, y, sign, name, "", *id == s.output, Act::Output(id.clone()));
        y += ROW;
    }
    if !s.inputs.is_empty() {
        ui.text(tr("Microphone"), rect(4.0, y + 6.0, w - 8.0, CAPTION - 8.0), 12.5, 600, c.dim);
        y += CAPTION;
        let r = rect(0.0, y, w, 38.0);
        let v = ui.st.slide(Slide::Mic, if s.deaf { 0.0 } else { s.mic });
        ui.slider(r, v, Sign::Mic, Slide::Mic, &if s.deaf { tr("Muted").to_string() } else { part(v) });
        ui.spot(rect(r.x, r.y, r.h, r.h), None, Act::Deaf);
        y += 46.0;
        for (id, name) in s.inputs.iter().filter(|_| s.inputs.len() > 1) {
            row_at(ui, y, Sign::Mic, name, "", *id == s.input, Act::Input(id.clone()));
            y += ROW;
        }
    }
    if !s.programs.is_empty() {
        ui.text(tr("Programs"), rect(4.0, y + 6.0, w - 8.0, CAPTION - 8.0), 12.5, 600, c.dim);
        y += CAPTION;
    }
    for p in &s.programs {
        let Some(id) = p.streams.first().copied() else { continue };
        let mut r = rect(4.0, y, w - 4.0, 32.0);
        ui.text(&p.name, r.cut_left(122.0), 12.5, 400, c.text);
        r.cut_left(8.0);
        let v = ui.st.slide(Slide::Program(id), if p.muted { 0.0 } else { p.volume });
        ui.slider(r, v.min(1.0), if p.muted { Sign::Mute } else { Sign::Sound(v) }, Slide::Program(id), &if p.muted { tr("Muted").to_string() } else { part(v) });
        ui.spot(rect(r.x, r.y, r.h, r.h), None, Act::Quieten(id));
        y += PLAYS;
    }
}
/// A row of a list: something that can be chosen.
fn row(ui: &mut Ui, i: usize, sign: Sign, name: &str, sub: &str, on: bool, act: Act) {
    row_at(ui, i as f32 * ROW, sign, name, sub, on, act);
}
fn row_at(ui: &mut Ui, y: f32, sign: Sign, name: &str, sub: &str, on: bool, act: Act) {
    let (c, w) = (ui.c, ui.p.area().w);
    let r = rect(0.0, y, w, ROW).inset(0.0, 2.0);
    if on {
        ui.p.fill(r, 13.0, c.accent.alpha(0.24));
    }
    let mut a = r.inset(12.0, 0.0);
    ui.sign(sign, a.cut_left(20.0), 18.0, if on { c.accent } else { c.text });
    a.cut_left(12.0);
    if on {
        ui.p.check(a.cut_right(18.0).center(18.0, 18.0), 2.0, c.accent);
    }
    if sub.is_empty() {
        ui.text(name, a, 13.0, 600, c.text);
    } else {
        ui.text(name, rect(a.x, a.cy() - 17.0, a.w, 18.0), 13.0, 600, c.text);
        ui.text(sub, rect(a.x, a.cy() + 1.0, a.w, 16.0), 11.5, 400, c.dim);
    }
    ui.spot(r, Some(13.0), act);
}
pub fn draw_list(ui: &mut Ui, l: List) {
    let st = ui.st;
    let state = |id: &str, on: bool, else_: &'static str| match () {
        _ if st.busy.as_deref() == Some(id) => tr("One moment…"),
        _ if st.failed.as_deref() == Some(id) => tr("That did not work"),
        _ if on => tr("Connected"),
        _ => else_,
    };
    match l {
        List::Networks => {
            for (i, n) in st.networks.iter().flatten().enumerate() {
                let Network { name, strength, secure, known, used } = n;
                let rest = if *known {
                    tr("Saved")
                } else if *secure {
                    tr("Needs a password")
                } else {
                    tr("Open")
                };
                row(ui, i, Sign::Wifi((*strength as u32).min(4)), name, state(name, *used, rest), *used, Act::Join(i));
            }
        }
        List::Devices => {
            for (i, d) in st.bluetooth.devices.iter().enumerate() {
                let says = state(&d.path, d.connected, tr("Not connected"));
                let full = d.battery.map(|b| format!("{says} · {}", percent(b)));
                row(ui, i, device_sign(&d.kind), &d.name, full.as_deref().unwrap_or(says), d.connected, Act::Device(d.path.clone(), !d.connected));
            }
            for (i, d) in st.near.iter().enumerate() {
                row(ui, st.bluetooth.devices.len() + i, device_sign(&d.kind), &d.name, state(&d.path, false, tr("New")), false, Act::Pair(d.path.clone()));
            }
        }
        List::Outputs => sound_list(ui),
        List::Menu => menu_lines(ui),
        List::Clips => crate::panels::clipboard::draw_list(ui),
        List::Start => crate::panels::start::draw_list(ui),
        List::Grid => crate::panels::start::draw_grid(ui),
        List::Windows => crate::panels::windows::draw_list(ui),
        List::Agents => crate::panels::agents::draw_list(ui),
        List::Settings => crate::panels::settings::draw_list(ui),
        List::Choice => crate::panels::settings::draw_choices(ui),
        List::Under => crate::panels::settings::draw_under(ui),
        List::Todos | List::Day | List::Notes => {}
    }
}

// ---------- weather and the clocks of the world ----------

fn weather(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    match &st.weather {
        None => ui.empty(a.cut_top(90.0), Sign::Rain, tr("No weather yet"), tr("It comes as soon as there is a connection")),
        Some(w) => {
            let mut h = a.cut_top(64.0);
            a.cut_top(10.0);
            let now = sky(w.code, night(st, minutes(st.now)));
            ui.icon(now, h.cut_left(56.0), 46.0, sky_color(now, &c));
            h.cut_left(12.0);
            let temp = format!("{}°", w.temp);
            let wide = ui.p.measure(&temp, 34.0, 600) + 14.0;
            ui.text(&temp, h.cut_left(wide), 34.0, 600, c.text);
            ui.text(if w.place.is_empty() { &w.says } else { &w.place }, rect(h.x, h.y + 6.0, h.w, 18.0), 13.5, 600, c.text);
            ui.text(&w.says, rect(h.x, h.y + 24.0, h.w, 16.0), 12.0, 400, c.dim);
            let more = format!("{} {}°  ·  {}%  ·  {} km/h", tr("Feels like"), w.feels, w.humidity, w.wind);
            ui.text(&more, rect(h.x, h.y + 41.0, h.w, 16.0), 11.0, 400, c.faint);
            let box_ = a.cut_top(76.0);
            a.cut_top(10.0);
            ui.p.fill(box_, 17.0, c.card);
            for ((hour, temp, code), r) in w.hours.iter().zip(box_.inset(8.0, 8.0).columns(5, 0.0)) {
                let then = sky(*code, night(st, hour * 60));
                ui.center(&clock(hour.rem_euclid(24) * 60, st.cfg.h24), rect(r.x, r.y, r.w, 14.0), 11.0, 400, c.dim);
                ui.icon(then, rect(r.x, r.y + 17.0, r.w, 22.0), 21.0, sky_color(then, &c));
                ui.center(&format!("{temp}°"), rect(r.x, r.y + 43.0, r.w, 16.0), 12.5, 600, c.text);
            }
            let (low, high) = w.days.iter().fold((99, -99), |s, d| (s.0.min(d.1), s.1.max(d.2)));
            for (date, min, max, code, rain) in w.days.iter().take(3) {
                let mut r = a.cut_top(32.0).inset(6.0, 0.0);
                let day = Date::parse(date);
                let name = match day {
                    Some(d) if d == st.today() => tr("Today").to_string(),
                    Some(d) => capital(weekday_short(d.weekday())),
                    None => date.clone(),
                };
                ui.text(&name, r.cut_left(58.0), 12.5, 600, c.text);
                let then = sky(*code, false);
                ui.icon(then, r.cut_left(24.0), 19.0, sky_color(then, &c));
                ui.text(&if *rain >= 20 { format!("{rain}%") } else { String::new() }, r.cut_left(46.0).inset(8.0, 0.0), 11.5, 400, c.accent);
                ui.right(&format!("{max}°"), r.cut_right(34.0), 12.5, 600, c.text);
                ui.right(&format!("{min}°"), r.cut_left(34.0), 12.5, 400, c.dim);
                // Where this day lies between the coldest and the warmest.
                let b = rect(r.x + 12.0, r.cy() - 2.5, r.w - 16.0, 5.0);
                let at = |t: i32| (t - low) as f32 / (high - low).max(1) as f32;
                ui.p.fill(b, 2.5, c.track);
                ui.p.fill(rect(b.x + b.w * at(*min), b.y, (b.w * (at(*max) - at(*min))).max(5.0), b.h), 2.5, c.accent);
            }
            a.cut_top(10.0);
        }
    }
    if st.cities.is_empty() {
        return;
    }
    let mut h = a.cut_top(30.0);
    ui.text(tr("Around the world"), h.cut_left(200.0).inset(6.0, 0.0), 12.5, 600, c.dim);
    ui.spot(rect(h.right() - 34.0, h.y, 34.0, 30.0), Some(15.0), Act::OmarchyPanel("elsewhen".into()));
    ui.icon(Sign::Right, rect(h.right() - 34.0, h.y, 34.0, 30.0), 16.0, c.dim);
    a.cut_top(4.0);
    for (name, ahead) in st.cities.iter().take(6) {
        let mut r = a.cut_top(30.0).inset(6.0, 0.0);
        let there = st.now - st.ahead + ahead * 60;
        ui.right(&clock(minutes(there), st.cfg.h24), r.cut_right(74.0), 13.5, 600, c.text);
        let days = Date::of(there).days() - st.today().days();
        let word = match days {
            0 => "",
            d if d > 0 => tr("tomorrow"),
            _ => tr("yesterday"),
        };
        ui.right(word, r.cut_right(80.0), 11.5, 400, c.faint);
        ui.text(name, r, 13.0, 400, c.text);
    }
}

// ---------- the computer ----------

/// What not everybody has: memory of the graphics chip, swap, and a second card with its own.
fn extra(st: &State) -> Vec<(Sign, String, String, f32)> {
    let s = &st.stats;
    let room = |sign, name: String, (used, all): (u64, u64)| (sign, name, format!("{} / {}", bytes(used), bytes(all)), used as f32 / all as f32);
    let mut all = vec![];
    all.extend(s.video.map(|v| room(Sign::Chip, tr("Video memory").into(), v)));
    all.extend((s.swap_total > 0).then(|| room(Sign::Swap, tr("Swap").into(), (s.swap_used, s.swap_total))));
    if let Some(k) = &st.card {
        let says = k.busy.map_or(tr("Asleep").to_string(), |(v, t)| format!("{}  ·  {t:.0}°", part(v)));
        all.push((Sign::Gpu, k.name.clone(), says, k.busy.map_or(0.0, |b| b.0)));
        let name = tr("Card memory").to_string();
        // It has a place while the card sleeps too, or the panel would change its height again and again.
        all.push(k.memory.map_or((Sign::Chip, name.clone(), "–".into(), 0.0), |m| room(Sign::Chip, name, m)));
    }
    all
}
fn meter(ui: &mut Ui, r: Rect, sign: Sign, name: &str, says: &str, v: f32) {
    let c = ui.c;
    ui.p.fill(r, 17.0, c.card);
    let mut i = r.inset(12.0, 0.0);
    let k = i.cut_left(34.0);
    ui.p.ring(k.cx(), k.cy(), 15.0, 3.2, v, load_color(&c, v), c.track);
    ui.icon(sign, k, 15.0, c.text);
    i.cut_left(10.0);
    ui.text(name, rect(i.x, i.cy() - 18.0, i.w, 18.0), 13.0, 600, c.text);
    ui.text(says, rect(i.x, i.cy() + 1.0, i.w, 16.0), 11.5, 400, c.dim);
}
fn system(ui: &mut Ui, mut a: Rect) {
    let (st, c, s) = (ui.st, ui.c, &ui.st.stats);
    let r = a.cut_top(124.0);
    a.cut_top(10.0);
    ui.p.fill(r, 17.0, c.card);
    let mut h = rect(r.x + 14.0, r.y + 8.0, r.w - 28.0, 28.0);
    ui.icon(Sign::Cpu, h.cut_left(20.0), 18.0, c.dim);
    h.cut_left(8.0);
    ui.text(tr("Processor"), h, 13.0, 600, c.text);
    let heat = s.heat.map(|t| format!("{t:.0}°  ·  ")).unwrap_or_default();
    ui.right(&format!("{heat}{}", part(s.cpu)), h, 13.0, 600, c.text);
    ui.p.chart(rect(r.x + 14.0, r.y + 42.0, r.w - 28.0, r.h - 54.0), &lately(st, 60), 2.0, load_color(&c, s.cpu));
    let used = s.disk_total.saturating_sub(s.disk_free);
    let disk = if s.disk_total > 0 { used as f32 / s.disk_total as f32 } else { 0.0 };
    let gpu = s.gpu.map_or("–".to_string(), part);
    let warm = s.gpu_heat.map(|t| format!("  ·  {t:.0}°")).unwrap_or_default();
    let tiles = [
        [(Sign::Memory(s.memory()), tr("Memory"), format!("{} / {}", bytes(s.used), bytes(s.total)), s.memory()), (Sign::Gpu, tr("Graphics"), gpu + &warm, s.gpu.unwrap_or(0.0))],
        [
            (Sign::Disk, tr("Disk"), format!("{} {}", bytes(s.disk_free), tr("free")), disk),
            (Sign::Heat, tr("Temperature"), s.heat.map_or("–".into(), |t| format!("{t:.0}°")), s.heat.map_or(0.0, |t| (t - 30.0) / 70.0)),
        ],
    ];
    for two in tiles {
        for ((sign, name, says, v), r) in two.into_iter().zip(a.cut_top(WIDE).columns(2, GAP)) {
            meter(ui, r, sign, name, &says, v);
        }
        a.cut_top(GAP);
    }
    for two in extra(st).chunks(2) {
        for ((sign, name, says, v), r) in two.iter().zip(a.cut_top(WIDE).columns(two.len(), GAP)) {
            meter(ui, r, *sign, name, says, *v);
        }
        a.cut_top(GAP);
    }
    a.cut_top(2.0);
    let r = a.cut_top(WIDE);
    a.cut_top(10.0);
    ui.p.fill(r, 17.0, c.card);
    let mut i = r.inset(12.0, 0.0);
    ui.icon(Sign::Network, i.cut_left(34.0), 20.0, c.text);
    i.cut_left(10.0);
    ui.text(tr("Network"), i, 13.0, 600, c.text);
    ui.right(&format!("↓ {}    ↑ {}", speed(s.down), speed(s.up)), i, 12.5, 400, c.dim);
    ui.button(a.cut_top(36.0), None, tr("Open the activity monitor"), Kind::Normal, Act::Run(ACTIVITY));
}
/// Bytes in a second, in short.
fn speed(v: f64) -> String {
    match v {
        v if v >= 1e6 => format!("{:.1} MB/s", v / 1e6),
        v => format!("{:.0} KB/s", v / 1e3),
    }
}

// ---------- the menu of an icon in the tray ----------

fn menu_height(lines: &[crate::sources::tray::Line]) -> f32 {
    lines.iter().map(|l| if l.separator { RULE } else { LINE }).sum()
}
fn menu(ui: &mut Ui, mut a: Rect) {
    let Some((key, lines)) = &ui.st.menu else { return };
    let name = ui.st.tray.iter().find(|t| t.key == *key).map_or("", |t| &t.name);
    ui.text(name, a.cut_top(28.0).inset(10.0, 0.0), 12.5, 600, ui.c.dim);
    ui.out.lists.push((List::Menu, a, menu_height(lines)));
}
fn menu_lines(ui: &mut Ui) {
    let (st, c, w) = (ui.st, ui.c, ui.p.area().w);
    let mut y = 0.0;
    for l in st.menu.iter().flat_map(|m| &m.1) {
        if l.separator {
            ui.p.fill(rect(10.0, y + RULE / 2.0, w - 20.0, 1.0), 0.5, c.line);
            y += RULE;
            continue;
        }
        let r = rect(0.0, y, w, LINE);
        let mut a = r.inset(10.0, 0.0);
        a.cut_left(l.depth as f32 * 14.0);
        if l.checked {
            ui.p.check(a.cut_right(18.0).center(18.0, 18.0), 1.8, c.accent);
        }
        ui.text(&l.label, a, 13.0, 400, if l.on { c.text } else { c.faint });
        if l.on {
            ui.spot(r.inset(0.0, 1.0), Some(11.0), Act::TrayChoose(l.id));
        }
        y += LINE;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::paint::{Fonts, Painter};
    use crate::render::busy;
    use crate::state::tests::state;

    #[test]
    fn everything_has_its_place_in_each_panel() {
        let fonts = Fonts::new("");
        let mut st = state();
        for full in [false, true] {
            if full {
                busy(&mut st);
            }
            for p in [Panel::Quick, Panel::Wifi, Panel::Bluetooth, Panel::Sound, Panel::Weather, Panel::System, Panel::Menu] {
                let (w, h) = size(&st, p);
                let mut s = skia_safe::surfaces::raster_n32_premul((w as i32, h.ceil() as i32)).unwrap();
                let painter = Painter { canvas: s.canvas(), fonts: &fonts, size: (w, h) };
                let mut ui = Ui::new(&painter, &st);
                draw(&mut ui, p);
                for s in &ui.out.spots {
                    assert!(s.r.x >= 0.0 && s.r.y >= 0.0 && s.r.right() <= w && s.r.bottom() <= h, "{p:?}: {s:?} in {w} x {h}");
                }
                for (l, r, total) in ui.out.lists.clone() {
                    assert!(r.h > 30.0 && r.bottom() <= h, "{p:?}: {l:?} {r:?}");
                    let painter = Painter { canvas: s.canvas(), fonts: &fonts, size: (r.w, total) };
                    let mut ui = Ui::new(&painter, &st);
                    draw_list(&mut ui, l);
                    assert!(ui.out.spots.iter().all(|s| s.r.bottom() <= total + 0.1));
                }
            }
        }
    }
    #[test]
    fn speeds() {
        assert_eq!((speed(0.0), speed(2.5e6)), ("0 KB/s".into(), "2.5 MB/s".into()));
    }
}
