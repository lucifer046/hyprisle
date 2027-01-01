//! `hyprisle --render FOLDER` draws every view to pictures, without a desktop. For trying out changes to the look.
use crate::config::Config;
use crate::draw::color::rgb;
use crate::draw::signs::Sign;
use crate::logic::date::Date;
use crate::logic::edit::TextBox;
use crate::logic::store::{OwnEvent, Todo};
use crate::panels::settings::Page;
use crate::scene::Scene;
use crate::sources::notes::{Button, Deed, Face, Note};
use crate::sources::{apps, desk, devices, facts, omarchy, tray, volume, weather};
use crate::state::{Act, Cover, Field, Level, Panel, State, Timer, Toast, Track};
use skia_safe::{surfaces, EncodedImageFormat, Rect};
use std::path::Path;
use std::time::{Duration, Instant};

/// A desktop where a lot goes on. Nothing in it is real.
pub fn busy(st: &mut State) {
    let w = |n: i64, class: &str, title: &str, workspace, recent| desk::Window { address: format!("0x{n}"), class: class.into(), title: title.into(), workspace, recent, ..Default::default() };
    st.desk = desk::Desk {
        windows: vec![
            w(1, "org.gnome.Nautilus", "Pictures", 1, 1),
            w(2, "google-chrome", "The Rust Book", 1, 0),
            w(3, "foot", "~/projects", 2, 2),
            w(4, "foot", "btop", 2, 3),
            w(5, "obsidian", "Notes", 4, 4),
        ],
        workspace: 1,
        active: "0x2".into(),
        ..Default::default()
    };
    st.net = devices::Net { wifi: Some(("Lighthouse".into(), 4)), radio: Some(true), wired: false };
    let d = |name: &str, kind: &str, connected, battery| devices::Device { path: format!("/{name}"), name: name.into(), kind: kind.into(), connected, battery };
    st.bluetooth = devices::Bluetooth { on: Some(true), devices: vec![d("Headphones", "audio-headset", true, Some(80)), d("Mouse", "input-mouse", false, None)] };
    st.power = devices::Power {
        battery: Some(devices::Battery { percent: 78, plugged: false, charging: false, minutes: Some(312) }),
        mode: "balanced".into(),
        modes: ["power-saver", "balanced", "performance"].map(String::from).into(),
    };
    st.sound = volume::Sound {
        volume: 0.62,
        muted: false,
        output: "a".into(),
        outputs: vec![("a".into(), "Laptop Speakers".into()), ("bluez.b".into(), "Headphones".into())],
        inputs: vec![("m".into(), "Microphone".into()), ("bluez.m".into(), "Headset".into())],
        input: "m".into(),
        mic: 0.8,
        programs: [("Browser", 1.0), ("Music", 0.55)].iter().zip([4, 7]).map(|((n, v), id)| volume::Program { name: n.to_string(), volume: *v, muted: false, streams: vec![id] }).collect(),
        ..Default::default()
    };
    st.light = Some(0.7);
    st.screens = vec![facts::Screen { name: "eDP-1".into(), title: "Panel".into(), own: true, focused: true, size: (2880, 1800), rate: 120.0, scale: 2.0, turn: 0, rates: vec![120.0, 60.0] }];
    st.link = facts::Link { ip: "10.0.0.7".into(), gateway: "10.0.0.1".into(), speed: "866 Mbit/s".into(), near: Some(2.0), far: Some(14.0) };
    st.card = Some(facts::Card { name: "RTX 4060".into(), busy: Some((0.06, 44.0)), memory: Some((1_288_490_189, 8_585_740_288)) });
    let hour = |i: usize| Some(((0.95 - 0.07 * (i % 13) as f32).max(0.2), i % 13 < 3));
    st.cell = facts::Cell {
        rate: "9.8W".into(),
        size: "59Wh".into(),
        health: "96%".into(),
        limit: Some(80),
        limits: "on".into(),
        hours: (0..24).map(hour).collect(),
        screen: 5 * 3600 + 1200,
        used: 64,
        holding: false,
    };
    st.weather = Some(weather::Weather {
        place: "Lisbon".into(),
        temp: 17,
        feels: 16,
        code: 116,
        says: "Partly cloudy".into(),
        wind: 11,
        humidity: 58,
        sunrise: 470,
        sunset: 1040,
        days: vec![("2026-12-24".into(), 9, 17, 116, 10), ("2026-12-25".into(), 8, 15, 296, 70), ("2026-12-26".into(), 6, 14, 113, 0)],
        hours: vec![(12, 16, 116), (15, 17, 113), (18, 14, 113), (21, 12, 119), (24, 10, 296)],
    });
    st.cities = [("Tokyo", 540), ("London", 0), ("New York", -300)].map(|(n, a)| (n.to_string(), a)).into();
    let e = |id: &str, name: &str, sign| omarchy::Extra { id: id.into(), name: name.into(), sign, image: None };
    st.extras = vec![e("omarchy.elsewhen", "World clock", Sign::Globe), e("some.assistant", "Assistant", Sign::Sparkles), e("omarchy.agents", "Agents", Sign::Agents)];
    let l = |id, label: &str, separator| tray::Line { id, label: label.into(), on: id != 2, checked: id == 4, separator, depth: 0 };
    st.menu = Some(("x".into(), vec![l(1, "Open", false), l(2, "Up to date", false), l(3, "", true), l(4, "Start at login", false), l(5, "Quit", false)]));
    let n = |name: &str, strength, secure, known, used| devices::Network { name: name.into(), strength, secure, known, used };
    st.networks = Some(vec![n("Lighthouse", 4, true, true, true), n("Harbour Guest", 3, false, false, false), n("Upstairs", 2, true, false, false)]);
    let s = &mut st.stats;
    s.lately = (0..60).map(|i| 0.28 + 0.16 * (i as f32 * 0.7).sin() * (i as f32 * 0.23).cos() + 0.08 * (i as f32 * 1.9).sin()).collect();
    (s.cpu, s.used, s.total, s.heat) = (0.41, 7_730_941_133, 15_032_385_536, Some(52.0));
    s.video = Some((912_680_550, 1_073_741_824));
    (s.swap_used, s.swap_total) = (1_610_612_736, 15_032_385_536);
    (s.gpu, s.gpu_heat, s.disk_free, s.disk_total) = (Some(0.18), Some(47.0), 317_827_579_904, 1_000_204_886_016);
    (s.down, s.up) = (2_400_000.0, 81_000.0);
}

