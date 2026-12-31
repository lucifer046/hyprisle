//! The panel of the coding agents: how much they were used, and how much is left of each subscription.
use crate::draw::color::{Color, Palette};
use crate::draw::signs::Sign;
use crate::draw::ui::{Kind, List, Ui};
use crate::draw::{rect, Rect};
use crate::logic::i18n::{percent, span, tr, weekday_short};
use crate::sources::agents::{Agent, Limit, Money};
use crate::state::{Act, State};

const W: f32 = 400.0;
const PAD: f32 = 16.0;
const HEAD: f32 = 34.0;
const HERO: f32 = 82.0;
const FOOT: f32 = 36.0;
const GAP: f32 = 8.0;
/// The name of an agent, and each line with a meter below it.
const NAME: f32 = 48.0;
const METER: f32 = 21.0;
const NOTHING: f32 = 110.0;

fn meters(a: &Agent) -> usize {
    a.limits.len() + a.balance.is_some() as usize + (a.spend.is_some() && a.balance.is_none()) as usize
}
fn tall(a: &Agent) -> f32 {
    let n = meters(a) as f32;
    NAME + if n > 0.0 { n * METER + 7.0 } else { 0.0 }
}
fn list_height(st: &State) -> f32 {
    match st.agents.list.len() {
        0 => NOTHING,
        n => st.agents.list.iter().map(tall).sum::<f32>() + GAP * (n - 1) as f32,
    }
}
fn week(st: &State) -> u64 {
    st.agents.days.iter().map(|d| d.1).sum()
}
pub fn size(st: &State) -> (f32, f32) {
    let hero = if week(st) > 0 { HERO + 12.0 } else { 0.0 };
    (W, (2.0 * PAD + HEAD + 10.0 + hero + list_height(st) + 12.0 + FOOT).min(st.room))
}

/// `160.1M`
fn tokens(n: u64) -> String {
    let f = n as f64;
    match n {
        1_000_000_000.. => format!("{:.1}B", f / 1e9),
        // It would be rounded to 1000.0K.
        999_950.. => format!("{:.1}M", f / 1e6),
        1_000.. => format!("{:.1}K", f / 1e3),
        _ => n.to_string(),
    }
}
fn cash(n: f64, currency: &str) -> String {
    match currency {
        "USD" => format!("${n:.2}"),
        "EUR" => format!("€{n:.2}"),
        "GBP" => format!("£{n:.2}"),
        c => format!("{c} {n:.2}"),
    }
}
fn level(c: &Palette, used: f32) -> Color {
    match used {
        u if u >= 0.9 => c.bad,
        u if u >= 0.75 => c.warn,
        _ => c.accent,
    }
}
/// How much is used, and how long until it starts again. `now` is in seconds since 1970.
fn left(l: &Limit, now: i64) -> (f32, String) {
    match l.resets.map(|r| r - now) {
        // It has started again since somebody looked.
        Some(s) if s <= 0 => (0.0, String::new()),
        Some(s) => (l.used, span(s)),
        None => (l.used, String::new()),
    }
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut h = a.cut_top(HEAD);
    a.cut_top(10.0);
    let again = h.cut_right(32.0).center(32.0, 32.0);
    ui.icon(Sign::Refresh, again, 17.0, if st.agents.busy { c.accent } else { c.dim });
    ui.spot(again, Some(16.0), Act::AgentsFresh);
    ui.text(tr("Agents"), h.inset(4.0, 0.0), 15.0, 600, c.text);
    let mut foot = a.cut_bottom(FOOT);
    a.cut_bottom(12.0);
    let add = foot.cut_left((foot.w - GAP) / 2.0);
    foot.cut_left(GAP);
    ui.button(add, Some(Sign::Add), tr("Add or manage"), Kind::Normal, Act::OmarchyPanel("agents".into()));
    let chosen = st.agents.list.iter().position(|a| a.chosen(&st.agents.chosen));
    match chosen {
        Some(i) => {
            let label = tr("Start {}").replace("{}", &st.agents.list[i].name);
            // The name of an account can be long.
            let label = if ui.p.measure(&label, 13.0, 600) > foot.w - 44.0 { tr("Start").to_string() } else { label };
            ui.button(foot, Some(Sign::Terminal), &label, Kind::Primary, Act::Agent(i));
        }
        None => ui.button(foot, Some(Sign::Terminal), tr("Start an agent"), Kind::Primary, Act::Run(PICK)),
    }
    if week(st) > 0 {
        hero(ui, a.cut_top(HERO));
        a.cut_top(12.0);
    }
    if st.agents.list.is_empty() {
        return ui.empty(a, Sign::Agents, tr("No subscriptions yet"), tr("Add one to see its limits here"));
    }
    ui.out.lists.push((List::Agents, a, list_height(st)));
}
const PICK: &[&str] = &["omarchy-agent", "--pick"];

