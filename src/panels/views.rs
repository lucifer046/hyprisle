//! The pill and the home panel.
use crate::draw::paint::{Fonts, SOFT};
use crate::draw::signs::Sign;
use crate::draw::ui::{Flow, Kind, List, Ui};
use crate::draw::{rect, Rect};
use crate::logic::date::{clock, countdown, minutes, Date};
use crate::logic::i18n::{capital, long_date, month_year, tr, weekday_alone, weekday_short};
use crate::logic::quickadd;
use crate::panels::moments::{self, What};
use crate::panels::notifications::Tab;
use crate::sources::notes::{Face, Note};
use crate::state::{Act, Cmd, Field, Level, Pill, Slide, State, Timer};

/// How high the strip is.
pub const PILL_H: f32 = 30.0;
pub const TOAST_H: f32 = 62.0;
const W: f32 = 456.0;
/// The room for the title of a window.
const TITLE: f32 = 150.0;
const PAD: f32 = 18.0;
const MEDIA: f32 = 116.0;
const TIMER: f32 = 52.0;
/// So much of the title can always be read, also with all keys beside it.
const WORDS_LEFT: f32 = 36.0;
/// The list of things to do, with the field below it.
const LIST: f32 = 150.0;
const TODO: f32 = 36.0;
/// The two names above it, and how tall the list of notifications gets.
const TABS: f32 = 40.0;
const ROW: f32 = 58.0;
const NOTES: f32 = 4.0 * ROW + 24.0;
const EVENT: f32 = 40.0;
/// So many events of a day show at once.
const EVENTS: usize = 3;

// ---------- the pill ----------

/// What everything that comes out of the middle is measured in: the height of a pill on a screen of 1440 units. The pills are as
/// high on every screen, so this follows the width only half the way.
pub fn unit(st: &State) -> f32 {
    PILL_H * (st.wide / 1440.0).sqrt().clamp(0.85, 1.25)
}
/// The round glass for the volume and the brightness. Above it there is the margin of the strip.
pub fn bowl_size(st: &State) -> (f32, f32) {
    let u = unit(st);
    ((6.0 * u).round(), (3.5 * u).round())
}

pub fn pill_size(st: &State, fonts: &Fonts) -> (f32, f32) {
    if let Some(n) = note_of(st) {
        return note_size(st, fonts, n);
    }
    match st.pill() {
        Pill::Level(Level::Mic { deaf }) => moments::size(st, fonts, &What::Mic { deaf }),
        Pill::Level(_) => bowl_size(st),
        Pill::Moment(m) => moments::size(st, fonts, &What::Moment(&m)),
        Pill::Toast => flat(st, fonts, &Pill::Toast, TOAST_H),
        what => flat(st, fonts, &what, PILL_H),
    }
}
/// How large it is when it does not hang there: whatever wants to be seen grows out of that and goes back into it.
pub fn rest_size(st: &State, fonts: &Fonts) -> (f32, f32) {
    flat(st, fonts, &st.calm(), PILL_H)
}
fn flat(st: &State, fonts: &Fonts, what: &Pill, h: f32) -> (f32, f32) {
    let mut f = Flow { ui: None, fonts, x: 0.0, h };
    says(&mut f, st, what);
    (f.x.ceil(), h)
}
pub fn draw_pill(ui: &mut Ui) {
    let st = ui.st;
    let area = ui.p.area();
    if let Some(n) = note_of(st) {
        return draw_note(ui, n);
    }
    let what = st.pill();
    match &what {
        Pill::Level(Level::Mic { deaf }) => return moments::draw(ui, &What::Mic { deaf: *deaf }),
        Pill::Moment(m) => return moments::draw(ui, &What::Moment(m)),
        _ => _ = ui.spot(area, None, Act::Toggle),
    }
    if let Pill::Level(l) = what {
        return bowl(ui, l);
    }
    let fonts = ui.p.fonts;
    says(&mut Flow { ui: Some(ui), fonts, x: 0.0, h: area.h }, st, &what);
}
/// The volume or the brightness. The light runs along the rim, and `scene.rs` draws that: it moves.
fn bowl(ui: &mut Ui, l: Level) {
    let c = ui.c;
    let (sign, v, col) = match l {
        Level::Volume { muted: true, .. } => (Sign::Mute, 0.0, c.accent),
        Level::Volume { value, .. } => (Sign::Sound(value), value, c.accent),
        Level::Light(v) => (Sign::Sun, v, c.warn),
        Level::Mic { .. } => return,
    };
    ui.out.level = Some((v, col, c.warn));
    let (a, u) = (ui.p.area(), unit(ui.st));
    // Three digits need more room, and the rim is near.
    let size = if v < 0.995 { 0.95 } else { 0.8 } * u;
    ui.sign(sign, rect(a.x, 0.5 * u, a.w, 0.72 * u), 0.67 * u, if sign == Sign::Mute { c.dim } else { c.text });
    ui.center(&format!("{:.0}%", v * 100.0), rect(a.x, 1.42 * u, a.w, 1.2 * u), size, 600, c.text);
}

