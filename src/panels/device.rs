//! The panels of the display and the battery.
use super::quick::{head, mode, more, wide, GAP, WIDE};
use super::strip::{battery_color, part};
use crate::draw::signs::{self, Cell, Sign};
use crate::draw::ui::{Kind, Ui};
use crate::draw::{rect, Rect};
use crate::logic::i18n::{percent, span, tr};
use crate::sources::facts::Ask;
use crate::state::{Act, Slide, State};

const HEAD: f32 = 48.0;
const FOOT: f32 = 46.0;
/// A few to choose from, with a word above them.
const CHOICE: f32 = 68.0;
const LINE: f32 = 46.0;
const HERO: f32 = 72.0;
const CHART: f32 = 128.0;

fn choice(ui: &mut Ui, a: &mut Rect, title: &str, items: &[(&str, bool, Act)]) {
    let mut r = a.cut_top(CHOICE - 10.0);
    a.cut_top(10.0);
    ui.text(title, r.cut_top(22.0).inset(4.0, 0.0), 12.5, 600, ui.c.dim);
    ui.segments(r, items);
}

// ---------- the display ----------

/// Its brightness can be changed: that is only known of the one that belongs to the computer.
fn bright(st: &State) -> Option<f32> {
    st.light.filter(|_| st.screens.get(st.screen).is_none_or(|s| s.own))
}
pub fn display_height(st: &State) -> f32 {
    let one = st.screens.get(st.screen);
    let choices = one.map_or(0, |s| 2 + (s.rates.len() > 1) as usize);
    HEAD + 50.0 + if st.screens.len() > 1 { LINE } else { 0.0 } + if bright(st).is_some() { 48.0 } else { 0.0 } + choices as f32 * CHOICE + LINE + 4.0 + FOOT
}
pub fn display(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Display"), None);
    more(ui, &mut a, tr("Resolution and arrangement"), "monitor");
    if st.screens.len() > 1 {
        let all: Vec<_> = st.screens.iter().enumerate().map(|(i, s)| (s.name.as_str(), i == st.screen, Act::Screen(i))).collect();
        ui.segments(a.cut_top(36.0), &all);
        a.cut_top(LINE - 36.0);
    }
    let one = st.screens.get(st.screen);
    let mut t = a.cut_top(40.0);
    ui.sign(Sign::Screen, t.cut_left(30.0), 22.0, c.text);
    t.cut_left(10.0);
    let (name, says) = match one {
        Some(s) => (if s.own { tr("Built-in display") } else { &s.title }, format!("{} × {}  ·  {:.0} Hz", s.size.0, s.size.1, s.rate)),
        None => (tr("One moment…"), String::new()),
    };
    ui.text(name, rect(t.x, t.y, t.w, 18.0), 13.5, 600, c.text);
    ui.text(&says, rect(t.x, t.y + 18.0, t.w, 16.0), 12.0, 400, c.dim);
    a.cut_top(10.0);
    if let Some(v) = bright(st) {
        let v = st.slide(Slide::Light, v);
        ui.slider(a.cut_top(38.0), v, Sign::Sun, Slide::Light, &part(v));
        a.cut_top(10.0);
    }
    if let Some(s) = one {
        let to = |tool: &str, v: String| Act::Change(vec![tool.into(), "--monitor".into(), s.name.clone(), v], Ask::Screens);
        let scales: Vec<_> = s.scales().iter().map(|v| (short(*v), (v - s.scale).abs() < 0.01, to("omarchy-hyprland-monitor-scaling", format!("{v:.6}")))).collect();
        choice(ui, &mut a, tr("Scale"), &lent(&scales));
        if s.rates.len() > 1 {
            let rate = |v: &f64| (format!("{v:.0} Hz"), (v - s.rate).abs() < 0.5, to("omarchy-hyprland-monitor-resolution", format!("{}x{}@{v}", s.size.0, s.size.1)));
            // More than these do not fit, and nobody looks for the slow ones here.
            let rates: Vec<_> = s.rates.iter().take(5).map(rate).collect();
            choice(ui, &mut a, tr("Refresh rate"), &lent(&rates));
        }
        let turns: Vec<_> = (0..4).map(|n| (format!("{}°", n * 90), s.turn == n, to("omarchy-hyprland-monitor-rotate", (n * 90).to_string()))).collect();
        choice(ui, &mut a, tr("Rotation"), &lent(&turns));
    }
    let mut r = a.cut_top(36.0);
    let size = |n: i64| Act::Change(vec!["omarchy-display-text-size".into(), n.to_string()], Ask::Screens);
    let b = r.cut_right(132.0);
    ui.text(tr("Text size"), r.inset(4.0, 0.0), 13.0, 600, c.text);
    ui.p.fill(b, 12.0, c.well);
    ui.center(&format!("{} px", st.letters), b, 12.5, 600, c.text);
    let mut b = b;
    for (k, sign, to) in [(b.cut_left(36.0), Sign::Minus, st.letters - 1), (b.cut_right(36.0), Sign::Add, st.letters + 1)] {
        let on = (9..=20).contains(&to);
        ui.icon(sign, k, 15.0, if on { c.text } else { c.faint });
        if on {
            ui.spot(k, Some(12.0), size(to));
        }
    }
}
fn short(v: f64) -> String {
    let t = format!("{v:.2}");
    format!("{}×", t.trim_end_matches('0').trim_end_matches('.'))
}
fn lent(all: &[(String, bool, Act)]) -> Vec<(&str, bool, Act)> {
    all.iter().map(|(t, on, a)| (t.as_str(), *on, a.clone())).collect()
}