fn hero(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(r, 17.0, c.card);
    let mut a = r.inset(14.0, 10.0);
    let bars = a.cut_right(132.0);
    a.cut_right(12.0);
    let all = &st.agents;
    let big = tokens(week(st));
    let wide = ui.p.measure(&big, 25.0, 600) + 7.0;
    let mut top = a.cut_top(34.0);
    ui.text(&big, top.cut_left(wide), 25.0, 600, c.text);
    ui.text(tr("this week"), rect(top.x, top.y + 6.0, top.w, 20.0), 12.0, 400, c.dim);
    let mut today = format!("{} {}", tokens(all.today), tr("tokens today"));
    if all.today == 0 {
        today = tr("No tokens today").into();
    }
    ui.text(&today, rect(a.x, a.y - 1.0, a.w, 15.0), 11.5, 400, c.dim);
    if !all.model.is_empty() {
        ui.text(&tr("Mostly {}").replace("{}", &all.model), rect(a.x, a.y + 14.0, a.w, 15.0), 11.5, 400, c.faint);
    }
    // A bar for each day.
    let most = all.days.iter().map(|d| d.1).max().unwrap_or(1).max(1) as f32;
    let room = bars.h - 15.0;
    for ((day, n), b) in all.days.iter().zip(bars.columns(all.days.len().max(1), 0.0)) {
        let on = *day == st.today();
        let high = (room * *n as f32 / most).max(3.0);
        let col = if on {
            c.accent
        } else if *n > 0 {
            c.accent.alpha(0.45)
        } else {
            c.track
        };
        ui.p.fill(rect(b.cx() - 5.0, b.y + room - high, 10.0, high), 3.0_f32.min(high / 2.0), col);
        let name: String = weekday_short(day.weekday()).chars().take(1).collect::<String>().to_uppercase();
        ui.center(&name, rect(b.x, b.bottom() - 12.0, b.w, 12.0), 9.5, if on { 600 } else { 400 }, if on { c.text } else { c.faint });
    }
}