fn says(f: &mut Flow, st: &State, what: &Pill) {
    let c = st.pal;
    match what {
        // The clock is in the pill at the right, so this one says where you are.
        Pill::Idle => match st.window().filter(|w| st.cfg.title && !w.title.is_empty()) {
            Some(w) => {
                f.gap(11.0);
                match st.apps.get(&w.class).and_then(|a| a.icon.as_ref()) {
                    Some(i) => f.add(18.0, |ui, r| ui.p.image(i, r.center(18.0, 18.0), 0.0)),
                    None => f.add(10.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent)),
                }
                f.gap(8.0);
                // Always as wide: titles change all the time, and the whole strip would never come to rest.
                f.add(TITLE, |ui, r| ui.text(&w.title, r, 12.5, 600, c.text));
                f.gap(14.0);
            }
            None if st.cfg.rest == "dot" => {
                f.gap(18.0);
                f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
                f.gap(18.0);
            }
            None if st.cfg.rest == "date" => {
                f.gap(18.0);
                f.text(&capital(&long_date(st.today())), 12.8, 600, c.text);
                f.gap(18.0);
            }
            None => {
                let day = st.today();
                f.gap(18.0);
                f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
                f.gap(9.0);
                f.text(&greeting(st), 12.8, 600, c.text);
                f.gap(9.0);
                f.text(&format!("{} {}", weekday_alone(day.weekday()), day.d), 12.0, 400, c.dim);
                f.gap(18.0);
            }
        },
        Pill::Media => {
            let Some(t) = &st.track else { return };
            if t.duration > 0.0 {
                f.add(0.0, |ui, _| {
                    // Along the straight part of the edge.
                    let a = ui.p.area();
                    let line = rect(a.h / 2.0, a.h - 3.4, a.w - a.h, 1.8);
                    ui.p.fill(line, 1.0, c.track);
                    ui.p.fill(rect(line.x, line.y, (line.w * (t.now() / t.duration) as f32).max(2.0), line.h), 1.0, st.music_color());
                });
            }
            f.gap(6.0);
            f.add(20.0, |ui, r| cover(ui, r.center(20.0, 20.0), 6.0));
            f.gap(8.0);
            // Side by side: there is no room for two lines.
            let title = f.wide(&t.title, 12.5, 600).min(170.0);
            let artist = if t.artist.is_empty() { 0.0 } else { f.wide(&t.artist, 12.0, 400).min(110.0) };
            let words = title + if artist > 0.0 { 7.0 + artist } else { 0.0 };
            // Under the pointer the keys take the place of the bars, and the end of the words if they need more. The pill stays as
            // wide as it is: otherwise it would move away from below the pointer.
            let keys = [(t.can_prev, Sign::Prev, Cmd::Prev), (true, if t.playing { Sign::Pause } else { Sign::Play }, Cmd::Toggle), (t.can_next, Sign::Next, Cmd::Next)];
            let keys: Vec<_> = keys.into_iter().filter(|k| k.0).collect();
            const BARS: f32 = 12.0 + 24.0 + 13.0;
            // One alone stands where the bars were.
            let end = if keys.len() > 1 { 8.0 } else { 11.5 };
            let more = (6.0 + 27.0 * keys.len() as f32 + end - BARS).max(0.0);
            let room = words.max(WORDS_LEFT + more);
            let seen = if st.over { room - more } else { room };
            let from = f.x + room - more - if words > room - more { SOFT } else { 0.0 };
            f.add(0.0, |ui, _| ui.out.turns = Some((from, st.over)));
            f.add(seen, |ui, r| {
                let p = ui.p;
                p.fading(r, words, || {
                    ui.text(&t.title, rect(r.x, r.y, title, r.h), 12.5, 600, c.text);
                    ui.text(&t.artist, rect(r.x + title + 7.0, r.y, artist, r.h), 12.0, 400, c.dim);
                });
            });
            if st.over {
                f.gap(BARS + more - 27.0 * keys.len() as f32 - end);
                for (_, glyph, cmd) in keys {
                    f.add(27.0, |ui, r| ui.icon_button(r.center(24.0, 24.0), glyph, Act::Media(cmd)));
                }
                f.gap(end);
            } else {
                f.gap(12.0);
                f.add(24.0, |ui, r| ui.out.wave = Some((r.center(24.0, 14.0), st.music_color())));
                f.gap(13.0);
            }
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let (time, full) = t.shown();
            f.gap(6.0);
            f.add(20.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 9.0, 2.2, full, c.accent, c.track);
                ui.icon(if t.focus { Sign::Focus } else { Sign::Timer }, r, 9.5, c.dim);
            });
            f.gap(8.0);
            let like = if t.counts_up() { time.replace(|c: char| c.is_ascii_digit(), "0") } else { countdown(t.total) };
            f.sized(&time, &like, 13.0, 600, c.text);
            f.gap(8.0);
            f.text(if t.paused.is_some() { tr("Paused") } else { kind(t) }, 12.0, 400, c.dim);
            f.gap(7.0);
            f.add(24.0, |ui, r| ui.icon_button(r.center(24.0, 24.0), if t.paused.is_some() { Sign::Play } else { Sign::Pause }, Act::TimerPause));
            f.gap(5.0);
        }
        // They have views of their own.
        Pill::Note(_) | Pill::Level(_) | Pill::Moment(_) => {}
        Pill::Recording(since) => moments::recording(f, st, *since),
        Pill::Toast => {
            let Some(t) = &st.toast else { return };
            f.gap(16.0);
            f.add(32.0, |ui, r| ui.sign(Sign::Bell, r, 23.0, c.accent));
            f.gap(13.0);
            let w = f.wide(&t.title, 13.5, 600).max(f.wide(&t.body, 12.5, 400)).clamp(130.0, 230.0);
            f.add(w, |ui, r| {
                ui.text(&t.title, rect(r.x, 11.0, r.w, 20.0), 13.5, 600, c.text);
                ui.text(&t.body, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
            });
            f.gap(8.0);
            let more = format!("+5 {}", tr("min"));
            let w = f.wide(&more, 13.0, 600) + 24.0;
            f.add(w, |ui, r| ui.button(r.center(w, 28.0), None, &more, Kind::Normal, Act::Snooze));
            f.gap(6.0);
            f.add(30.0, |ui, r| ui.icon_button(r.center(28.0, 28.0), Sign::Close, Act::ToastClose));
            f.gap(12.0);
        }
        Pill::Next(start, title) => {
            let min = (start - st.now + 59).div_euclid(60);
            f.gap(16.0);
            f.add(17.0, |ui, r| ui.sign(Sign::Calendar, r, 16.0, c.accent));
            f.gap(10.0);
            let w = f.wide(title, 12.5, 600).min(210.0);
            f.add(w, |ui, r| ui.text(title, r, 12.5, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { tr("in {}").replace("{}", &format!("{min} {}", tr("min"))) } else { tr("now").to_string() }, 12.0, 400, c.dim);
            f.gap(18.0);
        }
    }
}

