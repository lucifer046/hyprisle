//! What the keys do while a panel is open.
use crate::logic::edit::Move;
use crate::panels::clipboard::{MOST, PAGE};
use crate::panels::notifications::Tab;
use crate::scene::Scene;
use crate::state::{Act, Effect, Field, Panel};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym, Modifiers};
use std::time::Instant;

/// What only the desktop can do.
#[derive(Debug, PartialEq)]
pub enum Clip {
    Copy(String),
    Paste,
}

pub fn press(s: &mut Scene, e: &KeyEvent, m: Modifiers, now: Instant) -> (Vec<Effect>, Option<Clip>) {
    let word = |plain, whole| if m.ctrl { whole } else { plain };
    if s.st.wins.on() {
        return (wins(s, e, m, now), None);
    }
    if s.st.open == Some(Panel::Clips) {
        if let Some(done) = clips(s, e.keysym, m, now) {
            return (done, None);
        }
    }
    if s.st.open == Some(Panel::Start) {
        if let Some(done) = start(s, e.keysym, m, now) {
            return (done, None);
        }
    }
    if s.st.open == Some(Panel::Settings) && !m.alt && !m.logo {
        let typed = s.st.drafts.get(&Field::Find).is_some_and(|t| !t.text.is_empty());
        let act = match e.keysym {
            Keysym::Escape if s.st.choice.is_some() => Act::Settings(s.st.page),
            Keysym::Escape if typed => Act::Settings(s.st.page),
            Keysym::Up | Keysym::Page_Up if !typed => Act::Settings(s.st.page.beside(-1)),
            Keysym::Down | Keysym::Page_Down if !typed => Act::Settings(s.st.page.beside(1)),
            Keysym::f if m.ctrl => Act::Field(Field::Find),
            Keysym::slash if s.st.field.is_none() => Act::Field(Field::Find),
            _ => Act::None,
        };
        if act != Act::None {
            return (s.act(act, now), None);
        }
    }
    match e.keysym {
        // First out of the text, then out of the panel.
        Keysym::Escape if s.st.field.is_some() => {
            s.st.field = None;
            s.refresh(now);
        }
        Keysym::Escape => return (s.act(Act::Close, now), None),
        Keysym::Tab => s.tab(now),
        k if s.st.field.is_none() && s.st.open == Some(Panel::Home) && s.st.tab == Tab::Notes && !m.ctrl && !m.alt && !m.logo => {
            let picked = s.st.deck.pick.and_then(|p| s.st.deck.all.get(p)).map(|n| n.key);
            let act = match (k, picked) {
                (Keysym::Down | Keysym::j | Keysym::Up | Keysym::k, _) => {
                    s.pick(if matches!(k, Keysym::Down | Keysym::j) { 1 } else { -1 }, now);
                    return (vec![], None);
                }
                (Keysym::Return | Keysym::KP_Enter, Some(key)) => Act::Note(key),
                (Keysym::Delete | Keysym::BackSpace | Keysym::x, Some(key)) => Act::NoteAway(key),
                (Keysym::_1 | Keysym::_2 | Keysym::_3, Some(key)) => Act::NotePress(key, (k.raw() - Keysym::_1.raw()) as usize),
                _ => return (vec![], None),
            };
            return (s.act(act, now), None);
        }
        Keysym::Return | Keysym::KP_Enter => {
            if let Some(f) = s.st.field {
                return (s.act(Act::Submit(f), now), None);
            }
        }
        Keysym::Left => s.go(word(Move::Left, Move::WordLeft), m.shift, now),
        Keysym::Right => s.go(word(Move::Right, Move::WordRight), m.shift, now),
        Keysym::Home => s.go(Move::Start, m.shift, now),
        Keysym::End => s.go(Move::End, m.shift, now),
        Keysym::BackSpace => s.delete(word(Move::Left, Move::WordLeft), now),
        Keysym::Delete => s.delete(word(Move::Right, Move::WordRight), now),
        k if m.ctrl && !m.alt => match k {
            Keysym::a => s.select_all(now),
            Keysym::v => return (vec![], s.st.field.map(|_| Clip::Paste)),
            Keysym::c | Keysym::x => {
                // A password stays where it is.
                let text = if s.st.field == Some(Field::Secret) { String::new() } else { s.selected() };
                if text.is_empty() {
                    return (vec![], None);
                }
                if k == Keysym::x {
                    s.typed("", now);
                }
                return (vec![], Some(Clip::Copy(text)));
            }
            _ => {}
        },
        _ if m.logo || m.alt => {}
        _ => {
            if let Some(t) = e.utf8.as_deref().filter(|t| !t.is_empty() && !t.chars().any(char::is_control)) {
                s.typed(t, now);
            }
        }
    }
    (vec![], None)
}