// ---------- the battery ----------

pub fn battery_height(st: &State) -> f32 {
    let modes = if st.power.modes.is_empty() { 0.0 } else { CHOICE };
    let limit = if st.cell.limits.is_empty() { 0.0 } else { WIDE + GAP };
    HEAD + HERO + modes + CHART + 10.0 + WIDE + GAP + limit + 2.0 + FOOT
}
pub fn battery(ui: &mut Ui, mut a: Rect) {
    let (st, c, k) = (ui.st, ui.c, &ui.st.cell);
    head(ui, &mut a, tr("Battery"), None);
    more(ui, &mut a, tr("More about the battery"), "power");
    let Some(b) = &st.power.battery else { return ui.empty(a, Sign::Plug, tr("No battery here"), "") };
    let mut h = a.cut_top(HERO);
    h.cut_bottom(12.0);
    let col = battery_color(b, &c, c.text);
    let cell = Cell { full: b.percent as f32 / 100.0, plugged: b.charging || b.plugged, number: false };
    signs::battery(ui.p, &c, st.cfg.battery_signs(), cell, h.cut_left(66.0), 50.0, col);
    h.cut_left(12.0);
    let n = percent(b.percent);
    let w = ui.p.measure(&n, 34.0, 600) + 14.0;
    ui.text(&n, h.cut_left(w), 34.0, 600, c.text);
    let left = b.minutes.map(|m| span(m * 60));
    let (says, sub) = match left {
        _ if k.holding => (tr("Kept full enough"), k.limit.map(|l| tr("Charging stops at {}").replace("{}", &percent(l as u8))).unwrap_or_default()),
        Some(t) if b.charging => (tr("Charging"), tr("Full in {}").replace("{}", &t)),
        _ if b.charging => (tr("Charging"), String::new()),
        _ if b.plugged => (tr("Plugged in"), String::new()),
        Some(t) => (tr("On battery"), tr("{} left").replace("{}", &t)),
        None => (tr("On battery"), String::new()),
    };
    if sub.is_empty() {
        ui.text(says, h, 13.5, 600, c.text);
    } else {
        ui.text(says, rect(h.x, h.cy() - 18.0, h.w, 18.0), 13.5, 600, c.text);
        ui.text(&sub, rect(h.x, h.cy() + 1.0, h.w, 16.0), 12.0, 400, c.dim);
    }
    if !st.power.modes.is_empty() {
        let all: Vec<_> = st.power.modes.iter().map(|m| (mode(m).1, *m == st.power.mode, Act::Power(m.clone()))).collect();
        choice(ui, &mut a, tr("Power"), &all);
    }
    chart(ui, a.cut_top(CHART));
    a.cut_top(10.0);
    let two = a.cut_top(WIDE).columns(2, GAP);
    a.cut_top(GAP);
    let or = |t: &str| if t.is_empty() { "–".to_string() } else { t.to_string() };
    for (r, sign, name, says) in [(two[0], Sign::Heart, tr("Health"), format!("{}  ·  {}", or(&k.health), or(&k.size))), (two[1], Sign::Bolt, tr("Power draw"), or(&k.rate))] {
        ui.p.fill(r, 17.0, c.card);
        let mut i = r.inset(12.0, 0.0);
        ui.sign(sign, i.cut_left(28.0), 20.0, c.text);
        i.cut_left(10.0);
        ui.text(name, rect(i.x, i.cy() - 18.0, i.w, 18.0), 13.0, 600, c.text);
        ui.text(&says, rect(i.x, i.cy() + 1.0, i.w, 16.0), 11.5, 400, c.dim);
    }
    if !k.limits.is_empty() {
        let mut r = a.cut_top(WIDE);
        let to = |what: &str| Act::Change(vec!["omarchy-battery-limit".into(), what.into()], Ask::Cell);
        let (on, once) = (k.limits != "off", k.limits == "once");
        let label = tr(if once { "Stop again" } else { "Fill it once" });
        let title = k.limit.map_or(tr("Protect the battery").to_string(), |l| tr("Stop at {}").replace("{}", &percent(l as u8)));
        if on {
            let w = ui.p.measure(label, 13.0, 600) + 28.0;
            let b = r.cut_right(w);
            r.cut_right(GAP);
            ui.button(b.center(w, 38.0), None, label, Kind::Normal, to(if once { "on" } else { "once" }));
        }
        wide(ui, r, Sign::Shield, &title, tr("It lasts longer that way"), on, to(if on { "off" } else { "on" }), None);
    }
}
/// How full it was in the last 24 hours. The hours on the mains are lit in another colour.
fn chart(ui: &mut Ui, r: Rect) {
    let (c, k) = (ui.c, &ui.st.cell);
    ui.p.fill(r, 17.0, c.card);
    let mut i = r.inset(14.0, 10.0);
    let h = i.cut_top(20.0);
    ui.text(tr("The last 24 hours"), h, 13.0, 600, c.text);
    if k.screen > 0 {
        ui.right(&tr("{} with the screen on").replace("{}", &span(k.screen)), h, 11.5, 400, c.dim);
    }
    i.cut_top(8.0);
    let all = if k.hours.is_empty() { vec![None; 24] } else { k.hours.clone() };
    for (h, b) in all.iter().zip(i.columns(all.len(), 3.0)) {
        ui.p.fill(b, 3.5, c.track.alpha(c.track.a * 0.5));
        if let Some((full, plugged)) = h {
            let high = (b.h * full).max(5.0);
            ui.p.fill(rect(b.x, b.bottom() - high, b.w, high), 3.5, if *plugged { c.good } else { c.accent });
        }
    }
}