// ---------- a notification ----------

const NOTE: f32 = 384.0;
const FACE: f32 = 38.0;
/// The largest picture of a screenshot.
const SHOT: (f32, f32) = (136.0, 84.0);
/// Where its words begin, and how wide they may be.
const WORDS: f32 = 66.0;
const ROOM: f32 = NOTE - WORDS - 18.0;
const TOP: f32 = 50.0;
const BUTTON: f32 = 28.0;
/// So many lines, and so many under the pointer.
const LINES: usize = 3;
const MORE: usize = 9;

/// The one the pill shows right now.
pub fn note_of(st: &State) -> Option<&Note> {
    match st.pill() {
        Pill::Note(key) => st.deck.get(key),
        _ => None,
    }
}
fn lines(st: &State) -> usize {
    if st.over {
        MORE
    } else {
        LINES
    }
}
fn note_size(st: &State, fonts: &Fonts, n: &Note) -> (f32, f32) {
    let shot = shot(st, n);
    let room = ROOM - shot.map_or(0.0, |s| s.0 - FACE);
    let body = if n.body.is_empty() { 0.0 } else { fonts.lines(&n.body, 12.5, room, lines(st)).0.ceil() + 2.0 };
    let keys = if n.buttons.is_empty() { 0.0 } else { 8.0 + BUTTON };
    (NOTE, (TOP + body + keys + 13.0).max(TOAST_H).max(shot.map_or(0.0, |s| s.1 + 26.0)))
}
/// How large the picture of a screenshot or a recording is shown: there it is what matters.
fn shot(st: &State, n: &Note) -> Option<(f32, f32)> {
    let i = st.deck.faces.get(&n.key).filter(|_| n.pictured())?.picture.as_ref()?;
    let (w, h) = (i.width() as f32, i.height() as f32);
    let k = (SHOT.0 / w).min(SHOT.1 / h);
    Some(((w * k).round().max(FACE), (h * k).round().max(FACE)))
}
/// Who it is from: the picture that came along with the icon of the program at its corner, or one of the two, or a sign.
fn face(ui: &Ui, n: &Note, r: Rect) {
    let none = Face::default();
    let f = ui.st.deck.faces.get(&n.key).unwrap_or(&none);
    let col = if n.warns() { ui.c.bad } else { ui.c.accent };
    match (&f.picture, &f.icon, n.glyph) {
        (Some(p), icon, _) => {
            ui.p.image(p, r, r.h * 0.32);
            if let Some(i) = icon {
                let side = r.h * 0.46;
                ui.p.image(i, rect(r.right() - side * 0.72, r.bottom() - side * 0.72, side, side), 0.0);
            }
        }
        (None, _, Some(glyph)) => {
            ui.p.fill(r, r.h * 0.32, col.alpha(0.18));
            ui.icon(Sign::of(glyph), r, r.h * 0.56, col);
        }
        (None, Some(i), None) => ui.p.image(i, r, 0.0),
        (None, None, None) => {
            ui.p.fill(r, r.h * 0.32, col.alpha(0.18));
            ui.icon(Sign::Bell, r, r.h * 0.56, col);
        }
    }
}
fn draw_note(ui: &mut Ui, n: &Note) {
    let (st, c, a) = (ui.st, ui.c, ui.p.area());
    let away = Some(Act::NoteAway(n.key));
    let s = ui.spot(a, None, Act::Note(n.key));
    (s.alt, s.middle) = (away.clone(), away);
    let wide = match shot(st, n).zip(st.deck.faces.get(&n.key).and_then(|f| f.picture.as_ref())) {
        Some(((w, h), i)) => {
            ui.p.image(i, rect(15.0, 13.0, w, h), 9.0);
            w - FACE
        }
        None => {
            face(ui, n, rect(15.0, 13.0, FACE, FACE));
            0.0
        }
    };
    let (words, room) = (WORDS + wide, ROOM - wide);
    let mut top = rect(words, 9.0, a.w - words - 9.0, 24.0);
    ui.icon_button(top.cut_right(26.0).center(26.0, 26.0), Sign::Close, Act::NoteAway(n.key));
    let behind = st.deck.shown().saturating_sub(1);
    if behind > 0 {
        let says = format!("+{behind}");
        let w = ui.p.measure(&says, 11.5, 600) + 16.0;
        top.cut_right(4.0);
        let r = top.cut_right(w).center(w, 20.0);
        ui.p.fill(r, 10.0, c.track);
        ui.center(&says, r, 11.5, 600, c.text);
        ui.spot(r, Some(10.0), Act::Notes);
    }
    let who = if n.name.is_empty() { tr("Notifications") } else { &n.name };
    ui.text(who, rect(top.x, 11.0, top.w - 6.0, 17.0), 11.5, 400, if n.warns() { c.bad } else { c.dim });
    ui.text(if n.title.is_empty() { who } else { &n.title }, rect(words, 28.0, room, 20.0), 13.5, 600, c.text);
    if !n.body.is_empty() {
        ui.p.lines(&n.body, rect(words, TOP, room, a.h), 12.5, lines(st), c.dim);
    }
    keys(ui, n, rect(words, a.h - 13.0 - BUTTON, room, BUTTON));
}
/// Its buttons, next to each other and all in there.
fn keys(ui: &mut Ui, n: &Note, mut r: Rect) {
    const MOST: usize = 3;
    let count = n.buttons.len().min(MOST);
    let wish = |ui: &Ui, i: usize| (ui.p.measure(&n.buttons[i].label, 13.0, 600) + 26.0).max(56.0);
    let share = (r.w - 6.0 * (count.max(1) - 1) as f32) / count.max(1) as f32;
    let all: f32 = (0..count).map(|i| wish(ui, i) + 6.0).sum();
    for i in 0..count {
        let w = if all - 6.0 > r.w || r.w < 0.0 { share } else { wish(ui, i) };
        ui.button(r.cut_left(w), None, &n.buttons[i].label, if i == 0 { Kind::Primary } else { Kind::Normal }, Act::NotePress(n.key, i));
        r.cut_left(6.0);
    }
}