/// In what was copied: as in the window of Omarchy. `None`: the key is for the search.
fn clips(s: &mut Scene, k: Keysym, m: Modifiers, now: Instant) -> Option<Vec<Effect>> {
    let c = &s.st.clips;
    let id = c.chosen().map(|i| i.id);
    let far = MOST as i64;
    let act = match k {
        Keysym::Escape if c.asking => Act::ClipsKeep,
        Keysym::Escape if s.st.drafts.get(&Field::Clips).is_some_and(|t| !t.text.is_empty()) => {
            s.select_all(now);
            s.typed("", now);
            return Some(vec![]);
        }
        Keysym::Escape => Act::Close,
        Keysym::Delete if m.shift => Act::ClipsClear,
        // While there is a question nothing else happens by accident.
        _ if c.asking => return Some(vec![]),
        Keysym::Delete => id.map_or(Act::None, Act::ClipAway),
        Keysym::Return | Keysym::KP_Enter => id.map_or(
            Act::None,
            if m.alt {
                Act::ClipOpen
            } else if m.shift || m.ctrl {
                Act::ClipCopy
            } else {
                Act::Clip
            },
        ),
        Keysym::Tab | Keysym::ISO_Left_Tab => Act::ClipsSort(c.next_sort(m.shift || k == Keysym::ISO_Left_Tab)),
        Keysym::Up | Keysym::Down | Keysym::Page_Up | Keysym::Page_Down | Keysym::Home | Keysym::End => {
            let by = match k {
                Keysym::Up => -1,
                Keysym::Down => 1,
                Keysym::Page_Up => -PAGE,
                Keysym::Page_Down => PAGE,
                Keysym::Home => -far,
                _ => far,
            };
            s.pick_clip(by, now);
            return Some(vec![]);
        }
        _ => return None,
    };
    Some(s.act(act, now))
}

/// In the menu of Omarchy: as in its own window, and Tab leads to the programs. `None`: the key is for the search.
fn start(s: &mut Scene, k: Keysym, m: Modifiers, now: Instant) -> Option<Vec<Effect>> {
    let st = &s.st.start;
    let text = s.st.drafts.get(&Field::Start);
    let (typed, end) = text.map_or((false, true), |t| (!t.text.is_empty(), t.caret == t.text.chars().count()));
    let id = st.chosen().map(String::from);
    let page = crate::panels::start::PAGE;
    let clear = k == Keysym::Escape || (k == Keysym::u && m.ctrl && !m.shift && !m.alt);
    let act = match k {
        Keysym::Escape if st.asking.is_some() => Act::AppStays,
        Keysym::Delete if m.shift && st.asking.is_some() => Act::AppAway(st.asking.clone()?),
        // While there is a question nothing else happens by accident.
        _ if st.asking.is_some() => return Some(vec![]),
        _ if clear && typed => {
            s.select_all(now);
            s.typed("", now);
            return Some(vec![]);
        }
        Keysym::Escape => Act::Close,
        Keysym::Delete if id.as_ref().is_some_and(|i| st.is_app(i)) => Act::AppAway(id?),
        Keysym::Return | Keysym::KP_Enter => match id {
            Some(id) if m.alt => Act::Pick(st.alt(&id).map_or(id.clone(), |o| o.id.clone())),
            id => id.map_or(Act::None, Act::Pick),
        },
        Keysym::BackSpace if !typed => Act::StartBack,
        Keysym::Left if !typed && !st.grid => Act::StartBack,
        Keysym::Right if end && !st.grid && !m.shift && id.as_ref().is_some_and(|i| st.leads(i)) => Act::Pick(id?),
        _ => {
            let far = 9999;
            let (x, y) = match k {
                Keysym::Tab | Keysym::ISO_Left_Tab => (0, 0),
                Keysym::Left if st.grid => (-1, 0),
                Keysym::Right if st.grid => (1, 0),
                Keysym::Up => (0, -1),
                Keysym::Down => (0, 1),
                Keysym::Page_Up => (0, if st.grid { -3 } else { -page }),
                Keysym::Page_Down => (0, if st.grid { 3 } else { page }),
                Keysym::Home => (0, -far),
                Keysym::End => (0, far),
                _ => return None,
            };
            s.pick_start(|st| if (x, y) == (0, 0) { st.other_side() } else { st.step(x, y) }, now);
            return Some(vec![]);
        }
    };
    Some(s.act(act, now))
}