pub fn draw_list(ui: &mut Ui) {
    let st = ui.st;
    let mut y = 0.0;
    for (i, a) in st.agents.list.iter().enumerate() {
        let h = tall(a);
        line(ui, rect(0.0, y, ui.p.area().w, h), i, a);
        y += h + GAP;
    }
}
fn line(ui: &mut Ui, r: Rect, i: usize, a: &Agent) {
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(r, 15.0, c.card);
    let mut body = r.inset(12.0, 0.0);
    let mut top = body.cut_top(NAME);
    let face = top.cut_left(26.0).center(24.0, 24.0);
    match &a.logo {
        Some(l) => ui.p.image(l, face, 0.0),
        None => ui.icon(Sign::Agents, face, 20.0, c.text),
    }
    top.cut_left(11.0);
    if a.start().is_some() {
        ui.icon_button(top.cut_right(30.0).center(30.0, 30.0), Sign::Terminal, Act::Agent(i));
    }
    if a.choice().is_some() {
        let on = a.chosen(&st.agents.chosen);
        let b = top.cut_right(30.0).center(30.0, 30.0);
        ui.icon(if on { Sign::Star } else { Sign::StarOff }, b, 17.0, if on { c.accent } else { c.faint });
        ui.spot(b, Some(15.0), if on { Act::None } else { Act::AgentChoose(i) });
    }
    top.cut_right(4.0);
    let says = if a.signed_out { tr("Sign in again") } else { a.note.as_str() };
    let first = if says.is_empty() { top } else { rect(top.x, top.cy() - 18.0, top.w, 18.0) };
    let wide = ui.p.measure(&a.name, 13.5, 600).min(first.w);
    ui.text(&a.name, first, 13.5, 600, c.text);
    ui.text(&a.plan, rect(first.x + wide + 8.0, first.y, (first.w - wide - 8.0).max(0.0), first.h), 12.0, 400, c.dim);
    if !says.is_empty() {
        let below = rect(top.x, top.cy() + 1.0, top.w, 16.0);
        ui.text(says, below, 11.5, 400, if a.signed_out { c.warn } else { c.faint });
        if a.signed_out {
            ui.spot(rect(below.x - 6.0, below.y - 2.0, ui.p.measure(says, 11.5, 400) + 12.0, 20.0), Some(10.0), Act::OmarchyPanel("agents".into()));
        }
    }
    let now = st.now - st.ahead;
    for l in &a.limits {
        let (used, until) = left(l, now);
        let name = match l.name.as_str() {
            "Session" => tr("Session"),
            "Weekly" => tr("Weekly"),
            "Monthly" => tr("Monthly"),
            n => n,
        };
        meter(ui, body.cut_top(METER), name, used, level(&c, used), &percent((used * 100.0).round() as i32), &until);
    }
    let about = |m: &Money| if m.about { "≈ " } else { "" };
    if let Some(b) = &a.balance {
        let used = if b.of > 0.0 { (1.0 - b.amount / b.of) as f32 } else { 0.0 };
        meter(ui, body.cut_top(METER), tr("Credit"), used, level(&c, used), "", &format!("{}{}", about(b), cash(b.amount, &b.currency)));
    } else if let Some(s) = &a.spend {
        let used = if s.of > 0.0 { (s.amount / s.of) as f32 } else { 0.0 };
        meter(ui, body.cut_top(METER), if s.of > 0.0 { tr("This month") } else { tr("30 days") }, used, level(&c, used), "", &format!("{}{}", about(s), cash(s.amount, &s.currency)));
    }
}
fn meter(ui: &Ui, mut r: Rect, name: &str, used: f32, col: Color, says: &str, end: &str) {
    let c = ui.c;
    ui.text(name, r.cut_left(78.0), 11.5, 400, c.dim);
    ui.right(end, r.cut_right(62.0), 11.5, 400, c.dim);
    ui.right(says, r.cut_right(38.0), 11.5, 600, c.text);
    let b = rect(r.x, r.cy() - 2.5, r.w - 2.0, 5.0);
    ui.p.fill(b, 2.5, c.track);
    if used > 0.0 {
        ui.p.fill(rect(b.x, b.y, (b.w * used.min(1.0)).max(5.0), b.h), 2.5, col);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::state;
    use crate::state::{Effect, Panel};

    #[test]
    fn numbers() {
        let all = [0, 999, 1_000, 999_949, 999_950, 160_100_000, 2_340_000_000].map(tokens);
        assert_eq!(all, ["0", "999", "1.0K", "999.9K", "1.0M", "160.1M", "2.3B"]);
        assert_eq!((cash(7.4, "USD"), cash(1.0, "SEK")), ("$7.40".into(), "SEK 1.00".into()));
    }
    #[test]
    fn a_limit_that_has_started_again_is_empty() {
        let l = Limit { name: String::new(), used: 0.8, resets: Some(1000) };
        assert_eq!(left(&l, 1000), (0.0, String::new()));
        assert_eq!(left(&l, 400), (0.8, "10m".into()));
        assert_eq!(left(&Limit { resets: None, ..l }, 5000).0, 0.8);
    }
    #[test]
    fn it_fits_whatever_there_is() {
        let mut st = state();
        assert!(size(&st).1 > 200.0);
        st.agents = crate::sources::agents::sample(st.now);
        let few = size(&st).1;
        for _ in 0..3 {
            let more = st.agents.list.clone();
            st.agents.list.extend(more);
        }
        st.room = 840.0;
        assert!(few < 840.0 && size(&st).1 == 840.0);
    }
    #[test]
    fn clicks() {
        let mut st = state();
        let done = st.act(Act::Open(Panel::Agents));
        assert!(matches!(done[..], [Effect::Agents(_)]) && st.agents.busy);
        st.agents = crate::sources::agents::sample(st.now);
        assert!(st.act(Act::AgentChoose(1)).len() == 1 && st.agents.chosen == "codex", "seen at once");
        assert_eq!(st.act(Act::Agent(1)), [Effect::Run(["omarchy-agent", "--agent", "codex"].map(String::from).into())]);
        assert_eq!(st.open, None);
        assert!(st.act(Act::Agent(99)).is_empty() && st.act(Act::AgentChoose(99)).is_empty());
    }
}