fn greeting(st: &State) -> String {
    let says = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    if st.cfg.name.is_empty() {
        says.into()
    } else {
        format!("{says}, {}", st.cfg.name)
    }
}
pub fn kind(t: &Timer) -> &'static str {
    match t {
        t if t.focus => tr("Focus"),
        t if t.counts_up() => tr("Stopwatch"),
        _ => tr("Timer"),
    }
}
pub fn cover(ui: &Ui, r: Rect, radius: f32) {
    match &ui.st.cover {
        Some(k) => ui.p.image(&k.image, r, radius),
        None => {
            ui.p.fill(r, radius, ui.c.track);
            ui.icon(Sign::Music, r, r.h * 0.5, ui.c.dim);
        }
    }
}

// ---------- the home panel ----------

/// Is there room for the player? A whole month on a low screen needs it.
fn player(st: &State) -> bool {
    st.track.is_some() && !(st.month && st.room < 830.0)
}
/// How tall the panel is, how tall its list of things to do, and how many events show. On a low screen the lists give way.
fn plan(st: &State) -> (f32, f32, usize) {
    let media = if player(st) { MEDIA + 10.0 } else { 0.0 };
    let rest = PAD + 62.0 + media + TABS + TIMER + 20.0 + 56.0 + st.weeks() as f32 * 40.0 + 8.0 + 48.0 + PAD - 4.0;
    let list = match st.tab {
        Tab::Todos => LIST,
        Tab::Notes => rows(st).last().map_or(0.0, |r| r.1.bottom()).clamp(LIST, NOTES),
    };
    let (mut list, mut events) = (list, st.agenda(st.day).len().clamp(1, EVENTS));
    let over = |list: f32, events: usize| rest + list + events as f32 * EVENT - st.room;
    list = (list - over(list, events).max(0.0)).max(TODO + 42.0);
    while events > 1 && over(list, events) > 0.0 {
        events -= 1;
    }
    (rest + list + events as f32 * EVENT, list, events)
}
pub fn home_size(st: &State) -> (f32, f32) {
    (W, plan(st).0)
}
/// As tall as it can ever get.
pub const TALLEST: f32 = PAD + 62.0 + TIMER + 10.0 + TABS + NOTES + 10.0 + MEDIA + 10.0 + 56.0 + 240.0 + 8.0 + EVENTS as f32 * EVENT + 48.0 + PAD - 4.0;