/// What the glass lies on.
#[derive(Clone, Copy, PartialEq)]
pub enum Behind {
    /// Something like a wallpaper that goes with the theme.
    Sky,
    /// The worst: a page of text.
    Page,
    /// For the website, which has a desktop of its own.
    Nothing,
}

pub fn all(dir: &Path, cfg: &Config, behind: Behind) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let day = Date::new(2026, 12, 24);
    // In its own place, so that the pictures of the README can be cut out of these.
    let cfg = &Config { margin: if cfg.margin < 0 { 5 } else { cfg.margin }, shift: false, ..cfg.clone() };
    let base = || State::new(cfg.clone(), crate::sources::theme::load(cfg.into()), day.at(10 * 60 + 24));
    let now = Instant::now();
    let music = |st: &mut State| {
        st.play(Some(Track {
            player: String::new(),
            title: "Clair de Lune".into(),
            artist: "Claude Debussy".into(),
            art: String::new(),
            playing: true,
            position: 98.0,
            duration: 301.0,
            at: now,
            can_next: true,
            can_prev: true,
            can_seek: true,
        }));
        st.cover = cover();
    };
    let full = |st: &mut State| {
        music(st);
        st.todos = [("Water the plants", false), ("Answer the letter", false), ("Buy oranges", true)].map(|(t, done)| Todo { text: t.into(), done, day }).into();
        st.own = [("Lunch", 13 * 60), ("Train home", 17 * 60 + 40)].map(|(t, m)| OwnEvent { title: t.into(), start: day.at(m) }).into();
        st.act(Act::Toggle);
    };
    let letters = |st: &mut State, open: bool| {
        let icon = |st: &State, class: &str| Face { picture: None, icon: st.apps.get(class).and_then(|a| a.icon.clone()) };
        let web = icon(st, "google-chrome");
        let ann = Face { picture: cover().map(|c| c.image), icon: web.icon.clone() };
        let files = icon(st, "org.gnome.Nautilus");
        let reply = |label: &str| Button { label: label.into(), deed: Deed::Reply(label.into()) };
        let at = st.now;
        let n = |id: u32, name: &str, title: &str, body: &str, ago: i64| Note {
            live: Some(id),
            app: name.into(),
            name: name.into(),
            title: title.into(),
            body: body.into(),
            urgency: 1,
            at: at - ago,
            ..Default::default()
        };
        st.arrive(Note { glyph: Some('\u{F0083}'), urgency: 2, ..n(1, "Omarchy", "Battery is low", "12% left. Time to plug in.", 7500) }, Face::default());
        st.arrive(n(2, "Files", "Copied", "214 pictures are on the stick now", 2900), files);
        st.arrive(
            Note {
                code: "482913".into(),
                buttons: vec![Button { label: "Copy 482913".into(), deed: Deed::Copy("482913".into()) }],
                ..n(3, "Example", "Your sign-in code", "482913 is your code. Never tell it to anybody.", 1500)
            },
            web,
        );
        st.arrive(
            Note {
                opens: true,
                buttons: vec![reply("Reply"), reply("Mark as read")],
                ..n(
                    4,
                    "Letters",
                    "Ann",
                    "The train gets in at half past six. Shall we meet at the station, or do you want to go straight to the harbour? I have the tickets with me, and an umbrella for two.",
                    20,
                )
            },
            ann,
        );
        if open {
            st.act(Act::Notes);
        }
    };
    type Make<'a> = (&'a str, &'a dyn Fn(&mut State));
    let views: [Make; 77] = [
        ("strip", &|_| {}),
        ("strip-music", &|st| music(st)),
        ("strip-music-keys", &|st| {
            music(st);
            st.over = true;
        }),
        ("strip-music-key", &|st| {
            music(st);
            st.track.iter_mut().for_each(|t| (t.can_prev, t.can_next) = (false, false));
            st.over = true;
        }),
        ("strip-timer", &|st| st.timer = Some(Timer::new(754, true))),
        ("strip-ended", &|st| st.toast = Some(Toast { title: "Time is up".into(), body: "10m".into(), until: now + Duration::from_secs(60) })),
        ("strip-next", &|st| st.own = vec![OwnEvent { title: "Dentist".into(), start: st.now + 480 }]),
        ("strip-volume", &|st| st.show_level(Level::Volume { value: 0.62, muted: false })),
        ("strip-volume-muted", &|st| st.show_level(Level::Volume { value: 0.62, muted: true })),
        ("strip-volume-loud", &|st| st.show_level(Level::Volume { value: 1.35, muted: false })),
        ("strip-volume-full", &|st| st.show_level(Level::Volume { value: 1.0, muted: false })),
        ("strip-brightness", &|st| st.show_level(Level::Light(0.35))),
        ("strip-mic-off", &|st| st.show_level(Level::Mic { deaf: true })),
        ("strip-mic-on", &|st| st.show_level(Level::Mic { deaf: false })),
        ("strip-song", &|st| {
            music(st);
            let next = Track { title: "Arabesque No. 1".into(), ..st.track.clone().expect("it plays") };
            st.play(Some(next));
            st.cover = cover();
        }),
        ("strip-headphones", &|st| {
            let on = st.bluetooth.clone();
            st.bluetooth.devices.iter_mut().for_each(|d| d.connected = false);
            st.bluetooth_told(on);
        }),
        ("strip-charger", &|st| {
            let mut on = st.power.clone();
            on.battery.as_mut().into_iter().for_each(|b| (b.plugged, b.charging) = (true, true));
            st.power_told(on);
        }),
        ("strip-countdown", &|st| st.timer = Some(Timer { ends: now + Duration::from_millis(6900), ..Timer::new(600, false) })),
        ("strip-recording", &|st| st.recording_told(Some(Duration::ZERO))),
        ("strip-recorded", &|st| st.recording_told(Some(Duration::from_secs(83)))),
        ("strip-language", &|st| {
            st.desk.keyboard = Some("EN".into());
            st.keyboard_news(Some(&"DE".to_string()));
        }),
        ("strip-calendar", &|st| {
            st.own = vec![OwnEvent { title: "Dentist".into(), start: st.now + 600 }];
            st.time_news(st.now - 1);
        }),
        ("strip-wifi", &|st| {
            let on = std::mem::replace(&mut st.net, devices::Net { radio: Some(true), ..Default::default() });
            st.net_told(on);
        }),
        ("strip-wifi-lost", &|st| st.show_lost("Lighthouse")),
        ("strip-copied", &|st| st.copied()),
        ("strip-battery-low", &|st| {
            let n = Note {
                app: "omarchy-action".into(),
                name: "Omarchy".into(),
                icon: "battery-caution".into(),
                glyph: Some('\u{F140B}'),
                title: "Battery is low".into(),
                body: "10% left".into(),
                ..Default::default()
            };
            st.arrive(n, Face::default());
        }),
        ("strip-screenshot", &|st| {
            let b = |label: &str| Button { label: label.into(), deed: Deed::Run(vec![label.into()]) };
            let n = Note { app: "omarchy-action".into(), name: "Omarchy".into(), title: "Screenshot saved".into(), buttons: vec![b("Open"), b("Edit")], ..Default::default() };
            st.arrive(n, Face { picture: large_picture(), icon: None });
        }),
        ("note", &|st| letters(st, false)),
        ("note-whole", &|st| {
            letters(st, false);
            st.over = true;
        }),
        ("note-warning", &|st| {
            letters(st, false);
            for _ in 0..3 {
                let key = st.deck.front().map_or(0, |n| n.key);
                st.act(Act::NoteAway(key));
            }
        }),
        ("notes", &|st| {
            music(st);
            letters(st, true);
        }),
        ("notes-keys", &|st| {
            letters(st, true);
            st.deck.pick = Some(0);
        }),
        ("clipboard", &|st| {
            crate::panels::clipboard::sample(st, small_picture());
            st.choose_clip(2);
        }),
        ("clipboard-link", &|st| crate::panels::clipboard::sample(st, small_picture())),
        ("clipboard-picture", &|st| {
            crate::panels::clipboard::sample(st, small_picture());
            st.choose_clip(1);
            st.clips_told(crate::sources::clips::Told::Large("/x/1.png".into(), large_picture()));
        }),
        ("clipboard-search", &|st| {
            crate::panels::clipboard::sample(st, small_picture());
            st.drafts.entry(crate::state::Field::Clips).or_default().insert("harbour");
            st.find_clips();
        }),
        ("clipboard-clear", &|st| {
            crate::panels::clipboard::sample(st, small_picture());
            st.act(Act::ClipsClear);
        }),
        ("menu", &|st| crate::panels::start::sample(st, crate::sources::menu::plain())),
        ("menu-apps", &|st| {
            crate::panels::start::sample(st, crate::sources::menu::plain());
            st.act(Act::Pick("apps".into()));
        }),
        ("menu-below", &|st| {
            crate::panels::start::sample(st, crate::sources::menu::plain());
            st.act(Act::Pick("system".into()));
        }),
        ("menu-search", &|st| {
            crate::panels::start::sample(st, crate::sources::menu::plain());
            st.drafts.entry(crate::state::Field::Start).or_default().insert("no");
            st.search_start();
            st.start.step(0, 1);
        }),
        ("menu-uninstall", &|st| {
            crate::panels::start::sample(st, crate::sources::menu::plain());
            st.act(Act::AppAway("apps.Paint".into()));
        }),
        ("windows", &|st| {
            // As on a screen of 1440 x 900.
            st.room = 840.0;
            st.act(Act::Open(Panel::Windows));
        }),
        ("windows-search", &|st| {
            st.act(Act::Open(Panel::Windows));
            st.drafts.entry(crate::state::Field::Wins).or_default().insert("foot");
            st.find_wins();
        }),
        ("home", &|st| full(st)),
        ("home-month", &|st| {
            full(st);
            st.month = true;
        }),
        ("quick", &|st| st.open = Some(Panel::Quick)),
        ("wifi", &|st| st.open = Some(Panel::Wifi)),
        ("bluetooth", &|st| st.open = Some(Panel::Bluetooth)),
        ("sound", &|st| st.open = Some(Panel::Sound)),
        ("wifi-password", &|st| {
            st.open = Some(Panel::Wifi);
            st.act(Act::Join(2));
            st.drafts.insert(Field::Secret, TextBox::new("not a real one"));
        }),
        ("bluetooth-new", &|st| {
            st.open = Some(Panel::Bluetooth);
            st.near = vec![devices::Device { path: "/new".into(), name: "Keyboard".into(), kind: "input-keyboard".into(), ..Default::default() }];
        }),
        ("display", &|st| st.open = Some(Panel::Display)),
        ("battery", &|st| st.open = Some(Panel::Battery)),
        ("weather", &|st| st.open = Some(Panel::Weather)),
        ("system", &|st| st.open = Some(Panel::System)),
        ("agents", &|st| {
            st.act(Act::Open(Panel::Agents));
            st.agents = crate::sources::agents::sample(st.now - st.ahead);
        }),
        ("settings", &|st| st.open = Some(Panel::Settings)),
        ("hidden", &|st| {
            st.desk.cover = crate::sources::desk::Cover::Filled;
        }),
        ("hidden-volume", &|st| {
            st.desk.cover = crate::sources::desk::Cover::Filled;
            st.show_level(Level::Volume { value: 0.62, muted: false });
        }),
        ("strip-low", &|st| {
            st.power.battery.as_mut().into_iter().for_each(|b| b.percent = 9);
            (st.net.wifi, st.sound.volume) = (Some(("Lighthouse".into(), 1)), 0.1);
            st.bluetooth.devices.clear();
        }),
        ("strip-line", &|st| st.cfg.icons = "line".into()),
        ("strip-solid", &|st| st.cfg.icons = "solid".into()),
        ("strip-two-tone", &|st| st.cfg.icons = "two-tone".into()),
        ("strip-badge", &|st| st.cfg.icons = "badge".into()),
        ("strip-black", &|st| {
            st.cfg.black = true;
            st.pal = crate::sources::theme::load((&st.cfg).into());
        }),
        ("settings-choice", &|st| {
            st.act(Act::Settings(Page::General));
            st.act(Act::Choose("language"));
            st.choice = Some(("language", 160.0));
        }),
        ("settings-pills", &|st| {
            st.act(Act::Settings(Page::Pills));
        }),
        ("settings-pill", &|st| {
            st.act(Act::Settings(Page::Pill));
        }),
        ("settings-notes", &|st| {
            st.act(Act::Settings(Page::Alerts));
        }),
        ("settings-screen", &|st| {
            st.act(Act::Settings(Page::Screen));
        }),
        ("settings-look", &|st| {
            st.act(Act::Settings(Page::Look));
        }),
        ("settings-strip", &|st| {
            st.act(Act::Settings(Page::Strip));
            st.follow = true;
        }),
        ("settings-omarchy", &|st| {
            st.act(Act::Settings(Page::Omarchy));
        }),
        ("settings-about", &|st| {
            st.act(Act::Settings(Page::About));
            let item = |t: &str| crate::logic::release::Note::Item(t.into());
            let notes = vec![item("Panels open a little faster"), item("A calendar with more than one month")];
            let version = crate::logic::release::Version(1, 0, 0);
            st.update.release = Some(crate::logic::release::Release { version, notes, url: String::new(), size: 1, sum: String::new(), page: String::new() });
        }),
        ("settings-find", &|st| {
            st.act(Act::Open(Panel::Settings));
            st.act(Act::Field(crate::state::Field::Find));
            st.drafts.entry(crate::state::Field::Find).or_default().insert("no");
        }),
        ("agents-none", &|st| st.open = Some(Panel::Agents)),
    ];
    let icons = {
        let mut st = base();
        busy(&mut st);
        apps::sample(&st.programs().iter().map(|p| p.0).collect::<Vec<_>>())
    };
    const W: f32 = 1440.0;
    for (name, make) in views {
        let mut st = base();
        busy(&mut st);
        st.apps = icons.clone();
        make(&mut st);
        let mut s = Scene::new(st, 2.0, W, now);
        s.shots = s.st.desk.windows.iter().zip(0..).filter_map(|(w, i)| Some((w.address.clone(), window(i)?))).collect();
        s.levels = [0.7, 0.95, 0.5, 0.75, 0.35];
        let h = s.targets().iter().map(|t| t.rect.bottom()).fold(0.0, f32::max) + 44.0;
        let mut to = surfaces::raster_n32_premul(((W * 2.0) as i32, (h * 2.0) as i32)).ok_or_else(|| std::io::Error::other("no memory"))?;
        let c = to.canvas();
        let p = &s.st.pal;
        let sky = [(0.0, p.solid.mix(p.accent, 0.28)), (0.6, p.solid.mix(p.accent, 0.58)), (1.0, p.solid.mix(p.accent, 0.5).mix(p.warn.mix(p.bad, 0.5), 0.6))];
        if behind == Behind::Sky {
            c.draw_rect(Rect::from_wh(W * 2.0, h * 2.0), &crate::draw::paint::gradient(&sky, (0.0, 0.0), (0.0, h * 2.0)));
        }
        c.scale((2.0, 2.0));
        if behind == Behind::Page {
            page(c, W, h);
        }
        s.draw(c, now);
        let png = to.image_snapshot().encode(None, EncodedImageFormat::PNG, None).ok_or_else(|| std::io::Error::other("cannot write PNG"))?;
        std::fs::write(dir.join(format!("{name}.png")), png.as_bytes())?;
    }
    Ok(())
}
/// The worst that can be behind the glass: a window full of text, dark on light and light on dark, that nobody blurs.
fn page(c: &skia_safe::Canvas, w: f32, h: f32) {
    let ink = |c| crate::draw::paint::ink(rgb(c));
    for i in 0..12 {
        let (x, back, line) = (i as f32 * w / 12.0, if i % 2 == 0 { 0xffffff } else { 0x0b0b0d }, if i % 2 == 0 { 0x101014 } else { 0xf4f4f6 });
        c.draw_rect(Rect::from_xywh(x, 0.0, w / 12.0, h), &ink(back));
        for n in 0..(h / 18.0) as usize {
            for k in 0..9 {
                let long = 5.0 + ((n * 31 + k * 17 + i * 7) % 7) as f32;
                c.draw_rect(Rect::from_xywh(x + 4.0 + k as f32 * 12.8, 6.0 + n as f32 * 18.0, long, 8.0), &ink(line));
            }
        }
    }
}
/// Something like a window: a bar, a column at the side and some lines.
fn window(i: usize) -> Option<skia_safe::Image> {
    let mut s = surfaces::raster_n32_premul((640, 375))?;
    let c = s.canvas();
    let (back, side, line) = [(0xf4f1ea, 0xe4dfd3, 0x9a9486), (0xffffff, 0xe9eef3, 0x8d99a6), (0x1e2326, 0x272e33, 0x7fbbb3), (0x1e2326, 0x2e383c, 0xdbbc7f), (0x262335, 0x322d48, 0xb7a8e0)][i % 5];
    let ink = |c| crate::draw::paint::ink(rgb(c));
    c.clear(crate::draw::paint::c4(rgb(back)));
    c.draw_rect(Rect::from_wh(640.0, 34.0), &ink(side));
    c.draw_rect(Rect::from_xywh(0.0, 34.0, if i % 2 == 0 { 130.0 } else { 0.0 }, 341.0), &ink(side));
    for n in 0..11 {
        let w = 180.0 + ((n * 97 + i * 53) % 260) as f32;
        c.draw_rect(Rect::from_xywh(160.0, 62.0 + n as f32 * 27.0, w, 9.0), &ink(line));
    }
    Some(s.image_snapshot())
}
/// Something like a screenshot.
pub fn large_picture() -> Option<skia_safe::Image> {
    let mut s = surfaces::raster_n32_premul((640, 400))?;
    let c = s.canvas();
    c.draw_rect(Rect::from_wh(640.0, 400.0), &crate::draw::paint::gradient(&[(0.0, rgb(0x24486b)), (1.0, rgb(0xd98e6b))], (0.0, 0.0), (0.0, 400.0)));
    c.draw_circle((455.0, 210.0), 58.0, &crate::draw::paint::ink(rgb(0xffe0b0)));
    c.draw_rect(Rect::from_xywh(0.0, 300.0, 640.0, 100.0), &crate::draw::paint::ink(rgb(0x1b2c3a)));
    Some(s.image_snapshot())
}
fn small_picture() -> skia_safe::Image {
    large_picture().and_then(|i| apps::square(&i)).expect("a small picture")
}
fn cover() -> Option<Cover> {
    let mut s = surfaces::raster_n32_premul((256, 256))?;
    s.canvas().draw_rect(Rect::from_wh(256.0, 256.0), &crate::draw::paint::gradient(&[(0.0, rgb(0xf2a65a)), (1.0, rgb(0x772f1a))], (0.0, 0.0), (256.0, 256.0)));
    s.canvas().draw_circle((168.0, 92.0), 46.0, &crate::draw::paint::ink(rgb(0xfff1d0)));
    Some(Cover { image: s.image_snapshot(), color: Some(rgb(0xf2a65a)) })
}