/// While a window is chosen. Alt is held down most of the time, so it does not count.
fn wins(s: &mut Scene, e: &KeyEvent, m: Modifiers, now: Instant) -> Vec<Effect> {
    let typed = s.st.drafts.get(&Field::Wins).is_some_and(|t| !t.text.is_empty());
    let chosen = s.st.wins.chosen().cloned();
    let act = match e.keysym {
        Keysym::Escape => Act::Close,
        Keysym::Return | Keysym::KP_Enter => chosen.map_or(Act::None, Act::Go),
        Keysym::Delete => chosen.map_or(Act::None, Act::Shut),
        Keysym::w if m.ctrl => chosen.map_or(Act::None, Act::Shut),
        k if !typed && (Keysym::_1.raw()..=Keysym::_9.raw()).contains(&k.raw()) => {
            let at = (k.raw() - Keysym::_1.raw()) as usize;
            s.st.wins.found.get(at).cloned().map_or(Act::None, Act::Go)
        }
        Keysym::BackSpace => {
            s.delete(if m.ctrl { Move::WordLeft } else { Move::Left }, now);
            return vec![];
        }
        Keysym::Left | Keysym::ISO_Left_Tab => return s.pick_win(|st| st.wins.turn(-1), now),
        Keysym::Tab => return s.pick_win(|st| st.wins.turn(if m.shift { -1 } else { 1 }), now),
        Keysym::Right => return s.pick_win(|st| st.wins.turn(1), now),
        Keysym::Up => return s.pick_win(|st| st.row_wins(-1.0), now),
        Keysym::Down => return s.pick_win(|st| st.row_wins(1.0), now),
        _ if m.ctrl || m.logo => Act::None,
        _ => {
            if let Some(t) = e.utf8.as_deref().filter(|t| t.chars().all(|c| c.is_alphanumeric() || c == ' ') && !t.is_empty()) {
                s.typed(t, now);
            }
            return vec![];
        }
    };
    s.act(act, now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::clips::Ask;
    use crate::state::tests::state;

    fn key(k: Keysym, text: &str) -> KeyEvent {
        KeyEvent { time: 0, raw_code: 0, keysym: k, utf8: (!text.is_empty()).then(|| text.into()) }
    }
    #[test]
    fn the_keys_of_the_windows() {
        let now = Instant::now();
        let mut st = state();
        crate::render::busy(&mut st);
        st.alt_tab(false);
        let mut s = Scene::new(st, 1.0, 1440.0, now);
        let alt = Modifiers { alt: true, ..Default::default() };
        let to = |a: &str| vec![Effect::Focus(a.into(), false)];
        // Before anything is to be seen the keys count already.
        assert_eq!(press(&mut s, &key(Keysym::_3, "3"), alt, now).0, to("0x3"));
        s.st.act(Act::Open(Panel::Windows));
        press(&mut s, &key(Keysym::Right, ""), alt, now);
        press(&mut s, &key(Keysym::Tab, "\t"), alt, now);
        assert_eq!(s.st.wins.at, 3);
        for c in ["b", "o", "o", "k"] {
            press(&mut s, &key(Keysym::b, c), alt, now);
        }
        assert_eq!(s.st.wins.found, ["0x2"], "typed with Alt held down");
        assert!(matches!(&press(&mut s, &key(Keysym::Delete, ""), alt, now).0[..], [Effect::Desk(new, _)] if new.contains("close") && new.contains("0x2")));
        assert!(press(&mut s, &key(Keysym::_1, "1"), alt, now).0.is_empty(), "now a digit is part of the search");
        assert!(press(&mut s, &key(Keysym::Return, ""), alt, now).0.is_empty() && s.st.wins.found.is_empty());
        press(&mut s, &key(Keysym::BackSpace, ""), alt, now);
        assert_eq!(press(&mut s, &key(Keysym::Return, ""), alt, now).0, to("0x2"));
        assert!(s.st.open.is_none());
    }
    #[test]
    fn the_keys_of_the_clipboard() {
        let now = Instant::now();
        let mut st = state();
        crate::panels::clipboard::sample(&mut st, crate::render::large_picture().unwrap());
        let mut s = Scene::new(st, 1.0, 1440.0, now);
        let (plain, shift, alt) = (Modifiers::default(), Modifiers { shift: true, ..Default::default() }, Modifiers { alt: true, ..Default::default() });
        let on = |s: &mut Scene, k, m| press(s, &key(k, ""), m, now).0;
        on(&mut s, Keysym::Down, plain);
        assert_eq!((s.st.clips.at, std::mem::take(&mut s.later)), (1, vec![Effect::Clips(Ask::Large("/x/1.png".into()))]));
        on(&mut s, Keysym::Up, plain);
        on(&mut s, Keysym::Up, plain);
        assert_eq!(s.st.clips.at, 9, "round to the other end");
        on(&mut s, Keysym::Page_Up, plain);
        assert_eq!(s.st.clips.at, 3);
        on(&mut s, Keysym::Home, plain);
        // What is typed goes into the search, wherever the pointer is.
        for c in ["n", "o", "r", "t", "h"] {
            press(&mut s, &key(Keysym::n, c), plain, now);
        }
        assert_eq!(s.st.clips.found, [6]);
        on(&mut s, Keysym::Escape, plain);
        assert!(s.st.open == Some(Panel::Clips) && s.st.clips.found.len() == 10, "first out of the search");
        on(&mut s, Keysym::Delete, shift);
        assert!(on(&mut s, Keysym::Return, plain).is_empty() && s.st.clips.asking, "Enter does not answer that question");
        on(&mut s, Keysym::Escape, plain);
        assert_eq!(on(&mut s, Keysym::Delete, plain), [Effect::Clips(Ask::Away(1)), Effect::Clips(Ask::Large("/x/1.png".into()))]);
        assert_eq!(on(&mut s, Keysym::Return, alt), [Effect::Clips(Ask::Open(2))]);
        assert!(s.st.open.is_none());
    }
    #[test]
    fn the_keys_of_the_menu() {
        use crate::sources::menu::Ask;
        let now = Instant::now();
        let mut st = state();
        crate::panels::start::sample(&mut st, None);
        let mut s = Scene::new(st, 1.0, 1440.0, now);
        let (plain, shift, alt) = (Modifiers::default(), Modifiers { shift: true, ..Default::default() }, Modifiers { alt: true, ..Default::default() });
        let on = |s: &mut Scene, k, m| press(s, &key(k, ""), m, now).0;
        on(&mut s, Keysym::Up, plain);
        on(&mut s, Keysym::Right, plain);
        assert_eq!((s.st.start.here.as_str(), s.st.start.chosen()), ("system", Some("system.reboot")));
        on(&mut s, Keysym::Right, plain);
        assert!(s.st.open.is_some(), "only Enter does something");
        on(&mut s, Keysym::BackSpace, plain);
        assert_eq!((s.st.start.here.as_str(), s.st.start.chosen()), ("root", Some("system")));
        for c in ["r", "e", "b"] {
            press(&mut s, &key(Keysym::r, c), plain, now);
        }
        assert_eq!(s.st.start.chosen(), Some("system.reboot"));
        on(&mut s, Keysym::Escape, plain);
        assert!(s.st.open == Some(Panel::Start) && s.st.start.rows.len() == 4, "first out of the search");
        on(&mut s, Keysym::Tab, plain);
        on(&mut s, Keysym::Down, plain);
        assert_eq!(s.st.start.chosen(), Some("apps.Letters"));
        on(&mut s, Keysym::Delete, plain);
        assert!(on(&mut s, Keysym::Return, plain).is_empty() && s.st.start.asking.is_some(), "Enter does not answer that question");
        press(&mut s, &key(Keysym::x, "x"), plain, now);
        assert!(s.st.drafts.get(&Field::Start).is_none_or(|t| t.text.is_empty()));
        assert_eq!(on(&mut s, Keysym::Delete, shift), [Effect::Menu(Ask::Remove("apps.Letters".into()))]);
        crate::panels::start::sample(&mut s.st, None);
        s.act(Act::Pick("system".into()), now);
        assert_eq!(on(&mut s, Keysym::Return, alt), [Effect::Menu(Ask::Run("system.firmware".into()))]);
        crate::panels::start::sample(&mut s.st, None);
        on(&mut s, Keysym::Escape, plain);
        assert!(s.st.open.is_none());
    }
    #[test]
    fn typing_editing_and_leaving() {
        let now = Instant::now();
        let mut st = state();
        st.act(Act::Toggle);
        let mut s = Scene::new(st, 1.0, 1440.0, now);
        let (plain, ctrl) = (Modifiers::default(), Modifiers { ctrl: true, ..Default::default() });
        s.act(Act::Field(Field::Todo), now);
        for c in ["B", "u", "y", " ", "m", "i", "l", "k"] {
            press(&mut s, &key(Keysym::b, c), plain, now);
        }
        press(&mut s, &key(Keysym::BackSpace, "\u{8}"), ctrl, now);
        assert_eq!(s.st.drafts[&Field::Todo].text, "Buy ");
        press(&mut s, &key(Keysym::a, "\u{1}"), ctrl, now);
        assert_eq!(press(&mut s, &key(Keysym::x, "\u{18}"), ctrl, now).1, Some(Clip::Copy("Buy ".into())));
        assert_eq!(s.st.drafts[&Field::Todo].text, "");
        press(&mut s, &key(Keysym::Escape, "\u{1b}"), plain, now);
        assert!(s.st.open.is_some() && s.st.field.is_none());
        press(&mut s, &key(Keysym::Escape, "\u{1b}"), plain, now);
        assert!(s.st.open.is_none());
    }
}