pub fn draw_home(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(50.0);
    a.cut_top(12.0);
    let time = clock(minutes(st.now), st.cfg.h24);
    let w = ui.p.measure(&time, 30.0, 600) + 6.0;
    ui.right(&time, head.cut_right(w), 30.0, 600, c.text);
    ui.text(&greeting(st), rect(head.x, head.y + 2.0, head.w, 26.0), 19.0, 600, c.text);
    ui.text(&capital(&long_date(st.today())), rect(head.x, head.y + 28.0, head.w, 18.0), 12.5, 400, c.dim);
    if player(st) {
        media(ui, a.cut_top(MEDIA));
        a.cut_top(10.0);
    }
    timer(ui, a.cut_top(TIMER));
    a.cut_top(10.0);
    let (_, tall, events) = plan(st);
    tabs(ui, a.cut_top(TABS));
    let mut list = a.cut_top(tall);
    a.cut_top(10.0);
    match st.tab {
        Tab::Todos => {
            ui.field(list.cut_bottom(36.0), Field::Todo, tr("Add a to-do"));
            list.cut_bottom(6.0);
            match st.todos.len() {
                0 => ui.empty(list, Sign::Todo, tr("All done"), tr("Write down what you must not forget")),
                n => ui.out.lists.push((List::Todos, list, n as f32 * TODO)),
            }
        }
        Tab::Notes => match rows(st).last() {
            None => ui.empty(list, Sign::Bell, tr("No notifications"), if st.switches.quiet { tr("Quiet") } else { "" }),
            Some((_, r)) => ui.out.lists.push((List::Notes, list, r.bottom())),
        },
    }
    calendar(ui, a, events);
}

fn tabs(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut r = rect(r.x, r.y, r.w, 32.0);
    let new = st.deck.unseen();
    let tabs = [(Tab::Todos, tr("To do"), st.todos.iter().filter(|t| !t.done).count(), false), (Tab::Notes, tr("Notifications"), if new > 0 { new } else { st.deck.all.len() }, new > 0)];
    for (tab, name, n, lit) in tabs {
        let on = st.tab == tab;
        let count = n.to_string();
        let w = ui.p.measure(name, 13.0, 600) + 28.0;
        let more = if n > 0 { ui.p.measure(&count, 11.5, 600) + 18.0 } else { 0.0 };
        let mut b = r.cut_left(w + more);
        r.cut_left(4.0);
        if on {
            ui.p.fill(b, 14.0, c.track);
        }
        ui.spot(b, Some(14.0), Act::Tab(tab));
        if n > 0 {
            b.cut_right(10.0);
            let k = b.cut_right(more - 6.0).center(more - 6.0, 18.0);
            ui.p.fill(k, 9.0, if lit { c.accent } else { c.card });
            ui.center(&count, k, 11.5, 600, if lit { c.on_accent } else { c.dim });
        }
        ui.text(name, rect(b.x + 14.0, b.y, w - 14.0, b.h), 13.0, 600, if on { c.text } else { c.dim });
    }
    if st.tab == Tab::Notes && !st.deck.all.is_empty() {
        ui.icon_button(r.cut_right(32.0).center(30.0, 30.0), Sign::Clear, Act::NotesClear);
    }
}

fn media(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let tint = st.music_color();
    ui.p.fill_gradient(r, 18.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.07))]);
    let mut a = r.inset(12.0, 12.0);
    cover(ui, a.cut_left(92.0), 13.0);
    a.cut_left(14.0);
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(a.x, a.y, a.w, 21.0), 14.5, 600, c.text);
    ui.text(artist, rect(a.x, a.y + 20.0, a.w, 18.0), 12.5, 400, c.dim);
    a.cut_top(40.0);
    let keys = a.cut_bottom(32.0);
    if t.duration > 0.0 {
        let v = st.slide(Slide::Song, (t.now() / t.duration) as f32).clamp(0.0, 1.0);
        let ends = [v as f64 * t.duration, t.duration].map(|s| countdown(s as i64));
        let w = ui.p.measure(&ends[1], 11.5, 400) + 10.0;
        let mut row = rect(a.x, a.y + 3.0, a.w, 14.0);
        ui.text(&ends[0], row.cut_left(w), 11.5, 400, c.dim);
        ui.right(&ends[1], row.cut_right(w), 11.5, 400, c.dim);
        let bar = rect(row.x, row.cy() - 2.0, row.w, 4.0);
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
        if t.can_seek {
            ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, tint.mix(c.text, 0.3));
            ui.spot(row, None, Act::Slide(Slide::Song));
        }
    }
    let m = keys.center(128.0, 32.0);
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| rect(m.x + x, m.y, 32.0, 32.0));
    if t.can_prev {
        ui.icon_button(p, Sign::Prev, Act::Media(Cmd::Prev));
    }
    ui.p.circle(k.cx(), k.cy(), 16.0, c.text);
    ui.icon(if t.playing { Sign::Pause } else { Sign::Play }, k, 18.0, c.tint.0.alpha(1.0));
    ui.spot(k, Some(16.0), Act::Media(Cmd::Toggle));
    if t.can_next {
        ui.icon_button(n, Sign::Next, Act::Media(Cmd::Next));
    }
}

fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(r, 16.0, c.card);
    let mut a = r.inset(10.0, 9.0);
    if let Some(t) = &st.timer {
        let (time, full) = t.shown();
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, full, c.accent, c.track);
        a.cut_left(10.0);
        let w = ui.p.measure(&time, 20.0, 600) + 14.0;
        ui.text(&time, a.cut_left(w.max(86.0)), 20.0, 600, c.text);
        ui.icon_button(a.cut_right(34.0), Sign::Close, Act::TimerStop);
        a.cut_right(4.0);
        ui.icon_button(a.cut_right(34.0), if t.paused.is_some() { Sign::Play } else { Sign::Pause }, Act::TimerPause);
        ui.text(kind(t), a, 12.5, 400, c.dim);
        return;
    }
    let label = format!("{} {}", tr("Focus"), st.cfg.focus_minutes);
    let w = (ui.p.measure(&label, 13.0, 600) + 40.0).max(112.0);
    ui.button(a.cut_right(w), Some(Sign::Focus), &label, Kind::Primary, Act::Focus);
    a.cut_right(8.0);
    // A time that was typed can be started without Enter too, and has more room.
    if st.drafts.get(&Field::Timer).is_some_and(|t| quickadd::duration(&t.text).is_some()) {
        ui.icon_button(a.cut_right(34.0), Sign::Play, Act::Submit(Field::Timer));
    } else {
        for n in st.cfg.timers.iter().rev().take(2) {
            let label = format!("{n} {}", tr("min"));
            let w = (ui.p.measure(&label, 13.0, 600) + 24.0).max(55.0);
            ui.button(a.cut_right(w), None, &label, Kind::Normal, Act::Timer(*n));
            a.cut_right(6.0);
        }
    }
    ui.spot(a, None, Act::Field(Field::Timer));
    ui.icon_button(a.cut_left(24.0).center(28.0, 28.0), Sign::Timer, Act::Stopwatch);
    a.cut_left(6.0);
    ui.edit(a, Field::Timer, tr("Timer: 1h 30…"), 13.0);
}

fn calendar(ui: &mut Ui, mut a: Rect, events: usize) {
    let (st, c) = (ui.st, ui.c);
    let (today, weeks) = (st.today(), st.weeks());
    ui.out.leaves = Some(rect(a.x, a.y, a.w, 56.0 + weeks as f32 * 40.0));
    let mut head = a.cut_top(34.0);
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), Sign::Right, Act::Day(leaf(st, 1)));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), Sign::Left, Act::Day(leaf(st, -1)));
    if st.day != today {
        let w = ui.p.measure(tr("Today"), 13.0, 600) + 28.0;
        ui.button(head.cut_right(w).inset(2.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    let title = month_year(st.day);
    let w = ui.p.measure(&title, 14.0, 600) + 30.0;
    let mut t = head.cut_left(w);
    ui.spot(t.inset(-4.0, 3.0), Some(9.0), Act::Month);
    ui.icon(if st.month { Sign::Up } else { Sign::Down }, t.cut_right(20.0), 15.0, c.dim);
    ui.text(&title, t, 14.0, 600, c.text);

    let from = Date::new(st.day.y, st.day.m, 1);
    let first = if st.month { from } else { st.day }.week_start(st.first_day());
    for (i, r) in a.cut_top(22.0).columns(7, 4.0).into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 11.5, 400, c.faint);
    }
    for week in 0..weeks {
        for (i, r) in a.cut_top(40.0).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let on = d == st.day;
            let q = r.center(36.0, 36.0);
            if on {
                ui.p.fill(q, 12.0, c.accent);
            } else if d == today {
                ui.p.stroke(q, 12.0, 1.5, c.accent);
            }
            let col = match () {
                _ if on => c.on_accent,
                _ if st.month && d.m != st.day.m => c.faint,
                _ => c.text,
            };
            ui.center(&d.d.to_string(), rect(q.x, q.y - 1.0, q.w, q.h - 4.0), 13.5, 600, col);
            let n = st.agenda(d).len().min(3);
            for k in 0..n {
                ui.p.circle(q.cx() + (k as f32 - (n as f32 - 1.0) / 2.0) * 5.0, q.bottom() - 6.5, 1.7, if on { c.on_accent } else { c.accent });
            }
            ui.spot(q, Some(12.0), Act::Day(d));
        }
    }
    a.cut_top(8.0);
    let n = st.agenda(st.day).len();
    let list = a.cut_top(events as f32 * EVENT);
    match n {
        0 => ui.text(tr("Nothing planned"), list.inset(4.0, 0.0), 13.0, 400, c.dim),
        n => ui.out.lists.push((List::Day, list, n as f32 * EVENT)),
    }
    a.cut_top(8.0);
    let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field(a.cut_top(40.0), Field::Agenda, hint);
}
/// The day so many leaves of the calendar further: months when a whole one is open, otherwise weeks.
pub fn leaf(st: &State, n: i64) -> Date {
    if st.month {
        st.day.add_months(n as i32)
    } else {
        st.day.add(n * 7)
    }
}

/// The place of every notification in the list. The one the keys are on shows its buttons.
pub fn rows(st: &State) -> Vec<(usize, Rect)> {
    let mut y = 0.0;
    let one = |(i, n): (usize, &Note)| {
        let h = ROW + if st.deck.pick == Some(i) && !n.buttons.is_empty() { BUTTON + 8.0 } else { 0.0 };
        y += h;
        (i, rect(0.0, y - h, 0.0, h))
    };
    st.deck.all.iter().enumerate().map(one).collect()
}
/// How long ago that was, or when.
fn when(st: &State, at: i64) -> String {
    let (at, now) = (at + st.ahead, st.now);
    match now - at {
        ..60 => tr("now").into(),
        s @ 60..3600 => format!("{} {}", s / 60, tr("min")),
        _ if Date::of(at) == Date::of(now) => clock(minutes(at), st.cfg.h24),
        _ => format!("{} {}", weekday_short(Date::of(at).weekday()), clock(minutes(at), st.cfg.h24)),
    }
}
fn row(ui: &mut Ui, n: &Note, r: Rect, picked: bool) {
    let (st, c) = (ui.st, ui.c);
    let away = Some(Act::NoteAway(n.key));
    ui.p.fill(r, 13.0, if picked { c.raised } else { c.card });
    if picked {
        ui.p.stroke(r, 13.0, 1.5, c.accent);
    }
    let s = ui.spot(r, Some(13.0), Act::Note(n.key));
    (s.alt, s.middle) = (away.clone(), away);
    face(ui, n, rect(r.x + 10.0, r.y + 10.0, 34.0, 34.0));
    let mut a = rect(r.x + 56.0, r.y, r.w - 56.0, ROW - 4.0);
    ui.icon_button(a.cut_right(34.0).center(26.0, 26.0), Sign::Close, Act::NoteAway(n.key));
    let time = when(st, n.at);
    let w = ui.p.measure(&time, 11.5, 400) + 4.0;
    ui.right(&time, rect(a.right() - w, a.y + 8.0, w, 18.0), 11.5, 400, c.faint);
    let mut left = a.w - w - 8.0;
    if !n.seen {
        ui.p.circle(a.right() - w - 9.0, a.y + 17.0, 3.5, c.accent);
        left -= 14.0;
    }
    let title = if n.title.is_empty() { &n.name } else { &n.title };
    ui.text(title, rect(a.x, a.y + 8.0, left, 18.0), 13.0, 600, if n.seen { c.dim } else { c.text });
    let body = if n.body.is_empty() { n.name.clone() } else { n.body.replace('\n', " ") };
    ui.text(&body, rect(a.x, a.y + 27.0, a.w, 17.0), 12.0, 400, c.dim);
    if picked {
        keys(ui, n, rect(a.x, r.y + ROW - 6.0, r.w - 56.0 - 12.0, BUTTON));
    }
}

/// What is in a list, all of it.
pub fn draw_list(ui: &mut Ui, l: List) {
    let (st, c, w) = (ui.st, ui.c, ui.p.area().w);
    match l {
        List::Todos => {
            for (i, t) in st.todos.iter().enumerate() {
                let mut r = rect(0.0, i as f32 * TODO, w, TODO);
                ui.spot(r.inset(0.0, 1.0), Some(10.0), Act::TodoDone(i));
                r.cut_left(8.0);
                let b = r.cut_left(20.0).center(18.0, 18.0);
                if t.done {
                    ui.p.fill(b, 6.0, c.accent);
                    ui.p.check(b, 2.0, c.on_accent);
                } else {
                    ui.p.stroke(b, 6.0, 1.6, c.faint);
                }
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), Sign::Close, Act::TodoDelete(i));
                ui.text(&t.text, r, 13.0, 400, if t.done { c.faint } else { c.text });
            }
        }
        List::Day => {
            let all = st.agenda(st.day);
            // One without a time is kept at midnight.
            let when = |start: i64| if minutes(start) == 0 { tr("All day").to_string() } else { clock(minutes(start), st.cfg.h24) };
            let wide = all.iter().map(|e| ui.p.measure(&when(e.1.start), 12.5, 600) + 8.0).fold(56.0, f32::max);
            for (row, (i, e)) in all.into_iter().enumerate() {
                let mut r = rect(0.0, row as f32 * EVENT, w, EVENT).inset(0.0, 2.0);
                ui.p.fill(r, 11.0, c.card);
                let past = st.day < st.today() || minutes(e.start) != 0 && e.start < st.now;
                ui.p.fill(rect(r.x + 7.0, r.y + 8.0, 3.0, r.h - 16.0), 1.5, if past { c.faint } else { c.accent });
                r.cut_left(18.0);
                ui.text(&when(e.start), r.cut_left(wide), 12.5, 600, c.dim);
                ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), Sign::Close, Act::EventDelete(i));
                ui.text(&e.title, r, 13.0, 400, if past { c.dim } else { c.text });
            }
        }
        List::Notes => {
            for (i, r) in rows(st) {
                row(ui, &st.deck.all[i], rect(r.x, r.y, w, r.h).inset(0.0, 2.0), st.deck.pick == Some(i));
            }
        }
        _ => crate::panels::quick::draw_list(ui, l),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::paint::Painter;
    use crate::draw::ui::Out;
    use crate::logic::store::{OwnEvent, Todo};
    use crate::state::tests::{song, state};
    use crate::state::Track;

    fn draw(st: &State, (w, h): (f32, f32), view: impl FnOnce(&mut Ui)) -> Out {
        let fonts = Fonts::new("");
        let mut s = skia_safe::surfaces::raster_n32_premul((w.ceil() as i32, h.ceil() as i32)).unwrap();
        let p = Painter { canvas: s.canvas(), fonts: &fonts, size: (w, h) };
        let mut ui = Ui::new(&p, st);
        view(&mut ui);
        ui.out
    }

    #[test]
    fn every_place_to_click_is_inside() {
        let mut st = state();
        st.play(Some(song(true)));
        st.own = (9..16).map(|h| OwnEvent { title: "Lunch".into(), start: st.day.at(h * 60) }).collect();
        for month in [false, true] {
            st.month = month;
            let (w, h) = home_size(&st);
            let out = draw(&st, (w, h), draw_home);
            for s in &out.spots {
                assert!(s.r.x >= 0.0 && s.r.y >= 0.0 && s.r.right() <= w && s.r.bottom() <= h, "{s:?} in {w} x {h}");
            }
            assert!(h <= TALLEST);
            let (_, list, total) = out.lists[0];
            assert_eq!((list.h, total), (EVENTS as f32 * EVENT, 7.0 * EVENT), "a full day scrolls");
        }
    }
    #[test]
    fn the_pill_of_the_music_is_as_wide_under_the_pointer() {
        let fonts = Fonts::new("");
        for (prev, next) in [(false, false), (false, true), (true, false), (true, true)] {
            for (title, artist) in [("Oh", ""), ("A Song", "Somebody"), ("A title that is far too long for a pill on the strip", "Somebody with a long name")] {
                let mut st = state();
                st.play(Some(Track { title: title.into(), artist: artist.into(), can_prev: prev, can_next: next, ..song(true) }));
                let rest = pill_size(&st, &fonts);
                st.hover(true);
                assert_eq!(pill_size(&st, &fonts), rest, "{title}, {prev}, {next}");
                let keys: Vec<Rect> = draw(&st, rest, draw_pill).spots.iter().filter(|s| matches!(s.act, Act::Media(_))).map(|s| s.r).collect();
                assert_eq!(keys.len(), 1 + prev as usize + next as usize);
                assert!(keys.iter().all(|k| k.x >= 34.0 + WORDS_LEFT && k.right() <= rest.0 - 8.0), "{keys:?} in {rest:?}");
            }
        }
    }
    #[test]
    fn the_tallest_panel_is_really_the_tallest() {
        let mut st = state();
        st.play(Some(song(true)));
        // Six weeks.
        st.day = Date::new(2026, 8, 14);
        st.month = true;
        st.own = (9..16).map(|h| OwnEvent { title: "Lunch".into(), start: st.day.at(h * 60) }).collect();
        for i in 0..9 {
            st.arrive(Note { live: Some(i), title: format!("{i}"), at: i as i64 * 100, ..Default::default() }, Face::default());
        }
        st.act(Act::Tab(Tab::Notes));
        assert_eq!(home_size(&st).1, TALLEST);
    }
    #[test]
    fn the_pill_is_as_wide_as_what_is_in_it() {
        let mut st = state();
        let fonts = Fonts::new("");
        let idle = pill_size(&st, &fonts);
        st.show_level(Level::Volume { value: 0.4, muted: false });
        assert_eq!((pill_size(&st, &fonts), rest_size(&st, &fonts)), (bowl_size(&st), idle));
        // It goes with the screen, but not all the way.
        let on = |wide| bowl_size(&State { wide, ..state() });
        assert!(on(1024.0) < on(1440.0) && on(1440.0) < on(2560.0) && on(2560.0).0 < 1.3 * on(1440.0).0);
        assert_eq!(on(1440.0), (6.0 * PILL_H, 3.5 * PILL_H));
        st.level = None;
        st.play(Some(song(true)));
        let small = pill_size(&st, &fonts).0;
        st.track.as_mut().unwrap().title = "A title so long that nobody could ever read all of it in a pill".into();
        let large = pill_size(&st, &fonts).0;
        assert!(small < large && large < 330.0, "{small} {large}");
        let out = draw(&st, pill_size(&st, &fonts), draw_pill);
        assert!(out.wave.is_some() && out.spots[0].act == Act::Toggle);
    }
    #[test]
    fn a_done_thing_can_still_be_deleted() {
        let mut st = state();
        st.todos = vec![Todo { text: "Milk".into(), done: true, day: st.day }];
        let out = draw(&st, (420.0, TODO), |ui| draw_list(ui, List::Todos));
        let hit = |x: f32| out.spots.iter().rfind(|s| s.r.contains(x, 18.0)).map(|s| s.act.clone());
        assert_eq!((hit(20.0), hit(405.0)), (Some(Act::TodoDone(0)), Some(Act::TodoDelete(0))));
    }
}
